//! The command line. Until the engine is built, every command says so, as an error a person and
//! a script can both read, and exits as an error does.

use std::process::ExitCode;

use crate::failure::Failure;

/// Runs the command: for now, says the Swift edition isn't ready, on stderr.
pub fn main() -> ExitCode {
    let failure = not_yet();
    eprint!("{failure}");
    ExitCode::from(failure.exit_status())
}

/// The Swift edition can't test anything yet, and what can be tested instead.
pub fn not_yet() -> Failure {
    Failure {
        code: "not-yet",
        headline: "the Swift edition can't test a project yet: it's still being built.".to_string(),
        notes: vec![
            "Until its first release, mutastic tests Java and Rust projects. To test one:"
                .to_string(),
        ],
        commands: vec!["mutastic run <project directory>".to_string()],
    }
}
