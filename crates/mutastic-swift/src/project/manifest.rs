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
    fs::read_dir(copy)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_manifest(path))
        .try_for_each(|path| {
            let manifest = fs::read_to_string(&path)?;
            match with_local_packages(&manifest, &from.to_string_lossy()) {
                Some(kept) => crate::project::copy::write(copy, &path, &kept),
                None => Ok(()),
            }
        })
}

/// Whether `path` is a manifest: `Package.swift`, or `Package@swift-6.0.swift`.
fn is_manifest(path: &Path) -> bool {
    path.file_name().is_some_and(|name| {
        let name = name.to_string_lossy();
        name.starts_with("Package") && name.ends_with(".swift")
    })
}

/// `manifest`, with its local packages outside the package named from `from`; none when it has no
/// dependency by path, or is for tools too old to say what its dependencies are.
fn with_local_packages(manifest: &str, from: &str) -> Option<String> {
    let tools = tools_version(manifest);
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

/// The tools version a manifest's first line names, `// swift-tools-version:5.9`; 0.0 for none,
/// older than any.
fn tools_version(manifest: &str) -> (u32, u32) {
    let version = manifest
        .split_once("swift-tools-version:")
        .map_or("", |(_, version)| version.trim_start());
    let mut numbers = version
        .split(|c: char| !c.is_ascii_digit())
        .map(|number| number.parse().unwrap_or(0));
    (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tools_version_is_read_as_manifests_write_it() {
        for (line, version) in [
            ("// swift-tools-version:5.9\n", (5, 9)),
            ("// swift-tools-version: 6.1.2\n", (6, 1)),
            ("// swift-tools-version:6\nlet x = 7", (6, 0)),
            ("import PackageDescription\n", (0, 0)),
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

    /// Each of the copy's manifests is added to, and nothing else in it; a package or a copy that
    /// isn't there, or a manifest that isn't text, is an error.
    #[test]
    fn every_manifest_of_the_copy_is_added_to_and_no_other_file() {
        let held = crate::scratch::Scratch::new("manifests").unwrap_or_else(|e| panic!("{e}"));
        let (package, copy) = (held.path().join("package"), held.path().join("copy"));
        let text = "// swift-tools-version:5.9\nlet package = Package(dependencies: \
                    [.package(path: \"../Kit\")])";
        let write = |name: &str, bytes: &[u8]| {
            fs::write(copy.join(name), bytes).unwrap_or_else(|e| panic!("{e}"));
        };
        assert!(keep_local_packages(&package, &copy).is_err());
        fs::create_dir(&package).unwrap_or_else(|e| panic!("{e}"));
        assert!(keep_local_packages(&package, &copy).is_err());
        fs::create_dir(&copy).unwrap_or_else(|e| panic!("{e}"));
        let manifests = ["Package.swift", "Package@swift-6.0.swift"];
        let others = ["Other.swift", "Package.json"];
        for name in manifests.iter().chain(&others) {
            write(name, text.as_bytes());
        }
        assert!(keep_local_packages(&package, &copy).is_ok());
        let kept = |name: &&str| {
            let now = fs::read_to_string(copy.join(name)).unwrap_or_else(|e| panic!("{e}"));
            now.contains(MARK)
        };
        assert!(manifests.iter().all(kept));
        assert!(!others.iter().any(kept));
        write("Package.swift", &[0xff]);
        assert!(keep_local_packages(&package, &copy).is_err());
    }
}
