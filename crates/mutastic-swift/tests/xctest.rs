//! XCTest's results, read from real runs in swift:6.3.3-noble (`tests/fixtures/README.md`): the
//! `--parallel` xUnit file, and what XCTest prints when the test binary is run directly.

use mutastic_swift::runner::xctest::{read_stdout, read_xunit};
use mutastic_swift::runner::{Library, Outcome, Report};

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/xctest/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn outcome<'a>(report: &'a Report, test: &str) -> &'a Outcome {
    let found: Vec<_> = report
        .results
        .iter()
        .filter(|result| result.test.id == test)
        .collect();
    assert_eq!(found.len(), 1, "{test} in {:?}", report.results);
    &found[0].outcome
}

#[test]
fn the_parallel_xunit_file_names_each_test_with_its_module() {
    let report = read_xunit(&fixture("outcomes-parallel.xml"));
    assert!(report.ended);
    assert_eq!(
        outcome(&report, "OutcomesTests.XCTestOutcomes/testPasses"),
        &Outcome::Passed
    );
    assert_eq!(
        outcome(&report, "OutcomesTests.XCTestOutcomes/testFails"),
        &Outcome::Failed {
            issues: vec!["failure".to_owned()]
        }
    );
    // The file has no word for a skip: a skipped test is in it as passed.
    assert_eq!(
        outcome(&report, "OutcomesTests.XCTestOutcomes/testSkipped"),
        &Outcome::Passed
    );
    assert!(
        report
            .results
            .iter()
            .all(|r| r.test.library == Library::XCTest)
    );
}

#[test]
fn real_projects_xunit_files_read_whole() {
    for (project, cases) in [
        ("swift-nio-parallel.xml", 278),
        ("swift-collections-parallel.xml", 142),
        ("swift-algorithms-parallel.xml", 12),
    ] {
        let report = read_xunit(&fixture(project));
        assert!(report.ended, "{project}");
        assert_eq!(report.results.len(), cases, "{project}");
        assert!(report.failed().next().is_none(), "{project}");
    }
}

#[test]
fn an_xunit_file_cut_off_is_a_run_that_didnt_end() {
    let whole = fixture("swift-nio-parallel.xml");
    let report = read_xunit(&whole[..whole.len() / 2]);
    assert!(report.crashed());
    assert!(report.results.len() < 278);
}

#[test]
fn a_skip_a_failure_and_its_message_are_read_from_stdout() {
    let report = read_stdout(&fixture("outcomes-direct.txt"));
    assert!(report.ended);
    assert_eq!(
        outcome(&report, "XCTestOutcomes/testPasses"),
        &Outcome::Passed
    );
    assert_eq!(
        outcome(&report, "XCTestOutcomes/testFails"),
        &Outcome::Failed {
            issues: vec![r#"XCTAssertEqual failed: ("4") is not equal to ("5")"#.to_owned()]
        }
    );
    assert_eq!(
        outcome(&report, "XCTestOutcomes/testSkipped"),
        &Outcome::Skipped { reason: None }
    );
}

#[test]
fn a_trap_leaves_the_test_it_was_in_unfinished() {
    let report = read_stdout(&fixture("outcomes-crash.txt"));
    assert!(report.crashed());
    let unfinished: Vec<_> = report.unfinished().map(|test| test.id.as_str()).collect();
    assert_eq!(unfinished, ["XCTestCrash/testTraps"]);
}

#[test]
fn a_swift_testing_run_s_executed_0_tests_is_no_xctest_result() {
    let report = read_stdout(&fixture("swift-log-swift-test.txt"));
    assert!(report.results.is_empty(), "{:?}", report.results);
    assert!(!report.started_any());
}

#[test]
fn macos_names_a_test_with_its_module() {
    let report = read_stdout(
        "Test Suite 'All tests' started at 2026-11-28 10:00:00.000\n\
         Test Case '-[OutcomesTests.XCTestOutcomes testPasses]' started.\n\
         Test Case '-[OutcomesTests.XCTestOutcomes testPasses]' passed (0.001 seconds).\n\
         Test Suite 'All tests' passed at 2026-11-28 10:00:00.002.\n",
    );
    assert!(report.ended);
    assert_eq!(
        outcome(&report, "OutcomesTests.XCTestOutcomes/testPasses"),
        &Outcome::Passed
    );
}

#[test]
fn entities_in_a_failure_message_are_decoded() {
    let report = read_xunit(
        r#"<testsuites><testsuite><testcase classname="M.C" name="testX" time="0.1"><failure message="a &lt; b &amp;&amp; &#x27;c&#39;"></failure></testcase></testsuite></testsuites>"#,
    );
    assert_eq!(
        outcome(&report, "M.C/testX"),
        &Outcome::Failed {
            issues: vec!["a < b && 'c'".to_owned()]
        }
    );
}
