//! A SwiftUI view's mutants build with it (mutastic-swift#153): `fixtures/swiftui-body`'s `body` is
//! one expression of about 230 lines, with `Bool`s passed to its modifiers. Each such argument is
//! switched where it is. Copying the statement around it, the whole `body`, for each of its
//! mutants made the type checker take minutes on this view and give up on a bigger one, which
//! withdrew every mutant in it as one that doesn't compile.
#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use mutastic_swift::project::copy::copy_package;
use mutastic_swift::scratch::Scratch;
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

#[test]
fn a_swiftui_bodys_mutants_build_in_seconds() {
    let synsites = synsites();
    let scratch = Scratch::in_dir(Path::new(env!("CARGO_TARGET_TMPDIR")), "swiftui-body")
        .unwrap_or_else(|error| panic!("{error}"));
    let package = scratch.path().join("Panel");
    copy_package(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/swiftui-body"),
        &package,
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let started = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_mutastic-swift"))
        .args([
            "run",
            ".",
            "--threshold=0",
            "--format=jsonl",
            "--progress=none",
            "--report=none",
            "--no-suggestions",
        ])
        .env("MUTASTIC_SWIFT_SYNSITES", synsites)
        .current_dir(&package)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let took = started.elapsed();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}\n{stdout}");
    let finished: Vec<Value> = stdout
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .filter(|event: &Value| event["reason"] == "mutant-finished")
        .collect();
    assert!(finished.len() >= 50, "{stdout}");
    // A withdrawn mutant's reason is "unviable: " and the compiler's message.
    let withdrawn: Vec<&Value> = finished
        .iter()
        .filter(|event| event.to_string().contains("unviable: "))
        .collect();
    assert!(withdrawn.is_empty(), "{withdrawn:#?}");
    // Minutes when each argument's mutants copied the whole body.
    assert!(took < Duration::from_secs(150), "took {took:?}");
}
