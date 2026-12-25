//! An app-hosted Xcode project run end to end on a Mac: `tests/fixtures/xcode/hosted`, a macOS app
//! whose unit tests run inside it, run from `.` as a person runs it. Its coverage once went
//! nowhere: the records' path was relative, and xcodebuild runs the tests in a directory of its
//! own, so every mutant read as one no test reaches. Its missed mutants get a suggested test, from
//! probes written into its test target in the copy.
#![cfg(target_os = "macos")]

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The site finder, built for the tests: `swift build` in the helper package.
fn synsites() -> PathBuf {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../helper");
    let built = Command::new("swift")
        .env("TMPDIR", env!("CARGO_TARGET_TMPDIR"))
        .args([
            "build",
            "--product",
            "synsites",
            "--force-resolved-versions",
        ])
        .current_dir(&helper)
        .status()
        .unwrap_or_else(|error| panic!("swift build: {error}"));
    assert!(built.success(), "swift build failed for the site finder");
    helper.join(".build/debug/synsites")
}

/// `from` copied to `to`, every file and folder.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap_or_else(|error| panic!("{}: {error}", to.display()));
    for entry in std::fs::read_dir(from).unwrap_or_else(|error| panic!("{error}")) {
        let entry = entry.unwrap_or_else(|error| panic!("{error}"));
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap_or_else(|error| panic!("{error}"));
        }
    }
}

/// `mutastic run .` with `extra` in a copy of the fixture, in a folder of its own, `name`: each
/// mutant's `mutant-finished` event, and all it printed.
fn run_hosted(name: &str, extra: &[&str]) -> (Vec<Value>, String) {
    let project = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&project);
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xcode/hosted"),
        &project,
    );
    let output = common::mutastic()
        .args([
            "run",
            ".",
            "--threshold=0",
            "--format=jsonl",
            "--progress=none",
            "--report=none",
        ])
        .args(extra)
        .env("MUTASTIC_SWIFT_SYNSITES", synsites())
        .current_dir(&project)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}\n{stdout}");
    let _ = std::fs::remove_dir_all(&project);
    let finished = stdout
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .filter(|event: &Value| event["reason"] == "mutant-finished")
        .collect();
    (finished, stdout)
}

#[test]
fn an_app_hosted_projects_tests_reach_its_code_from_a_relative_directory() {
    let (finished, stdout) = run_hosted("hosted-coverage", &["--no-suggestions"]);
    // `shipping(total: 10)` reaches the condition and the `return 5`, not the `return 0`.
    let reached: Vec<&Value> = finished
        .iter()
        .filter(|event| event["location"]["file"] == "Hosted/Shipping.swift")
        .filter(|event| event["status"] != "NoCoverage")
        .collect();
    assert!(reached.len() >= 3, "{stdout}");
    assert!(
        reached
            .iter()
            .all(|event| event["coveredBy"][0] == "HostedTests/ShippingTests/testSmallOrdersPay"),
        "{stdout}"
    );
    assert!(
        reached
            .iter()
            .any(|event| event["inputs"]["total"] == serde_json::json!([10])),
        "{stdout}"
    );
}

/// An Xcode project's missed mutant gets the test that catches it, as a package's does: the
/// function's probe goes into the scheme's test target in the copy, and runs through
/// `test-without-building` as the code is and with the mutant live.
#[test]
fn an_xcode_projects_missed_mutant_gets_the_test_that_catches_it() {
    let (finished, stdout) = run_hosted("hosted-suggestions", &[]);
    let boundary = finished
        .iter()
        .find(|event| event["mutation"]["applied"]["text"] == "total >= 50 -> total > 50")
        .unwrap_or_else(|| panic!("no boundary mutant: {stdout}"));
    assert_eq!(boundary["status"], "Survived", "{stdout}");
    let suggestion = &boundary["suggestion"];
    assert_eq!(suggestion["call"], "shipping(total: 50)", "{stdout}");
    assert_eq!(suggestion["today"], "0", "{stdout}");
    assert_eq!(suggestion["withMutant"], "5", "{stdout}");
    assert_eq!(
        boundary["suggestedTest"]["testClass"], "HostedTests",
        "{stdout}"
    );
    // The probes are mutastic's: never run, counted or shown as the project's tests.
    assert!(!stdout.contains("__mutasticProbe"), "{stdout}");
}

/// A test in an XCTest class declared inside another reaches and catches its mutants through
/// `xcodebuild`, run by the runtime name the class's results give it,
/// `_TtCC11HostedTests12HandlingCase5Inner`: `-only-testing` finds such a class by no other.
#[test]
fn a_test_in_a_nested_xctest_class_catches_its_mutants_through_xcodebuild() {
    let (finished, stdout) = run_hosted("hosted-nested", &["--no-suggestions"]);
    let handling: Vec<&Value> = finished
        .iter()
        .filter(|event| event["location"]["file"] == "Hosted/Handling.swift")
        .collect();
    assert!(!handling.is_empty(), "{stdout}");
    let nested = "HostedTests/_TtCC11HostedTests12HandlingCase5Inner/testAddsThree";
    for event in handling {
        assert_eq!(event["status"], "Killed", "{event}");
        assert_eq!(event["coveredBy"], serde_json::json!([nested]), "{event}");
    }
}

/// A branch for each platform and condition, and which of its lines `mutants` lists.
const WHERE: &str = "\
#if canImport(AppKit)
  func kit(items: Int) -> Int { items + 1 }
#elseif canImport(UIKit)
  func kit(items: Int) -> Int { items + 2 }
#endif
#if os(iOS) && targetEnvironment(simulator)
  func system(items: Int) -> Int { items + 3 }
#else
  func system(items: Int) -> Int { items + 4 }
#endif
#if DEBUG && BETA && !swift(>=6)
  func settings(items: Int) -> Int { items + 5 }
#else
  func settings(items: Int) -> Int { items + 6 }
#endif
#if canImport(StoreKit)
  func store(items: Int) -> Int { items + 7 }
#endif
";

/// An Xcode target's mutants are in the branches its Debug build compiles for the platform its
/// tests run on. An app for iOS was once read as one for the Mac with nothing set, so code under
/// `#if os(iOS)` and `#if DEBUG` got no mutants, without a word.
#[test]
fn an_xcode_targets_mutants_are_in_the_branches_its_platform_builds() {
    for (system, sdk, lines) in [
        ("macos", "macosx", [2, 9, 12, 17]),
        ("ios", "iphonesimulator", [4, 7, 12, 17]),
    ] {
        let project =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("hosted-conditions-{system}"));
        let _ = std::fs::remove_dir_all(&project);
        copy(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xcode/hosted"),
            &project,
        );
        let settings = project.join("Hosted.xcodeproj/project.pbxproj");
        let written = std::fs::read_to_string(&settings)
            .unwrap_or_else(|error| panic!("{error}"))
            .replace("SDKROOT = macosx;", &format!("SDKROOT = {sdk};"))
            .replace("CONDITIONS = DEBUG;", "CONDITIONS = \"DEBUG BETA\";");
        std::fs::write(&settings, written).unwrap_or_else(|error| panic!("{error}"));
        std::fs::write(project.join("Hosted/Where.swift"), WHERE)
            .unwrap_or_else(|error| panic!("{error}"));
        let output = common::mutastic()
            .args(["mutants", "."])
            .env("MUTASTIC_SWIFT_SYNSITES", synsites())
            .current_dir(&project)
            .output()
            .unwrap_or_else(|error| panic!("{error}"));
        let said = String::from_utf8_lossy(&output.stdout);
        let mut found: Vec<u32> = said
            .lines()
            .filter_map(|line| line.split("Hosted/Where.swift:").nth(1)?.split(':').next())
            .filter_map(|line| line.parse().ok())
            .collect();
        found.dedup();
        assert_eq!(found, lines, "{system}: {said}");
        let _ = std::fs::remove_dir_all(&project);
    }
}

/// A project that uses a local package and a file from outside its own directory builds and scores
/// from its copy, which is in another: what's outside is built from where it is, gets no mutants,
/// and is named by the run.
#[test]
fn a_project_builds_with_what_it_uses_outside_its_directory() {
    let held = Path::new(env!("CARGO_TARGET_TMPDIR")).join("outside");
    let _ = std::fs::remove_dir_all(&held);
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xcode/outside"),
        &held,
    );
    let loose = || std::fs::read(held.join("Loose/Loose.swift")).unwrap_or_default();
    let before = loose();
    let output = common::mutastic()
        .args(["run", ".", "--format=concise", "--report=none"])
        .env("MUTASTIC_SWIFT_SYNSITES", synsites())
        .current_dir(held.join("App"))
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{errors}\n{said}");
    assert!(said.contains("✓ 4 caught (4)"), "{said}");
    assert!(
        format!("{said}{errors}").contains("note: ../Loose/Loose.swift is outside this directory"),
        "{said}{errors}"
    );
    assert_eq!(loose(), before);
    let _ = std::fs::remove_dir_all(&held);
}
