//! Swift Testing's event stream, read from real runs: `swift test` in swift:6.3.3-noble, as
//! `tests/fixtures/README.md` says how. `outcomes` is a package with a test of each kind.

use mutastic_swift::runner::swift_testing::{self, Unreadable};
use mutastic_swift::runner::{Library, Outcome, Report};

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/swift-testing/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn read(name: &str) -> Report {
    swift_testing::read(&fixture(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The outcome of the test whose ID starts `Module.Suite/name`.
fn outcome<'a>(report: &'a Report, test: &str) -> &'a Outcome {
    let found: Vec<_> = report
        .results
        .iter()
        .filter(|result| result.test.id.starts_with(test))
        .collect();
    assert_eq!(found.len(), 1, "{test} in {:?}", report.results);
    &found[0].outcome
}

#[test]
fn each_outcome_is_read_in_every_version() {
    for version in 0..=2 {
        let report = read(&format!("outcomes-v{version}.jsonl"));
        assert!(report.ended, "version {version}");
        assert_eq!(
            outcome(&report, "OutcomesTests.Outcomes/passes()"),
            &Outcome::Passed
        );
        assert_eq!(
            outcome(&report, "OutcomesTests.Outcomes/fails()"),
            &Outcome::Failed {
                issues: vec!["Expectation failed: (twice(2) → 4) == 5".to_owned()]
            }
        );
        assert_eq!(
            outcome(&report, "OutcomesTests.Outcomes/skipped()"),
            &Outcome::Skipped {
                reason: Some("not yet".to_owned())
            }
        );
        assert!(matches!(
            outcome(&report, "OutcomesTests.Outcomes/parameterized(n:)"),
            Outcome::Failed { .. }
        ));
    }
}

/// A known issue that happens is a pass, as Swift Testing counts it: the test hit the issue it
/// says it has. One that doesn't happen is a failure, unless it's intermittent.
#[test]
fn a_known_issue_is_a_pass_and_one_not_recorded_a_failure() {
    for version in 0..=2 {
        let report = read(&format!("known-issues-v{version}.jsonl"));
        assert!(report.ended, "version {version}");
        for passed in ["recorded()", "thrown()", "intermittent()"] {
            assert_eq!(
                outcome(&report, &format!("OutcomesTests.KnownIssues/{passed}")),
                &Outcome::Passed,
                "{passed} in version {version}"
            );
        }
        assert_eq!(
            outcome(&report, "OutcomesTests.KnownIssues/notRecorded()"),
            &Outcome::Failed {
                issues: vec!["Known issue was not recorded".to_owned()]
            },
            "version {version}"
        );
    }
}

#[test]
fn a_suite_is_no_test() {
    let report = read("outcomes-v0.jsonl");
    assert_eq!(report.results.len(), 4, "{:?}", report.results);
    assert!(
        report
            .results
            .iter()
            .all(|result| result.test.id.contains('/'))
    );
    assert!(
        report
            .results
            .iter()
            .all(|result| result.test.library == Library::SwiftTesting)
    );
}

#[test]
fn a_trap_leaves_the_run_unended_and_names_the_test_it_was_in() {
    let report = read("outcomes-crash.jsonl");
    assert!(report.crashed());
    assert!(report.started_any());
    let unfinished: Vec<_> = report.unfinished().map(|test| test.id.as_str()).collect();
    assert_eq!(
        unfinished,
        ["OutcomesTests.Crashing/traps()/SwiftTestingOutcomes.swift:12:4"]
    );
}

#[test]
fn a_line_a_crash_cut_off_is_the_crash_not_an_error() {
    let whole = fixture("outcomes-v0.jsonl");
    let cut = &whole[..whole.len() - 40];
    let report = swift_testing::read(cut).unwrap_or_else(|error| panic!("{error}"));
    assert!(report.crashed());
    assert!(report.started_any());
}

#[test]
fn a_run_of_xctest_alone_has_no_tests_in_the_stream() {
    let report = read("swift-nio-v0.jsonl");
    assert!(report.ended);
    assert!(report.results.is_empty());
    assert!(!report.started_any());
}

/// A listing keeps the name a test's code gives it to be shown by, as a real project's
/// `@Test("…")` gives it.
#[test]
fn a_real_projects_display_names_are_listed() {
    let listed = swift_testing::listed(&fixture("swift-collections-v0.jsonl"));
    let named: Vec<&str> = listed
        .iter()
        .filter_map(|(_, name)| name.as_deref())
        .collect();
    assert_eq!(named.len(), 6, "{listed:?}");
    assert!(named.contains(&"Append to full deque fails"), "{named:?}");
}

#[test]
fn real_projects_read_whole() {
    for (project, tests) in [("swift-log-v0.jsonl", 6), ("swift-collections-v0.jsonl", 6)] {
        let report = read(project);
        assert!(report.ended, "{project}");
        assert_eq!(report.results.len(), tests, "{project}");
        assert!(
            report
                .results
                .iter()
                .all(|result| result.outcome == Outcome::Passed),
            "{project}"
        );
    }
}

#[test]
fn a_version_past_two_is_refused() {
    let stream = r#"{"kind":"event","payload":{"kind":"runStarted"},"version":3}"#;
    assert_eq!(
        swift_testing::read(stream),
        Err(Unreadable::Version {
            version: 3,
            line: 1
        })
    );
}
