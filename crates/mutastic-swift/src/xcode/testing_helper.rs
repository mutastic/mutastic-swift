//! A SwiftPM test bundle run directly on macOS, without SwiftPM's start-up. Swift Testing's tests
//! run through Xcode's `swiftpm-testing-helper`, as `swift test` runs them: given the binary inside
//! the bundle, twice, as `--test-bundle-path` and as its first argument (the bundle's directory
//! fails to load, and the helper traps). XCTest's run through `xcrun xctest`, given the bundle's
//! directory: the helper, asked for XCTest, exits 0 having run nothing, which would read as every
//! mutant missed. `xcrun xctest` prints everything on stderr, in Objective-C's `-[Module.Class
//! test]`, and exits 1 when a test fails.
//!
//! The bundle links XCTest's frameworks, so the helper finds them only with the platform's
//! frameworks on `DYLD_FRAMEWORK_PATH`, and from Xcode 26 `XCTestCore.framework` is in the
//! platform's `PrivateFrameworks`: without that folder, a bundle that links XCTest's Swift support
//! traps on load (`Library not loaded: @rpath/XCTestCore.framework`, exit 133), whatever library it
//! runs. The variables go on the helper's own environment: SIP drops `DYLD_*` from a protected
//! binary (`/usr/bin/python3`, `/bin/sh`) that would pass them on.
//!
//! Checked on a Mac, Xcode 26 and Swift 6.3.3 on arm64, by running each command.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::runner::Library;

/// Where the helper and the frameworks are: the toolchain's `swift` and the platform
/// `xcrun --show-sdk-platform-path` names (`…/Platforms/MacOSX.platform`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Xcode {
    /// The toolchain's `swift`, as `xcrun -f swift` names it.
    pub swift: PathBuf,
    /// The macOS platform's directory.
    pub platform: PathBuf,
}

impl Xcode {
    /// The Xcode `xcode-select -p` names: its default toolchain's `swift`, and its macOS platform.
    /// Not `xcrun --find`, which can name another toolchain's. The Command Line Tools alone have
    /// no XCTest, so they're refused.
    pub fn locate() -> std::io::Result<Self> {
        let developer = PathBuf::from(selected_developer_directory()?);
        let platform = developer.join("Platforms/MacOSX.platform");
        if !platform.is_dir() {
            return Err(std::io::Error::other(format!(
                "{} is no Xcode: mutastic runs XCTest with Xcode's own `xctest` (xcode-select -s \
                 /Applications/Xcode.app)",
                developer.display()
            )));
        }
        Ok(Xcode {
            swift: developer.join("Toolchains/XcodeDefault.xctoolchain/usr/bin/swift"),
            platform,
        })
    }

    /// `swiftpm-testing-helper`, beside the toolchain's `swift`: `usr/libexec/swift/pm/`.
    pub fn helper(&self) -> PathBuf {
        let usr = self
            .swift
            .parent()
            .and_then(Path::parent)
            .unwrap_or(Path::new("/"));
        usr.join("libexec/swift/pm/swiftpm-testing-helper")
    }

    /// `swiftpm-xctest-helper`, beside the testing helper: given a bundle and a file, it writes the
    /// bundle's XCTest tests there as JSON.
    pub fn xctest_helper(&self) -> Command {
        let mut command = Command::new(self.helper().with_file_name("swiftpm-xctest-helper"));
        command.envs(self.environment());
        command
    }

    /// The variables the helper needs to load a test bundle: the platform's frameworks, public and
    /// private, and its libraries.
    pub fn environment(&self) -> Vec<(OsString, OsString)> {
        let developer = self.platform.join("Developer");
        let frameworks = std::env::join_paths([
            developer.join("Library/Frameworks"),
            developer.join("Library/PrivateFrameworks"),
        ])
        .unwrap_or_default();
        vec![
            ("DYLD_FRAMEWORK_PATH".into(), frameworks),
            (
                "DYLD_LIBRARY_PATH".into(),
                developer.join("usr/lib").into_os_string(),
            ),
        ]
    }

    /// The command that runs `library`'s tests in the bundle at `bundle`
    /// (`.build/debug/PkgPackageTests.xctest`), with the variables it needs set on it.
    pub fn command(&self, bundle: &Path, library: Library) -> Command {
        match library {
            Library::SwiftTesting => {
                let binary = executable(bundle);
                let mut command = Command::new(self.helper());
                command
                    .arg("--test-bundle-path")
                    .arg(&binary)
                    .arg(&binary)
                    .args(["--testing-library", "swift-testing"])
                    .envs(self.environment());
                command
            }
            Library::XCTest => {
                let mut command = Command::new("xcrun");
                command.arg("xctest");
                command
            }
        }
    }
}

/// The developer directory `xcode-select -p` prints.
fn selected_developer_directory() -> std::io::Result<String> {
    let output = Command::new("xcode-select").arg("-p").output()?;
    if !output.status.success() {
        return Err(std::io::Error::other(format!(
            "xcode-select -p failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// The executable in a bundle: `Pkg.xctest/Contents/MacOS/Pkg` for `Pkg.xctest`.
pub fn executable(bundle: &Path) -> PathBuf {
    let name = bundle
        .file_stem()
        .map(|stem| stem.to_os_string())
        .unwrap_or_default();
    bundle.join("Contents/MacOS").join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xcode() -> Xcode {
        Xcode {
            swift: PathBuf::from(
                "/Applications/Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/bin/swift",
            ),
            platform: PathBuf::from(
                "/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform",
            ),
        }
    }

    #[test]
    fn the_helper_is_beside_the_toolchains_swift() {
        assert_eq!(
            xcode().helper(),
            PathBuf::from(
                "/Applications/Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/libexec/swift/pm/swiftpm-testing-helper"
            )
        );
    }

    #[test]
    fn the_private_frameworks_are_on_the_framework_path() {
        let environment = xcode().environment();
        let frameworks = environment
            .iter()
            .find(|(name, _)| name == "DYLD_FRAMEWORK_PATH")
            .map(|(_, value)| value.to_string_lossy().into_owned())
            .unwrap_or_default();
        assert!(frameworks.contains("MacOSX.platform/Developer/Library/Frameworks"));
        assert!(frameworks.contains("MacOSX.platform/Developer/Library/PrivateFrameworks"));
    }

    #[test]
    fn swift_testing_runs_through_the_helper_given_the_bundles_binary_twice() {
        let command = xcode().command(
            Path::new("/p/.build/debug/PkgPackageTests.xctest"),
            Library::SwiftTesting,
        );
        let arguments: Vec<_> = command.get_args().map(|a| a.to_string_lossy()).collect();
        assert_eq!(
            arguments,
            [
                "--test-bundle-path",
                "/p/.build/debug/PkgPackageTests.xctest/Contents/MacOS/PkgPackageTests",
                "/p/.build/debug/PkgPackageTests.xctest/Contents/MacOS/PkgPackageTests",
                "--testing-library",
                "swift-testing",
            ]
        );
        assert!(
            command
                .get_envs()
                .any(|(name, value)| name == "DYLD_FRAMEWORK_PATH" && value.is_some())
        );
    }

    #[test]
    fn xctest_runs_through_xcrun_xctest_not_the_helper() {
        let command = xcode().command(
            Path::new("/p/.build/debug/PkgPackageTests.xctest"),
            Library::XCTest,
        );
        assert_eq!(command.get_program(), "xcrun");
        let arguments: Vec<_> = command.get_args().map(|a| a.to_string_lossy()).collect();
        assert_eq!(arguments, ["xctest"]);
    }
}
