//! `mutastic-swift run` end to end, on Linux and macOS, on a copy of the pricing sample: the site
//! finder built from `helper/` (CI keeps its build), every mutant written and settled, the baseline
//! run, then each mutant's tests. The sample's tests miss two of its mutants, at the edges.
#![cfg(any(target_os = "linux", target_os = "macos"))]

mod common;

use mutastic_swift::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn a_run_of_the_pricing_sample_names_the_mutants_its_tests_miss() {
    let sample_scratch = Scratch::new("run").unwrap_or_else(|error| panic!("{error}"));
    let sample = sample_scratch.path().join("run");
    let _ = std::fs::remove_dir_all(&sample);
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=concise"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    // The defaults, as every edition's: the comparison moved to its edge's partner is `stronger`'s.
    assert!(
        said.contains("Mutants  ✓ 10 caught · ✗ 1 missed (11)"),
        "{said}"
    );
    assert!(said.contains("Score  90.9%  [PASS]"), "{said}");
    assert!(
        said.contains("Pricing.swift:12 no test checks discount() at total == 100"),
        "{said}"
    );
    assert!(sample.join(".build/mutastic/mutation.json").is_file());
}

/// A package with strict memory safety and every warning an error builds the code mutastic writes
/// into its copy: the runtime in the library, and the probe that finds a suggested test's values
/// in the tests.
#[test]
fn a_strict_package_builds_what_mutastic_writes_into_it() {
    let held = Scratch::new("strict").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("strict");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/strict"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=agent"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    assert!(
        said.contains("inputs seen: 50, 200 (none is 100)"),
        "{said}"
    );
    assert!(
        said.contains("#expect(discount(100) == 10) // today 10 · with this mutant 0"),
        "{said}"
    );
}

/// A package that depends on ones beside it, `../Shared` and one its manifest works out the path
/// of, finds them from its copy, which is in another directory.
#[test]
fn a_package_beside_the_packages_it_needs_builds_in_its_copy() {
    let held = Scratch::new("local").unwrap_or_else(|error| panic!("{error}"));
    let fixture = repository().join("crates/mutastic-swift/tests/fixtures/local-packages");
    mutastic_swift::project::copy::copy_package(&fixture, held.path())
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=concise"])
        .arg(held.path().join("App"))
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    assert!(said.contains("Mutants  ✓ 5 caught (5)"), "{said}");
}

/// A target on the main actor by default, with a variadic parameter and one called `_`: the code
/// mutastic writes builds there, each function's mutants among it.
#[test]
fn a_target_on_the_main_actor_builds_what_mutastic_writes_into_it() {
    let held = Scratch::new("isolated").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("isolated");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/isolated"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=concise"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    assert!(
        said.contains("Mutants  ✓ 9 caught · ✗ 1 missed · 2 skipped (2 twin) (12)"),
        "{said}"
    );
}

/// A stored property's value, a global's and a default argument get mutants as a body does, and
/// each is built and switched at run time: every mutant of the values sample compiles, none is
/// withdrawn, and its tests catch them all, in each of the three places (mutastic#487). Before,
/// only `fee`'s body had mutants.
#[test]
fn values_outside_a_body_are_mutated_and_caught() {
    let held = Scratch::new("values").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("values");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/values"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--operators=all", "--format=concise"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    assert!(errors.contains("none withdrawn"), "{errors}");
    assert!(said.contains("Mutants  ✓ 36 caught (36)"), "{said}");
    let report = std::fs::read_to_string(sample.join(".build/mutastic/mutation.json"))
        .unwrap_or_else(|error| panic!("{error}"));
    let report: serde_json::Value =
        serde_json::from_str(&report).unwrap_or_else(|error| panic!("{error}"));
    let caught: std::collections::BTreeMap<String, usize> = report["files"]
        .as_object()
        .into_iter()
        .flat_map(|files| files.values())
        .filter_map(|file| file["mutants"].as_array())
        .flatten()
        .filter(|mutant| mutant["status"] == "Killed")
        .filter_map(|mutant| mutant["location"]["start"]["line"].as_u64())
        .fold(Default::default(), |mut lines, line| {
            *lines.entry(place(line)).or_default() += 1;
            lines
        });
    let expected = [
        ("a body", 17),
        ("a default argument", 5),
        ("a global", 8),
        ("a stored property", 6),
    ]
    .into_iter()
    .map(|(place, count)| (place.to_owned(), count))
    .collect();
    assert_eq!(caught, expected, "{said}");
}

/// Where the values sample's line `line` is: `Values.swift` declares two globals, then a type's
/// stored properties, then a function with default arguments and its body.
fn place(line: u64) -> String {
    match line {
        1..=5 => "a global",
        6..=13 => "a stored property",
        17 => "a default argument",
        _ => "a body",
    }
    .to_owned()
}

/// A test that holds a hot path to allocating nothing, counting the objects the Swift runtime
/// makes, passes in the coverage pass as it does in `swift test`: a recorder hashes a call's
/// numbers and writes its line from the stack, for a call seen before and a new one alike. So the
/// run judges the mutants instead of stopping on tests that fail with none in, and the calls are
/// still the evidence. Before, each call built its line's strings and array first.
#[test]
fn recording_a_call_allocates_nothing() {
    let held = Scratch::new("allocations").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("allocations");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/allocations"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=concise", "--threshold=0"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    let report = std::fs::read_to_string(sample.join(".build/mutastic/mutation.json"))
        .unwrap_or_else(|error| panic!("{error}"));
    let report: serde_json::Value =
        serde_json::from_str(&report).unwrap_or_else(|error| panic!("{error}"));
    let theirs: Vec<&serde_json::Value> = report["files"]
        .as_object()
        .into_iter()
        .flat_map(|files| files.values())
        .filter_map(|file| file["mutants"].as_array())
        .flatten()
        .filter(|mutant| mutant["mutastic"]["method"] == "dayOfWeek()")
        .collect();
    assert!(!theirs.is_empty(), "no mutant in dayOfWeek: {said}");
    for mutant in theirs {
        let seen = mutant["mutastic"]["inputs"]["epochDay"]
            .as_array()
            .unwrap_or_else(|| panic!("no inputs seen: {mutant}"));
        for day in [-1, 0, 1, 2_000, 20_440] {
            assert!(seen.contains(&serde_json::json!(day)), "{day}: {mutant}");
        }
    }
}

/// A run after a source is renamed runs the package as it is now: the copy the last run left
/// doesn't keep the old file, which would be built beside the new as a second `Pricing`.
#[test]
fn a_run_after_a_source_is_renamed_builds_the_package_as_it_is() {
    let held = Scratch::new("renamed").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let run = || {
        common::mutastic()
            .args(["run", "--format=concise", "--threshold=0"])
            .arg(&sample)
            .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
            .output()
            .unwrap_or_else(|error| panic!("{error}"))
    };
    let first = run();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let sources = sample.join("Sources/Pricing");
    std::fs::rename(sources.join("Pricing.swift"), sources.join("Prices.swift"))
        .unwrap_or_else(|error| panic!("{error}"));
    let again = run();
    let said = String::from_utf8_lossy(&again.stdout);
    assert!(
        again.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&again.stderr)
    );
    assert!(said.contains("Prices.swift:12"), "{said}");
}

/// A comparison inside a guard that its sides differ: its boundary mutant can't change what the
/// code does there, and is skipped as equivalent, with the guard that proves it.
#[test]
fn a_comparison_its_guard_proves_is_skipped_as_equivalent() {
    let held = Scratch::new("guarded").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let source = sample.join("Sources/Pricing/Pricing.swift");
    let text = std::fs::read_to_string(&source).unwrap_or_else(|error| panic!("{error}"));
    let end = text
        .rfind('}')
        .unwrap_or_else(|| panic!("no end to struct Pricing"));
    let guarded = "  public func order(of a: Int, and b: Int) -> Int {\n    guard a != b else { return 0 }\n    return a > b ? 1 : -1\n  }\n}\n";
    std::fs::write(&source, format!("{}{guarded}", &text[..end]))
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=jsonl", "--threshold=0"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let skipped: Vec<serde_json::Value> = said
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|event| event["reason"] == "mutant-finished" && event["skipKind"] == "equivalent")
        .collect();
    assert_eq!(skipped.len(), 1, "{said}");
    assert_eq!(skipped[0]["mutation"]["replacement"], ">=", "{said}");
    assert_eq!(
        skipped[0]["statusReason"],
        "equivalent: differs only when a is b. That can't happen because the guard a != b before it rules it out.",
        "{said}"
    );
}

/// Below the threshold, the run fails; the agent format's entry for the mutant missed names its
/// operator, as every edition's does (the contract's decision 38).
#[test]
fn a_threshold_above_the_score_fails_the_run() {
    let sample_scratch = Scratch::new("run-high").unwrap_or_else(|error| panic!("{error}"));
    let sample = sample_scratch.path().join("run-high");
    let _ = std::fs::remove_dir_all(&sample);
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--threshold=95", "--format=agent"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{said}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        said.contains("\n   operator: mutastic/boundary\n"),
        "{said}"
    );
}

/// A run from the package's directory, naming none, roots SARIF's results at that directory's whole
/// path, `file:///…/pricing/`, as the other editions do: a reader resolves each result's file
/// against it, and `file:///./` sent Warnings NG to `/./Sources/…`.
#[test]
fn a_run_from_the_package_roots_its_sarif_at_the_whole_path() {
    let sample_scratch = Scratch::new("run-sarif").unwrap_or_else(|error| panic!("{error}"));
    let sample = sample_scratch.path().join("pricing");
    let _ = std::fs::remove_dir_all(&sample);
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--threshold=0", "--format=concise", "--report=sarif"])
        .current_dir(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let sarif = std::fs::read_to_string(sample.join(".build/mutastic/mutation.sarif"))
        .unwrap_or_else(|error| panic!("{error}"));
    let sarif: serde_json::Value =
        serde_json::from_str(&sarif).unwrap_or_else(|error| panic!("{error}"));
    let root = std::fs::canonicalize(&sample).unwrap_or_else(|error| panic!("{error}"));
    let run = &sarif["runs"][0];
    assert_eq!(
        run["originalUriBaseIds"]["%SRCROOT%"]["uri"],
        format!("file://{}/", root.display()),
    );
    assert_eq!(
        run["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "Sources/Pricing/Pricing.swift",
    );
}

/// A test that writes a file by a relative path writes it in mutastic's copy, where the run looks
/// for what tests write, never in the package it was started from: the run names the file and
/// runs its mutants on one worker, and the package is left as it was (mutastic-swift#183).
#[test]
fn a_test_that_writes_a_file_writes_it_in_the_copy_and_runs_alone() {
    let held = Scratch::new("run-writes").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let tests = sample.join("Tests/PricingTests/PricingTests.swift");
    let text = std::fs::read_to_string(&tests).unwrap_or_else(|error| panic!("{error}"));
    let writing = "@Test func bigOrdersGetTenPercentOff() throws {\n  try \"log\".write(toFile: \"written.db\", atomically: false, encoding: .utf8)\n";
    let changed = text.replace("@Test func bigOrdersGetTenPercentOff() {\n", writing);
    assert_ne!(changed, text, "the sample's test to write from");
    std::fs::write(&tests, changed).unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--threshold=0", "--format=concise", "--workers=2"])
        .current_dir(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{said}");
    assert!(
        said.contains(
            "tests write written.db in the working directory, so mutants ran one at a time"
        ),
        "{said}"
    );
    assert!(
        sample.join(".build/mutastic/copy/written.db").is_file(),
        "{said}"
    );
    assert!(!sample.join("written.db").exists(), "{said}");
}

/// After a run given `--operators`, the `next` hint carries them as typed, so it walks the misses
/// that run made, not the default operators' (the contract's N109): in the human line and the
/// agent's, whether the value came after `=` or as the next word.
#[test]
fn the_next_hint_carries_the_runs_operators() {
    let sample_scratch = Scratch::new("run-operators").unwrap_or_else(|error| panic!("{error}"));
    let sample = sample_scratch.path().join("pricing");
    let _ = std::fs::remove_dir_all(&sample);
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let run = |args: &[&str]| {
        let output = common::mutastic()
            .arg("run")
            .args(args)
            .arg("pricing")
            .current_dir(sample_scratch.path())
            .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
            .output()
            .unwrap_or_else(|error| panic!("{error}"));
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(
            output.status.success(),
            "{said}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        said
    };
    let why = "the 2 missed mutants one at a time, the one most worth a test first";
    let human = run(&["--operators=all", "--format=concise"]);
    assert!(
        human.contains(&format!(
            "\n hint: mutastic next --operators=all pricing   ({why})\n"
        )),
        "{human}"
    );
    let agent = run(&["--operators", "all", "--format=agent"]);
    assert!(
        agent.contains(&format!(
            "\nhint: `mutastic next --operators=all --format=agent pricing` ({why})\n"
        )),
        "{agent}"
    );
}

/// `verify` runs only the mutant it names, and fails while no test catches it.
#[test]
fn verify_says_a_mutant_no_test_catches_is_still_missed() {
    let sample_scratch = Scratch::new("verify").unwrap_or_else(|error| panic!("{error}"));
    let sample = sample_scratch.path().join("verify");
    let _ = std::fs::remove_dir_all(&sample);
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["verify", "m86f9a31d"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{said}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(said, "mutastic: m86f9a31d is still missed\n");
}

/// A run leaves nothing in the temporary directory: what it builds and records is in the
/// package's `.build/mutastic`, and a copy left behind each run filled two machines' disks.
#[test]
fn a_run_leaves_nothing_in_the_temporary_directory() {
    let held = Scratch::new("leaves-nothing").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let temporary = held.path().join("tmp");
    std::fs::create_dir_all(&temporary).unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=concise", "--threshold=0"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .env("TMPDIR", &temporary)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let left: Vec<_> = std::fs::read_dir(&temporary)
        .map(|entries| entries.flatten().map(|entry| entry.file_name()).collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "the run left {left:?} in TMPDIR");
}

/// Functions whose body is one expression, which Swift returns without a `return`: a ternary, an
/// `if` expression and a `switch` expression. The recorder of each one's inputs goes before its
/// expression, ending in `return`, so the expression stays the result: the build passes, the
/// tests pass as they did, and each function's inputs are recorded. A `switch` or an `if` whose
/// branches `return` is statements, and a `return` before it wouldn't build: its recorder goes
/// first in the body. A `throw` in a branch keeps a `switch` an expression. An `#if` gives the
/// expression of the branch the build compiles.
const ONE_EXPRESSION: &str = r#"
  public func tier(total: Int) -> String { total >= 100 ? "gold" : "plain" }

  public func band(total: Int) -> Int {
    if total >= 50 { 0 } else { 5 }
  }

  public func handling(items: Int) -> Int {
    switch items {
    case 0: 0
    case 1...3: items * 2
    default: 4
    }
  }

  public func reason(status: Int) -> Int {
    switch status {
    case 200: return 0
    case 404: return 1
    default: return status / 100
    }
  }

  public func sign(total: Int) -> Int {
    if total > 0 { return 1 } else { return 0 }
  }

  public func checked(items: Int) throws -> Int {
    switch items {
    case ..<0: throw Refused()
    case 0: 0
    default: items > 5 ? 2 : 1
    }
  }

  public func waited(seconds: Int) -> Int {
    #if os(WASI)
      fatalError("nothing waits here")
    #else
      seconds > 9 ? 2 : 1
    #endif
  }
}

public struct Refused: Error {}
"#;

/// A test of each that misses a mutant, away from an edge or checking too little, so the mutant
/// is missed with the inputs seen.
const ONE_EXPRESSION_TESTS: &str = r#"
@Test func tiers() {
  #expect(Pricing().tier(total: 150) == "gold")
}

@Test func bands() {
  #expect(Pricing().band(total: 80) == 0)
}

@Test func handlings() {
  #expect(Pricing().handling(items: 2) > 0)
}

@Test func reasons() {
  #expect(Pricing().reason(status: 500) >= 0)
}

@Test func signs() {
  #expect(Pricing().sign(total: 3) == 1)
}

@Test func checks() throws {
  #expect(try Pricing().checked(items: 3) > 0)
}

@Test func waits() {
  #expect(Pricing().waited(seconds: 4) > 0)
}
"#;

#[test]
fn a_one_expression_body_keeps_its_result_with_its_inputs_recorded() {
    let held = Scratch::new("one-expression").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let source = sample.join("Sources/Pricing/Pricing.swift");
    let text = std::fs::read_to_string(&source).unwrap_or_else(|error| panic!("{error}"));
    let end = text
        .rfind('}')
        .unwrap_or_else(|| panic!("no end to struct Pricing"));
    std::fs::write(&source, format!("{}{ONE_EXPRESSION}", &text[..end]))
        .unwrap_or_else(|error| panic!("{error}"));
    let tests = sample.join("Tests/PricingTests/PricingTests.swift");
    let text = std::fs::read_to_string(&tests).unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(&tests, format!("{text}{ONE_EXPRESSION_TESTS}"))
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=concise", "--threshold=0"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    assert!(errors.contains("none withdrawn"), "{errors}");
    let report = std::fs::read_to_string(sample.join(".build/mutastic/mutation.json"))
        .unwrap_or_else(|error| panic!("{error}"));
    let report: serde_json::Value =
        serde_json::from_str(&report).unwrap_or_else(|error| panic!("{error}"));
    let mutants: Vec<&serde_json::Value> = report["files"]
        .as_object()
        .into_iter()
        .flat_map(|files| files.values())
        .filter_map(|file| file["mutants"].as_array())
        .flatten()
        .collect();
    for (function, parameter, value) in [
        ("tier", "total", 150),
        ("band", "total", 80),
        ("handling", "items", 2),
        ("reason", "status", 500),
        ("sign", "total", 3),
        ("checked", "items", 3),
        ("waited", "seconds", 4),
    ] {
        let theirs: Vec<&&serde_json::Value> = mutants
            .iter()
            .filter(|mutant| mutant["mutastic"]["method"] == format!("{function}()").as_str())
            .collect();
        assert!(!theirs.is_empty(), "no mutant in {function}: {said}");
        assert!(
            theirs.iter().any(|mutant| mutant["status"] == "Survived"
                && mutant["mutastic"]["inputs"][parameter]
                    .as_array()
                    .is_some_and(|seen| seen.contains(&serde_json::json!(value)))),
            "{function}'s missed mutants don't say {parameter} = {value} was seen: {theirs:?}"
        );
    }
}

/// A `private` method and a method of a `private` type, each with a mutant no test reaches: a
/// suggested test can't call either.
const UNREACHABLE: &str = r#"
  private func capped(total: Int) -> Int {
    total > 500 ? 500 : total
  }
}

private struct Ledger {
  func fee(items: Int) -> Int {
    items > 3 ? 2 : 0
  }
}
"#;

/// A method of a type nested in `Pricing`, with a mutant its test misses away from the edge: a
/// suggested test calls it on `Pricing.Fees`, which a test can name, not `Fees`, so the probe
/// builds and leaves `discount()` its suggestion.
const NESTED: &str = r#"
  public struct Fees {
    public init() {}

    public func fee(items: Int) -> Int {
      items > 3 ? 2 : 0
    }
  }
}
"#;

const NESTED_TESTS: &str = r#"
@Test func fees() {
  #expect(Pricing.Fees().fee(items: 1) == 0)
}
"#;

#[test]
fn a_method_of_a_nested_type_is_suggested_on_its_full_name() {
    let held = Scratch::new("nested").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let source = sample.join("Sources/Pricing/Pricing.swift");
    let text = std::fs::read_to_string(&source).unwrap_or_else(|error| panic!("{error}"));
    let end = text
        .rfind('}')
        .unwrap_or_else(|| panic!("no end to struct Pricing"));
    std::fs::write(&source, format!("{}{NESTED}", &text[..end]))
        .unwrap_or_else(|error| panic!("{error}"));
    let tests = sample.join("Tests/PricingTests/PricingTests.swift");
    let text = std::fs::read_to_string(&tests).unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(&tests, format!("{text}{NESTED_TESTS}"))
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=concise", "--threshold=0"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    let report = std::fs::read_to_string(sample.join(".build/mutastic/mutation.json"))
        .unwrap_or_else(|error| panic!("{error}"));
    let report: serde_json::Value =
        serde_json::from_str(&report).unwrap_or_else(|error| panic!("{error}"));
    let calls: Vec<&str> = report["files"]
        .as_object()
        .into_iter()
        .flat_map(|files| files.values())
        .filter_map(|file| file["mutants"].as_array())
        .flatten()
        .filter_map(|mutant| mutant["mutastic"]["suggestedTest"]["call"].as_str())
        .collect();
    // Without the full name, `Fees().fee(…)` fails to build, and takes discount()'s with it.
    for call in [
        "Pricing().discount(total: 100)",
        "Pricing.Fees().fee(items: ",
    ] {
        assert!(
            calls.iter().any(|said| said.starts_with(call)),
            "no suggested test calls {call}: {calls:?}"
        );
    }
}

#[test]
fn a_private_function_leaves_the_others_their_suggested_tests() {
    let held = Scratch::new("unreachable").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let source = sample.join("Sources/Pricing/Pricing.swift");
    let text = std::fs::read_to_string(&source).unwrap_or_else(|error| panic!("{error}"));
    let end = text
        .rfind('}')
        .unwrap_or_else(|| panic!("no end to struct Pricing"));
    std::fs::write(&source, format!("{}{UNREACHABLE}", &text[..end]))
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=concise", "--threshold=0"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    let report = std::fs::read_to_string(sample.join(".build/mutastic/mutation.json"))
        .unwrap_or_else(|error| panic!("{error}"));
    let report: serde_json::Value =
        serde_json::from_str(&report).unwrap_or_else(|error| panic!("{error}"));
    let mutants: Vec<&serde_json::Value> = report["files"]
        .as_object()
        .into_iter()
        .flat_map(|files| files.values())
        .filter_map(|file| file["mutants"].as_array())
        .flatten()
        .collect();
    let of = |method: &str| -> Vec<&&serde_json::Value> {
        let named = format!("{method}()");
        let theirs: Vec<_> = mutants
            .iter()
            .filter(|mutant| mutant["mutastic"]["method"] == named.as_str())
            .collect();
        let methods: Vec<&serde_json::Value> = mutants
            .iter()
            .map(|mutant| &mutant["mutastic"]["method"])
            .collect();
        assert!(!theirs.is_empty(), "no mutant in {method}: {methods:?}");
        theirs
    };
    let discount = of("discount");
    assert!(
        discount
            .iter()
            .any(|mutant| mutant["mutastic"]["suggestedTest"]["call"]
                == "Pricing().discount(total: 100)"),
        "discount() lost its suggested test beside a private function: {discount:?}"
    );
    for unreachable in [of("capped"), of("Ledger.fee")] {
        assert!(
            unreachable
                .iter()
                .all(|mutant| mutant["mutastic"]["suggestedTest"].is_null()),
            "a test can't call it, so it has no suggested test: {unreachable:?}"
        );
    }
}

const HANDLING: &str = r#"
/// What an order pays to handle: three more than its items.
public func handling(items: Int) -> Int {
  return items + 3
}
"#;

#[cfg(target_os = "macos")]
const HANDLING_TESTS: &str = r#"
import Pricing
import XCTest

final class HandlingCase: XCTestCase {
  final class Inner: XCTestCase {
    func testAddsThree() {
      XCTAssertEqual(handling(items: 2), 5)
    }
  }
}
"#;

/// A test in an XCTest class declared inside another reaches and catches its mutants, and is shown
/// by its Swift name. On macOS it once never ran: XCTest selects such a class by its runtime name,
/// so every mutant it reached read as one no test reaches. macOS only, as SwiftPM's test discovery
/// on Linux can't build a package with a nested XCTest class.
#[cfg(target_os = "macos")]
#[test]
fn a_test_in_a_nested_xctest_class_catches_its_mutants() {
    let held = Scratch::new("nested-xctest").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(sample.join("Sources/Pricing/Handling.swift"), HANDLING)
        .unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(
        sample.join("Tests/PricingTests/HandlingTests.swift"),
        HANDLING_TESTS,
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args([
            "run",
            "--format=concise",
            "--threshold=0",
            "--no-suggestions",
        ])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    let report = std::fs::read_to_string(sample.join(".build/mutastic/mutation.json"))
        .unwrap_or_else(|error| panic!("{error}"));
    let report: serde_json::Value =
        serde_json::from_str(&report).unwrap_or_else(|error| panic!("{error}"));
    let handling = report["files"]["Sources/Pricing/Handling.swift"]["mutants"]
        .as_array()
        .unwrap_or_else(|| panic!("no mutant in Handling.swift: {report}"));
    assert!(!handling.is_empty(), "{report}");
    let nested = "PricingTests.HandlingCase.Inner/testAddsThree";
    for mutant in handling {
        assert_eq!(mutant["status"], "Killed", "{mutant}");
        assert_eq!(mutant["killedBy"], serde_json::json!([nested]), "{mutant}");
        assert_eq!(mutant["coveredBy"], serde_json::json!([nested]), "{mutant}");
    }
}

/// One function in two branches, each what one compiler builds.
const SURCHARGE: &str = r#"
#if compiler(>=6.3)
  /// What an order pays to handle, as Swift 6.3 and later build it.
  public func surcharge(items: Int) -> Int {
    return items + 3
  }
#else
  /// What an order pays to handle, as Swift 6.2 and earlier build it.
  public func surcharge(items: Int) -> Int {
    return items + 3
  }
#endif
"#;

const SURCHARGE_TESTS: &str = r#"
import Pricing
import Testing

@Test func aSurchargeIsThreeMoreThanTheItems() {
  #expect(surcharge(items: 2) == 5)
}
"#;

/// The mutants of code under `#if compiler(>=…)` are in the branch the project's compiler builds,
/// and its tests catch them. They were once always in the 6.3 branch, whichever Swift built the
/// project, so on Swift 6.2 no test reached them and the branch it built had none.
#[test]
fn the_mutants_under_if_compiler_are_in_the_branch_that_is_built() {
    let held = Scratch::new("compiler-branch").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(sample.join("Sources/Pricing/Surcharge.swift"), SURCHARGE)
        .unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(
        sample.join("Tests/PricingTests/SurchargeTests.swift"),
        SURCHARGE_TESTS,
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args([
            "run",
            "--format=concise",
            "--threshold=0",
            "--no-suggestions",
        ])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    let report = std::fs::read_to_string(sample.join(".build/mutastic/mutation.json"))
        .unwrap_or_else(|error| panic!("{error}"));
    let report: serde_json::Value =
        serde_json::from_str(&report).unwrap_or_else(|error| panic!("{error}"));
    let surcharge = report["files"]["Sources/Pricing/Surcharge.swift"]["mutants"]
        .as_array()
        .unwrap_or_else(|| panic!("no mutant in Surcharge.swift: {report}"));
    assert!(!surcharge.is_empty(), "{report}");
    for mutant in surcharge {
        assert_eq!(mutant["status"], "Killed", "{mutant}");
    }
}

const HANDLING_PRIVATE: &str = r#"
import Pricing
import XCTest

private final class HandlingCase: XCTestCase {
  func testAddsThree() {
    XCTAssertEqual(handling(items: 2), 5)
  }
}

private final class Twin: XCTestCase {
  func testTwin() {}
}
"#;

#[cfg(target_os = "macos")]
const TWIN: &str = r#"
import XCTest

private final class Twin: XCTestCase {
  func testTwin() {}
}
"#;

/// The mutants are in the branches the build compiles, target by target: by what the manifest
/// defines, a debug build's own `DEBUG`, a trait on by default, the language each is read as and
/// the target it can import. With the wrong branch taken, its mutants are ones no test reaches.
#[test]
fn the_mutants_under_an_if_are_in_the_branch_each_target_is_built_with() {
    let held = Scratch::new("conditions").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("conditions");
    let fixture = repository().join("crates/mutastic-swift/tests/fixtures/conditions");
    mutastic_swift::project::copy::copy_package(&fixture, &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=concise"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    assert!(said.contains("Mutants  ✓ 10 caught (10)"), "{said}");
}

/// What a compiler older than 6.3 can't print, the site finder is told piece by piece, each
/// target's apart from the other's.
#[test]
fn the_site_finder_takes_each_targets_conditions_one_by_one() {
    let fixture = repository().join("crates/mutastic-swift/tests/fixtures/conditions");
    let output = Command::new(common::synsites())
        .current_dir(&fixture)
        .args(["--compiler-version", "6.2.4", "--target"])
        .args(["--language-version", "5", "--define", "DEBUG"])
        .arg("Sources/Old/Old.swift")
        .args(["--target", "--define", "FEATURE", "--define", "Weekend"])
        .args(["--can-import", "Old", "Sources/New/New.swift"])
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(output.status.success());
    let said = String::from_utf8_lossy(&output.stdout);
    let lines = |file: &str| -> Vec<u64> {
        let line = said
            .lines()
            .find(|line| line.contains(file))
            .unwrap_or_else(|| panic!("no {file}: {said}"));
        let found: serde_json::Value =
            serde_json::from_str(line).unwrap_or_else(|error| panic!("{error}"));
        let mut lines: Vec<u64> = found["sites"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|site| site["line"].as_u64())
            .collect();
        lines.dedup();
        lines
    };
    assert_eq!(lines("Old.swift"), [4, 8]);
    assert_eq!(lines("New.swift"), [4, 10, 16]);
}

/// A Swift Testing test finds its stdout and stderr pipes, as under `swift test`, and not
/// `/dev/null`, which epoll refuses: swift-nio's test of its own stdout failed without any mutant.
#[test]
fn a_swift_testing_test_has_pipes_to_print_to() {
    let held = Scratch::new("pipes").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(
        sample.join("Tests/PricingTests/PipeTests.swift"),
        r#"import Foundation
import Testing

@Test(arguments: [1, 2] as [Int32]) func isAPipe(descriptor: Int32) {
  var status = stat()
  #expect(fstat(descriptor, &status) == 0)
  #expect(status.st_mode & S_IFMT == S_IFIFO)
  for _ in 0..<20_000 { print("more than a pipe holds") }
}
"#,
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=concise", "--threshold=0"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    assert!(said.contains("✓ 10 caught · ✗ 1 missed (11)"), "{said}");
}

/// A test in a private XCTest class reaches and catches its mutants, and is shown by a name that's
/// the same from run to run. On macOS it once never ran: it was selected by a name with an address
/// that moves from run to run, so every mutant it reached read as one no test reaches. Two private
/// classes by one name can't be told apart: the run says so. macOS only: SwiftPM's test discovery
/// on Linux skips a private XCTest class, which the run's note says there.
#[cfg(target_os = "macos")]
#[test]
fn a_test_in_a_private_xctest_class_catches_its_mutants() {
    let held = Scratch::new("private-xctest").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let tests = sample.join("Tests/PricingTests");
    for (file, text) in [
        (sample.join("Sources/Pricing/Handling.swift"), HANDLING),
        (tests.join("HandlingTests.swift"), HANDLING_PRIVATE),
        (tests.join("TwinTests.swift"), TWIN),
    ] {
        std::fs::write(file, text).unwrap_or_else(|error| panic!("{error}"));
    }
    let output = common::mutastic()
        .args([
            "run",
            "--format=concise",
            "--threshold=0",
            "--no-suggestions",
        ])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    assert!(
        errors.contains(
            "note: mutastic runs no test of PricingTests.Twin: 2 files declare a private XCTest \
             class by that name, and a run can't tell them apart \
             (Tests/PricingTests/HandlingTests.swift, Tests/PricingTests/TwinTests.swift)"
        ),
        "{errors}"
    );
    let report = std::fs::read_to_string(sample.join(".build/mutastic/mutation.json"))
        .unwrap_or_else(|error| panic!("{error}"));
    let report: serde_json::Value =
        serde_json::from_str(&report).unwrap_or_else(|error| panic!("{error}"));
    let handling = report["files"]["Sources/Pricing/Handling.swift"]["mutants"]
        .as_array()
        .unwrap_or_else(|| panic!("no mutant in Handling.swift: {report}"));
    assert!(!handling.is_empty(), "{report}");
    let private = "PricingTests.HandlingCase/testAddsThree";
    for mutant in handling {
        assert_eq!(mutant["status"], "Killed", "{mutant}");
        assert_eq!(mutant["killedBy"], serde_json::json!([private]), "{mutant}");
    }
}

/// On Linux SwiftPM's test discovery skips a private XCTest class, so neither `swift test` nor
/// mutastic runs its tests there: the run ends with a line naming each such class and its file.
#[cfg(target_os = "linux")]
#[test]
fn a_private_xctest_class_is_named_on_linux() {
    let held = Scratch::new("private-linux").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    for (file, text) in [
        (sample.join("Sources/Pricing/Handling.swift"), HANDLING),
        (
            sample.join("Tests/PricingTests/HandlingTests.swift"),
            HANDLING_PRIVATE,
        ),
    ] {
        std::fs::write(file, text).unwrap_or_else(|error| panic!("{error}"));
    }
    let output = common::mutastic()
        .args([
            "run",
            "--format=concise",
            "--threshold=0",
            "--no-suggestions",
        ])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    for class in ["HandlingCase", "Twin"] {
        assert!(
            errors.contains(&format!(
                "note: swift test never runs PricingTests.{class} on Linux: SwiftPM's test \
                 discovery skips a private XCTest class (Tests/PricingTests/HandlingTests.swift)"
            )),
            "{errors}"
        );
    }
}

#[cfg(target_os = "macos")]
const HANDLING_FAILS: &str = r#"
import Pricing
import XCTest

final class HandlingCase: XCTestCase {
  final class Inner: XCTestCase {
    func testAddsFour() {
      XCTAssertEqual(handling(items: 2), 6)
    }
  }
}
"#;

/// A red baseline's test in a nested XCTest class is given a command that runs it alone. On
/// macOS XCTest selects such a class by its runtime name alone, and `swift test --filter` hands it
/// the Swift name, so the command once ran no test and passed. macOS only, as SwiftPM's test
/// discovery on Linux can't build a package with a nested XCTest class.
#[cfg(target_os = "macos")]
#[test]
fn a_failing_test_in_a_nested_xctest_class_is_given_a_command_that_runs_it() {
    let held = Scratch::new("nested-red").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(sample.join("Sources/Pricing/Handling.swift"), HANDLING)
        .unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(
        sample.join("Tests/PricingTests/HandlingTests.swift"),
        HANDLING_FAILS,
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["run", "--format=concise"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(3), "{said}");
    let alone = said
        .lines()
        .find(|line| line.trim_start().starts_with("swift build --build-tests"))
        .unwrap_or_else(|| panic!("no command runs it alone: {said}"));
    assert!(
        alone
            .contains("xcrun xctest -XCTest _TtCC12PricingTests12HandlingCase5Inner/testAddsFour "),
        "{alone}"
    );
    let ran = Command::new("sh")
        .args(["-c", alone])
        .env("TMPDIR", env!("CARGO_TARGET_TMPDIR"))
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let ran = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(
        ran.contains("Executed 1 test, with 1 failure"),
        "{alone}\n{ran}"
    );
}

/// A test that reads a data file beside it by its whole path, which a mutant emptied, fails in a
/// clean copy too, as the path still leads to the emptied file. It passes once the file is put
/// back in mutastic's copy, so it doesn't fail the run (decision 79, as swift-nio's README tests).
#[test]
fn a_test_of_a_data_file_a_mutant_emptied_doesnt_fail_the_run() {
    let held = Scratch::new("left-data").unwrap_or_else(|error| panic!("{error}"));
    let package = held.path().join("left-data");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/left-data");
    mutastic_swift::project::copy::copy_package(&fixture, &package)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args([
            "run",
            "--format=jsonl",
            "--report=none",
            "--threshold=0",
            "--workers=1",
        ])
        .arg(&package)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    let last = said.lines().last().unwrap_or_default();
    let last: serde_json::Value =
        serde_json::from_str(last).unwrap_or_else(|error| panic!("{error}: {last}"));
    assert_eq!(last["passed"], true, "{last}");
    assert_eq!(last["flaky"], serde_json::json!([]), "{last}");
    let left = &last["leftFiles"][0];
    assert_eq!(left["test"], "NotesTests.theReadmeHasWords()", "{last}");
    assert_eq!(
        left["files"],
        serde_json::json!(["Tests/NotesTests/Data/README.md"]),
        "{last}"
    );
    // The package's own file was only ever read.
    let readme = package.join("Tests/NotesTests/Data/README.md");
    let text = std::fs::read_to_string(&readme).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(text, "read me\n");
}

/// A test that fails on its own after the mutants only for a file one of them left in the
/// directory the tests run in passes in a clean copy of it, so it doesn't fail the run (decision
/// 79, mutastic#437). Its catches still don't count.
#[test]
fn a_test_that_fails_only_for_left_files_doesnt_fail_the_run() {
    let held = Scratch::new("left-files").unwrap_or_else(|error| panic!("{error}"));
    let package = held.path().join("left-files");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/left-files");
    mutastic_swift::project::copy::copy_package(&fixture, &package)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args([
            "run",
            "--format=jsonl",
            "--report=none",
            "--threshold=0",
            // One at a time, so the order the mutants leave the file in is the same every run.
            "--workers=1",
        ])
        .arg(&package)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}{errors}");
    let last = said.lines().last().unwrap_or_default();
    let last: serde_json::Value =
        serde_json::from_str(last).unwrap_or_else(|error| panic!("{error}: {last}"));
    assert_eq!(last["reason"], "run-finished", "{last}");
    assert_eq!(last["passed"], true, "{last}");
    assert_eq!(last["flaky"], serde_json::json!([]), "{last}");
    let left = &last["leftFiles"][0];
    assert_eq!(left["test"], "OutboxTests.aSentMessageIsNotLeftUnsent()");
    assert_eq!(left["files"], serde_json::json!(["outbox.txt"]), "{last}");
    assert!(
        left["rerun"].as_array().is_some_and(|ids| !ids.is_empty()),
        "{last}"
    );
    // A mutant only that test reached names it, rather than say no test reaches it (decision 80).
    let revised: Vec<serde_json::Value> = said
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|error| panic!("{error}: {line}")))
        .filter(|event: &serde_json::Value| event["reason"] == "mutant-revised")
        .collect();
    assert!(!revised.is_empty(), "{said}");
    for event in revised {
        assert_eq!(event["status"], "NoCoverage", "{event}");
        assert_eq!(
            event["statusReason"], "covered only by a test that fails without the mutant",
            "{event}"
        );
        assert_eq!(
            event["coveredOnlyBy"],
            serde_json::json!(["OutboxTests.aSentMessageIsNotLeftUnsent()"]),
            "{event}"
        );
    }
    // The file was in mutastic's copy, not the package, and the clean copies are gone.
    assert!(!package.join("outbox.txt").exists());
    assert!(!package.join(".build/mutastic/clean").exists());
}

/// A source that's a link to a file outside the package gets its mutants in the copy: the file it
/// leads to, somebody's own, is the same after the run.
#[cfg(unix)]
#[test]
fn a_linked_source_is_mutated_and_the_file_it_leads_to_isnt() {
    let held = Scratch::new("linked").unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("isolated");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/isolated"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    let source = sample.join("Sources/Parcels/Parcels.swift");
    let theirs = held.path().join("Parcels.swift");
    std::fs::rename(&source, &theirs)
        .and_then(|()| std::os::unix::fs::symlink(&theirs, &source))
        .unwrap_or_else(|error| panic!("{error}"));
    let read = || std::fs::read_to_string(&theirs).unwrap_or_else(|error| panic!("{error}"));
    let before = read();
    let output = common::mutastic()
        .args(["run", "--format=concise"])
        .arg(&sample)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(said.contains("✓ 9 caught"), "{said}");
    assert_eq!(read(), before);
}
