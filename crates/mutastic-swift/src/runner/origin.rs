//! Where a catching test's failure came from, as `failureOrigin` says it in the events and
//! `mutation.json`, from what the test library said of each issue.
//!
//! - `assertion`: a check failed. Swift Testing's `#expect` and `#require` say `Expectation
//!   failed: …`, and `Issue.record` says `Issue recorded`; XCTest's `XCTAssert…` and `XCTUnwrap`
//!   say `XCTAssertEqual failed: …`, and `XCTFail` says `failed - …`.
//! - `unknown`: anything else, a thrown error above all. Swift Testing says `Caught error: …` at
//!   the test's line, and XCTest `threw error "…"`: neither says whether the code under test threw
//!   it or the test did, so neither is called `code` or `test`. A false origin would be worse than
//!   none.
//!
//! A trap ends the run rather than recording an issue, so it's a crash, not a catch.
//!
//! The run's output says each failed test's issues as `✘ <test>: <issue>`, one line each
//! ([`said`]), which the run's log shows and a catch is read from ([`of`]).

use super::{Outcome, Report};

/// The origin of `issue`, a failed test's first: `assertion` or `unknown`.
pub fn classify(issue: &str) -> &'static str {
    let check = issue.starts_with("Expectation failed")
        || issue == "Issue recorded"
        || (issue.starts_with("XCT") && issue.contains(" failed"))
        || issue == "failed"
        || issue.starts_with("failed - ");
    if check { "assertion" } else { "unknown" }
}

/// Each failed test's issues, a line each: `✘ PricingTests.bigOrders(): Expectation failed: …`.
pub fn said(report: &Report) -> String {
    let mut out = String::new();
    for result in &report.results {
        if let Outcome::Failed { issues } = &result.outcome {
            for issue in issues {
                let issue = issue.lines().next().unwrap_or_default();
                out.push_str(&format!("✘ {}: {issue}\n", result.test.id));
            }
        }
    }
    out
}

/// The origin of the failure of `test`, from a run's `output` as [`said`] writes it: its first
/// issue's, or `unknown` when the output says none.
pub fn of(output: &str, test: &str) -> &'static str {
    first_issue(output, test).map_or("unknown", classify)
}

/// What a catch is said to be caught with, as `killedWith` says it: `assertion` for a failed
/// check, `error: Refused()` for a thrown error, as the libraries print one, the issue itself for
/// another, and `failed` when the output says none.
pub fn caught_with(output: &str, test: &str) -> String {
    let Some(issue) = first_issue(output, test) else {
        return "failed".to_owned();
    };
    if classify(issue) == "assertion" {
        return "assertion".to_owned();
    }
    let thrown = issue.strip_prefix("Caught error: ").or_else(|| {
        issue
            .strip_prefix("threw error \"")
            .map(|error| error.strip_suffix('"').unwrap_or(error))
    });
    match thrown {
        Some(error) => format!("error: {error}"),
        None => issue.to_owned(),
    }
}

/// `test`'s first issue in a run's `output`, as [`said`] writes it.
fn first_issue<'a>(output: &'a str, test: &str) -> Option<&'a str> {
    let opening = format!("✘ {test}: ");
    output
        .lines()
        .find_map(|line| line.strip_prefix(opening.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{Library, TestId, TestResult};

    /// The messages a run of each kind of failure printed, on Swift 6.3.3.
    #[test]
    fn a_failed_check_is_an_assertion_and_a_thrown_error_isnt_known() {
        for check in [
            "Expectation failed: try! half(4) == 3",
            "Expectation failed: Optional<Int>.none → nil → nil",
            "Issue recorded",
            "XCTAssertEqual failed: (\"2\") is not equal to (\"3\")",
            "XCTUnwrap failed: expected non-nil value of type \"Int\"",
            "failed - by hand",
        ] {
            assert_eq!(classify(check), "assertion", "{check}");
        }
        for thrown in ["Caught error: Refused()", "threw error \"Refused()\""] {
            assert_eq!(classify(thrown), "unknown", "{thrown}");
        }
    }

    #[test]
    fn a_catch_is_read_from_the_issues_the_run_said() {
        let failed = |id: &str, issues: &[&str]| TestResult {
            test: TestId {
                library: Library::SwiftTesting,
                id: id.to_owned(),
            },
            outcome: Outcome::Failed {
                issues: issues.iter().map(ToString::to_string).collect(),
            },
            took: None,
        };
        let report = Report {
            results: vec![
                failed("T.thrown()", &["Caught error: Refused()"]),
                failed(
                    "T.checks()",
                    &["Expectation failed: a == b\nmore", "Issue recorded"],
                ),
            ],
            ..Report::default()
        };
        let output = said(&report);
        assert_eq!(
            output,
            "✘ T.thrown(): Caught error: Refused()\n\
             ✘ T.checks(): Expectation failed: a == b\n\
             ✘ T.checks(): Issue recorded\n"
        );
        assert_eq!(of(&output, "T.checks()"), "assertion");
        assert_eq!(of(&output, "T.thrown()"), "unknown");
        assert_eq!(of(&output, "T.other()"), "unknown");
        assert_eq!(caught_with(&output, "T.checks()"), "assertion");
        assert_eq!(caught_with(&output, "T.thrown()"), "error: Refused()");
        let xctest = "✘ M.C/testThrows: threw error \"Refused()\"\n";
        assert_eq!(caught_with(xctest, "M.C/testThrows"), "error: Refused()");
        assert_eq!(caught_with(&output, "T.other()"), "failed");
    }
}
