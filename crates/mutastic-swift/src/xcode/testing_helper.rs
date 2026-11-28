//! A SwiftPM test bundle run directly on macOS: Xcode's `swiftpm-testing-helper` loads the bundle
//! and runs one test library in it, as `swift test` does, without SwiftPM's start-up.
//!
//! The bundle links XCTest's frameworks, so the helper finds them only with the platform's
//! frameworks on `DYLD_FRAMEWORK_PATH`, and from Xcode 26 `XCTestCore.framework` is in the
//! platform's `PrivateFrameworks`: without that folder, a bundle that links XCTest's Swift support
//! traps on load (`Library not loaded: @rpath/XCTestCore.framework`, exit 133), whatever library it
//! runs. The variables go on the helper's own environment: SIP drops `DYLD_*` from a protected
//! binary (`/usr/bin/python3`, `/bin/sh`) that would pass them on.
//!
//! Written from what the Mac's survey found; checked against a recording on a Mac later.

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
    /// `swiftpm-testing-helper`, beside the toolchain's `swift`: `usr/libexec/swift/pm/`.
    pub fn helper(&self) -> PathBuf {
        let usr = self
            .swift
            .parent()
            .and_then(Path::parent)
            .unwrap_or(Path::new("/"));
        usr.join("libexec/swift/pm/swiftpm-testing-helper")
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
        let mut command = Command::new(self.helper());
        command
            .arg("--test-bundle-path")
            .arg(executable(bundle))
            .arg("--testing-library")
            .arg(match library {
                Library::SwiftTesting => "swift-testing",
                Library::XCTest => "xctest",
            })
            .envs(self.environment());
        command
    }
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
    fn the_command_runs_the_bundles_executable_with_one_library() {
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
}
