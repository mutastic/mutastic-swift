//! The names XCTest on macOS knows its test classes by. It finds a class, and prints it, by its
//! Objective-C runtime name: `OutcomesTests.Outer` for a class at a module's top level, but
//! `_TtCC13OutcomesTests5Outer5Inner` for one declared inside another type, and `RenamedInner`
//! for one named with `@objc(RenamedInner)`. `swiftpm-xctest-helper`'s listing names each by its
//! Swift name, `OutcomesTests.Outer.Inner`, which `xcrun xctest -XCTest` doesn't find: selected
//! by it, the class's tests never ran, and every mutant they reach read as one no test reaches.
//!
//! The runtime names are the binary's own: a class's Objective-C symbol, `_OBJC_CLASS_$_<name>`,
//! is at the address of its Swift type metadata, `$s…CN`, whose demangled form is its Swift name.
//! `xcrun nm` lists both, and `xcrun swift-demangle` reads the second.

use std::collections::HashMap;
use std::io::{self, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};

/// What an Objective-C class symbol starts with, before the class's runtime name.
const CLASS_SYMBOL: &str = "_OBJC_CLASS_$_";

/// What `swift-demangle` writes before a type metadata symbol's type.
const METADATA_FOR: &str = "type metadata for ";

/// Each XCTest class whose runtime name isn't the Swift name the listing gives it: Swift name to
/// runtime name. A class at a module's top level, which XCTest knows by its Swift name, isn't in
/// it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RuntimeNames {
    by_swift_name: HashMap<String, String>,
}

/// A class the binary defines: its Swift type metadata symbol, `$s13OutcomesTests5OuterC5InnerCN`,
/// and its runtime name, `_TtCC13OutcomesTests5Outer5Inner`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Class {
    pub metadata: String,
    pub runtime: String,
}

impl RuntimeNames {
    /// The runtime names of the classes in the test binary `executable`, read with `xcrun nm` and
    /// `xcrun swift-demangle`.
    pub fn read(executable: &Path) -> io::Result<Self> {
        let symbols = Command::new("xcrun")
            .arg("nm")
            .arg(executable)
            .stderr(Stdio::null())
            .output()?;
        if !symbols.status.success() {
            return Err(io::Error::other(format!(
                "xcrun nm {} failed",
                executable.display()
            )));
        }
        let classes = classes(&String::from_utf8_lossy(&symbols.stdout));
        if classes.is_empty() {
            return Ok(Self::default());
        }
        let demangled = demangle(&classes)?;
        Ok(named(&classes, &demangled))
    }

    /// The name XCTest selects `test`, `Module.Outer.Inner/testName`, by, where it isn't the name
    /// given: `_TtCC6Module5Outer5Inner/testName`.
    pub fn selector(&self, test: &str) -> Option<String> {
        let (class, method) = test.rsplit_once('/')?;
        let runtime = self.by_swift_name.get(class)?;
        Some(format!("{runtime}/{method}"))
    }
}

/// `swift-demangle --compact`'s line for each class's metadata symbol, in the same order.
fn demangle(classes: &[Class]) -> io::Result<String> {
    let mut child = Command::new("xcrun")
        .args(["swift-demangle", "--compact"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let input: String = classes
        .iter()
        .map(|class| format!("{}\n", class.metadata))
        .collect();
    // Written on a thread of its own, so a full pipe the other way never holds it up.
    let writer = child.stdin.take().map(|mut stdin| {
        std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        })
    });
    let output = child.wait_with_output()?;
    if let Some(writer) = writer {
        let _ = writer.join();
    }
    if !output.status.success() {
        return Err(io::Error::other("xcrun swift-demangle failed"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Each class `nm` lists: an Objective-C class symbol and the Swift type metadata symbol at the
/// same address, each without the leading `_` Mach-O gives a symbol.
pub fn classes(nm: &str) -> Vec<Class> {
    let mut runtime_at: HashMap<&str, &str> = HashMap::new();
    let mut metadata_at: Vec<(&str, &str)> = Vec::new();
    for line in nm.lines() {
        let mut fields = line.splitn(3, ' ');
        let (Some(address), Some(kind), Some(symbol)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if kind == "U" || address.trim().is_empty() {
            continue;
        }
        if let Some(runtime) = symbol.strip_prefix(CLASS_SYMBOL) {
            runtime_at.insert(address, runtime);
        } else if let Some(metadata) = symbol.strip_prefix("_$s")
            && metadata.ends_with("CN")
        {
            metadata_at.push((address, &symbol[1..]));
        }
    }
    metadata_at
        .into_iter()
        .filter_map(|(address, metadata)| {
            Some(Class {
                metadata: metadata.to_owned(),
                runtime: (*runtime_at.get(address)?).to_owned(),
            })
        })
        .collect()
}

/// The names from `classes` and `demangled`, `swift-demangle`'s line for each class's metadata
/// symbol, in the same order: `type metadata for OutcomesTests.Outer.Inner`. A class XCTest knows
/// by its Swift name is left out.
pub fn named(classes: &[Class], demangled: &str) -> RuntimeNames {
    let by_swift_name = classes
        .iter()
        .zip(demangled.lines())
        .filter_map(|(class, line)| {
            let swift_name = line.trim().strip_prefix(METADATA_FOR)?;
            (printed(&class.runtime) != swift_name)
                .then(|| (swift_name.to_owned(), class.runtime.clone()))
        })
        .collect();
    RuntimeNames { by_swift_name }
}

/// The name XCTest prints a class by: `Module.Class` for a class at a module's top level,
/// `_TtC6Module5Class`, as the Swift runtime gives it to Objective-C; else its runtime name. A
/// name's lengths are its UTF-8 bytes.
fn printed(runtime: &str) -> String {
    let top_level = runtime.strip_prefix("_TtC").and_then(|rest| {
        let (module, rest) = identifier(rest)?;
        let (class, rest) = identifier(rest)?;
        rest.is_empty().then(|| format!("{module}.{class}"))
    });
    top_level.unwrap_or_else(|| runtime.to_owned())
}

/// A length-prefixed identifier at the start of `text`, `5Outer…`, and what follows it.
fn identifier(text: &str) -> Option<(&str, &str)> {
    let digits = text.find(|c: char| !c.is_ascii_digit())?;
    let length: usize = text[..digits].parse().ok()?;
    let rest = &text[digits..];
    let name = rest.get(..length).filter(|name| !name.is_empty())?;
    Some((name, &rest[length..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_top_level_class_is_printed_by_its_swift_name() {
        assert_eq!(printed("_TtC13OutcomesTests5Outer"), "OutcomesTests.Outer");
        assert_eq!(printed("_TtC13OutcomesTests5Café"), "OutcomesTests.Café");
        assert_eq!(
            printed("_TtCC13OutcomesTests5Outer5Inner"),
            "_TtCC13OutcomesTests5Outer5Inner"
        );
        assert_eq!(printed("RenamedInner"), "RenamedInner");
        assert_eq!(printed("_TtC3Mod9Short"), "_TtC3Mod9Short");
    }

    #[test]
    fn a_class_symbol_is_paired_with_the_metadata_at_its_address() {
        let nm = "000000000001c6b8 S _$s13OutcomesTests5OuterC5InnerCN\n\
                  000000000001c6b8 S _OBJC_CLASS_$__TtCC13OutcomesTests5Outer5Inner\n\
                  0000000000000000 U _OBJC_CLASS_$_XCTestCase\n\
                  000000000001c608 S _$s13OutcomesTests5OuterCMn\n";
        assert_eq!(
            classes(nm),
            [Class {
                metadata: "$s13OutcomesTests5OuterC5InnerCN".to_owned(),
                runtime: "_TtCC13OutcomesTests5Outer5Inner".to_owned(),
            }]
        );
    }

    #[test]
    fn a_test_is_selected_by_its_class_runtime_name() {
        let names = named(
            &[
                Class {
                    metadata: "$s1M5OuterCN".to_owned(),
                    runtime: "_TtC1M5Outer".to_owned(),
                },
                Class {
                    metadata: "$s1M5OuterC5InnerCN".to_owned(),
                    runtime: "_TtCC1M5Outer5Inner".to_owned(),
                },
            ],
            "type metadata for M.Outer\ntype metadata for M.Outer.Inner\n",
        );
        assert_eq!(names.selector("M.Outer/testA"), None);
        assert_eq!(
            names.selector("M.Outer.Inner/testB").as_deref(),
            Some("_TtCC1M5Outer5Inner/testB")
        );
    }
}
