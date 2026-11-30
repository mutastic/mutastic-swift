//! An app-hosted Xcode project run end to end on a Mac: `tests/fixtures/xcode/hosted`, a macOS app
//! whose unit tests run inside it, run from `.` as a person runs it. Its coverage once went
//! nowhere: the records' path was relative, and xcodebuild runs the tests in a directory of its
//! own, so every mutant read as one no test reaches.
#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::process::Command;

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

#[test]
fn an_app_hosted_projects_tests_reach_its_code_from_a_relative_directory() {
    let project = Path::new(env!("CARGO_TARGET_TMPDIR")).join("hosted");
    let _ = std::fs::remove_dir_all(&project);
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xcode/hosted"),
        &project,
    );
    let output = Command::new(env!("CARGO_BIN_EXE_mutastic-swift"))
        .args([
            "run",
            ".",
            "--threshold=0",
            "--no-suggestions",
            "--format=jsonl",
            "--progress=none",
            "--report=none",
        ])
        .env("MUTASTIC_SWIFT_SYNSITES", synsites())
        .current_dir(&project)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}\n{stdout}");
    let finished: Vec<serde_json::Value> = stdout
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .filter(|event: &serde_json::Value| event["reason"] == "mutant-finished")
        .collect();
    // `shipping(total: 10)` reaches the condition and the `return 5`, not the `return 0`.
    let reached: Vec<&serde_json::Value> = finished
        .iter()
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
    let _ = std::fs::remove_dir_all(&project);
}
