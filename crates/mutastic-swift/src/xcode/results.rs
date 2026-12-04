//! What a run's result bundle says, as `xcrun xcresulttool get test-results tests` and `… summary`
//! print it: each test's result, in the runner's own words, and the run's counts.
//!
//! A test is named as `-only-testing` takes it, `Target/Suite/test()`, from the path of its
//! `nodeIdentifierURL` after the test plan's name. That URL is also where its library shows:
//! Swift Testing's keeps its function's parentheses and XCTest's never has them, where
//! `nodeIdentifier` and `-enumerate-tests` give XCTest's methods `()` too (recorded with Xcode
//! 26.6: `tests/fixtures/xcode-runs`).
//!
//! A known issue, Swift Testing's `withKnownIssue`, is Xcode's "Expected Failure": the test passed
//! (the survey's B1). A crash is the test's own: Xcode names the test that crashed, restarts the
//! bundle, and goes on.

use std::time::Duration;

use serde_json::Value;

use crate::runner::{Library, Outcome, Report, TestId, TestResult};

/// The run's counts, from `… summary`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    pub total: u64,
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
    /// Tests that passed with a known issue.
    pub expected_failures: u64,
}

impl Summary {
    /// The counts `text`, the summary's JSON, holds.
    pub fn read(text: &str) -> Result<Self, String> {
        let summary: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
        let count = |key: &str| summary[key].as_u64();
        Ok(Self {
            total: count("totalTestCount").ok_or("it has no totalTestCount")?,
            passed: count("passedTests").unwrap_or_default(),
            failed: count("failedTests").unwrap_or_default(),
            skipped: count("skippedTests").unwrap_or_default(),
            expected_failures: count("expectedFailures").unwrap_or_default(),
        })
    }
}

/// Each test the tests JSON `text` holds, as the runner's report: one that ran to its end, as a
/// run whose bundle can be read did.
pub fn report(text: &str) -> Result<Report, String> {
    let tests: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let nodes = tests["testNodes"].as_array().ok_or("it has no testNodes")?;
    let mut results = Vec::new();
    for node in nodes {
        collect(node, &mut results);
    }
    Ok(Report {
        results,
        ended: true,
        timed_out: false,
        signal: None,
    })
}

/// The test cases under `node`, at any depth, in order.
/// Each test the bundle names by a display name of its own, as Swift Testing prints it while it
/// runs: the name, and the test's identifier.
pub fn display_names(text: &str) -> Vec<(String, String)> {
    let Ok(tests) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let mut named = Vec::new();
    for node in tests["testNodes"].as_array().into_iter().flatten() {
        named_in(node, &mut named);
    }
    named
}

fn named_in(node: &Value, named: &mut Vec<(String, String)>) {
    if node["nodeType"].as_str() == Some("Test Case") {
        let url = node["nodeIdentifierURL"].as_str().unwrap_or_default();
        if let (Some(name), Some((Library::SwiftTesting, id))) =
            (node["name"].as_str(), identified(url))
            && !id.ends_with(&format!("/{name}"))
        {
            named.push((name.to_owned(), id));
        }
        return;
    }
    for child in node["children"].as_array().into_iter().flatten() {
        named_in(child, named);
    }
}

fn collect(node: &Value, results: &mut Vec<TestResult>) {
    if node["nodeType"].as_str() == Some("Test Case") {
        if let Some(result) = test_case(node) {
            results.push(result);
        }
        return;
    }
    for child in node["children"].as_array().into_iter().flatten() {
        collect(child, results);
    }
}

fn test_case(node: &Value) -> Option<TestResult> {
    let url = node["nodeIdentifierURL"].as_str()?;
    let (library, id) = identified(url)?;
    let messages: Vec<String> = node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|child| child["nodeType"].as_str() == Some("Failure Message"))
        .filter_map(|child| child["name"].as_str())
        .map(str::to_owned)
        .collect();
    let outcome = match node["result"].as_str()? {
        "Passed" | "Expected Failure" => Outcome::Passed,
        "Skipped" => Outcome::Skipped {
            reason: messages.first().map(|message| skip_reason(message)),
        },
        _ if messages.iter().any(|message| is_crash(message)) => Outcome::Crashed,
        _ => Outcome::Failed { issues: messages },
    };
    Some(TestResult {
        test: TestId { library, id },
        outcome,
        took: node["durationInSeconds"]
            .as_f64()
            .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
            .map(Duration::from_secs_f64),
    })
}

/// A test's library and `-only-testing` identifier, from its URL:
/// `test://com.apple.xcode/Plan/Target/Suite/test()` is Swift Testing's `Target/Suite/test()`.
pub fn identified(url: &str) -> Option<(Library, String)> {
    let path = url.strip_prefix("test://")?;
    let mut parts = path.splitn(3, '/');
    let _host = parts.next()?;
    let _plan = parts.next()?;
    let id = parts.next()?.to_owned();
    let library = if id.ends_with(')') {
        Library::SwiftTesting
    } else {
        Library::XCTest
    };
    Some((library, id))
}

/// Xcode's words for a crash, XCTest's `Test crashed with signal trap.` and Swift Testing's
/// `Crash: xctest at Suite.test()`.
fn is_crash(message: &str) -> bool {
    message.starts_with("Crash: ") || message.starts_with("Test crashed with signal")
}

/// `not yet`, from XCTest's `Test skipped - not yet` or Swift Testing's `Test skipped: not yet`.
fn skip_reason(message: &str) -> String {
    message
        .strip_prefix("Test skipped - ")
        .or_else(|| message.strip_prefix("Test skipped: "))
        .unwrap_or(message)
        .to_owned()
}

/// Whether a run of `selected` tests ran them, or why not: `-only-testing` with a name it doesn't
/// match runs nothing, and xcodebuild says it succeeded (the survey's A2), so a run that ran no test,
/// or none of one it was given, is the runner failing, never every mutant missed.
pub fn ran(summary: &Summary, report: &Report, selected: &[String]) -> Result<(), String> {
    if summary.total == 0 && !selected.is_empty() {
        return Err(format!(
            "xcodebuild ran none of the {} {} it was given, and said it succeeded: {}",
            selected.len(),
            if selected.len() == 1 { "test" } else { "tests" },
            selected.join(", ")
        ));
    }
    let missing: Vec<&str> = selected
        .iter()
        .filter(|id| !report.results.iter().any(|result| &result.test.id == *id))
        .map(String::as_str)
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "xcodebuild didn't run {}, which it was given",
            missing.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tests_library_and_name_come_from_its_url() {
        assert_eq!(
            identified("test://com.apple.xcode/Outcomes/OutcomesTests/OutcomesSwiftTests/passes()"),
            Some((
                Library::SwiftTesting,
                "OutcomesTests/OutcomesSwiftTests/passes()".to_owned()
            ))
        );
        assert_eq!(
            identified("test://com.apple.xcode/Kingfisher/KingfisherTests/ImageCacheTests/testA"),
            Some((
                Library::XCTest,
                "KingfisherTests/ImageCacheTests/testA".to_owned()
            ))
        );
        assert_eq!(identified("https://example.com/a"), None);
    }

    #[test]
    fn a_swift_testing_tests_display_name_is_kept_with_its_identifier() {
        let text = r#"{"testNodes": [{"nodeType": "Test Plan", "children": [
            {"nodeType": "Test Case", "name": "Pays in full",
             "nodeIdentifierURL": "test://com.apple.xcode/App/AppTests/Checkout/paysInFull()"},
            {"nodeType": "Test Case", "name": "roundsDown()",
             "nodeIdentifierURL": "test://com.apple.xcode/App/AppTests/Checkout/roundsDown()"},
            {"nodeType": "Test Case", "name": "testTotals",
             "nodeIdentifierURL": "test://com.apple.xcode/App/AppTests/CheckoutTests/testTotals"}
        ]}]}"#;
        assert_eq!(
            display_names(text),
            [(
                "Pays in full".to_owned(),
                "AppTests/Checkout/paysInFull()".to_owned()
            )]
        );
    }

    #[test]
    fn a_skips_reason_is_its_own_words() {
        assert_eq!(skip_reason("Test skipped - not yet"), "not yet");
        assert_eq!(skip_reason("Test skipped: not yet"), "not yet");
        assert!(is_crash("Test crashed with signal trap."));
        assert!(is_crash("Crash: xctest at OutcomesSwiftTests.crashes()"));
        assert!(!is_crash("Expectation failed: 1 == 2"));
    }
}
