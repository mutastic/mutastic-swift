//! A SwiftPM package's test binary, run directly rather than through `swift test`: SwiftPM's own
//! start-up costs more than most tests do, and the one build already made the binary. On Linux it's
//! `.build/debug/<Package>PackageTests.xctest`, or with Swift Build a `<Target>-test-runner` for
//! each test target ([`bundles_in`]), an executable that runs XCTest's tests by default and Swift
//! Testing's with `--testing-library swift-testing`; on macOS it's a bundle, with Swift Build a
//! `<Target>.xctest` for each test target, that `swiftpm-testing-helper` loads
//! ([`crate::xcode::testing_helper`]).
//!
//! Each library is run on its own and read from its own output: Swift Testing's event stream,
//! XCTest's stdout. The two reports are one run's.

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, io};

#[cfg(doc)]
use super::Outcome;
use super::group::Group;
use super::{Library, Report, swift_testing, xctest};
use crate::xcode::runtime_names::{self, RuntimeNames};
use crate::xcode::testing_helper::{self, Xcode};

/// The test binaries SwiftPM built for a package whose test targets are `targets`, in its build
/// directory (`.build/debug`), none when it has no test target. SwiftPM's own build system, Swift
/// 6.3's default, builds one for all its test targets, `<Package>PackageTests.xctest`; Swift
/// Build, 6.4's, one for each: on Linux `<Target>-test-runner`, which takes the same arguments,
/// and on macOS the bundle `<Target>.xctest`. Swift Build leaves a deleted or renamed target's
/// where it was, so only those of `targets` are taken.
pub fn bundles_in(build_directory: &Path, targets: &[String]) -> io::Result<Vec<PathBuf>> {
    let is_target = |name: &str| targets.iter().any(|target| target == name);
    let mut package_tests = Vec::new();
    let mut each = Vec::new();
    for entry in fs::read_dir(build_directory)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if let Some(target) = name.strip_suffix("-test-runner") {
            if is_target(target) && path.is_file() {
                each.push(path);
            }
        } else if let Some(target) = name.strip_suffix(".xctest") {
            if is_target(target) {
                each.push(path);
            } else if target.ends_with("PackageTests") {
                package_tests.push(path);
            }
        }
    }
    if each.is_empty() {
        each.extend(package_tests.into_iter().max());
    }
    each.sort();
    Ok(each)
}

/// How the test binary is started: on Linux it's an executable, run directly; on macOS it's a
/// bundle, which Xcode's `swiftpm-testing-helper` loads, with Xcode's frameworks on its paths.
#[derive(Debug, Clone, Default)]
pub enum Launcher {
    /// The bundle is the executable.
    #[default]
    Direct,
    /// `swiftpm-testing-helper` runs it, from this Xcode.
    Helper(Xcode),
}

impl Launcher {
    /// The launcher for the machine this runs on: Xcode's helper on macOS, found with `xcrun`.
    pub fn here() -> io::Result<Self> {
        if cfg!(target_os = "macos") {
            Xcode::locate().map(Launcher::Helper)
        } else {
            Ok(Launcher::Direct)
        }
    }

    /// The command that starts `library`'s tests in `bundle`, its library named.
    fn command(&self, bundle: &Path, library: Library) -> Command {
        match self {
            Launcher::Helper(xcode) => xcode.command(bundle, library),
            Launcher::Direct => {
                let mut command = Command::new(bundle);
                if library == Library::SwiftTesting {
                    command.args(["--testing-library", "swift-testing"]);
                }
                command
            }
        }
    }
}

/// What to run, and how: the tests by their IDs (all of a library's, for none), and the variables
/// the run needs, the live mutant's among them.
#[derive(Debug, Clone, Default)]
pub struct Run {
    /// The tests, each in its own library; none of a library's runs all of that library's.
    pub tests: Vec<super::TestId>,
    /// Variables for the binary, on top of mutastic's own environment.
    pub environment: Vec<(OsString, OsString)>,
    /// How long each library's run may take before it's killed: none, no limit. A run killed for
    /// it is [`Report::timed_out`], and the tests it was in are [`Outcome::TimedOut`].
    pub limit: Option<Duration>,
    /// How the binary is started.
    pub launcher: Launcher,
    /// Whether the tests run one at a time: Swift Testing's run side by side unless told.
    pub serial: bool,
}

impl Run {
    fn ids(&self, library: Library) -> Vec<&str> {
        self.tests
            .iter()
            .filter(|test| test.library == library)
            .map(|test| test.id.as_str())
            .collect()
    }
}

/// The command that runs Swift Testing's tests in `bundle`, writing its event stream to `stream`:
/// a test is selected by its whole ID, each a `--filter` of its own.
pub fn swift_testing_command(
    launcher: &Launcher,
    bundle: &Path,
    stream: &Path,
    tests: &[&str],
) -> Command {
    let mut command = launcher.command(bundle, Library::SwiftTesting);
    command
        .arg("--event-stream-output-path")
        .arg(stream)
        .args(["--event-stream-version", "0"]);
    for test in tests {
        command.arg("--filter").arg(format!("^{}$", escaped(test)));
    }
    command
}

/// The command that runs XCTest's tests in `bundle`: by default, all of them, and otherwise each
/// as `Module.Class/testName`, which XCTest takes as one argument, comma-separated. On Linux the
/// bundle takes them; `xcrun xctest` takes them after `-XCTest`, and the bundle last.
pub fn xctest_command(launcher: &Launcher, bundle: &Path, tests: &[&str]) -> Command {
    let mut command = launcher.command(bundle, Library::XCTest);
    match launcher {
        Launcher::Direct => {
            if !tests.is_empty() {
                command.arg(tests.join(","));
            }
        }
        Launcher::Helper(_) => {
            if !tests.is_empty() {
                command.arg("-XCTest").arg(tests.join(","));
            }
            command.arg(bundle);
        }
    }
    command
}

/// A test as a run selects it, `name`, and as it's shown, `display`: the same, but for an XCTest
/// class on macOS whose runtime name isn't its Swift name ([`RuntimeNames`]), and a private
/// class's name shown without the context it's private to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub display: String,
    /// The name its code gives it to be shown by: Swift Testing's `@Test("…")`, when it isn't
    /// blank. XCTest gives none.
    pub display_name: Option<String>,
}

impl Listed {
    fn as_named((name, display_name): (String, Option<String>)) -> Self {
        Listed {
            display: name.clone(),
            name,
            display_name,
        }
    }
}

/// Every test of `library` in `bundle`: Swift Testing's whole IDs, from the event stream it writes
/// when asked to list its tests (`scratch` holds it), and XCTest's `Module.Class/testName`, from
/// the JSON it dumps: the bundle's own `--dump-tests-json` on Linux, and on macOS
/// `swiftpm-xctest-helper`'s, as `swift test --list-tests` gets it there. On macOS an XCTest
/// class declared inside another type, named with `@objc(…)`, or `private`, is selected by its
/// runtime name.
pub fn list(
    launcher: &Launcher,
    bundle: &Path,
    library: Library,
    scratch: &Path,
) -> io::Result<Vec<Listed>> {
    fs::create_dir_all(scratch)?;
    match library {
        Library::SwiftTesting => {
            let stream = scratch.join("tests.jsonl");
            match fs::remove_file(&stream) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
            let mut command = launcher.command(bundle, Library::SwiftTesting);
            command
                .arg("--list-tests")
                .arg("--event-stream-output-path")
                .arg(&stream)
                .args(["--event-stream-version", "0"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?;
            let text = fs::read_to_string(&stream).unwrap_or_default();
            Ok(swift_testing::listed(&text)
                .into_iter()
                .map(Listed::as_named)
                .collect())
        }
        Library::XCTest => {
            let (dumped, runtime) = match launcher {
                Launcher::Direct => {
                    let dumped = Command::new(bundle)
                        .arg("--dump-tests-json")
                        .stderr(Stdio::null())
                        .output()?
                        .stdout;
                    (dumped, RuntimeNames::default())
                }
                Launcher::Helper(xcode) => {
                    let output = scratch.join("xctests.json");
                    xcode
                        .xctest_helper()
                        .arg(bundle)
                        .arg(&output)
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()?;
                    let runtime = RuntimeNames::read(&testing_helper::executable(bundle))?;
                    (fs::read(&output).unwrap_or_default(), runtime)
                }
            };
            // A test no name selects is left out, as a run of it would run nothing: the run's
            // note names its class (`run::private_classes`).
            Ok(xctest::listed(&String::from_utf8_lossy(&dumped))
                .into_iter()
                .filter(|listed| !runtime.unselectable(listed))
                .map(|listed| Listed {
                    name: runtime.selector(&listed).unwrap_or_else(|| listed.clone()),
                    display: runtime_names::shown(&listed),
                    display_name: None,
                })
                .collect())
        }
    }
}

/// Runs both libraries' selected tests, each from `bundle` in `directory`, and reads what each did.
/// `scratch` holds the event stream. A library with no test selected is run whole only when no test
/// of the other is selected either.
///
/// `directory` is the copy's package directory: a test that writes a file by a relative path
/// writes it there, never in the person's own package, and the core, which lists that directory
/// for what the tests write, sees it.
pub fn run(bundle: &Path, run: &Run, directory: &Path, scratch: &Path) -> io::Result<Report> {
    let swift_testing_ids = run.ids(Library::SwiftTesting);
    let xctest_ids = run.ids(Library::XCTest);
    let whole = run.tests.is_empty();
    let mut report = Report {
        results: Vec::new(),
        ended: true,
        timed_out: false,
        signal: None,
    };
    if whole || !swift_testing_ids.is_empty() {
        let stream = scratch.join("events.jsonl");
        let mut command = swift_testing_command(&run.launcher, bundle, &stream, &swift_testing_ids);
        command.current_dir(directory);
        if run.serial {
            command.arg("--no-parallel");
        }
        command.envs(run.environment.iter().cloned());
        report.join(swift_testing_run(command, &stream, run.limit)?);
    }
    if whole || !xctest_ids.is_empty() {
        let mut command = xctest_command(&run.launcher, bundle, &xctest_ids);
        command.current_dir(directory);
        command.envs(run.environment.iter().cloned());
        report.join(xctest_run(command, &xctest_ids, run.limit)?);
    }
    Ok(report)
}

fn swift_testing_run(
    mut command: Command,
    stream: &Path,
    limit: Option<Duration>,
) -> io::Result<Report> {
    // A stream left by an earlier run would be read as this one's.
    match fs::remove_file(stream) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    // What it prints isn't read, but goes down a pipe, as it does under `swift test`: a test may
    // use its own stdout as code would (swift-nio's hands it to epoll, which refuses /dev/null).
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let finished = Group::spawn(&mut command).and_then(|mut group| {
        drain(group.stdout());
        drain(group.stderr());
        finish(group, limit)
    })?;
    let timed_out = finished.timed_out;
    let text = match fs::read(stream) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let mut report = swift_testing::read(&text)
        .map_err(|unreadable| io::Error::other(unreadable.to_string()))?;
    if timed_out {
        report.mark_timed_out();
    }
    report.signal = finished.signal;
    Ok(report)
}

fn xctest_run(
    mut command: Command,
    selected: &[&str],
    limit: Option<Duration>,
) -> io::Result<Report> {
    // Linux's XCTest prints on stdout, and `xcrun xctest` on stderr: both are read.
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let finished = finish(Group::spawn(&mut command)?, limit)?;
    let (timed_out, printed) = (finished.timed_out, finished.printed);
    let mut report = xctest::read_stdout(&String::from_utf8_lossy(&printed));
    named_as_selected(&mut report, selected);
    if timed_out {
        report.mark_timed_out();
    }
    report.signal = finished.signal;
    Ok(report)
}

/// Waits for `run`, killing its process group once `limit` has passed or mutastic is told to stop:
/// whether it was killed, and what it printed, stdout and then stderr. Each is read as it goes, on
/// a thread, so a full pipe never holds it up. The group is killed, not the process alone, as the
/// test binary starts itself again for an exit test, and a test may start processes of its own.
fn finish(mut run: Group, limit: Option<Duration>) -> io::Result<Finished> {
    let stdout = run.stdout().map(read_all);
    let stderr = run.stderr().map(read_all);
    let started = Instant::now();
    let deadline = limit.map(|limit| started + limit);
    let (timed_out, signal) = loop {
        if let Some(status) = run.try_wait()? {
            break (false, signal_of(status));
        }
        let late = deadline.is_some_and(|deadline| Instant::now() >= deadline);
        if late || run.stopping() {
            run.kill();
            break (true, None);
        }
        std::thread::sleep(pause(started.elapsed()));
    };
    let mut printed = Vec::new();
    for reader in [stdout, stderr].into_iter().flatten() {
        printed.extend(reader.join().unwrap_or_default());
    }
    Ok(Finished {
        timed_out,
        signal,
        printed,
    })
}

/// How a test process finished: killed for its time limit, the signal it died of, and what it
/// printed.
struct Finished {
    timed_out: bool,
    signal: Option<i32>,
    printed: Vec<u8>,
}

/// The signal a process died of, where the platform says.
fn signal_of(status: std::process::ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        std::os::unix::process::ExitStatusExt::signal(&status)
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        None
    }
}

/// Everything `pipe` gives, read on a thread of its own.
fn read_all(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut printed = Vec::new();
        let _ = pipe.read_to_end(&mut printed);
        printed
    })
}

/// Reads `pipe` to its end and forgets it, on a thread nothing waits for.
fn drain(pipe: Option<impl Read + Send + 'static>) {
    let Some(mut pipe) = pipe else { return };
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut pipe, &mut std::io::sink());
    });
}

/// How long to wait before a run that has taken `so_far` is checked again for having ended or run
/// out of time: a sixteenth of that, so the wait after it ends is little beside it. Most of a
/// mutant's runs take under 100 ms, and there are as many as there are mutants.
fn pause(so_far: Duration) -> Duration {
    (so_far / 16).clamp(Duration::from_millis(1), POLL)
}

/// The longest wait between two checks.
const POLL: Duration = Duration::from_millis(20);

/// Each result under the name its test was selected by: XCTest on Linux prints `Class/testName`,
/// without the module that selected it as `Module.Class/testName`.
fn named_as_selected(report: &mut Report, selected: &[&str]) {
    for result in &mut report.results {
        let printed = &result.test.id;
        if let Some(full) = selected
            .iter()
            .find(|id| id.ends_with(&format!(".{printed}")))
        {
            result.test.id = (*full).to_owned();
        }
    }
}

/// `text` with a regular expression's special characters escaped, so it matches only itself.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        if r"\^$.|?*+()[]{}".contains(character) {
            out.push('\\');
        }
        out.push(character);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A build directory holding `files`, each empty, and `directories`.
    fn build_directory(
        name: &str,
        files: &[&str],
        directories: &[&str],
    ) -> crate::scratch::Scratch {
        let scratch = crate::scratch::Scratch::new(name).unwrap_or_else(|error| panic!("{error}"));
        for file in files {
            fs::write(scratch.path().join(file), "").unwrap_or_else(|error| panic!("{error}"));
        }
        for directory in directories {
            fs::create_dir_all(scratch.path().join(directory))
                .unwrap_or_else(|error| panic!("{error}"));
        }
        scratch
    }

    /// The names of the bundles found in `scratch` for a package with the test targets `targets`.
    fn found(scratch: &crate::scratch::Scratch, targets: &[&str]) -> Vec<String> {
        let targets: Vec<String> = targets.iter().map(|&target| target.to_owned()).collect();
        bundles_in(scratch.path(), &targets)
            .unwrap_or_else(|error| panic!("{error}"))
            .iter()
            .map(|bundle| {
                bundle
                    .strip_prefix(scratch.path())
                    .unwrap()
                    .display()
                    .to_string()
            })
            .collect()
    }

    /// Swift 6.3's `.build/debug`, as SwiftPM's own build system leaves it for the pricing sample:
    /// one bundle for all its test targets.
    #[test]
    fn swiftpms_build_system_leaves_one_bundle_for_every_test_target() {
        let scratch = build_directory(
            "bundles-native",
            &[
                "Pricing.swiftmodule",
                "pricingPackageDiscoveredTests.swiftmodule",
            ],
            &[
                "pricingPackageTests.xctest",
                "PricingTests.build",
                "pricingPackageTests.derived",
            ],
        );
        assert_eq!(
            found(&scratch, &["PricingTests"]),
            ["pricingPackageTests.xctest"]
        );
    }

    /// Swift 6.4's `.build/debug`, as Swift Build leaves it: a runner for each test target, beside
    /// the library it loads and its resources' bundle; and a directory named as one is no runner.
    #[test]
    fn swift_build_leaves_a_runner_for_each_test_target() {
        let scratch = build_directory(
            "bundles-swift-build",
            &[
                "PricingTests-test-runner",
                "PricingTests.so",
                "ShippingTests-test-runner",
                "ShippingTests.so",
            ],
            &["pricing_PricingTests.bundle", "Stale-test-runner"],
        );
        assert_eq!(
            found(&scratch, &["ShippingTests", "PricingTests", "Stale"]),
            ["PricingTests-test-runner", "ShippingTests-test-runner"]
        );
    }

    /// Swift 6.4's `.build/debug` on macOS, as Swift Build leaves it: a bundle for each test target
    /// and no runner, a target named as SwiftPM names its one bundle among them.
    #[test]
    fn swift_build_leaves_a_bundle_for_each_test_target_on_macos() {
        let scratch = build_directory(
            "bundles-swift-build-macos",
            &["Pricing.o", "PricingTests.swiftmodule"],
            &[
                "ShippingTests.xctest",
                "PricingTests.xctest",
                "PricingTests.xctest.dSYM",
                "WholePackageTests.xctest",
            ],
        );
        assert_eq!(
            found(
                &scratch,
                &["PricingTests", "ShippingTests", "WholePackageTests"]
            ),
            [
                "PricingTests.xctest",
                "ShippingTests.xctest",
                "WholePackageTests.xctest"
            ]
        );
    }

    /// Swift Build leaves a deleted target's bundle or runner where it was: neither is taken, though
    /// one is named as SwiftPM names its one bundle.
    #[test]
    fn a_deleted_test_targets_bundle_is_not_taken() {
        let scratch = build_directory(
            "bundles-left",
            &["OldTests-test-runner"],
            &[
                "PricingTests.xctest",
                "GoneTests.xctest",
                "OldPackageTests.xctest",
            ],
        );
        assert_eq!(found(&scratch, &["PricingTests"]), ["PricingTests.xctest"]);
    }

    /// Of a renamed package's bundles, the last by name is the one taken; one that's neither a
    /// target's nor a whole package's never is.
    #[test]
    fn one_whole_package_bundle_is_taken() {
        let scratch = build_directory(
            "bundles-renamed",
            &[],
            &[
                "NewPackageTests.xctest",
                "OldPackageTests.xctest",
                "Zeta.xctest",
            ],
        );
        assert_eq!(
            found(&scratch, &["PricingTests"]),
            ["OldPackageTests.xctest"]
        );
        let other = build_directory("bundles-other", &[], &["Zeta.xctest"]);
        assert!(found(&other, &["PricingTests"]).is_empty());
    }

    /// A package with no test target leaves neither, whichever builds it.
    #[test]
    fn a_package_without_tests_leaves_no_bundle() {
        let scratch = build_directory("bundles-none", &["Pricing.so"], &["Pricing.build"]);
        assert!(found(&scratch, &[]).is_empty());
    }

    /// A run past its limit is killed with what it started: here a script stands in for the test
    /// binary, starting a `sleep` of its own and writing its process ID down, then sleeping past
    /// the limit itself. Each library's run is killed, and neither's `sleep` outlives it. The
    /// script prints nowhere, so a `sleep` left running can't hold the run's pipes open and keep
    /// this test waiting on it rather than failing.
    #[cfg(unix)]
    #[test]
    fn a_run_past_its_limit_is_killed_with_the_processes_it_started() {
        use std::os::unix::fs::PermissionsExt as _;
        let scratch =
            crate::scratch::Scratch::new("killed-group").unwrap_or_else(|error| panic!("{error}"));
        let bundle = scratch.path().join("PPackageTests.xctest");
        let started = scratch.path().join("started");
        fs::write(
            &bundle,
            "#!/bin/sh\nexec >/dev/null 2>&1\nsleep 600 &\necho $! >> \"$STARTED\"\nexec sleep 600\n",
        )
        .unwrap_or_else(|error| panic!("{error}"));
        fs::set_permissions(&bundle, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|error| panic!("{error}"));
        let run = Run {
            environment: vec![("STARTED".into(), started.clone().into())],
            limit: Some(Duration::from_secs(2)),
            ..Run::default()
        };
        let report = unbusy(|| {
            // A try the script couldn't start for leaves no IDs to count.
            let _ = fs::remove_file(&started);
            super::run(&bundle, &run, scratch.path(), scratch.path())
        });
        let text = fs::read_to_string(&started).unwrap_or_else(|error| panic!("{error}"));
        let children: Vec<&str> = text.lines().collect();
        let alive: Vec<&str> = children
            .iter()
            .copied()
            .filter(|child| still_alive(child))
            .collect();
        for child in &alive {
            let _ = Command::new("kill").args(["-s", "KILL", child]).status();
        }
        assert!(report.timed_out, "the run wasn't killed: {report:?}");
        assert_eq!(children.len(), 2, "a sleep for each library's run");
        assert!(alive.is_empty(), "outlived the run: {alive:?}");
    }

    /// A run that ends by itself, its tests passed or failed, leaves none of what it started: here
    /// the script starts a `sleep` of its own, writes its process ID down, and exits at once, with
    /// 0 and then with 1. Each library's run ends, and neither's `sleep` outlives it.
    #[cfg(unix)]
    #[test]
    fn a_run_that_ends_leaves_none_of_the_processes_it_started() {
        for code in ["0", "1"] {
            let scratch = crate::scratch::Scratch::new("ended-group")
                .unwrap_or_else(|error| panic!("{error}"));
            let bundle = script(
                scratch.path(),
                "sleep 600 &\necho $! >> \"$STARTED\"\nexit \"$CODE\"\n",
            );
            let started = scratch.path().join("started");
            let run = Run {
                environment: vec![
                    ("STARTED".into(), started.clone().into()),
                    ("CODE".into(), code.into()),
                ],
                limit: Some(Duration::from_secs(60)),
                ..Run::default()
            };
            let report = unbusy(|| {
                // A try the script couldn't start for leaves no IDs to count.
                let _ = fs::remove_file(&started);
                super::run(&bundle, &run, scratch.path(), scratch.path())
            });
            let (children, alive) = outlived(&started);
            assert!(
                !report.timed_out,
                "exit {code}: the run was killed: {report:?}"
            );
            assert_eq!(
                children.len(),
                2,
                "exit {code}: a sleep for each library's run"
            );
            assert!(alive.is_empty(), "exit {code}: outlived the run: {alive:?}");
        }
    }

    /// A run mutastic is told to stop, as a Ctrl-C tells it, is killed with what it started: the
    /// script starts a `sleep`, writes its process ID down, and sleeps itself; the stop comes once
    /// the ID is written.
    #[cfg(unix)]
    #[test]
    fn a_stopped_run_is_killed_with_the_processes_it_started() {
        let scratch =
            crate::scratch::Scratch::new("stopped-group").unwrap_or_else(|error| panic!("{error}"));
        let bundle = script(
            scratch.path(),
            "sleep 600 &\necho $! >> \"$STARTED.part\"\nmv \"$STARTED.part\" \"$STARTED\"\nexec sleep 600\n",
        );
        let started = scratch.path().join("started");
        let mut command = Command::new(&bundle);
        command.env("STARTED", &started);
        let told = started.clone();
        let group = unbusy(|| {
            let told = told.clone();
            Group::spawn_stopping(&mut command, Box::new(move || told.exists()))
        });
        let finished =
            finish(group, Some(Duration::from_secs(60))).unwrap_or_else(|error| panic!("{error}"));
        let (children, alive) = outlived(&started);
        assert!(finished.timed_out, "the run wasn't stopped");
        assert_eq!(children.len(), 1, "the script's sleep");
        assert!(alive.is_empty(), "outlived the run: {alive:?}");
    }

    /// Each library's tests run in the directory they're given, the copy's package directory, not
    /// wherever mutastic runs: a file the script writes by a relative path, named for the library
    /// that ran, lands there (mutastic-swift#183).
    #[cfg(unix)]
    #[test]
    fn each_librarys_tests_run_in_the_directory_given() {
        let scratch =
            crate::scratch::Scratch::new("run-in").unwrap_or_else(|error| panic!("{error}"));
        let bundle = script(
            scratch.path(),
            "if [ \"$1\" = --testing-library ]; then touch swift-testing; else touch xctest; fi\n",
        );
        let directory = scratch.path().join("copy");
        fs::create_dir_all(&directory).unwrap_or_else(|error| panic!("{error}"));
        let run = Run {
            limit: Some(Duration::from_secs(60)),
            ..Run::default()
        };
        let _ = unbusy(|| super::run(&bundle, &run, &directory, scratch.path()));
        for library in ["swift-testing", "xctest"] {
            assert!(directory.join(library).is_file(), "{library} ran elsewhere");
        }
    }

    /// A script in `dir` standing in for the test binary, running `body` with its output nowhere,
    /// so a process it leaves can't hold a run's pipes open.
    #[cfg(unix)]
    fn script(dir: &Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let bundle = dir.join("PPackageTests.xctest");
        fs::write(&bundle, format!("#!/bin/sh\nexec >/dev/null 2>&1\n{body}"))
            .unwrap_or_else(|error| panic!("{error}"));
        fs::set_permissions(&bundle, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|error| panic!("{error}"));
        bundle
    }

    /// What `start` gives once it starts: a script just written can't be run while another
    /// thread's process, forked meanwhile, still has it open to write (`ETXTBSY`, 26 on Linux and
    /// macOS), which it has only until it runs a program of its own.
    #[cfg(unix)]
    fn unbusy<T>(mut start: impl FnMut() -> io::Result<T>) -> T {
        let mut tries = 0;
        loop {
            match start() {
                Err(error) if error.raw_os_error() == Some(26) && tries < 100 => {
                    tries += 1;
                    std::thread::sleep(POLL);
                }
                started => return started.unwrap_or_else(|error| panic!("{error}")),
            }
        }
    }

    /// The process IDs written in `started`, and those of them still running, which are killed
    /// here so a failing test leaves none either.
    #[cfg(unix)]
    fn outlived(started: &Path) -> (Vec<String>, Vec<String>) {
        let text = fs::read_to_string(started).unwrap_or_else(|error| panic!("{error}"));
        let children: Vec<String> = text.lines().map(str::to_owned).collect();
        let alive: Vec<String> = children
            .iter()
            .filter(|child| still_alive(child))
            .cloned()
            .collect();
        for child in &alive {
            let _ = Command::new("kill").args(["-s", "KILL", child]).status();
        }
        (children, alive)
    }

    /// Whether the process `pid` is still running after a few seconds: a killed process whose
    /// parent is gone is reaped by init, not at once, and in a container whose first process
    /// reaps nothing it stays a zombie, which is dead but still there.
    #[cfg(unix)]
    fn still_alive(pid: &str) -> bool {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let running = running(pid);
            if !running || Instant::now() > deadline {
                return running;
            }
            std::thread::sleep(POLL);
        }
    }

    /// Whether the process `pid` is there and not a zombie: from `/proc` where there is one, and
    /// otherwise from whether it takes a signal.
    #[cfg(unix)]
    fn running(pid: &str) -> bool {
        let proc = Path::new("/proc");
        if proc.is_dir() {
            let Ok(stat) = fs::read_to_string(proc.join(pid).join("stat")) else {
                return false;
            };
            // The state follows the command's name, which is in parentheses and may hold spaces.
            let state = stat.rsplit_once(") ").map(|(_, rest)| rest.trim_start());
            return !state.is_some_and(|state| state.starts_with('Z'));
        }
        Command::new("kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    #[test]
    fn a_run_is_checked_more_often_the_shorter_it_is() {
        let millis = Duration::from_millis;
        assert_eq!(pause(Duration::ZERO), millis(1));
        assert_eq!(pause(millis(80)), millis(5));
        assert_eq!(pause(millis(60_000)), millis(20));
    }

    #[test]
    fn an_id_is_escaped_to_match_only_itself() {
        assert_eq!(
            escaped("M.S/fails()/File.swift:6:4"),
            r"M\.S/fails\(\)/File\.swift:6:4"
        );
    }

    #[test]
    fn xctest_takes_its_tests_as_one_argument() {
        let command = xctest_command(
            &Launcher::Direct,
            Path::new("b.xctest"),
            &["M.C/testA", "M.C/testB"],
        );
        let arguments: Vec<_> = command.get_args().collect();
        assert_eq!(arguments, ["M.C/testA,M.C/testB"]);
    }

    #[test]
    fn on_macos_swift_testing_runs_through_xcodes_helper_with_the_same_arguments() {
        let xcode = Xcode {
            swift: PathBuf::from(
                "/X.app/Contents/Developer/Toolchains/T.xctoolchain/usr/bin/swift",
            ),
            platform: PathBuf::from("/X.app/Contents/Developer/Platforms/MacOSX.platform"),
        };
        let command = swift_testing_command(
            &Launcher::Helper(xcode),
            Path::new("/p/.build/debug/PPackageTests.xctest"),
            Path::new("/s/events.jsonl"),
            &["M.S/t()/F.swift:1:2"],
        );
        assert!(
            command
                .get_program()
                .to_string_lossy()
                .ends_with("swiftpm-testing-helper")
        );
        let arguments: Vec<_> = command.get_args().map(|a| a.to_string_lossy()).collect();
        assert_eq!(
            arguments,
            [
                "--test-bundle-path",
                "/p/.build/debug/PPackageTests.xctest/Contents/MacOS/PPackageTests",
                "/p/.build/debug/PPackageTests.xctest/Contents/MacOS/PPackageTests",
                "--testing-library",
                "swift-testing",
                "--event-stream-output-path",
                "/s/events.jsonl",
                "--event-stream-version",
                "0",
                "--filter",
                "^M\\.S/t\\(\\)/F\\.swift:1:2$",
            ]
        );
    }

    #[test]
    fn on_macos_xctest_takes_its_tests_after_dash_xctest_and_the_bundle_last() {
        let xcode = Xcode {
            swift: PathBuf::from(
                "/X.app/Contents/Developer/Toolchains/T.xctoolchain/usr/bin/swift",
            ),
            platform: PathBuf::from("/X.app/Contents/Developer/Platforms/MacOSX.platform"),
        };
        let command = xctest_command(
            &Launcher::Helper(xcode),
            Path::new("/p/.build/debug/PPackageTests.xctest"),
            &["M.C/testA", "M.C/testB"],
        );
        let arguments: Vec<_> = command.get_args().map(|a| a.to_string_lossy()).collect();
        assert_eq!(
            arguments,
            [
                "xctest",
                "-XCTest",
                "M.C/testA,M.C/testB",
                "/p/.build/debug/PPackageTests.xctest"
            ]
        );
    }

    /// A test process's output goes down pipes that are read to their end, however much it prints,
    /// and a process it leaves behind with them open isn't waited for.
    #[cfg(unix)]
    #[test]
    fn a_swift_testing_run_reads_what_its_tests_print_and_waits_for_no_one_else() {
        let held = crate::scratch::Scratch::new("piped").unwrap_or_else(|e| panic!("{e}"));
        let stream = held.path().join("stream");
        let run = |script: &str| {
            let mut command = Command::new("bash");
            command.args(["-c", script, "bash"]).arg(&stream);
            // The run gives it pipes, whatever it had.
            command.stdout(Stdio::null()).stderr(Stdio::null());
            swift_testing_run(command, &stream, Some(Duration::from_secs(20)))
        };
        let started = Instant::now();
        let report = run("[ -p /dev/stdout ] && [ -p /dev/stderr ] || exit 1
             set -m
             sleep 8 &
             head -c 300000 /dev/zero && head -c 300000 /dev/zero >&2 || exit 1
             printf '%s' '{\"version\":0,\"kind\":\"event\",\"payload\":{\"kind\":\"runEnded\"}}' > \"$1\"");
        assert!(started.elapsed() < Duration::from_secs(6));
        assert!(report.is_ok_and(|report| report.ended && !report.timed_out));
        assert!(run("true").is_ok());
        let missing = Command::new("/none/such");
        assert!(swift_testing_run(missing, &stream, None).is_err());
    }
}
