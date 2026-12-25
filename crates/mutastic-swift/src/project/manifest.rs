//! The copy's manifest. A package's local dependencies are named from its own directory,
//! `.package(path: "../Shared")`, and the copy is in another, `.build/mutastic/copy`, where
//! `../Shared` is nothing. So the copy's manifest ends with a few lines of mutastic's that name
//! each from the package again. They run as the manifest does, after it, so a path the manifest
//! works out is found as one it writes; a package inside the package is in the copy too, and
//! stays the copy's.

use std::fs;
use std::io;
use std::path::Path;

/// The line mutastic's part of a manifest starts with.
const MARK: &str = "// Written by mutastic into its own copy: local packages, from where they are.";

/// The first tools version whose manifests can read a dependency back, and the first whose
/// dependencies have traits to keep.
const READS_DEPENDENCIES: (u32, u32) = (5, 6);
const HAS_TRAITS: (u32, u32) = (6, 1);

/// Names the local packages the manifests in `copy` depend on, outside the package, from
/// `package`, whose copy it is: `Package.swift`, and each `Package@swift-….swift`.
pub fn keep_local_packages(package: &Path, copy: &Path) -> io::Result<()> {
    let from = fs::canonicalize(package)?;
    for entry in fs::read_dir(copy)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("Package") || !name.ends_with(".swift") {
            continue;
        }
        let manifest = fs::read_to_string(entry.path())?;
        if let Some(kept) = with_local_packages(&manifest, &from.to_string_lossy()) {
            crate::project::copy::write(copy, &entry.path(), &kept)?;
        }
    }
    Ok(())
}

/// `manifest`, with its local packages outside the package named from `from`; none when it has no
/// dependency by path, or is for tools too old to say what its dependencies are.
fn with_local_packages(manifest: &str, from: &str) -> Option<String> {
    let tools = tools_version(manifest)?;
    // The package is `package` in every manifest SwiftPM makes; under another name it isn't found.
    let named = manifest.contains("let package") || manifest.contains("var package");
    let by_path = manifest.contains(".package(") && manifest.contains("path:");
    if tools < READS_DEPENDENCIES || !named || !by_path {
        return None;
    }
    let traits = if tools >= HAS_TRAITS {
        ", traits: dependency.traits"
    } else {
        ""
    };
    let from = from.replace('\\', "\\\\").replace('"', "\\\"");
    Some(format!(
        r#"{manifest}

{MARK}
package.dependencies = package.dependencies.map {{ dependency in
  guard case .fileSystem(let name, let path) = dependency.kind,
    !path.hasPrefix("/"), !path.hasPrefix("~")
  else {{ return dependency }}
  var depth = 0
  var isOutside = false
  for part in path.split(separator: "/") where part != "." {{
    depth += part == ".." ? -1 : 1
    if depth < 0 {{ isOutside = true }}
  }}
  guard isOutside else {{ return dependency }}
  let whole = "{from}/" + path
  guard let name else {{ return .package(path: whole{traits}) }}
  return .package(name: name, path: whole{traits})
}}
"#
    ))
}

/// The tools version a manifest's first line names, `// swift-tools-version:5.9`.
fn tools_version(manifest: &str) -> Option<(u32, u32)> {
    let (_, version) = manifest.split_once("swift-tools-version:")?;
    let mut numbers = version
        .trim_start()
        .split(|c: char| !c.is_ascii_digit())
        .map(str::parse);
    let major = numbers.next()?.ok()?;
    Some((major, numbers.next().and_then(Result::ok).unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tools_version_is_read_as_manifests_write_it() {
        for (line, version) in [
            ("// swift-tools-version:5.9\n", Some((5, 9))),
            ("// swift-tools-version: 6.1.2\n", Some((6, 1))),
            ("// swift-tools-version:6\nlet x = 7", Some((6, 0))),
            ("import PackageDescription\n", None),
        ] {
            assert_eq!(tools_version(line), version, "{line}");
        }
    }

    #[test]
    fn only_a_manifest_with_a_local_package_its_tools_can_read_is_added_to() {
        let manifest = |tools: &str, dependency: &str| {
            format!(
                "// swift-tools-version:{tools}\nlet package = Package(dependencies: [{dependency}])"
            )
        };
        let local = ".package(path: \"../Shared\")";
        let kept =
            |tools, dependency| with_local_packages(&manifest(tools, dependency), "/a \"b\"");
        assert_eq!(kept("5.5", local), None);
        assert_eq!(
            kept("6.1", ".package(url: \"https://a.b/c\", from: \"1.0.0\")"),
            None
        );
        let other = manifest("6.1", local).replace("let package", "let mine");
        assert_eq!(with_local_packages(&other, "/a"), None);
        let old = kept("5.6", local).unwrap_or_default();
        assert!(old.contains("\"/a \\\"b\\\"/\" + path"), "{old}");
        assert!(!old.contains("traits"), "{old}");
        let new = kept("6.1", local).unwrap_or_default();
        assert!(
            new.contains(".package(path: whole, traits: dependency.traits)"),
            "{new}"
        );
    }
}
