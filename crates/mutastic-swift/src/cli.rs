//! The command line, read as every edition reads it: the core's parser takes the line, the help,
//! a mistyped command or option, the variables that stand in for options, the directory and
//! `mutastic.yaml` ([`Parsing`]), and every command is the core's, on Linux and macOS, with what the
//! Swift edition gives it ([`crate::commanding`]).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mutastic_core::cli::{self, Located, Parsing, Prepared};
use mutastic_core::command;
use mutastic_core::config::Configuration;
use mutastic_core::failure::{Code, Failure as CoreFailure};
use mutastic_core::gate_count;

use crate::build::args;

use crate::failure::Failure;
use crate::run::edition::{DEFAULTS, Swift};
use crate::run::red;

/// The status mutastic exits with when it couldn't run, as every edition uses.
const COULDNT_RUN: u8 = 2;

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

    /// The directory as typed, when it's a SwiftPM package or holds an Xcode project; a directory
    /// inside one, the project that holds it (the contract's decision 6, as Cargo finds a
    /// package); a directory that isn't there, or is in neither, is refused in the contract's
    /// words, ending in the command to run instead (decision 32).
    fn located(
        _: &str,
        typed: &str,
        _: &[mutastic_core::at::At],
        before: &str,
        options: &[String],
    ) -> Result<Located, CoreFailure> {
        let dir = Path::new(typed);
        if is_project(dir) {
            return Ok(Located {
                dir: typed.to_owned(),
                note: None,
            });
        }
        let line = Line { before, options };
        if !dir.is_dir() {
            return Err(missing(typed, &line));
        }
        if let Some(project) = enclosing(dir) {
            return Ok(Located {
                dir: shown(typed, &project),
                note: None,
            });
        }
        Err(no_project(typed, &line))
    }

    /// The build's arguments, settled from what was typed, the variable or the file.
    fn configured(config: &Configuration) -> Result<(), CoreFailure> {
        crate::build::args::settle(config.build_args.as_deref())
    }

    /// The project's directory, whole and with its links resolved, as the core compares it with
    /// the directory the run is on when it looks for `mutastic.yaml` at or above it: a path from
    /// here, `.`, is above nothing, and the file was never found.
    fn project_dir(given: &str) -> Option<PathBuf> {
        let dir = Path::new(given);
        if !is_project(dir) {
            return None;
        }
        std::fs::canonicalize(dir).ok()
    }
}

/// Whether `dir` holds a SwiftPM package or an Xcode project.
fn is_project(dir: &Path) -> bool {
    dir.join("Package.swift").is_file() || crate::project::xcode::open(dir).is_some()
}

/// The nearest directory above `dir` that holds a SwiftPM package or an Xcode project, with its
/// links resolved: the one `swift build` or Xcode would build `dir` in.
fn enclosing(dir: &Path) -> Option<PathBuf> {
    let here = std::fs::canonicalize(dir).ok()?;
    here.ancestors()
        .skip(1)
        .find(|above| is_project(above))
        .map(Path::to_path_buf)
}

/// `project` as the person would type it where they are: from the current directory, or whole
/// when they gave a whole path.
fn shown(typed: &str, project: &Path) -> String {
    if Path::new(typed).is_absolute() {
        return project.display().to_string();
    }
    let cwd = std::env::current_dir()
        .and_then(std::fs::canonicalize)
        .unwrap_or_default();
    let relative = mutastic_core::config::relative(&cwd, project);
    if relative.as_os_str().is_empty() {
        ".".to_owned()
    } else {
        relative.display().to_string()
    }
}

/// The command as typed, around its directory: the command and its words before the directory
/// (`run`, `verify m1a2b3c4d`), and its options, each quoted for a shell. What a refusal offers
/// instead is this line with only the directory changed.
struct Line<'a> {
    before: &'a str,
    options: &'a [String],
}

impl Line<'_> {
    /// The line on `dir`, to copy: as the Rust edition writes it, without the directory when it's
    /// `.`, and a placeholder such as `<project directory>` as it is.
    fn on(&self, dir: &str) -> String {
        let quoted = if dir.starts_with('<') {
            dir.to_owned()
        } else {
            cli::shell(dir)
        };
        let words = std::iter::once(self.before)
            .chain((dir != ".").then_some(quoted.as_str()))
            .chain(self.options.iter().map(String::as_str));
        format!("  mutastic {}", words.collect::<Vec<_>>().join(" "))
    }
}

/// `typed` isn't a directory: said as typed, and where it was looked for when typed from here; then
/// a directory beside it a slip away from its name, else the project it would be in, else a
/// directory to name, each with the command again on it.
fn missing(typed: &str, line: &Line) -> CoreFailure {
    let path = Path::new(typed);
    let headline = if path.is_absolute() {
        format!("there's no directory {typed}.")
    } else {
        let cwd = std::env::current_dir().unwrap_or_default();
        format!("there's no directory {typed} in {}.", cwd.display())
    };
    let instead = beside(typed, line)
        .or_else(|| project_there(typed, line))
        .unwrap_or_else(|| {
            format!(
                "Name a directory that holds a project:\n{}",
                line.on("<project directory>")
            )
        });
    Code::NoDirectory.with(format!("{headline}\n{instead}"))
}

/// The directory `typed` would be in, as typed: `.` for a name typed alone.
fn parent_typed(typed: &str) -> &str {
    match typed.trim_end_matches('/').rsplit_once('/') {
        Some(("", _)) => "/",
        Some((parent, _)) => parent,
        None => ".",
    }
}

/// A directory beside `typed`'s a slip away from its name, and the command on it.
fn beside(typed: &str, line: &Line) -> Option<String> {
    let name = typed.trim_end_matches('/').rsplit('/').next()?;
    let parent = parent_typed(typed);
    let mut folders: Vec<String> = std::fs::read_dir(parent)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|folder| !folder.starts_with('.'))
        .collect();
    folders.sort();
    let close = tastic_output::similar::closest(name, folders.iter().map(String::as_str))?;
    let instead = match parent {
        "." if !typed.starts_with("./") => close.to_owned(),
        "/" => format!("/{close}"),
        parent => format!("{parent}/{close}"),
    };
    Some(format!(
        "There's a directory called {instead}. To test it:\n{}",
        line.on(&instead)
    ))
}

/// The project the directory `typed` would be in, the nearest at or above where it would be,
/// named by its directory's name as the other editions name it, and the command on it.
fn project_there(typed: &str, line: &Line) -> Option<String> {
    let parent = Path::new(parent_typed(typed));
    let real = std::fs::canonicalize(parent).ok()?;
    let project = real.ancestors().find(|above| is_project(above))?;
    let dir = shown(typed, project);
    let name = project
        .file_name()
        .map_or_else(|| dir.clone(), |name| name.to_string_lossy().into_owned());
    let kind = if project.join("Package.swift").is_file() {
        "package"
    } else {
        "project"
    };
    let which = if parent_typed(typed) == "." && !typed.starts_with("./") {
        "here"
    } else {
        "there"
    };
    let place = if dir == "." {
        String::new()
    } else {
        format!(", in {dir}")
    };
    Some(format!(
        "The {kind} {which} is {name}{place}. To test it:\n{}",
        line.on(&dir)
    ))
}

/// No project in `typed` or above it: where mutastic looked, for what, and the command on the
/// project instead, as the other editions say it.
fn no_project(typed: &str, line: &Line) -> CoreFailure {
    let place = if typed == "." {
        "here".to_owned()
    } else {
        format!("in {typed}")
    };
    let looked = std::fs::canonicalize(typed).unwrap_or_else(|_| PathBuf::from(typed));
    Code::NoProject.with(format!(
        "there's no project {place} for mutastic to test.\n\
         It looked in {} and every directory above it, for a Package.swift, an .xcodeproj or an \
         .xcworkspace.\n\
         Go to your project, or name its directory:\n{}",
        looked.display(),
        line.on("<project directory>")
    ))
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
            let status = failure.exit_status();
            let said = failure.to_string();
            let message = said.strip_prefix("mutastic: ").unwrap_or(&said).trim_end();
            let code = Code::ALL
                .iter()
                .chain(Code::XCODE)
                .chain(Code::SHARED)
                .copied()
                .find(|code| code.name() == failure.code)
                .unwrap_or(Code::Other);
            run_failed(&arguments, &code.with(message), status);
            ExitCode::from(status)
        }
        Err(Said::Core(failure)) => {
            let status = failure.code.exit();
            let mut said = failure.corrected(&arguments);
            said.message = args::with_ending(&said.to_string());
            if said.code == Code::RedBaseline {
                said.message = red::way_past(&said.message, cli::agent_format(&arguments));
            }
            eprintln!("mutastic: {}", said.message);
            run_failed(&arguments, &said, status);
            ExitCode::from(status)
        }
    }
}

/// In the agent and jsonl formats, a failure ends the stream as every edition ends it: the
/// `run-failed` event on stdout, which is all a tool reading the stream reads (the contract's
/// decision 2).
fn run_failed(arguments: &[String], failure: &CoreFailure, status: u8) {
    if cli::streams_events(arguments) {
        let directory = cli::directory_typed(arguments);
        println!(
            "{}",
            mutastic_core::report::run_failed::<Swift>(failure, &directory, status)
        );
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
    // `init` reads no package and builds nothing: it answers wherever the binary runs.
    if arguments.first().map(String::as_str) == Some("init") {
        return command::init::<Swift>(&parsed).map_err(Said::from);
    }
    // `doctor` reads files alone, so it says what's wrong where Swift or its tools are missing too.
    if arguments.first().map(String::as_str) == Some("doctor") {
        return command::doctor::<Swift>(&parsed).map_err(Said::from);
    }
    if !RUNS_HERE {
        return Err(elsewhere(std::env::consts::OS).into());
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

/// The Swift edition runs where Swift's tests run with the tools it drives, macOS and Linux: on
/// `os`, Windows or another, it's refused, with how to run it from there.
pub fn elsewhere(os: &str) -> Failure {
    let here = match os {
        "windows" => "Windows",
        other => other,
    };
    Failure {
        code: "not-yet",
        headline: format!(
            "the Swift edition tests Swift projects on macOS and Linux, and this is {here}."
        ),
        notes: vec![
            "On Windows, run it in WSL, which is Linux, with Swift and mutastic installed there:"
                .to_owned(),
        ],
        commands: vec!["wsl mutastic run <project directory>".to_owned()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_is_refused_with_the_way_to_run_it_from_there() {
        assert_eq!(
            elsewhere("windows").to_string(),
            "mutastic: the Swift edition tests Swift projects on macOS and Linux, and this is \
             Windows.\nOn Windows, run it in WSL, which is Linux, with Swift and mutastic \
             installed there:\n  wsl mutastic run <project directory>\n"
        );
    }
}
