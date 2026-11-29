//! Which test crashed a run. One trap ends the whole test process, so a run that crashed says only
//! which tests were running when it did (Swift Testing runs several at once) and leaves those it
//! hadn't reached unrun. Each of those is run again on its own: one that crashes alone is the one
//! to blame, and every other gets the result it has without the crash.
//!
//! A test that crashed the run caught nothing by doing so unless it crashes alone too: the other
//! tests running beside it are never blamed for it.

use std::io;

use super::{Outcome, Report, TestId, TestResult};

/// What crash blame found: every selected test's result, the crashing ones as
/// [`Outcome::Crashed`], and whether any crashed alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blamed {
    /// Each selected test's result: what the crashed run said of those it finished, and what each
    /// run alone said of the rest.
    pub results: Vec<TestResult>,
}

impl Blamed {
    /// The tests that crashed when run on their own.
    pub fn crashers(&self) -> impl Iterator<Item = &TestId> {
        self.results
            .iter()
            .filter(|result| result.outcome == Outcome::Crashed)
            .map(|result| &result.test)
    }
}

/// Every selected test's result, from a run that crashed: the ones it finished stand; each it left
/// unfinished, or never reached, is run again alone with `run_alone`. A test whose run alone
/// crashes too is [`Outcome::Crashed`]; one whose run alone started nothing stays
/// [`Outcome::Unfinished`], never a crash it didn't cause.
pub fn blame<F>(selected: &[TestId], crashed: &Report, mut run_alone: F) -> io::Result<Blamed>
where
    F: FnMut(&TestId) -> io::Result<Report>,
{
    let mut results = Vec::with_capacity(selected.len());
    for test in selected {
        let finished = crashed
            .results
            .iter()
            .find(|result| &result.test == test && result.outcome != Outcome::Unfinished);
        let (outcome, took) = match finished {
            Some(result) => (result.outcome.clone(), result.took),
            None => alone(test, &run_alone(test)?),
        };
        results.push(TestResult {
            test: test.clone(),
            outcome,
            took,
        });
    }
    Ok(Blamed { results })
}

/// What a test's run on its own says of it, and how long it took.
fn alone(test: &TestId, report: &Report) -> (Outcome, Option<std::time::Duration>) {
    let own = report.results.iter().find(|result| &result.test == test);
    match own {
        Some(result) if report.crashed() && result.outcome == Outcome::Unfinished => {
            (Outcome::Crashed, result.took)
        }
        Some(result) => (result.outcome.clone(), result.took),
        None => (Outcome::Unfinished, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::Library;

    fn test(name: &str) -> TestId {
        TestId {
            library: Library::SwiftTesting,
            id: name.to_owned(),
        }
    }

    fn result(name: &str, outcome: Outcome) -> TestResult {
        TestResult {
            test: test(name),
            outcome,
            took: None,
        }
    }

    #[test]
    fn the_test_that_crashes_alone_is_blamed_and_the_others_get_their_own_results() {
        let crashed = Report {
            results: vec![
                result("a", Outcome::Passed),
                result("b", Outcome::Unfinished),
                result("c", Outcome::Unfinished),
            ],
            ended: false,
            timed_out: false,
            signal: None,
        };
        let mut ran = Vec::new();
        let blamed = blame(
            &[test("a"), test("b"), test("c"), test("d")],
            &crashed,
            |t| {
                ran.push(t.id.clone());
                Ok(match t.id.as_str() {
                    "b" => Report {
                        results: vec![result("b", Outcome::Unfinished)],
                        ended: false,
                        timed_out: false,
                        signal: None,
                    },
                    id => Report {
                        results: vec![result(id, Outcome::Passed)],
                        ended: true,
                        timed_out: false,
                        signal: None,
                    },
                })
            },
        )
        .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(ran, ["b", "c", "d"]);
        let crashers: Vec<_> = blamed.crashers().map(|t| t.id.as_str()).collect();
        assert_eq!(crashers, ["b"]);
        assert_eq!(blamed.results[2].outcome, Outcome::Passed);
        assert_eq!(blamed.results[3].outcome, Outcome::Passed);
    }

    #[test]
    fn a_test_whose_run_alone_starts_nothing_is_never_blamed() {
        let crashed = Report {
            results: vec![result("a", Outcome::Unfinished)],
            ended: false,
            timed_out: false,
            signal: None,
        };
        let blamed = blame(&[test("a")], &crashed, |_| {
            Ok(Report {
                results: Vec::new(),
                ended: false,
                timed_out: false,
                signal: None,
            })
        })
        .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(blamed.crashers().count(), 0);
        assert_eq!(blamed.results[0].outcome, Outcome::Unfinished);
    }
}
