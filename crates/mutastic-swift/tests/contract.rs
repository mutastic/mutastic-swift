//! The Swift edition keeps the editions' contract, `mutastic.contract/v1`, which lives in the Java
//! repository (`docs/public/contract/v1.json` in mutastic/mutastic): its command line, its help's
//! layout, the error code and exit code of each error case, the human summary's rows, the agent
//! format's lines, the events' key paths and order, the events and mutation.json against their
//! schemas, mutation.json's key paths, twins, what keeps an id, and the arid rules this edition has, by id. Each is found by running the built binary on a copy of
//! `samples/pricing`, as a person does, and compared with the contract. A difference the contract
//! doesn't record fails, naming the item and what to do; so does a recorded one that has gone, so
//! the list only shrinks for real. These are mutastic-rs's checks (its `tests/contract.rs`), run on
//! this edition with its binding, `editions.swift`.
//!
//! The contract is the one at the commit the newest pin in `contract/pins` names, the one furthest
//! along the Java repository's main, fetched once and kept under the target directory: each pull
//! request adds a pin of its own, so none conflicts with another's (`contract/README.md`).
//! `MUTASTIC_CONTRACT` names a file to check against instead: a working copy while a change to the
//! contract is being written.
#![cfg(any(target_os = "linux", target_os = "macos"))]
#![allow(
    clippy::unwrap_used,
    reason = "a helper here asserts as the tests it serves do: a value that isn't there fails the test"
)]

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use mutastic_core::config::Configuring;
use mutastic_swift::run::edition::Swift;
use regex::Regex;
use serde_json::Value;
use sha2::Digest;

const EDITION: &str = "swift";

/// The pricing sample's missed mutant: `>=` made `>` in `discount`.
const ID: &str = "m86f9a31d";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Where the contract lives: the Java repository, and the file in it.
fn source() -> Value {
    let file = repository().join("contract/source.json");
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

/// Each pin in `contract/pins`, by file name: a pull request adds its own, so no two change the
/// same line.
fn pins() -> BTreeMap<String, String> {
    std::fs::read_dir(repository().join("contract/pins"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&path).unwrap())
        })
        .collect()
}

/// A pin's place on the Java repository's main, or what's wrong with it.
fn placed(name: &str, text: &str) -> Result<((u64, String), String), String> {
    let full_commit = Regex::new("^[0-9a-f]{40}$").unwrap();
    let utc_date = Regex::new(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$").unwrap();
    let pin: Value = serde_json::from_str(text)
        .map_err(|error| format!("contract/pins/{name} isn't JSON: {error}"))?;
    let commit = pin["commit"].as_str().unwrap_or_default();
    let date = pin["date"].as_str().unwrap_or_default();
    let Some(position) = pin["position"].as_u64() else {
        return Err(format!(
            "contract/pins/{name} needs a position, the commits since the anchor on mutastic \
             main: just pin-contract <slug> (sh scripts/pin-contract.sh <slug>) writes one"
        ));
    };
    if !full_commit.is_match(commit) || !utc_date.is_match(date) {
        return Err(format!(
            "contract/pins/{name} needs a commit of 40 hex digits and a date like \
             2026-11-20T10:30:52Z: just pin-contract <slug> (sh scripts/pin-contract.sh <slug>) \
             writes one"
        ));
    }
    Ok(((position, date.to_string()), commit.to_string()))
}

/// The commit the contract is read at: the newest pin's, by where each sits on the Java
/// repository's main, the count of commits since the anchor `contract/source.json` names. A date
/// can't order them: the merge queue has landed commits there with dates out of order. Two pins at
/// one position are told apart by date. A pin that isn't a full commit, a UTC date and a position
/// fails, as do two commits pinned at one position and date, naming the files.
fn newest(pins: &BTreeMap<String, String>) -> Result<String, String> {
    let mut by_place: BTreeMap<(u64, String), (String, String)> = BTreeMap::new();
    for (name, text) in pins {
        let (place, commit) = placed(name, text)?;
        if let Some((other, _)) = by_place
            .get(&place)
            .filter(|(_, earlier)| *earlier != commit)
        {
            return Err(format!(
                "contract/pins/{other} and contract/pins/{name} pin different commits at position \
                 {} and {}: one of them is wrong",
                place.0, place.1
            ));
        }
        by_place.insert(place, (name.clone(), commit));
    }
    by_place
        .into_values()
        .next_back()
        .map(|(_, commit)| commit)
        .ok_or_else(|| {
            "contract/pins has no pin: just pin-contract <slug> (sh scripts/pin-contract.sh \
             <slug>) adds one"
                .to_string()
        })
}

/// The contract: `MUTASTIC_CONTRACT`'s file, or the newest pin's commit's, fetched once.
fn contract() -> &'static Value {
    static CONTRACT: OnceLock<Value> = OnceLock::new();
    CONTRACT.get_or_init(|| {
        let text = match std::env::var_os("MUTASTIC_CONTRACT") {
            Some(path) => std::fs::read_to_string(path).unwrap(),
            None => pinned(),
        };
        serde_json::from_str(&text).unwrap()
    })
}

fn pinned() -> String {
    let source = source();
    let commit = newest(&pins()).unwrap_or_else(|problem| panic!("{problem}"));
    let kept = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("contract-{commit}.json"));
    if let Ok(text) = std::fs::read_to_string(&kept) {
        return text;
    }
    let url = format!(
        "{}/{commit}/{}",
        source["raw"].as_str().unwrap(),
        source["path"].as_str().unwrap()
    );
    let output = Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--retry", "5", &url])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "couldn't fetch the contract from {url}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    // Written beside it, then renamed, so a test process side by side never reads half of it.
    let writing = kept.with_extension(format!("{}.part", std::process::id()));
    std::fs::write(&writing, &text).unwrap();
    std::fs::rename(&writing, &kept).unwrap();
    text
}

/// One thing found to differ from the contract: its item, `option:--report:choice:xml`, and what
/// was seen.
struct Found {
    item: String,
    what: String,
}

fn found(item: impl Into<String>, what: impl Into<String>) -> Found {
    Found {
        item: item.into(),
        what: what.into(),
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|array| {
            array
                .iter()
                .map(|each| each.as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// An item pattern, `*` matching anything.
fn glob(pattern: &str) -> Regex {
    let parts: Vec<String> = pattern.split('*').map(regex::escape).collect();
    Regex::new(&format!("^{}$", parts.join(".*"))).unwrap()
}

fn names(patterns: &[String], item: &str) -> bool {
    patterns.iter().any(|pattern| glob(pattern).is_match(item))
}

/// This edition's binding block, `editions.swift`: what is its language's own.
fn binding() -> &'static Value {
    &contract()["editions"][EDITION]
}

/// The differences this edition has: every slot (`each`), which each edition fills its own way,
/// and each deviation that names it. A deviation that doesn't name it is one whose shared text it
/// follows.
fn mine() -> Vec<&'static Value> {
    contract()["differences"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|difference| claims(difference))
        .collect()
}

/// Whether this edition claims `difference`: a slot (`each`), or a deviation that names it and
/// that it hasn't marked `implemented`. One it has implemented is gone for it, as if it didn't
/// name it, while the entry waits for the docs pin to reach its target.
fn claims(difference: &Value) -> bool {
    difference["each"].as_bool().unwrap_or(false)
        || (difference["editions"].get(EDITION).is_some()
            && !difference["editions"][EDITION]["implemented"]
                .as_bool()
                .unwrap_or(false))
}

#[test]
fn a_deviation_this_edition_implemented_is_no_longer_its_own() {
    let deviation = |swift: Value| serde_json::json!({"editions": {"swift": swift, "rust": {}}});
    assert!(claims(&deviation(serde_json::json!({"kind": "pending"}))));
    assert!(claims(&deviation(
        serde_json::json!({"kind": "pending", "implemented": false})
    )));
    assert!(!claims(&deviation(
        serde_json::json!({"kind": "pending", "implemented": true})
    )));
    assert!(!claims(&serde_json::json!({"editions": {"rust": {}}})));
    assert!(claims(&serde_json::json!({"each": true})));
}

const FILE: &str = "docs/public/contract/v1.json in mutastic/mutastic";

/// What fails: each item found that no difference for this edition names, and each difference for
/// this edition with items on one of `surfaces` (`help`, `error`) none of which was found.
fn unrecorded(found: &[Found], surfaces: &[&str]) -> Vec<String> {
    let mine = mine();
    let mut failures = Vec::new();
    for each in found {
        if !mine
            .iter()
            .any(|difference| names(&strings(&difference["items"]), &each.item))
        {
            failures.push(format!(
                "{}: {}. Make the Swift edition match, or record it under differences in {FILE} \
                 (engine with a reason, dated with an until, pending with an issue), then pin \
                 that commit with just pin-contract <slug> (sh scripts/pin-contract.sh <slug>)",
                each.item, each.what
            ));
        }
    }
    for difference in mine {
        let here: Vec<String> = strings(&difference["items"])
            .into_iter()
            .filter(|item| {
                surfaces
                    .iter()
                    .any(|surface| item.starts_with(&format!("{surface}:")))
            })
            .collect();
        if !here.is_empty() && !found.iter().any(|each| names(&here, &each.item)) {
            failures.push(format!(
                "{} now matches for swift: take swift out of its editions, or the entry out, in \
                 {FILE}, then pin that commit with just pin-contract <slug>",
                difference["id"].as_str().unwrap()
            ));
        }
    }
    failures
}

fn assert_kept(found: &[Found], surfaces: &[&str]) {
    let failures = unrecorded(found, surfaces);
    assert!(
        failures.is_empty(),
        "the Swift edition differs from the editions' contract:\n  - {}",
        failures.join("\n  - ")
    );
}

/// The site finder, built as the helper's tests build it, once.
fn synsites() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let helper = repository().join("helper");
        let built = Command::new("swift")
            .env("TMPDIR", env!("CARGO_TARGET_TMPDIR"))
            .args([
                "build",
                "--product",
                "synsites",
                "--force-resolved-versions",
                "--package-path",
            ])
            .arg(&helper)
            .status()
            .unwrap_or_else(|error| panic!("swift build: {error}; is Swift on PATH?"));
        assert!(built.success(), "the site finder builds");
        helper.join(".build/debug/synsites")
    })
}

/// Where the checks run: a directory with no project in it, the fixture's copy, in git, and an
/// empty directory, all under the target directory, made again by each test process.
struct Place {
    here: PathBuf,
    fixture: PathBuf,
    empty: PathBuf,
}

fn place() -> &'static Place {
    static PLACE: OnceLock<Place> = OnceLock::new();
    PLACE.get_or_init(|| {
        let here = own_dir().to_path_buf();
        let fixture = own_copy("contract-fixture");
        git(&fixture, &["init", "-q", "-b", "main"]);
        std::fs::write(fixture.join(".gitignore"), ".build/\n").unwrap();
        git(&fixture, &["add", "-A"]);
        git(
            &fixture,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-qm",
                "start",
            ],
        );
        let empty = here.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        Place {
            here,
            fixture,
            empty,
        }
    })
}

/// This process's own directory for the checks. Test processes run side by side, as a mutation
/// run starts one for each test, and each makes its copies afresh: in one directory, one's `git
/// init` met another's lock. Each holds a lock on its directory's `.lock` file while it lives, so
/// a directory whose lock is free is a finished process's, and is removed.
fn own_dir() -> &'static Path {
    static OWN: OnceLock<(PathBuf, std::fs::File)> = OnceLock::new();
    let (dir, _held) = OWN.get_or_init(|| {
        let all = Path::new(env!("CARGO_TARGET_TMPDIR")).join("contract");
        std::fs::create_dir_all(&all).unwrap();
        let name = std::process::id().to_string();
        let held = std::fs::File::create(all.join(format!("{name}.lock"))).unwrap();
        held.lock().unwrap();
        for entry in std::fs::read_dir(&all).unwrap().flatten() {
            let path = entry.path();
            let finished = path
                .extension()
                .is_some_and(|extension| extension == "lock")
                && path.file_stem().is_some_and(|stem| stem != name.as_str())
                && std::fs::File::open(&path).is_ok_and(|file| file.try_lock().is_ok());
            if finished {
                let _ = std::fs::remove_dir_all(path.with_extension(""));
                let _ = std::fs::remove_file(&path);
            }
        }
        let dir = all.join(&name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        (dir, held)
    });
    dir
}

/// A fresh copy of the pricing sample, `label`, beside the others under the target directory.
fn own_copy(label: &str) -> PathBuf {
    let copy = own_dir().join(label);
    let _ = std::fs::remove_dir_all(&copy);
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &copy)
        .unwrap_or_else(|error| panic!("{error}"));
    copy
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

struct Run {
    exit: i32,
    out: String,
    err: String,
}

/// mutastic as a person runs it, from a directory with no project, and with only `env` of
/// mutastic's own variables set, and the site finder this checkout builds. One at a time: runs of
/// one copy share its work directory, where a second would wait on the first's lock.
fn mutastic(args: &[String], env: &[(String, String)]) -> Run {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut command = common::mutastic();
    command.args(args).current_dir(&place().here);
    for (name, _) in std::env::vars() {
        if name.starts_with("MUTASTIC_")
            || name.starts_with("CLAUDE")
            || name == "CI"
            || name == "GITHUB_ACTIONS"
        {
            command.env_remove(name);
        }
    }
    command
        .env("NO_COLOR", "1")
        .env("MUTASTIC_PROGRESS", "none")
        .env("MUTASTIC_SWIFT_SYNSITES", synsites());
    for (name, value) in env {
        command.env(name, value);
    }
    let output = command.output().unwrap();
    Run {
        exit: output.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&output.stdout).into_owned(),
        err: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn run(args: &[&str]) -> Run {
    mutastic(
        &args.iter().map(ToString::to_string).collect::<Vec<_>>(),
        &[],
    )
}

fn fixture() -> String {
    place().fixture.display().to_string()
}

/// A full run as a person at a terminal sees it, which the summary and report checks share.
fn full() -> &'static Run {
    static FULL: OnceLock<Run> = OnceLock::new();
    FULL.get_or_init(|| {
        mutastic(
            &["run".to_string(), fixture()],
            &[("MUTASTIC_FORMAT".to_string(), "full".to_string())],
        )
    })
}

/// The command line as this edition declares it, in `commands.json`'s shape.
fn model() -> Value {
    mutastic_core::commands::model::<Swift>()
}

fn by_name(array: &Value) -> BTreeMap<String, &Value> {
    array
        .as_array()
        .unwrap()
        .iter()
        .map(|each| (each["name"].as_str().unwrap().to_string(), each))
        .collect()
}

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field].as_str().unwrap_or("")
}

/// Each of the contract's names this edition hasn't, and each of its own the contract hasn't.
fn named(found: &mut Vec<Found>, surface: &str, contract: &[String], mine: &[String]) {
    for name in contract.iter().filter(|name| !mine.contains(name)) {
        found.push(self::found(
            format!("{surface}:{name}"),
            "the contract has it, and this edition doesn't",
        ));
    }
    for name in mine.iter().filter(|name| !contract.contains(name)) {
        found.push(self::found(
            format!("{surface}:{name}"),
            "this edition has it, and the contract doesn't",
        ));
    }
}

fn pin(commit: char, position: u64, date: &str) -> String {
    let commit = commit.to_string().repeat(40);
    format!(r#"{{"commit": "{commit}", "date": "{date}", "position": {position}}}"#)
}

fn pin_files(pins: &[(&str, String)]) -> BTreeMap<String, String> {
    pins.iter()
        .map(|(name, text)| ((*name).to_string(), text.clone()))
        .collect()
}

/// A run that waits for another says so in decision 41's words, the Swift edition's word for what
/// its work directory holds being `package`.
#[test]
fn a_run_waiting_for_another_says_so_in_the_contracts_words() {
    let rule = contract()["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|decision| decision["id"] == 41)
        .and_then(|decision| decision["rule"].as_str())
        .unwrap_or_else(|| panic!("the contract has no decision 41"));
    let words = Regex::new(r"`(?<said>mutastic: waiting for another mutastic run on this <module\|package> to finish \(<dir>/lock\))`")
        .unwrap();
    let said = words
        .captures(rule)
        .unwrap_or_else(|| panic!("decision 41 doesn't word the wait: {rule}"))["said"]
        .replace("<module|package>", "package")
        .replace("<dir>/lock", "/w/.build/mutastic/lock");
    let ours = mutastic_core::work_lock::waiting("package", Path::new("/w/.build/mutastic/lock"));
    assert_eq!(ours, format!("{said}\n"));
}

#[test]
fn the_newest_pin_is_the_furthest_along_main_whatever_its_file_or_date() {
    // As the merge queue has landed them: the later commit of main with the earlier date.
    let pins = pin_files(&[
        (
            "a-earlier-on-main.json",
            pin('a', 7, "2026-11-20T10:08:16Z"),
        ),
        ("z-later-on-main.json", pin('b', 8, "2026-11-20T08:53:38Z")),
    ]);
    assert_eq!(newest(&pins), Ok("b".repeat(40)));
}

#[test]
fn pins_at_one_position_are_told_apart_by_date() {
    let pins = pin_files(&[
        ("a-head.json", pin('a', 9, "2026-11-20T10:30:52Z")),
        ("main.json", pin('b', 9, "2026-11-19T23:59:59Z")),
    ]);
    assert_eq!(newest(&pins), Ok("a".repeat(40)));
}

#[test]
fn a_pin_without_a_full_commit_a_utc_date_and_a_position_fails_by_name() {
    let full = "a".repeat(40);
    for text in [
        r#"{"commit": "8648020", "date": "2026-11-20T10:30:52Z", "position": 1}"#.to_string(),
        pin('a', 1, "2026-11-20"),
        pin('a', 1, "2026-11-20T10:30:52+01:00"),
        format!(r#"{{"commit": "{full}", "date": "2026-11-20T10:30:52Z"}}"#),
        format!(r#"{{"commit": "{full}", "date": "2026-11-20T10:30:52Z", "position": -1}}"#),
    ] {
        let problem = newest(&pin_files(&[("short.json", text)])).unwrap_err();
        assert!(
            problem.starts_with("contract/pins/short.json needs"),
            "{problem}"
        );
    }
    assert!(newest(&BTreeMap::new()).unwrap_err().contains("has no pin"));
}

#[test]
fn two_commits_at_one_position_and_date_fail_and_one_commit_pinned_twice_passes() {
    let date = "2026-11-20T10:30:52Z";
    let apart = pin_files(&[
        ("one.json", pin('a', 3, date)),
        ("two.json", pin('b', 3, date)),
    ]);
    let problem = newest(&apart).unwrap_err();
    assert!(
        problem.contains("one.json") && problem.contains("two.json"),
        "{problem}"
    );
    let same = pin_files(&[
        ("one.json", pin('a', 3, date)),
        ("two.json", pin('a', 3, date)),
    ]);
    assert_eq!(newest(&same), Ok("a".repeat(40)));
}

#[test]
fn the_contract_names_this_edition_and_its_ids_are_one_each() {
    assert!(
        contract()["editions"].get(EDITION).is_some(),
        "the contract has no binding for {EDITION}"
    );
    let mut ids: Vec<&str> = contract()["differences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|difference| difference["id"].as_str().unwrap())
        .collect();
    let all = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), all, "a difference's id is used twice");
}

#[test]
fn the_contract_has_a_provenance() {
    let provenance = contract()["provenance"]
        .as_str()
        .expect("the contract has no provenance");
    assert!(
        Regex::new("^sha256:[0-9a-f]{64}$")
            .unwrap()
            .is_match(provenance),
        "the contract's provenance is {provenance}"
    );
}

/// Every arid reason the site finder gives, from its sources: `"arid: only writes output"`.
fn site_finder_reasons() -> Vec<String> {
    let quoted = Regex::new(r#""(arid: [^"\\]+)""#).unwrap();
    let mut reasons = Vec::new();
    let mut directories = vec![repository().join("helper/Sources")];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                directories.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "swift")
            {
                let source = std::fs::read_to_string(&path).unwrap();
                reasons.extend(
                    quoted
                        .captures_iter(&source)
                        .map(|found| found[1].to_string()),
                );
            }
        }
    }
    reasons.sort_unstable();
    reasons.dedup();
    reasons
}

/// The arid rules this edition has are the contract's for it: each id, in the contract's order,
/// each reason the site finder gives under the rule the binding puts it in, and no reason or rule
/// the binding doesn't give.
/// `mutastic.events/v1`, as `tests/schema` keeps it: the copy mutastic-rs checks its events
/// against, whose hash the contract gives ([`the_schemas_are_the_contracts`]).
fn events_schema() -> &'static jsonschema::Validator {
    static SCHEMA: OnceLock<jsonschema::Validator> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        let schema: Value = serde_json::from_str(include_str!("schema/events-v1.json")).unwrap();
        jsonschema::validator_for(&schema).unwrap()
    })
}

/// What the events schema says is wrong with `event`: nothing when it describes it.
fn schema_errors(event: &Value) -> Vec<String> {
    events_schema()
        .iter_errors(event)
        .map(|error| error.to_string())
        .collect()
}

/// Every id `mutastic mutants` lists for the package in `dir`, with every operator.
fn listed_ids(dir: &Path) -> std::collections::BTreeSet<String> {
    let listed = run(&["mutants", &dir.display().to_string(), "--operators=all"]);
    assert_eq!(listed.exit, 0, "{}", listed.err);
    listed
        .out
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|word| word.len() == 9 && word.starts_with('m'))
        .map(str::to_owned)
        .collect()
}

/// A line break and a comment in the code a mutant changes keep every id: the contract's `ids`,
/// with this edition's edit of the fixture, in a copy of it.
#[test]
fn a_line_break_and_a_comment_keep_every_id() {
    let edit = &binding()["ids"];
    let relaid = own_copy("contract-relaid");
    let file = relaid.join(text(edit, "file"));
    let source = std::fs::read_to_string(&file).unwrap();
    let from = text(edit, "from");
    assert!(source.contains(from), "{from} in {}", file.display());
    std::fs::write(&file, source.replacen(from, text(edit, "to"), 1)).unwrap();
    let before = listed_ids(&own_copy("contract-ids"));
    let after = listed_ids(&relaid);
    let mut differs = Vec::new();
    if before != after {
        let gone: Vec<_> = before.difference(&after).collect();
        let come: Vec<_> = after.difference(&before).collect();
        differs.push(found(
            "ids:relaid",
            format!("the edit takes away {gone:?} and brings {come:?}"),
        ));
    }
    assert!(!before.is_empty(), "the fixture has mutants");
    assert_kept(&differs, &["ids"]);
}

#[test]
fn the_schemas_are_the_contracts() {
    let schema = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/schema");
    let mut found = Vec::new();
    for (name, copy) in [
        ("events", schema.join("events-v1.json")),
        (
            "report",
            schema.join("report/mutation-testing-report-schema.json"),
        ),
        ("sarif", schema.join("sarif-2.1.0.json")),
        ("reportAdditions", schema.join("report-v1.json")),
    ] {
        let hash = sha2::Sha256::digest(std::fs::read(&copy).unwrap());
        let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
        if hash != text(&contract()["schemas"][name], "sha256") {
            found.push(self::found(
                format!("schema:{name}"),
                format!("tests/schema's copy has sha256 {hash}"),
            ));
        }
    }
    assert_kept(&found, &["schema"]);
}

#[test]
fn the_arid_rules_are_the_contracts() {
    let bound = binding()["arid"].as_object().unwrap();
    let ids: Vec<&str> = bound.keys().map(String::as_str).collect();
    assert_eq!(
        Swift::arid_ids(),
        ids,
        "the Swift edition's arid rules, and its binding's"
    );
    let mut reasons: Vec<String> = Vec::new();
    for (id, rule) in bound {
        for reason in strings(&rule["reasons"]) {
            assert_eq!(Swift::arid_rule(&reason), Some(id.as_str()), "{reason}");
            reasons.push(reason);
        }
        assert!(!text(rule, "example").is_empty(), "{id} has no example");
    }
    reasons.sort_unstable();
    assert_eq!(
        site_finder_reasons(),
        reasons,
        "the site finder's reasons, and the binding's"
    );
}

#[test]
fn the_command_line_is_the_contracts() {
    let model = model();
    let mut found = Vec::new();
    commands(&mut found, &by_name(&model["commands"]));
    options(&mut found, &by_name(&model["options"]));
    let environment: Vec<String> = model["environment"]
        .as_array()
        .unwrap()
        .iter()
        .map(|variable| {
            text(variable, "name")
                .split('=')
                .next()
                .unwrap()
                .to_string()
        })
        .collect();
    named(
        &mut found,
        "env",
        &strings(&contract()["environment"]),
        &environment,
    );
    let exits: Vec<String> = contract()["exitCodes"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let mine: Vec<String> = model["exitCodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|exit| text(exit, "name").to_string())
        .collect();
    named(&mut found, "exit", &exits, &mine);
    assert_kept(
        &found,
        &[
            "command", "synopsis", "takes", "order", "option", "env", "exit",
        ],
    );
}

fn commands(found: &mut Vec<Found>, model: &BTreeMap<String, &Value>) {
    let shared = by_name(&contract()["commands"]);
    for command in contract()["commands"].as_array().unwrap() {
        let name = text(command, "name");
        match model.get(name) {
            None => found.push(self::found(
                format!("command:{name}"),
                "the contract's command isn't one this edition declares",
            )),
            Some(mine) => self::command(found, command, mine),
        }
    }
    for name in model.keys().filter(|name| !shared.contains_key(*name)) {
        found.push(self::found(
            format!("command:{name}"),
            "a command the contract doesn't have",
        ));
    }
}

fn command(found: &mut Vec<Found>, command: &Value, mine: &Value) {
    let name = text(command, "name");
    let mut synopsis = text(mine, "synopsis").to_string();
    if let Some(slot) = binding()["selector"]["slot"].as_str() {
        synopsis = synopsis.replace(&format!(" {slot}"), "");
    }
    if synopsis != text(command, "synopsis") {
        found.push(self::found(
            format!("synopsis:{name}"),
            format!(
                "`{synopsis}`, the contract's `{}`",
                text(command, "synopsis")
            ),
        ));
    }
    let takes = strings(&command["options"]);
    let mine_takes = strings(&mine["options"]);
    for option in takes.iter().filter(|option| !mine_takes.contains(option)) {
        found.push(self::found(
            format!("takes:{name}:{option}"),
            format!("{name} doesn't take {option}"),
        ));
    }
    for option in mine_takes.iter().filter(|option| !takes.contains(option)) {
        found.push(self::found(
            format!("takes:{name}:{option}"),
            format!("{name} takes {option}, which the contract doesn't give it"),
        ));
    }
    let in_mine: Vec<&String> = mine_takes.iter().filter(|o| takes.contains(o)).collect();
    let in_contract: Vec<&String> = takes.iter().filter(|o| mine_takes.contains(o)).collect();
    if in_mine != in_contract {
        found.push(self::found(
            format!("order:{name}"),
            format!("options in the order {in_mine:?}, the contract's {in_contract:?}"),
        ));
    }
}

fn options(found: &mut Vec<Found>, model: &BTreeMap<String, &Value>) {
    let shared = by_name(&contract()["options"]);
    for option in contract()["options"].as_array().unwrap() {
        let name = text(option, "name");
        match model.get(name) {
            None => found.push(self::found(
                format!("option:{name}"),
                "the contract's option isn't one this edition declares",
            )),
            Some(mine) => self::option(found, option, mine),
        }
    }
    for name in model.keys().filter(|name| !shared.contains_key(*name)) {
        found.push(self::found(
            format!("option:{name}"),
            "an option the contract doesn't have",
        ));
    }
}

fn option(found: &mut Vec<Found>, option: &Value, mine: &Value) {
    let name = format!("option:{}", text(option, "name"));
    for field in ["kind", "value"] {
        if text(option, field) != text(mine, field) {
            found.push(self::found(
                format!("{name}:{field}"),
                format!(
                    "`{}`, the contract's `{}`",
                    text(mine, field),
                    text(option, field)
                ),
            ));
        }
    }
    let choices = format!("{name}:choice");
    named(
        found,
        &choices,
        &strings(&option["choices"]),
        &strings(&mine["choices"]),
    );
    let environment = strings(&option["environment"]);
    let mine_environment: Vec<String> = text(mine, "environment")
        .split(',')
        .map(str::trim)
        .filter(|each| !each.is_empty())
        .map(ToString::to_string)
        .collect();
    if environment != mine_environment {
        found.push(self::found(
            format!("{name}:environment"),
            format!("{mine_environment:?}, the contract's {environment:?}"),
        ));
    }
    if let Some(default) = option["default"].as_str() {
        let said = format!("{default} unless set");
        if !text(mine, "help")
            .replace(", unless set", " unless set")
            .contains(&said)
        {
            found.push(self::found(
                format!("{name}:default"),
                format!("its help doesn't say `{said}`"),
            ));
        }
    }
}

#[test]
fn the_help_is_laid_out_as_the_contract_says() {
    let help = &contract()["help"];
    let mut found = Vec::new();
    top_help(&mut found, &help["top"]);
    let none = run(&[]);
    if i64::from(none.exit) != help["none"]["exit"].as_i64().unwrap()
        || !none.out.is_empty()
        || none.err.is_empty()
    {
        found.push(self::found(
            "help:none",
            format!(
                "with no arguments it exits {}, {} characters on stdout and {} on stderr",
                none.exit,
                none.out.len(),
                none.err.len()
            ),
        ));
    }
    let model = model();
    let commands = by_name(&model["commands"]);
    for command in contract()["commands"].as_array().unwrap() {
        let name = text(command, "name");
        let options = commands
            .get(name)
            .map(|mine| strings(&mine["options"]))
            .unwrap_or_default();
        command_help(&mut found, &help["command"], name, &options);
    }
    assert_kept(&found, &["help"]);
}

fn finds(shape: &Value, field: &str, line: &str) -> bool {
    Regex::new(text(shape, field)).unwrap().is_match(line)
}

fn top_help(found: &mut Vec<Found>, top: &Value) {
    let run = run(&["--help"]);
    let lines: Vec<&str> = run.out.lines().collect();
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
        found.push(self::found(
            "help:top:exit",
            "--help prints nothing on stdout",
        ));
        return;
    };
    if run.exit != 0 {
        found.push(self::found(
            "help:top:exit",
            format!("--help exits {}", run.exit),
        ));
    }
    if !finds(top, "first", first) {
        found.push(self::found(
            "help:top:tagline",
            format!("its first line is `{first}`"),
        ));
    }
    for section in strings(&top["sections"]) {
        if !lines.contains(&section.as_str()) {
            found.push(self::found(
                format!("help:top:section:{section}"),
                format!("no `{section}` section"),
            ));
        }
    }
    if !finds(top, "last", last) {
        found.push(self::found(
            "help:top:docs",
            format!("its last line is `{last}`"),
        ));
    }
}

fn command_help(found: &mut Vec<Found>, shape: &Value, command: &str, options: &[String]) {
    let mut args: Vec<&str> = command.split(' ').collect();
    args.push("--help");
    let run = run(&args);
    let lines: Vec<&str> = run.out.lines().collect();
    let item = format!("help:{command}");
    let Some(first) = lines.first() else {
        found.push(self::found(
            format!("{item}:exit"),
            format!("it exits {} with nothing on stdout", run.exit),
        ));
        return;
    };
    if run.exit != 0 {
        found.push(self::found(
            format!("{item}:exit"),
            format!("it exits {}", run.exit),
        ));
    }
    if !finds(shape, "first", first) {
        found.push(self::found(
            format!("{item}:usage"),
            format!("its first line is `{first}`"),
        ));
    }
    if !lines.iter().any(|line| finds(shape, "exits", line)) {
        found.push(self::found(format!("{item}:exits"), "no `Exits` paragraph"));
    }
    for section in strings(&shape["sections"]) {
        if !lines.contains(&section.as_str()) {
            found.push(self::found(
                format!("{item}:section:{section}"),
                format!("no `{section}` section"),
            ));
        }
    }
    if !lines.iter().any(|line| finds(shape, "docs", line)) {
        found.push(self::found(format!("{item}:docs"), "no `Docs:` link"));
    }
    help_width_and_options(found, shape, &item, &lines, options);
}

fn help_width_and_options(
    found: &mut Vec<Found>,
    shape: &Value,
    item: &str,
    lines: &[&str],
    options: &[String],
) {
    let width = usize::try_from(shape["width"].as_u64().unwrap()).unwrap();
    let longest = lines
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    if longest > width {
        found.push(self::found(
            format!("{item}:width"),
            format!("a line of {longest} columns, over {width}"),
        ));
    }
    for option in options {
        let listed = Regex::new(&format!(r"^\s+{}\b", regex::escape(option))).unwrap();
        if !lines.iter().any(|line| listed.is_match(line)) {
            found.push(self::found(
                format!("{item}:option:{option}"),
                format!("{option} is declared, not in the help"),
            ));
        }
    }
}

#[test]
fn each_error_ends_as_the_contract_says() {
    let mut found = Vec::new();
    for case in contract()["errorCases"].as_array().unwrap() {
        error_case(&mut found, case);
    }
    assert_kept(&found, &["error"]);
}

fn error_case(found: &mut Vec<Found>, case: &Value) {
    let dir = if case["setup"].is_string() {
        red_baseline()
    } else {
        fixture()
    };
    let empty = place().empty.display().to_string();
    let subdir = text(binding(), "subdir");
    let args: Vec<String> = strings(&case["args"])
        .iter()
        .map(|arg| {
            arg.replace("{dir}", &dir)
                .replace("{subdir}", subdir)
                .replace("{id}", ID)
                .replace("{empty}", &empty)
        })
        .collect();
    let env: Vec<(String, String)> = case["env"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, value)| (name.clone(), value.as_str().unwrap().to_string()))
        .collect();
    let run = mutastic(&args, &env);
    let item = format!("error:{}", text(case, "id"));
    let exit = case["exit"].as_i64().unwrap();
    if i64::from(run.exit) != exit {
        found.push(self::found(
            format!("{item}:exit"),
            format!("it exits {}, the contract's {exit}", run.exit),
        ));
    }
    if let Some(code) = case["code"].as_str() {
        error_code(found, &item, code, &run);
    }
    if let Some(message) = case["message"].as_str() {
        error_message(found, &item, message, &run, &dir);
    }
}

fn events(out: &str) -> Vec<Value> {
    out.lines()
        .filter(|line| line.starts_with('{'))
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect()
}

/// The error's first line, the event's `message`, with the fixture's directory as `{dir}`, the
/// empty one as `{empty}` and the missed mutant as `{id}`.
fn error_message(found: &mut Vec<Found>, item: &str, message: &str, run: &Run, dir: &str) {
    let said = events(&run.out)
        .into_iter()
        .rfind(|event| event["reason"] == "run-failed")
        .map_or("no run-failed event".to_string(), |event| {
            text(&event, "message").to_string()
        })
        .replace(&place().empty.display().to_string(), "{empty}")
        .replace(dir, "{dir}")
        .replace(ID, "{id}");
    if said != message {
        found.push(self::found(
            format!("{item}:message"),
            format!("it says \"{said}\""),
        ));
    }
}

fn error_code(found: &mut Vec<Found>, item: &str, code: &str, run: &Run) {
    for event in events(&run.out) {
        let errors = schema_errors(&event);
        if !errors.is_empty() {
            found.push(self::found(
                format!("{item}:schema"),
                format!("an event the events schema doesn't describe: {errors:?}"),
            ));
        }
    }
    let said = events(&run.out)
        .into_iter()
        .rfind(|event| event["reason"] == "run-failed")
        .map_or("no run-failed event".to_string(), |event| {
            text(&event, "code").to_string()
        });
    if said != code {
        found.push(self::found(
            format!("{item}:code"),
            format!("{said}, the contract's {code}"),
        ));
    }
    if run.err.lines().any(|line| line.starts_with("usage: ")) {
        found.push(self::found(
            format!("{item}:usage-line"),
            "a `usage:` line follows the error, not the one command to run",
        ));
    }
    if !run.err.lines().any(|line| line.starts_with("mutastic: ")) {
        found.push(self::found(
            format!("{item}:stderr"),
            "no line on stderr starts `mutastic: `",
        ));
    }
}

/// A copy of the fixture with a test that fails with no mutant in: the big order's test expects 26.
fn red_baseline() -> String {
    static RED: OnceLock<PathBuf> = OnceLock::new();
    RED.get_or_init(|| {
        let red = own_copy("contract-red");
        let test = red.join("Tests/PricingTests/PricingTests.swift");
        let source = std::fs::read_to_string(&test).unwrap();
        assert!(source.contains("== 25)"), "{source}");
        std::fs::write(&test, source.replace("== 25)", "== 26)")).unwrap();
        red
    })
    .display()
    .to_string()
}

/// The line under Duration when the machine slept: no run here sleeps, so its words are checked
/// as the summary would say them.
#[test]
fn the_machine_slept_as_the_contract_says_it() {
    use std::time::Duration;

    let rows = contract()["output"]["summary"]["rows"].as_array().unwrap();
    let duration = rows.iter().find(|row| row["label"] == "Duration").unwrap();
    let slept = &duration["under"][0];
    let pattern = Regex::new(slept["pattern"].as_str().unwrap()).unwrap();
    assert_eq!(
        slept["example"].as_str().unwrap(),
        mutastic_core::slept::line(Duration::from_secs(233))
    );
    for took in [5, 59, 7200].map(Duration::from_secs) {
        let line = mutastic_core::slept::line(took);
        assert!(pattern.is_match(&line), "{line}");
    }
}

#[test]
fn the_summary_has_the_contracts_rows() {
    let mut found = Vec::new();
    summary(&mut found, &rows(&full().out));
    assert_kept(&found, &["summary"]);
}

/// The summary's rows: a label right-aligned in the first ten columns, two spaces, its value.
fn rows(output: &str) -> Vec<(String, String)> {
    let label = Regex::new(r"^ *[A-Z][a-z]+(?: [a-z]+)?$").unwrap();
    output
        .lines()
        .filter(|line| line.len() > 12 && line.is_char_boundary(10) && line.is_char_boundary(12))
        .filter(|line| &line[10..12] == "  " && !line[12..].starts_with(' '))
        .filter(|line| label.is_match(&line[..10]))
        .map(|line| (line[..10].trim().to_string(), line[12..].to_string()))
        .collect()
}

fn summary(found: &mut Vec<Found>, rows: &[(String, String)]) {
    let specs = contract()["output"]["summary"]["rows"].as_array().unwrap();
    let labels: Vec<&str> = specs.iter().map(|row| text(row, "label")).collect();
    let fits = |spec: &Value, label: &str| {
        text(spec, "label") == label
            || (spec["pattern"].is_string()
                && !labels.contains(&label)
                && Regex::new(text(spec, "pattern")).unwrap().is_match(label))
    };
    let mut at = 0;
    for (label, value) in rows {
        let Some(matched) = (at..specs.len()).find(|&index| fits(&specs[index], label)) else {
            found.push(if labels.contains(&label.as_str()) {
                self::found(
                    "summary:order",
                    format!("{label} is out of the contract's order"),
                )
            } else {
                self::found(
                    format!("summary:label:{label}"),
                    "a row the contract doesn't have",
                )
            });
            continue;
        };
        required(found, &specs[at..matched]);
        let shape = specs[matched]["shape"].as_str();
        if shape.is_some_and(|shape| !Regex::new(shape).unwrap().is_match(value)) {
            found.push(self::found(
                format!("summary:shape:{label}"),
                format!("`{value}`"),
            ));
        }
        at = matched + 1;
    }
    required(found, &specs[at..]);
}

fn required(found: &mut Vec<Found>, skipped: &[Value]) {
    for row in skipped.iter().filter(|row| row["optional"] != true) {
        found.push(self::found(
            format!("summary:label:{}", text(row, "label")),
            "no such row",
        ));
    }
}

#[test]
fn the_agent_format_has_the_contracts_lines() {
    let run = run(&["run", &fixture(), "--format=agent"]);
    let masked = masked(&run.out);
    let lines: Vec<&str> = masked.lines().collect();
    let agent = &contract()["output"]["agent"];
    let mut found = Vec::new();
    let mut reading = Reading {
        surface: "agent",
        lines: &lines,
        at: 0,
    };
    if sequence(&mut reading, &agent["head"], true, &mut found) {
        while reading.at < lines.len() && sequence(&mut reading, &agent["entry"], false, &mut found)
        {
        }
        // The fence's close, after the entries: what quotes the project ends there.
        sequence(&mut reading, &agent["tail"], true, &mut found);
        if let Some(line) = lines.get(reading.at) {
            found.push(self::found(
                "agent:extra",
                format!("line {} `{line}` fits no shape", reading.at + 1),
            ));
        }
    }
    assert_kept(&found, &["agent"]);
}

/// At 100% the verdict comes without the rules or the fence (decision 35): pricing without its
/// one missed operator, in a copy of its own so its run record is no other check's last run.
#[test]
fn the_agent_format_at_full_marks_has_only_the_verdicts_lines() {
    let agent = &contract()["output"]["agent"];
    let caught = &agent["caught"];
    let copy = own_copy("contract-caught");
    let operators = format!("--operators={}", text(caught, "operators"));
    let run = run(&[
        "run",
        &copy.display().to_string(),
        "--format=agent",
        &operators,
    ]);
    let masked = masked_in(&run.out, &copy);
    let lines: Vec<&str> = masked.lines().collect();
    let mut found = Vec::new();
    let mut reading = Reading {
        surface: "agent-caught",
        lines: &lines,
        at: 0,
    };
    sequence(&mut reading, &caught["head"], true, &mut found);
    let without = strings(&caught["without"]);
    for shape in agent["head"].as_array().unwrap() {
        let name = text(shape, "name");
        if !without.iter().any(|each| each == name) {
            continue;
        }
        let pattern = Regex::new(text(shape, "pattern")).unwrap();
        if let Some(line) = lines.iter().find(|line| pattern.is_match(line)) {
            found.push(self::found(
                format!("agent-caught:{name}"),
                format!("`{line}`"),
            ));
        }
    }
    assert_kept(&found, &["agent-caught"]);
}

/// The ids as `<id>`, and the fixture's directory, as given or relative to here, as `<dir>`.
fn masked(output: &str) -> String {
    masked_in(output, &place().fixture)
}

/// The same for a copy of a fixture at `dir`.
fn masked_in(output: &str, dir: &Path) -> String {
    let fixture = dir.display().to_string();
    let relative = dir
        .strip_prefix(&place().here)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| fixture.clone());
    let ids = Regex::new(r"\bm[0-9a-f]{8}\b").unwrap();
    let dir = output.replace(&fixture, "<dir>");
    let text = ids.replace_all(&dir, "<id>");
    text.lines()
        .map(|line| {
            let line = line
                .replace(&format!(" {relative} "), " <dir> ")
                .replace(&format!(" {relative}`"), " <dir>`");
            match line.strip_suffix(&format!(" {relative}")) {
                Some(start) => format!("{start} <dir>"),
                None => line,
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Lines being read, from `at`, and the surface what fails is named under.
struct Reading<'a> {
    surface: &'a str,
    lines: &'a [&'a str],
    at: usize,
}

/// The shapes in order, each as often as its `repeat` says; false, and what failed, when a shape
/// that must come doesn't. Not `required`: a sequence that doesn't start isn't a failure.
fn sequence(reading: &mut Reading, shapes: &Value, required: bool, found: &mut Vec<Found>) -> bool {
    let start = reading.at;
    for shape in shapes.as_array().unwrap() {
        let repeat = shape["repeat"].as_str().unwrap_or("1");
        let pattern = Regex::new(text(shape, "pattern")).unwrap();
        let mut count = 0;
        while reading
            .lines
            .get(reading.at)
            .is_some_and(|line| pattern.is_match(line))
            && (count == 0 || "*+".contains(repeat))
        {
            reading.at += 1;
            count += 1;
        }
        if count == 0 && "1+".contains(repeat) {
            if !required && reading.at == start {
                return false;
            }
            found.push(self::found(
                format!("{}:{}", reading.surface, text(shape, "name")),
                format!(
                    "line {} `{}`",
                    reading.at + 1,
                    reading.lines.get(reading.at).copied().unwrap_or("<end>")
                ),
            ));
            return false;
        }
    }
    true
}

/// Every key path in `value`, `a.b` for an object's, `a[].b` within an array's items, and a file's
/// name as `*` under mutation.json's `files` and `testFiles`, as is a key of the maps under its
/// `mutastic` keys that are keyed by data: an operator's name, a parameter's.
fn paths(value: &Value, at: &str, into: &mut Vec<String>) {
    let by_data = at == "mutastic.operatorDocs"
        || at.ends_with("].mutastic.inputs")
        || at.ends_with("].mutastic.suggestedTest.arguments");
    match value {
        Value::Object(object) => {
            for (key, inner) in object {
                let key = if at == "files" || at == "testFiles" || by_data {
                    "*"
                } else {
                    key
                };
                let path = if at.is_empty() {
                    key.to_string()
                } else {
                    format!("{at}.{key}")
                };
                if !into.contains(&path) {
                    into.push(path.clone());
                }
                paths(inner, &path, into);
            }
        }
        Value::Array(array) => {
            for item in array {
                paths(item, &format!("{at}[]"), into);
            }
        }
        _ => {}
    }
}

#[test]
fn the_events_have_the_contracts_key_paths() {
    full();
    let run = run(&["run", &fixture(), "--format=jsonl"]);
    let events: Vec<Value> = run
        .out
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    for event in &events {
        let errors = schema_errors(event);
        assert!(errors.is_empty(), "{event} {errors:?}");
    }
    let mut by_type: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for event in &events {
        paths(
            event,
            "",
            by_type
                .entry(text(event, "reason").to_string())
                .or_default(),
        );
    }
    let shared = contract()["events"]["keyPaths"].as_object().unwrap();
    let mut found = Vec::new();
    for (reason, paths) in shared {
        let mine = by_type.get(reason).cloned().unwrap_or_default();
        named(
            &mut found,
            &format!("event:{reason}"),
            &strings(paths),
            &mine,
        );
    }
    for (reason, paths) in by_type.iter().filter(|(r, _)| !shared.contains_key(*r)) {
        for path in paths {
            found.push(self::found(
                format!("event:{reason}:{path}"),
                "a key path the contract doesn't have",
            ));
        }
    }
    order(&mut found, &events);
    assert_kept(&found, &["event", "event-order"]);
}

/// Decision 7: run-started before the first mutant-finished, each mutant-finished before the
/// mutants phase ends, and run-finished or run-failed last.
fn order(found: &mut Vec<Found>, events: &[Value]) {
    let reasons: Vec<String> = events
        .iter()
        .map(|event| match event["phase"].as_str() {
            Some(phase) => format!("{}/{phase}", text(event, "reason")),
            None => text(event, "reason").to_string(),
        })
        .collect();
    let position = |reason: &str| reasons.iter().position(|r| r == reason);
    let first_mutant = position("mutant-finished");
    if first_mutant.is_some_and(|mutant| position("run-started").is_some_and(|s| s > mutant)) {
        found.push(self::found(
            "event-order:run-started",
            "a mutant-finished comes before run-started",
        ));
    }
    let last_mutant = reasons.iter().rposition(|r| r == "mutant-finished");
    let mutants_end = position("phase-finished/mutants");
    if last_mutant.is_some_and(|mutant| mutants_end.is_some_and(|end| mutant > end)) {
        found.push(self::found(
            "event-order:live",
            "a mutant-finished comes after the mutants phase ends",
        ));
    }
    if let Some(last) = reasons
        .last()
        .filter(|last| *last != "run-finished" && *last != "run-failed")
    {
        found.push(self::found(
            "event-order:last",
            format!("the last event is {last}"),
        ));
    }
}

/// mutation.json from a full run of a copy of its own, read before any other run can write
/// over it: the error cases run on the fixture too, one with every test left out.
#[test]
fn the_report_has_the_contracts_key_paths() {
    let copy = own_copy("contract-report");
    let run = mutastic(
        &["run".to_string(), copy.display().to_string()],
        &[("MUTASTIC_FORMAT".to_string(), "full".to_string())],
    );
    let reports = Regex::new(r"Reports  (?<json>\S+\.json)").unwrap();
    let json = reports
        .captures(&run.out)
        .map(|found| place().here.join(&found["json"]))
        .unwrap_or_else(|| panic!("no Reports row in\n{}", run.out));
    let report: Value = serde_json::from_str(&std::fs::read_to_string(json).unwrap()).unwrap();
    for (name, schema) in [
        (
            "the mutation-testing report schema",
            include_str!("schema/report/mutation-testing-report-schema.json"),
        ),
        (
            "mutastic's additions, mutastic.report/v1",
            include_str!("schema/report-v1.json"),
        ),
    ] {
        let schema: Value = serde_json::from_str(schema).unwrap();
        let errors: Vec<String> = jsonschema::validator_for(&schema)
            .unwrap()
            .iter_errors(&report)
            .map(|error| error.to_string())
            .collect();
        assert!(
            errors.is_empty(),
            "mutation.json against {name}: {errors:?}"
        );
    }
    let mut mine = Vec::new();
    paths(&report, "", &mut mine);
    let mut found = Vec::new();
    named(
        &mut found,
        "report",
        &strings(&contract()["report"]["keyPaths"]),
        &mine,
    );
    assert_kept(&found, &["report"]);
}

/// The pricing sample with a comparison returned as it is, which has twins: `n > 0` made `true`
/// by mutastic/return-value and by mutastic/remove-conditional. Its test checks `positive(1)`
/// only, so the one that runs for the `true` twins is missed.
fn twins() -> &'static (PathBuf, Vec<Value>) {
    static TWINS: OnceLock<(PathBuf, Vec<Value>)> = OnceLock::new();
    TWINS.get_or_init(|| {
        let dir = own_copy("contract-twins");
        let source = dir.join("Sources/Pricing/Pricing.swift");
        let text = std::fs::read_to_string(&source).unwrap();
        std::fs::write(
            &source,
            format!("{text}\n/// Whether there are any.\npublic func positive(_ n: Int) -> Bool {{\n  return n > 0\n}}\n"),
        )
        .unwrap();
        std::fs::write(
            dir.join("Tests/PricingTests/TwinsTests.swift"),
            "import Pricing\nimport Testing\n\n@Test func oneIsPositive() {\n  #expect(positive(1))\n}\n",
        )
        .unwrap();
        let given = dir.display().to_string();
        let events = run(&["run", &given, "--format=jsonl", "--no-suggestions"])
            .out
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|event| event["reason"] == "mutant-finished")
            .collect();
        (dir, events)
    })
}

/// Whether the run of the twins' copy skips any mutant as a twin. Where it skips none, that's a
/// difference the contract records, `twin:none`, and the checks of what a twin does stop there.
fn twins_found() -> bool {
    let (_, events) = twins();
    let any = events.iter().any(|event| event.get("sameAs").is_some());
    let found = if any {
        Vec::new()
    } else {
        vec![found("twin:none", "the run skips no mutant as a twin")]
    };
    assert_kept(&found, &["twin"]);
    any
}

/// A twin whose partner is missed, and that partner.
fn missed_twin() -> (&'static Value, &'static Value) {
    let (_, events) = twins();
    events
        .iter()
        .filter(|event| event.get("sameAs").is_some())
        .find_map(|twin| {
            let runs = events.iter().find(|event| event["id"] == twin["sameAs"])?;
            (runs["status"] == "Survived").then_some((twin, runs))
        })
        .unwrap_or_else(|| panic!("no twin of a missed mutant in {events:?}"))
}

fn twins_pattern(name: &str) -> Regex {
    Regex::new(contract()["twins"][name].as_str().unwrap()).unwrap()
}

fn matching<'a>(out: &'a str, pattern: &Regex) -> regex::Captures<'a> {
    out.lines()
        .find_map(|line| pattern.captures(line))
        .unwrap_or_else(|| panic!("no line matches {pattern} in\n{out}"))
}

#[test]
fn a_twin_is_skipped_as_the_same_as_the_one_that_runs() {
    if !twins_found() {
        return;
    }
    let (_, events) = twins();
    let skip = twins_pattern("skip");
    let found: Vec<&Value> = events
        .iter()
        .filter(|event| event.get("sameAs").is_some())
        .collect();
    assert!(!found.is_empty(), "{events:?}");
    for twin in found {
        let runs = events
            .iter()
            .find(|event| event["id"] == twin["sameAs"])
            .unwrap();
        let reason = twin["statusReason"].as_str().unwrap();
        assert_eq!(twin["status"], "Ignored");
        assert_eq!(twin["skipKind"], "twin");
        assert!(skip.is_match(reason), "{reason}");
        assert_eq!(
            reason,
            format!("twin: same as {}", twin["sameAs"].as_str().unwrap())
        );
        assert!(runs.get("skipKind").is_none(), "{runs}");
        assert_eq!(runs["location"]["line"], twin["location"]["line"]);
    }
}

#[test]
fn the_summary_counts_a_twin_with_the_skipped() {
    if !twins_found() {
        return;
    }
    let (dir, _) = twins();
    let out = run(&["run", &dir.display().to_string(), "--no-suggestions"]).out;
    let row = Regex::new(r"Mutants  .* skipped \(.*\d+ twin\)").unwrap();
    assert!(row.is_match(&out), "{out}");
}

#[test]
fn verify_runs_the_one_a_twin_is_the_same_as() {
    if !twins_found() {
        return;
    }
    let (dir, _) = twins();
    let (twin, runs) = missed_twin();
    let verified = run(&[
        "verify",
        twin["id"].as_str().unwrap(),
        &dir.display().to_string(),
    ]);
    let line = matching(&verified.out, &twins_pattern("verify"));
    assert_eq!(&line["twin"], twin["id"].as_str().unwrap());
    assert_eq!(&line["runs"], runs["id"].as_str().unwrap());
    assert_eq!(&line["fate"], "is still missed");
    assert_eq!(verified.exit, 1);
    // The one that runs isn't named, so it has no line of its own.
    let own = format!("mutastic: {} ", runs["id"].as_str().unwrap());
    assert!(!verified.out.contains(&own), "{}", verified.out);
}

#[test]
fn explain_shows_the_one_a_twin_is_the_same_as() {
    if !twins_found() {
        return;
    }
    let (dir, _) = twins();
    let (twin, runs) = missed_twin();
    let explained = run(&[
        "explain",
        twin["id"].as_str().unwrap(),
        &dir.display().to_string(),
    ]);
    let line = matching(&explained.out, &twins_pattern("explain"));
    assert_eq!(&line["twin"], twin["id"].as_str().unwrap());
    assert_eq!(&line["runs"], runs["id"].as_str().unwrap());
    assert!(explained.out.contains("MISSED"), "{}", explained.out);
}

/// A copy of the twins' copy, its run record with it, so ignoring one changes no other check's.
fn twins_copy(label: &str) -> PathBuf {
    let (dir, _) = twins();
    let copy = own_dir().join(label);
    let _ = std::fs::remove_dir_all(&copy);
    let status = Command::new("cp")
        .arg("-R")
        .arg(dir)
        .arg(&copy)
        .status()
        .unwrap();
    assert!(status.success(), "cp -R {}", dir.display());
    copy
}

#[test]
fn ignoring_a_twin_records_the_decision_for_the_one_that_runs() {
    if !twins_found() {
        return;
    }
    let (twin, runs) = missed_twin();
    let copy = twins_copy("contract-twins-ignored");
    let twin_id = twin["id"].as_str().unwrap();
    let runs_id = runs["id"].as_str().unwrap();
    let given = copy.display().to_string();
    let ignored = run(&["ignore", twin_id, &given, "--reason=tested elsewhere"]);
    let line = matching(&ignored.out, &twins_pattern("ignore"));
    assert_eq!(&line["runs"], runs_id);
    let kept = std::fs::read_to_string(copy.join(".mutastic/ignores.yaml")).unwrap();
    assert!(kept.contains(&format!("id: {runs_id}")), "{kept}");
    assert!(!kept.contains(&format!("id: {twin_id}")), "{kept}");
}

#[test]
fn an_ignore_of_a_twin_holds_for_the_one_that_runs() {
    if !twins_found() {
        return;
    }
    let (twin, runs) = missed_twin();
    let copy = twins_copy("contract-twins-kept");
    std::fs::create_dir_all(copy.join(".mutastic")).unwrap();
    std::fs::write(
        copy.join(".mutastic/ignores.yaml"),
        format!(
            "ignores:\n  - id: {}\n    at: 'positive(_:), line {}'\n    change: '`n > 0` is always true'\n    code: 'return n > 0'\n    reason: 'tested elsewhere'\n",
            twin["id"].as_str().unwrap(),
            twin["location"]["line"]
        ),
    )
    .unwrap();
    let runs_id = runs["id"].as_str().unwrap();
    let verified = run(&["verify", runs_id, &copy.display().to_string()]);
    assert!(
        verified.out.contains(&format!(
            "mutastic: {runs_id} is skipped (user: tested elsewhere"
        )),
        "{}",
        verified.out
    );
    assert_eq!(verified.exit, 0);
}
