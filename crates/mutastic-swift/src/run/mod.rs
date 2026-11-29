//! A run, end to end, on Linux or macOS: the core's run of the mutants (`engine::run`), with the
//! Swift edition's parts ([`parts`]) and what only it knows ([`running`]). The core builds every
//! mutant once, runs the tests once with none live and records which mutants each reaches, then
//! runs each mutant against the tests that reach it, side by side, and judges it as every edition
//! does.

pub mod edition;
pub mod order;
pub mod parts;
pub mod running;
pub mod xcode;
pub mod xcode_parts;

use std::path::Path;

use crate::failure::Failure;
use crate::runner::binary::Launcher;
use edition::Swift;

/// What a run of every mutant made, in the core's model, which the core's reports print.
pub type Report = mutastic_core::run::Report<Swift>;

/// What every command needs before it starts: the site finder, and on macOS Xcode's test helper.
/// A failure says how to get the one that isn't there.
pub fn tools_here() -> Result<(), Failure> {
    let synsites = edition::synsites();
    if !synsites.is_file() {
        return Err(Failure {
            code: "no-site-finder",
            headline: format!(
                "the site finder, synsites, isn't at {}.",
                shown_path(&synsites)
            ),
            notes: vec![
                "It's built from the helper package, and kept beside mutastic-swift; \
                 MUTASTIC_SWIFT_SYNSITES names it elsewhere."
                    .to_owned(),
            ],
            commands: vec!["swift build --package-path helper --product synsites".to_owned()],
        });
    }
    Launcher::here().map(drop).map_err(|error| Failure {
        code: "no-xcode",
        headline: format!("Xcode's test helper wasn't found: {error}."),
        notes: vec!["mutastic runs a package's tests on macOS with Xcode's own tools.".to_owned()],
        commands: vec!["xcode-select --install".to_owned()],
    })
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
