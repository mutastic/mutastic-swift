//! The copy mutants are built in keeps every target, C ones too, and builds: the `c-target`
//! fixture, a Swift target over a C one, built with the Swift toolchain on `PATH` (CI's image has
//! it; without it this fails rather than skips).

use std::path::{Path, PathBuf};
use std::process::Command;

use mutastic_swift::project::copy::copy_package;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/c-target")
}

fn scratch(name: &str) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("mutastic-swift-copy-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    path
}

/// The fixture, with what a Mac and a build leave in a package: an AppleDouble file whose bytes
/// aren't UTF-8, and a `.build` directory.
fn package_with_leftovers(name: &str) -> PathBuf {
    let package = scratch(&format!("{name}-from"));
    let copied = copy_package(&fixture(), &package).unwrap_or_else(|error| panic!("{error}"));
    assert!(copied.written > 0);
    std::fs::write(
        package.join("Sources/Uses/._Uses.swift"),
        [0x00, 0x05, 0x16, 0x07, 0xff],
    )
    .unwrap_or_else(|error| panic!("{error}"));
    std::fs::create_dir_all(package.join(".build/debug")).unwrap_or_else(|error| panic!("{error}"));
    package
}

#[test]
fn the_c_target_is_kept_and_apple_double_and_the_build_are_left_out() {
    let from = package_with_leftovers("to");
    let to = scratch("to");
    let copied = copy_package(&from, &to).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(copied.apple_double, 1);
    assert!(to.join("Sources/CHelpers/helpers.c").is_file());
    assert!(to.join("Sources/CHelpers/include/helpers.h").is_file());
    assert!(!to.join("Sources/Uses/._Uses.swift").exists());
    assert!(!to.join(".build").exists());
}

#[test]
fn copying_again_writes_only_what_changed() {
    let from = package_with_leftovers("again");
    let to = scratch("again");
    copy_package(&from, &to).unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(
        from.join("Sources/Uses/Uses.swift"),
        "public let changed = 1\n",
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let again = copy_package(&from, &to).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(again.written, 1);
    assert!(again.unchanged > 0);
}

#[cfg(unix)]
#[test]
fn a_link_is_copied_as_a_link() {
    let from = package_with_leftovers("links");
    std::os::unix::fs::symlink("helpers.h", from.join("Sources/CHelpers/include/linked.h"))
        .unwrap_or_else(|error| panic!("{error}"));
    let to = scratch("links");
    copy_package(&from, &to).unwrap_or_else(|error| panic!("{error}"));
    let link = std::fs::read_link(to.join("Sources/CHelpers/include/linked.h"))
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(link, Path::new("helpers.h"));
}

#[test]
fn the_copy_builds_and_its_tests_pass() {
    let to = scratch("build");
    copy_package(&package_with_leftovers("build"), &to).unwrap_or_else(|error| panic!("{error}"));
    let status = Command::new("swift")
        .args(["test", "--package-path"])
        .arg(&to)
        .status()
        .unwrap_or_else(|error| panic!("swift test: {error}; is Swift on PATH?"));
    assert!(status.success(), "swift test in the copy");
}
