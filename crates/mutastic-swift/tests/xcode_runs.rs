//! What Xcode's tools print, read from runs recorded on a Mac with Xcode 26.6
//! (`tests/fixtures/xcode-runs`, its README and each folder's saying what made each file): our own
//! project's tests of each kind in both libraries, Kingfisher's, an iOS app's on a simulator, and a
//! build that failed.

use std::path::{Path, PathBuf};

use mutastic_swift::project::xcode::pbxproj::XcodeVersion;
use mutastic_swift::project::xcode::{self, Xcode};
use mutastic_swift::runner::{Library, Outcome, Report};
use mutastic_swift::xcode::printed::{self, Said, Started};
use mutastic_swift::xcode::results::{self, Summary};
use mutastic_swift::xcode::xcodebuild::Test;

fn recorded(path: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/xcode-runs")
        .join(path);
    std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()))
}

fn report(path: &str) -> Report {
    results::report(&recorded(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn summary(path: &str) -> Summary {
    Summary::read(&recorded(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn outcome<'a>(report: &'a Report, id: &str) -> &'a Outcome {
    &report
        .results
        .iter()
        .find(|result| result.test.id == id)
        .unwrap_or_else(|| panic!("no {id} in {:?}", report.results))
        .outcome
}

#[test]
fn each_tests_result_is_read_in_the_runners_words() {
    let run = report("outcomes-xcode/R1-tests.json");
    assert_eq!(run.results.len(), 7, "{:?}", run.results);
    let xctest = "OutcomesTests/OutcomesXCTests/";
    let swift = "OutcomesTests/OutcomesSwiftTests/";
    assert_eq!(
        outcome(&run, &format!("{xctest}testPasses")),
        &Outcome::Passed
    );
    assert_eq!(
        outcome(&run, &format!("{xctest}testFails")),
        &Outcome::Failed {
            issues: vec![
                "OutcomesXCTests.swift:6: XCTAssertEqual failed: (\"1\") is not equal to (\"2\")"
                    .to_owned()
            ]
        }
    );
    assert_eq!(
        outcome(&run, &format!("{xctest}testSkipped")),
        &Outcome::Skipped {
            reason: Some("not yet".to_owned())
        }
    );
    assert_eq!(outcome(&run, &format!("{swift}passes()")), &Outcome::Passed);
    assert!(matches!(
        outcome(&run, &format!("{swift}fails()")),
        Outcome::Failed { issues } if issues == &["OutcomesSwiftTests.swift:6: Expectation failed: 1 == 2"]
    ));
    assert_eq!(
        outcome(&run, &format!("{swift}skipped()")),
        &Outcome::Skipped {
            reason: Some("not yet".to_owned())
        }
    );
    // A known issue is no catch (B1): the test passed.
    assert_eq!(
        outcome(&run, &format!("{swift}knownIssue()")),
        &Outcome::Passed
    );
    for result in &run.results {
        let library = if result.test.id.starts_with(swift) {
            Library::SwiftTesting
        } else {
            Library::XCTest
        };
        assert_eq!(result.test.library, library, "{:?}", result.test);
        assert!(result.took.is_some(), "{:?}", result.test);
    }
    let counts = summary("outcomes-xcode/R1-summary.json");
    assert_eq!(
        (
            counts.total,
            counts.passed,
            counts.failed,
            counts.skipped,
            counts.expected_failures
        ),
        (7, 2, 2, 2, 1)
    );
}

#[test]
fn a_crash_is_the_crashing_tests_in_either_library() {
    for (name, id, restarts) in [
        (
            "crash-xctest",
            "OutcomesTests/OutcomesXCTests/testCrashes",
            1,
        ),
        (
            "crash-swift-testing",
            "OutcomesTests/OutcomesSwiftTests/crashes()",
            2,
        ),
    ] {
        let run = report(&format!("outcomes-xcode/{name}.tests.json"));
        assert_eq!(outcome(&run, id), &Outcome::Crashed, "{name}");
        assert_eq!(
            summary(&format!("outcomes-xcode/{name}.summary.json")).failed,
            1
        );
        let said = printed::read(
            &recorded(&format!("outcomes-xcode/{name}.txt")),
            &recorded(&format!("outcomes-xcode/{name}.stderr.txt")),
        );
        assert!(said.restarts >= restarts, "{name}: {said:?}");
        assert_eq!(said.said, Some(Said::Failed), "{name}");
    }
}

#[test]
fn a_selected_test_that_never_ran_is_the_runner_failing() {
    // Without `()`, `-only-testing` selects no Swift Testing test and xcodebuild says it
    // succeeded (A2), on a Mac and on a simulator alike.
    let selected = ["OutcomesTests/OutcomesSwiftTests/passes()".to_owned()];
    for (run, given) in [
        (
            "outcomes-xcode/a2-no-parens",
            "OutcomesTests/OutcomesSwiftTests/passes",
        ),
        (
            "clean-architecture-swiftui/a2-no-parens",
            "UnitTests/RefreshCountriesListTests/happyPath",
        ),
    ] {
        let counts = summary(&format!("{run}.summary.json"));
        assert_eq!(counts.total, 0, "{run}");
        let said = printed::read(
            &recorded(&format!("{run}.txt")),
            &recorded(&format!("{run}.stderr.txt")),
        );
        assert_eq!(said.said, Some(Said::Succeeded), "{run}");
        let why = results::ran(&counts, &Report::default(), &[given.to_owned()])
            .err()
            .unwrap_or_default();
        assert!(
            why.starts_with("xcodebuild ran none of the 1 test it was given"),
            "{why}"
        );
    }
    let counts = summary("outcomes-xcode/a2-parens.summary.json");
    assert_eq!(counts.total, 1);
    let run = report("outcomes-xcode/R1-tests.json");
    assert_eq!(results::ran(&counts, &run, &selected), Ok(()));
    let missing = results::ran(&counts, &Report::default(), &selected)
        .err()
        .unwrap_or_default();
    assert!(missing.starts_with("xcodebuild didn't run OutcomesTests/OutcomesSwiftTests/passes()"));
    assert_eq!(
        summary("clean-architecture-swiftui/a2-parens.summary.json").total,
        1
    );
}

/// Each test the enumeration lists, named as `-only-testing` takes it from its library, is the
/// test the run's results name: XCTest's methods, listed with `()`, without them.
#[test]
fn an_enumerated_test_is_named_as_its_run_names_it() {
    let run = report("kingfisher/image-cache.tests.json");
    assert_eq!(run.results.len(), 61);
    assert_eq!(summary("kingfisher/image-cache.summary.json").total, 61);
    let enumerated: serde_json::Value =
        serde_json::from_str(&recorded("kingfisher/enumerate.json"))
            .unwrap_or_else(|error| panic!("{error}"));
    let mut listed = Vec::new();
    collect(&enumerated["values"], &mut Vec::new(), &mut listed);
    let mut matched = 0;
    for (target, class, name) in &listed {
        let id = format!("{target}/{class}/{}", name.trim_end_matches("()"));
        let Some(result) = run.results.iter().find(|result| result.test.id == id) else {
            continue;
        };
        let test = Test {
            target: target.clone(),
            suites: vec![class.clone()],
            name: name.clone(),
            library: result.test.library,
        };
        assert_eq!(test.identifier(), result.test.id);
        assert_eq!(result.test.library, Library::XCTest);
        matched += 1;
    }
    assert_eq!(matched, 61, "{listed:?}");
    assert!(listed.iter().all(|(_, _, name)| name.ends_with("()")));
}

/// The enumeration's tests, as (target, class, name).
fn collect(
    node: &serde_json::Value,
    path: &mut Vec<String>,
    found: &mut Vec<(String, String, String)>,
) {
    if let Some(nodes) = node.as_array() {
        for child in nodes {
            collect(child, path, found);
        }
        return;
    }
    let name = node["name"].as_str().unwrap_or_default().to_owned();
    match node["kind"].as_str() {
        Some("test") => {
            if let [.., target, class] = path.as_slice() {
                found.push((target.clone(), class.clone(), name));
            }
        }
        Some("target" | "class") => {
            path.push(name);
            collect(&node["children"], path, found);
            path.pop();
        }
        _ => collect(&node["children"], path, found),
    }
}

#[test]
fn a_run_that_passed_says_so_and_leaves_no_test_unfinished() {
    let said = printed::read(
        &recorded("kingfisher/image-cache.txt"),
        &recorded("kingfisher/image-cache.stderr.txt"),
    );
    assert_eq!(said.said, Some(Said::Succeeded));
    assert_eq!(said.restarts, 0);
    assert_eq!(said.unfinished, Vec::<Started>::new());
}

#[test]
fn a_failed_build_of_a_project_a_newer_xcode_saved_is_named_as_that() {
    let said = printed::read(
        &recorded("rectangle/build-for-testing.txt"),
        &recorded("rectangle/build-for-testing.stderr.txt"),
    );
    assert_eq!(said.said, Some(Said::BuildFailed));
    let installed = XcodeVersion::of_xcodebuild(
        recorded("listings/xcodebuild-version.txt")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n")
            .as_str(),
    )
    .unwrap_or_else(|| panic!("no version"));
    assert_eq!(installed.to_string(), "26.6");
    let project: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xcode/rectangle");
    let rectangle = Xcode::read(&xcode::open(&project).unwrap_or_else(|| panic!("no project")))
        .unwrap_or_else(|error| panic!("{error}"));
    let found = rectangle
        .scheme("Rectangle")
        .unwrap_or_else(|| panic!("no scheme"));
    let why = xcode::too_old(rectangle.saved_by(found), installed).unwrap_or_default();
    assert!(
        why.contains("Xcode 27.0, newer than this Mac's Xcode 26.6"),
        "{why}"
    );
}

/// An iOS run's simulator is an iPhone of the newest iOS the Mac has, as `simctl` lists them.
#[test]
fn an_ios_runs_simulator_is_an_iphone_of_the_newest_ios() {
    let chosen = mutastic_swift::xcode::simulators::choose(&recorded(
        "clean-architecture-swiftui/simctl-devices.json",
    ))
    .unwrap_or_else(|| panic!("no simulator"));
    assert_eq!(chosen.os, "26.5");
    assert!(chosen.name.starts_with("iPhone"), "{chosen:?}");
    assert_eq!(chosen.udid.len(), 36, "{chosen:?}");
}
