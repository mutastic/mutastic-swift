//! The command line: `run`, on Linux and macOS, for now. Every other command, and `run` elsewhere,
//! says the Swift edition isn't ready, as an error a person and a script can both read.

use std::path::PathBuf;
use std::process::ExitCode;

use crate::failure::Failure;
use crate::run::{self, Options};

/// The exit status of a run whose score reached the threshold, and one whose didn't.
const PASSED: u8 = 0;
const BELOW_THRESHOLD: u8 = 1;

/// Whether `run` runs here: on Linux, and on macOS with Xcode.
const RUNS_HERE: bool = cfg!(any(target_os = "linux", target_os = "macos"));

/// Runs the command.
pub fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match command(&arguments) {
        Ok(status) => ExitCode::from(status),
        Err(failure) => {
            eprint!("{failure}");
            ExitCode::from(failure.exit_status())
        }
    }
}

fn command(arguments: &[String]) -> Result<u8, Failure> {
    match arguments.split_first() {
        Some((verb, rest)) if verb == "run" && RUNS_HERE => run_command(rest),
        _ => Err(not_yet()),
    }
}

/// `run [DIR] [--threshold=N]`.
fn run_command(arguments: &[String]) -> Result<u8, Failure> {
    let mut package = PathBuf::from(".");
    let mut threshold = 80;
    for argument in arguments {
        if let Some(value) = argument.strip_prefix("--threshold=") {
            threshold = value
                .parse::<u8>()
                .ok()
                .filter(|threshold| *threshold <= 100)
                .ok_or_else(|| usage(&format!("--threshold takes 0 to 100, not {value}.")))?;
        } else if argument.starts_with("--") {
            return Err(usage(&format!("run has no option {argument}.")));
        } else {
            package = PathBuf::from(argument);
        }
    }
    let options = Options {
        package,
        synsites: synsites(),
        threshold,
    };
    let summary = run::run(&options, &mut std::io::stdout())?;
    Ok(if summary.score() >= f64::from(options.threshold) {
        PASSED
    } else {
        BELOW_THRESHOLD
    })
}

/// The site finder: `MUTASTIC_SWIFT_SYNSITES`, or `synsites` beside this binary.
fn synsites() -> PathBuf {
    if let Some(named) = std::env::var_os("MUTASTIC_SWIFT_SYNSITES") {
        return PathBuf::from(named);
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|directory| directory.join("synsites")))
        .unwrap_or_else(|| PathBuf::from("synsites"))
}

fn usage(headline: &str) -> Failure {
    Failure {
        code: "usage",
        headline: headline.to_owned(),
        notes: vec!["To run a package's mutants:".to_owned()],
        commands: vec!["mutastic-swift run <package directory> [--threshold=N]".to_owned()],
    }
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
