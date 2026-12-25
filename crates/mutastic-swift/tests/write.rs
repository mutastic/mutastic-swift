//! Every mutant of the site finder's fixtures written into its file, and the file, with the
//! runtime, type-checked by the Swift toolchain on `PATH`: what the engine writes compiles, and
//! with no mutant live it's the file as it was.

use std::path::{Path, PathBuf};
use std::process::Command;

use mutastic_swift::build::{runtime, sites, write};
use mutastic_swift::scratch::Scratch;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../helper/Fixtures")
}

/// A fixture's source, and the site finder's line for it.
fn fixture(name: &str) -> (String, sites::FileSites) {
    let fixtures = fixtures();
    let json = std::fs::read_to_string(fixtures.join(format!("{name}.json")))
        .unwrap_or_else(|error| panic!("{name}.json: {error}"));
    let file = sites::read_file(&json.replace('\n', " ")).unwrap_or_else(|error| panic!("{error}"));
    // A fixture of a sample's file names it from the repository's top, and has no copy beside it.
    let beside = fixtures.join(format!("{name}.swift"));
    let path = if beside.exists() {
        beside
    } else {
        fixtures.join("../..").join(&file.file)
    };
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    (source, file)
}

/// The fixture's file, written with every one of its mutants, numbered from 1.
fn written(source: &str, file: &sites::FileSites) -> write::Written {
    let numbered: Vec<write::Numbered<'_>> = file
        .sites
        .iter()
        .zip(1..)
        .map(|(site, number)| write::Numbered { number, site })
        .collect();
    write::write(source, &numbered).unwrap_or_else(|error| panic!("{}: {error}", file.file))
}

/// Where `swiftc -typecheck` finds an error in `file`, with the runtime: each line and column,
/// from 1.
fn errors(file: &Path, runtime_file: &Path) -> Vec<(usize, usize, String)> {
    let output = Command::new("swiftc")
        .arg("-typecheck")
        .arg("-parse-as-library")
        .arg(file)
        .arg(runtime_file)
        .output()
        .unwrap_or_else(|error| panic!("swiftc: {error}; is Swift on PATH?"));
    let said = String::from_utf8_lossy(&output.stderr);
    let prefix = format!("{}:", file.display());
    said.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix(&prefix)?;
            let mut parts = rest.splitn(3, ':');
            let row = parts.next()?.parse().ok()?;
            let column = parts.next()?.parse().ok()?;
            let message = parts.next()?;
            message
                .trim_start()
                .starts_with("error")
                .then(|| (row, column, message.trim().to_owned()))
        })
        .collect()
}

/// The byte of `text` at a line and column, both from 1, the column in bytes.
fn offset(text: &str, row: usize, column: usize) -> usize {
    let line_start: usize = text.split_inclusive('\n').take(row - 1).map(str::len).sum();
    line_start + column - 1
}

/// Every fixture, written with all its mutants and type-checked: each error is either one the
/// fixture has unmutated (a module it imports that isn't here, code it's about that doesn't parse)
/// or inside a mutant's own copy, which names the mutant to withdraw. An error anywhere else would
/// stall the build no withdrawal could fix.
#[test]
fn every_error_in_a_written_fixture_names_a_mutant() {
    let scratch_scratch = Scratch::new("write").unwrap_or_else(|error| panic!("{error}"));
    let scratch = scratch_scratch.path().join("write");
    std::fs::create_dir_all(&scratch).unwrap_or_else(|error| panic!("{error}"));
    let runtime_file = scratch.join(runtime::FILE);
    std::fs::write(&runtime_file, runtime::empty()).unwrap_or_else(|error| panic!("{error}"));
    let mut names: Vec<String> = std::fs::read_dir(fixtures())
        .unwrap_or_else(|error| panic!("{error}"))
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            if path.extension()? == "json" {
                Some(path.file_stem()?.to_string_lossy().into_owned())
            } else {
                None
            }
        })
        .collect();
    names.sort();
    assert!(names.len() > 20, "{names:?}");
    let mut stray = Vec::new();
    let mut blamed = 0;
    for name in &names {
        let (source, file) = fixture(name);
        let original = scratch.join(format!("{name}-original.swift"));
        std::fs::write(&original, &source).unwrap_or_else(|error| panic!("{error}"));
        let unmutated: Vec<usize> = errors(&original, &runtime_file)
            .into_iter()
            .map(|(row, _, _)| row)
            .collect();
        let written = written(&source, &file);
        let mutated = scratch.join(format!("{name}.swift"));
        std::fs::write(&mutated, &written.text).unwrap_or_else(|error| panic!("{error}"));
        for (row, column, message) in errors(&mutated, &runtime_file) {
            if unmutated.contains(&row) {
                continue;
            }
            match written.mutant_at(offset(&written.text, row, column)) {
                Some(_) => blamed += 1,
                None => stray.push(format!("{name}.swift:{row}:{column}: {message}")),
            }
        }
    }
    assert!(
        stray.is_empty(),
        "errors outside every mutant:\n{}",
        stray.join("\n")
    );
    // The arithmetic fixture's `%` on a `Double`: a mutant that doesn't compile, found in its copy.
    assert!(blamed > 0);
}

/// The pricing sample, every mutant written into its copy and the runtime beside it, built once:
/// with no mutant live its tests pass, as they do unmutated; with one live that they catch, they
/// fail. What a test run picks is the mutant it names, and only that one.
#[cfg(target_os = "linux")]
#[test]
fn the_switch_picks_the_live_mutant_and_none_without_one() {
    use mutastic_swift::project::copy::copy_package;
    use mutastic_swift::runner::binary;

    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/pricing");
    let copy_scratch = Scratch::new("switch").unwrap_or_else(|error| panic!("{error}"));
    let copy = copy_scratch.path().join("switch");
    copy_package(&sample, &copy).unwrap_or_else(|error| panic!("{error}"));
    let (source, file) = fixture("pricing-sample");
    let module = copy.join("Sources/Pricing");
    std::fs::write(module.join("Pricing.swift"), written(&source, &file).text)
        .unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(module.join(runtime::FILE), runtime::empty())
        .unwrap_or_else(|error| panic!("{error}"));
    let built = Command::new("swift")
        .env("TMPDIR", env!("CARGO_TARGET_TMPDIR"))
        .args(["build", "--build-tests", "--package-path"])
        .arg(&copy)
        .status()
        .unwrap_or_else(|error| panic!("swift build: {error}; is Swift on PATH?"));
    assert!(built.success(), "the copy with every mutant written builds");
    let bundle = binary::bundles_in(&copy.join(".build/debug"), &["PricingTests".to_owned()])
        .unwrap_or_else(|error| panic!("{error}"))
        .pop()
        .unwrap_or_else(|| panic!("no test bundle in {}", copy.display()));
    let run_with = |live: &str| {
        let scratch = copy.join(format!("run-{live}"));
        std::fs::create_dir_all(&scratch).unwrap_or_else(|error| panic!("{error}"));
        let run = binary::Run {
            tests: Vec::new(),
            environment: vec![("MUTASTIC_ACTIVE".into(), live.into())],
            limit: Some(std::time::Duration::from_secs(120)),
            launcher: binary::Launcher::Direct,
            serial: false,
        };
        binary::run(&bundle, &run, &copy, &scratch).unwrap_or_else(|error| panic!("{error}"))
    };
    let none = run_with("0");
    assert!(none.started_any() && none.ended, "{none:?}");
    assert_eq!(none.failed().count(), 0, "{none:?}");
    // Mutant 8: `discount(total:)` returns 0, which the sample's tests check.
    assert_eq!(file.sites[7].replacement, "0");
    let discount_is_zero = run_with("8");
    assert!(
        discount_is_zero.failed().count() > 0,
        "{discount_is_zero:?}"
    );
}
