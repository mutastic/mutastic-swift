//! XCTest's results, which never reach Swift Testing's event stream: from the xUnit file `swift
//! test --parallel --xunit-output FILE` writes, and from what XCTest prints, for a run made without
//! `--parallel` (the test binary run directly, `xcrun xctest`).
//!
//! The xUnit file has XCTest's tests only with `--parallel`: without it, `--xunit-output` writes
//! Swift Testing's alone. It has no word for a skip, so a test XCTest skipped is in it as one that
//! passed: where a skip matters, the stdout of the same run says it.
//!
//! XCTest prints each test as it goes: `Test Case 'Class.testName' started`, then `passed`,
//! `failed` or `skipped`, with each failure's `path:line: error: Class.testName : message` between.
//! On Linux a test is `Class.testName`; on macOS `-[Module.Class testName]`. The outermost suite's
//! end, `Test Suite 'All tests' passed` (or `Selected tests`, or a bundle's), ends the run: one that
//! never prints it crashed. A run of Swift Testing alone still prints XCTest's `Executed 0 tests`,
//! which says nothing about Swift Testing's tests.

use std::collections::HashMap;
use std::time::Duration;

use super::{Library, Outcome, Report, TestId, TestResult};

/// What the `--parallel` xUnit file says: every test case in it, each as it ended. A file that
/// isn't whole (the run was killed while writing it) has no closing `</testsuites>`, and is read as
/// a run that didn't end.
pub fn read_xunit(xml: &str) -> Report {
    let mut results = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<testcase") {
        let case = &rest[start..];
        let Some(open_end) = case.find('>') else {
            break;
        };
        let attributes = &case["<testcase".len()..open_end];
        let (body, next) = if attributes.trim_end().ends_with('/') {
            ("", open_end + 1)
        } else {
            let close = case.find("</testcase>").unwrap_or(case.len());
            (
                &case[open_end + 1..close],
                (close + "</testcase>".len()).min(case.len()),
            )
        };
        if let Some(test) = xunit_test(attributes) {
            let took = attribute(attributes, "time")
                .and_then(|time| time.parse::<f64>().ok())
                .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
                .map(Duration::from_secs_f64);
            results.push(TestResult {
                test,
                outcome: xunit_outcome(body),
                took,
            });
        }
        rest = &case[next..];
    }
    Report {
        results,
        ended: xml.contains("</testsuites>"),
        timed_out: false,
        signal: None,
    }
}

/// `Module.Class/testName`, from a test case's `classname` and `name`.
fn xunit_test(attributes: &str) -> Option<TestId> {
    let class = attribute(attributes, "classname")?;
    let name = attribute(attributes, "name")?;
    Some(TestId {
        library: Library::XCTest,
        id: format!("{class}/{name}"),
    })
}

/// Failed, with each `<failure>` or `<error>`'s message; skipped for a `<skipped>`; else passed.
fn xunit_outcome(body: &str) -> Outcome {
    if body.contains("<skipped") {
        return Outcome::Skipped {
            reason: element_attribute(body, "<skipped", "message"),
        };
    }
    let issues: Vec<String> = ["<failure", "<error"]
        .iter()
        .flat_map(|tag| {
            body.match_indices(tag).map(move |(at, _)| {
                element_attribute(&body[at..], tag, "message")
                    .unwrap_or_else(|| tag.trim_start_matches('<').to_owned())
            })
        })
        .collect();
    if issues.is_empty() {
        Outcome::Passed
    } else {
        Outcome::Failed { issues }
    }
}

/// The value of `name` in the first `tag` element's attributes.
fn element_attribute(body: &str, tag: &str, name: &str) -> Option<String> {
    let start = body.find(tag)? + tag.len();
    let end = body[start..].find('>')? + start;
    attribute(&body[start..end], name)
}

/// `name="value"`'s value, its XML entities decoded.
fn attribute(attributes: &str, name: &str) -> Option<String> {
    let mut rest = attributes;
    loop {
        let at = rest.find(name)?;
        let before = rest[..at].chars().next_back();
        let after = &rest[at + name.len()..];
        if before.is_none_or(char::is_whitespace)
            && let Some(quoted) = after.trim_start().strip_prefix('=')
        {
            let quoted = quoted.trim_start();
            let quote = quoted.chars().next()?;
            let value = &quoted[1..];
            return Some(decode(&value[..value.find(quote)?]));
        }
        rest = after;
    }
}

/// `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;` and numeric references, as XML writes them.
fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let entity = &rest[at..];
        let Some(end) = entity.find(';') else {
            out.push_str(entity);
            return out;
        };
        out.push_str(&entity_text(&entity[1..end]).unwrap_or_else(|| entity[..=end].to_owned()));
        rest = &entity[end + 1..];
    }
    out.push_str(rest);
    out
}

fn entity_text(name: &str) -> Option<String> {
    let char_of = |code: u32| char::from_u32(code).map(String::from);
    match name {
        "amp" => Some("&".to_owned()),
        "lt" => Some("<".to_owned()),
        "gt" => Some(">".to_owned()),
        "quot" => Some("\"".to_owned()),
        "apos" => Some("'".to_owned()),
        _ => match name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
            Some(hex) => char_of(u32::from_str_radix(hex, 16).ok()?),
            None => char_of(name.strip_prefix('#')?.parse().ok()?),
        },
    }
}

/// What XCTest printed: each test it started, how it ended, and whether the run reached the end of
/// its outermost suite.
/// Each test a dump of XCTest's tests names, as `Module.Class/testName`: the JSON of nested
/// suites `--dump-tests-json` and `swiftpm-xctest-helper` write, whose leaves are the tests and
/// whose leaves' parents are their classes.
pub fn listed(json: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let mut tests = Vec::new();
    leaves(&value, "", &mut tests);
    tests
}

fn leaves(node: &serde_json::Value, parent: &str, tests: &mut Vec<String>) {
    let name = node["name"].as_str().unwrap_or_default();
    match node["tests"].as_array() {
        Some(children) => {
            for child in children {
                leaves(child, name, tests);
            }
        }
        None if !parent.is_empty() && !name.is_empty() => tests.push(format!("{parent}/{name}")),
        None => {}
    }
}

pub fn read_stdout(output: &str) -> Report {
    let mut reading = StdoutReading::default();
    for line in output.lines() {
        reading.take(line);
    }
    reading.report()
}

#[derive(Default)]
struct StdoutReading {
    order: Vec<String>,
    outcomes: HashMap<String, Outcome>,
    running: Option<String>,
    issues: Vec<String>,
    /// How long each test that ended took, as XCTest printed it.
    took: HashMap<String, Duration>,
    /// How deep in suites the run is, and whether the outermost has ended.
    suites: usize,
    ended: bool,
}

impl StdoutReading {
    fn take(&mut self, line: &str) {
        if let Some(rest) = line.strip_prefix("Test Suite '") {
            self.suite(rest);
        } else if let Some(rest) = line.strip_prefix("Test Case '") {
            self.case(rest);
        } else if let Some(running) = &self.running
            && let Some(issue) = issue_of(line, running)
        {
            self.issues.push(issue);
        }
    }

    fn suite(&mut self, rest: &str) {
        let Some((_, said)) = rest.split_once("' ") else {
            return;
        };
        if said.starts_with("started") {
            self.suites += 1;
        } else if said.starts_with("passed") || said.starts_with("failed") {
            self.suites = self.suites.saturating_sub(1);
            if self.suites == 0 {
                self.ended = true;
            }
        }
    }

    fn case(&mut self, rest: &str) {
        let Some((name, said)) = rest.split_once("' ") else {
            return;
        };
        let id = test_id(name);
        if said.starts_with("started") {
            self.see(&id, Outcome::Unfinished);
            self.running = Some(id);
            self.issues.clear();
            return;
        }
        let outcome = if said.starts_with("passed") {
            Outcome::Passed
        } else if said.starts_with("skipped") {
            Outcome::Skipped { reason: None }
        } else if said.starts_with("failed") {
            Outcome::Failed {
                issues: std::mem::take(&mut self.issues),
            }
        } else {
            return;
        };
        if let Some(took) = printed_time(said) {
            self.took.insert(id.clone(), took);
        }
        self.see(&id, outcome);
        self.running = None;
    }

    fn see(&mut self, id: &str, outcome: Outcome) {
        if !self.outcomes.contains_key(id) {
            self.order.push(id.to_owned());
        }
        self.outcomes.insert(id.to_owned(), outcome);
    }

    fn report(mut self) -> Report {
        let results = self
            .order
            .into_iter()
            .map(|id| {
                let outcome = self.outcomes.remove(&id).unwrap_or(Outcome::Unfinished);
                let took = self.took.remove(&id);
                TestResult {
                    test: TestId {
                        library: Library::XCTest,
                        id,
                    },
                    outcome,
                    took,
                }
            })
            .collect();
        Report {
            results,
            ended: self.ended,
            timed_out: false,
            signal: None,
        }
    }
}

/// `0.001` seconds from `passed (0.001 seconds)`, as XCTest prints a test's time.
fn printed_time(said: &str) -> Option<Duration> {
    let (_, after) = said.split_once('(')?;
    let (seconds, _) = after.split_once(" seconds")?;
    let seconds: f64 = seconds.trim().parse().ok()?;
    (seconds.is_finite() && seconds >= 0.0).then(|| Duration::from_secs_f64(seconds))
}

/// `Module.Class/testName` from macOS's `-[Module.Class testName]`; `Class/testName` from Linux's
/// `Class.testName`, which doesn't name the module.
fn test_id(name: &str) -> String {
    if let Some(inner) = name.strip_prefix("-[").and_then(|n| n.strip_suffix(']'))
        && let Some((class, test)) = inner.split_once(' ')
    {
        return format!("{class}/{test}");
    }
    match name.rsplit_once('.') {
        Some((class, test)) => format!("{class}/{test}"),
        None => name.to_owned(),
    }
}

/// The message of a failure XCTest printed for the running test: `path:line: error: Class.test :
/// message`, or macOS's `... error: -[Module.Class test] : message`.
fn issue_of(line: &str, running: &str) -> Option<String> {
    let (_, after) = line.split_once(": error: ")?;
    let (_, message) = after.split_once(" : ")?;
    let (_, test) = running.rsplit_once('/')?;
    after
        .contains(test)
        .then(|| message.trim_end().trim_end_matches(" -").to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dump_of_xctests_tests_names_each_by_its_class() {
        let json = r#"{"name": "All tests", "tests": [{"name": "debug.xctest", "tests": [
            {"name": "OutcomesTests.XCTestOutcomes", "tests": [{"name": "testFails"}, {"name": "testPasses"}]},
            {"name": "OutcomesTests.Empty", "tests": []}]}]}"#;
        assert_eq!(
            listed(json),
            [
                "OutcomesTests.XCTestOutcomes/testFails",
                "OutcomesTests.XCTestOutcomes/testPasses"
            ]
        );
        assert!(listed("not json").is_empty());
    }
}
