//! The copy mutants are built in keeps every target, C ones too, and builds: the `c-target`
//! fixture, a Swift target over a C one, built with the Swift toolchain on `PATH` (CI's image has
//! it; without it this fails rather than skips).

use std::path::{Path, PathBuf};
use std::process::Command;

use mutastic_swift::project::copy::{
    copy_package, copy_package_keeping, copy_package_to_mutate, forget_a_moved_build, write,
};
use mutastic_swift::scratch::Scratch;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/c-target")
}

/// A directory for the test holding `held`, which removes it when the test ends.
fn scratch(held: &Scratch, name: &str) -> PathBuf {
    held.path().join(name)
}

/// What each test holds: its directories, gone when it ends.
fn held() -> Scratch {
    Scratch::new("copy").unwrap_or_else(|error| panic!("{error}"))
}

/// The fixture, with what a Mac and a build leave in a package: an AppleDouble file whose bytes
/// aren't UTF-8, and a `.build` directory.
fn package_with_leftovers(held: &Scratch, name: &str) -> PathBuf {
    let package = scratch(held, &format!("{name}-from"));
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
    let held = held();
    let from = package_with_leftovers(&held, "to");
    let to = scratch(&held, "to");
    let copied = copy_package(&from, &to).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(copied.apple_double, 1);
    assert!(to.join("Sources/CHelpers/helpers.c").is_file());
    assert!(to.join("Sources/CHelpers/include/helpers.h").is_file());
    assert!(!to.join("Sources/Uses/._Uses.swift").exists());
    assert!(!to.join(".build").exists());
}

/// A copy's build stays where it was made, and starts afresh once the copy has moved, as a package
/// moved since, or a `.build` restored under another path, has: Clang's module cache names its own
/// directory, and refused to build anywhere else. One made before it said where starts afresh too.
#[test]
fn a_moved_copys_build_starts_afresh() {
    let held = held();
    let first = scratch(&held, "made-here");
    copy_package(&fixture(), &first).unwrap_or_else(|error| panic!("{error}"));
    std::fs::create_dir_all(first.join(".build/debug/ModuleCache"))
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(forget_a_moved_build(&first).unwrap_or_else(|error| panic!("{error}")));
    std::fs::create_dir_all(first.join(".build/debug/ModuleCache"))
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(!forget_a_moved_build(&first).unwrap_or_else(|error| panic!("{error}")));
    assert!(first.join(".build/debug/ModuleCache").is_dir());

    let moved = scratch(&held, "moved-here");
    std::fs::rename(&first, &moved).unwrap_or_else(|error| panic!("{error}"));
    assert!(forget_a_moved_build(&moved).unwrap_or_else(|error| panic!("{error}")));
    assert!(!moved.join(".build/debug").exists());
    assert!(moved.join("Package.swift").is_file());
}

#[test]
fn copying_again_writes_only_what_changed() {
    let held = held();
    let from = package_with_leftovers(&held, "again");
    let to = scratch(&held, "again");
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
    let held = held();
    let from = package_with_leftovers(&held, "links");
    std::os::unix::fs::symlink("helpers.h", from.join("Sources/CHelpers/include/linked.h"))
        .unwrap_or_else(|error| panic!("{error}"));
    let to = scratch(&held, "links");
    copy_package(&from, &to).unwrap_or_else(|error| panic!("{error}"));
    let link = std::fs::read_link(to.join("Sources/CHelpers/include/linked.h"))
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(link, Path::new("helpers.h"));
}

#[test]
fn the_copy_builds_and_its_tests_pass() {
    let held = held();
    let to = scratch(&held, "build");
    copy_package(&package_with_leftovers(&held, "build"), &to)
        .unwrap_or_else(|error| panic!("{error}"));
    let status = Command::new("swift")
        .env("TMPDIR", env!("CARGO_TARGET_TMPDIR"))
        .args(["test", "--package-path"])
        .arg(&to)
        .status()
        .unwrap_or_else(|error| panic!("swift test: {error}; is Swift on PATH?"));
    assert!(status.success(), "swift test in the copy");
}

/// A source renamed and a directory deleted since the last copy are gone from the copy, so the
/// old file isn't built beside the new; what a build or a run wrote in the copy stays.
#[test]
fn what_the_package_no_longer_has_is_removed_and_what_builds_wrote_stays() {
    let held = held();
    let from = package_with_leftovers(&held, "removed");
    let to = scratch(&held, "removed");
    let write = |file: PathBuf, text: &str| {
        std::fs::create_dir_all(file.parent().unwrap_or(&file))
            .and_then(|()| std::fs::write(&file, text))
            .unwrap_or_else(|error| panic!("{error}"));
    };
    write(from.join("Sources/Gone/Gone.swift"), "let gone = 1\n");
    copy_package(&from, &to).unwrap_or_else(|error| panic!("{error}"));
    write(to.join(".build/debug/built.o"), "");
    write(to.join(".swiftpm/state"), "");
    write(to.join("Package.resolved"), "{}\n");
    write(to.join("Sources/Uses/__mutastic.swift"), "");
    write(to.join("Tests/UsesTests/__mutasticProbes.swift"), "");
    std::fs::rename(
        from.join("Sources/Uses/Uses.swift"),
        from.join("Sources/Uses/Renamed.swift"),
    )
    .unwrap_or_else(|error| panic!("{error}"));
    std::fs::remove_dir_all(from.join("Sources/Gone")).unwrap_or_else(|error| panic!("{error}"));

    let run_writes = ["__mutastic.swift", "__mutasticProbes.swift"];
    let again =
        copy_package_keeping(&from, &to, &run_writes).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(again.removed, 2);
    assert!(to.join("Sources/Uses/Renamed.swift").is_file());
    assert!(!to.join("Sources/Uses/Uses.swift").exists());
    assert!(!to.join("Sources/Gone").exists());
    for kept in [
        ".build/debug/built.o",
        ".swiftpm/state",
        "Package.resolved",
        "Sources/Uses/__mutastic.swift",
        "Tests/UsesTests/__mutasticProbes.swift",
    ] {
        assert!(to.join(kept).exists(), "{kept} stays");
    }
}

/// The files a run mutates stay as the last run left them, for it to write only where they aren't
/// what they should be: a file written again, even with the same bytes, is compiled again.
#[test]
fn what_a_run_mutates_is_left_to_it() {
    let held = held();
    let from = package_with_leftovers(&held, "mutated");
    let to = scratch(&held, "mutated");
    let source = to.join("Sources/Uses/Uses.swift");
    let mutate =
        || copy_package_to_mutate(&from, &to, &[], &[&source]).unwrap_or_else(|e| panic!("{e}"));
    let first = mutate();
    assert!(first.written > 0);
    assert!(source.is_file(), "a file that isn't there yet is copied");

    write(&to, &source, "mutants").unwrap_or_else(|e| panic!("{e}"));
    let long_ago = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000);
    std::fs::File::options()
        .write(true)
        .open(&source)
        .and_then(|file| file.set_modified(long_ago))
        .unwrap_or_else(|e| panic!("{e}"));
    let again = mutate();
    assert_eq!(again.written, 0);
    assert_eq!(again.unchanged, first.written);
    write(&to, &source, "mutants").unwrap_or_else(|e| panic!("{e}"));
    let modified = std::fs::metadata(&source).and_then(|there| there.modified());
    assert_eq!(modified.unwrap_or_else(|e| panic!("{e}")), long_ago);

    // One the run no longer mutates is the project's again.
    let restored = copy_package(&from, &to).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(restored.written, 1);
}

/// A link out of the package leads to the same place from the copy, and a run that writes there
/// writes a file of the copy's: the file it led to, somebody's own, stays as it is.
#[cfg(unix)]
#[test]
fn what_a_run_writes_through_a_link_stays_in_the_copy() {
    use std::fs;
    use std::os::unix::fs::symlink;
    let held = held();
    let at = |name: &str| held.path().join(name);
    let make = || -> std::io::Result<()> {
        fs::create_dir_all(at("package/Sources"))?;
        fs::create_dir_all(at("beside/Deep"))?;
        for file in [
            "beside/A.swift",
            "beside/Deep/B.swift",
            "beside/Deep/C.swift",
        ] {
            fs::write(at(file), "theirs")?;
        }
        fs::write(at("package/Sources/D.swift"), "theirs")?;
        symlink(at("beside/A.swift"), at("package/Sources/Whole.swift"))?;
        symlink("../../beside/A.swift", at("package/Sources/Relative.swift"))?;
        symlink("../../beside/Deep", at("package/Sources/Deep"))?;
        symlink("D.swift", at("package/Sources/Same.swift"))?;
        Ok(())
    };
    make().unwrap_or_else(|error| panic!("{error}"));
    let copy = at("package/.build/mutastic/copy");
    let read = |path: &Path| fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}"));
    // A second run starts from what the first left.
    for _ in 0..2 {
        copy_package(&at("package"), &copy).unwrap_or_else(|error| panic!("{error}"));
        for file in [
            "Whole.swift",
            "Relative.swift",
            "Deep/B.swift",
            "Same.swift",
        ] {
            let path = copy.join("Sources").join(file);
            assert_eq!(read(&path), "theirs", "{file}");
            write(&copy, &path, "mutated").unwrap_or_else(|error| panic!("{file}: {error}"));
            assert_eq!(read(&path), "mutated", "{file}");
        }
        assert_eq!(read(&copy.join("Sources/Deep/C.swift")), "theirs");
        assert_eq!(read(&copy.join("Sources/D.swift")), "theirs");
        for file in [
            "beside/A.swift",
            "beside/Deep/B.swift",
            "package/Sources/D.swift",
        ] {
            assert_eq!(read(&at(file)), "theirs", "{file}");
        }
    }
    for outside in [
        at("beside/A.swift"),
        copy.join("../../../Sources/D.swift"),
        copy.join("Sources/../../copied/D.swift"),
    ] {
        assert!(
            write(&copy, &outside, "mutated").is_err(),
            "{}",
            outside.display()
        );
    }
    assert_eq!(read(&at("beside/A.swift")), "theirs");
    assert_eq!(read(&at("package/Sources/D.swift")), "theirs");
}

/// A directory of the package's own where a link was: the copy's link goes, not what it led to.
#[cfg(unix)]
#[test]
fn a_directory_where_a_link_was_leaves_what_it_led_to() {
    use std::fs;
    let held = held();
    let at = |name: &str| held.path().join(name);
    let make = || -> std::io::Result<()> {
        fs::create_dir_all(at("package/Deep"))?;
        fs::create_dir_all(at("beside"))?;
        fs::write(at("beside/C.swift"), "theirs")?;
        fs::create_dir_all(at("copy"))?;
        std::os::unix::fs::symlink(at("beside"), at("copy/Deep"))?;
        copy_package(&at("package"), &at("copy")).map(|_| ())
    };
    make().unwrap_or_else(|error| panic!("{error}"));
    assert!(at("beside/C.swift").is_file());
    assert!(at("copy/Deep").is_dir() && !at("copy/Deep/C.swift").exists());
}

/// The next run may start in the second the last one's build ended in, which the copy keeps.
#[test]
fn a_copy_waits_for_the_second_its_last_build_ended_in() {
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs())
    };
    let held = held();
    let (from, to) = (
        package_with_leftovers(&held, "waits"),
        held.path().join("to"),
    );
    copy_package(&from, &to).unwrap_or_else(|error| panic!("{error}"));
    std::fs::create_dir_all(to.join(".build")).unwrap_or_else(|error| panic!("{error}"));
    let ended = now();
    std::fs::write(to.join(".build/mutastic-built"), ended.to_string())
        .unwrap_or_else(|error| panic!("{error}"));
    copy_package(&from, &to).unwrap_or_else(|error| panic!("{error}"));
    assert!(now() > ended);
}
