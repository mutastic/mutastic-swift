//! A run, end to end, on Linux or macOS, through the core's parts ([`parts`]): read the package,
//! find its mutants, build them all into the copy and settle it, list the tests, run them once
//! with no mutant live, then once with each mutant live.
//!
//! The run around the parts is this edition's own until the core has one: a mutant's fate is
//! caught, missed, timed out, unviable or not run, and the score is the caught among those the
//! tests ran to an end. Every test runs against every mutant, as there's no coverage yet, and the
//! output is a line for each mutant the tests missed or timed out on, and a summary.

pub mod parts;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use mutastic_core::parts::{Build, Built, ProjectReader, SiteFinder, Switches, Test, TestRunner};
use mutastic_core::project::Project;
use mutastic_core::sites::{Change, Crate};

use crate::failure::Failure;
use crate::runner::binary::Launcher;
use parts::{Artifact, NOTHING_RAN, Parts, Swift};

/// What a run is given.
#[derive(Debug, Clone)]
pub struct Options {
    /// The package's directory.
    pub package: PathBuf,
    /// The site finder.
    pub synsites: PathBuf,
    /// The score, from 0 to 100, the run must reach.
    pub threshold: u8,
}

/// What became of a mutant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fate {
    /// A test failed, or the mutant crashed the tests.
    Caught,
    /// Every test passed.
    Missed,
    /// The tests ran past their limit.
    TimedOut,
    /// No test of a library with tests started, so nothing was learned: never a catch.
    NotRun,
    /// It doesn't compile: the compiler's reason.
    Unviable(String),
}

/// A mutant and its fate.
#[derive(Debug, Clone)]
pub struct Result {
    /// Its file, from the package's top.
    pub file: String,
    /// Its line, from 1.
    pub line: usize,
    /// Its operator's id.
    pub operator: &'static str,
    /// The code it changes.
    pub original: String,
    /// What the code becomes.
    pub replacement: String,
    /// What became of it.
    pub fate: Fate,
}

/// What a run found.
#[derive(Debug, Clone, Default)]
pub struct Summary {
    /// Every mutant, in the order found.
    pub results: Vec<Result>,
    /// How many builds the settle took.
    pub rounds: usize,
    /// How many mutants the site finder made arid, left out of the run.
    pub arid: usize,
}

impl Summary {
    fn count(&self, fate: impl Fn(&Fate) -> bool) -> usize {
        self.results
            .iter()
            .filter(|result| fate(&result.fate))
            .count()
    }

    /// The caught among the mutants the tests ran to an end, a timeout counted as caught, as the
    /// editions count it: from 0 to 100.
    pub fn score(&self) -> f64 {
        let caught = self.count(|fate| matches!(fate, Fate::Caught | Fate::TimedOut));
        let judged = caught + self.count(|fate| *fate == Fate::Missed);
        if judged == 0 {
            return 100.0;
        }
        let whole = |count: usize| f64::from(u32::try_from(count).unwrap_or(u32::MAX));
        100.0 * whole(caught) / whole(judged)
    }
}

/// The mutants of the package, run, with a line on `out` for each the tests missed or timed out
/// on.
pub fn run(options: &Options, out: &mut dyn Write) -> std::result::Result<Summary, Failure> {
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
    let found = parts.find(&project, parts::OPERATORS);
    if found.files.is_empty() && !project.roots.is_empty() {
        return Err(no_site_finder(&options.synsites));
    }
    let live = found
        .mutants
        .iter()
        .enumerate()
        .filter(|(_, mutant)| mutant.skipped.is_none())
        .map(|(index, _)| index)
        .collect();
    let built = parts
        .build(&project, &found, &live, &|_| {})
        .map_err(from_core)?;
    let tests = parts
        .list(&built.artifacts, &project.workspace)
        .map_err(from_core)?;
    let suite = Suite::of(&parts, &project, &built, &tests);
    let limit = suite.baseline()?;
    let summary = run_each(&found, &built, &suite, limit);
    report(&summary, out).map_err(|error| io_failure("output-failed", &error))?;
    Ok(summary)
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
    runs: Vec<(&'a Artifact, Vec<&'a str>)>,
}

impl<'a> Suite<'a> {
    fn of(
        parts: &'a Parts,
        project: &'a Project<Swift>,
        built: &'a Built<Artifact>,
        tests: &'a [Test],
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
    /// may take: five times what the baseline took, and a second, or ten seconds.
    fn baseline(&self) -> std::result::Result<Duration, Failure> {
        let outcomes = self.run(Switches::Off, BASELINE_LIMIT);
        if self.runs.is_empty() || outcomes.iter().any(nothing_ran) {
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
        Ok((took * 5 + Duration::from_secs(1)).max(Duration::from_secs(10)))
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

fn nothing_ran(outcome: &mutastic_core::parts::Outcome) -> bool {
    outcome.failure.as_deref() == Some(NOTHING_RAN)
}

/// Each mutant's fate: the arid are left out, the withdrawn are unviable, and every other is run
/// against every test.
fn run_each(
    found: &Crate<Swift>,
    built: &Built<Artifact>,
    suite: &Suite<'_>,
    limit: Duration,
) -> Summary {
    let mut summary = Summary {
        results: Vec::new(),
        rounds: built.rounds.len(),
        arid: 0,
    };
    for (index, mutant) in found.mutants.iter().enumerate() {
        if mutant.skipped.is_some() {
            summary.arid += 1;
            continue;
        }
        let fate = match built.unviable.get(&index) {
            Some(reason) => Fate::Unviable(reason.clone()),
            None => fate(&suite.run(Switches::Live(mutant.ordinal), limit)),
        };
        let (original, replacement) = match &mutant.change {
            Change::Replaced { before, after } => (before.clone(), after.clone()),
            _ => (String::new(), mutant.replacement.clone()),
        };
        summary.results.push(Result {
            file: shown_path(&mutant.file),
            line: mutant.line,
            operator: mutant.operator,
            original,
            replacement,
            fate,
        });
    }
    summary
}

/// What a mutant's runs say of it. A run that started none of its library's tests learned
/// nothing, and is never a catch, nor a miss: a launcher that runs no tests would otherwise read
/// as every mutant missed.
fn fate(outcomes: &[mutastic_core::parts::Outcome]) -> Fate {
    if outcomes.iter().any(|outcome| outcome.timed_out) {
        return Fate::TimedOut;
    }
    if outcomes.is_empty() || outcomes.iter().any(nothing_ran) {
        return Fate::NotRun;
    }
    if outcomes.iter().any(|outcome| !outcome.passed) {
        Fate::Caught
    } else {
        Fate::Missed
    }
}

/// A line for each mutant the tests missed or timed out on, then the summary.
fn report(summary: &Summary, out: &mut dyn Write) -> io::Result<()> {
    for result in &summary.results {
        let said = match result.fate {
            Fate::Missed => "missed",
            Fate::TimedOut => "timed out",
            _ => continue,
        };
        writeln!(
            out,
            "{said} {}:{} {}: `{}` becomes `{}`",
            result.file, result.line, result.operator, result.original, result.replacement
        )?;
    }
    let count = |wanted: fn(&Fate) -> bool| summary.count(wanted);
    writeln!(
        out,
        "{} mutants: {} caught, {} missed, {} timed out, {} unviable, {} not run; {} arid left \
         out; score {:.1}%; settled in {} build{}",
        summary.results.len(),
        count(|fate| *fate == Fate::Caught),
        count(|fate| *fate == Fate::Missed),
        count(|fate| *fate == Fate::TimedOut),
        count(|fate| matches!(fate, Fate::Unviable(_))),
        count(|fate| *fate == Fate::NotRun),
        summary.arid,
        summary.score(),
        summary.rounds,
        if summary.rounds == 1 { "" } else { "s" }
    )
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

fn io_failure(code: &'static str, error: &io::Error) -> Failure {
    Failure {
        code,
        headline: format!("{}.", error.to_string().trim_end_matches('.')),
        notes: Vec::new(),
        commands: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mutastic_core::parts::Outcome;

    #[test]
    fn a_failed_test_catches_and_a_run_that_started_nothing_never_does() {
        let passed = Outcome::passed();
        let failed = Outcome {
            failures: vec!["M.t()".to_owned()],
            failure: Some("assertion".to_owned()),
            ..Outcome::default()
        };
        let nothing = Outcome {
            failure: Some(NOTHING_RAN.to_owned()),
            ..Outcome::default()
        };
        let timed_out = Outcome {
            timed_out: true,
            ..Outcome::default()
        };
        assert_eq!(fate(&[passed.clone(), failed]), Fate::Caught);
        assert_eq!(fate(std::slice::from_ref(&passed)), Fate::Missed);
        assert_eq!(fate(&[timed_out]), Fate::TimedOut);
        assert_eq!(fate(&[passed, nothing]), Fate::NotRun);
        assert_eq!(fate(&[]), Fate::NotRun);
    }
}
