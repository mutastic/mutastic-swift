//! The parts of a run for an Xcode project, beside the SwiftPM package's in [`super::parts`]: the
//! build, every mutant in, with `xcodebuild build-for-testing` in the copy, settled on the
//! compiler's errors as a package's is; the list of tests, from a run of them all; and a run of a
//! mutant's tests with `test-without-building` from the `.xctestrun`.
//!
//! The runtime the mutants switch by is added to the copy alone, at the end of each mutated
//! target's first file in a block of its own: an Xcode target that lists its files wouldn't build
//! a file of its own, and at the end the original code's lines stay where they are.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use mutastic_core::failure::{Code, Failure};
use mutastic_core::parts::{Building, Built, Outcome, Switches, Test};
use mutastic_core::project::Project;
use mutastic_core::sites::Crate;

use super::parts::{Artifact, XcodeArtifact, mutated, outcome, rounds};
use super::xcode::{Refusal, XcodeRun};
use crate::build::settle::{self, Mutated};
use crate::build::{probe, runtime};
use crate::project::copy;
use crate::project::xcode::pbxproj::Platform;
use crate::project::xcode::{self as project_xcode, Xcode};
use crate::run::edition::Swift;
use crate::runner::Library;
use crate::xcode::xcodebuild::{self, Container, Destination};
use crate::xcode::{run, simulators};

/// The line the runtime's block starts with in the copy.
pub const RUNTIME_MARK: &str =
    "// mutastic: the switches its mutants are live by, in the copy alone";

/// The build of `project`'s mutants that `live` holds, for the Xcode project `xcode`.
pub fn build(
    project: &Project<Swift>,
    found: &Crate<Swift>,
    writes: crate::run::parts::Writes<'_>,
    progress: &(dyn Fn(Building) + Sync),
    xcode: &XcodeRun,
) -> Result<Built<Artifact>, Failure> {
    let copy = project.copy_dir();
    copy::copy_package_keeping(&project.workspace, &copy, &[runtime::FILE, probe::FILE])
        .and_then(|_| crate::project::xcode::outside::name_whole(&project.workspace, &copy))
        .map_err(|error| mutastic_core::failure::disk(error.to_string()))?;
    let mut files = mutated(found, writes, &copy);
    with_runtime(project, found, &copy, &mut files)?;
    let probes = crate::run::parts::own_each(&copy, &files)
        .map_err(|error| mutastic_core::failure::disk(error.to_string()))
        .and_then(|()| with_probes(project, found, xcode, &copy))?;
    let destination = destination(xcode.platform)?;
    let build = xcodebuild::Build {
        // Named from the copy, where xcodebuild runs.
        container: Container::at(&xcode.opened),
        scheme: xcode.scheme.clone(),
        destination: destination.clone(),
        derived_data: derived_data(project),
        test_plan: None,
        given: crate::build::args::words().to_vec(),
    };
    let started = Instant::now();
    let mut round = 0;
    let settled = settle::settle(&files, || {
        round += 1;
        progress(Building {
            step: "build-for-testing",
            round,
            units: project.ext.targets.len(),
            last: "",
        });
        probe::build(&probes, || run::build(&build, &copy))
    })
    .map_err(|stalled| failed_build(project, xcode, &stalled))?;
    let xctestrun = xctestrun_in(&build.products(), &xcode.scheme).ok_or_else(|| {
        Code::NoTests.with("xcodebuild built the tests and wrote no .xctestrun to run them by.")
    })?;
    Ok(Built {
        artifacts: vec![Artifact {
            bundle: xctestrun,
            library: Library::XCTest,
            scratch: project.mutastic_dir().join("runs").join("xcode"),
            directory: copy.clone(),
            xcode: Some(XcodeArtifact { destination }),
        }],
        rounds: rounds(&settled, started.elapsed()),
        unviable: settled
            .withdrawn
            .iter()
            .map(|(number, withdrawn)| {
                let index = usize::try_from(*number).unwrap_or(usize::MAX) - 1;
                (index, withdrawn.reason())
            })
            .collect(),
        ext: (),
    })
}

/// Where Xcode builds: in mutastic's own folder, never the person's DerivedData, by its whole
/// path, as xcodebuild runs in the copy.
fn derived_data(project: &Project<Swift>) -> PathBuf {
    let derived = project.mutastic_dir().join("derived-data");
    std::path::absolute(&derived).unwrap_or(derived)
}

/// The runtime, added to the copy at the end of each mutated target's first file.
fn with_runtime(
    project: &Project<Swift>,
    found: &Crate<Swift>,
    copy: &Path,
    files: &mut Vec<Mutated>,
) -> Result<(), Failure> {
    let block = format!("\n{RUNTIME_MARK}\n{}", runtime::source(found.mutants.len()));
    for target in &project.ext.targets {
        let Some(first) = target.sources.first() else {
            continue;
        };
        let path = copy.join(first);
        if let Some(file) = files.iter_mut().find(|file| file.path == path) {
            file.source.push_str(&block);
            continue;
        }
        let text = std::fs::read_to_string(project.workspace.join(first)).map_err(|error| {
            mutastic_core::failure::disk(format!("{}: {error}", first.display()))
        })?;
        files.push(Mutated {
            path,
            source: text + &block,
            sites: Vec::new(),
            recorders: Vec::new(),
        });
    }
    Ok(())
}

/// The probes ([`crate::build::probe`]) added to the copy at the end of each test target's first
/// file, as the runtime is: a target that lists its files wouldn't build one of its own. They
/// import each module the target tests by its own name.
fn with_probes(
    project: &Project<Swift>,
    found: &Crate<Swift>,
    xcode: &XcodeRun,
    copy: &Path,
) -> Result<Vec<probe::Probed>, Failure> {
    let mut probed = Vec::new();
    for probes in crate::run::parts::probes(project, found) {
        let Some(first) = probes.target.sources.first() else {
            continue;
        };
        let modules: Vec<String> = probes
            .modules
            .iter()
            .map(|name| xcode.module(name))
            .collect();
        let path = copy.join(first);
        let original = std::fs::read_to_string(project.workspace.join(first)).map_err(|error| {
            mutastic_core::failure::disk(format!("{}: {error}", first.display()))
        })?;
        let block = format!(
            "\n{PROBES_MARK}\n{}",
            probe::source(&modules, &probes.calls)
        );
        copy::write(copy, &path, &format!("{original}{block}"))
            .map_err(|error| mutastic_core::failure::disk(error.to_string()))?;
        probed.push(probe::Probed {
            path,
            original: Some(original),
            shown: crate::run::shown_path(first),
        });
    }
    Ok(probed)
}

/// The line the probes' block starts with in the copy.
const PROBES_MARK: &str =
    "// mutastic: its probes, which find a missed mutant's test, in the copy alone";

/// Where the tests run on `platform`: this Mac, or an iPhone simulator the Mac has.
fn destination(platform: Platform) -> Result<Destination, Failure> {
    match platform {
        Platform::Ios => {
            let listing = std::process::Command::new("xcrun")
                .args(["simctl", "list", "devices", "available", "-j"])
                .output()
                .map_err(|error| Refusal::RunnerFailed.with(format!("xcrun simctl: {error}.")))?;
            let simulator = simulators::choose(&String::from_utf8_lossy(&listing.stdout))
                .ok_or_else(|| {
                    Refusal::RunnerFailed.with(
                        "the tests are for iOS, and this Mac has no iPhone simulator: add one in \
                         Xcode's Settings, under Components",
                    )
                })?;
            Ok(Destination::SimulatorId(simulator.udid))
        }
        other => {
            Destination::for_platform(other, "").map_err(|why| Refusal::RunnerFailed.with(why))
        }
    }
}

/// Why the build didn't settle: the Xcode's age, when the project was saved by a newer one (the
/// survey's A5), else what the settle said.
fn failed_build(project: &Project<Swift>, xcode: &XcodeRun, stalled: &settle::Stalled) -> Failure {
    let saved = Xcode::read(&project.workspace.join(&xcode.opened))
        .ok()
        .and_then(|read| {
            let found = read.scheme(&xcode.scheme)?;
            read.saved_by(found)
        });
    let too_old = run::installed().and_then(|installed| project_xcode::too_old(saved, installed));
    match too_old {
        Some(why) => Refusal::XcodeTooOld.with(format!("{why}.")),
        None => Code::CopyBuildFailed.with(format!("{stalled}.")),
    }
}

/// The `.xctestrun` `build-for-testing` wrote for `scheme` in `products`: its name starts with
/// the scheme's, and when there are several, the newest.
fn xctestrun_in(products: &Path, scheme: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(products).ok()?;
    entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.ends_with(".xctestrun") && name.starts_with(scheme)
        })
        .max_by_key(|entry| entry.metadata().and_then(|meta| meta.modified()).ok())
        .map(|entry| entry.path())
}

/// The tests a run of them all found, with no mutant live, by the `.xctestrun` they're run from:
/// listed once for a run, as each run of them all is a whole `test-without-building`.
static LISTED: Mutex<Vec<(PathBuf, Listed)>> = Mutex::new(Vec::new());

/// Every test the build has, by its `-only-testing` identifier: those that ran, and those the
/// test code skips.
#[derive(Debug, Clone, Default)]
pub struct Listed {
    pub run: Vec<String>,
    pub skipped: Vec<String>,
    /// What each test that ran took, as the list's run measured it.
    pub took: Vec<(String, Duration)>,
    /// The probes the build holds, mutastic's and never the project's tests.
    pub probes: Vec<String>,
}

/// The tests of `artifact`'s build, from a run of them all with no mutant live, once.
pub fn listed(artifact: &Artifact, xcode: &XcodeArtifact) -> Result<Listed, Failure> {
    let mut cache = LISTED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, listed)) = cache.iter().find(|(path, _)| *path == artifact.bundle) {
        return Ok(listed.clone());
    }
    let _ = std::fs::create_dir_all(&artifact.scratch);
    let run = xcodebuild::Run {
        xctestrun: artifact.bundle.clone(),
        destination: xcode.destination.clone(),
        only: Vec::new(),
        result_bundle: artifact.scratch.join("list.xcresult"),
        directory: artifact.directory.clone(),
    };
    let started = Instant::now();
    let ran = run::test(&run, &crate::run::environment(0), Some(LISTING))
        .map_err(|error| Refusal::RunnerFailed.with(format!("xcodebuild: {error}.")))?;
    if ran.report.timed_out {
        let unfinished: Vec<&str> = ran
            .report
            .results
            .iter()
            .map(|result| result.test.id.as_str())
            .collect();
        return Err(Code::TestsTimedOut.with(format!(
            "the scheme's tests ran past {} minutes with no mutant in{}: a test that hangs \
             without one can't judge a mutant",
            LISTING.as_secs() / 60,
            if unfinished.is_empty() {
                String::new()
            } else {
                format!(", in {}", unfinished.join(", "))
            }
        )));
    }
    launched_in(started.elapsed().saturating_sub(tests_took(&ran.report)));
    let (probes, tests): (Vec<_>, Vec<_>) = ran
        .report
        .results
        .into_iter()
        .partition(|result| probe::is_probe(&result.test.id));
    let (skipped, run): (Vec<_>, Vec<_>) = tests
        .into_iter()
        .partition(|result| matches!(result.outcome, crate::runner::Outcome::Skipped { .. }));
    let listed = Listed {
        probes: probes.into_iter().map(|result| result.test.id).collect(),
        took: run
            .iter()
            .map(|result| (result.test.id.clone(), result.took.unwrap_or_default()))
            .collect(),
        run: run.into_iter().map(|result| result.test.id).collect(),
        skipped: skipped.into_iter().map(|result| result.test.id).collect(),
    };
    cache.push((artifact.bundle.clone(), listed.clone()));
    Ok(listed)
}

/// How long the run of every test, with no mutant in, may take before it's taken to hang.
const LISTING: Duration = Duration::from_secs(30 * 60);

/// Every test the build runs, by its `-only-testing` identifier: the test code's skipped ones
/// left out, as they never run.
pub fn list(artifact: &Artifact, xcode: &XcodeArtifact) -> Result<Vec<Test>, Failure> {
    let listed = listed(artifact, xcode)?;
    if listed.run.is_empty() {
        return Err(Code::NoTests.with(
            "xcodebuild ran the scheme's tests and none ran: the scheme's test action has none, \
             or they couldn't start",
        ));
    }
    Ok(listed
        .run
        .into_iter()
        .map(|id| Test {
            artifact: 0,
            display: id.clone(),
            // The listing's run read each display name from its result bundle.
            display_name: crate::xcode::run::display_name(&id),
            name: id,
        })
        .collect())
}

/// What `xcodebuild` takes to start and end a run besides its tests, as the list's run measured
/// it, in milliseconds: zero until measured.
static LAUNCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn launched_in(overhead: Duration) {
    let millis = u64::try_from(overhead.as_millis()).unwrap_or(u64::MAX);
    LAUNCH.store(millis, Ordering::Relaxed);
}

/// What each run is allowed beyond the core's limit for its tests: twice what `xcodebuild` took
/// to start and end the list's run, from 30 seconds to 5 minutes, and 2 minutes before that's
/// measured. The core's limit is of the tests' own time, which is what a run reports, so a
/// mutant that hangs a test is killed near it, not after every test's launch summed (it was
/// half an hour on Kingfisher's 531).
pub fn allowance() -> Duration {
    let measured = LAUNCH.load(Ordering::Relaxed);
    if measured == 0 {
        return Duration::from_secs(120);
    }
    (Duration::from_millis(measured) * 2).clamp(Duration::from_secs(30), Duration::from_secs(300))
}

/// The time the tests themselves took, as their results say: what a run reports as its own.
fn tests_took(report: &crate::runner::Report) -> Duration {
    report.results.iter().filter_map(|result| result.took).sum()
}

/// A simulator runs one run at a time: a second at once would clone it (the survey's A7).
static ON_THE_SIMULATOR: Mutex<()> = Mutex::new(());

/// A run of `tests`, by their `-only-testing` identifiers, with `switches`, within `timeout`. A
/// coverage run of one test is served from a run of its whole class ([`class_run`]) the first
/// time it's asked for.
pub fn run(
    artifact: &Artifact,
    xcode: &XcodeArtifact,
    tests: &[&str],
    switches: Switches,
    timeout: Duration,
) -> Outcome {
    let named: Vec<&str> = tests
        .iter()
        .copied()
        .filter(|test| !test.starts_with("--"))
        .collect();
    if let [test] = named.as_slice() {
        let served = match switches {
            Switches::Recording(file) => from_its_class(artifact, xcode, test, Some(file)),
            Switches::Off => from_its_class(artifact, xcode, test, None),
            Switches::Live(_) => None,
        };
        if let Some(served) = served {
            return served;
        }
    }
    let live = match switches {
        Switches::Live(number) => number,
        Switches::Off | Switches::Recording(_) => 0,
    };
    let mut environment = crate::run::environment(live);
    if let Switches::Recording(file) = switches {
        environment.push(("MUTASTIC_RECORD".into(), file.as_os_str().to_owned()));
    }
    let only = named.iter().filter_map(|test| selected(test)).collect();
    let started = Instant::now();
    let ran = launch(artifact, xcode, only, &environment, timeout);
    judge(ran, started.elapsed())
}

/// A run of the probe `test`, by its `-only-testing` identifier, with `environment`, within
/// `limit` and the launch's allowance: whether it ran out of time.
pub fn run_probe(
    artifact: &Artifact,
    xcode: &XcodeArtifact,
    test: &str,
    environment: &[(std::ffi::OsString, std::ffi::OsString)],
    limit: Duration,
) -> bool {
    let Some(only) = selected(test) else {
        return false;
    };
    launch(artifact, xcode, vec![only], environment, limit).is_ok_and(|ran| ran.report.timed_out)
}

/// One `test-without-building` of `only`, its result bundle in a directory of its own, removed
/// after; a simulator's one at a time.
fn launch(
    artifact: &Artifact,
    xcode: &XcodeArtifact,
    only: Vec<xcodebuild::Test>,
    environment: &[(std::ffi::OsString, std::ffi::OsString)],
    timeout: Duration,
) -> std::io::Result<run::Ran> {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let scratch = artifact
        .scratch
        .join(RUNS.fetch_add(1, Ordering::Relaxed).to_string());
    let _ = std::fs::create_dir_all(&scratch);
    let run = xcodebuild::Run {
        xctestrun: artifact.bundle.clone(),
        destination: xcode.destination.clone(),
        only,
        result_bundle: scratch.join("run.xcresult"),
        directory: artifact.directory.clone(),
    };
    let _turn = xcode.destination.is_simulator().then(|| {
        ON_THE_SIMULATOR
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    });
    let ran = run::test(&run, environment, Some(timeout + allowance()));
    let _ = std::fs::remove_dir_all(&scratch);
    ran
}

/// The core's outcome of a run: its tests' own time as what it took (else `wall`), each failure's
/// message before what it printed, and a crash said as one.
fn judge(ran: std::io::Result<run::Ran>, wall: Duration) -> Outcome {
    let took = ran
        .as_ref()
        .map(|ran| tests_took(&ran.report))
        .ok()
        .filter(|took| !took.is_zero())
        .unwrap_or(wall);
    let Ok(ran) = ran else {
        return outcome(ran.map(|ran| ran.report), took);
    };
    let crashed = ran
        .report
        .results
        .iter()
        .any(|result| result.outcome == crate::runner::Outcome::Crashed);
    let said = said(&ran.report);
    let mut judged = outcome(Ok(ran.report), took);
    if crashed {
        judged.failure = Some("crash".to_owned());
    }
    judged.stdout = format!("{said}{}", ran.stdout);
    judged.stderr = ran.stderr;
    judged
}

/// The coverage of a class, or suite, from as few runs as it takes: what each of its tests is
/// read from, as a run each would be one `xcodebuild` each (Kingfisher's 531 took 20 minutes,
/// A7). A run's reach is all of its tests', so a mutant's run may take a test that doesn't reach
/// it, never miss one that does.
struct ClassRun {
    /// Each test a batch ran to its end, with the batch's reach and output.
    tests: Vec<(String, Served)>,
    /// The tests already served, their coverage and their time apart: asked again, a test runs
    /// alone, as a test that failed is run again to tell a flaky one.
    served: Mutex<BTreeSet<(bool, String)>>,
}

/// One test's result from a batch it ran in.
#[derive(Clone)]
struct Served {
    result: crate::runner::TestResult,
    reached: std::sync::Arc<String>,
    stdout: std::sync::Arc<String>,
    stderr: std::sync::Arc<String>,
}

static CLASSES: Mutex<Vec<(String, std::sync::Arc<std::sync::OnceLock<ClassRun>>)>> =
    Mutex::new(Vec::new());

/// The coverage of `test`, written to `file`, or with none, its time, from its class's runs, the
/// first time each is asked for; none when it's been served, or no batch ran it to its end, so it
/// runs alone.
fn from_its_class(
    artifact: &Artifact,
    xcode: &XcodeArtifact,
    test: &str,
    file: Option<&Path>,
) -> Option<Outcome> {
    let (class, _) = test.rsplit_once('/')?;
    let key = format!("{}|{class}", artifact.bundle.display());
    let cell = {
        let mut classes = CLASSES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, cell)) = classes.iter().find(|(name, _)| *name == key) {
            cell.clone()
        } else {
            let cell = std::sync::Arc::new(std::sync::OnceLock::new());
            classes.push((key, cell.clone()));
            cell
        }
    };
    let class_run = cell.get_or_init(|| class_run(artifact, xcode, class));
    let (_, served) = class_run.tests.iter().find(|(id, _)| id == test)?;
    let first = class_run
        .served
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert((file.is_some(), test.to_owned()));
    if !first {
        return None;
    }
    if let Some(file) = file {
        std::fs::write(file, served.reached.as_str()).ok()?;
    }
    let one = run::Ran {
        report: crate::runner::Report {
            results: vec![served.result.clone()],
            ended: true,
            timed_out: false,
            signal: None,
        },
        stdout: served.stdout.to_string(),
        stderr: served.stderr.to_string(),
    };
    Some(judge(Ok(one), served.result.took.unwrap_or_default()))
}

/// The runs of `class`'s tests, `Target/Suite`, recording what each reached: the whole class at
/// once, and a batch that times out halved, and its halves run, down to one test, which runs
/// alone. Each batch's limit is five times what its tests took in the list's run, and the launch.
fn class_run(artifact: &Artifact, xcode: &XcodeArtifact, class: &str) -> ClassRun {
    let prefix = format!("{class}/");
    let took: Vec<(String, Duration)> = listed(artifact, xcode)
        .map(|listed| {
            listed
                .took
                .into_iter()
                .filter(|(id, _)| id.starts_with(&prefix))
                .collect()
        })
        .unwrap_or_default();
    let mut tests = Vec::new();
    batch(artifact, xcode, class, &took, &mut tests);
    ClassRun {
        tests,
        served: Mutex::new(BTreeSet::new()),
    }
}

/// A run of the tests `took` names, each with what it took, as one batch; halved when it times
/// out. Each test it ran to its end goes into `tests`.
fn batch(
    artifact: &Artifact,
    xcode: &XcodeArtifact,
    class: &str,
    took: &[(String, Duration)],
    tests: &mut Vec<(String, Served)>,
) {
    if took.len() < 2 {
        // One test runs alone, as the core asks for it.
        return;
    }
    static BATCHES: AtomicUsize = AtomicUsize::new(0);
    let record = artifact.scratch.join(format!(
        "batch-{}.reach",
        BATCHES.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::create_dir_all(&artifact.scratch);
    let _ = std::fs::remove_file(&record);
    let mut environment = crate::run::environment(0);
    environment.push(("MUTASTIC_RECORD".into(), record.as_os_str().to_owned()));
    let only = took.iter().filter_map(|(id, _)| selected(id)).collect();
    let expected: Duration = took.iter().map(|(_, took)| *took).sum();
    let limit = (expected * 5).max(Duration::from_secs(10));
    let started = Instant::now();
    let ran = launch(artifact, xcode, only, &environment, limit);
    let reached = std::sync::Arc::new(std::fs::read_to_string(&record).unwrap_or_default());
    let _ = std::fs::remove_file(&record);
    let said = match &ran {
        Ok(ran) if ran.report.timed_out => "timed out",
        Ok(ran) if ran.report.results.is_empty() => "ran none",
        Ok(_) => "ran",
        Err(_) => "couldn't start",
    };
    log_batch(
        artifact,
        &format!(
            "{class}\t{} tests\t{:.1}s of {:.1}s for the tests + {:.1}s to launch\t{said}",
            took.len(),
            started.elapsed().as_secs_f64(),
            limit.as_secs_f64(),
            allowance().as_secs_f64()
        ),
    );
    match ran {
        Ok(ran) if ran.report.timed_out => {
            let (first, second) = took.split_at(took.len() / 2);
            batch(artifact, xcode, class, first, tests);
            batch(artifact, xcode, class, second, tests);
        }
        Ok(ran) if !ran.report.results.is_empty() => {
            let stdout = std::sync::Arc::new(ran.stdout);
            let stderr = std::sync::Arc::new(ran.stderr);
            for result in ran.report.results {
                let served = Served {
                    result: result.clone(),
                    reached: reached.clone(),
                    stdout: stdout.clone(),
                    stderr: stderr.clone(),
                };
                tests.push((result.test.id, served));
            }
        }
        _ => {}
    }
}

/// A line in `runs/xcode/batches.log`, one for each batch: its class, how many tests, how long it
/// took against its limit for the tests and the allowance for xcodebuild's launch, which it's
/// stopped at together, and how it ended.
fn log_batch(artifact: &Artifact, line: &str) {
    use std::io::Write as _;
    if let Ok(mut log) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(artifact.scratch.join("batches.log"))
    {
        let _ = writeln!(log, "{line}");
    }
}

/// What each test that failed or crashed said, a line each, for the log a red baseline names:
/// the result bundle has it where the output may not.
fn said(report: &crate::runner::Report) -> String {
    report
        .results
        .iter()
        .filter_map(|result| match &result.outcome {
            crate::runner::Outcome::Failed { issues } => {
                Some(format!("{}: {}\n", result.test.id, issues.join("; ")))
            }
            crate::runner::Outcome::Crashed => Some(format!("{}: crashed\n", result.test.id)),
            _ => None,
        })
        .collect()
}

/// The test `identifier`, `Target/Suite/test()`, names, for `-only-testing`: Swift Testing's
/// when it ends with its parentheses, as Xcode's own identifier for it does, else XCTest's.
pub fn selected(identifier: &str) -> Option<xcodebuild::Test> {
    let mut parts: Vec<&str> = identifier.split('/').collect();
    let name = parts.pop()?.to_owned();
    let target = (!parts.is_empty()).then(|| parts.remove(0).to_owned())?;
    let library = if name.ends_with(')') {
        Library::SwiftTesting
    } else {
        Library::XCTest
    };
    Some(xcodebuild::Test {
        target,
        suites: parts.into_iter().map(str::to_owned).collect(),
        name,
        library,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tests_identifier_is_selected_again_as_it_is() {
        for identifier in [
            "OutcomesTests/OutcomesSwiftTests/passes()",
            "OutcomesTests/OutcomesXCTests/testFails",
            "UnitTests/Outer/Inner/total(of:)",
            "Top/free()",
        ] {
            let test = selected(identifier).unwrap_or_else(|| panic!("{identifier}"));
            assert_eq!(test.identifier(), identifier);
        }
        assert_eq!(
            selected("OutcomesTests/OutcomesXCTests/testFails").map(|test| test.library),
            Some(Library::XCTest)
        );
        assert_eq!(selected("alone"), None);
    }

    #[test]
    fn a_probe_is_selected_as_swift_testings() {
        let probe =
            selected("KingfisherTests/__mutasticProbe7()").unwrap_or_else(|| panic!("no probe"));
        assert_eq!(probe.library, Library::SwiftTesting);
        assert_eq!(probe.identifier(), "KingfisherTests/__mutasticProbe7()");
    }

    #[test]
    fn a_runs_allowance_is_twice_the_launch_it_measured_within_bounds() {
        assert_eq!(allowance(), Duration::from_secs(120));
        launched_in(Duration::from_secs(8));
        assert_eq!(allowance(), Duration::from_secs(30));
        launched_in(Duration::from_secs(40));
        assert_eq!(allowance(), Duration::from_secs(80));
        launched_in(Duration::from_secs(400));
        assert_eq!(allowance(), Duration::from_secs(300));
        LAUNCH.store(0, Ordering::Relaxed);
    }

    fn xcode() -> XcodeRun {
        XcodeRun {
            opened: PathBuf::from("Pricing.xcodeproj"),
            scheme: "Pricing".to_owned(),
            platform: Platform::MacOs,
            modules: Vec::new(),
            outside: Vec::new(),
        }
    }

    /// The probes go after the test target's first file, in the copy; when that file isn't in the
    /// project, or its package is gone, the build says so before Xcode is asked for one.
    #[test]
    fn a_build_writes_only_in_its_copy() {
        let (held, project, found) = crate::run::parts::sample::pricing();
        let none = std::collections::BTreeSet::new();
        let build = |project: &Project<Swift>| {
            let writes = crate::run::parts::Writes {
                live: &none,
                recorders: &none,
            };
            let built = build(project, &found, writes, &|_| {}, &xcode());
            built.err().map(|failure| failure.to_string())
        };
        let mut gone = project.clone();
        gone.workspace = held.path().join("gone");
        assert!(build(&gone).is_some());
        std::fs::write(held.path().join("T.swift"), "").unwrap_or_else(|e| panic!("{e}"));
        let mut outside = project.clone();
        outside.ext.tests[0].sources = vec![PathBuf::from("../T.swift")];
        assert!(build(&outside).is_some_and(|said| said.contains("isn't in mutastic's copy")));

        let copy = project.copy_dir();
        let probed = with_probes(&project, &found, &xcode(), &copy)
            .unwrap_or_else(|failure| panic!("{failure}"));
        let first = "Tests/PricingTests/PricingTests.swift";
        let read = |directory: &Path| {
            std::fs::read_to_string(directory.join(first)).unwrap_or_else(|e| panic!("{e}"))
        };
        let tests = read(&project.workspace);
        assert_eq!(probed.len(), 1);
        assert_eq!(probed[0].shown, first);
        assert_eq!(probed[0].original.as_deref(), Some(tests.as_str()));
        let written = read(&copy);
        assert!(written.starts_with(&tests) && written.contains(PROBES_MARK));
    }
}
