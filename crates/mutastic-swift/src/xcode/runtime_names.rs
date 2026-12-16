//! The names XCTest on macOS knows its test classes by. It finds a class, and prints it, by its
//! Objective-C runtime name: `OutcomesTests.Outer` for a class at a module's top level, but
//! `_TtCC13OutcomesTests5Outer5Inner` for one declared inside another type, and `RenamedInner`
//! for one named with `@objc(RenamedInner)`. `swiftpm-xctest-helper`'s listing names each by its
//! Swift name, `OutcomesTests.Outer.Inner`, which `xcrun xctest -XCTest` doesn't find: selected
//! by it, the class's tests never ran, and every mutant they reach read as one no test reaches.
//!
//! A `private` or `fileprivate` class is listed with the address of the context it's private to,
//! `OutcomesTests.(unknown context at $10119b70c).Hidden`, which moves from run to run, and known
//! to XCTest by a runtime name with its file's discriminator, `_TtC13OutcomesTestsP33_…6Hidden`,
//! which doesn't. It's shown as `OutcomesTests.Hidden` and run by that runtime name, unless two
//! files of a module each have a private class by that name: then which is which can't be told,
//! and neither is run.
//!
//! The runtime names are the binary's own: a class's Objective-C symbol, `_OBJC_CLASS_$_<name>`,
//! is at the address of its Swift type metadata, `$s…CN`, whose demangled form is its Swift name.
//! `xcrun nm` lists both, and `xcrun swift-demangle` reads the second.

use std::collections::{HashMap, HashSet};
use std::io::{self, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};

/// What an Objective-C class symbol starts with, before the class's runtime name.
const CLASS_SYMBOL: &str = "_OBJC_CLASS_$_";

/// What `swift-demangle` writes before a type metadata symbol's type.
const METADATA_FOR: &str = "type metadata for ";

/// What a listing writes before the address of the context a private class is private to.
const UNKNOWN_CONTEXT: &str = "(unknown context at $";

/// Each XCTest class whose runtime name isn't the Swift name the listing gives it: Swift name to
/// runtime name. A class at a module's top level, which XCTest knows by its Swift name, isn't in
/// it. A private class is in `by_private_name`, by its Swift name without the context it's
/// private to, unless another class has that name too: then it's in `ambiguous`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RuntimeNames {
    by_swift_name: HashMap<String, String>,
    by_private_name: HashMap<String, String>,
    ambiguous: HashSet<String>,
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
        let runtime = if class.contains(UNKNOWN_CONTEXT) {
            self.by_private_name.get(&shown(class))?
        } else {
            self.by_swift_name.get(class)?
        };
        Some(format!("{runtime}/{method}"))
    }

    /// Whether `test`, as listed, is one no name selects: in a private class whose runtime name
    /// wasn't read, or one that shares its Swift name with another private class of its module.
    pub fn unselectable(&self, test: &str) -> bool {
        test.contains(UNKNOWN_CONTEXT) && self.selector(test).is_none()
    }

    /// The private classes that share their Swift name with another of their module's, by that
    /// name, `OutcomesTests.Hidden`, in order.
    pub fn ambiguous(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.ambiguous.iter().map(String::as_str).collect();
        names.sort_unstable();
        names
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
    let read: Vec<(&Class, &str)> = classes
        .iter()
        .zip(demangled.lines())
        .filter_map(|(class, line)| Some((class, line.trim().strip_prefix(METADATA_FOR)?)))
        .collect();
    let public: HashSet<&str> = read
        .iter()
        .filter(|(_, name)| !name.contains('('))
        .map(|(_, name)| *name)
        .collect();
    let mut names = RuntimeNames::default();
    for (class, demangled) in read {
        if !demangled.contains('(') {
            if printed(&class.runtime) != demangled {
                names
                    .by_swift_name
                    .insert(demangled.to_owned(), class.runtime.clone());
            }
            continue;
        }
        let swift_name = without_discriminators(demangled);
        if names.ambiguous.contains(&swift_name) {
            continue;
        }
        if public.contains(swift_name.as_str())
            || names.by_private_name.remove(&swift_name).is_some()
        {
            names.ambiguous.insert(swift_name);
            continue;
        }
        names
            .by_private_name
            .insert(swift_name, class.runtime.clone());
    }
    names
}

/// A test as it's shown: as listed, but a private class's name without the context it's private
/// to, whose address moves from run to run. `M.(unknown context at $10119b70c).Hidden/testA` is
/// shown as `M.Hidden/testA`.
pub fn shown(test: &str) -> String {
    let mut shown = String::with_capacity(test.len());
    let mut rest = test;
    while let Some(at) = rest.find(UNKNOWN_CONTEXT) {
        shown.push_str(&rest[..at]);
        let after = &rest[at + UNKNOWN_CONTEXT.len()..];
        match after.find(").") {
            Some(end) => rest = &after[end + 2..],
            None => {
                rest = &rest[at..];
                break;
            }
        }
    }
    shown.push_str(rest);
    shown
}

/// A demangled type's name without the discriminators of the private types in it:
/// `M.Outer.(Inner in _A844C314)` is `M.Outer.Inner`.
fn without_discriminators(demangled: &str) -> String {
    let mut name = String::with_capacity(demangled.len());
    let mut rest = demangled;
    while let Some(open) = rest.find('(') {
        name.push_str(&rest[..open]);
        let inside = &rest[open + 1..];
        let Some((private, after)) = inside
            .split_once(')')
            .and_then(|(within, after)| Some((within.split_once(" in _")?.0, after)))
        else {
            rest = &rest[open..];
            break;
        };
        name.push_str(private);
        rest = after;
    }
    name.push_str(rest);
    name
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

    /// A private class is listed with the address of the context it's private to, which moves
    /// from run to run: it's shown without it, and selected by its runtime name, which is the
    /// same from run to run.
    #[test]
    fn a_private_class_is_shown_by_a_stable_name_and_selected_by_its_runtime_name() {
        let class = |metadata: &str, runtime: &str| Class {
            metadata: metadata.to_owned(),
            runtime: runtime.to_owned(),
        };
        let names = named(
            &[
                class("$s1M6Hidden33_A844LLCN", "_TtC1MP33_A8446Hidden"),
                class(
                    "$s1M5OuterC5Inner33_A844LLCN",
                    "_TtCC1M5OuterP33_A8445Inner",
                ),
                class("$s1M4Same33_A844LLCN", "_TtC1MP33_A8444Same"),
                class("$s1M4Same33_B911LLCN", "_TtC1MP33_B9114Same"),
                class("$s1M4BothCN", "_TtC1M4Both"),
                class("$s1M4Both33_A844LLCN", "_TtC1MP33_A8444Both"),
            ],
            "type metadata for M.(Hidden in _A844)\n\
             type metadata for M.Outer.(Inner in _A844)\n\
             type metadata for M.(Same in _A844)\n\
             type metadata for M.(Same in _B911)\n\
             type metadata for M.Both\n\
             type metadata for M.(Both in _A844)\n",
        );
        let hidden = "M.(unknown context at $10119b70c).Hidden/testA";
        assert_eq!(shown(hidden), "M.Hidden/testA");
        assert_eq!(
            names.selector(hidden).as_deref(),
            Some("_TtC1MP33_A8446Hidden/testA")
        );
        assert!(!names.unselectable(hidden));
        let inner = "M.Outer.(unknown context at $10119b7a8).Inner/testB";
        assert_eq!(shown(inner), "M.Outer.Inner/testB");
        assert_eq!(
            names.selector(inner).as_deref(),
            Some("_TtCC1M5OuterP33_A8445Inner/testB")
        );
        let same = "M.(unknown context at $1011).Same/testC";
        assert_eq!(names.selector(same), None);
        assert!(names.unselectable(same));
        assert_eq!(names.ambiguous(), ["M.Both", "M.Same"]);
        assert_eq!(names.selector("M.Both/testE"), None);
        assert!(names.unselectable("M.(unknown context at $1).Both/testE"));
        assert!(!names.unselectable("M.Visible/testD"));
        assert_eq!(shown("M.Visible/testD"), "M.Visible/testD");
        assert_eq!(
            shown("M.(unknown context at $1"),
            "M.(unknown context at $1"
        );
        assert_eq!(without_discriminators("M.(odd)"), "M.(odd)");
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
