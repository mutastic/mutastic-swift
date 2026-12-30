//! The settle loop on a real build: the `settle` fixture's mutants, as the site finder recorded
//! them (`sites.jsonl`), written into a copy of the package and built with the Swift toolchain on
//! `PATH` until it builds. The mutants that can't compile are withdrawn, each with the compiler's
//! reason, and no other.

use std::path::Path;
use std::process::Command;

use mutastic_swift::build::settle::{self, Blamed, Build, Mutated};
use mutastic_swift::build::{runtime, sites};
use mutastic_swift::project::copy::{copy_package, write};
use mutastic_swift::run::parts::build_copy;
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
        Ok(Build::of(&output))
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

/// A source written straight after a build is built by the next (mutastic-swift#146). swift-driver
/// takes a file written in the same second its last build ended in for one it has compiled, so a
/// copy rewritten as a build returned kept its old object, and a run's tests reached none of its
/// mutants. Each round writes a function of its own, as a run writes, and builds at once: its
/// object must have it.
#[test]
fn a_source_written_as_a_build_returns_is_built_by_the_next() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/settle");
    let scratch = Scratch::new("rebuilt").unwrap_or_else(|error| panic!("{error}"));
    let copy = scratch.path().join("settle");
    copy_package(&fixture, &copy).unwrap_or_else(|error| panic!("{error}"));
    let source = copy.join("Sources/Shapes/Shapes.swift");
    let original = std::fs::read_to_string(&source).unwrap_or_else(|error| panic!("{error}"));
    for round in 1..=5 {
        let function = format!("builtInRound{round}");
        let written = format!("{original}\npublic func {function}() -> Int {{ {round} }}\n");
        write(&copy, &source, &written).unwrap_or_else(|error| panic!("{error}"));
        let built = build_copy(&copy, &copy).unwrap_or_else(|error| panic!("{error}"));
        assert!(built.passed, "{}", built.output);
        // Swift 6.3's build system keeps an object a source; 6.4's, one a module.
        let debug = copy.join(".build/debug");
        let object = [
            debug.join("Shapes.build/Shapes.swift.o"),
            debug.join("Shapes.o"),
        ]
        .into_iter()
        .find(|object| object.exists())
        .unwrap_or_else(|| panic!("no object of Shapes in {}", debug.display()));
        let bytes = std::fs::read(&object).unwrap_or_else(|error| panic!("{error}"));
        assert!(
            bytes
                .windows(function.len())
                .any(|window| window == function.as_bytes()),
            "round {round}: {} was built from an older Shapes.swift, without {function}",
            object.display()
        );
    }
}
