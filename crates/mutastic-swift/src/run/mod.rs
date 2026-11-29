//! A run, end to end, on Linux or macOS: the core's run of the mutants (`engine::run`), with the
//! Swift edition's parts ([`parts`]) and what only it knows ([`running`]). The core builds every
//! mutant once, runs the tests once with none live and records which mutants each reaches, then
//! runs each mutant against the tests that reach it, side by side, and judges it as every edition
//! does.

pub mod edition;
pub mod parts;
pub mod running;

use std::path::{Path, PathBuf};

use mutastic_core::engine;
use mutastic_core::parts::ProjectReader;
use mutastic_core::run::Catches;
use mutastic_core::watch::History;

use crate::failure::Failure;
use crate::runner::binary::Launcher;
use edition::Swift;

/// What a run is given.
#[derive(Debug, Clone)]
pub struct Options {
    /// The package's directory.
    pub package: PathBuf,
    /// The site finder.
    pub synsites: PathBuf,
    /// The score, from 0 to 100, the run must reach.
    pub threshold: f64,
    /// The operators to run, as `--operators`, mutastic.yaml's `operators:` or the defaults
    /// choose them.
    pub operators: Vec<&'static str>,
    /// `--only`: the mutants to run, by id; none for every one. Each one's fate is the verdict.
    pub only: Vec<String>,
    /// How many mutants run side by side.
    pub workers: usize,
}

/// What a run of every mutant made, in the core's model, which the core's reports print.
pub type Report = mutastic_core::run::Report<Swift>;

/// The mutants of the package, run by the core: its report of each one's fate.
pub fn run(options: &Options) -> Result<Report, Failure> {
    let launcher = Launcher::here().map_err(|error| Failure {
        code: "no-xcode",
        headline: format!("Xcode's test helper wasn't found: {error}."),
        notes: vec!["mutastic runs a package's tests on macOS with Xcode's own tools.".to_owned()],
        commands: vec!["xcode-select --install".to_owned()],
    })?;
    let swift = Swift {
        synsites: options.synsites.clone(),
        launcher,
    };
    let given = options.package.display().to_string();
    let project = swift.read(&given).map_err(from_core)?;
    let engine_options = engine::Options {
        only: options.only.clone(),
        among: None,
        operators: options.operators.clone(),
        threshold: options.threshold,
        workers: options.workers.max(1),
        since: None,
        rules: Vec::new(),
        suggestions: false,
        shard: None,
        force_coverage: false,
        catches: Catches {
            confirm: false,
            every: false,
        },
        exclude_tests: Vec::new(),
        audit_arid: false,
        timeout_ceiling: None,
        history: History::default(),
        own: (),
    };
    engine::run(&swift, &project, &engine_options, &|_| {}).map_err(from_core)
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
