//! A build that failed because the compiler crashed: no error names a mutant, so settle has
//! nothing to blame but what the crash dump says it was compiling, and then a bisect.
//!
//! A crash prints `error: compile command failed due to signal 11`, or on Linux from Swift 6.4 the
//! backtracer's report and `Failed frontend command:`, and a stack dump whose lines
//! say what the compiler was doing: `for 'next()' (at /…/Sequence.swift:80:25)`, the declaration
//! it was lowering, at its line in the written file, which is the source's own, as the writer adds
//! no line break.

use std::path::PathBuf;

/// What the crash dump says the compiler was compiling: a file, and a line in it when it says one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiling {
    /// The file, as the dump names it.
    pub file: PathBuf,
    /// The line of the declaration it was in, from 1.
    pub line: Option<usize>,
}

/// What starts a signal's number: a build tool's own line, and Swift's backtracer's on Linux,
/// `*** Signal 11: Backtracing from 0x7f0ae90da16d... done ***`.
const SIGNALS: [&str; 2] = ["failed due to signal ", "*** Signal "];

/// What only a crash prints, whoever reports it. Swift 6.4's build on Linux says no more than these
/// round the dump: no line of its own names the signal.
const CRASHED: [&str; 3] = [
    "Program crashed: ",
    "Stack dump:",
    "Failed frontend command:",
];

/// How the compiler crashed, `signal 11`, when the output says it did; `signal unknown` when it names
/// none. Asked only of an output with no error in it.
pub fn signal(output: &str) -> Option<String> {
    let number = SIGNALS.iter().find_map(|before| {
        let rest = &output[output.find(before)? + before.len()..];
        let digits = rest
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(rest.len());
        (digits > 0).then(|| format!("signal {}", &rest[..digits]))
    });
    number.or_else(|| {
        CRASHED
            .iter()
            .any(|said| output.contains(said))
            .then(|| "signal unknown".to_owned())
    })
}

/// Each place the stack dump names: `(at PATH:LINE:COLUMN)` and `file 'PATH'`, once each, in the
/// order named.
pub fn compiling(output: &str) -> Vec<Compiling> {
    let mut named = Vec::new();
    for line in output.lines() {
        let place = at_place(line).or_else(|| quoted_file(line));
        if let Some(place) = place
            && !named.contains(&place)
        {
            named.push(place);
        }
    }
    named
}

/// `(at /p/Sources/A/a.swift:80:25)`.
fn at_place(line: &str) -> Option<Compiling> {
    let start = line.find("(at ")? + "(at ".len();
    let inside = &line[start..line[start..].find(')')? + start];
    let mut parts = inside.rsplitn(3, ':');
    let _column: usize = parts.next()?.parse().ok()?;
    let row: usize = parts.next()?.parse().ok()?;
    let file = parts.next()?;
    file.ends_with(".swift").then(|| Compiling {
        file: PathBuf::from(file),
        line: Some(row),
    })
}

/// `While … file '/p/Sources/A/a.swift'`.
fn quoted_file(line: &str) -> Option<Compiling> {
    let start = line.find("file '")? + "file '".len();
    let file = &line[start..line[start..].find('\'')? + start];
    file.ends_with(".swift").then(|| Compiling {
        file: PathBuf::from(file),
        line: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUMP: &str = "error: emit-module command failed due to signal 11 (use -v to see invocation)\n\
        Stack dump:\n\
        4.\tWhile silgen emitFunction SIL function \"@$s16ServiceLifecycle\".\n \
        for 'next()' (at /p/Sources/S/Sequence.swift:80:25)\n\
        5.\tWhile type-checking file '/p/Sources/S/Other.swift'\n";

    #[test]
    fn a_crash_says_its_signal_and_what_it_was_compiling() {
        assert_eq!(signal(DUMP).as_deref(), Some("signal 11"));
        assert_eq!(
            compiling(DUMP),
            [
                Compiling {
                    file: PathBuf::from("/p/Sources/S/Sequence.swift"),
                    line: Some(80),
                },
                Compiling {
                    file: PathBuf::from("/p/Sources/S/Other.swift"),
                    line: None,
                },
            ]
        );
    }

    /// The end of what Swift 6.4 printed on Linux, building swift-service-lifecycle.
    #[test]
    fn a_crash_on_linux_is_one_with_or_without_its_signal() {
        let end = "Backtrace took 0.01s\n\nFailed frontend command:\n\
            /usr/bin/swift-frontend -frontend -c -primary-file /p/Sources/S/a.swift\n\
            error: Build failed.\n";
        assert_eq!(signal(end).as_deref(), Some("signal unknown"));
        let whole = format!(
            "*** Signal 11: Backtracing from 0x7f0ae90da16d... done ***\n\n\
             *** Program crashed: Bad pointer dereference at 0x0000000000000008 ***\n{end}"
        );
        assert_eq!(signal(&whole).as_deref(), Some("signal 11"));
        assert_eq!(
            signal("*** Signal  ***\nStack dump:\n").as_deref(),
            Some("signal unknown")
        );
        assert_eq!(signal("error: Build failed."), None);
    }

    #[test]
    fn an_error_is_no_crash() {
        assert_eq!(
            signal("/p/a.swift:3:1: error: no such module 'Logging'"),
            None
        );
    }
}
