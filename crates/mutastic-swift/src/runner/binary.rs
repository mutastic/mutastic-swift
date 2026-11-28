//! A SwiftPM package's test binary, run directly rather than through `swift test`: SwiftPM's own
//! start-up costs more than most tests do, and the one build already made the binary. On Linux it's
//! `.build/debug/<Package>PackageTests.xctest`, an executable that runs XCTest's tests by default
//! and Swift Testing's with `--testing-library swift-testing`; on macOS it's a bundle that
//! `swiftpm-testing-helper` loads ([`crate::xcode::testing_helper`]).
//!
//! Each library is run on its own and read from its own output: Swift Testing's event stream,
//! XCTest's stdout. The two reports are one run's.

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, io};

#[cfg(doc)]
use super::Outcome;
use super::{Library, Report, swift_testing, xctest};

/// The test binary SwiftPM built for a package, in its build directory (`.build/debug`): the one
/// `*PackageTests.xctest` there, if there is one.
pub fn bundle_in(build_directory: &Path) -> io::Result<Option<PathBuf>> {
    let mut found = None;
    for entry in fs::read_dir(build_directory)? {
        let path = entry?.path();
        let is_bundle = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with("PackageTests.xctest"));
        if is_bundle {
            found = Some(path);
        }
    }
    Ok(found)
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
pub fn swift_testing_command(bundle: &Path, stream: &Path, tests: &[&str]) -> Command {
    let mut command = Command::new(bundle);
    command
        .args(["--testing-library", "swift-testing"])
        .arg("--event-stream-output-path")
        .arg(stream)
        .args(["--event-stream-version", "0"]);
    for test in tests {
        command.arg("--filter").arg(format!("^{}$", escaped(test)));
    }
    command
}

/// The command that runs XCTest's tests in `bundle`: by default, all of them, and otherwise each
/// as `Module.Class/testName`, which XCTest takes as one argument, comma-separated.
pub fn xctest_command(bundle: &Path, tests: &[&str]) -> Command {
    let mut command = Command::new(bundle);
    if !tests.is_empty() {
        command.arg(tests.join(","));
    }
    command
}

/// Runs both libraries' selected tests, each from `bundle`, and reads what each did. `scratch`
/// holds the event stream. A library with no test selected is run whole only when no test of the
/// other is selected either.
pub fn run(bundle: &Path, run: &Run, scratch: &Path) -> io::Result<Report> {
    let swift_testing_ids = run.ids(Library::SwiftTesting);
    let xctest_ids = run.ids(Library::XCTest);
    let whole = run.tests.is_empty();
    let mut report = Report {
        results: Vec::new(),
        ended: true,
        timed_out: false,
    };
    if whole || !swift_testing_ids.is_empty() {
        let stream = scratch.join("events.jsonl");
        let mut command = swift_testing_command(bundle, &stream, &swift_testing_ids);
        command.envs(run.environment.iter().cloned());
        report.join(swift_testing_run(command, &stream, run.limit)?);
    }
    if whole || !xctest_ids.is_empty() {
        let mut command = xctest_command(bundle, &xctest_ids);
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
    let child = command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let (timed_out, _) = finish(child, limit)?;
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
    Ok(report)
}

fn xctest_run(
    mut command: Command,
    selected: &[&str],
    limit: Option<Duration>,
) -> io::Result<Report> {
    let child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let (timed_out, stdout) = finish(child, limit)?;
    let mut report = xctest::read_stdout(&String::from_utf8_lossy(&stdout));
    named_as_selected(&mut report, selected);
    if timed_out {
        report.mark_timed_out();
    }
    Ok(report)
}

/// Waits for `child`, killing it once `limit` has passed: whether it was killed, and what it
/// printed. Its stdout is read as it goes, on a thread, so a full pipe never holds it up.
fn finish(mut child: Child, limit: Option<Duration>) -> io::Result<(bool, Vec<u8>)> {
    let reader = child.stdout.take().map(|mut stdout| {
        std::thread::spawn(move || {
            let mut printed = Vec::new();
            let _ = stdout.read_to_end(&mut printed);
            printed
        })
    });
    let deadline = limit.map(|limit| Instant::now() + limit);
    let timed_out = loop {
        if child.try_wait()?.is_some() {
            break false;
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            child.kill()?;
            child.wait()?;
            break true;
        }
        std::thread::sleep(POLL);
    };
    let printed = reader
        .map(|reader| reader.join().unwrap_or_default())
        .unwrap_or_default();
    Ok((timed_out, printed))
}

/// How often a run is checked for having ended or run out of time.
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

    #[test]
    fn an_id_is_escaped_to_match_only_itself() {
        assert_eq!(
            escaped("M.S/fails()/File.swift:6:4"),
            r"M\.S/fails\(\)/File\.swift:6:4"
        );
    }

    #[test]
    fn xctest_takes_its_tests_as_one_argument() {
        let command = xctest_command(Path::new("b.xctest"), &["M.C/testA", "M.C/testB"]);
        let arguments: Vec<_> = command.get_args().collect();
        assert_eq!(arguments, ["M.C/testA,M.C/testB"]);
    }
}
