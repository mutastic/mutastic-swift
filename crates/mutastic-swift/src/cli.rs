//! The command line, read as every edition reads it: the core's parser takes the line, the help,
//! a mistyped command or option, the variables that stand in for options, the directory and
//! `mutastic.yaml` ([`Parsing`]), and the edition runs what it does, `run` and `verify`, on Linux and
//! macOS. Every other command every edition has says, by name, that it's still being built.

use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;

use mutastic_core::cli::{self, Located, Parsed, Parsing, Prepared};
use mutastic_core::config::Configuration;
use mutastic_core::failure::{Code, Failure as CoreFailure};
use mutastic_core::report::files;

use crate::failure::Failure;
use crate::project::edition::{DEFAULTS, Swift};
use crate::run::{self, Options};

/// The exit status of a run that passed, and one that didn't.
const PASSED: u8 = 0;
const FAILED_RUN: u8 = 1;
/// The status mutastic exits with when it couldn't run, as both editions use.
const COULDNT_RUN: u8 = 2;

/// Whether a run runs here: on Linux, and on macOS with Xcode.
const RUNS_HERE: bool = cfg!(any(target_os = "linux", target_os = "macos"));

impl Parsing for Swift {
    const DEFAULTS: &'static [&'static str] = DEFAULTS;
    const AT_TAKES: &'static str = "--at takes a source file and a line, as --at=Sources/Pricing/Pricing.swift:12, or lines, \
         as :12-20";
    const UNDECLARED: &'static [(&'static str, &'static str)] = &[];
    type Own = ();

    fn own(_: &mut (), _: &str, _: &str) -> Option<Result<(), String>> {
        None
    }

    fn internal(_: &str, _: &str) -> bool {
        false
    }

    /// The directory as typed, when it's a SwiftPM package.
    fn located(
        _: &str,
        typed: &str,
        _: &[mutastic_core::at::At],
        _: &str,
        _: &[String],
    ) -> Result<Located, CoreFailure> {
        if std::path::Path::new(typed).join("Package.swift").is_file() {
            return Ok(Located {
                dir: typed.to_owned(),
                note: None,
            });
        }
        Err(Code::NoProject.with(format!(
            "there's no SwiftPM package in {typed}: it has no Package.swift. Name the package's \
             directory, the one with its Package.swift"
        )))
    }

    fn configured(_: &Configuration) -> Result<(), CoreFailure> {
        Ok(())
    }

    fn project_dir(given: &str) -> Option<PathBuf> {
        let dir = PathBuf::from(given);
        dir.join("Package.swift").is_file().then_some(dir)
    }
}

/// Runs the command.
pub fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match dispatch(&arguments) {
        Ok(status) => ExitCode::from(status),
        Err(Said::Edition(failure)) => {
            eprint!("{failure}");
            ExitCode::from(failure.exit_status())
        }
        Err(Said::Core(failure)) => {
            eprintln!("mutastic: {}", failure.corrected(&arguments));
            ExitCode::from(COULDNT_RUN)
        }
    }
}

/// Why a command couldn't run: in the edition's own words, or the core's.
enum Said {
    Edition(Failure),
    Core(CoreFailure),
}

impl From<Failure> for Said {
    fn from(failure: Failure) -> Self {
        Said::Edition(failure)
    }
}

impl From<CoreFailure> for Said {
    fn from(failure: CoreFailure) -> Self {
        Said::Core(failure)
    }
}

fn dispatch(arguments: &[String]) -> Result<u8, Said> {
    if matches!(
        arguments.first().map(String::as_str),
        Some("--version" | "-V")
    ) {
        println!("mutastic-swift {}", env!("CARGO_PKG_VERSION"));
        return Ok(PASSED);
    }
    let parsed = match cli::prepare::<Swift>(arguments, &|note| eprintln!("{note}"))? {
        Prepared::Usage(help) => {
            eprintln!("{help}");
            return Ok(COULDNT_RUN);
        }
        Prepared::Help(help) => {
            println!("{help}");
            return Ok(PASSED);
        }
        Prepared::Quiet => return Ok(PASSED),
        Prepared::Ready(parsed) => *parsed,
    };
    match arguments.first().map(String::as_str) {
        Some("run") if RUNS_HERE => run_command(&parsed),
        Some("verify") if RUNS_HERE => verify_command(&parsed),
        Some(verb) if RUNS_HERE => Err(not_yet_command(verb).into()),
        _ => Err(not_yet().into()),
    }
}

/// The run's options, from what the core read.
fn options(parsed: &Parsed<()>, package: Option<&String>, only: Vec<String>) -> Options {
    Options {
        package: PathBuf::from(package.map_or(".", String::as_str)),
        synsites: synsites(),
        threshold: parsed.threshold,
        operators: parsed.operators.clone(),
        only,
    }
}

/// `run [DIR]`, with the options every edition's run takes as far as this one has them.
fn run_command(parsed: &Parsed<()>) -> Result<u8, Said> {
    let options = options(parsed, parsed.positional.first(), parsed.only.clone());
    let mut report = run::run(&options)?;
    write_reports(&mut report, parsed)?;
    let format = cli::format(parsed);
    let style = cli::style(parsed, std::io::stdout().is_terminal());
    print!("{}", mutastic_core::report::render(&report, format, style));
    Ok(if report.passed() { PASSED } else { FAILED_RUN })
}

/// `verify ID[,ID…] [DIR]`: runs only those mutants, under every operator, and says of each
/// whether a test catches it now, as every edition's `verify` says it.
fn verify_command(parsed: &Parsed<()>) -> Result<u8, Said> {
    let (ids, slot) = cli::verify_ids(&parsed.positional);
    let mut options = options(parsed, parsed.positional.get(slot), ids);
    options.operators = mutastic_core::config::resolve::<Swift>(&["all".to_owned()], "")?;
    let report = run::run(&options)?;
    let (said, settled) = mutastic_core::verify::verified(&report, &options.only);
    print!("{said}");
    Ok(if settled { PASSED } else { FAILED_RUN })
}

/// Writes the report files `--report` asks for, `mutation.json` and its page unless it says, to
/// `.build/mutastic`, and names them in the report.
fn write_reports(report: &mut run::Report, parsed: &Parsed<()>) -> Result<(), Said> {
    let reports: Vec<_> = parsed.reports.clone().unwrap_or_else(|| {
        files::DEFAULT
            .iter()
            .map(|(kind, path)| (*kind, path.map(str::to_owned)))
            .collect()
    });
    let folder = report.project.mutastic_dir();
    let written = files::write(report, &reports, &folder).map_err(mutastic_core::failure::disk)?;
    let given = PathBuf::from(&report.project.given);
    report.reports = written
        .iter()
        .map(|file| mutastic_core::project::shown(&given, file))
        .collect();
    report.written = written;
    Ok(())
}

/// The commands every edition has that the Swift edition doesn't yet: each says so, by name,
/// rather than run as something else. Their bodies are the editions' own, coming to the core.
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

/// The Swift edition can't test anything on this platform yet, and what can be tested instead.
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
