//! The `private` and `fileprivate` XCTest classes of a package's tests, for the note a run ends
//! with. On Linux SwiftPM's test discovery skips such a class, as Swift's indexer marks a test only
//! where it and its class are at least `internal`, so `swift test` never runs its tests there, and
//! neither does mutastic. On macOS XCTest finds one by its runtime name, which mutastic reads
//! (`xcode::runtime_names`), unless two files of a module each declare a private class by the same
//! name: then which is which can't be told, and neither is run.
//!
//! The classes are read from the test targets' text: a class declared `private` or `fileprivate`,
//! or inside a type or extension that is, whose inheritance clause, on its declaration's line,
//! names a type ending in `TestCase`, as `XCTestCase` does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mutastic_core::project::Project;

use super::edition::Swift;

/// A private XCTest class: its Swift name, `ShopTests.Outer.Hidden`, and the file it's in, from
/// the package's top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivateClass {
    pub name: String,
    pub file: PathBuf,
}

/// The note a run of `project` ends with for its private XCTest classes, if it has any to say:
/// each one's line on Linux, and on macOS each name two files give such a class.
pub fn note(project: &Project<Swift>) -> Option<String> {
    if project.ext.xcode.is_some() {
        return None;
    }
    let classes = in_package(&project.workspace, &project.ext.tests);
    said(&classes, cfg!(target_os = "linux"))
}

/// The private XCTest classes of the test `targets` of the package at `workspace`.
fn in_package(workspace: &Path, targets: &[crate::project::package::Target]) -> Vec<PrivateClass> {
    let mut classes = Vec::new();
    for target in targets {
        for file in &target.sources {
            let Ok(bytes) = std::fs::read(workspace.join(file)) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            classes.extend(
                declared(&target.name, &text)
                    .into_iter()
                    .map(|name| PrivateClass {
                        name,
                        file: file.clone(),
                    }),
            );
        }
    }
    classes
}

/// What a run says of `classes`: on Linux, a line for each; elsewhere, a line for each name more
/// than one file gives a private class. `None` when there's nothing to say.
pub fn said(classes: &[PrivateClass], linux: bool) -> Option<String> {
    let lines: Vec<String> = if linux {
        classes
            .iter()
            .map(|class| {
                format!(
                    "note: swift test never runs {} on Linux: SwiftPM's test discovery skips a \
                     private XCTest class ({})",
                    class.name,
                    class.file.display()
                )
            })
            .collect()
    } else {
        let mut files: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for class in classes {
            files
                .entry(&class.name)
                .or_default()
                .push(class.file.display().to_string());
        }
        files
            .into_iter()
            .filter(|(_, files)| files.len() > 1)
            .map(|(name, files)| {
                format!(
                    "note: mutastic runs no test of {name}: {} files declare a private XCTest \
                     class by that name, and a run can't tell them apart ({})",
                    files.len(),
                    files.join(", ")
                )
            })
            .collect()
    };
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// A type or extension a file declares, open from its `{` to its `}`: its Swift name, and
/// whether it, or one it's in, is private.
struct Open {
    name: String,
    private: bool,
}

/// A declaration whose `{` hasn't been read yet, and whether it's a private XCTest class.
struct Pending {
    open: Open,
    test_class: bool,
}

/// The Swift names, `Module.Outer.Hidden`, of the private XCTest classes `text` declares in the
/// module `module`.
pub fn declared(module: &str, text: &str) -> Vec<String> {
    let mut stack: Vec<Option<Open>> = Vec::new();
    let mut pending: Option<Pending> = None;
    let mut found = Vec::new();
    for line in text.lines() {
        let code = line.split("//").next().unwrap_or(line);
        if let Some(declaration) = declaration(code) {
            let parent = stack.iter().rev().flatten().next();
            let name = match (declaration.extension, parent) {
                (false, Some(parent)) => format!("{}.{}", parent.name, declaration.name),
                _ => format!("{module}.{}", declaration.name),
            };
            let private = declaration.private || parent.is_some_and(|parent| parent.private);
            pending = Some(Pending {
                test_class: private && declaration.test_class,
                open: Open { name, private },
            });
        }
        for brace in code.chars().filter(|c| *c == '{' || *c == '}') {
            if brace == '}' {
                stack.pop();
                continue;
            }
            let opened = pending.take();
            found.extend(
                opened
                    .as_ref()
                    .filter(|pending| pending.test_class)
                    .map(|pending| pending.open.name.clone()),
            );
            stack.push(opened.map(|pending| pending.open));
        }
    }
    found
}

/// A type or extension declared on a line: its name as written, whether it's private, whether
/// it's a class inheriting a `…TestCase` there, and whether it's an extension.
struct Declared<'a> {
    name: &'a str,
    private: bool,
    test_class: bool,
    extension: bool,
}

/// The type or extension `code`, a line, declares, if it declares one.
fn declaration(code: &str) -> Option<Declared<'_>> {
    let words: Vec<&str> = code
        .split(|c: char| c.is_whitespace() || c == '{')
        .filter(|word| !word.is_empty())
        .collect();
    let at = words.iter().position(|word| {
        ["class", "struct", "enum", "actor", "extension", "protocol"].contains(word)
    })?;
    let before = &words[..at];
    let modifiers = [
        "private",
        "fileprivate",
        "public",
        "internal",
        "open",
        "final",
        "package",
        "indirect",
    ];
    if !before
        .iter()
        .all(|word| modifiers.contains(word) || word.starts_with('@'))
    {
        return None;
    }
    let named = words.get(at + 1)?;
    let name = named.split([':', '<', '(']).next().filter(|name| {
        name.chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
    })?;
    if ["func", "var", "let", "subscript", "init"].contains(&name) {
        return None;
    }
    let rest = words[at + 1..].join(" ");
    let inherits = rest.get(name.len()..).unwrap_or_default();
    let test_class = words[at] == "class"
        && inherits.trim_start().starts_with(':')
        && inherits
            .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
            .any(|word| word.ends_with("TestCase"));
    Some(Declared {
        name,
        private: before.contains(&"private") || before.contains(&"fileprivate"),
        test_class,
        extension: words[at] == "extension",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r"
import XCTest

final class Visible: XCTestCase {
  func testVisible() {}
}

private final class Hidden: XCTestCase {
  func testHidden() { let s = Holder() }
}

fileprivate final class FileHidden: XCTestCase { func testFileHidden() {} }

final class Outer: XCTestCase {
  private final class Inner: XCTestCase {
    func testPrivateInner() {}
  }
  final class Open: XCTestCase {}
  class func make() -> Outer { Outer() }
}

private extension Outer {
  final class InPrivateExtension: PropertyTestCase {}
}

private struct Holder {}
private final class Helper {}
// private final class Commented: XCTestCase {}
";

    #[test]
    fn a_files_private_xctest_classes_are_named_with_the_types_they_are_in() {
        assert_eq!(
            declared("ShopTests", SOURCE),
            [
                "ShopTests.Hidden",
                "ShopTests.FileHidden",
                "ShopTests.Outer.Inner",
                "ShopTests.Outer.InPrivateExtension",
            ]
        );
    }

    fn class(name: &str, file: &str) -> PrivateClass {
        PrivateClass {
            name: name.to_owned(),
            file: PathBuf::from(file),
        }
    }

    #[test]
    fn linux_names_each_private_class_and_macos_each_name_two_files_share() {
        let classes = [
            class("ShopTests.Hidden", "Tests/ShopTests/A.swift"),
            class("ShopTests.Hidden", "Tests/ShopTests/B.swift"),
            class("ShopTests.Alone", "Tests/ShopTests/A.swift"),
        ];
        assert_eq!(
            said(&classes[2..], true).as_deref(),
            Some(
                "note: swift test never runs ShopTests.Alone on Linux: SwiftPM's test discovery \
                 skips a private XCTest class (Tests/ShopTests/A.swift)"
            )
        );
        assert_eq!(
            said(&classes, true).map(|said| said.lines().count()),
            Some(3)
        );
        assert_eq!(
            said(&classes, false).as_deref(),
            Some(
                "note: mutastic runs no test of ShopTests.Hidden: 2 files declare a private \
                 XCTest class by that name, and a run can't tell them apart \
                 (Tests/ShopTests/A.swift, Tests/ShopTests/B.swift)"
            )
        );
        assert_eq!(said(&classes[2..], false), None);
        assert_eq!(said(&[], true), None);
    }
}
