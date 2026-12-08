//! The settle loop on a real build: the `settle` fixture's mutants, as the site finder recorded
//! them (`sites.jsonl`), written into a copy of the package and built with the Swift toolchain on
//! `PATH` until it builds. The mutants that can't compile are withdrawn, each with the compiler's
//! reason, and no other.

use std::path::Path;
use std::process::Command;

use mutastic_swift::build::settle::{self, Blamed, Build, Mutated};
use mutastic_swift::build::{runtime, sites};
use mutastic_swift::project::copy::copy_package;
use mutastic_swift::scratch::Scratch;

#[test]
fn the_mutants_that_cant_compile_are_withdrawn_and_the_build_settles() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/settle");
    let copy_scratch = Scratch::new("settle").unwrap_or_else(|error| panic!("{error}"));
    let copy = copy_scratch.path().join("settle");
    copy_package(&fixture, &copy).unwrap_or_else(|error| panic!("{error}"));
    let recorded = std::fs::read_to_string(fixture.join("sites.jsonl"))
        .unwrap_or_else(|error| panic!("{error}"));
    let files: Vec<Mutated> = sites::read(&recorded)
        .unwrap_or_else(|error| panic!("{error}"))
        .into_iter()
        .map(|file| Mutated {
            path: copy.join(&file.file),
            source: std::fs::read_to_string(fixture.join(&file.file))
                .unwrap_or_else(|error| panic!("{error}")),
            sites: file
                .sites
                .into_iter()
                .zip(1..)
                .map(|(site, n)| (n, site))
                .collect(),
            recorders: Vec::new(),
        })
        .collect();
    std::fs::write(
        copy.join("Sources/Shapes").join(runtime::FILE),
        runtime::empty(),
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let settled = settle::settle(&files, || {
        let output = Command::new("swift")
            .env("TMPDIR", env!("CARGO_TARGET_TMPDIR"))
            .args(["build", "--build-tests", "--package-path"])
            .arg(&copy)
            .output()?;
        Ok(Build {
            passed: output.status.success(),
            output: format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ),
        })
    })
    .unwrap_or_else(|stalled| panic!("{stalled}"));
    let withdrawn: Vec<u32> = settled.withdrawn.keys().copied().collect();
    // 1: `a % b` on a `Double`; 11, 12, 14, 15: `<=`, `>=`, `<`, `>` between two `Equatable`s.
    assert_eq!(withdrawn, [1, 11, 12, 14, 15], "{settled:#?}");
    for withdrawn in settled.withdrawn.values() {
        assert_eq!(withdrawn.blamed, Blamed::InItsCopy, "{withdrawn:?}");
        assert!(withdrawn.reason().starts_with("unviable: "));
    }
    assert!(
        settled.withdrawn[&1].error.message.contains('%'),
        "{settled:#?}"
    );
}
