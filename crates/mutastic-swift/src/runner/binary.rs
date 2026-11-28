//! A SwiftPM package's test binary, run directly rather than through `swift test`: SwiftPM's own
//! start-up costs more than most tests do, and the one build already made the binary. On Linux it's
//! `.build/debug/<Package>PackageTests.xctest`, an executable that runs XCTest's tests by default
//! and Swift Testing's with `--testing-library swift-testing`; on macOS it's a bundle that
//! `swiftpm-testing-helper` loads ([`crate::xcode::testing_helper`]).
//!
//! Each library is run on its own and read from its own output: Swift Testing's event stream,
//! XCTest's stdout. The two reports are one run's.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, io};

use super::{Library, Report, swift_testing, xctest};

/// The test binary SwiftPM built for a package, in its build directory (`.build/debug`): the one
/// `*PackageTests.xctest` there, if there is one.
pub fn bundle_in(build_directory: &Path) -> io::Result<Option<PathBuf>> {
    let mut found = None;
    for entry in fs::read_dir(build_directory)? {
        let path = entry?.path();
        let is_bundle = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with("PackageTests.xctest"));
        if is_bundle {
            found = Some(path);
        }
    }
    Ok(found)
}

/// What to run, and how: the tests by their IDs (all of a library's, for none), and the variables
/// the run needs, the live mutant's among them.
#[derive(Debug, Clone, Default)]
pub struct Run {
    /// The tests, each in its own library; none of a library's runs all of that library's.
    pub tests: Vec<super::TestId>,
    /// Variables for the binary, on top of mutastic's own environment.
    pub environment: Vec<(OsString, OsString)>,
}

impl Run {
    fn ids(&self, library: Library) -> Vec<&str> {
        self.tests
            .iter()
            .filter(|test| test.library == library)
            .map(|test| test.id.as_str())
            .collect()
    }
}

/// The command that runs Swift Testing's tests in `bundle`, writing its event stream to `stream`:
/// a test is selected by its whole ID, each a `--filter` of its own.
pub fn swift_testing_command(bundle: &Path, stream: &Path, tests: &[&str]) -> Command {
    let mut command = Command::new(bundle);
    command
        .args(["--testing-library", "swift-testing"])
        .arg("--event-stream-output-path")
        .arg(stream)
        .args(["--event-stream-version", "0"]);
    for test in tests {
        command.arg("--filter").arg(format!("^{}$", escaped(test)));
    }
    command
}

/// The command that runs XCTest's tests in `bundle`: by default, all of them, and otherwise each
/// as `Module.Class/testName`, which XCTest takes as one argument, comma-separated.
pub fn xctest_command(bundle: &Path, tests: &[&str]) -> Command {
    let mut command = Command::new(bundle);
    if !tests.is_empty() {
        command.arg(tests.join(","));
    }
    command
}

/// Runs both libraries' selected tests, each from `bundle`, and reads what each did. `scratch`
/// holds the event stream. A library with no test selected is run whole only when no test of the
/// other is selected either.
pub fn run(bundle: &Path, run: &Run, scratch: &Path) -> io::Result<Report> {
    let swift_testing_ids = run.ids(Library::SwiftTesting);
    let xctest_ids = run.ids(Library::XCTest);
    let whole = run.tests.is_empty();
    let mut report = Report {
        results: Vec::new(),
        ended: true,
    };
    if whole || !swift_testing_ids.is_empty() {
        let stream = scratch.join("events.jsonl");
        let mut command = swift_testing_command(bundle, &stream, &swift_testing_ids);
        command.envs(run.environment.iter().cloned());
        report.join(swift_testing_run(command, &stream)?);
    }
    if whole || !xctest_ids.is_empty() {
        let mut command = xctest_command(bundle, &xctest_ids);
        command.envs(run.environment.iter().cloned());
        report.join(xctest_run(command, &xctest_ids)?);
    }
    Ok(report)
}

fn swift_testing_run(mut command: Command, stream: &Path) -> io::Result<Report> {
    // A stream left by an earlier run would be read as this one's.
    match fs::remove_file(stream) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    let text = match fs::read(stream) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    swift_testing::read(&text).map_err(|unreadable| io::Error::other(unreadable.to_string()))
}

fn xctest_run(mut command: Command, selected: &[&str]) -> io::Result<Report> {
    let output = command.stderr(Stdio::null()).output()?;
    let mut report = xctest::read_stdout(&String::from_utf8_lossy(&output.stdout));
    named_as_selected(&mut report, selected);
    Ok(report)
}

/// Each result under the name its test was selected by: XCTest on Linux prints `Class/testName`,
/// without the module that selected it as `Module.Class/testName`.
fn named_as_selected(report: &mut Report, selected: &[&str]) {
    for result in &mut report.results {
        let printed = &result.test.id;
        if let Some(full) = selected
            .iter()
            .find(|id| id.ends_with(&format!(".{printed}")))
        {
            result.test.id = (*full).to_owned();
        }
    }
}

/// `text` with a regular expression's special characters escaped, so it matches only itself.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        if r"\^$.|?*+()[]{}".contains(character) {
            out.push('\\');
        }
        out.push(character);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_escaped_to_match_only_itself() {
        assert_eq!(
            escaped("M.S/fails()/File.swift:6:4"),
            r"M\.S/fails\(\)/File\.swift:6:4"
        );
    }

    #[test]
    fn xctest_takes_its_tests_as_one_argument() {
        let command = xctest_command(Path::new("b.xctest"), &["M.C/testA", "M.C/testB"]);
        let arguments: Vec<_> = command.get_args().collect();
        assert_eq!(arguments, ["M.C/testA,M.C/testB"]);
    }
}
