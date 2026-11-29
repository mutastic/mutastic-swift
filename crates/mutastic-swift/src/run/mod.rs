//! A run, end to end, on Linux or macOS: copy the package, find its sites, write every mutant into the
//! copy and settle the build, run the tests once unmutated, then once for each mutant.
//!
//! Until the editions share an engine crate, this is the thin adapter between the Swift parts and
//! the family's words: a mutant's fate is caught, missed, timed out, unviable or not run, and the
//! score is the caught among those the tests ran to an end. Every test runs against every mutant,
//! as there's no coverage yet, and the output is a line a mutant the tests missed and a summary.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::build::settle::{self, Build, Mutated, Settled};
use crate::build::{runtime, sites};
use crate::failure::Failure;
use crate::project::{copy, package};
use crate::runner::baseline::{self, Baseline};
use crate::runner::binary::{self, Launcher, Run};
use crate::runner::{Library, Outcome, Report};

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
    /// No test started, so nothing was learned: never a catch.
    NotRun,
    /// It doesn't compile: the compiler's reason.
    Unviable(String),
}

/// A mutant and its fate.
#[derive(Debug, Clone)]
pub struct Result {
    /// Its file, from the package's top.
    pub file: String,
    /// What the finder said of it.
    pub site: sites::Site,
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

/// The mutants of the package, run, with a line on `out` for each the tests missed.
pub fn run(options: &Options, out: &mut dyn Write) -> std::result::Result<Summary, Failure> {
    let copy = options.package.join(".build/mutastic/copy");
    copy::copy_package(&options.package, &copy)
        .map_err(|error| io_failure("copy-failed", &error))?;
    let (files, arid) = mutated(options, &copy)?;
    let settled = settle::settle(&files, || build(&copy)).map_err(|stalled| Failure {
        code: "build-failed",
        headline: "the copy with every mutant written didn't settle.".to_owned(),
        notes: vec![stalled.to_string()],
        commands: Vec::new(),
    })?;
    let bundle = binary::bundle_in(&copy.join(".build/debug"))
        .map_err(|error| io_failure("no-test-binary", &error))?
        .ok_or_else(|| Failure {
            code: "no-test-binary",
            headline: "the build made no test binary to run.".to_owned(),
            notes: vec!["A package needs a test target for mutastic to run its tests.".to_owned()],
            commands: Vec::new(),
        })?;
    let scratch = options.package.join(".build/mutastic/runs");
    std::fs::create_dir_all(&scratch).map_err(|error| io_failure("copy-failed", &error))?;
    let launcher = Launcher::here().map_err(|error| Failure {
        code: "no-xcode",
        headline: format!("Xcode's test helper wasn't found: {error}."),
        notes: vec!["mutastic runs a package's tests on macOS with Xcode's own tools.".to_owned()],
        commands: vec!["xcode-select --install".to_owned()],
    })?;
    let unlimited = Tests {
        bundle: &bundle,
        scratch: &scratch,
        copy: &copy,
        limit: BASELINE_LIMIT,
        launcher: &launcher,
        libraries: Vec::new(),
    };
    let (baseline, libraries) = baseline_of(&unlimited)?;
    let tests = Tests {
        limit: baseline.limit_for_all(),
        libraries,
        ..unlimited
    };
    let mut summary = run_each(&files, &settled, &tests);
    summary.arid = arid;
    report(&summary, out).map_err(|error| io_failure("output-failed", &error))?;
    Ok(summary)
}

/// Every file of the package's mutated targets, with its sites, numbered from 1 across the
/// package, and the runtime written beside each target's sources in the copy; and how many sites
/// were arid, which are left out.
fn mutated(options: &Options, copy: &Path) -> std::result::Result<(Vec<Mutated>, usize), Failure> {
    let targets =
        package::targets(&options.package).map_err(|error| io_failure("no-package", &error))?;
    let sources: Vec<PathBuf> = targets
        .iter()
        .flat_map(|target| target.sources.clone())
        .collect();
    let found = find_sites(&options.synsites, &options.package, &sources)?;
    let mut number = 0;
    let mut arid = 0;
    let mut files = Vec::new();
    for file in found {
        let source = std::fs::read_to_string(options.package.join(&file.file))
            .map_err(|error| io_failure("unreadable", &error))?;
        let sites = file
            .sites
            .into_iter()
            .filter(|site| {
                arid += usize::from(site.arid.is_some());
                site.arid.is_none()
            })
            .map(|site| {
                number += 1;
                (number, site)
            })
            .collect();
        files.push(Mutated {
            path: copy.join(&file.file),
            source,
            sites,
        });
    }
    for target in &targets {
        std::fs::write(copy.join(&target.path).join(runtime::FILE), runtime::SOURCE)
            .map_err(|error| io_failure("copy-failed", &error))?;
    }
    Ok((files, arid))
}

fn find_sites(
    synsites: &Path,
    package: &Path,
    sources: &[PathBuf],
) -> std::result::Result<Vec<sites::FileSites>, Failure> {
    let output = Command::new(synsites)
        .args(sources)
        .current_dir(package)
        .output()
        .map_err(|error| Failure {
            code: "no-site-finder",
            headline: format!(
                "the site finder, {}, didn't start: {error}.",
                synsites.display()
            ),
            notes: vec!["Build it, or name it with MUTASTIC_SWIFT_SYNSITES:".to_owned()],
            commands: vec!["swift build --package-path helper --product synsites".to_owned()],
        })?;
    let read = sites::read(&String::from_utf8_lossy(&output.stdout));
    read.map_err(|unreadable| Failure {
        code: "site-finder-unread",
        headline: format!("{unreadable}."),
        notes: Vec::new(),
        commands: Vec::new(),
    })
}

/// `swift build --build-tests` in the copy.
fn build(copy: &Path) -> io::Result<Build> {
    let output = Command::new("swift")
        .args(["build", "--build-tests", "--package-path"])
        .arg(copy)
        .output()?;
    Ok(Build {
        passed: output.status.success(),
        output: format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    })
}

/// How long the unmutated tests may take, before they're taken to hang.
const BASELINE_LIMIT: Duration = Duration::from_secs(30 * 60);

/// The tests, run once with no mutant live: a red baseline stops the run.
/// And the libraries whose tests it started, each of which a mutant's run must start too.
fn baseline_of(tests: &Tests<'_>) -> std::result::Result<(Baseline, Vec<Library>), Failure> {
    let report = run_live(tests, 0).map_err(|error| io_failure("test-run-failed", &error))?;
    let baseline = baseline::check(&report).map_err(|red| red.failure())?;
    let libraries = [Library::SwiftTesting, Library::XCTest]
        .into_iter()
        .filter(|library| started(&report, *library))
        .collect();
    Ok((baseline, libraries))
}

/// Whether the run started any of `library`'s tests.
fn started(report: &Report, library: Library) -> bool {
    report.results.iter().any(|result| {
        result.test.library == library && !matches!(result.outcome, Outcome::Skipped { .. })
    })
}

/// The tests, with mutant `live` live, 0 for none, within the run's limit.
fn run_live(tests: &Tests<'_>, live: u32) -> io::Result<Report> {
    let run = Run {
        tests: Vec::new(),
        // The same hash seed every run: a dictionary's order otherwise changes from one run to the
        // next, and a mutant of a sort over its keys (swift-log's `StreamLogHandler`) is caught in
        // one run and missed in the next.
        environment: vec![
            ("MUTASTIC_ACTIVE".into(), live.to_string().into()),
            ("SWIFT_DETERMINISTIC_HASHING".into(), "1".into()),
        ],
        limit: Some(tests.limit),
        launcher: tests.launcher.clone(),
    };
    binary::run(tests.bundle, &run, tests.scratch)
}

/// Where the mutants' tests run, and how long each run may take.
struct Tests<'a> {
    bundle: &'a Path,
    scratch: &'a Path,
    copy: &'a Path,
    limit: Duration,
    launcher: &'a Launcher,
    /// The libraries whose tests the baseline started.
    libraries: Vec<Library>,
}

/// Each mutant's fate: the withdrawn are unviable, and every other is run against every test.
fn run_each(files: &[Mutated], settled: &Settled, tests: &Tests<'_>) -> Summary {
    let mut summary = Summary {
        results: Vec::new(),
        rounds: settled.rounds,
        arid: 0,
    };
    for file in files {
        let name = file
            .path
            .strip_prefix(tests.copy)
            .unwrap_or(&file.path)
            .display()
            .to_string();
        for (number, site) in &file.sites {
            let fate = match settled.withdrawn.get(number) {
                Some(withdrawn) => Fate::Unviable(withdrawn.reason()),
                None => fate(run_live(tests, *number), &tests.libraries),
            };
            summary.results.push(Result {
                file: name.clone(),
                site: site.clone(),
                fate,
            });
        }
    }
    summary
}

/// What a mutant's run says of it. A failure to run, or a run in which a library whose tests the
/// baseline started starts none, learned nothing, and is never a catch, nor a miss: a launcher
/// that runs no tests would otherwise read as every mutant missed.
fn fate(report: io::Result<Report>, libraries: &[Library]) -> Fate {
    let Ok(report) = report else {
        return Fate::NotRun;
    };
    if report.timed_out {
        return Fate::TimedOut;
    }
    let all_started = libraries.iter().all(|library| started(&report, *library));
    if !report.started_any() || !all_started {
        return Fate::NotRun;
    }
    let failed = report.results.iter().any(|result| {
        matches!(
            result.outcome,
            Outcome::Failed { .. } | Outcome::Unfinished | Outcome::Crashed
        )
    });
    if failed || report.crashed() {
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
        let site = &result.site;
        writeln!(
            out,
            "{said} {}:{} {}: `{}` becomes `{}`",
            result.file, site.line, site.operator, site.original, site.replacement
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
    use crate::runner::{Library, TestId, TestResult};

    fn report(outcomes: &[Outcome], ended: bool, timed_out: bool) -> Report {
        Report {
            results: outcomes
                .iter()
                .map(|outcome| TestResult {
                    test: TestId {
                        library: Library::SwiftTesting,
                        id: "M.t()".to_owned(),
                    },
                    outcome: outcome.clone(),
                    took: None,
                })
                .collect(),
            ended,
            timed_out,
        }
    }

    #[test]
    fn a_failed_test_catches_and_a_run_in_which_nothing_started_never_does() {
        let failed = Outcome::Failed { issues: Vec::new() };
        assert_eq!(
            fate(Ok(report(&[Outcome::Passed, failed], true, false)), &[]),
            Fate::Caught
        );
        assert_eq!(
            fate(Ok(report(&[Outcome::Passed], true, false)), &[]),
            Fate::Missed
        );
        assert_eq!(
            fate(Ok(report(&[Outcome::Unfinished], false, false)), &[]),
            Fate::Caught
        );
        assert_eq!(
            fate(Ok(report(&[Outcome::TimedOut], false, true)), &[]),
            Fate::TimedOut
        );
        assert_eq!(fate(Ok(report(&[], false, false)), &[]), Fate::NotRun);
        assert_eq!(fate(Err(io::Error::other("no binary")), &[]), Fate::NotRun);
    }

    #[test]
    fn a_library_the_baseline_ran_that_runs_nothing_against_a_mutant_learns_nothing() {
        // Swift Testing's test passed; XCTest, which the baseline ran, started nothing.
        let only_swift_testing = report(&[Outcome::Passed], true, false);
        assert_eq!(
            fate(
                Ok(only_swift_testing.clone()),
                &[Library::SwiftTesting, Library::XCTest]
            ),
            Fate::NotRun
        );
        assert_eq!(
            fate(Ok(only_swift_testing), &[Library::SwiftTesting]),
            Fate::Missed
        );
    }
}
