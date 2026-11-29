//! A configuration settings file, `.xcconfig`, which a project's or a target's configuration may
//! build on: `KEY = value` lines, `#include`s of others, and `$(inherited)` for what the setting
//! held before. A setting for some SDKs or architectures only, `KEY[sdk=iphoneos*] = value`, isn't
//! one every build has, so it's passed over.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How deep `#include`s may go: a file that includes itself stops here.
const DEPTH: usize = 16;

/// The settings the file at `path` sets, on top of `settings`, its includes read with `read`.
pub fn apply(
    path: &Path,
    read: &dyn Fn(&Path) -> Option<String>,
    settings: &mut BTreeMap<String, String>,
) {
    apply_at(path, read, settings, 0);
}

fn apply_at(
    path: &Path,
    read: &dyn Fn(&Path) -> Option<String>,
    settings: &mut BTreeMap<String, String>,
    depth: usize,
) {
    if depth > DEPTH {
        return;
    }
    let Some(text) = read(path) else {
        return;
    };
    let directory = path.parent().unwrap_or(Path::new(""));
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or_default().trim();
        if let Some(included) = include(line) {
            apply_at(&directory.join(included), read, settings, depth + 1);
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() || key.contains('[') {
            continue;
        }
        let value = value.trim().trim_end_matches(';').trim();
        let set = inherited(value, settings.get(key).map(String::as_str));
        settings.insert(key.to_owned(), set);
    }
}

/// The file an `#include "a.xcconfig"` or `#include? "a.xcconfig"` line names.
fn include(line: &str) -> Option<PathBuf> {
    let rest = line
        .strip_prefix("#include?")
        .or_else(|| line.strip_prefix("#include"))?
        .trim();
    let name = rest.strip_prefix('"')?.strip_suffix('"')?;
    Some(PathBuf::from(name))
}

/// `value` with `$(inherited)` and `${inherited}` read as what the setting held before.
pub fn inherited(value: &str, before: Option<&str>) -> String {
    let before = before.unwrap_or_default();
    let set = value
        .replace("$(inherited)", before)
        .replace("${inherited}", before);
    set.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_includes_inherited_and_passes_over_conditions() {
        let files: BTreeMap<&str, &str> = [
            (
                "x/target.xcconfig",
                "#include \"./common/base.xcconfig\"\n#include? \"missing.xcconfig\"\n\
                 SUPPORTED_PLATFORMS = $(inherited) macosx // and the Mac\n\
                 SWIFT_VERSION[sdk=iphoneos*] = 6.0\nIPHONEOS_DEPLOYMENT_TARGET = 18.0;\n",
            ),
            (
                "x/common/base.xcconfig",
                "SUPPORTED_PLATFORMS = iphoneos iphonesimulator\nSWIFT_VERSION = 5.0\n\
                 #include \"base.xcconfig\"\n",
            ),
        ]
        .into_iter()
        .collect();
        let read = |path: &Path| {
            let key = path.to_string_lossy().replace("/./", "/");
            files.get(key.as_str()).map(|text| (*text).to_owned())
        };
        let mut settings = BTreeMap::new();
        apply(Path::new("x/target.xcconfig"), &read, &mut settings);
        assert_eq!(
            settings.get("SUPPORTED_PLATFORMS").map(String::as_str),
            Some("iphoneos iphonesimulator macosx")
        );
        assert_eq!(
            settings.get("SWIFT_VERSION").map(String::as_str),
            Some("5.0")
        );
        assert_eq!(
            settings
                .get("IPHONEOS_DEPLOYMENT_TARGET")
                .map(String::as_str),
            Some("18.0")
        );
    }
}
