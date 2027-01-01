//! Settling the one build: write every live mutant, build, and withdraw the mutants the compiler's
//! errors blame, until it builds. A withdrawn mutant is unviable, with the compiler's message.
//!
//! An error inside a mutant's own copy names it. One that isn't, since Swift types a statement, a
//! closure and the call it's passed to together, is blamed as near to it as the code says: on the
//! arm around it, written; else on the mutants of the innermost closure holding its line; else on
//! those of the declaration holding it. Each round withdraws for every error it reads at once, as
//! the compiler often finds one more each time. An error none of these reach stops the loop and
//! says where it is, rather than build forever.
//!
//! A build can also fail with no error at all, when the compiler crashes: then the mutants of the
//! declaration the crash dump names, else of its files, else every live one, are bisected, half
//! switched off a build, until the one the crash goes with is withdrawn, its reason that the
//! compiler crashed building it. Each of those builds counts toward the most a settle takes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use super::crash;
use super::sites::{Site, Span};
use super::write::{self, Numbered, Unwritable, Written};
use crate::project::second;

/// A file to mutate: where it goes in the copy, its source, and its numbered sites.
#[derive(Debug, Clone)]
pub struct Mutated {
    /// The file's path in the copy.
    pub path: PathBuf,
    /// Its text, unmutated.
    pub source: String,
    /// Its mutants, each with its number.
    pub sites: Vec<(u32, Site)>,
    /// What records its functions' inputs, while the coverage pass asks.
    pub recorders: Vec<write::Recorder>,
}

/// An error the compiler printed: `path:line:column: error: message`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// The file, as the compiler named it.
    pub file: PathBuf,
    /// Its line, from 1.
    pub line: usize,
    /// Its column, from 1, in bytes.
    pub column: usize,
    /// What it says, after `error: `.
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}: {}",
            self.file.display(),
            self.line,
            self.column,
            self.message
        )
    }
}

/// How a withdrawn mutant was blamed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blamed {
    /// The error is in its own copy.
    InItsCopy,
    /// The error is in the arm it's in, outside every copy.
    InItsArm,
    /// The error is in the closure it's in, outside every arm.
    InItsClosure,
    /// The error is in the declaration it's in, outside every closure's arm.
    InItsScope,
    /// The compiler crashed, and a bisect of the mutants it may be of left this one.
    CompilerCrash,
}

/// A mutant withdrawn as unviable, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Withdrawn {
    /// What the compiler said.
    pub error: Diagnostic,
    /// How it was blamed.
    pub blamed: Blamed,
    /// The round it was withdrawn in, from 1.
    pub round: usize,
}

impl Withdrawn {
    /// Why, as the contract words it: `unviable: ` and the compiler's message.
    pub fn reason(&self) -> String {
        format!("unviable: {}", self.error.message)
    }
}

/// A build that settled.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settled {
    /// Each withdrawn mutant, by number.
    pub withdrawn: BTreeMap<u32, Withdrawn>,
    /// How many builds it took, the last the one that passed.
    pub rounds: usize,
}

/// How much a build is asked to print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saying {
    /// What it prints of itself.
    AsUsual,
    /// Every step it takes, as the build before it failed and printed nothing.
    AllItCan,
}

impl Saying {
    /// The option that has `swift build` print that much.
    pub fn option(self) -> Option<&'static str> {
        match self {
            Self::AsUsual => None,
            Self::AllItCan => Some("--verbose"),
        }
    }
}

/// What a build did: whether it passed, and what the compiler printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    /// Whether it built.
    pub passed: bool,
    /// Its output, stdout and stderr, with no colours in it.
    pub output: String,
}

impl Build {
    /// What the build that ended with `output` did. Swift 6.4 colours the compiler's errors even
    /// where it prints to a pipe, `Cart.swift:3:9: \u{1b}[1;31merror: `, so the colours go here,
    /// before anything reads the output or shows it.
    pub fn of(output: &std::process::Output) -> Self {
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        Self {
            passed: output.status.success(),
            output: without_colours(&text),
        }
    }

    /// What `run` built. One that fails and prints nothing says nothing of the code, so it's run
    /// once more, and told so, to print all it can. If that prints nothing either, what it
    /// "printed" is how it ended: a signal, where the system stopped it for want of memory, or its
    /// exit status.
    pub fn by<R>(mut run: R) -> io::Result<Self>
    where
        R: FnMut(Saying) -> io::Result<std::process::Output>,
    {
        let first = Self::of(&run(Saying::AsUsual)?);
        if !first.silent() {
            return Ok(first);
        }
        let output = run(Saying::AllItCan)?;
        let mut again = Self::of(&output);
        if again.silent() {
            again.output = format!(
                "it printed nothing, twice, and ended with {}",
                output.status
            );
        }
        Ok(again)
    }

    /// Whether it failed and printed nothing.
    fn silent(&self) -> bool {
        !self.passed && self.output.trim().is_empty()
    }
}

/// `text` without its terminal control sequences: a colour, which is an escape, `[`, and what
/// follows to the letter that ends it; and a link, `\u{1b}]8;;https://…\u{1b}\\`, whose shown text
/// is between two and stays. An escape that starts neither stays.
fn without_colours(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('\u{1b}') {
        plain.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        rest = if let Some(sequence) = after.strip_prefix('[') {
            past_a_colour(sequence)
        } else if let Some(sequence) = after.strip_prefix(']') {
            past_a_link(sequence)
        } else {
            plain.push('\u{1b}');
            after
        };
    }
    plain.push_str(rest);
    plain
}

/// What follows the colour that starts `sequence`; one cut short loses only what makes it one.
fn past_a_colour(sequence: &str) -> &str {
    let rest = sequence.trim_start_matches(|c| matches!(c, ' '..='?'));
    rest.strip_prefix(|c| matches!(c, '@'..='~'))
        .unwrap_or(rest)
}

/// What follows the link that starts `sequence`, ended by a bell or an escape and a backslash; one
/// not ended on its line keeps its text.
fn past_a_link(sequence: &str) -> &str {
    let line = sequence.lines().next().unwrap_or_default();
    ["\u{7}", "\u{1b}\\"]
        .iter()
        .filter_map(|end| line.find(end).map(|at| at + end.len()))
        .min()
        .map_or(sequence, |end| &sequence[end..])
}

/// Why a build didn't settle.
#[derive(Debug)]
pub enum Stalled {
    /// It failed with no error read: the commands that failed, or the output's last lines.
    NoError(String),
    /// An error no mutant is near.
    Unblamed(Diagnostic),
    /// It took more rounds than allowed.
    Rounds(usize),
    /// A file's mutants couldn't be written.
    Unwritable(PathBuf, Unwritable),
    /// Writing a file, or building, failed.
    Io(io::Error),
}

impl fmt::Display for Stalled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stalled::NoError(tail) => {
                write!(f, "the build failed without an error to blame{tail}")
            }
            Stalled::Unblamed(error) => write!(f, "an error no mutant is near: {error}"),
            Stalled::Rounds(rounds) => write!(f, "the build didn't settle in {rounds} rounds"),
            Stalled::Unwritable(path, why) => write!(f, "{}: {why}", path.display()),
            Stalled::Io(error) => write!(f, "{error}"),
        }
    }
}

impl From<io::Error> for Stalled {
    fn from(error: io::Error) -> Self {
        Stalled::Io(error)
    }
}

/// The most builds a settle takes: swift-algorithms took 25 in the prototype.
pub const MOST_ROUNDS: usize = 60;

/// Writes the files with every mutant not yet withdrawn, builds with `build`, and withdraws what
/// each failed build's errors blame, until a build passes.
pub fn settle<B>(files: &[Mutated], mut build: B) -> Result<Settled, Stalled>
where
    B: FnMut() -> io::Result<Build>,
{
    let mut settled = Settled::default();
    while settled.rounds < MOST_ROUNDS {
        settled.rounds += 1;
        let written = write_live(files, &settled.withdrawn, &BTreeSet::new())?;
        let built = build()?;
        if built.passed {
            return Ok(settled);
        }
        let errors = diagnostics(&built.output);
        if errors.is_empty() {
            let Some(signal) = crash::signal(&built.output) else {
                return Err(Stalled::NoError(tail(&built.output)));
            };
            let suspects = suspects(files, &crash::compiling(&built.output), &settled.withdrawn);
            let culprit = bisect(files, suspects, &mut settled, &mut build)?;
            settled
                .withdrawn
                .insert(culprit, crashed(files, culprit, &signal, settled.rounds));
            continue;
        }
        let before = settled.withdrawn.len();
        for error in errors {
            blame(
                files,
                &written,
                &error,
                settled.rounds,
                &mut settled.withdrawn,
            )?;
        }
        if settled.withdrawn.len() == before {
            let first = diagnostics(&built.output).into_iter().next();
            return Err(
                first.map_or_else(|| Stalled::NoError(tail(&built.output)), Stalled::Unblamed)
            );
        }
    }
    Err(Stalled::Rounds(MOST_ROUNDS))
}

/// The live mutants a crash may be of: those of each declaration the dump says the compiler was
/// in, else of each file it names, else every one.
fn suspects(
    files: &[Mutated],
    compiling: &[crash::Compiling],
    withdrawn: &BTreeMap<u32, Withdrawn>,
) -> Vec<u32> {
    let live = |file: &Mutated| -> Vec<(u32, Span)> {
        file.sites
            .iter()
            .filter(|(number, _)| !withdrawn.contains_key(number))
            .map(|(number, site)| (*number, site.scope.span))
            .collect()
    };
    let mut suspects = BTreeSet::new();
    for place in compiling {
        let Some(file) = files.iter().find(|file| same_file(&file.path, &place.file)) else {
            continue;
        };
        let lines = Lines::of(&file.source);
        let mutants = live(file);
        let in_declaration: Vec<u32> = mutants
            .iter()
            .filter(|(_, scope)| place.line.is_some_and(|line| lines.holds(*scope, line)))
            .map(|(number, _)| *number)
            .collect();
        if in_declaration.is_empty() {
            suspects.extend(mutants.iter().map(|(number, _)| *number));
        } else {
            suspects.extend(in_declaration);
        }
    }
    if suspects.is_empty() {
        suspects.extend(files.iter().flat_map(live).map(|(number, _)| number));
    }
    suspects.into_iter().collect()
}

/// The one mutant of `suspects` the crash is of: each round switches half of them off and builds,
/// and keeps the half the crash goes with, until one is left. Every build counts toward the most a
/// settle takes.
fn bisect<B>(
    files: &[Mutated],
    mut suspects: Vec<u32>,
    settled: &mut Settled,
    build: &mut B,
) -> Result<u32, Stalled>
where
    B: FnMut() -> io::Result<Build>,
{
    while suspects.len() > 1 {
        if settled.rounds >= MOST_ROUNDS {
            return Err(Stalled::Rounds(MOST_ROUNDS));
        }
        settled.rounds += 1;
        let off = suspects.split_off(suspects.len() / 2);
        write_live(files, &settled.withdrawn, &off.iter().copied().collect())?;
        let built = build()?;
        let still_crashes = !built.passed && crash::signal(&built.output).is_some();
        if !still_crashes {
            suspects = off;
        }
    }
    suspects.first().copied().ok_or_else(|| {
        Stalled::NoError("the compiler crashed, and no mutant is live to blame".to_owned())
    })
}

/// A mutant withdrawn for crashing the compiler, at its own place.
fn crashed(files: &[Mutated], number: u32, signal: &str, round: usize) -> Withdrawn {
    let site = files.iter().find_map(|file| {
        file.sites
            .iter()
            .find(|(each, _)| *each == number)
            .map(|(_, site)| (file, site))
    });
    let (file, line, column) = site.map_or((PathBuf::new(), 0, 0), |(file, site)| {
        (file.path.clone(), site.line, site.column)
    });
    Withdrawn {
        error: Diagnostic {
            file,
            line,
            column,
            message: format!("the compiler crashed ({signal}) building it"),
        },
        blamed: Blamed::CompilerCrash,
        round,
    }
}

/// Writes each file with its live mutants, those `off` switched off for this build alone: what
/// each looks like, by its path.
fn write_live(
    files: &[Mutated],
    withdrawn: &BTreeMap<u32, Withdrawn>,
    off: &BTreeSet<u32>,
) -> Result<Vec<Written>, Stalled> {
    let mut all = Vec::with_capacity(files.len());
    for file in files {
        let live: Vec<Numbered<'_>> = file
            .sites
            .iter()
            .filter(|(number, _)| !withdrawn.contains_key(number) && !off.contains(number))
            .map(|(number, site)| Numbered {
                number: *number,
                site,
            })
            .collect();
        let written = write::write_recording(&file.source, &live, &file.recorders)
            .map_err(|why| Stalled::Unwritable(file.path.clone(), why))?;
        second::write(&file.path, &written.text)?;
        all.push(written);
    }
    Ok(all)
}

/// Withdraws what `error` blames. An error in a file not mutated, or one already withdrawn for
/// this round, blames nothing here.
fn blame(
    files: &[Mutated],
    written: &[Written],
    error: &Diagnostic,
    round: usize,
    withdrawn: &mut BTreeMap<u32, Withdrawn>,
) -> Result<(), Stalled> {
    let Some(index) = files
        .iter()
        .position(|file| same_file(&file.path, &error.file))
    else {
        return Ok(());
    };
    let (file, text) = (&files[index], &written[index]);
    let at = offset(&text.text, error.line, error.column);
    let (blamed, numbers) = if let Some(number) = at.and_then(|at| text.mutant_at(at)) {
        (Blamed::InItsCopy, vec![number])
    } else if let Some(numbers) = at.and_then(|at| text.arm_at(at)) {
        (Blamed::InItsArm, numbers.to_vec())
    } else {
        around(file, error.line, withdrawn)
    };
    for number in numbers {
        withdrawn.entry(number).or_insert_with(|| Withdrawn {
            error: error.clone(),
            blamed,
            round,
        });
    }
    Ok(())
}

/// The live mutants of the innermost closure holding `line`, or failing that, of the innermost
/// declaration: lines are the file's own, as the writer adds none.
fn around(file: &Mutated, line: usize, withdrawn: &BTreeMap<u32, Withdrawn>) -> (Blamed, Vec<u32>) {
    let lines = Lines::of(&file.source);
    let live = || {
        file.sites
            .iter()
            .filter(|(number, _)| !withdrawn.contains_key(number))
    };
    let innermost = |spans: Vec<Span>| spans.into_iter().min_by_key(|span| span.end - span.start);
    let closure = innermost(
        live()
            .filter_map(|(_, site)| site.closure)
            .filter(|span| lines.holds(*span, line))
            .collect(),
    );
    if let Some(closure) = closure {
        let numbers = live()
            .filter(|(_, site)| site.closure == Some(closure))
            .map(|(number, _)| *number)
            .collect();
        return (Blamed::InItsClosure, numbers);
    }
    let scope = innermost(
        live()
            .map(|(_, site)| site.scope.span)
            .filter(|span| lines.holds(*span, line))
            .collect(),
    );
    let numbers = live()
        .filter(|(_, site)| Some(site.scope.span) == scope)
        .map(|(number, _)| *number)
        .collect();
    (Blamed::InItsScope, numbers)
}

/// Where each line of a text starts.
struct Lines(Vec<usize>);

impl Lines {
    fn of(text: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(at, _)| at + 1));
        Lines(starts)
    }

    /// The line, from 1, byte `at` is on.
    fn line_of(&self, at: usize) -> usize {
        self.0.partition_point(|&start| start <= at)
    }

    /// Whether `span` holds any of `line`.
    fn holds(&self, span: Span, line: usize) -> bool {
        self.line_of(span.start) <= line && line <= self.line_of(span.end.saturating_sub(1))
    }
}

/// The byte of `text` at a line and column, both from 1, the column in bytes.
fn offset(text: &str, line: usize, column: usize) -> Option<usize> {
    let lines = Lines::of(text);
    let start = *lines.0.get(line.checked_sub(1)?)?;
    Some(start + column.saturating_sub(1))
}

/// Whether the compiler's name for a file is this one: the same path, or the same once both are
/// made whole.
fn same_file(path: &Path, named: &Path) -> bool {
    path == named
        || match (path.canonicalize(), named.canonicalize()) {
            (Ok(path), Ok(named)) => path == named,
            _ => false,
        }
}

/// Every error in the compiler's output, once each: `path:line:column: error: message`.
pub fn diagnostics(output: &str) -> Vec<Diagnostic> {
    let mut seen = Vec::new();
    for line in output.lines() {
        if let Some(diagnostic) = diagnostic(line)
            && !seen.contains(&diagnostic)
        {
            seen.push(diagnostic);
        }
    }
    seen
}

fn diagnostic(line: &str) -> Option<Diagnostic> {
    let (place, message) = line.split_once(": error: ")?;
    let mut parts = place.rsplitn(3, ':');
    let column = parts.next()?.parse().ok()?;
    let row = parts.next()?.parse().ok()?;
    let file = parts.next()?;
    Some(Diagnostic {
        file: PathBuf::from(file),
        line: row,
        column,
        message: message.trim().to_owned(),
    })
}

/// What a build that failed without an error says for itself: the commands `xcodebuild` lists as
/// failed, each with what it printed, or, where it lists none, the output's last lines.
fn tail(output: &str) -> String {
    let failed: Vec<&str> = output
        .lines()
        .skip_while(|line| *line != FAILED_COMMANDS)
        .skip(1)
        .take_while(|line| line.starts_with('\t'))
        .map(str::trim)
        // the project the command is of, which fails as it does
        .filter(|command| !command.starts_with("Building "))
        .collect();
    if failed.is_empty() {
        let lines: Vec<&str> = output.lines().collect();
        return format!(":\n{}", lines[lines.len().saturating_sub(20)..].join("\n"));
    }
    let said = failed.iter().flat_map(|command| {
        std::iter::once(format!("  {command}")).chain(
            printed(output, command)
                .into_iter()
                .map(|line| format!("    {line}")),
        )
    });
    format!(". What failed:\n{}", said.collect::<Vec<_>>().join("\n"))
}

/// What `xcodebuild` heads its list of failed commands with.
const FAILED_COMMANDS: &str = "The following build commands failed:";

/// The last lines `command` printed, up to 10: those under its own line, up to an empty one, less
/// its settings, which it lists as `cd` and `export`.
fn printed<'a>(output: &'a str, command: &str) -> Vec<&'a str> {
    let told: Vec<&str> = output
        .lines()
        .skip_while(|line| *line != command)
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .map(str::trim)
        .filter(|line| !line.starts_with("cd ") && !line.starts_with("export "))
        .collect();
    told[told.len().saturating_sub(10)..].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_cant_be_written_stops_it_before_a_build() {
        let file = Mutated {
            path: PathBuf::from("/nowhere/at/all/A.swift"),
            source: "let a = 1\n".to_owned(),
            sites: Vec::new(),
            recorders: Vec::new(),
        };
        let stalled = settle(&[file], || Err(io::Error::other("built")));
        assert!(
            matches!(&stalled, Err(Stalled::Io(error)) if error.kind() == io::ErrorKind::NotFound),
            "{stalled:?}"
        );
    }

    #[test]
    fn a_failure_with_no_error_says_which_commands_failed() {
        let output = "PruneExplicitPrecompiledModules /p/DerivedData\n\n\
             OSACompile /p/a.applescript (in target 'AppTests' from project 'App')\n    \
             cd /p\n    export LANG=en\n    /usr/bin/osacompile -d /p/a.applescript\n\
             /p/a.applescript:12: a \u{201c}\"\u{201d} can\u{2019}t go here. (-2740)\n\n\
             note: Run script build phase 'Numbers' will be run during every build\n\
             ** TEST BUILD FAILED **\n\n\n\
             The following build commands failed:\n\
             \tOSACompile /p/a.applescript (in target 'AppTests' from project 'App')\n\
             \tBuilding project App for testing with scheme App\n(2 failures)\n";
        assert_eq!(
            Stalled::NoError(tail(output)).to_string(),
            "the build failed without an error to blame. What failed:\n  \
             OSACompile /p/a.applescript (in target 'AppTests' from project 'App')\n    \
             /usr/bin/osacompile -d /p/a.applescript\n    \
             /p/a.applescript:12: a \u{201c}\"\u{201d} can\u{2019}t go here. (-2740)"
        );
    }

    #[test]
    fn a_failure_that_names_no_command_shows_the_last_lines() {
        let output: String = (1..=30).map(|n| format!("line {n}\n")).collect();
        let said = Stalled::NoError(tail(&output)).to_string();
        assert!(said.starts_with("the build failed without an error to blame:\nline 11\n"));
        assert!(said.ends_with("\nline 30"));
    }

    #[test]
    fn a_command_says_only_its_last_ten_lines() {
        let command = "Ld /p/App normal";
        let told: String = (1..=12).map(|n| format!("    line {n}\n")).collect();
        let output = format!("{command}\n{told}\n{FAILED_COMMANDS}\n\t{command}\n");
        let printed = printed(&output, command);
        assert_eq!((printed.len(), printed[0]), (10, "line 3"));
    }

    #[test]
    fn an_error_is_read_with_its_place() {
        let read = diagnostics(
            "/p/Sources/A/a.swift:12:5: error: '%' is unavailable: use truncatingRemainder\n\
             /p/Sources/A/a.swift:12:5: error: '%' is unavailable: use truncatingRemainder\n\
             /p/Sources/A/a.swift:3:1: warning: unused\n",
        );
        assert_eq!(
            read,
            [Diagnostic {
                file: PathBuf::from("/p/Sources/A/a.swift"),
                line: 12,
                column: 5,
                message: "'%' is unavailable: use truncatingRemainder".to_owned(),
            }]
        );
    }

    /// What Swift 6.4 prints to a pipe, colours and all: the error is read with its place, and
    /// neither its message nor what's shown of the output keeps a colour.
    #[test]
    fn a_coloured_error_is_read_with_its_place() {
        use std::os::unix::process::ExitStatusExt as _;
        let built = Build::of(&std::process::Output {
            status: std::process::ExitStatus::from_raw(1 << 8),
            stdout:
                b"/p/Sources/Demo/Demo.swift:1:277: \x1b[1;31merror: \x1b[1;39mbinary operator \
                      '-' cannot be applied\x1b[0;0m\n"
                    .to_vec(),
            stderr: b"error: Build failed.\n".to_vec(),
        });
        assert_eq!(
            built,
            Build {
                passed: false,
                output: "/p/Sources/Demo/Demo.swift:1:277: error: binary operator '-' cannot be \
                         applied\nerror: Build failed.\n"
                    .to_owned(),
            }
        );
        assert_eq!(
            diagnostics(&built.output),
            [Diagnostic {
                file: PathBuf::from("/p/Sources/Demo/Demo.swift"),
                line: 1,
                column: 277,
                message: "binary operator '-' cannot be applied".to_owned(),
            }]
        );
    }

    /// A build that ended with `raw`, as the system gives a status, and printed `printed`.
    fn ended(raw: i32, printed: &str) -> io::Result<std::process::Output> {
        use std::os::unix::process::ExitStatusExt as _;
        Ok(std::process::Output {
            status: std::process::ExitStatus::from_raw(raw),
            stdout: printed.as_bytes().to_vec(),
            stderr: Vec::new(),
        })
    }

    #[test]
    fn a_build_that_fails_and_prints_nothing_is_run_once_more() {
        let mut runs = Vec::new();
        let built = Build::by(|saying| {
            runs.push(saying);
            if saying == Saying::AsUsual {
                ended(9, "\n")
            } else {
                ended(0, "")
            }
        });
        assert!(built.unwrap().passed);
        assert_eq!(runs, [Saying::AsUsual, Saying::AllItCan]);
    }

    #[test]
    fn only_the_build_after_a_silent_one_is_asked_for_every_step() {
        assert_eq!(Saying::AsUsual.option(), None);
        assert_eq!(Saying::AllItCan.option(), Some("--verbose"));
    }

    #[test]
    fn a_build_that_prints_nothing_twice_says_how_it_ended() {
        let mut runs = 0;
        let built = Build::by(|_| {
            runs += 1;
            ended(9, "")
        })
        .unwrap();
        assert!(!built.passed);
        assert_eq!(runs, 2);
        let said = "it printed nothing, twice, and ended with signal: 9";
        assert!(built.output.starts_with(said), "{}", built.output);
    }

    #[test]
    fn a_build_that_says_why_the_second_time_is_read_by_that() {
        let mut runs = 0;
        let built = Build::by(|_| {
            runs += 1;
            if runs == 1 {
                ended(9, "")
            } else {
                ended(1 << 8, "error: no such module\n")
            }
        });
        assert_eq!(built.unwrap().output, "error: no such module\n");
    }

    #[test]
    fn a_build_that_cannot_start_is_an_error_either_time() {
        for silent in [0, 1] {
            let mut builds = std::iter::repeat_with(|| ended(9, "")).take(silent);
            let built = Build::by(|_| {
                let missing = || Err(io::ErrorKind::NotFound.into());
                builds.next().unwrap_or_else(missing)
            });
            let error = built.unwrap_err();
            assert_eq!(
                error.kind(),
                io::ErrorKind::NotFound,
                "after {silent} silent"
            );
        }
    }

    #[test]
    fn a_build_that_passes_or_says_why_it_failed_is_run_once() {
        for (raw, printed) in [(0, ""), (1 << 8, "error: no such module\n")] {
            let mut runs = 0;
            let built = Build::by(|_| {
                runs += 1;
                ended(raw, printed)
            })
            .unwrap();
            assert_eq!(
                (built.passed, built.output.as_str(), runs),
                (raw == 0, printed, 1)
            );
        }
    }

    /// Only whole sequences go: an escape that starts none stays, and one cut short loses only
    /// what makes it one.
    #[test]
    fn only_control_sequences_are_taken_out() {
        assert_eq!(without_colours("a[1] \u{1b}[0;36m|\u{1b}[m b"), "a[1] | b");
        assert_eq!(without_colours("a\u{1b}b"), "a\u{1b}b");
        assert_eq!(without_colours("a\u{1b}[1;\nb"), "a\nb");
        assert_eq!(without_colours("a\u{1b}[1;3"), "a");
        assert_eq!(without_colours("a\u{1b}]8;;b\nc\u{7}"), "a8;;b\nc\u{7}");
    }

    /// Swift 6.4 links a diagnostic's group to its page: the link goes and its text stays.
    #[test]
    fn a_link_leaves_its_text() {
        assert_eq!(
            without_colours(
                "no unsafe operations [#\u{1b}]8;;https://docs.swift.org/a\u{1b}\\UnnecessaryUnsafe\
                 \u{1b}]8;;\u{1b}\\]"
            ),
            "no unsafe operations [#UnnecessaryUnsafe]"
        );
        assert_eq!(without_colours("\u{1b}]8;;u\u{7}a\u{1b}]8;;\u{7}b"), "ab");
        assert_eq!(
            without_colours("\u{1b}]8;;u\u{7}a\u{1b}]8;;\u{1b}\\b"),
            "ab",
            "a link ends at the first end, of either kind"
        );
    }

    #[test]
    fn a_line_holds_what_spans_it() {
        let lines = Lines::of("a\nbc\nd\n");
        assert_eq!(lines.line_of(0), 1);
        assert_eq!(lines.line_of(2), 2);
        assert_eq!(lines.line_of(5), 3);
        assert!(lines.holds(Span { start: 2, end: 6 }, 3));
        assert!(!lines.holds(Span { start: 2, end: 4 }, 3));
        assert_eq!(offset("a\nbc\n", 2, 2), Some(3));
    }

    use crate::build::sites::{Scope, Shape};

    /// `f` and `g`, each a function of two lines with one statement mutant, `g`'s in a closure.
    fn file(path: &Path) -> Mutated {
        //            0         1          2         3
        //            0123456789012 3456789012345678901 2
        let source = "func f() {\n  a = 1\n}\nfunc g() {\n  h { b = 2 }\n}\n".to_owned();
        let span = |start, end| Span { start, end };
        let site = |arm: Span, change: Span, scope: Span, closure| Site {
            operator: "mutastic/test".to_owned(),
            line: 1,
            column: 1,
            change,
            original: String::new(),
            replacement: "_ = 0".to_owned(),
            caret: change,
            shape: Shape::Statement,
            arm,
            scope: Scope {
                kind: "function".to_owned(),
                name: "f()".to_owned(),
                span: scope,
                inlinable: false,
            },
            closure,
            subject: None,
            arid: None,
            equivalent: None,
        };
        let b = source.find("b = 2").unwrap_or_default();
        let h = source.find("{ b").unwrap_or_default();
        Mutated {
            path: path.to_owned(),
            sites: vec![
                (1, site(span(13, 18), span(13, 18), span(0, 20), None)),
                (
                    2,
                    site(
                        span(b, b + 5),
                        span(b, b + 5),
                        span(21, source.len()),
                        Some(span(h, h + 11)),
                    ),
                ),
            ],
            source,
            recorders: Vec::new(),
        }
    }

    fn settled(error_line: usize, column: usize) -> Settled {
        let held = crate::scratch::Scratch::new("settle").unwrap_or_else(|error| panic!("{error}"));
        let scratch = held.path().join("F.swift");
        let files = [file(&scratch)];
        let mut builds = 0;
        let settled = settle(&files, || {
            builds += 1;
            Ok(Build {
                passed: builds > 1,
                output: format!(
                    "{}:{error_line}:{column}: error: it fails",
                    scratch.display()
                ),
            })
        })
        .unwrap_or_else(|stalled| panic!("{stalled}"));
        let _ = std::fs::remove_file(&scratch);
        settled
    }

    #[test]
    fn an_error_in_a_copy_withdraws_its_mutant_alone() {
        // Line 2 of the written file: `  if __mutastic.on(1) { _ = 0 } else { a = 1 }`.
        let settled = settled(2, 26);
        assert_eq!(settled.rounds, 2);
        assert_eq!(settled.withdrawn.keys().copied().collect::<Vec<_>>(), [1]);
        assert_eq!(settled.withdrawn[&1].blamed, Blamed::InItsCopy);
        assert_eq!(settled.withdrawn[&1].reason(), "unviable: it fails");
    }

    #[test]
    fn an_error_in_an_arm_outside_its_copies_withdraws_the_arm() {
        // The original copy, `a = 1`, at the end of line 2.
        let settled = settled(2, 41);
        assert_eq!(settled.withdrawn[&1].blamed, Blamed::InItsArm);
    }

    #[test]
    fn an_error_outside_every_arm_withdraws_the_closures_then_the_declarations_mutants() {
        // `h {` on line 5, before the arm: in the closure.
        let in_the_closure = settled(5, 3);
        assert_eq!(
            in_the_closure.withdrawn.keys().copied().collect::<Vec<_>>(),
            [2]
        );
        assert_eq!(in_the_closure.withdrawn[&2].blamed, Blamed::InItsClosure);
        // `func f() {` on line 1: in `f`, in no closure.
        let in_f = settled(1, 1);
        assert_eq!(in_f.withdrawn.keys().copied().collect::<Vec<_>>(), [1]);
        assert_eq!(in_f.withdrawn[&1].blamed, Blamed::InItsScope);
    }

    #[test]
    fn an_error_no_mutant_is_near_stops_the_loop_and_says_where() {
        let held = crate::scratch::Scratch::new("settle").unwrap_or_else(|error| panic!("{error}"));
        let scratch = held.path().join("F.swift");
        let files = [file(&scratch)];
        let stalled = settle(&files, || {
            Ok(Build {
                passed: false,
                output: "/elsewhere/Other.swift:3:1: error: it fails".to_owned(),
            })
        });
        let _ = std::fs::remove_file(&scratch);
        assert!(matches!(stalled, Err(Stalled::Unblamed(error)) if error.line == 3));
    }

    #[test]
    fn a_compiler_crash_is_bisected_to_the_mutant_it_goes_with() {
        let held = crate::scratch::Scratch::new("settle").unwrap_or_else(|error| panic!("{error}"));
        let scratch = held.path().join("F.swift");
        let files = [file(&scratch)];
        let settled = settle(&files, || {
            // Crashes while mutant 2 is written live: its switch is in the file.
            let written = std::fs::read_to_string(&scratch).unwrap_or_default();
            let crashes = written.contains("__mutastic.on(2)");
            Ok(Build {
                passed: !crashes,
                output: if crashes {
                    "error: compile command failed due to signal 11 (use -v to see invocation)"
                        .to_owned()
                } else {
                    String::new()
                },
            })
        })
        .unwrap_or_else(|stalled| panic!("{stalled}"));
        let _ = std::fs::remove_file(&scratch);
        assert_eq!(settled.withdrawn.keys().copied().collect::<Vec<_>>(), [2]);
        let withdrawn = &settled.withdrawn[&2];
        assert_eq!(withdrawn.blamed, Blamed::CompilerCrash);
        assert_eq!(
            withdrawn.reason(),
            "unviable: the compiler crashed (signal 11) building it"
        );
        // The crash, one bisect build of the two suspects, and the build that passes.
        assert_eq!(settled.rounds, 3);
    }

    #[test]
    fn a_crash_that_never_goes_away_stops_at_the_cap() {
        let held = crate::scratch::Scratch::new("settle").unwrap_or_else(|error| panic!("{error}"));
        let scratch = held.path().join("F.swift");
        let files = [file(&scratch)];
        let stalled = settle(&files, || {
            Ok(Build {
                passed: false,
                output: "error: compile command failed due to signal 11".to_owned(),
            })
        });
        let _ = std::fs::remove_file(&scratch);
        // Each crash withdraws one suspect; with none left to blame, it says so.
        assert!(matches!(stalled, Err(Stalled::NoError(_))), "{stalled:?}");
    }
}
