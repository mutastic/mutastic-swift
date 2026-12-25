//! A SwiftPM package's targets, as `swift package describe --type json` gives them, not as
//! `Package.swift` is written: the manifest is Swift, and only SwiftPM can run it.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::scratch::Scratch;

/// A target whose Swift sources are mutated: a library or an executable, not a test, a macro or a
/// plugin, and Swift, not C.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Its name, the module's.
    pub name: String,
    /// Its directory, from the package's top.
    pub path: PathBuf,
    /// Its Swift files, from the package's top.
    pub sources: Vec<PathBuf>,
    /// The package's targets it depends on, by name: a test target's are the modules it tests.
    pub depends_on: Vec<String>,
}

/// The temporary directory the Swift tools mutastic starts are given: SwiftPM leaves a lock file and
/// an empty directory in it each time it runs, which add up over runs.
#[derive(Debug)]
pub enum ToolsTmp {
    /// The package's `.build/mutastic/tmp`, which goes with the build.
    Kept(PathBuf),
    /// One in the machine's temporary directory, which goes once the tool is done.
    Apart(Scratch),
}

impl ToolsTmp {
    /// The one for the tools started for the package at `package`: its own, or one apart when its
    /// path has a character that isn't ASCII. SwiftPM asks the compiler about its target from the
    /// temporary directory, and can't read the answer from one like that.
    pub fn of(package: &Path) -> io::Result<Self> {
        let tmp = package.join(".build").join("mutastic").join("tmp");
        let tmp = std::path::absolute(&tmp).unwrap_or(tmp);
        if !tmp.to_string_lossy().is_ascii() {
            return Scratch::new("tools").map(Self::Apart);
        }
        std::fs::create_dir_all(&tmp)?;
        Ok(Self::Kept(tmp))
    }

    pub fn path(&self) -> &Path {
        match self {
            Self::Kept(path) => path,
            Self::Apart(scratch) => scratch.path(),
        }
    }
}

/// The package at `package`: its name, as its manifest gives it, its targets whose code is
/// mutated, and how many test targets it has.
pub fn read(package: &Path) -> io::Result<Described> {
    let tmp = ToolsTmp::of(package)?;
    let output = Command::new("swift")
        .env("TMPDIR", tmp.path())
        .args(["package", "--package-path"])
        .arg(package)
        .args(["describe", "--type", "json"])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "swift package describe failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let described: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| io::Error::other(format!("swift package describe: {error}")))?;
    Ok(Described {
        name: described["name"].as_str().unwrap_or_default().to_owned(),
        targets: mutated(&described),
        tests: test_targets(&described),
        test_targets: tested(&described),
        test_names: test_names(&described),
        platforms: described["platforms"]
            .as_array()
            .map(|platforms| {
                platforms
                    .iter()
                    .filter_map(|platform| platform["name"].as_str())
                    .map(str::to_lowercase)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// What `swift package describe` says of a package: its name, the targets whose code is mutated,
/// and how many test targets it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
    pub name: String,
    pub targets: Vec<Target>,
    pub tests: usize,
    /// Its Swift test targets, whose files the report finds each test in.
    pub test_targets: Vec<Target>,
    /// Every test target's name, whatever its language: what SwiftPM names its tests' binary by.
    pub test_names: Vec<String>,
    /// The platforms its manifest names, `ios`, `macos`; none for every platform.
    pub platforms: Vec<String>,
}

impl Described {
    /// Whether it's for iOS and not for macOS, so `swift build` here can't build it.
    pub fn ios_only(&self) -> bool {
        let named = |name: &str| self.platforms.iter().any(|platform| platform == name);
        named("ios") && !named("macos")
    }
}

/// How many test targets a description holds.
pub fn test_targets(described: &Value) -> usize {
    test_names(described).len()
}

/// The names of the test targets a description holds, whatever their language.
fn test_names(described: &Value) -> Vec<String> {
    described["targets"]
        .as_array()
        .map_or_else(Vec::new, |targets| {
            targets
                .iter()
                .filter(|target| target["type"].as_str() == Some("test"))
                .map(|target| target["name"].as_str().unwrap_or_default().to_owned())
                .collect()
        })
}

/// The targets a description holds whose code is mutated.
pub fn mutated(described: &Value) -> Vec<Target> {
    swift_targets(described, |kind| matches!(kind, "library" | "executable"))
}

/// The Swift test targets a description holds.
pub fn tested(described: &Value) -> Vec<Target> {
    swift_targets(described, |kind| kind == "test")
}

/// The Swift targets of the kinds `wanted` keeps, with their Swift files.
fn swift_targets(described: &Value, wanted: impl Fn(&str) -> bool) -> Vec<Target> {
    let Some(targets) = described["targets"].as_array() else {
        return Vec::new();
    };
    targets
        .iter()
        .filter(|target| target["type"].as_str().is_some_and(&wanted))
        .filter(|target| target["module_type"].as_str() == Some("SwiftTarget"))
        .filter_map(|target| {
            let path = PathBuf::from(target["path"].as_str()?);
            let sources = target["sources"]
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .filter(|source| source.ends_with(".swift"))
                .map(|source| path.join(source))
                .collect();
            Some(Target {
                name: target["name"].as_str()?.to_owned(),
                path,
                sources,
                depends_on: target["target_dependencies"]
                    .as_array()
                    .map(|names| {
                        names
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the tools' own files would go, `.build` here, is a file.
    #[test]
    fn a_package_the_tools_cant_write_beside_isnt_read() {
        let held = Scratch::new("no-build").unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(held.path().join(".build"), "").unwrap_or_else(|e| panic!("{e}"));
        assert!(ToolsTmp::of(held.path()).is_err());
        assert!(read(held.path()).is_err());
    }

    #[test]
    fn only_swift_libraries_and_executables_are_mutated() {
        let described: Value = serde_json::from_str(
            r#"{"targets": [
                {"name": "PricingTests", "type": "test", "module_type": "SwiftTarget",
                 "path": "Tests/PricingTests", "sources": ["PricingTests.swift"]},
                {"name": "CHelpers", "type": "library", "module_type": "ClangTarget",
                 "path": "Sources/CHelpers", "sources": ["helpers.c"]},
                {"name": "Pricing", "type": "library", "module_type": "SwiftTarget",
                 "path": "Sources/Pricing", "sources": ["Pricing.swift", "README.md"]}
            ]}"#,
        )
        .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            mutated(&described),
            [Target {
                name: "Pricing".to_owned(),
                path: PathBuf::from("Sources/Pricing"),
                sources: vec![PathBuf::from("Sources/Pricing/Pricing.swift")],
                depends_on: Vec::new(),
            }]
        );
    }

    #[test]
    fn the_tools_have_the_packages_directory_unless_they_cant_read_its_path() {
        let held = Scratch::new("tools-tmp").unwrap_or_else(|error| panic!("{error}"));
        let of = |name: &str| {
            ToolsTmp::of(&held.path().join(name)).unwrap_or_else(|error| panic!("{error}"))
        };
        let own = of("My App");
        assert_eq!(own.path(), held.path().join("My App/.build/mutastic/tmp"));
        assert!(own.path().is_dir());
        let apart = of("Café");
        let path = apart.path().to_path_buf();
        assert!(
            path.is_dir() && path.to_string_lossy().is_ascii(),
            "{path:?}"
        );
        drop(apart);
        assert!(!path.exists());
    }

    #[test]
    fn a_package_for_ios_and_not_macos_is_ios_only() {
        let described = |platforms: &[&str]| Described {
            test_targets: Vec::new(),
            test_names: Vec::new(),
            name: String::new(),
            targets: Vec::new(),
            tests: 1,
            platforms: platforms.iter().map(|p| (*p).to_owned()).collect(),
        };
        assert!(described(&["ios"]).ios_only());
        assert!(!described(&["ios", "macos"]).ios_only());
        assert!(!described(&[]).ios_only());
        let json: Value = serde_json::from_str(
            r#"{"targets": [{"type": "test"}, {"type": "library"}, {"type": "test"}]}"#,
        )
        .unwrap_or_default();
        assert_eq!(test_targets(&json), 2);
    }
}
