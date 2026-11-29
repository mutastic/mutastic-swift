//! What the core's commands ask of the Swift edition ([`Commanding`]): every command a card offers,
//! `run`, `verify`, `explain`, `ignore`, `next`, `mutants`, `baseline` and `gate`, is the core's;
//! the edition gives the hashes a record is keyed by, a split run's whole, and how its test code
//! reads ([`TestCode`]) and is counted for the gate ([`Counting`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use mutastic_core::at::{At, Lines};
use mutastic_core::command::{Commanding, Options};
use mutastic_core::engine::{self, Files};
use mutastic_core::failure::{Code, Failure};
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

    fn share_code(project: &Project<Self>) -> Result<String, Failure> {
        Self::code(project)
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
                (0, std::time::Duration::ZERO),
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

    /// `--at` isn't the Swift edition's yet: it says so, rather than run every mutant.
    fn at_files(_: &[At], _: &Project<Self>, _: &Crate<Self>) -> Result<Vec<Lines>, Failure> {
        Err(not_yet_at())
    }

    fn at_on(
        _: &[Lines],
        _: &Crate<Self>,
        _: &dyn Fn(&Mutant) -> bool,
        _: &str,
    ) -> Result<BTreeSet<String>, Failure> {
        Err(not_yet_at())
    }

    /// The build takes no arguments of the person's yet, so a record is keyed by none.
    fn build_key(_: &Path) -> Result<String, Failure> {
        Ok(String::new())
    }

    fn ending() -> String {
        String::new()
    }

    /// A hash of the running binary, so a record from another mutastic isn't compared with.
    fn tool() -> String {
        match std::env::current_exe().and_then(std::fs::read) {
            Ok(bytes) => hex(&Sha256::digest(&bytes)),
            Err(_) => env!("CARGO_PKG_VERSION").to_owned(),
        }
    }

    fn note(_: &Project<Self>) -> Option<String> {
        None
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

    /// The tests a red baseline's failure names, after `: `, and what it says after them.
    fn failing_tests(message: &str) -> Option<(Vec<String>, String)> {
        let (_, rest) = message.split_once("with no mutant in: ")?;
        let (list, after) = rest.split_once(". ")?;
        let tests = Self::listed_tests(list)
            .into_iter()
            .map(str::to_owned)
            .collect();
        Some((tests, after.to_owned()))
    }

    fn listed_tests(list: &str) -> Vec<&str> {
        list.split(", ").filter(|test| !test.is_empty()).collect()
    }
}

fn not_yet_at() -> Failure {
    Code::OptionNotTaken.with(
        "the Swift edition can't run the mutants on some lines with --at yet; --only takes them \
         by id",
    )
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
                .any(|line| line.trim_start().starts_with("@Test"));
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
fn body(source: &str, at: usize) -> &str {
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
    fn environment() -> Vec<(&'static str, String)> {
        Vec::new()
    }

    fn in_count() {}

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
                      final class T: XCTestCase {\n  func testSmall() { XCTAssertEqual(1, 1) }\n  \
                      func helper() {}\n}\n";
        let tests = <Swift as TestCode>::tests(source);
        let names: Vec<&str> = tests.keys().map(String::as_str).collect();
        assert_eq!(names, ["bigOrders", "testSmall"]);
        assert!(Swift::took_out_a_check("    #expect(total == 90)"));
        assert!(Swift::took_out_a_check("XCTAssertEqual(a, b)"));
        assert!(!Swift::took_out_a_check("// #expect(old)"));
    }

    #[test]
    fn a_red_baselines_tests_are_read_from_its_failure() {
        let said = "the tests don't pass in . with no mutant in: A.t(), B/testB. A mutant is \
                    caught only by a test that passes without it";
        let (tests, rest) = Swift::failing_tests(said).unwrap_or_default();
        assert_eq!(tests, ["A.t()", "B/testB"]);
        assert!(rest.starts_with("A mutant is caught"));
    }
}
