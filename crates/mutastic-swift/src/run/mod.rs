//! A run, end to end, on Linux or macOS, through the core's parts ([`parts`]): read the package,
//! find its mutants, build them all into the copy and settle it, list the tests, run them once
//! with no mutant live, then once with each mutant live.
//!
//! The run around the parts is this edition's own until the core has one: a mutant's fate is
//! caught, missed, timed out, unviable or not run, and the score is the caught among those the
//! tests ran to an end. Every test runs against every mutant, as there's no coverage yet, and the
//! output is a line for each mutant the tests missed or timed out on, and a summary.

pub mod parts;

use std::collections::{BTreeMap, BTreeSet};

use std::path::{Path, PathBuf};
use std::time::Duration;

use mutastic_core::config::{self, Configuration};
use mutastic_core::ignores;
use mutastic_core::parts::{Build, Built, ProjectReader, SiteFinder, Switches, Test, TestRunner};
use mutastic_core::project::Project;
use mutastic_core::run::MutantResult;
use mutastic_core::sites::Crate;
use mutastic_core::status::Status;

use crate::failure::Failure;
use crate::runner::binary::Launcher;
use parts::{Artifact, Parts, Swift};

/// What a run is given.
#[derive(Debug, Clone)]
pub struct Options {
    /// The package's directory.
    pub package: PathBuf,
    /// The site finder.
    pub synsites: PathBuf,
    /// The score, from 0 to 100, the run must reach.
    pub threshold: u8,
    /// `--operators`: the sets, namespaces and operators to run, as `operators:` takes them; none
    /// for mutastic.yaml's, or the defaults.
    pub operators: Vec<String>,
    /// `--only`: the mutants to run, by id; none for every one. Each one's fate is the verdict.
    pub only: Vec<String>,
}

/// What a run of every mutant made, in the core's model, which the core's reports print.
pub type Report = mutastic_core::run::Report<Swift>;

/// The mutants of the package, run: the core's report of each one's fate.
pub fn run(options: &Options) -> std::result::Result<Report, Failure> {
    let began = std::time::Instant::now();
    let started = std::time::SystemTime::now();
    let launcher = Launcher::here().map_err(|error| Failure {
        code: "no-xcode",
        headline: format!("Xcode's test helper wasn't found: {error}."),
        notes: vec!["mutastic runs a package's tests on macOS with Xcode's own tools.".to_owned()],
        commands: vec!["xcode-select --install".to_owned()],
    })?;
    let parts = Parts {
        synsites: options.synsites.clone(),
        launcher,
    };
    let given = options.package.display().to_string();
    let project = parts.read(&given).map_err(from_core)?;
    let operators = operators(options, &project.workspace)?;
    let (found, live) = chosen_mutants(options, &parts, &project, &operators)?;
    let chosen = |id: &str| options.only.is_empty() || options.only.iter().any(|only| only == id);
    let built = parts
        .build(&project, &found, &live, &|_| {})
        .map_err(from_core)?;
    let tests = parts
        .list(&built.artifacts, &project.workspace)
        .map_err(from_core)?;
    let setup = began.elapsed();
    let suite = Suite::of(&parts, &project, &built, &tests, &live);
    let baseline = suite.baseline()?;
    let coverage = began.elapsed() - setup;
    let results = run_each(&found, &built, &suite, &baseline, &tests)
        .into_iter()
        .filter(|result| chosen(&found.mutants[result.mutant].id))
        .collect();
    let mutants = began.elapsed() - setup - coverage;
    let ran = Ran {
        only: !options.only.is_empty(),
        operators,
        tests: tests.len(),
        rounds: built.rounds.len(),
        threshold: f64::from(options.threshold),
        setup,
        coverage,
        mutants,
        took: began.elapsed(),
        started,
    };
    Ok(report(project, found, results, &ran))
}

/// The package's mutants under `operators`, its ignores skipped, and the ones to run: every one
/// not skipped, or with `--only` those it names, each of which must be one of them.
fn chosen_mutants(
    options: &Options,
    parts: &Parts,
    project: &Project<Swift>,
    operators: &[&'static str],
) -> std::result::Result<(Crate<Swift>, BTreeSet<usize>), Failure> {
    let mut found = parts.find(project, operators);
    if found.files.is_empty() && !project.roots.is_empty() {
        return Err(no_site_finder(&options.synsites));
    }
    ignore(&mut found, &project.workspace)?;
    let unknown: Vec<&str> = options
        .only
        .iter()
        .filter(|id| !found.mutants.iter().any(|mutant| &mutant.id == *id))
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        return Err(Failure {
            code: "unknown-id",
            headline: format!("no mutant has the id {}.", unknown.join(", ")),
            notes: vec!["To list the package's mutants with their ids, run it:".to_owned()],
            commands: vec!["mutastic run <package directory>".to_owned()],
        });
    }
    let chosen = |id: &str| options.only.is_empty() || options.only.iter().any(|only| only == id);
    let live = found
        .mutants
        .iter()
        .enumerate()
        .filter(|(_, mutant)| mutant.skipped.is_none() && chosen(&mutant.id))
        .map(|(index, _)| index)
        .collect();
    Ok((found, live))
}

/// What a run took and counted, besides each mutant's result.
struct Ran {
    only: bool,
    operators: Vec<&'static str>,
    tests: usize,
    rounds: usize,
    threshold: f64,
    setup: Duration,
    coverage: Duration,
    mutants: Duration,
    took: Duration,
    started: std::time::SystemTime,
}

/// The core's report of the run.
fn report(
    project: Project<Swift>,
    found: Crate<Swift>,
    results: Vec<MutantResult>,
    ran: &Ran,
) -> Report {
    let test_runs = results.iter().map(|result| result.tests_run).sum();
    mutastic_core::run::Report {
        project,
        found,
        results,
        tests: ran.tests,
        test_runs,
        rounds: ran.rounds,
        workers: 1,
        threshold: ran.threshold,
        setup: ran.setup,
        build: Duration::ZERO,
        coverage: ran.coverage,
        mutants: ran.mutants,
        checking: None,
        reporting: None,
        streamed: false,
        took: ran.took,
        slept: Duration::ZERO,
        started_at: None,
        started: ran.started,
        reports: Vec::new(),
        written: Vec::new(),
        pages: None,
        stale_ignores: Vec::new(),
        scope: None,
        flaky: Vec::new(),
        revised: BTreeMap::new(),
        likely_flaky: Vec::new(),
        watched: Vec::new(),
        share: None,
        operators: ran.operators.clone(),
        comparison: None,
        fail_on_new: None,
        built: true,
        only: ran.only,
        at: Vec::new(),
        audited: Vec::new(),
        left_out: Vec::new(),
        measured: BTreeMap::new(),
        ext: parts::Toolchain::here(),
    }
}

/// The operators a run uses: `--operators`, else mutastic.yaml's `operators:`, else the defaults.
fn operators(
    options: &Options,
    workspace: &Path,
) -> std::result::Result<Vec<&'static str>, Failure> {
    let configuration = Configuration::read::<Swift>(workspace).map_err(from_core)?;
    let (entries, from) = if !options.operators.is_empty() {
        (options.operators.clone(), "--operators".to_owned())
    } else if !configuration.operators.is_empty() {
        (configuration.operators, config::FILE.to_owned())
    } else {
        (vec!["defaults".to_owned()], String::new())
    };
    config::resolve::<Swift>(&entries, &from).map_err(from_core)
}

/// Each mutant the project has decided not to test, in `.mutastic/ignores.yaml`, made but skipped,
/// with the reason the decision gives: out of the score, needing no test.
fn ignore(found: &mut Crate<Swift>, workspace: &Path) -> std::result::Result<(), Failure> {
    let entries = ignores::read(workspace).map_err(from_core)?;
    for mutant in &mut found.mutants {
        if let Some(entry) = entries.iter().find(|entry| entry.id == mutant.id) {
            mutant.skipped = Some(entry.skip_reason());
        }
    }
    Ok(())
}

fn no_site_finder(synsites: &Path) -> Failure {
    Failure {
        code: "no-site-finder",
        headline: format!(
            "the site finder, {}, found nothing to read.",
            synsites.display()
        ),
        notes: vec!["Build it, or name it with MUTASTIC_SWIFT_SYNSITES:".to_owned()],
        commands: vec!["swift build --package-path helper --product synsites".to_owned()],
    }
}

/// The tests, by the artifact each runs from: only an artifact with tests is run.
struct Suite<'a> {
    parts: &'a Parts,
    project: &'a Project<Swift>,
    /// The mutants built in, by index: only these run.
    live: &'a BTreeSet<usize>,
    runs: Vec<(&'a Artifact, Vec<&'a str>)>,
}

impl<'a> Suite<'a> {
    fn of(
        parts: &'a Parts,
        project: &'a Project<Swift>,
        built: &'a Built<Artifact>,
        tests: &'a [Test],
        live: &'a BTreeSet<usize>,
    ) -> Self {
        let runs = built
            .artifacts
            .iter()
            .enumerate()
            .map(|(index, artifact)| {
                let names: Vec<&str> = tests
                    .iter()
                    .filter(|test| test.artifact == index)
                    .map(|test| test.name.as_str())
                    .collect();
                (artifact, names)
            })
            .filter(|(_, names)| !names.is_empty())
            .collect();
        Suite {
            parts,
            project,
            live,
            runs,
        }
    }

    /// Each artifact's tests, run with `switches`, within `limit`.
    fn run(&self, switches: Switches, limit: Duration) -> Vec<mutastic_core::parts::Outcome> {
        self.runs
            .iter()
            .map(|(artifact, names)| {
                self.parts
                    .run(artifact, &self.project.workspace, names, switches, limit)
            })
            .collect()
    }

    /// The tests run once with no mutant live: a red baseline stops the run. What a mutant's run
    /// may take (five times what the baseline took, and a second, or ten seconds), and how many
    /// tests each artifact started, which a mutant's run of it must start too.
    fn baseline(&self) -> std::result::Result<(Duration, Vec<usize>), Failure> {
        let outcomes = self.run(Switches::Off, BASELINE_LIMIT);
        if self.runs.is_empty() || outcomes.iter().any(|outcome| outcome.started == 0) {
            return Err(red_baseline(
                "The tests didn't start against the unmutated code.",
                Vec::new(),
            ));
        }
        if outcomes.iter().any(|outcome| !outcome.passed) {
            let notes = outcomes
                .iter()
                .flat_map(|outcome| {
                    let hung = outcome
                        .timed_out
                        .then(|| "Hung: the run, past its limit".to_owned());
                    let failed = outcome
                        .failures
                        .iter()
                        .map(|name| format!("Failed: {name}"));
                    failed.chain(hung).collect::<Vec<_>>()
                })
                .collect();
            return Err(red_baseline(
                "The tests don't pass against the unmutated code.",
                notes,
            ));
        }
        let took: Duration = outcomes.iter().map(|outcome| outcome.took).sum();
        let limit = (took * 5 + Duration::from_secs(1)).max(Duration::from_secs(10));
        Ok((
            limit,
            outcomes.iter().map(|outcome| outcome.started).collect(),
        ))
    }
}

fn red_baseline(headline: &str, mut notes: Vec<String>) -> Failure {
    notes.push("A mutant is caught only by a test that passes without it.".to_owned());
    Failure {
        code: "red-baseline",
        headline: headline.to_owned(),
        notes,
        commands: vec!["swift test".to_owned()],
    }
}

/// How long the unmutated tests may take, before they're taken to hang.
const BASELINE_LIMIT: Duration = Duration::from_secs(30 * 60);

/// Each mutant's result: the arid ignored, as the site finder made them, the withdrawn
/// unviable, and every other run against every test.
fn run_each(
    found: &Crate<Swift>,
    built: &Built<Artifact>,
    suite: &Suite<'_>,
    baseline: &(Duration, Vec<usize>),
    tests: &[Test],
) -> Vec<MutantResult> {
    let (limit, started) = baseline;
    let every_test: Vec<String> = tests.iter().map(|test| test.display.clone()).collect();
    found
        .mutants
        .iter()
        .enumerate()
        .map(|(index, mutant)| {
            let skipped = mutant
                .skipped
                .clone()
                .or_else(|| built.unviable.get(&index).cloned());
            match skipped {
                Some(reason) => result(index, Status::Ignored, Some(reason), Vec::new()),
                None if !suite.live.contains(&index) => result(
                    index,
                    Status::Ignored,
                    Some("not chosen".to_owned()),
                    Vec::new(),
                ),
                None => {
                    let began = std::time::Instant::now();
                    let outcomes = suite.run(Switches::Live(mutant.ordinal), *limit);
                    let mut ran = fate(index, &outcomes, started, every_test.clone());
                    ran.took = began.elapsed();
                    ran
                }
            }
        })
        .collect()
}

fn result(
    index: usize,
    status: Status,
    reason: Option<String>,
    covered_by: Vec<String>,
) -> MutantResult {
    MutantResult {
        mutant: index,
        status,
        reason,
        tests_run: covered_by.len(),
        covered_by,
        killed_by: None,
        killed_with: None,
        killed_input: None,
        killed_by_all: Vec::new(),
        unconfirmed: None,
        failure_origin: None,
        false_catch_by: None,
        flaky_catch_by: None,
        took: Duration::ZERO,
        inputs: BTreeMap::new(),
        suggestion: None,
        by_assertion: false,
    }
}

/// What a mutant's runs say of it, each against how many tests its artifact started in the
/// baseline. A run that started none where the baseline started some learned nothing: it's not
/// run, out of the score and never a catch nor a miss, as a launcher that runs no tests would
/// otherwise read as every mutant missed.
fn fate(
    index: usize,
    outcomes: &[mutastic_core::parts::Outcome],
    baseline: &[usize],
    every_test: Vec<String>,
) -> MutantResult {
    let none_started = outcomes
        .iter()
        .zip(baseline)
        .any(|(outcome, started)| outcome.none_started(*started));
    if outcomes.is_empty() || none_started {
        let mut not_run = result(index, Status::Survived, None, every_test);
        not_run.none_started();
        return not_run;
    }
    if outcomes.iter().any(|outcome| outcome.timed_out) {
        return result(index, Status::Timeout, None, every_test);
    }
    match outcomes.iter().find_map(|outcome| outcome.failed()) {
        Some(test) => {
            let mut caught = result(index, Status::Killed, None, every_test);
            caught.killed_by = Some(parts::displayed(test));
            caught.failure_origin = outcomes.iter().find_map(|outcome| outcome.failure.clone());
            caught
        }
        None if outcomes.iter().any(|outcome| !outcome.passed) => {
            result(index, Status::Killed, None, every_test)
        }
        None => result(index, Status::Survived, None, every_test),
    }
}

/// The variables a test process is given: the live mutant's number, 0 for none, and the same hash
/// seed every run. A dictionary's order otherwise changes from one run to the next, and a mutant
/// of a sort over its keys (swift-log's `StreamLogHandler`) is caught in one run and missed in the
/// next.
pub fn environment(live: u32) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    vec![
        ("MUTASTIC_ACTIVE".into(), live.to_string().into()),
        ("SWIFT_DETERMINISTIC_HASHING".into(), "1".into()),
    ]
}

/// A file's path as the run shows it, `/` between its parts.
pub fn shown_path(path: &Path) -> String {
    mutastic_core::project::slashed(path)
}

/// The core's failure, as this edition writes it until the core's reports print it.
fn from_core(failure: mutastic_core::failure::Failure) -> Failure {
    Failure {
        code: failure.code.name(),
        headline: failure.message,
        notes: Vec::new(),
        commands: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mutastic_core::parts::{NONE_STARTED, Outcome};

    #[test]
    fn a_failed_test_catches_and_a_run_that_started_nothing_never_does() {
        let passed = Outcome {
            started: 2,
            ..Outcome::passed()
        };
        let failed = Outcome {
            failures: vec!["M.t()".to_owned()],
            failure: Some("assertion".to_owned()),
            started: 2,
            ..Outcome::default()
        };
        let nothing = Outcome::passed();
        let timed_out = Outcome {
            timed_out: true,
            started: 1,
            ..Outcome::default()
        };
        let judged = |outcomes: &[Outcome]| fate(0, outcomes, &[2, 2], Vec::new());
        let caught = judged(&[passed.clone(), failed]);
        assert_eq!(caught.status, Status::Killed);
        assert_eq!(caught.killed_by.as_deref(), Some("M.t()"));
        assert_eq!(
            judged(std::slice::from_ref(&passed)).status,
            Status::Survived
        );
        assert_eq!(judged(&[timed_out]).status, Status::Timeout);
        let not_run = judged(&[passed, nothing]);
        assert_eq!(not_run.status, Status::Ignored);
        assert_eq!(not_run.reason.as_deref(), Some(NONE_STARTED));
        assert_eq!(judged(&[]).status, Status::Ignored);
    }
}
