//! The command line: `run`, on Linux and macOS, for now. Every other command, and `run` elsewhere,
//! says the Swift edition isn't ready, as an error a person and a script can both read.

use std::path::PathBuf;
use std::process::ExitCode;

use std::io::IsTerminal;

use mutastic_core::report::files::{self, Kind};
use mutastic_core::report::{Format, Style};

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

/// `run [DIR] [--threshold=N] [--format=FORMAT] [--report=KIND[,KIND]]`.
fn run_command(arguments: &[String]) -> Result<u8, Failure> {
    let mut package = PathBuf::from(".");
    let mut threshold = 80;
    let mut format = None;
    let mut kinds = Kinds::Default;
    for argument in arguments {
        if let Some(value) = argument.strip_prefix("--threshold=") {
            threshold = value
                .parse::<u8>()
                .ok()
                .filter(|threshold| *threshold <= 100)
                .ok_or_else(|| usage(&format!("--threshold takes 0 to 100, not {value}.")))?;
        } else if let Some(value) = argument.strip_prefix("--format=") {
            format = Some(Format::parse(value).ok_or_else(|| {
                usage(&format!(
                    "--format takes full, brief, concise, grouped, agent or jsonl, not {value}."
                ))
            })?);
        } else if let Some(value) = argument.strip_prefix("--report=") {
            kinds = Kinds::parse(value).ok_or_else(|| {
                usage(&format!(
                    "--report takes json, html, sarif or none, not {value}."
                ))
            })?;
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
    let mut report = run::run(&options)?;
    write_reports(&mut report, &kinds)?;
    let format = format.unwrap_or_else(default_format);
    let style = Style {
        color: format == Format::Full && std::io::stdout().is_terminal(),
        ..Style::default()
    };
    print!("{}", mutastic_core::report::render(&report, format, style));
    Ok(if report.passed() {
        PASSED
    } else {
        BELOW_THRESHOLD
    })
}

/// The report files a run writes: `mutation.json` and its page unless `--report` says.
enum Kinds {
    Default,
    These(Vec<Kind>),
}

impl Kinds {
    fn parse(value: &str) -> Option<Kinds> {
        if value == "none" {
            return Some(Kinds::These(Vec::new()));
        }
        value
            .split(',')
            .map(|kind| match kind {
                "json" => Some(Kind::Json),
                "html" => Some(Kind::Html),
                "sarif" => Some(Kind::Sarif),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .map(Kinds::These)
    }
}

/// Writes the report files to `.build/mutastic`, and names them in the report.
fn write_reports(report: &mut run::Report, kinds: &Kinds) -> Result<(), Failure> {
    let reports: Vec<(Kind, Option<String>)> = match kinds {
        Kinds::Default => files::DEFAULT
            .iter()
            .map(|(kind, path)| (*kind, path.map(str::to_owned)))
            .collect(),
        Kinds::These(kinds) => kinds.iter().map(|kind| (*kind, None)).collect(),
    };
    let folder = report.project.mutastic_dir();
    let written = files::write(report, &reports, &folder).map_err(|error| Failure {
        code: "disk",
        headline: format!("{error}."),
        notes: Vec::new(),
        commands: Vec::new(),
    })?;
    let given = std::path::Path::new(&report.project.given).to_path_buf();
    report.reports = written
        .iter()
        .map(|file| mutastic_core::project::shown(&given, file))
        .collect();
    report.written = written;
    Ok(())
}

/// Full on a terminal, concise elsewhere, agent for a coding agent, as every edition chooses.
fn default_format() -> Format {
    let named = std::env::var("MUTASTIC_FORMAT").ok();
    if let Some(format) = named.as_deref().and_then(Format::parse) {
        return format;
    }
    if std::env::var_os("MUTASTIC_AGENT").is_some() {
        return Format::Agent;
    }
    if std::io::stdout().is_terminal() {
        Format::Full
    } else {
        Format::Concise
    }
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
        commands: vec![
            "mutastic-swift run <package directory> [--threshold=N] [--format=FORMAT]".to_owned(),
        ],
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
