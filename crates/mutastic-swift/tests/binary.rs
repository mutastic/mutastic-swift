//! The test binary run without SwiftPM, on the `outcomes` fixture package built with the Swift
//! toolchain on `PATH`, as this machine's launcher starts it: directly on Linux, as CI runs it in
//! swift:6.3.3-noble, and through Xcode's tools on macOS. Without Swift this fails, as a skip would
//! have checked nothing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use mutastic_swift::runner::binary::{self, Run};
use mutastic_swift::runner::{Library, Outcome, Report, TestId};

/// The fixture package, copied and its tests built once for every test here: in Cargo's own
/// directory for tests' files, under `target`, one copy for every run, which a static's would
/// otherwise leave in the temporary directory each time (it's never dropped). The runs' own
/// directories in it are cleared first.
fn built() -> &'static (PathBuf, PathBuf) {
    static BUILT: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    BUILT.get_or_init(|| {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/outcomes");
        let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("binary-outcomes");
        for entry in std::fs::read_dir(&work).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().starts_with("run-") {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
        let package = work.join("outcomes");
        copy(&source, &package);
        let status = Command::new("swift")
            .env("TMPDIR", env!("CARGO_TARGET_TMPDIR"))
            .args(["build", "--build-tests", "--package-path"])
            .arg(&package)
            .status()
            .unwrap_or_else(|error| panic!("swift build: {error}; is Swift on PATH?"));
        assert!(status.success(), "swift build --build-tests failed");
        let bundle =
            binary::bundles_in(&package.join(".build/debug"), &["OutcomesTests".to_owned()])
                .expect("the build directory")
                .pop()
                .expect("a test bundle");
        (work, bundle)
    })
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a directory to copy into");
    for entry in std::fs::read_dir(from).expect("the fixture") {
        let entry = entry.expect("an entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("its type").is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("a copy");
        }
    }
}

fn run(tests: &[(Library, &str)]) -> Report {
    run_within(tests, None)
}

fn run_within(tests: &[(Library, &str)], limit: Option<Duration>) -> Report {
    let (work, bundle) = built();
    // Each run its own directory: the tests run side by side, each writing its own event stream.
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let scratch = work.join(format!("run-{}", RUNS.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&scratch).expect("scratch");
    let run = Run {
        tests: tests
            .iter()
            .map(|(library, id)| TestId {
                library: *library,
                id: (*id).to_owned(),
            })
            .collect(),
        environment: Vec::new(),
        limit,
        launcher: binary::Launcher::here().unwrap_or_else(|error| panic!("{error}")),
        serial: false,
    };
    binary::run(bundle, &run, &scratch, &scratch).expect("a run")
}

fn outcome<'a>(report: &'a Report, id: &str) -> &'a Outcome {
    &report
        .results
        .iter()
        .find(|result| result.test.id.starts_with(id))
        .unwrap_or_else(|| panic!("{id} in {:?}", report.results))
        .outcome
}

#[test]
fn swift_testing_tests_are_selected_and_read_from_the_stream() {
    let report = run(&[
        (
            Library::SwiftTesting,
            "OutcomesTests.Outcomes/passes()/SwiftTestingOutcomes.swift:5:4",
        ),
        (
            Library::SwiftTesting,
            "OutcomesTests.Outcomes/fails()/SwiftTestingOutcomes.swift:6:4",
        ),
    ]);
    assert!(report.ended);
    assert_eq!(report.results.len(), 2, "{:?}", report.results);
    assert_eq!(
        outcome(&report, "OutcomesTests.Outcomes/passes()"),
        &Outcome::Passed
    );
    assert!(matches!(
        outcome(&report, "OutcomesTests.Outcomes/fails()"),
        Outcome::Failed { .. }
    ));
}

/// A Swift Testing test is listed with the name its code gives it to be shown by, as the code
/// gives it, for a catch to name it by (decision 83); one that gives none, and XCTest's, have
/// none.
#[test]
fn a_swift_testing_test_is_listed_with_the_name_its_code_shows() {
    let (work, bundle) = built();
    let launcher = binary::Launcher::here().unwrap_or_else(|error| panic!("{error}"));
    let listed = |library, scratch: &str| {
        binary::list(&launcher, bundle, library, &work.join(scratch))
            .unwrap_or_else(|error| panic!("{error}"))
    };
    let swift_testing = listed(Library::SwiftTesting, "list-named");
    let named = |id: &str| {
        swift_testing
            .iter()
            .find(|test| test.name.starts_with(id))
            .unwrap_or_else(|| panic!("{id} isn't listed: {swift_testing:?}"))
            .display_name
            .clone()
    };
    assert_eq!(
        named("OutcomesTests.Named/doubles()"),
        Some("twice \u{202E}doubles".to_owned())
    );
    assert_eq!(named("OutcomesTests.Outcomes/passes()"), None);
    let xctest = listed(Library::XCTest, "list-named-xctest");
    assert!(!xctest.is_empty());
    assert!(xctest.iter().all(|test| test.display_name.is_none()));
}

/// A test that hits its known issue passed, as Swift Testing counts it, so it can catch a mutant;
/// one whose known issue never happened failed.
#[test]
fn a_known_issue_is_read_as_swift_testing_counts_it() {
    let report = run(&[
        (
            Library::SwiftTesting,
            "OutcomesTests.KnownIssues/recorded()/KnownIssues.swift:9:4",
        ),
        (
            Library::SwiftTesting,
            "OutcomesTests.KnownIssues/notRecorded()/KnownIssues.swift:16:4",
        ),
    ]);
    assert!(report.ended);
    assert_eq!(report.results.len(), 2, "{:?}", report.results);
    assert_eq!(
        outcome(&report, "OutcomesTests.KnownIssues/recorded()"),
        &Outcome::Passed
    );
    assert!(matches!(
        outcome(&report, "OutcomesTests.KnownIssues/notRecorded()"),
        Outcome::Failed { .. }
    ));
}

#[test]
fn xctest_tests_are_selected_and_read_from_stdout() {
    let report = run(&[
        (Library::XCTest, "OutcomesTests.XCTestOutcomes/testPasses"),
        (Library::XCTest, "OutcomesTests.XCTestOutcomes/testFails"),
    ]);
    assert!(report.ended);
    assert_eq!(report.results.len(), 2, "{:?}", report.results);
    assert_eq!(
        outcome(&report, "OutcomesTests.XCTestOutcomes/testPasses"),
        &Outcome::Passed
    );
    assert!(matches!(
        outcome(&report, "OutcomesTests.XCTestOutcomes/testFails"),
        Outcome::Failed { .. }
    ));
}

#[test]
fn a_trap_ends_the_run_with_its_test_unfinished() {
    let report = run(&[(
        Library::SwiftTesting,
        "OutcomesTests.Crashing/traps()/SwiftTestingOutcomes.swift:12:4",
    )]);
    assert!(report.crashed());
    assert_eq!(report.unfinished().count(), 1);
}

#[test]
fn crash_blame_names_the_test_that_traps_and_keeps_the_others_results() {
    let selected = [
        (
            Library::SwiftTesting,
            "OutcomesTests.Outcomes/passes()/SwiftTestingOutcomes.swift:5:4",
        ),
        (
            Library::SwiftTesting,
            "OutcomesTests.Crashing/traps()/SwiftTestingOutcomes.swift:12:4",
        ),
    ];
    let crashed = run(&selected);
    assert!(crashed.crashed());
    let tests: Vec<TestId> = selected
        .iter()
        .map(|(library, id)| TestId {
            library: *library,
            id: (*id).to_owned(),
        })
        .collect();
    let blamed = mutastic_swift::runner::blame::blame(&tests, &crashed, |test| {
        Ok(run(&[(test.library, test.id.as_str())]))
    })
    .unwrap_or_else(|error| panic!("{error}"));
    let crashers: Vec<_> = blamed.crashers().map(|test| test.id.as_str()).collect();
    assert_eq!(crashers, [selected[1].1]);
    assert_eq!(blamed.results[0].outcome, Outcome::Passed);
}

#[test]
fn each_test_that_ends_says_how_long_it_took() {
    let report = run(&[
        (
            Library::SwiftTesting,
            "OutcomesTests.Outcomes/passes()/SwiftTestingOutcomes.swift:5:4",
        ),
        (Library::XCTest, "OutcomesTests.XCTestOutcomes/testPasses"),
    ]);
    assert_eq!(report.results.len(), 2, "{:?}", report.results);
    for result in &report.results {
        let took = result
            .took
            .unwrap_or_else(|| panic!("{result:?} without a time"));
        assert!(took < Duration::from_secs(5), "{result:?}");
    }
}

#[test]
fn a_run_past_its_limit_is_killed_and_its_running_tests_timed_out() {
    let limit = Duration::from_secs(2);
    // Built first, so the build, once for every test, isn't timed as the run; and launched once,
    // warm, as macOS scans a new binary the first time it starts (the survey's B3), which on CI's
    // Mac took past the limit before XCTest's test had started, so none was there to time out.
    built();
    run(&[
        (
            Library::SwiftTesting,
            "OutcomesTests.Outcomes/passes()/SwiftTestingOutcomes.swift:5:4",
        ),
        (Library::XCTest, "OutcomesTests.XCTestOutcomes/testPasses"),
    ]);
    for hanging in [
        (
            Library::SwiftTesting,
            "OutcomesTests.Hanging/hangs()/Hanging.swift:7:4",
        ),
        (Library::XCTest, "OutcomesTests.XCTestHanging/testHangs"),
    ] {
        let started = Instant::now();
        let report = run_within(&[hanging], Some(limit));
        assert!(
            started.elapsed() < limit * 5,
            "killed late: {:?}",
            started.elapsed()
        );
        assert!(report.timed_out && !report.crashed(), "{report:?}");
        assert_eq!(outcome(&report, hanging.1), &Outcome::TimedOut);
    }
}

/// Each library runs the tests it's given: a launcher that starts a library and runs none of its
/// tests (as Xcode's helper does when asked for XCTest) would read as every mutant missed.
#[test]
fn each_library_runs_at_least_the_test_it_is_given() {
    let report = run(&[
        (
            Library::SwiftTesting,
            "OutcomesTests.Outcomes/passes()/SwiftTestingOutcomes.swift:5:4",
        ),
        (Library::XCTest, "OutcomesTests.XCTestOutcomes/testPasses"),
    ]);
    for library in [Library::SwiftTesting, Library::XCTest] {
        let passed = report
            .results
            .iter()
            .filter(|result| result.test.library == library && result.outcome == Outcome::Passed)
            .count();
        assert_eq!(passed, 1, "{library:?} in {report:?}");
    }
}

/// A test in an XCTest class declared inside another type is listed by its Swift name and runs
/// by the name it's listed under, as one at the top level does. On macOS XCTest finds such a
/// class only by its runtime name, `_TtCC13OutcomesTests5Outer5Inner`: run by its Swift name,
/// none of them ran, and every mutant they reach read as one no test reaches. macOS only, as
/// SwiftPM's test discovery on Linux can't build a package with a nested XCTest class.
#[cfg(target_os = "macos")]
#[test]
fn a_test_in_a_nested_xctest_class_runs_by_its_listed_name() {
    let (work, bundle) = built();
    let launcher = binary::Launcher::here().unwrap_or_else(|error| panic!("{error}"));
    let listed = binary::list(
        &launcher,
        bundle,
        Library::XCTest,
        &work.join("list-nested"),
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let nested = [
        "OutcomesTests.Outer/testOuter",
        "OutcomesTests.Outer.Inner/testInner",
        "OutcomesTests.Outer.Inner.Deeper/testDeeper",
        "OutcomesTests.Holder.InStruct/testInStruct",
        "OutcomesTests.Space.InEnum/testInEnum",
        "OutcomesTests.Space.InExtension/testInExtension",
        "OutcomesTests.Café.Crème/testAccented",
        "OutcomesTests.Renamed/testRenamed",
        "OutcomesTests.Renamed.Inner/testRenamedInner",
    ];
    for display in nested {
        let test = listed
            .iter()
            .find(|test| test.display == display)
            .unwrap_or_else(|| panic!("{display} isn't listed: {listed:?}"));
        let report = run(&[(Library::XCTest, test.name.as_str())]);
        assert!(report.ended, "{display}: {report:?}");
        assert_eq!(report.results.len(), 1, "{display}: {report:?}");
        assert_eq!(report.results[0].test.id, test.name, "{display}");
        assert_eq!(report.results[0].outcome, Outcome::Passed, "{display}");
    }
}

/// A test in a private XCTest class is listed with a name that's the same from run to run, and
/// runs by the name it's listed under. The listing gives such a class with the address of the
/// context it's private to, which moves from run to run, so selected by it none of them ran, and
/// every mutant they reach read as one no test reaches. Two private classes by one name in two
/// files can't be told apart, so neither is listed. macOS only, as SwiftPM's test discovery on
/// Linux skips a private XCTest class.
#[cfg(target_os = "macos")]
#[test]
fn a_test_in_a_private_xctest_class_runs_by_its_listed_name() {
    let (work, bundle) = built();
    let launcher = binary::Launcher::here().unwrap_or_else(|error| panic!("{error}"));
    let listed = binary::list(
        &launcher,
        bundle,
        Library::XCTest,
        &work.join("list-private"),
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let private = [
        "OutcomesTests.Hidden/testHidden",
        "OutcomesTests.FileHidden/testFileHidden",
        "OutcomesTests.Keeper/testKeeper",
        "OutcomesTests.Keeper.Kept/testKept",
    ];
    for display in private {
        let test = listed
            .iter()
            .find(|test| test.display == display)
            .unwrap_or_else(|| panic!("{display} isn't listed: {listed:?}"));
        let report = run(&[(Library::XCTest, test.name.as_str())]);
        assert_eq!(report.results.len(), 1, "{display}: {report:?}");
        assert_eq!(report.results[0].test.id, test.name, "{display}");
        assert_eq!(report.results[0].outcome, Outcome::Passed, "{display}");
    }
    let unstable: Vec<_> = listed
        .iter()
        .filter(|test| test.display.contains("unknown context") || test.display.contains("Twin"))
        .collect();
    assert!(unstable.is_empty(), "{unstable:?}");
}
