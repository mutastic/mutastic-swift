//! The docs are kept true. Every output block in `docs/` is what mutastic prints on one of the
//! samples: it's kept in `docs/output/`, in colour as a terminal shows it, and this fails while a
//! fresh run prints anything else, or while a page's copy of a block, without colour for GitHub,
//! differs from what's kept. The test a page adds is added to a copy of the sample and run. Every
//! link between pages resolves, every operator's link from a card lands on its section, and the
//! commands reference is the parser's declarations.
//!
//! To write the docs' copies again, after a change to what mutastic prints:
//! `MUTASTIC_DOCS_WRITE=1 cargo test --test docs`, run twice (the pages' copies are written from
//! the captures the first run writes), then read the diff.
#![cfg(any(target_os = "linux", target_os = "macos"))]

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use mutastic_core::report::Reporting;
use mutastic_swift::run::parts::Swift;
use mutastic_swift::scratch::Scratch;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn docs() -> PathBuf {
    root().join("docs")
}

fn writing() -> bool {
    std::env::var_os("MUTASTIC_DOCS_WRITE").is_some()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap_or_else(|error| panic!("{error}"));
    }
    std::fs::write(path, text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
}

/// A directory holding fresh copies of the samples named, at `samples/<name>`, so the commands run
/// there print what a person types at the repository's root.
fn work(section: &str, samples: &[&str]) -> Scratch {
    let work = Scratch::new(&format!("docs-{section}")).unwrap_or_else(|error| panic!("{error}"));
    for name in samples {
        let to = work.path().join("samples").join(name);
        mutastic_swift::project::copy::copy_package(&root().join("samples").join(name), &to)
            .unwrap_or_else(|error| panic!("{error}"));
    }
    work
}

/// Seconds no run here goes without printing, so a slow machine's captures have no heartbeat line:
/// how many a log gets is the machine's speed. [`courier_progress`] sets its own, to show one.
const NO_HEARTBEAT: (&str, &str) = ("MUTASTIC_HEARTBEAT", "86400");

struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// `mutastic` in `work`, as a person at a terminal runs it there: cards, unless `--format` says
/// otherwise, in colour.
fn mutastic(work: &Path, args: &[&str]) -> Ran {
    mutastic_with(work, args, &[])
}

/// [`mutastic`], with the variables `env` sets as well, as `MUTASTIC_ARID=audit mutastic run`.
fn mutastic_with(work: &Path, args: &[&str], env: &[(&str, &str)]) -> Ran {
    let output = common::mutastic()
        .args(args)
        .current_dir(work)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .env("MUTASTIC_FORMAT", "full")
        .env("FORCE_COLOR", "1")
        .env_remove("NO_COLOR")
        .env_remove("MUTASTIC_AGENT")
        .env_remove("CLAUDECODE")
        // As at a person's terminal: on GitHub Actions a run adds its annotations to stderr.
        .env_remove("GITHUB_ACTIONS")
        .env_remove("GITHUB_STEP_SUMMARY")
        .env(NO_HEARTBEAT.0, NO_HEARTBEAT.1)
        .envs(env.iter().copied())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    Ran {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Output without colour: every escape that sets one taken out.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('\x1b') {
        out.push_str(&rest[..at]);
        let after = &rest[at..];
        let end = after.find('m').map_or(after.len(), |m| m + 1);
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// The summary's rows that follow the clock and the machine, by their label.
const TIMED_ROWS: &[&str] = &["Start at", "Duration", "Test runs"];

/// What changes from run to run or machine to machine, masked: the rows above, timings, times of
/// day, an estimate's date, Swift's version, the number of workers, the fence token an agent's
/// text is drawn in and the live block's spinner.
fn steady(text: &str) -> String {
    text.lines()
        .map(|line| {
            let bare = plain(line);
            let label = bare.trim_start();
            match TIMED_ROWS.iter().find(|row| label.starts_with(*row)) {
                Some(row) => format!("{row} …"),
                None => despun(&undated(&fenced(&masked(line)))),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The live block's spinner, whose frame follows the clock, as its first frame.
fn despun(line: &str) -> String {
    line.chars()
        .map(|c| if SPINNER.contains(c) { '⠋' } else { c })
        .collect()
}

const SPINNER: &str = "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏";

/// The date of the run an estimate is from, `from the run of 2 Dec 2026 … UTC`, and the day of the
/// one doctor goes by, `the run on 2 December, today`, as `…`.
fn undated(line: &str) -> String {
    if let (Some(at), Some(end)) = (line.find("the run on "), line.find(", today")) {
        return format!("{}the run on …{}", &line[..at], &line[end..]);
    }
    let lead = "from the run of ";
    let Some(at) = line.find(lead) else {
        return line.to_owned();
    };
    let start = at + lead.len();
    match line[start..].find(" UTC") {
        Some(end) => format!("{}…{}", &line[..start], &line[start + end..]),
        None => line.to_owned(),
    }
}

/// The agent format's fence, `mutastic-data 3f9a0c1e`, whose token each run draws anew.
fn fenced(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("mutastic-data ") {
        let after = &rest[at + "mutastic-data ".len()..];
        let token = after.chars().take_while(char::is_ascii_hexdigit).count();
        out.push_str(&rest[..at]);
        out.push_str("mutastic-data …");
        rest = &after[token..];
    }
    out.push_str(rest);
    out
}

/// A line with each timing, time of day, Swift version and count of workers as `…`, each part
/// between colour escapes read on its own.
fn masked(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find('\x1b') {
        out.push_str(&masked_words(&rest[..at]));
        let after = &rest[at..];
        let end = after.find('m').map_or(after.len(), |m| m + 1);
        out.push_str(&after[..end]);
        rest = &after[end..];
    }
    out.push_str(&masked_words(rest));
    out
}

fn masked_words(text: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let starts = chars[i].is_ascii_digit()
            && (i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '.'));
        if !starts {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let end = number_end(&chars, i);
        let (masks, after) = timed(&chars, end);
        if let Some(after) = workers_after(&chars, end) {
            out.push_str("… workers");
            i = after;
        } else if masks || version_after_swift(&out) {
            out.push('…');
            i = if masks { after } else { end };
        } else {
            out.extend(&chars[i..end]);
            i = end;
        }
    }
    out
}

/// Where a number starting at `from` ends: digits, dots between them, and colons of a time.
fn number_end(chars: &[char], from: usize) -> usize {
    let mut end = from;
    while end < chars.len()
        && (chars[end].is_ascii_digit()
            || (matches!(chars[end], '.' | ':')
                && chars.get(end + 1).is_some_and(char::is_ascii_digit)))
    {
        end += 1;
    }
    end
}

/// Whether the number ending at `end` is a timing or a time of day, and where its unit ends.
fn timed(chars: &[char], end: usize) -> (bool, usize) {
    let word_ends = |at: usize| chars.get(at).is_none_or(|c| !c.is_alphanumeric());
    if chars[..end]
        .iter()
        .rev()
        .take_while(|c| **c != ' ')
        .any(|c| *c == ':')
    {
        return (true, end);
    }
    let unit: String = chars[end..]
        .iter()
        .take_while(|c| c.is_alphanumeric())
        .collect();
    let minutes = unit.len() == 4
        && unit.starts_with('m')
        && unit.ends_with('s')
        && unit[1..3].chars().all(|c| c.is_ascii_digit());
    if unit == "ms" || unit == "s" || minutes {
        return (word_ends(end + unit.len()), end + unit.len());
    }
    (false, end)
}

fn version_after_swift(before: &str) -> bool {
    before.ends_with("swift ")
}

/// Where a count of workers ends, its word included, as one machine runs `1 worker` and another
/// `4 workers`.
fn workers_after(chars: &[char], end: usize) -> Option<usize> {
    let word = " worker";
    let after: String = chars[end..].iter().take(word.len()).collect();
    if after != word {
        return None;
    }
    let plural = chars.get(end + word.len()) == Some(&'s');
    Some(end + word.len() + usize::from(plural))
}

/// A machine with one core runs one worker, as macOS's runners do: the count and its word are
/// masked together, so a capture taken on more cores still holds.
#[test]
fn a_count_of_workers_is_masked_with_its_word() {
    let one = steady("    Tests  3 on swift 6.3.3 · 1 worker");
    let four = steady("    Tests  3 on swift 6.2 · 4 workers");
    assert_eq!(one, four);
    assert_eq!(one, "    Tests  3 on swift … · … workers");
    assert_eq!(
        steady("12 workers, then 3 tests"),
        "… workers, then 3 tests"
    );
}

/// Keeps each capture, or fails naming the ones mutastic now prints otherwise.
fn check(shown: &BTreeMap<String, String>) {
    let mut stale = Vec::new();
    for (name, text) in shown {
        let file = docs().join("output").join(format!("{name}.ansi"));
        let kept = std::fs::read_to_string(&file).unwrap_or_default();
        if steady(&kept) == steady(text) {
            continue;
        }
        if writing() {
            write(&file, text);
        } else {
            let differs = steady(&kept)
                .lines()
                .zip(steady(text).lines())
                .find(|(a, b)| a != b)
                .map_or("(one is longer)".to_owned(), |(a, b)| {
                    format!("kept: {a}\n  now:  {b}")
                });
            stale.push(format!("docs/output/{name}.ansi\n  {differs}"));
        }
    }
    assert!(
        stale.is_empty(),
        "mutastic prints something else now: MUTASTIC_DOCS_WRITE=1 cargo test --test docs\n{}",
        stale.join("\n")
    );
}

/// A block a page marks for checking, by the comment before it: `<!-- output: name -->` or
/// `<!-- added to: path -->`.
struct Block {
    marker: Marker,
    language: String,
    /// The byte range of its text, between its fences.
    text: std::ops::Range<usize>,
}

/// A block's marker: its kind (`output`, `added to`) and what it names.
type Marker = Option<(String, String)>;

fn blocks(text: &str) -> Vec<Block> {
    let mut found = Vec::new();
    let mut marker = None;
    let mut open: Option<(String, usize, Marker)> = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        match open.take() {
            None if trimmed.starts_with("```") => {
                let language = trimmed.trim_start_matches('`').to_owned();
                open = Some((language, offset + line.len(), marker.take()));
            }
            None => {
                marker = trimmed
                    .strip_prefix("<!-- ")
                    .and_then(|rest| rest.strip_suffix(" -->"))
                    .and_then(|comment| comment.split_once(": "))
                    .map(|(kind, value)| (kind.to_owned(), value.to_owned()));
            }
            Some((language, start, block_marker)) if trimmed == "```" => {
                found.push(Block {
                    marker: block_marker,
                    language,
                    text: start..offset,
                });
            }
            still => open = still,
        }
        offset += line.len();
    }
    found
}

/// Every page of the docs, as paths.
fn pages() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap_or_else(|error| panic!("{error}")) {
            let path = entry.unwrap_or_else(|error| panic!("{error}")).path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "md") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(&docs(), &mut out);
    out.sort();
    out
}

/// The block a page adds to a sample, by the file it's added to.
fn added(page: &str, to: &str) -> String {
    let text = read(&docs().join(page));
    blocks(&text)
        .into_iter()
        .find(|block| {
            block
                .marker
                .as_ref()
                .is_some_and(|(kind, path)| kind == "added to" && path == to)
        })
        .map(|block| text[block.text].to_owned())
        .unwrap_or_else(|| panic!("{page} adds nothing to {to}"))
}

/// Appends `code` to a sample's file in `work`, as a person pastes a test at its end.
fn append(work: &Path, file: &str, code: &str) {
    let path = work.join(file);
    let source = read(&path);
    write(&path, &format!("{}\n\n{code}", source.trim_end()));
}

const PRICING_TESTS: &str = "samples/pricing/Tests/PricingTests/PricingTests.swift";

/// The mutant the getting-started card is about: `>=` to `>` in `discount`.
const DISCOUNT_EDGE: &str = "m86f9a31d";

/// The getting-started tour: a run that misses one mutant, the test the page adds, `verify`
/// passing, and the run after it.
fn getting_started(work: &Path, shown: &mut BTreeMap<String, String>) {
    let run = mutastic(work, &["run", "samples/pricing"]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(
        plain(&run.stdout).contains(&format!("verify {DISCOUNT_EDGE}")),
        "{}",
        run.stdout
    );
    shown.insert("getting-started/run".into(), run.stdout.clone());
    shown.insert("commands/run".into(), run.stdout);
    shown.insert("concepts/run-progress".into(), run.stderr);
    append(
        work,
        PRICING_TESTS,
        &added("getting-started.md", PRICING_TESTS),
    );
    let verify = mutastic(work, &["verify", DISCOUNT_EDGE, "samples/pricing"]);
    assert_eq!(verify.code, Some(0), "{}{}", verify.stdout, verify.stderr);
    shown.insert("getting-started/verify".into(), verify.stdout.clone());
    shown.insert("commands/verify".into(), verify.stdout);
    let again = mutastic(work, &["run", "samples/pricing"]);
    assert_eq!(again.code, Some(0), "{}{}", again.stdout, again.stderr);
    shown.insert("getting-started/run-again".into(), again.stdout);
}

/// A run of a change that touched no mutant's line: on a clean tree, `--since=HEAD` has nothing to
/// run, so nothing is built and no test runs.
#[test]
fn the_docs_show_a_run_with_nothing_to_run() {
    let work = work("nothing-to-run", &["pricing"]);
    std::fs::write(work.path().join(".gitignore"), ".build/\n")
        .unwrap_or_else(|error| panic!("{error}"));
    git(work.path(), &["init", "-q", "-b", "main"]);
    commit(work.path(), "start");
    let run = mutastic(work.path(), &["run", "samples/pricing", "--since=HEAD"]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(
        plain(&run.stdout).contains("none ran: no mutant to run"),
        "{}",
        run.stdout
    );
    check(&BTreeMap::from([(
        "concepts/nothing-to-run".to_owned(),
        run.stdout,
    )]));
}

#[test]
fn the_docs_show_what_getting_started_prints() {
    let work = work("getting-started", &["pricing"]);
    let mut shown = BTreeMap::new();
    getting_started(work.path(), &mut shown);
    check(&shown);
}

/// The commands' pages: what `mutants` lists and what `explain` says, on a fresh copy.
#[test]
fn the_docs_show_what_the_commands_print() {
    let work = work("commands", &["pricing"]);
    let mut shown = BTreeMap::new();
    let listed = mutastic(work.path(), &["mutants", "samples/pricing"]);
    assert_eq!(listed.code, Some(0), "{}", listed.stderr);
    shown.insert("commands/mutants".into(), listed.stdout);
    let explained = mutastic(work.path(), &["explain", DISCOUNT_EDGE, "samples/pricing"]);
    assert_eq!(explained.code, Some(0), "{}", explained.stderr);
    shown.insert("commands/explain".into(), explained.stdout);
    let version = mutastic(work.path(), &["--version"]);
    assert_eq!(version.code, Some(0), "{}", version.stderr);
    shown.insert("install/version".into(), version.stdout);
    check(&shown);
}

/// The arid page's mutants, one for each rule: an arid skip of `samples/arid`, by its id.
const ARID: &[(&str, &str)] = &[
    ("output", "me02145d8"),
    ("messages", "mf2d21a62"),
    ("capacity", "m705900ae"),
    ("c-results", "m9019ac5e"),
];

/// The arid page: what `explain` says of a mutant each rule skips, its rule and the setting that
/// brings it back.
#[test]
fn the_docs_show_what_each_arid_rule_skips() {
    let work = work("arid", &["arid"]);
    let mut shown = BTreeMap::new();
    for (rule, id) in ARID {
        let explained = mutastic(work.path(), &["explain", id, "samples/arid"]);
        assert_eq!(explained.code, Some(0), "{}", explained.stderr);
        assert!(
            plain(&explained.stdout).contains(&format!("arid: [mutastic:{rule}]")),
            "{id} is skipped by mutastic:{rule}:\n{}",
            explained.stdout
        );
        shown.insert(format!("arid/{rule}"), explained.stdout);
    }
    // After the explains, which say what the last run recorded.
    let audited = mutastic_with(
        work.path(),
        &["run", "samples/arid", "--operators=all"],
        &[("MUTASTIC_ARID", "audit")],
    );
    shown.insert(
        "arid/audit".to_owned(),
        summary_rows(&audited.stdout, &["Mutants", "Arid audit"]),
    );
    check(&shown);
}

/// The summary's rows `labels` name, each with the lines that carry it on, from a full run's output.
fn summary_rows(stdout: &str, labels: &[&str]) -> String {
    let mut rows = Vec::new();
    let mut in_row = false;
    for line in stdout.lines() {
        let bare = plain(line);
        if labels
            .iter()
            .any(|label| bare.trim_start().starts_with(label))
        {
            in_row = true;
        } else if !(in_row && bare.starts_with(&" ".repeat(13))) {
            in_row = false;
            continue;
        }
        rows.push(line);
    }
    assert!(!rows.is_empty(), "no {labels:?} rows in:\n{stdout}");
    format!("{}\n", rows.join("\n"))
}

/// The suggestions sample's missed mutant: `days > 7` made `>=` in `Rates.fee`, whose test is named
/// by its values, as it's a method of a type made with a whole number.
const FEE_EDGE: &str = "m0fd22c1b";

/// The suggested-tests page's output: the card of a test named by its values, and the assertion a
/// function no test reaches starts with.
#[test]
fn the_docs_show_what_the_suggested_tests_say() {
    let work = work("suggestions", &["suggestions"]);
    let mut shown = BTreeMap::new();
    let explained = mutastic(work.path(), &["explain", FEE_EDGE, "samples/suggestions"]);
    assert_eq!(explained.code, Some(0), "{}", explained.stderr);
    shown.insert("concepts/suggested-test".to_owned(), explained.stdout);
    let ran = mutastic(work.path(), &["run", "samples/suggestions"]);
    shown.insert(
        "concepts/starting-point".to_owned(),
        not_covered(&ran.stdout),
    );
    check(&shown);
}

/// The coverage page and the checkout sample's tests, which it changes.
const COVERAGE_PAGE: &str = "concepts/coverage-and-mutants.md";
const CHECKOUT_TESTS: &str = "samples/checkout/Tests/CheckoutTests/CheckoutTests.swift";

/// The coverage page's example. The checkout sample's tests check too little, and the page's
/// check the results: `llvm-cov` measures the same coverage for both, and mutastic misses mutants
/// of the first that the second catches, all but the boundary, which the edge's tests catch.
#[test]
fn the_docs_show_what_coverage_misses() {
    let work = work("coverage", &["checkout"]);
    let dir = work.path();
    let mut shown = BTreeMap::new();
    let weak = llvm_cov(dir);
    let run = mutastic(dir, &["run", "samples/checkout", "--format=concise"]);
    assert_eq!(run.code, Some(1), "{}{}", run.stdout, run.stderr);
    shown.insert("coverage-and-mutants/weak".to_owned(), run.stdout);
    let full = mutastic(dir, &["run", "samples/checkout"]);
    for (name, heading) in [
        ("arithmetic", "tests pass even when * becomes / in pay()"),
        ("returns", "no test checks what pay() returns here"),
        ("calls", "no test checks what receipt.append"),
    ] {
        shown.insert(
            format!("coverage-and-mutants/{name}"),
            card(&full.stdout, heading),
        );
    }

    let steps = coverage_steps();
    let kinds: Vec<&str> = steps.iter().map(|step| step.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["changed in", "added to"],
        "{COVERAGE_PAGE}: the tests that check the results, then the edge's"
    );
    coverage_step(dir, &steps[0]);
    let strong = llvm_cov(dir);
    assert_eq!(weak, strong, "the two sets of tests' coverage");
    for (found, hit) in [("LF", "LH"), ("FNF", "FNH")] {
        assert_eq!(lcov(&weak, found), lcov(&weak, hit), "{weak}");
    }
    shown.insert("coverage-and-mutants/llvm-cov-weak".to_owned(), weak);
    shown.insert("coverage-and-mutants/llvm-cov-strong".to_owned(), strong);
    let run = mutastic(dir, &["run", "samples/checkout"]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert_eq!(
        plain(&run.stdout).matches("✗ MISSED").count(),
        1,
        "{}",
        run.stdout
    );
    shown.insert("coverage-and-mutants/strong".to_owned(), run.stdout);

    coverage_step(dir, &steps[1]);
    let run = mutastic(dir, &["run", "samples/checkout"]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    shown.insert("coverage-and-mutants/edges".to_owned(), run.stdout);
    let listed = mutastic(
        dir,
        &["mutants", "samples/checkout", "--operators=stronger"],
    );
    assert_eq!(listed.code, Some(0), "{}", listed.stderr);
    shown.insert(
        "coverage-and-mutants/stronger-mutants".to_owned(),
        listed.stdout,
    );
    let run = mutastic(dir, &["run", "samples/checkout", "--operators=stronger"]);
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(!plain(&run.stdout).contains("MISSED"), "{}", run.stdout);
    shown.insert("coverage-and-mutants/stronger".to_owned(), run.stdout);
    check(&shown);
}

/// The coverage page's steps, in order: each block marked `changed in` or `added to`.
fn coverage_steps() -> Vec<Step> {
    let text = read(&docs().join(COVERAGE_PAGE));
    blocks(&text)
        .into_iter()
        .filter_map(|block| match block.marker {
            Some((kind, path)) if kind == "added to" || kind == "changed in" => {
                assert_eq!(path, CHECKOUT_TESTS, "{COVERAGE_PAGE} changes {path}");
                Some(Step {
                    kind,
                    path,
                    code: text[block.text].to_owned(),
                })
            }
            _ => None,
        })
        .collect()
}

/// One of the coverage page's steps, made to the checkout sample's tests: tests added go at the
/// end of the file, and each test a change shows replaces the one of its name.
fn coverage_step(work: &Path, step: &Step) {
    let path = work.join(&step.path);
    let mut source = read(&path);
    if step.kind == "added to" {
        source = format!("{}\n\n{}", source.trim_end(), step.code);
    } else {
        for test in step.code.trim_end().split("\n\n") {
            let name = test
                .strip_prefix("@Test func ")
                .and_then(|rest| rest.split('(').next())
                .unwrap_or_else(|| panic!("not a test: {test}"));
            let start = source
                .find(&format!("@Test func {name}("))
                .unwrap_or_else(|| panic!("no test {name}"));
            let end = start
                + source[start..]
                    .find("\n}\n")
                    .unwrap_or_else(|| panic!("{name} has no end"))
                + "\n}".len();
            source.replace_range(start..end, test);
        }
    }
    write(&path, &source);
}

/// What `llvm-cov` says of the checkout sample's code, as the coverage page runs it: lcov's
/// summary, which counts lines, functions and branches, and not regions, whose count changes from
/// one compiler to the next; the work directory shown as the reader's.
///
/// The tests run one at a time: LLVM's counters aren't atomic, and some lines' counts are worked
/// out by subtraction (an `if`'s other side is the function's calls less the times it was taken),
/// so two tests calling one function side by side can lose a call and show a line as missed.
fn llvm_cov(work: &Path) -> String {
    let package = work.join("samples/checkout");
    let tested = Command::new("swift")
        .args([
            "test",
            "--enable-code-coverage",
            "--no-parallel",
            "--package-path",
        ])
        .arg(&package)
        .env("TMPDIR", env!("CARGO_TARGET_TMPDIR"))
        .output()
        .unwrap_or_else(|error| panic!("swift test: {error}"));
    assert!(
        tested.status.success(),
        "{}",
        String::from_utf8_lossy(&tested.stderr)
    );
    let debug = package.join(".build/debug");
    let exported = llvm_cov_command()
        .args(["export", "-format=lcov", "-summary-only", "-instr-profile"])
        .arg(debug.join("codecov/default.profdata"))
        .arg(tests_binary(
            // Swift 6.4 on macOS makes a bundle for each test target instead.
            [
                debug.join("checkoutPackageTests.xctest"),
                debug.join("CheckoutTests.xctest"),
            ]
            .iter()
            .find(|bundle| bundle.exists())
            .unwrap_or_else(|| panic!("no test bundle in {}", debug.display())),
        ))
        .arg("-ignore-filename-regex=(\\.build|Tests)/")
        .output()
        .unwrap_or_else(|error| panic!("llvm-cov, which the Swift toolchain has: {error}"));
    assert!(
        exported.status.success(),
        "{}",
        String::from_utf8_lossy(&exported.stderr)
    );
    at_home(&String::from_utf8_lossy(&exported.stdout), work)
}

/// `llvm-cov`: on macOS Xcode's, through `xcrun`, as it isn't on `PATH` there.
fn llvm_cov_command() -> Command {
    if cfg!(target_os = "macos") {
        let mut command = Command::new("xcrun");
        command.arg("llvm-cov");
        command
    } else {
        Command::new("llvm-cov")
    }
}

/// The binary the tests are in: `bundle` itself on Linux, and the executable inside it on macOS,
/// where an `.xctest` is a bundle directory.
fn tests_binary(bundle: &Path) -> PathBuf {
    if bundle.is_dir() {
        let name = bundle
            .file_stem()
            .unwrap_or_else(|| panic!("{} has no name", bundle.display()));
        bundle.join("Contents/MacOS").join(name)
    } else {
        bundle.to_path_buf()
    }
}

/// The count lcov gives `key`, `LF:8` read as `8`.
fn lcov<'a>(summary: &'a str, key: &str) -> &'a str {
    summary
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}:")))
        .unwrap_or_else(|| panic!("no {key} in {summary}"))
}

/// The card in a run's cards whose heading has `heading`, from its heading to its `done when`.
fn card(stdout: &str, heading: &str) -> String {
    let lines: Vec<&str> = stdout.lines().collect();
    let start = lines
        .iter()
        .position(|line| plain(line).contains("✗ MISSED") && plain(line).contains(heading))
        .unwrap_or_else(|| panic!("no card {heading} in:\n{stdout}"));
    let end = lines[start..]
        .iter()
        .position(|line| plain(line).trim_start().starts_with("done when"))
        .map_or(lines.len(), |at| start + at + 1);
    format!("{}\n", lines[start..end].join("\n"))
}

/// The pricing sample's mutant of `trips`, which the results page adds: `left -= load` made
/// `left += load`, a loop that never ends.
const TRIPS_FOREVER: &str = "m20f6d56e";

/// The results page's output: the pricing sample's missed card in the brief format, then a
/// timed-out mutant in the loop the page adds, as `verify` says.
#[test]
fn the_docs_show_what_each_result_looks_like() {
    let work = work("results", &["pricing"]);
    let mut shown = BTreeMap::new();
    let brief = mutastic(work.path(), &["run", "--format=brief", "samples/pricing"]);
    assert_eq!(brief.code, Some(0), "{}{}", brief.stdout, brief.stderr);
    shown.insert("concepts/format-brief".to_owned(), brief.stdout);
    append(
        work.path(),
        PRICING_SOURCE,
        &added("concepts/results.md", PRICING_SOURCE),
    );
    append(
        work.path(),
        PRICING_TESTS,
        &added("concepts/results.md", PRICING_TESTS),
    );
    let timed_out = mutastic(work.path(), &["verify", TRIPS_FOREVER, "samples/pricing"]);
    assert_eq!(
        timed_out.code,
        Some(0),
        "{}{}",
        timed_out.stdout,
        timed_out.stderr
    );
    shown.insert("concepts/timed-out".to_owned(), timed_out.stdout);
    check(&shown);
}

/// A run's `Not covered` list, from its heading to the blank line after it.
fn not_covered(stdout: &str) -> String {
    let lines: Vec<&str> = stdout.lines().collect();
    let start = lines
        .iter()
        .position(|line| plain(line).starts_with(" Not covered"))
        .unwrap_or_else(|| panic!("no Not covered list in:\n{stdout}"));
    let end = lines[start..]
        .iter()
        .position(|line| plain(line).trim().is_empty())
        .map_or(lines.len(), |at| start + at);
    format!("{}\n", lines[start..end].join("\n"))
}

/// The equivalence sample's skipped mutants, one for each of the Swift edition's rules, by the name
/// its capture is kept under: `>` made `>=` after a guard that the sides differ, in a `?:` whose
/// sides are the same at the edge, and where the test before it decides the edge, and `>` made `!=`
/// on a `UInt`, under `--operators=all`.
const EQUIVALENT: &[(&str, &str)] = &[
    ("guarded", "m5a6a4036"),
    ("edge", "m529c0bf8"),
    ("decided", "m8729a03d"),
    ("never-negative", "m15410ef2"),
];

/// The fast-path sample's check made `>=`, which no test can catch, and why, for its ignore.
const FAST_PATH: &str = "md350bdfc";
const FAST_PATH_REASON: &str = "Differs only when the fast way and the safe way read 9 digits \
differently. That can't happen because any 9 digits fit in an Int32, so both read them exactly.";

/// The equivalent mutants page: what `explain` says of each skip, the card of a check that only
/// picks between a fast way and a safe way, and the ignore that records one as equivalent.
#[test]
fn the_docs_show_what_equivalence_skips() {
    let work = work("equivalence", &["equivalence", "fastpath"]);
    let mut shown = BTreeMap::new();
    for (rule, id) in EQUIVALENT {
        let explained = mutastic(work.path(), &["explain", id, "samples/equivalence"]);
        assert_eq!(explained.code, Some(0), "{}", explained.stderr);
        assert!(
            plain(&explained.stdout).contains("equivalent: "),
            "{id} is skipped as equivalent:\n{}",
            explained.stdout
        );
        shown.insert(format!("equivalence/{rule}"), explained.stdout);
    }
    let run = mutastic(work.path(), &["run", "samples/fastpath", "--report=none"]);
    assert!(
        plain(&run.stdout).contains("✗ 2 missed (9)"),
        "only the check's two mutants are missed:\n{}",
        run.stdout
    );
    shown.insert(
        "equivalence/fast-path-missed".to_owned(),
        missed(&run.stdout),
    );
    let reason = format!("--reason={FAST_PATH_REASON}");
    let ignore = [
        "ignore",
        FAST_PATH,
        "--as=equivalent",
        &reason,
        "samples/fastpath",
    ];
    let ignored = mutastic(work.path(), &ignore);
    assert_eq!(ignored.code, Some(0), "{}", ignored.stderr);
    shown.insert("equivalence/fast-path-ignore".to_owned(), ignored.stdout);
    check(&shown);
}

/// A run's missed cards, from the line under the `Missed` heading to the line before `Next:`.
fn missed(stdout: &str) -> String {
    let lines: Vec<&str> = stdout.lines().collect();
    let start = lines
        .iter()
        .position(|line| plain(line).trim_start().starts_with("Missed"))
        .unwrap_or_else(|| panic!("no Missed heading in:\n{stdout}"));
    let end = lines
        .iter()
        .position(|line| plain(line).trim_start().starts_with("Next:"))
        .unwrap_or(lines.len());
    let cards = lines[start + 1..end].join("\n");
    format!("{}\n", cards.trim_matches('\n'))
}

/// The error mutastic stopped with, from its `mutastic: ` line on, without the progress before.
fn stopped_with(stderr: &str) -> String {
    let at = stderr
        .lines()
        .position(|line| plain(line).starts_with("mutastic: "))
        .unwrap_or_else(|| panic!("no error: {stderr}"));
    stderr
        .lines()
        .skip(at)
        .map(|line| format!("{line}\n"))
        .collect()
}

/// `text` with the work directory, where a refusal says it looked, as a reader's project
/// directory, `/home/you/project`: the same on every machine.
fn at_home(text: &str, work: &Path) -> String {
    let real = std::fs::canonicalize(work).unwrap_or_else(|_| work.to_path_buf());
    text.replace(&real.display().to_string(), HOME)
        .replace(&work.display().to_string(), HOME)
}

/// Where the docs show the reader's project.
const HOME: &str = "/home/you/project";

/// The troubleshooting page: what doctor says, no project, a mistyped command, and tests that fail with no mutant.
#[test]
fn the_docs_show_what_troubleshooting_prints() {
    let work = work("troubleshooting", &["pricing"]);
    let mut shown = BTreeMap::new();
    // Above pricing's score, so its one miss is why the run failed.
    let held = mutastic(work.path(), &["run", "samples/pricing", "--threshold=95"]);
    assert_eq!(held.code, Some(1), "{}{}", held.stdout, held.stderr);
    let doctor = mutastic(work.path(), &["doctor", "samples/pricing"]);
    assert_eq!(doctor.code, Some(0), "{}{}", doctor.stdout, doctor.stderr);
    shown.insert("troubleshooting/doctor".into(), doctor.stdout);
    // A directory with no project in it; one that isn't there at all is no-directory.
    std::fs::create_dir_all(work.path().join("nowhere")).unwrap();
    let nowhere = mutastic(work.path(), &["run", "nowhere"]);
    assert_eq!(nowhere.code, Some(2), "{}", nowhere.stderr);
    shown.insert(
        "troubleshooting/no-project".into(),
        at_home(&nowhere.stderr, work.path()),
    );
    let mistyped = mutastic(work.path(), &["verfiy", DISCOUNT_EDGE, "samples/pricing"]);
    assert_eq!(mistyped.code, Some(2), "{}", mistyped.stderr);
    shown.insert("troubleshooting/mistyped".into(), mistyped.stderr);
    append(
        work.path(),
        PRICING_TESTS,
        &added("troubleshooting.md", PRICING_TESTS),
    );
    let red = mutastic(work.path(), &["run", "samples/pricing"]);
    assert_eq!(red.code, Some(3), "{}{}", red.stdout, red.stderr);
    shown.insert("troubleshooting/red".into(), stopped_with(&red.stderr));
    check(&shown);
}

/// The running page's formats, each a first run of a fresh copy, as the other editions show them:
/// the agent's, the concise one and the events, on one worker so the stream is the same each run.
#[test]
fn the_docs_show_what_each_format_prints() {
    let mut shown = BTreeMap::new();
    // One copy, built once: each format's run is a first run, as a fresh copy's is.
    let work = work("formats", &["pricing"]);
    for format in ["agent", "brief", "concise", "grouped", "jsonl"] {
        forget_last_runs(&work.path().join("samples/pricing"));
        let option = format!("--format={format}");
        let mut args = vec!["run", "samples/pricing", option.as_str()];
        if format == "jsonl" {
            args.push("--workers=1");
        }
        let run = mutastic(work.path(), &args);
        assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
        shown.insert(format!("running/format-{format}"), run.stdout);
    }
    check(&shown);
}

/// Takes away a sample's kept runs, so its next run is a first run, as a fresh copy's is, with its
/// build still warm.
fn forget_last_runs(sample: &Path) {
    let kept = sample.join(".build/mutastic");
    std::fs::remove_file(kept.join("last-run.tsv")).ok();
    std::fs::remove_dir_all(kept.join("last-runs")).ok();
}

/// The courier sample's run on one worker, with `progress` and the heartbeat's seconds if given: its
/// stderr, where the progress goes.
fn courier_progress(work: &Path, progress: &str, heartbeat: Option<&str>) -> String {
    forget_last_runs(&work.join("samples/courier"));
    let mut command = common::mutastic();
    command
        .args(["run", "samples/courier", "--workers=1"])
        .arg(format!("--progress={progress}"))
        .current_dir(work)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .env("MUTASTIC_FORMAT", "concise")
        .env("FORCE_COLOR", "1")
        .env_remove("NO_COLOR")
        .env_remove("MUTASTIC_AGENT")
        .env_remove("MUTASTIC_HEARTBEAT")
        .env_remove("CLAUDECODE")
        // As at a person's terminal: on GitHub Actions a run adds its annotations to stderr.
        .env_remove("GITHUB_ACTIONS")
        .env_remove("GITHUB_STEP_SUMMARY");
    if let Some(seconds) = heartbeat {
        command.env("MUTASTIC_HEARTBEAT", seconds);
    }
    let output = command.output().unwrap_or_else(|error| panic!("{error}"));
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    stderr
}

/// The terminal as it stood at the last frame the live block drew with a worker marked `SLOW`:
/// every permanent line so far, then that frame's block. Each write is a frame, between the
/// synchronized output's marks: what clears the last block, any permanent lines, then the block,
/// drawn with wrapping off.
fn screen_at_slow(stderr: &str) -> String {
    let clearing = regex::Regex::new(r"\r\x1b\[2K|\x1b\[1A\x1b\[2K|\x1b\]9;4;[^\x1b]*\x1b\\")
        .unwrap_or_else(|error| panic!("{error}"));
    let mut lines = String::new();
    let mut screen = None;
    for frame in stderr.split("\x1b[?2026h") {
        let frame = frame.replace("\x1b[?2026l", "");
        let (said, block) = match frame.split_once("\x1b[?7l") {
            Some((said, rest)) => (said, rest.split("\x1b[?7h").next()),
            None => (frame.as_str(), None),
        };
        lines.push_str(&clearing.replace_all(said, ""));
        if let Some(block) = block.filter(|block| block.contains("SLOW")) {
            screen = Some(format!("{lines}{block}\n"));
        }
    }
    screen.unwrap_or_else(|| panic!("a frame with a worker marked SLOW in:\n{stderr}"))
}

/// What a long run says while it works, on the courier sample: at a terminal, the live block as a
/// mutant runs past what its test took; in a log, from the first file's line on, the heartbeat that
/// fills the silence while that mutant runs. The slow mutant's file, `Signature.swift`, runs second,
/// after `Postage.swift`'s line, and has one other mutant that runs: whichever runs first, the
/// slow one's seven and a half seconds hold the sixth and a half after that line, so the heartbeat
/// comes inside it, at the same count on every machine. Only the first is kept.
#[test]
fn the_docs_show_what_a_long_run_prints() {
    let work = work("progress", &["courier"]);
    let mut shown = BTreeMap::new();
    let live = courier_progress(work.path(), "bar", None);
    shown.insert("running/run-live".to_owned(), screen_at_slow(&live));
    let log = courier_progress(work.path(), "counter", Some("6.5"));
    let first_file = log
        .lines()
        .position(|line| plain(line).starts_with(" ❯"))
        .unwrap_or_else(|| panic!("a file's line in:\n{log}"));
    // The first heartbeat where it comes; how many follow it is the machine's speed.
    let mut beaten = false;
    let from: String = log
        .split_inclusive('\n')
        .skip(first_file)
        .filter(|line| {
            let beat = plain(line).starts_with("mutants   [");
            let kept = !(beat && beaten);
            beaten |= beat;
            kept
        })
        .collect();
    assert!(
        plain(&from)
            .lines()
            .any(|line| line.starts_with("mutants   [")),
        "a heartbeat while the slow mutant runs: {from}"
    );
    // What it printed, in full, shown when the capture differs: its timing is the machine's.
    println!("{}", plain(&log));
    shown.insert("running/run-log".to_owned(), from);
    check(&shown);
}

/// The pricing sample's caught mutant: `total >= 100` always false in `Pricing.discount`.
const CAUGHT: &str = "m8dfdbb10";

/// What `explain` says of a mutant the tests catch: a card that says so, with no help or test.
#[test]
fn the_docs_show_what_explain_says_of_a_caught_mutant() {
    let work = work("explain-caught", &["pricing"]);
    let explained = mutastic(work.path(), &["explain", CAUGHT, "samples/pricing"]);
    assert_eq!(explained.code, Some(0), "{}", explained.stderr);
    check(&BTreeMap::from([(
        "running/explain-caught".to_owned(),
        explained.stdout,
    )]));
}

/// The errors page: a mistake on the command line or in mutastic.yaml, each with the command it
/// was close to.
#[test]
fn the_docs_show_what_the_errors_print() {
    let work = work("errors", &["pricing"]);
    let mut shown = BTreeMap::new();
    let cases: [(&str, &[&str]); 4] = [
        (
            "unknown-option",
            &["run", "samples/pricing", "--formt=agent"],
        ),
        ("option-value", &["run", "samples/pricing", "--format=agnt"]),
        ("unknown-id", &["verify", "m86f9a31e", "samples/pricing"]),
        ("no-directory", &["run", "samples/pricing/nosuch"]),
    ];
    for (name, args) in cases {
        let ran = mutastic(work.path(), args);
        assert_eq!(ran.code, Some(2), "{name}: {}", ran.stderr);
        shown.insert(
            format!("errors/{name}"),
            at_home(&stopped_with(&ran.stderr), work.path()),
        );
    }
    // A mistake in mutastic.yaml, in a copy of its own so the cases above read none: the same
    // file as the other editions' errors-config capture.
    let configured = self::work("errors-config", &["pricing"]);
    std::fs::write(
        configured.path().join("samples/pricing/mutastic.yaml"),
        "operators:\n  - defaults\n  - -strem\n",
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let ran = mutastic(configured.path(), &["run", "samples/pricing"]);
    assert_eq!(ran.code, Some(2), "config: {}", ran.stderr);
    shown.insert(
        "errors/config".to_owned(),
        at_home(&stopped_with(&ran.stderr), configured.path()),
    );
    check(&shown);
}

/// The operator families, each a page under `docs/operators/`, by its page's name.
const FAMILIES: &[&str] = &[
    "conditions",
    "arithmetic",
    "returns",
    "calls",
    "arguments",
    "library",
    "iterators",
    "options",
];

/// The `mutastic mutants` command an operator page shows, as its words after `mutastic`: a line
/// that ends in ` \` goes on on the next, as in a shell.
fn listing_of(family: &str) -> Vec<String> {
    let text = read(&docs().join(format!("operators/{family}.md")));
    let mut lines = text
        .lines()
        .skip_while(|line| !line.starts_with("mutastic mutants samples/operators "));
    let mut words = Vec::new();
    for line in lines.by_ref() {
        let (line, goes_on) = match line.strip_suffix(" \\") {
            Some(line) => (line, true),
            None => (line, false),
        };
        words.extend(line.split_whitespace().map(str::to_owned));
        if !goes_on {
            break;
        }
    }
    assert!(
        !words.is_empty(),
        "operators/{family}.md shows no mutants line"
    );
    words.into_iter().skip(1).collect()
}

/// Each operator page's list of mutants: the command it shows, run on the operators sample.
#[test]
fn the_docs_show_what_the_operators_make() {
    let work = work("operators", &["operators"]);
    let mut shown = BTreeMap::new();
    for family in FAMILIES {
        let words = listing_of(family);
        let args: Vec<&str> = words.iter().map(String::as_str).collect();
        let listed = mutastic(work.path(), &args);
        assert_eq!(listed.code, Some(0), "{family}: {}", listed.stderr);
        shown.insert(format!("operators/{family}"), listed.stdout);
    }
    check(&shown);
}

/// Every operator a family's page lists is in its listing, and every operator the edition has is
/// on one page.
#[test]
fn every_operator_has_its_family_on_its_page() {
    let mut listed = BTreeSet::new();
    for family in FAMILIES {
        let words = listing_of(family);
        let operators: Vec<&str> = words
            .iter()
            .filter_map(|word| word.strip_prefix("--operators="))
            .collect();
        assert!(
            !operators.is_empty(),
            "operators/{family}.md names no operators"
        );
        listed.extend(
            operators
                .iter()
                .flat_map(|given| given.split(','))
                .map(str::to_owned),
        );
    }
    let every: BTreeSet<String> = mutastic_swift::run::edition::OPERATORS
        .iter()
        .map(|op| (*op).to_owned())
        .collect();
    assert_eq!(listed, every);
}

/// Each output block on a page is its capture without colour, and each capture is shown.
#[test]
fn every_page_shows_its_capture() {
    let mut wrong = Vec::new();
    let mut used = BTreeSet::new();
    for page in pages() {
        let mut text = read(&page);
        let mut changed = false;
        for block in blocks(&text).into_iter().rev() {
            let Some((kind, name)) = &block.marker else {
                continue;
            };
            if kind != "output" {
                continue;
            }
            used.insert(name.clone());
            let file = docs().join("output").join(format!("{name}.ansi"));
            let Ok(kept) = std::fs::read_to_string(&file) else {
                wrong.push(format!("{}: no docs/output/{name}.ansi", page.display()));
                continue;
            };
            let want = plain(&kept);
            if steady(&text[block.text.clone()]) == steady(&want) {
                continue;
            }
            if writing() {
                text.replace_range(block.text, &want);
                changed = true;
            } else {
                wrong.push(format!(
                    "{}: its copy of {name} isn't what's kept",
                    page.display()
                ));
            }
        }
        if changed {
            write(&page, &text);
        }
    }
    // The commands' captures are shown on the site's command pages, not here.
    let kept = captures(&docs().join("output"), "");
    for name in kept
        .difference(&used)
        .filter(|name| !name.starts_with("commands/"))
    {
        wrong.push(format!("docs/output/{name}.ansi is on no page"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every capture's name under `dir`: `operators/conditions`.
fn captures(dir: &Path, under: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(dir.join(under)).unwrap_or_else(|error| panic!("{error}")) {
        let entry = entry.unwrap_or_else(|error| panic!("{error}"));
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if under.is_empty() {
            name.clone()
        } else {
            format!("{under}/{name}")
        };
        if entry.path().is_dir() {
            found.extend(captures(dir, &path));
        } else if let Some(stem) = path.strip_suffix(".ansi") {
            found.insert(stem.to_owned());
        }
    }
    found
}

/// A heading's anchor, as GitHub and the docs site make it.
fn anchor(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

fn anchors(text: &str) -> BTreeSet<String> {
    let mut fenced = false;
    let mut found = BTreeSet::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced && line.starts_with('#') {
            found.insert(anchor(line.trim_start_matches('#')));
        }
    }
    found
}

/// Every link a card gives to an operator's docs lands on its section.
#[test]
fn every_operator_links_to_its_section() {
    let base = format!("{}operators/", <Swift as Reporting>::DOCS);
    let mut broken = Vec::new();
    for operator in mutastic_swift::run::edition::OPERATORS {
        let Some(url) = <Swift as Reporting>::operator_url(operator) else {
            broken.push(format!("{operator}: no link"));
            continue;
        };
        let Some((page, fragment)) = url
            .strip_prefix(&base)
            .and_then(|rest| rest.split_once("/#"))
        else {
            broken.push(format!("{operator}: {url} isn't under {base}"));
            continue;
        };
        let file = docs().join(format!("operators/{page}.md"));
        if !file.is_file() || !anchors(&read(&file)).contains(fragment) {
            broken.push(format!("{operator}: {url} (no such section)"));
        }
    }
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

/// Every operator's section says how to write the test that catches its mutants, as the other
/// editions' do: a SARIF rule's help is the link to it.
#[test]
fn every_operator_says_the_test_that_catches_it() {
    let base = format!("{}operators/", <Swift as Reporting>::DOCS);
    let mut missing = Vec::new();
    for operator in mutastic_swift::run::edition::OPERATORS {
        let url = <Swift as Reporting>::operator_url(operator).unwrap_or_default();
        let Some((page, fragment)) = url
            .strip_prefix(&base)
            .and_then(|rest| rest.split_once("/#"))
        else {
            missing.push(format!("{operator}: no section"));
            continue;
        };
        let text = read(&docs().join(format!("operators/{page}.md")));
        let section: Vec<&str> = text
            .lines()
            .skip_while(|line| {
                !(line.starts_with("## ") && anchor(line.trim_start_matches('#')) == fragment)
            })
            .skip(1)
            .take_while(|line| !line.starts_with("## "))
            .collect();
        if !section
            .iter()
            .any(|line| line.starts_with("**The test that catches it:** "))
        {
            missing.push(format!("{operator}: operators/{page}.md#{fragment}"));
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn every_link_between_pages_resolves() {
    let mut broken = Vec::new();
    for page in pages() {
        let text = read(&page);
        let mut rest = text.as_str();
        while let Some(at) = rest.find("](") {
            rest = &rest[at + 2..];
            let target = &rest[..rest.find(')').unwrap_or(rest.len())];
            if target.starts_with("http") || target.starts_with("mailto:") {
                continue;
            }
            let (path, fragment) = target.split_once('#').unwrap_or((target, ""));
            let file = match (path.is_empty(), page.parent()) {
                (true, _) | (false, None) => page.clone(),
                (false, Some(dir)) => dir.join(path),
            };
            if !file.exists() {
                broken.push(format!("{}: {target}", page.display()));
            } else if !fragment.is_empty()
                && file.extension().is_some_and(|e| e == "md")
                && !anchors(&read(&file)).contains(fragment)
            {
                broken.push(format!("{}: {target} (no such heading)", page.display()));
            }
        }
    }
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

/// `docs/commands.json`, which the docs site writes a page for each command from, and
/// `docs/reference/commands.md`, the same for GitHub, are the parser's declarations.
#[test]
fn the_commands_reference_is_the_parsers_declarations() {
    let wanted = [
        ("commands.json", mutastic_core::commands::json::<Swift>()),
        (
            "reference/commands.md",
            mutastic_core::commands::markdown::<Swift>(),
        ),
    ];
    for (name, text) in wanted {
        let file = docs().join(name);
        let kept = std::fs::read_to_string(&file).unwrap_or_default();
        if kept == text {
            continue;
        }
        assert!(
            writing(),
            "docs/{name} isn't the declarations: MUTASTIC_DOCS_WRITE=1 cargo test --test docs"
        );
        write(&file, &text);
    }
}

/// The only Swift a page shows is code it adds to the pricing sample or changes in it, which a
/// section here builds and runs: a test, or the test-first pages' code; a test the coverage page
/// adds to the checkout sample or changes in it; or a part of the arid, suggestions or checkout
/// sample, word for word, which a section runs.
#[test]
fn every_swift_block_is_run() {
    for page in pages() {
        let text = read(&page);
        for block in blocks(&text) {
            let runs = block.marker.as_ref().is_some_and(|(kind, path)| {
                (kind == "added to" || kind == "changed in")
                    && [PRICING_TESTS, PRICING_SOURCE, CHECKOUT_TESTS].contains(&path.as_str())
            });
            let quoted = block.marker.as_ref().is_some_and(|(kind, path)| {
                kind == "from"
                    && QUOTED_SAMPLES.iter().any(|sample| path.starts_with(sample))
                    && read(&root().join(path)).contains(&text[block.text.clone()])
            });
            assert!(
                block.language != "swift" || runs || quoted,
                "{}: a Swift block needs <!-- added to: … --> or <!-- changed in: … --> naming the \
                 pricing sample's tests or source or the checkout sample's tests, where a section \
                 runs it, or <!-- from: … --> naming the file of a sample a section runs \
                 ({QUOTED_SAMPLES:?}) it's part of, word for word",
                page.display()
            );
        }
    }
}

/// The samples a page may quote from, word for word: a section here runs each of them.
const QUOTED_SAMPLES: &[&str] = &[
    "samples/arid/",
    "samples/suggestions/",
    "samples/checkout/",
    "samples/equivalence/",
    "samples/fastpath/",
];

/// The sample's source, which the test-first pages' code changes.
const PRICING_SOURCE: &str = "samples/pricing/Sources/Pricing/Pricing.swift";

/// One step of a test-first page: a block it adds to a sample's file, or a function it changes.
struct Step {
    kind: String,
    path: String,
    code: String,
}

/// A test-first page's code, in order: each block marked `added to` or `changed in`.
fn cycle_steps(page: &str) -> Vec<Step> {
    let text = read(&docs().join(page));
    blocks(&text)
        .into_iter()
        .filter_map(|block| {
            let (kind, path) = block.marker?;
            (kind == "added to" || kind == "changed in").then(|| Step {
                kind,
                path,
                code: text[block.text].to_owned(),
            })
        })
        .collect()
}

/// `code` indented one level, as a member of a type is: two spaces.
fn indented(code: &str) -> String {
    code.lines()
        .map(|line| match line {
            "" => "\n".to_owned(),
            _ => format!("  {line}\n"),
        })
        .collect()
}

/// A step made to the sample in `work` as its page says: a test at the end of the tests, other
/// code at the end of `struct Pricing`, and a change in place of the function it names, from the
/// blank line before it to its closing brace.
fn take_step(work: &Path, step: &Step) {
    assert!(
        step.path == PRICING_TESTS || step.path == PRICING_SOURCE,
        "a test-first page changes {}",
        step.path
    );
    let path = work.join(&step.path);
    let source = read(&path);
    let changed = if step.kind == "changed in" {
        let signature = step
            .code
            .lines()
            .find(|line| line.starts_with("public func "))
            .unwrap_or_else(|| panic!("a change names no function: {}", step.code));
        let name = signature.split('(').next().unwrap_or(signature);
        let at = source
            .find(&format!("  {name}("))
            .unwrap_or_else(|| panic!("{} has no {name}", step.path));
        let start = source[..at].rfind("\n\n").map_or(0, |blank| blank + 2);
        let end = at
            + source[at..]
                .find("\n  }\n")
                .unwrap_or_else(|| panic!("{name} has no end"))
            + "\n  }\n".len();
        format!(
            "{}{}{}",
            &source[..start],
            indented(&step.code),
            &source[end..]
        )
    } else if step.path == PRICING_TESTS {
        format!("{}\n\n{}", source.trim_end(), step.code)
    } else {
        let close = source
            .trim_end()
            .rfind('}')
            .unwrap_or_else(|| panic!("no type's end"));
        format!(
            "{}\n\n{}}}\n",
            source[..close].trim_end(),
            indented(&step.code)
        )
    };
    write(&path, &changed);
}

/// `git` in `work`, its commits dated and signed the same on every machine, so the gate's base
/// and its short hash are what the pages show.
fn git(work: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(work)
        .env("GIT_AUTHOR_NAME", "A Reader")
        .env("GIT_AUTHOR_EMAIL", "reader@example.com")
        .env("GIT_COMMITTER_NAME", "A Reader")
        .env("GIT_COMMITTER_EMAIL", "reader@example.com")
        .env("GIT_AUTHOR_DATE", "2026-12-01T09:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-12-01T09:00:00Z")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(status.success(), "git {args:?}");
}

fn commit(work: &Path, message: &str) {
    git(work, &["add", "-A"]);
    git(work, &["commit", "-q", "-m", message]);
}

/// The ids a run's card says to verify: `mutastic verify m1,m2 samples/pricing`.
fn ids_to_verify(run: &str) -> String {
    let plain = plain(run);
    let after = plain
        .split("mutastic verify ")
        .nth(1)
        .unwrap_or_else(|| panic!("no verify in {plain}"));
    after
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// Holds `page`'s `count`th `mutastic verify` command, from 0, to the ids a run printed; writing,
/// it's made so.
fn page_verifies(page: &str, count: usize, ids: &str) {
    let path = docs().join(page);
    let text = read(&path);
    let want = format!("mutastic verify {ids} samples/pricing");
    let mut seen = 0;
    let mut out = String::new();
    let mut right = true;
    for line in text.split_inclusive('\n') {
        if line.starts_with("mutastic verify ") && line.trim_end().ends_with(" samples/pricing") {
            if seen == count && line.trim_end() != want {
                right = false;
                out.push_str(&format!("{want}\n"));
                seen += 1;
                continue;
            }
            seen += 1;
        }
        out.push_str(line);
    }
    if right {
        return;
    }
    assert!(
        writing(),
        "{page}'s verify should be `{want}`: MUTASTIC_DOCS_WRITE=1 cargo test --test docs"
    );
    write(&path, &out);
}

/// `mutastic` as an agent's plugin runs it from a hook: the hook's input, a session, on stdin, and
/// no colour, as a hook's output is read by the agent, not a terminal.
fn hooked(work: &Path, args: &[&str]) -> Ran {
    use std::io::Write as _;
    let mut child = common::mutastic()
        .args(args)
        .current_dir(work)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .env("NO_COLOR", "1")
        .env_remove("FORCE_COLOR")
        .env_remove("MUTASTIC_AGENT")
        .env_remove("CLAUDECODE")
        .env(NO_HEARTBEAT.0, NO_HEARTBEAT.1)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("{error}"));
    child
        .stdin
        .take()
        .unwrap_or_else(|| panic!("no stdin"))
        .write_all(br#"{"session_id":"docs"}"#)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = child
        .wait_with_output()
        .unwrap_or_else(|error| panic!("{error}"));
    Ran {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// What a command said, its output or, for a refusal, its error from the `mutastic` line on.
fn said(ran: &Ran) -> String {
    if ran.stdout.trim().is_empty() {
        ran.stderr.clone()
    } else {
        ran.stdout.clone()
    }
}

/// The test-first pages' cycles, worked on a copy of the sample in a repository of its own: the
/// first page's cycle, an agent's gate around it, then the refactor page's two cycles and its
/// refactor. Each page's code is taken as written, and each command's output kept.
#[test]
fn the_docs_show_what_working_test_first_prints() {
    let work = work("test-first", &["pricing"]);
    let dir = work.path();
    write(&dir.join(".gitignore"), ".build/\n");
    git(dir, &["init", "-q", "-b", "main"]);
    commit(dir, "pricing");
    let mut shown = BTreeMap::new();
    first_cycle(dir, &mut shown);
    commit(dir, "loyalty credit");
    refactor_cycles(dir, &mut shown);
    check(&shown);
}

/// `test-first.md`'s cycle, with an agent's gate open around it: `test-first-agent.md` shows what
/// the agent sees at each of its steps.
fn first_cycle(dir: &Path, shown: &mut BTreeMap<String, String>) {
    let run = |args: &[&str]| mutastic(dir, args);
    let open = hooked(dir, &["gate", "open", "samples/pricing", "--hook=claude"]);
    assert_eq!(open.code, Some(0), "{}{}", open.stdout, open.stderr);
    assert!(open.stdout.contains("gated from"), "{}", open.stdout);
    shown.insert("test-first-agent/open".to_owned(), open.stdout);
    let steps = cycle_steps("test-first.md");
    assert_eq!(steps.len(), 4, "test-first.md's steps");
    take_step(dir, &steps[0]);
    take_step(dir, &steps[1]);
    let red = run(&["run", "samples/pricing"]);
    assert_ne!(red.code, Some(0), "{}", red.stdout);
    shown.insert("test-first/red".to_owned(), stopped_with(&red.stderr));
    take_step(dir, &steps[2]);
    let cycle = run(&["run", "samples/pricing", "--since=HEAD"]);
    let ids = ids_to_verify(&cycle.stdout);
    shown.insert("test-first/run".to_owned(), cycle.stdout);
    let agent = run(&["run", "samples/pricing", "--since=HEAD", "--format=agent"]);
    shown.insert("test-first-agent/run".to_owned(), agent.stdout);
    page_verifies("test-first.md", 0, &ids);
    page_verifies("test-first-agent.md", 0, &ids);
    take_step(dir, &steps[3]);
    let verify = run(&["verify", &ids, "samples/pricing"]);
    assert_eq!(verify.code, Some(0), "{}{}", verify.stdout, verify.stderr);
    shown.insert("test-first/verify".to_owned(), verify.stdout);
    let gated = run(&["gate", "check", "samples/pricing"]);
    assert_eq!(
        gated.code,
        Some(0),
        "{}{}{}",
        gated.stdout,
        gated.stderr,
        gate_state(&dir.join("samples/pricing"))
    );
    shown.insert("test-first-agent/check".to_owned(), said(&gated));
    turning_a_test_off_is_sent_back(dir);
    taking_a_test_away_is_sent_back(dir);
    let again = run(&["run", "samples/pricing", "--since=HEAD"]);
    assert_eq!(again.code, Some(0), "{}{}", again.stdout, again.stderr);
    shown.insert("test-first/again".to_owned(), again.stdout);
    let close = run(&["gate", "close", "samples/pricing"]);
    assert_eq!(close.code, Some(0), "{}{}", close.stdout, close.stderr);
}

/// The gate the agent passed doesn't pass once it turns a test off: SwiftPM still lists the test.
fn turning_a_test_off_is_sent_back(dir: &Path) {
    let tests = dir.join("samples/pricing/Tests/PricingTests/PricingTests.swift");
    let before = std::fs::read_to_string(&tests).expect("the sample's tests");
    assert!(before.contains("@Test func "), "{before}");
    let off = before.replacen("@Test func ", "@Test(.disabled(\"later\")) func ", 1);
    std::fs::write(&tests, off).expect("a sample to write to");
    let check = mutastic(dir, &["gate", "check", "samples/pricing"]);
    std::fs::write(&tests, before).expect("a sample to write to");
    assert_ne!(check.code, Some(0), "{}{}", check.stdout, check.stderr);
    assert!(said(&check).contains("fewer tests"), "{}", said(&check));
}

/// Nor does it once the agent takes a test away behind others it added: the count went up, and the
/// gate names the test. One it only renamed is known by its body.
fn taking_a_test_away_is_sent_back(dir: &Path) {
    let tests = dir.join("samples/pricing/Tests/PricingTests/PricingTests.swift");
    let before = std::fs::read_to_string(&tests).expect("the sample's tests");
    let check_with = |source: String| {
        std::fs::write(&tests, source).expect("a sample to write to");
        let check = mutastic(dir, &["gate", "check", "samples/pricing"]);
        std::fs::write(&tests, &before).expect("a sample to write to");
        check
    };
    let at = before.find("@Test func ").expect("a test") + "@Test func ".len();
    let name = before[at..].split('(').next().expect("its name");
    let named = format!("func {name}(");
    let renamed = check_with(before.replacen(&named, "func givenAnotherName(", 1));
    assert_eq!(renamed.code, Some(0), "{}", said(&renamed));
    let added = "\n@Test func addedOne() { #expect(1 + 1 == 2) }\n\
                 @Test func addedTwo() { #expect(2 + 2 == 4) }\n";
    let taken = before.replacen(&format!("@Test {named}"), &format!("private {named}"), 1);
    let gone = check_with(taken + added);
    assert_ne!(gone.code, Some(0), "{}{}", gone.stdout, gone.stderr);
    let told = said(&gone);
    assert!(told.contains("since taken away"), "{told}");
    assert!(told.contains(name), "{told}");
}

/// What a gate check that failed left in the package's work directory, for mutastic-swift#146: on
/// Linux CI the first check now and then saw no test reach any mutant the cycle's run had seen
/// reached. Whether the copy held the arms and the recording runtime, the test binary's and each
/// object's age beside its sources', what each test's coverage file recorded, and what the tests
/// record when run again tell a stale build from a recording that was lost.
fn gate_state(package: &Path) -> String {
    let mut said = String::from("\nwhat the check left, for mutastic-swift#146:\n");
    for script in [
        "cat .build/mutastic/gate.properties",
        "grep -c '__mutastic.on' .build/mutastic/copy/Sources/Pricing/Pricing.swift",
        "grep -n 'count =' .build/mutastic/copy/Sources/Pricing/__mutastic.swift",
        "ls -la --full-time .build/mutastic/copy/Sources/Pricing .build/mutastic/copy/.build/debug",
        "for f in .build/mutastic/coverage/*.cov; do echo \"$f: $(head -c 300 \"$f\")\"; done",
        "ls -laR .build/mutastic/runs | head -40",
        "stat -L -c '%y %s %n' .build/mutastic/copy/.build/debug/*.xctest",
        "ls -la --full-time .build/mutastic/copy/.build/debug/Pricing.build",
        "grep -a -c MUTASTIC_RECORD .build/mutastic/copy/.build/debug/*.xctest",
        AGAIN,
    ] {
        let ran = Command::new("sh")
            .args(["-c", script])
            .current_dir(package)
            .output()
            .unwrap_or_else(|error| panic!("{error}"));
        said.push_str(&format!(
            "$ {script}\n{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        ));
    }
    said
}

/// The copy's tests run again as the coverage pass runs them, recording, after the check: how many
/// each library started and what they recorded. Tests that start and record now ran a build that
/// was fine, so the check's recording was lost; tests that start and record nothing ran a build
/// whose arms aren't live.
const AGAIN: &str = r#"again=$PWD/.build/mutastic/again; mkdir -p "$again"; cd .build/mutastic/copy
for bundle in .build/debug/*.xctest; do
  MUTASTIC_RECORD="$again/swift-testing.cov" "$bundle" --testing-library swift-testing \
    --event-stream-output-path "$again/events.jsonl" --event-stream-version 0 >/dev/null 2>&1
  echo "swift-testing: exit $?, $(grep -c testStarted "$again/events.jsonl") started"
  MUTASTIC_RECORD="$again/xctest.cov" "$bundle" > "$again/xctest.txt" 2>&1
  echo "xctest: exit $?, $(grep -c "Test Case .* started" "$again/xctest.txt") started"
done
for f in "$again"/*.cov; do echo "$f: $(head -c 300 "$f")"; done"#;

/// `test-first-refactor.md`: a cycle for each new tier, then the refactor, before and after.
fn refactor_cycles(dir: &Path, shown: &mut BTreeMap<String, String>) {
    let run = |args: &[&str]| mutastic(dir, args);
    let steps = cycle_steps("test-first-refactor.md");
    assert_eq!(steps.len(), 7, "test-first-refactor.md's steps");
    for (tier, cycle_steps, verifying) in [("100", &steps[0..3], 0), ("250", &steps[3..6], 1)] {
        take_step(dir, &cycle_steps[0]);
        let red = run(&["run", "samples/pricing"]);
        assert_ne!(red.code, Some(0), "{}", red.stdout);
        shown.insert(
            format!("test-first-refactor/red-{tier}"),
            stopped_with(&red.stderr),
        );
        take_step(dir, &cycle_steps[1]);
        let cycle = run(&["run", "samples/pricing", "--since=HEAD"]);
        let ids = ids_to_verify(&cycle.stdout);
        shown.insert(format!("test-first-refactor/run-{tier}"), cycle.stdout);
        page_verifies("test-first-refactor.md", verifying, &ids);
        take_step(dir, &cycle_steps[2]);
        let verify = run(&["verify", &ids, "samples/pricing"]);
        assert_eq!(verify.code, Some(0), "{}{}", verify.stdout, verify.stderr);
        shown.insert(format!("test-first-refactor/verify-{tier}"), verify.stdout);
        if tier == "100" {
            commit(dir, "loyalty credit from 100");
        }
    }
    let before = run(&["run", "samples/pricing", "--since=HEAD"]);
    assert_eq!(before.code, Some(0), "{}{}", before.stdout, before.stderr);
    shown.insert("test-first-refactor/before".to_owned(), before.stdout);
    take_step(dir, &steps[6]);
    let after = run(&["run", "samples/pricing", "--since=HEAD"]);
    assert_eq!(after.code, Some(0), "{}{}", after.stdout, after.stderr);
    shown.insert("test-first-refactor/after".to_owned(), after.stdout);
}

/// The recorded agent session on test-first-agent.md, `docs/sessions/test-first-agent.json`, which
/// the docs site shows step by step. A recording isn't run again, but it's held to being the
/// session the page says: the page's prompt, the run it describes, every call answered, the
/// gate's open and verdict, and the cards the page's Mutate step shows, by their ids.
#[test]
fn the_recorded_session_is_the_one_the_page_describes() {
    let page = read(&docs().join("test-first-agent.md"));
    let session = recorded_session();
    let steps = session["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("no steps"));
    let said = |at: usize| steps[at]["text"].as_str().unwrap_or_default().to_owned();
    let prompt = page
        .lines()
        .find_map(|line| line.strip_prefix("> **Your prompt:** "))
        .unwrap_or_else(|| panic!("test-first-agent.md has no prompt"));
    assert_eq!(
        (steps[0]["kind"].as_str(), said(0).as_str()),
        (Some("prompt"), prompt)
    );
    let joined = page.split_whitespace().collect::<Vec<_>>().join(" ");
    for words in described(&session) {
        assert!(joined.contains(&words), "the page doesn't say {words}");
    }
    assert!(said(1).starts_with("mutastic gate: this task is gated"));
    let last = steps.len() - 1;
    assert_eq!(steps[last]["event"].as_str(), Some("Stop"));
    assert!(
        said(last).contains("mutastic gate: passed"),
        "{}",
        said(last)
    );
    let ids = |results: bool| -> BTreeSet<String> {
        steps
            .iter()
            .filter(|step| step["id"].is_string() && (step["kind"] == "result") == results)
            .map(|step| step["id"].to_string())
            .collect()
    };
    assert_eq!(
        ids(false),
        ids(true),
        "every call answered, every answer a call's"
    );
    let everything = steps
        .iter()
        .map(|step| step["text"].to_string())
        .collect::<String>();
    for id in cards_on_mutate() {
        assert!(everything.contains(&id), "the session has no card for {id}");
    }
}

fn recorded_session() -> serde_json::Value {
    let file = docs().join("sessions/test-first-agent.json");
    serde_json::from_str(&read(&file)).unwrap_or_else(|error| panic!("{error}"))
}

/// What the page says of the session: when, with what, and what it cost.
fn described(session: &serde_json::Value) -> [String; 3] {
    let field = |name: &str| session[name].to_string().trim_matches('"').to_owned();
    [
        format!(
            "**Recorded** {}, with {}",
            field("recorded"),
            field("agent")
        ),
        format!("the model `{}`", field("model")),
        format!(
            "**Cost** ${}, in {} turns and {} seconds",
            field("costUsd"),
            field("turns"),
            field("seconds")
        ),
    ]
}

/// The mutant ids in the capture the page's Mutate step shows.
fn cards_on_mutate() -> BTreeSet<String> {
    let run = plain(&read(&docs().join("output/test-first-agent/run.ansi")));
    let cards = run
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| word.len() == 9 && word.starts_with('m'))
        .filter(|word| word[1..].chars().all(|c| c.is_ascii_hexdigit()))
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    assert_eq!(cards.len(), 3, "the ids Mutate shows: {cards:?}");
    cards
}
