//! A SwiftPM package's targets, as `swift package describe --type json` gives them, not as
//! `Package.swift` is written: the manifest is Swift, and only SwiftPM can run it.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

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
}

/// The temporary directory the Swift tools mutastic starts in the package at `package` are given:
/// its `.build/mutastic/tmp`, which goes with the build. SwiftPM leaves a lock file and an empty
/// directory in the temporary directory each time it runs, which add up over runs.
pub fn tools_tmp(package: &Path) -> io::Result<std::path::PathBuf> {
    let tmp = package.join(".build").join("mutastic").join("tmp");
    std::fs::create_dir_all(&tmp)?;
    Ok(std::path::absolute(&tmp).unwrap_or(tmp))
}

/// The package at `package`: its name, as its manifest gives it, and its targets whose code is
/// mutated.
pub fn read(package: &Path) -> io::Result<(String, Vec<Target>)> {
    let output = Command::new("swift")
        .env("TMPDIR", tools_tmp(package)?)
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
    let name = described["name"].as_str().unwrap_or_default().to_owned();
    Ok((name, mutated(&described)))
}

/// The targets a description holds whose code is mutated.
pub fn mutated(described: &Value) -> Vec<Target> {
    let Some(targets) = described["targets"].as_array() else {
        return Vec::new();
    };
    targets
        .iter()
        .filter(|target| matches!(target["type"].as_str(), Some("library" | "executable")))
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
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
            }]
        );
    }
}
