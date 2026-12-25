//! Swift Testing's event stream, as `swift test --event-stream-output-path FILE
//! --event-stream-version N` and the test binary's `--testing-library swift-testing` write it:
//! one JSON object a line, versions 0 to 2, each `{"kind": "test"|"event", "payload": …,
//! "version": N}`.
//!
//! A `test` record names a test or a suite before the run. Events then say what happened, by the
//! test's ID: `runStarted`, `testStarted`, `testSkipped`, `issueRecorded` (with what the issue
//! says), `testEnded` and `runEnded`. A test with an issue between its start and its end failed;
//! one without passed. A known issue, one `withKnownIssue` expected (`"isKnown": true`), is no
//! failure: Swift Testing counts its test as passed. A stream with no `runEnded` is a run that
//! crashed or was killed: one trap ends the whole process, mid-line sometimes, so a last line that
//! isn't JSON is the crash's, not an error.
//!
//! XCTest's tests never reach the stream, however the run is made: a stream from a run of XCTest
//! alone has only `runStarted` and `runEnded`, so an XCTest result is read from XCTest's own output.

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::time::Duration;

use serde_json::Value;

use super::{Library, Outcome, Report, TestId, TestResult};

/// The stream versions this reads: what Swift 6.3 writes without its experimental flag.
pub const VERSIONS: std::ops::RangeInclusive<u64> = 0..=2;

/// A stream this can't read: a version it doesn't know, which would mean what it reads wrongly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
    /// A record of a version past [`VERSIONS`], at this line (counted from 1).
    Version {
        /// The version the record says it is.
        version: u64,
        /// The line it's on.
        line: usize,
    },
}

impl fmt::Display for Unreadable {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version { version, line } => write!(
                out,
                "Swift Testing's event stream is version {version} at line {line}, and mutastic \
                 reads versions {} to {}",
                VERSIONS.start(),
                VERSIONS.end()
            ),
        }
    }
}

/// What the stream says the run did.
pub fn read(stream: &str) -> Result<Report, Unreadable> {
    let mut reading = Reading::default();
    for (at, line) in stream.lines().enumerate() {
        // A line that isn't JSON is where a crash cut the stream off: what came before stands.
        let Ok(record) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let version = record.get("version").and_then(Value::as_u64).unwrap_or(0);
        if !VERSIONS.contains(&version) {
            return Err(Unreadable::Version {
                version,
                line: at + 1,
            });
        }
        reading.take(&record);
    }
    Ok(reading.report())
}

/// The stream read so far.
#[derive(Default)]
struct Reading {
    /// The IDs the `test` records name as suites: a suite's start and end aren't a test's.
    suites: BTreeSet<String>,
    /// Each test seen, in the order it started or was skipped.
    order: Vec<String>,
    /// What became of each, by ID.
    outcomes: HashMap<String, Outcome>,
    /// The issues recorded for each test still running.
    issues: HashMap<String, Vec<String>>,
    /// When each test started, on the stream's monotonic clock (`instant.absolute`, seconds).
    started_at: HashMap<String, f64>,
    /// How long each test that ended took.
    took: HashMap<String, Duration>,
    ended: bool,
}

impl Reading {
    fn take(&mut self, record: &Value) {
        let payload = &record["payload"];
        match record["kind"].as_str() {
            Some("test") => {
                if payload["kind"].as_str() == Some("suite")
                    && let Some(id) = payload["id"].as_str()
                {
                    self.suites.insert(id.to_owned());
                }
            }
            Some("event") => self.event(payload),
            _ => {}
        }
    }

    fn event(&mut self, payload: &Value) {
        let test = payload["testID"].as_str().unwrap_or_default();
        match payload["kind"].as_str() {
            Some("testStarted") if self.is_test(test) => {
                if let Some(at) = instant(payload) {
                    self.started_at.insert(test.to_owned(), at);
                }
                self.see(test, Outcome::Unfinished);
            }
            Some("testSkipped") if self.is_test(test) => {
                let reason = first_message(payload).map(skip_reason);
                self.see(test, Outcome::Skipped { reason });
            }
            Some("issueRecorded") if self.is_test(test) && !is_known(payload) => {
                let said = issue_message(payload).unwrap_or_else(|| "an issue".to_owned());
                self.issues.entry(test.to_owned()).or_default().push(said);
            }
            Some("testEnded") if self.is_test(test) => {
                if let (Some(start), Some(end)) = (self.started_at.get(test), instant(payload)) {
                    let seconds = (end - start).max(0.0);
                    self.took
                        .insert(test.to_owned(), Duration::from_secs_f64(seconds));
                }
                let outcome = match self.issues.remove(test) {
                    Some(issues) => Outcome::Failed { issues },
                    None => Outcome::Passed,
                };
                self.see(test, outcome);
            }
            Some("runEnded") => self.ended = true,
            _ => {}
        }
    }

    /// Whether `id` is a test's: not empty, and not a suite's. A stream with no `test` records
    /// still names a test with its function: `Module.Suite/name()/File.swift:12:6`.
    fn is_test(&self, id: &str) -> bool {
        !id.is_empty() && !self.suites.contains(id) && id.contains('/')
    }

    fn see(&mut self, test: &str, outcome: Outcome) {
        if !self.outcomes.contains_key(test) {
            self.order.push(test.to_owned());
        }
        self.outcomes.insert(test.to_owned(), outcome);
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
                        library: Library::SwiftTesting,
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

/// The whole ID of each test a listing's stream names, in its order, and the name its code gives
/// it to be shown by, `@Test("big orders pay less")`, when it gives one that isn't blank: its
/// `test` records that are functions, not suites.
pub fn listed(stream: &str) -> Vec<(String, Option<String>)> {
    stream
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|record| record["kind"].as_str() == Some("test"))
        .filter(|record| record["payload"]["kind"].as_str() == Some("function"))
        .filter_map(|record| {
            let payload = &record["payload"];
            let id = payload["id"].as_str()?.to_owned();
            let shown = payload["displayName"]
                .as_str()
                .filter(|name| !name.trim().is_empty())
                .map(str::to_owned);
            Some((id, shown))
        })
        .collect()
}

/// When an event happened, on the stream's monotonic clock: `instant.absolute`, in seconds.
fn instant(payload: &Value) -> Option<f64> {
    payload["instant"]["absolute"].as_f64()
}

/// Whether an issue is a known one, recorded inside `withKnownIssue`: Swift Testing counts its
/// test as passed. A known issue that never happens is an issue of its own, `Known issue was not
/// recorded`, that isn't known, so that test fails.
fn is_known(payload: &Value) -> bool {
    payload["issue"]["isKnown"].as_bool() == Some(true)
}

/// The first of an event's messages, what Swift Testing prints for it.
fn first_message(payload: &Value) -> Option<&str> {
    payload["messages"].get(0)?["text"].as_str()
}

/// What an issue says: its first message, with each value a failed expectation compared in its
/// place, `Expectation failed: (total(2, 3) → 5) == 6`. Swift 6.3 says it so; 6.4's first message
/// has only the code, and each part's value is in a message of its own under it, indented once.
fn issue_message(payload: &Value) -> Option<String> {
    let mut said = first_message(payload)?.to_owned();
    if said.contains(" → ") {
        return Some(said);
    }
    let parts = payload["messages"].as_array().into_iter().flatten();
    for part in parts.filter(|part| part["_indentation"].as_u64() == Some(1)) {
        let valued = part["text"].as_str().unwrap_or_default();
        if let Some((code, _)) = valued.rsplit_once(" → ")
            && said.matches(code).count() == 1
        {
            said = said.replace(code, &format!("({valued})"));
        }
    }
    Some(said)
}

/// `not yet`, from `Test skipped() skipped: "not yet"`; the whole message if it gives none.
fn skip_reason(message: &str) -> String {
    message
        .split_once(": \"")
        .and_then(|(_, quoted)| quoted.strip_suffix('"'))
        .unwrap_or(message)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swift 6.4's messages for `#expect(total(2, 3) == 6)`: the value is put where 6.3 has it. A
    /// deeper part's isn't, nor one whose code is there twice.
    #[test]
    fn a_failed_expectation_says_the_values_it_compared() {
        let issue = serde_json::json!({"messages": [
            {"symbol": "fail", "text": "Expectation failed: total(2, 3) == 6"},
            {"symbol": "details", "text": "total(2, 3) == 6 → false"},
            {"symbol": "details", "_indentation": 1, "text": "total(2, 3) → 5"},
            {"symbol": "details", "_indentation": 2, "text": "2, 3 → 2"}
        ]});
        assert_eq!(
            issue_message(&issue).as_deref(),
            Some("Expectation failed: (total(2, 3) → 5) == 6")
        );
        let twice = serde_json::json!({"messages": [
            {"text": "Expectation failed: a == a"},
            {"_indentation": 1, "text": "a → 5"}
        ]});
        assert_eq!(
            issue_message(&twice).as_deref(),
            Some("Expectation failed: a == a")
        );
        let before = serde_json::json!({"messages": [
            {"text": "Expectation failed: (a → 5) == b"},
            {"_indentation": 1, "text": "b → 6"}
        ]});
        assert_eq!(
            issue_message(&before).as_deref(),
            Some("Expectation failed: (a → 5) == b")
        );
        assert_eq!(issue_message(&serde_json::json!({"messages": []})), None);
    }

    #[test]
    fn a_listing_names_each_test_function_by_its_whole_id() {
        let stream = concat!(
            r#"{"kind":"test","payload":{"kind":"suite","id":"M.Suite"},"version":0}"#,
            "\n",
            r#"{"kind":"test","payload":{"kind":"function","id":"M.Suite/t()/F.swift:3:4"},"version":0}"#,
            "\n",
        );
        assert_eq!(
            listed(stream),
            [("M.Suite/t()/F.swift:3:4".to_owned(), None)]
        );
    }

    #[test]
    fn a_listing_keeps_a_tests_shown_name_unless_blank_and_skips_one_with_no_id() {
        let stream = concat!(
            r#"{"kind":"test","payload":{"kind":"suite","id":"M.Suite","displayName":"Suite"},"version":0}"#,
            "\n",
            r#"{"kind":"test","payload":{"kind":"function","id":"M.Suite/a()/F.swift:3:4","displayName":"big \u202eorders"},"version":0}"#,
            "\n",
            r#"{"kind":"test","payload":{"kind":"function","id":"M.Suite/b()/F.swift:5:4","displayName":" "},"version":0}"#,
            "\n",
            r#"{"kind":"test","payload":{"kind":"function","displayName":"no id"},"version":0}"#,
            "\n",
        );
        assert_eq!(
            listed(stream),
            [
                (
                    "M.Suite/a()/F.swift:3:4".to_owned(),
                    Some("big \u{202e}orders".to_owned())
                ),
                ("M.Suite/b()/F.swift:5:4".to_owned(), None),
            ]
        );
    }
}
