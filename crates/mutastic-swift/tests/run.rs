//! `mutastic-swift run` end to end, on Linux and macOS, on a copy of the pricing sample: the site
//! finder built from `helper/` (CI keeps its build), every mutant written and settled, the baseline
//! run, then each mutant's tests. The sample's tests miss two of its mutants, at the edges.
#![cfg(any(target_os = "linux", target_os = "macos"))]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The site finder, built as the helper's tests build it.
fn synsites() -> PathBuf {
    let helper = repository().join("helper");
    let built = Command::new("swift")
        .args([
            "build",
            "--product",
            "synsites",
            "--force-resolved-versions",
            "--package-path",
        ])
        .arg(&helper)
        .status()
        .unwrap_or_else(|error| panic!("swift build: {error}; is Swift on PATH?"));
    assert!(built.success(), "the site finder builds");
    helper.join(".build/debug/synsites")
}

#[test]
fn a_run_of_the_pricing_sample_names_the_mutants_its_tests_miss() {
    let sample = std::env::temp_dir().join(format!("mutastic-swift-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sample);
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = Command::new(env!("CARGO_BIN_EXE_mutastic-swift"))
        .args(["run", "--format=concise"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    // The defaults, as every edition's: the comparison moved to its edge's partner is `stronger`'s.
    assert!(
        said.contains("Mutants  ✓ 10 caught · ✗ 1 missed (11)"),
        "{said}"
    );
    assert!(said.contains("Score  90.9%  [PASS]"), "{said}");
    assert!(
        said.contains("Pricing.swift:12 no test checks discount() at total == 100"),
        "{said}"
    );
    assert!(sample.join(".build/mutastic/mutation.json").is_file());
}

#[test]
fn a_threshold_above_the_score_fails_the_run() {
    let sample =
        std::env::temp_dir().join(format!("mutastic-swift-run-high-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sample);
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = Command::new(env!("CARGO_BIN_EXE_mutastic-swift"))
        .args(["run", "--threshold=95"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// `verify` runs only the mutant it names, and fails while no test catches it.
#[test]
fn verify_says_a_mutant_no_test_catches_is_still_missed() {
    let sample = std::env::temp_dir().join(format!("mutastic-swift-verify-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sample);
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = Command::new(env!("CARGO_BIN_EXE_mutastic-swift"))
        .args(["verify", "m86f9a31d"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{said}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(said, "mutastic: m86f9a31d is still missed\n");
}
