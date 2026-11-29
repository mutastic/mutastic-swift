//! The command line, read as every edition reads it: the core's parser takes the line, the help,
//! a mistyped command or option, the variables that stand in for options, the directory and
//! `mutastic.yaml` ([`Parsing`]), and every command is the core's, on Linux and macOS, with what the
//! Swift edition gives it ([`crate::commanding`]).

use std::path::PathBuf;
use std::process::ExitCode;

use mutastic_core::cli::{self, Located, Parsing, Prepared};
use mutastic_core::command;
use mutastic_core::config::Configuration;
use mutastic_core::failure::{Code, Failure as CoreFailure};
use mutastic_core::gate_count;

use crate::build::args;

use crate::failure::Failure;
use crate::run::edition::{DEFAULTS, Swift};

/// The status mutastic exits with when it couldn't run, as every edition uses.
const COULDNT_RUN: u8 = 2;
/// The status when the tests fail without any mutant, as the Rust edition exits.
const TESTS_FAIL: u8 = 3;

/// Whether a run runs here: on Linux, and on macOS with Xcode.
const RUNS_HERE: bool = cfg!(any(target_os = "linux", target_os = "macos"));

impl Parsing for Swift {
    const DEFAULTS: &'static [&'static str] = DEFAULTS;
    const AT_TAKES: &'static str = "--at takes a source file and a line, as --at=Sources/Pricing/Pricing.swift:12, or lines, \
         as :12-20";
    const UNDECLARED: &'static [(&'static str, &'static str)] = &[];
    type Own = ();

    /// `--scheme`, the Xcode project's scheme a run uses, and `--build-system`, which build a
    /// directory with both a package and an Xcode project uses.
    fn own(_: &mut (), name: &str, value: &str) -> Option<Result<(), String>> {
        match name {
            "scheme" => {
                crate::run::xcode::scheme(value);
                Some(Ok(()))
            }
            "build-system" => Some(crate::run::xcode::set_build_system(value)),
            _ => None,
        }
    }

    fn internal(_: &str, _: &str) -> bool {
        false
    }

    /// The directory as typed, when it's a SwiftPM package or holds an Xcode project.
    fn located(
        _: &str,
        typed: &str,
        _: &[mutastic_core::at::At],
        _: &str,
        _: &[String],
    ) -> Result<Located, CoreFailure> {
        if is_project(std::path::Path::new(typed)) {
            return Ok(Located {
                dir: typed.to_owned(),
                note: None,
            });
        }
        Err(Code::NoProject.with(format!(
            "there's no Swift project in {typed}: it has no Package.swift, .xcodeproj or \
             .xcworkspace. Name the project's directory, the one with one of them"
        )))
    }

    /// The build's arguments, settled from what was typed, the variable or the file.
    fn configured(config: &Configuration) -> Result<(), CoreFailure> {
        crate::build::args::settle(config.build_args.as_deref())
    }

    fn project_dir(given: &str) -> Option<PathBuf> {
        let dir = PathBuf::from(given);
        is_project(&dir).then_some(dir)
    }
}

/// Whether `dir` holds a SwiftPM package or an Xcode project.
fn is_project(dir: &std::path::Path) -> bool {
    dir.join("Package.swift").is_file() || crate::project::xcode::open(dir).is_some()
}

/// Runs the command: the gate's count, when this process is one, or the command the line names.
pub fn main() -> ExitCode {
    if gate_count::active() {
        let arguments: Vec<std::ffi::OsString> = std::env::args_os().collect();
        return gate_count::run::<Swift>(&arguments);
    }
    let line: Vec<String> = std::env::args().skip(1).collect();
    // Nothing after `--` is mutastic's own: it's what `swift build` gets.
    let (own, build) = args::split_line(&line);
    if let Some(build) = build {
        args::typed(build);
    }
    let arguments = cli::joined::<Swift>(own);
    match dispatch(&arguments) {
        Ok(status) => status,
        Err(Said::Edition(failure)) => {
            eprint!("{failure}");
            ExitCode::from(failure.exit_status())
        }
        Err(Said::Core(failure)) => {
            let status = if failure.code == Code::RedBaseline {
                TESTS_FAIL
            } else {
                COULDNT_RUN
            };
            let said = failure.corrected(&arguments);
            eprintln!("mutastic: {}", args::with_ending(&said.to_string()));
            ExitCode::from(status)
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

fn dispatch(arguments: &[String]) -> Result<ExitCode, Said> {
    if matches!(
        arguments.first().map(String::as_str),
        Some("--version" | "-V")
    ) {
        println!("mutastic-swift {}", env!("CARGO_PKG_VERSION"));
        return Ok(ExitCode::SUCCESS);
    }
    let parsed = match cli::prepare::<Swift>(arguments, &|note| eprintln!("{note}"))? {
        Prepared::Usage(help) => {
            eprintln!("{help}");
            return Ok(ExitCode::from(COULDNT_RUN));
        }
        Prepared::Help(help) => {
            println!("{help}");
            return Ok(ExitCode::SUCCESS);
        }
        Prepared::Quiet => return Ok(ExitCode::SUCCESS),
        Prepared::Ready(parsed) => *parsed,
    };
    if !RUNS_HERE {
        return Err(not_yet().into());
    }
    crate::run::tools_here()?;
    let ran = match arguments.first().map(String::as_str) {
        Some("run") => command::run::<Swift>(&parsed),
        Some("verify") => command::verify::<Swift>(&parsed),
        Some("explain") => command::explain::<Swift>(&parsed),
        Some("ignore") => command::ignore::<Swift>(&parsed),
        Some("gate") => command::gate::gate_command::<Swift>(&parsed),
        Some("mutants") => command::mutants::mutants::<Swift>(&parsed),
        Some("next") => command::next::<Swift>(&parsed),
        Some("baseline") => command::baseline_command::<Swift>(&parsed),
        _ => Err(Code::UnknownCommand.with(format!(
            "mutastic has no command {}",
            arguments.first().map_or("", String::as_str)
        ))),
    };
    Ok(ran?)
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
