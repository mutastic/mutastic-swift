//! What the core's commands ask of the Swift edition ([`Commanding`]): every command a card offers,
//! `run`, `verify`, `explain`, `ignore`, `next`, `mutants`, `baseline` and `gate`, is the core's;
//! the edition gives the hashes a record is keyed by, a split run's whole, and how its test code
//! reads ([`TestCode`]) and is counted for the gate ([`Counting`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use mutastic_core::at::{At, Lines};
use mutastic_core::command::{Commanding, Options};
use mutastic_core::engine::{self, Files};
use mutastic_core::failure::Failure;
use mutastic_core::gate::{Names, TestCode, fingerprint};
use mutastic_core::gate_count::Counting;
use mutastic_core::parts::ProjectReader;
use mutastic_core::progress::Step;
use mutastic_core::project::{Project, slashed};
use mutastic_core::run::Report;
use mutastic_core::shares::{Shares, Whole};
use mutastic_core::sites::{Crate, Mutant};
use sha2::{Digest, Sha256};

use crate::run::edition::{Swift, Toolchain};

impl Commanding for Swift {
    fn run_own((): &()) {}

    fn own_name((): &()) -> &'static str {
        ""
    }

    fn run_started((): &()) {}

    /// Every Swift file and manifest in the package, by its path and bytes.
    fn code(project: &Project<Self>) -> Result<String, Failure> {
        mutastic_core::shares::code(project, &|path: &Path| {
            path.file_name() == Some("Package.swift".as_ref())
                || path.extension() == Some("swift".as_ref())
        })
    }

    /// The code, and the defines and traits the build's arguments turned on: shares built with
    /// others are never put together.
    fn share_code(project: &Project<Self>) -> Result<String, Failure> {
        let code = Self::code(project)?;
        let conditions = crate::build::args::conditions();
        if conditions.is_empty() {
            return Ok(code);
        }
        Ok(mutastic_core::record::code_without(&code, &[conditions]))
    }

    /// The shares' results, put together as one run, as every edition does.
    fn whole_run(
        shares: &Shares,
        project: &Project<Self>,
        code: &str,
        options: &Options<Self>,
        progress: &(dyn Fn(engine::Progress<Self>) + Sync),
    ) -> Result<Report<Self>, Failure> {
        shares.of(project, code)?;
        let (found, stale_ignores) = engine::find_for_run(&Swift::default(), project, options)?;
        let results = shares.results(&found)?;
        let summary = shares.summary();
        progress(Step::FromShares {
            summary: &summary,
            mutants: results.len(),
        });
        let order: Vec<usize> = (0..found.mutants.len()).collect();
        let files = Files::new(&found, &order);
        for result in &results {
            files.finished(
                (&found, project),
                result,
                (0, std::time::Duration::ZERO, 0),
                progress,
            );
        }
        let run = Whole {
            stale_ignores,
            threshold: options.threshold,
            operators: options.operators.clone(),
            left_out: options.exclude_tests.clone(),
            started_at: engine::clock(),
            ext: Toolchain {
                version: shares.toolchain(),
            },
        };
        Ok(shares.report(project, (found, results), run))
    }

    fn at_files(
        asked: &[At],
        project: &Project<Self>,
        found: &Crate<Self>,
    ) -> Result<Vec<Lines>, Failure> {
        crate::at::files(asked, project, found)
    }

    fn at_on(
        asked: &[Lines],
        found: &Crate<Self>,
        chosen: &dyn Fn(&Mutant) -> bool,
        dir: &str,
    ) -> Result<BTreeSet<String>, Failure> {
        crate::at::on(asked, found, chosen, dir)
    }

    /// The build's arguments, as an HMAC under the work directory's key: a run with others is
    /// never compared with this one.
    fn build_key(work: &Path) -> Result<String, Failure> {
        crate::build::args::key(work)
    }

    /// What was typed after `--`, for the end of each command offered.
    fn ending() -> String {
        crate::build::args::ending()
    }

    /// A hash of the running binary, so a record from another mutastic isn't compared with.
    fn tool() -> String {
        match std::env::current_exe().and_then(std::fs::read) {
            Ok(bytes) => hex(&Sha256::digest(&bytes)),
            Err(_) => env!("CARGO_PKG_VERSION").to_owned(),
        }
    }

    /// The package's private XCTest classes whose tests no run reaches: on Linux, every one, as
    /// SwiftPM's test discovery skips them; on macOS, those two files give one name.
    fn note(project: &Project<Self>) -> Option<String> {
        let notes = [
            crate::run::private_classes::note(project),
            crate::run::xcode::note(project),
        ];
        let notes: Vec<String> = notes.into_iter().flatten().collect();
        (!notes.is_empty()).then(|| notes.join("\n"))
    }

    /// A hash of the code the mutants are in: a SwiftPM package keeps its tests in targets of their
    /// own, so the files with mutants are the code under test, whole.
    fn code_under_test(found: &Crate<Self>) -> String {
        let mut files: Vec<(String, &str)> = found
            .files
            .iter()
            .map(|file| (slashed(&file.path), file.text.as_str()))
            .collect();
        files.sort_unstable();
        let mut hasher = Sha256::new();
        for (path, text) in files {
            hasher.update(path.as_bytes());
            hasher.update([0u8]);
            hasher.update((text.len() as u64).to_le_bytes());
            hasher.update(text.as_bytes());
        }
        hex(&hasher.finalize())
    }

    /// The tests a red baseline's failure names, and the same in the one line the gate quotes.
    fn failing_tests(message: &str) -> Option<(Vec<String>, String)> {
        crate::run::red::failing_tests(message)
    }

    fn listed_tests(list: &str) -> Vec<&str> {
        crate::run::red::listed(list)
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl TestCode for Swift {
    const TEST_DIRS: &'static [&'static str] = &["Tests"];
    const EXTENSION: &'static str = "swift";
    const SEPARATOR: &'static str = ".";

    /// Swift Testing's `@Test` functions and XCTest's `test…` methods, each by its name, to its
    /// body's fingerprint.
    fn tests(source: &str) -> BTreeMap<String, String> {
        let mut tests = BTreeMap::new();
        for (at, _) in source.match_indices("func ") {
            let name: String = source[at + "func ".len()..]
                .chars()
                .take_while(|character| character.is_alphanumeric() || *character == '_')
                .collect();
            let before = &source[..at];
            let marked = before
                .rsplit('\n')
                .take(3)
                .map(str::trim_start)
                .any(|line| line.starts_with('@') && line.contains("@Test"));
            let xctest = name.starts_with("test") && !before.ends_with("private ");
            if name.is_empty() || !(marked || xctest) {
                continue;
            }
            tests
                .entry(name)
                .or_insert_with(|| fingerprint(body(source, at)));
        }
        tests
    }

    /// How many tests a file marks, `@Test` and XCTest's `test…`, and how many of them are off:
    /// `.disabled`, or a method XCTest skips with `XCTSkip`.
    fn marked(source: &str) -> (usize, usize) {
        let tests = Self::tests(source).len();
        let disabled =
            source.matches(".disabled").count() + source.matches("throw XCTSkip").count();
        (tests, disabled.min(tests))
    }

    /// `#expect`, `#require` and XCTest's assertions.
    fn took_out_a_check(line: &str) -> bool {
        let line = line.trim_start();
        line.starts_with("#expect") || line.starts_with("#require") || line.starts_with("XCTAssert")
    }
}

/// The body of the function at `at`: from its first `{` to the bracket that closes it.
pub(crate) fn body(source: &str, at: usize) -> &str {
    let Some(open) = source[at..].find('{').map(|open| at + open) else {
        return "";
    };
    let mut depth = 0usize;
    for (index, character) in source[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &source[open..=open + index];
                }
            }
            _ => {}
        }
    }
    &source[open..]
}

impl Counting for Swift {
    /// The build's arguments, for the count to build as the gate's run does.
    fn environment() -> Vec<(&'static str, String)> {
        vec![(
            crate::build::args::FOR_COUNT,
            crate::build::args::for_count(),
        )]
    }

    fn in_count() {
        crate::build::args::from_gate();
    }

    fn read(dir: &str) -> Result<Project<Self>, Failure> {
        Swift::default().read(dir)
    }

    fn listed(project: &Project<Self>) -> Result<Names, Failure> {
        mutastic_core::command::gate::listed::<Swift>(project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tests_name_is_its_function_marked_or_named_for_xctest() {
        let source = "import Testing\n\n@Test func bigOrders() { #expect(1 == 1) }\n\n\
                      @MainActor @Test func onScreen() { #expect(1 == 1) }\n\n\
                      final class T: XCTestCase {\n  func testSmall() { XCTAssertEqual(1, 1) }\n  \
                      func helper() {}\n}\n\n\n\n@available(macOS 14, *)\nfunc newer() {}\n\n\n\n\
                      // Not a @Test.\nfunc old() {}\n";
        let tests = <Swift as TestCode>::tests(source);
        let names: Vec<&str> = tests.keys().map(String::as_str).collect();
        assert_eq!(names, ["bigOrders", "onScreen", "testSmall"]);
        assert!(Swift::took_out_a_check("    #expect(total == 90)"));
        assert!(Swift::took_out_a_check("XCTAssertEqual(a, b)"));
        assert!(!Swift::took_out_a_check("// #expect(old)"));
    }
}
