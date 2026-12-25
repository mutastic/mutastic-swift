//! What the core's reports take from the Swift edition ([`Reporting`]): its docs, its arid rules,
//! where a card's statement starts and ends, and what it knows of its operators. The words are
//! every edition's, the core's; Swift has no idioms of its own yet, and suggests no test yet.

mod places;

use crate::build::call;

use std::collections::BTreeMap;
use std::ops::Range;

use mutastic_core::project::Project;
use mutastic_core::report::{AridRule, CallShape, Case, Named, Places, Reporting, SuggestedTest};
use mutastic_core::run::{MutantResult, Suggestion};
use mutastic_core::sites::{Function, Mutant};
use mutastic_core::words::{Advice, Idioms};
use serde_json::{Map, Value};

use crate::run::parts::{Swift, Toolchain};

/// One of the site finder's arid rules: what it makes and doesn't run, by the reason it gives.
#[derive(Debug)]
pub struct Arid {
    id: &'static str,
    reason: &'static str,
    description: &'static str,
}

/// The page with a section for each arid rule, shared by every edition.
const ARID_PAGE: &str = "https://docs.mutastic.io/reference/arid/";

/// The site finder's arid rules (`ARCHITECTURE.md`'s "What gets no sites"), by the parity
/// contract's ids, which `mutastic.yaml`'s `arid:` lists name.
static ARID: [Arid; 6] = [
    Arid {
        id: "mutastic:output",
        reason: "arid: only writes output",
        description: "A call that only writes output, and the code in its arguments: `print`, \
                      `dump`, `NSLog`, `os_log`, or a logger's log method.",
    },
    Arid {
        id: "mutastic:output",
        reason: "arid: only calls a function that only writes output",
        description: "A call of the project's own function whose body only writes output, \
                      `logSaved(id)` where `logSaved` only prints: it gives back nothing, can't \
                      throw, wait or be overridden, and every function by its name does only \
                      that, with values that have no side effect.",
    },
    Arid {
        id: "mutastic:output",
        reason: "arid: only feeds a function that only writes output",
        description: "The code in the arguments of a call of the project's own function that \
                      only writes output.",
    },
    Arid {
        id: "mutastic:messages",
        reason: "arid: only a failed check's message",
        description: "The message of `assert`, `precondition`, `assertionFailure`, \
                      `preconditionFailure` or `fatalError`, which only a failed check reads.",
    },
    Arid {
        id: "mutastic:c-results",
        reason: "arid: only checks a C call's result",
        description: "A `precondition`, an `assert` or a `guard` that fails, of a C call's \
                      result against a constant (`err == 0` after `pthread_mutex_init`), and \
                      the check itself: no test can make the C library fail.",
    },
    Arid {
        id: "mutastic:capacity",
        reason: "arid: only sizes a collection's first allocation",
        description: "The room a collection or a buffer starts with or makes, and the arithmetic \
                      that works it out: `reserveCapacity(_:)`'s argument, a `minimumCapacity:` \
                      or `Data(capacity:)`'s. Removing the call itself is counted.",
    },
];

impl AridRule for Arid {
    fn id(&self) -> &'static str {
        self.id
    }

    fn description(&self) -> &'static str {
        self.description
    }

    /// `https://docs.mutastic.io/reference/arid/#output`: the section of the page every edition
    /// shares, by the id after its namespace, as the other editions link to it.
    fn url(&self) -> String {
        let anchor = self.id.split_once(':').map_or(self.id, |(_, name)| name);
        format!("{ARID_PAGE}#{anchor}")
    }

    /// The `mutastic.yaml` text that runs this rule's mutants in the function at `path`, as
    /// every edition writes it and its config reads it: a `mutate:` rule naming the rule.
    fn bring_back(&self, path: &str) -> String {
        format!(
            "rules:\n  - mutate: {path}\n    arid: [{}]\n    reason: <why a test should check it>\n",
            self.id
        )
    }
}

/// Swift's words for its own shapes: none yet, so every card has every edition's.
#[derive(Debug)]
pub struct SwiftIdioms;

impl Idioms for SwiftIdioms {
    const WHOLE_NUMBER_SUFFIXES: &'static [&'static str] = &[];

    fn advise(_: &Mutant, _: &str, _: &BTreeMap<String, Vec<i128>>) -> Option<Advice> {
        None
    }

    fn near_unsafe(near: &str) -> String {
        near.to_owned()
    }
}

/// The operators whose mutant changes what the code decides or does when no test notices it,
/// ranked first, as every edition ranks them.
const DECIDING: &[&str] = &[
    "mutastic/boundary",
    "mutastic/remove-conditional",
    "mutastic/comparison",
    "mutastic/other-comparison",
    "mutastic/logical-connector",
    "mutastic/return-value",
    "mutastic/remove-negation",
    "swift/remove-guard",
];

/// The docs page an operator is on, by the Rust edition's pages, `operators/<page>/`, where
/// Swift has the operator; Swift's own are on the page of the shape they change: a `guard` is a
/// condition, `try?` made `nil` a return, and an optional chain made `nil` an optional.
fn operator_page(operator: &str) -> Option<&'static str> {
    Some(match operator {
        "mutastic/boundary"
        | "mutastic/comparison"
        | "mutastic/other-comparison"
        | "mutastic/remove-conditional"
        | "mutastic/logical-connector"
        | "swift/remove-guard" => "conditions",
        "mutastic/math"
        | "mutastic/other-arithmetic"
        | "mutastic/remove-negation"
        | "mutastic/bitwise" => "arithmetic",
        "mutastic/return-value" | "mutastic/unwrap-try" | "swift/try-nil" => "returns",
        "mutastic/remove-void-call"
        | "mutastic/remove-discarded-call"
        | "mutastic/remove-assignment"
        | "mutastic/remove-field-write" => "calls",
        "mutastic/boolean-constant" => "arguments",
        "library/swap-string"
        | "library/swap-math"
        | "library/swap-ends"
        | "library/swap-index-of" => "library",
        "stream/swap-match" | "stream/remove-stage" => "iterators",
        "optional/no-default" | "optional/always-default" | "swift/chain-nil" => "options",
        _ => return None,
    })
}

/// Each operator page's text, as the binary was built with it: `docs/operators/<page>.md`; none
/// for a page there isn't, which has no section to read.
fn page_text(page: &str) -> &'static str {
    match page {
        "arguments" => include_str!("../../../../docs/operators/arguments.md"),
        "arithmetic" => include_str!("../../../../docs/operators/arithmetic.md"),
        "calls" => include_str!("../../../../docs/operators/calls.md"),
        "conditions" => include_str!("../../../../docs/operators/conditions.md"),
        "iterators" => include_str!("../../../../docs/operators/iterators.md"),
        "library" => include_str!("../../../../docs/operators/library.md"),
        "options" => include_str!("../../../../docs/operators/options.md"),
        "returns" => include_str!("../../../../docs/operators/returns.md"),
        _ => "",
    }
}

impl Reporting for Swift {
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const DOCS: &'static str = "https://docs.mutastic.io/swift/";
    const SOURCE_EXTENSION: &'static str = "swift";
    /// What a mutant's id is made from, as `explain` says it: its file, as the id hashes the
    /// path from the package, not the package's name.
    const PACKAGE: &'static str = "file";
    const NO_TESTS: &'static str =
        "write a test with Swift Testing or XCTest that calls the code, in a test target";
    type Idioms = SwiftIdioms;
    type Arid = Arid;

    /// `https://docs.mutastic.io/swift/operators/conditions/#boundary`: the page each operator is
    /// on, as the other editions' docs have them; `None` for one the Swift edition doesn't have.
    fn operator_url(operator: &str) -> Option<String> {
        let page = operator_page(operator)?;
        let (_, name) = operator.split_once('/')?;
        Some(format!("{}operators/{page}/#{name}", Self::DOCS))
    }

    /// What the operator changes, as its section in the docs opens, as the Rust edition's say it;
    /// `None` for one the Swift edition doesn't have.
    fn explanation(operator: &str) -> Option<String> {
        let page = page_text(operator_page(operator)?);
        mutastic_core::report::operator_page::explanation(page, operator)
    }

    fn arid_rule(reason: &str) -> Option<&'static Arid> {
        ARID.iter().find(|rule| rule.reason == reason)
    }

    fn at_ceiling(_: Option<&str>) -> Option<&str> {
        None
    }

    fn build_args() -> String {
        String::new()
    }

    fn caught_case(_: &Project<Self>, _: &MutantResult) -> Option<Case> {
        None
    }

    /// A Swift string literal: `"big orders \u{202E}pay less"`, as decision 83 shows it.
    fn display_name_literal(name: &str) -> String {
        mutastic_core::report::string_literal(name, |code| format!("\\u{{{code:X}}}"))
    }

    fn property_tests(_: &Project<Self>) -> Option<Value> {
        None
    }

    fn test_places<'a>(project: &'a Project<Self>) -> Places<'a> {
        let places = places::Places::new(project);
        Box::new(move |id| places.place(id))
    }

    /// The whole lines the change is on: Swift's statements end at a line's end, as a rule, and the
    /// writer adds no line break.
    fn statement_extent(text: &str, range: &Range<usize>) -> Range<usize> {
        let start = text[..range.start.min(text.len())]
            .rfind('\n')
            .map_or(0, |at| at + 1);
        let end = text[range.end.min(text.len())..]
            .find('\n')
            .map_or(text.len(), |at| range.end + at);
        start..end
    }

    fn prior(operator: &str) -> u8 {
        if DECIDING.contains(&operator) { 2 } else { 1 }
    }

    fn is_main(function: &Function<Self>) -> bool {
        function.name == "main"
    }

    /// Its parameters a test passes and its body keeps, as the site finder reads them from its
    /// signature (decision 78): none for an initializer, an accessor or a closure, which have
    /// none, so their fixes say the comparison.
    fn inputs(function: &Function<Self>) -> Vec<String> {
        function
            .ext
            .signature
            .as_ref()
            .map(|signature| signature.inputs.clone())
            .unwrap_or_default()
    }

    fn crate_name(project: &Project<Self>) -> &str {
        &project.package
    }

    fn toolchain(run: &Toolchain) -> (&'static str, &str) {
        ("swift", &run.version)
    }

    fn run_fields(_: &Toolchain) -> Map<String, Value> {
        Map::new()
    }

    fn named(
        _: &Function<Self>,
        _: &[String],
        _: &str,
        _: &[i128],
        _: Option<&str>,
    ) -> Option<Named> {
        None
    }

    /// A Swift Testing test in the test target that tests the function's module: its call with
    /// the suggestion's values, and the result the code gives today. Its place says to add
    /// `import Testing` when the file has none, as an XCTest file doesn't.
    fn suggested_test(
        function: &Function<Self>,
        mutant: &Mutant,
        suggestion: &Suggestion,
        id: Option<&str>,
        _: Option<&Named>,
        _: &[String],
    ) -> Option<SuggestedTest> {
        let call = called(function)?;
        let place = function.ext.tests.as_ref()?;
        let edge = mutastic_core::suggest::edge::<crate::run::suggest::SwiftNumbers>(
            mutant.operator,
            &mutant.operands,
        );
        let name = call::free_name(
            &call::test_name(&call, &suggestion.values, edge.as_ref()),
            &place.text,
        );
        let text = call.with(&suggestion.values);
        let with = id.map_or("this mutant".to_owned(), str::to_owned);
        Some(SuggestedTest {
            place: place_of(place),
            module: place.module.clone(),
            name: name.clone(),
            lines: vec![
                format!(
                    "{} func {name}() {}{{",
                    call.marks(),
                    if call.prefix.contains("try") {
                        "throws "
                    } else {
                        ""
                    }
                ),
                format!(
                    "  {} // today {} · with {with} {}",
                    call::expectation(&text, &suggestion.today),
                    suggestion.today,
                    suggestion.mutated
                ),
                "}".to_owned(),
            ],
            call: text,
            today: suggestion.today.clone(),
            mutated: suggestion.mutated.clone(),
        })
    }

    /// `#expect(Pricing().discount(total: 100) == 10)`: a call that today gives the suggestion's
    /// result, for a function no test reaches.
    fn starting_point(function: &Function<Self>, suggestion: &Suggestion) -> Option<String> {
        let call = Self::starting_call(function, suggestion)?;
        Some(call::expectation(&call, &suggestion.today))
    }

    fn starting_call(function: &Function<Self>, suggestion: &Suggestion) -> Option<String> {
        Some(called(function)?.with(&suggestion.values))
    }

    fn call_shape(function: &Function<Self>) -> Option<CallShape> {
        let call = called(function)?;
        let (receiver, parameters) = call.names();
        let receiver = match &call.on {
            call::On::Value { type_name, .. } => Some((type_name.clone(), receiver)),
            _ => None,
        };
        Some(CallShape {
            parameters,
            receiver,
        })
    }
}

/// Where a suggested test goes, `Tests/PricingTests/PricingTests.swift`: and when the file
/// doesn't import Testing, as an XCTest file doesn't, that it needs to, as the Rust edition's
/// place says a `#[cfg(test)] mod tests` is to be added.
fn place_of(place: &crate::run::edition::TestPlace) -> String {
    let file = crate::run::shown_path(&place.file);
    if imports_testing(&place.text) {
        file
    } else {
        format!("{file}, adding import Testing")
    }
}

/// Whether a file imports Swift Testing: `import Testing`, or with an attribute before it,
/// `@preconcurrency import Testing`.
fn imports_testing(text: &str) -> bool {
    text.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .any(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            words
                .windows(2)
                .any(|pair| pair[0] == "import" && pair[1].trim_end_matches(';') == "Testing")
        })
}

/// How a test calls `function`, from its signature, when it can.
fn called(function: &Function<Swift>) -> Option<call::Call> {
    call::Call::of(function.ext.signature.as_ref()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A catching test's display name is named as a Swift string literal (decision 83).
    #[test]
    fn a_display_name_is_a_swift_string_literal() {
        assert_eq!(
            Swift::display_name_literal("big \"orders\" \u{202e}pay\n\\less"),
            r#""big \"orders\" \u{202E}pay\n\\less""#
        );
        assert_eq!(
            mutastic_core::report::said_display_name::<Swift>(Some("adds two")),
            r#" ("adds two")"#
        );
    }

    #[test]
    fn a_test_in_a_file_without_import_testing_says_to_add_it() {
        let place = |text: &str| crate::run::edition::TestPlace {
            module: "PricingTests".to_owned(),
            file: "Tests/PricingTests/PricingTests.swift".into(),
            text: text.to_owned(),
        };
        let swift_testing = place("import Pricing\nimport Testing\n");
        assert_eq!(
            place_of(&swift_testing),
            "Tests/PricingTests/PricingTests.swift"
        );
        let attributed = place("@preconcurrency import Testing;\n");
        assert_eq!(
            place_of(&attributed),
            "Tests/PricingTests/PricingTests.swift"
        );
        for xctest in [
            "import XCTest\n@testable import Pricing\n",
            "// import Testing\nimport XCTest\n",
            "import TestingSupport\n",
        ] {
            assert_eq!(
                place_of(&place(xctest)),
                "Tests/PricingTests/PricingTests.swift, adding import Testing",
                "{xctest}"
            );
        }
    }

    #[test]
    fn a_cards_statement_is_the_lines_its_change_is_on() {
        let text = "a\nif total >= 100 {\nb\n";
        let at = text.find(">=").unwrap_or_default();
        let extent = Swift::statement_extent(text, &(at..at + 2));
        assert_eq!(&text[extent], "if total >= 100 {");
    }

    #[test]
    fn each_arid_reason_names_its_rule() {
        let rule = Swift::arid_rule("arid: only writes output");
        assert_eq!(rule.map(AridRule::id), Some("mutastic:output"));
        let c_result = Swift::arid_rule("arid: only checks a C call's result");
        assert_eq!(c_result.map(AridRule::id), Some("mutastic:c-results"));
        for reason in [
            "arid: only calls a function that only writes output",
            "arid: only feeds a function that only writes output",
        ] {
            let rule = Swift::arid_rule(reason);
            assert_eq!(rule.map(AridRule::id), Some("mutastic:output"), "{reason}");
        }
        let capacity = Swift::arid_rule("arid: only sizes a collection's first allocation");
        assert_eq!(capacity.map(AridRule::id), Some("mutastic:capacity"));
        assert!(Swift::arid_rule("equivalent: same").is_none());
    }

    /// Every operator's card links to its page, `operators/<page>/#<name>`, as the Rust edition's
    /// do; a rules file's gets none.
    #[test]
    fn each_operator_links_to_its_page() {
        for operator in crate::run::edition::OPERATORS {
            let url = Swift::operator_url(operator);
            assert!(url.is_some(), "{operator} has no page");
        }
        assert_eq!(
            Swift::operator_url("mutastic/boundary").as_deref(),
            Some("https://docs.mutastic.io/swift/operators/conditions/#boundary")
        );
        assert_eq!(
            Swift::operator_url("swift/chain-nil").as_deref(),
            Some("https://docs.mutastic.io/swift/operators/options/#chain-nil")
        );
        assert_eq!(Swift::operator_url("rules/log-call"), None);
    }

    /// Every operator says what it changes, from its section in the docs, as SARIF's rules and
    /// `explain` give it; a rules file's has nothing there.
    #[test]
    fn each_operator_is_explained_as_its_section_opens() {
        for operator in crate::run::edition::OPERATORS {
            let explained = Swift::explanation(operator).unwrap_or_default();
            assert!(
                explained.ends_with('.') && explained.len() > 8,
                "{operator}: {explained:?}"
            );
        }
        assert_eq!(
            Swift::explanation("mutastic/boundary").as_deref(),
            Some(
                "`<` becomes `<=`, `>=` becomes `>`, and the other way round. It finds the \
                 off-by-one at the edge of a rule, free delivery from 50 say, which tests that \
                 only try values far from the edge never notice."
            )
        );
        assert_eq!(Swift::explanation("rules/log-call"), None);
    }
}
