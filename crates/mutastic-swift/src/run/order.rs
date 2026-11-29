//! Whether a package's Swift Testing tests depend on their order (#48). Swift Testing runs a
//! process's tests side by side, in an order that differs from run to run. A test that fails after
//! another has run (swift-log's, once its global logger is set up) fails in some runs and not
//! others, so a mutant's run can fail it whatever the mutant does, and the guard's run of the same
//! tests without the mutant can pass: a false catch.
//!
//! So once the tests are listed, the whole suite runs once one test at a time, in declaration
//! order, with no mutant in. The tests that fail there depend on their order: the suspects. A
//! mutant's run that a suspect fails runs that test again alone with the mutant in, once for each
//! test and mutant, and when it passes alone, its failure in the run is dropped: that test's
//! failure was its order's, not the mutant's. The mutant is judged on the others. It's only that
//! failure: the test isn't named flaky, and its other catches stand. A package whose suite passes
//! one at a time has no suspects, and nothing more runs.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use mutastic_core::parts::Outcome;

use crate::run::parts::{Artifact, displayed, outcome};
use crate::runner::binary::{self, Launcher, Run};
use crate::runner::{Library, TestId};

/// The longest the suite's run one at a time may take.
const PROBE_LIMIT: Duration = Duration::from_secs(600);

/// The tests that fail when the suite runs one at a time with no mutant in, by the name a run
/// gives them: none until it's probed, and none in a package whose suite passes that way.
static SUSPECTS: OnceLock<BTreeSet<String>> = OnceLock::new();

/// Whether each suspect, run alone with a mutant in, failed: by test and mutant.
static ALONE: Mutex<BTreeMap<(String, u32), bool>> = Mutex::new(BTreeMap::new());

/// Runs each Swift Testing bundle of `artifacts` whole, one test at a time with no mutant in, once
/// for the run, and says when it fails: those tests depend on their order.
pub fn probe(launcher: &Launcher, artifacts: &[Artifact]) {
    SUSPECTS.get_or_init(|| {
        let mut failing = BTreeSet::new();
        for artifact in artifacts
            .iter()
            .filter(|artifact| artifact.library == Library::SwiftTesting)
        {
            let run = Run {
                tests: Vec::new(),
                environment: crate::run::environment(0),
                limit: Some(PROBE_LIMIT),
                launcher: launcher.clone(),
                serial: true,
            };
            let scratch = artifact.scratch.join("order-probe");
            let _ = std::fs::create_dir_all(&scratch);
            let started = Instant::now();
            let ran = outcome(
                binary::run(&artifact.bundle, &run, &scratch),
                started.elapsed(),
            );
            let _ = std::fs::remove_dir_all(&scratch);
            if !ran.passed && !ran.timed_out {
                failing.extend(ran.failures);
            }
        }
        if !failing.is_empty() {
            let shown: Vec<String> = failing.iter().map(|name| displayed(name)).collect();
            eprintln!("{}", note(&shown));
        }
        failing
    });
}

/// `ran`, a run of Swift Testing tests with the mutant `live` in, without the failure of each
/// suspect that passes alone with that mutant in, by `alone`; passed once none is left, unless it
/// crashed. Each failure dropped is a line in `log`: the mutant's number and the test.
pub fn without_order(
    mut ran: Outcome,
    (library, live): (Library, u32),
    alone: &dyn Fn(&str) -> bool,
    log: &std::path::Path,
) -> Outcome {
    let Some(suspects) = SUSPECTS.get() else {
        return ran;
    };
    if library != Library::SwiftTesting || live == 0 || ran.passed || suspects.is_empty() {
        return ran;
    }
    let fails_alone = |test: &str| {
        let key = (test.to_owned(), live);
        if let Some(&failed) = ALONE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return failed;
        }
        let failed = alone(test);
        ALONE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, failed);
        failed
    };
    let before = ran.failures.clone();
    drop_order_failures(&mut ran, suspects, &fails_alone);
    let dropped: String = before
        .iter()
        .filter(|test| !ran.failures.contains(test))
        .map(|test| format!("{live}\t{}\n", displayed(test)))
        .collect();
    if !dropped.is_empty() {
        use std::io::Write as _;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
        {
            let _ = file.write_all(dropped.as_bytes());
        }
    }
    ran
}

/// Takes out of `ran`'s failures each of `suspects` that doesn't fail alone, by `fails_alone`.
fn drop_order_failures(
    ran: &mut Outcome,
    suspects: &BTreeSet<String>,
    fails_alone: &dyn Fn(&str) -> bool,
) {
    let before = ran.failures.len();
    ran.failures
        .retain(|test| !suspects.contains(test) || fails_alone(test));
    let crashed = ran.failure.as_deref() == Some("crash");
    if ran.failures.len() < before && ran.failures.is_empty() && !crashed {
        ran.passed = true;
        ran.failure = None;
    }
}

/// A run of `test` alone, as `run` is set up but for its tests.
pub fn alone_run(run: &Run, library: Library, test: &str) -> Run {
    Run {
        tests: vec![TestId {
            library,
            id: test.to_owned(),
        }],
        ..run.clone()
    }
}

/// What the run says of an order-sensitive package's `failing` tests: how many, and the first.
fn note(failing: &[String]) -> String {
    let some = match failing {
        [one] => one.clone(),
        [one, rest @ ..] => format!("{one} and {} more", rest.len()),
        [] => String::new(),
    };
    format!(
        "note      tests depend on order: {} {} when run one at a time in declaration order ({some}), so a catch by one of them counts only if it fails alone with the mutant too",
        failing.len(),
        if failing.len() == 1 { "fails" } else { "fail" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_note_counts_the_tests_and_names_the_first() {
        let tests = |names: &[&str]| {
            names
                .iter()
                .map(|&name| name.to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            note(&tests(&["A/b()"])),
            "note      tests depend on order: 1 fails when run one at a time in declaration order (A/b()), so a catch by one of them counts only if it fails alone with the mutant too"
        );
        assert_eq!(
            note(&tests(&["A/b()", "A/c()", "D/e()"])),
            "note      tests depend on order: 3 fail when run one at a time in declaration order (A/b() and 2 more), so a catch by one of them counts only if it fails alone with the mutant too"
        );
    }

    fn failed(tests: &[&str]) -> Outcome {
        Outcome {
            passed: false,
            failures: tests.iter().map(|&test| test.to_owned()).collect(),
            failure: Some("assertion".to_owned()),
            ..Outcome::default()
        }
    }

    /// A suspect that passes alone is no longer among the failures; one that fails alone, and any
    /// test that isn't a suspect, still are. With none left, the run passed.
    #[test]
    fn a_suspect_that_passes_alone_is_dropped_and_no_other() {
        let suspects = BTreeSet::from(["order".to_owned(), "real".to_owned()]);
        let fails_alone = |test: &str| test == "real";

        let mut ran = failed(&["order", "real", "other"]);
        drop_order_failures(&mut ran, &suspects, &fails_alone);
        assert_eq!(ran.failures, ["real", "other"]);
        assert!(!ran.passed);

        let mut ran = failed(&["order"]);
        drop_order_failures(&mut ran, &suspects, &fails_alone);
        assert!(ran.failures.is_empty());
        assert!(ran.passed);
        assert_eq!(ran.failure, None);
    }

    /// A crash isn't a failure the order explains: the run stays failed.
    #[test]
    fn a_crashed_run_stays_failed() {
        let suspects = BTreeSet::from(["order".to_owned()]);
        let mut ran = failed(&["order"]);
        ran.failure = Some("crash".to_owned());
        drop_order_failures(&mut ran, &suspects, &|_| false);
        assert!(!ran.passed);
    }
}
