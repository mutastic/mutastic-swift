//! A run, end to end, on Linux or macOS: the core's run of the mutants (`engine::run`), with the
//! Swift edition's parts ([`parts`]) and what only it knows ([`running`]). The core builds every
//! mutant once, runs the tests once with none live and records which mutants each reaches, then
//! runs each mutant against the tests that reach it, side by side, and judges it as every edition
//! does.

pub mod edition;
pub mod parts;
pub mod private_classes;
pub mod red;
pub mod running;
pub mod squeeze;
pub mod suggest;
pub mod turned_off;
pub mod xcode;
pub mod xcode_parts;

use std::ffi::OsString;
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
    swift_here()?;
    Launcher::here().map(drop).map_err(|error| Failure {
        code: "no-xcode",
        headline: format!("Xcode's test helper wasn't found: {error}."),
        notes: vec!["mutastic runs a package's tests on macOS with Xcode's own tools.".to_owned()],
        commands: vec!["xcode-select --install".to_owned()],
    })
}

/// A Swift the edition can build a project's tests with: one on the `PATH`, and 6.0 or later, as
/// the Java edition refuses a JDK older than its own and names the one it needs.
fn swift_here() -> Result<(), Failure> {
    let toolchain = edition::Toolchain::here();
    let (oldest_major, oldest_minor) = edition::OLDEST_SWIFT;
    let found = match toolchain.new_enough() {
        Some(true) => return Ok(()),
        Some(false) => format!("the swift on the PATH is {}", toolchain.version),
        None => "there's no swift on the PATH".to_owned(),
    };
    Err(Failure {
        code: "no-build-tool",
        headline: format!(
            "{found}, and the Swift edition builds and runs a project's tests with Swift \
             {oldest_major}.{oldest_minor} or later."
        ),
        notes: vec![
            "Install Swift 6 from swift.org, or Xcode 16 or later on macOS, and put it first on \
             the PATH:"
                .to_owned(),
        ],
        commands: vec!["https://www.swift.org/install/".to_owned()],
    })
}

/// The variables a test process is given: the live mutant's number, 0 for none, the same hash seed
/// every run, and proptastic's settings ([`proptastic`]). A dictionary's order otherwise changes
/// from one run to the next, and a mutant of a sort over its keys (swift-log's
/// `StreamLogHandler`) is caught in one run and missed in the next.
pub fn environment(live: u32) -> Vec<(OsString, OsString)> {
    let mut variables = vec![
        ("MUTASTIC_ACTIVE".into(), live.to_string().into()),
        ("SWIFT_DETERMINISTIC_HASHING".into(), "1".into()),
    ];
    variables.extend(proptastic(std::env::var_os("PROPTASTIC_SEED")));
    variables
}

/// What every test process is told of proptastic, the family's property tests, whatever the
/// person's shell or CI says (decision 31), so a run's inputs hang on the code and the seed alone:
/// - its saved failures, events, corpus and colour off. A failure one mutant's run saves would be
///   replayed first by every run after it, the guard's of each test on its own among them.
/// - the `local` profile, each test's own tries, no time budget, the certainty by default,
///   shrinking on and the redraws off. A blank setting is one not set, as proptastic reads it.
/// - the run's seed, 0, unless the person set one of `their` own.
fn proptastic(their: Option<OsString>) -> Vec<(OsString, OsString)> {
    let mut variables: Vec<(OsString, OsString)> = [
        ("PROPTASTIC_REPLAY", "false"),
        ("PROPTASTIC_EVENTS", "false"),
        ("PROPTASTIC_CORPUS", "off"),
        ("PROPTASTIC_COLOR", "never"),
        ("PROPTASTIC_PROFILE", "local"),
        ("PROPTASTIC_TRIES", ""),
        ("PROPTASTIC_BUDGET", ""),
        ("PROPTASTIC_CERTAINTY", ""),
        ("PROPTASTIC_SHRINK", "true"),
        ("PROPTASTIC_REDRAWS", "0"),
    ]
    .map(|(name, value)| (name.into(), value.into()))
    .into();
    // Said even where it's theirs: `xcodebuild` passes a test only the variables it's given.
    let seed = their.unwrap_or_else(|| "0x0".into());
    variables.push(("PROPTASTIC_SEED".into(), seed));
    variables
}

/// A file's path as the run shows it, `/` between its parts.
pub fn shown_path(path: &Path) -> String {
    mutastic_core::project::slashed(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `variables` set `name` to, the last said.
    fn said(variables: &[(OsString, OsString)], name: &str) -> Option<String> {
        let (_, value) = variables.iter().rfind(|(set, _)| set == name)?;
        Some(value.to_string_lossy().into_owned())
    }

    #[test]
    fn a_test_process_is_told_the_live_mutant_one_hash_seed_and_proptastics_settings() {
        let variables = environment(7);
        assert_eq!(said(&variables, "MUTASTIC_ACTIVE").as_deref(), Some("7"));
        assert_eq!(
            said(&variables, "SWIFT_DETERMINISTIC_HASHING").as_deref(),
            Some("1")
        );
        assert_eq!(
            said(&variables, "PROPTASTIC_REPLAY").as_deref(),
            Some("false")
        );
    }

    /// Decision 31's list, whole, so a setting dropped from it fails here.
    #[test]
    fn proptastic_saves_nothing_and_spends_what_each_test_asks() {
        let listed: Vec<String> = proptastic(None)
            .iter()
            .map(|(name, value)| format!("{}={}", name.display(), value.display()))
            .collect();
        assert_eq!(
            listed,
            [
                "PROPTASTIC_REPLAY=false",
                "PROPTASTIC_EVENTS=false",
                "PROPTASTIC_CORPUS=off",
                "PROPTASTIC_COLOR=never",
                "PROPTASTIC_PROFILE=local",
                "PROPTASTIC_TRIES=",
                "PROPTASTIC_BUDGET=",
                "PROPTASTIC_CERTAINTY=",
                "PROPTASTIC_SHRINK=true",
                "PROPTASTIC_REDRAWS=0",
                "PROPTASTIC_SEED=0x0",
            ]
        );
    }

    #[test]
    fn a_persons_own_proptastic_seed_is_kept() {
        let variables = proptastic(Some("0x2a".into()));
        assert_eq!(said(&variables, "PROPTASTIC_SEED").as_deref(), Some("0x2a"));
    }
}
