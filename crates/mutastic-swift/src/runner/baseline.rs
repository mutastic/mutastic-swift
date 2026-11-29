//! The baseline: every test run once against the unmutated build, before any mutant. A mutant can
//! only be caught by a test that passes without it, so a red baseline stops the run, naming the
//! tests that failed, hung or crashed. A green one gives each mutant's run its time limit, from
//! what its tests took here.

use std::collections::HashMap;
use std::time::Duration;

use super::{Outcome, Report, TestId};
use crate::failure::Failure;

/// A green baseline: how long each test took.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Baseline {
    took: HashMap<TestId, Duration>,
}

impl Baseline {
    /// How long a run of every test the baseline ran may take against a mutant, as
    /// [`Baseline::limit`] says.
    pub fn limit_for_all(&self) -> Duration {
        let all: Vec<TestId> = self.took.keys().cloned().collect();
        self.limit(&all)
    }

    /// How long a run of `tests` against a mutant may take: five times what they took here, and a
    /// second, or ten seconds, as the Rust edition allows. A test whose library gave no time counts
    /// as none; the ten seconds cover it.
    pub fn limit(&self, tests: &[TestId]) -> Duration {
        let took: Duration = tests.iter().filter_map(|test| self.took.get(test)).sum();
        (took * 5 + Duration::from_secs(1)).max(Duration::from_secs(10))
    }
}

/// Why a baseline isn't green.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Red {
    /// No test started: the runner, not the tests, failed, and nothing it says can be trusted.
    NothingRan,
    /// Tests failed, hung or crashed the run.
    Tests {
        /// The tests that failed.
        failing: Vec<TestId>,
        /// The tests still running when the run's time limit killed it.
        hanging: Vec<TestId>,
        /// The tests running when the run crashed.
        crashed: Vec<TestId>,
    },
}

/// The baseline `report` gives, or why it's red. A run that crashed or timed out is red even when
/// every test it says of passed: those it didn't reach weren't run.
pub fn check(report: &Report) -> Result<Baseline, Red> {
    if !report.started_any() {
        return Err(Red::NothingRan);
    }
    let named = |wanted: fn(&Outcome) -> bool| -> Vec<TestId> {
        report
            .results
            .iter()
            .filter(|result| wanted(&result.outcome))
            .map(|result| result.test.clone())
            .collect()
    };
    let failing = named(|outcome| matches!(outcome, Outcome::Failed { .. }));
    let hanging = named(|outcome| *outcome == Outcome::TimedOut);
    let crashed = named(|outcome| matches!(outcome, Outcome::Unfinished | Outcome::Crashed));
    if !failing.is_empty() || !hanging.is_empty() || !crashed.is_empty() || !report.ended {
        return Err(Red::Tests {
            failing,
            hanging,
            crashed,
        });
    }
    let took = report
        .results
        .iter()
        .filter_map(|result| Some((result.test.clone(), result.took?)))
        .collect();
    Ok(Baseline { took })
}

impl Red {
    /// The error that stops the run, as the family writes it: `red-baseline`.
    pub fn failure(&self) -> Failure {
        let mut notes = Vec::new();
        let headline = match self {
            Red::NothingRan => "The tests didn't start against the unmutated code.".to_owned(),
            Red::Tests {
                failing,
                hanging,
                crashed,
            } => {
                let listed = [("Failed", failing), ("Hung", hanging), ("Crashed", crashed)];
                for (what, tests) in listed {
                    notes.extend(tests.iter().map(|test| format!("{what}: {}", test.id)));
                }
                "The tests don't pass against the unmutated code.".to_owned()
            }
        };
        notes.push("A mutant is caught only by a test that passes without it.".to_owned());
        Failure {
            code: "red-baseline",
            headline,
            notes,
            commands: vec!["swift test".to_owned()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{Library, TestResult};

    fn test(name: &str) -> TestId {
        TestId {
            library: Library::SwiftTesting,
            id: name.to_owned(),
        }
    }

    fn report(results: Vec<(&str, Outcome, u64)>, ended: bool) -> Report {
        Report {
            results: results
                .into_iter()
                .map(|(name, outcome, millis)| TestResult {
                    test: test(name),
                    outcome,
                    took: Some(Duration::from_millis(millis)),
                })
                .collect(),
            ended,
            timed_out: false,
            signal: None,
        }
    }

    #[test]
    fn a_green_baseline_limits_a_mutant_by_what_its_tests_took() {
        let baseline = check(&report(
            vec![("a", Outcome::Passed, 3000), ("b", Outcome::Passed, 1000)],
            true,
        ))
        .unwrap_or_else(|red| panic!("{red:?}"));
        assert_eq!(
            baseline.limit(&[test("a"), test("b")]),
            Duration::from_secs(21)
        );
        assert_eq!(baseline.limit(&[test("b")]), Duration::from_secs(10));
        assert_eq!(baseline.limit(&[test("unknown")]), Duration::from_secs(10));
    }

    #[test]
    fn a_red_baseline_names_its_failing_hanging_and_crashed_tests() {
        let red = check(&report(
            vec![
                ("a", Outcome::Passed, 1),
                ("b", Outcome::Failed { issues: Vec::new() }, 1),
                ("c", Outcome::TimedOut, 1),
                ("d", Outcome::Unfinished, 1),
            ],
            false,
        ));
        let Err(red) = red else {
            panic!("green: {red:?}");
        };
        let failure = red.failure();
        assert_eq!(failure.code, "red-baseline");
        assert_eq!(&failure.notes[..3], ["Failed: b", "Hung: c", "Crashed: d"]);
    }

    #[test]
    fn a_baseline_that_started_nothing_is_red() {
        assert_eq!(check(&report(Vec::new(), true)), Err(Red::NothingRan));
    }

    #[test]
    fn a_run_that_crashed_is_red_even_when_every_test_it_names_passed() {
        let crashed = check(&report(vec![("a", Outcome::Passed, 1)], false));
        assert!(matches!(crashed, Err(Red::Tests { .. })));
    }
}
