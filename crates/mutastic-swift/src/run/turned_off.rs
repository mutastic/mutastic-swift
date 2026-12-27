//! The tests a SwiftPM package's own code turns off: `.disabled(…)` on a `@Test` or its `@Suite`,
//! and an XCTest method that skips itself. `swift test list` lists those as any other, with no
//! word that they don't run, so the gate would pass a task that turned a test off.

use std::collections::BTreeSet;
use std::path::Path;

/// The functions and suites turned off, by name. Two suites' tests of one name count as one here:
/// the gate compares how many are off now with how many were, so it still sees one more.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TurnedOff {
    tests: BTreeSet<String>,
    suites: BTreeSet<String>,
}

impl TurnedOff {
    /// Those in the Swift files under `dir`, a package's `Tests`.
    pub fn under(dir: &Path) -> TurnedOff {
        let mut off = TurnedOff::default();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(path) = stack.pop() {
            if path.is_dir() {
                let entries = std::fs::read_dir(&path).into_iter().flatten().flatten();
                stack.extend(entries.map(|entry| entry.path()));
            } else if path
                .extension()
                .is_some_and(|extension| extension == "swift")
            {
                off.read(&std::fs::read_to_string(&path).unwrap_or_default());
            }
        }
        off
    }

    fn read(&mut self, source: &str) {
        for (at, _) in source.match_indices("func ") {
            let (before, declared) = source.split_at(at);
            let name = name_at(&declared["func ".len()..]);
            let skips = name.starts_with("test") && body(source, at).contains("XCTSkip");
            if skips || disabled(before, "@Test", "func ") {
                self.tests.insert(name.to_owned());
            }
        }
        for kind in ["struct ", "class ", "actor ", "enum ", "extension "] {
            let named = source
                .match_indices(kind)
                .map(|(at, _)| source.split_at(at))
                .filter(|(before, _)| disabled(before, "@Suite", kind))
                .map(|(_, declared)| name_at(&declared[kind.len()..]).to_owned());
            self.suites.extend(named);
        }
    }

    /// Whether the test a run names `display` is off: `ShopTests.Prices/adds(price:)`.
    pub fn has(&self, display: &str) -> bool {
        let path = display.split('(').next().unwrap_or(display);
        let mut names = path.rsplit(['.', '/']);
        names.next().is_some_and(|test| self.tests.contains(test))
            || names.any(|suite| self.suites.contains(suite))
    }
}

/// Whether the declaration after `before` carries `attribute` with a `.disabled(…)` in it: the
/// last one there, unless another declaration of the same `kind` took it.
fn disabled(before: &str, attribute: &str, kind: &str) -> bool {
    before
        .rfind(attribute)
        .map(|at| &before[at..])
        .is_some_and(|between| !between.contains(kind) && between.contains(".disabled("))
}

/// The body of the function at `at`: from its first `{` to the bracket that closes it.
pub(crate) fn body(source: &str, at: usize) -> &str {
    let Some(open) = source[at..].find('{').map(|open| at + open) else {
        return "";
    };
    let mut depth = 0usize;
    for (index, character) in source[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &source[open..=open + index];
                }
            }
            _ => {}
        }
    }
    &source[open..]
}

fn name_at(text: &str) -> &str {
    let end = text
        .find(|character: char| !(character.is_alphanumeric() || character == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(source: &str) -> TurnedOff {
        let mut off = TurnedOff::default();
        off.read(source);
        off
    }

    #[test]
    fn a_disabled_test_is_off_and_its_neighbours_arent() {
        let off = read(
            "@Test func adds() { #expect(1 + 1 == 2) }\n\
             @Test(.disabled(\"slow\"), arguments: [1, 2])\nfunc takesAway(price: Int) {}\n\
             @Test func divides() {}\n",
        );
        assert!(off.has("ShopTests.Prices/takesAway(price:)"));
        assert!(!off.has("ShopTests.Prices/adds()"));
        assert!(!off.has("ShopTests.divides()"));
    }

    #[test]
    fn every_test_of_a_disabled_suite_is_off() {
        let off = read(
            "@Suite(.disabled()) struct Prices { @Test func adds() {} }\n\
             @Suite struct Orders { @Test func adds() {} }\n",
        );
        assert!(off.has("ShopTests.Prices/adds()"));
        assert!(!off.has("ShopTests.Orders/adds()"));
    }

    #[test]
    fn an_xctest_method_that_skips_is_off() {
        let off = read(
            "class PricesCase: XCTestCase {\n\
             func testAdds() throws { throw XCTSkip(\"slow\") }\n\
             func testTakesAway() throws { XCTAssertEqual(2 - 1, 1) }\n}\n",
        );
        assert!(off.has("ShopTests.PricesCase/testAdds"));
        assert!(!off.has("ShopTests.PricesCase/testTakesAway"));
    }

    #[test]
    fn only_a_methods_own_skip_turns_it_off() {
        let off = read(
            "class PricesCase: XCTestCase {\n\
             func testAdds() throws { if ready { add() } }\n\
             func testSlow() throws { if ready { add() }; throw XCTSkip(\"slow\") }\n}\n",
        );
        assert!(!off.has("ShopTests.PricesCase/testAdds"));
        assert!(off.has("ShopTests.PricesCase/testSlow"));
    }

    #[test]
    fn a_name_runs_past_its_underscores() {
        let off = read("@Test(.disabled()) func adds_twice() {}\n@Test func adds() {}\n");
        assert!(off.has("ShopTests.adds_twice()"));
        assert!(!off.has("ShopTests.adds()"));
    }

    #[test]
    fn a_body_runs_to_the_bracket_that_closes_it() {
        assert_eq!(
            body("func a() { if b { c() } } func d() {}", 0),
            "{ if b { c() } }"
        );
        assert_eq!(body("func a() { if b { c() }", 0), "{ if b { c() }");
        assert_eq!(body("func a()", 0), "");
    }

    #[test]
    fn the_files_of_every_folder_are_read() {
        let dir = std::env::temp_dir().join(format!("mutastic-off-{}", std::process::id()));
        let deep = dir.join("ShopTests/Money");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(
            deep.join("Prices.swift"),
            "@Test(.disabled()) func adds() {}",
        )
        .unwrap();
        std::fs::write(
            deep.join("Notes.md"),
            "@Test(.disabled()) func divides() {}",
        )
        .unwrap();

        let off = TurnedOff::under(&dir);

        std::fs::remove_dir_all(&dir).unwrap();
        assert!(off.has("ShopTests.adds()"));
        assert!(!off.has("ShopTests.divides()"));
    }
}
