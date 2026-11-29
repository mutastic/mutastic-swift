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
        Some((verb, rest)) if verb == "verify" && RUNS_HERE => verify_command(rest),
        Some((verb, _)) if RUNS_HERE && NOT_YET.contains(&verb.as_str()) => {
            Err(not_yet_command(verb))
        }
        _ => Err(not_yet()),
    }
}

/// The commands every edition has that the Swift edition doesn't yet: each says so, by name,
/// rather than run as something else. Their bodies are the editions' own, coming to the core.
const NOT_YET: &[&str] = &["explain", "ignore", "next", "mutants", "gate", "baseline"];

fn not_yet_command(verb: &str) -> Failure {
    Failure {
        code: "not-yet",
        headline: format!("the Swift edition has no `{verb}` yet: it's still being built."),
        notes: vec!["A run, and a run of some mutants by id, work now:".to_owned()],
        commands: vec![
            "mutastic run <package directory>".to_owned(),
            "mutastic verify <id> <package directory>".to_owned(),
        ],
    }
}

/// `verify ID[,ID…] [DIR]`: runs only those mutants, and says of each whether a test catches it
/// now, as every edition's `verify` says it. Passes when every one is caught.
fn verify_command(arguments: &[String]) -> Result<u8, Failure> {
    let (ids, rest): (Vec<&String>, Vec<&String>) = arguments
        .iter()
        .partition(|argument| argument.split(',').all(is_mutant_id));
    let only: Vec<String> = ids
        .iter()
        .flat_map(|ids| ids.split(','))
        .map(str::to_owned)
        .collect();
    if only.is_empty() {
        return Err(usage(
            "verify needs the id of a mutant, `m` and 8 hex digits.",
        ));
    }
    let package = match rest.as_slice() {
        [] => PathBuf::from("."),
        [package] => PathBuf::from(package.as_str()),
        [_, extra, ..] => return Err(usage(&format!("verify takes one directory, not {extra}."))),
    };
    let options = Options {
        package,
        synsites: synsites(),
        threshold: 0,
        operators: vec!["all".to_owned()],
        only,
    };
    let report = run::run(&options)?;
    let (said, settled) = mutastic_core::verify::verified(&report, &options.only);
    print!("{said}");
    Ok(if settled { PASSED } else { BELOW_THRESHOLD })
}

/// `m` and 8 hex digits, as every edition writes a mutant's id.
fn is_mutant_id(word: &str) -> bool {
    word.len() == 9
        && word.starts_with('m')
        && word[1..]
            .chars()
            .all(|character| character.is_ascii_hexdigit())
}

/// `run [DIR] [--threshold=N] [--format=FORMAT] [--report=KIND[,KIND]]`.
fn run_command(arguments: &[String]) -> Result<u8, Failure> {
    let mut package = PathBuf::from(".");
    let mut threshold = 80;
    let mut format = None;
    let mut kinds = Kinds::Default;
    let mut operators = Vec::new();
    let mut only = Vec::new();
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
        } else if let Some(value) = argument.strip_prefix("--operators=") {
            operators.extend(value.split(',').map(str::to_owned));
        } else if let Some(value) = argument.strip_prefix("--only=") {
            only.extend(value.split(',').map(str::to_owned));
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
        operators,
        only,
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
