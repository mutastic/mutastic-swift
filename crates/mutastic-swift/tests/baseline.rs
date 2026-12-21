//! A baseline keeps the mutants that timed out when it was taken, and `run --fail-on-new` says one
//! that's missed now rather than call it new (mutastic decision 85), as the Rust edition does: the
//! file and the lines are held here to the Rust edition's text, line for line.
#![cfg(any(target_os = "linux", target_os = "macos"))]

mod common;

use mutastic_swift::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The pricing sample's one miss: `total >= 100` becomes `total > 100` in `discount`.
const MISS: &str = "m86f9a31d";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The site finder, built as the helper's tests build it.
fn synsites() -> PathBuf {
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
}

/// Runs mutastic in `package`, giving its exit code and what it printed.
fn mutastic(package: &Path, args: &[&str]) -> (Option<i32>, String) {
    let output = common::mutastic()
        .args(args)
        .env("MUTASTIC_SWIFT_SYNSITES", synsites())
        .current_dir(package)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    let errors = String::from_utf8_lossy(&output.stderr);
    (output.status.code(), format!("{said}{errors}"))
}

/// The shares' events again, with the miss finishing as a timeout instead: what a slower machine
/// records for a mutant whose tests don't finish in time.
fn timed_out(shares: &Path, copy: &Path) {
    let folders = std::fs::read_dir(shares).unwrap_or_else(|error| panic!("{error}"));
    for share in folders.map(|share| share.unwrap_or_else(|error| panic!("{error}")).path()) {
        let events = std::fs::read_to_string(share.join("events.jsonl"))
            .unwrap_or_else(|error| panic!("{error}"));
        let slow: Vec<String> = events
            .lines()
            .map(|line| {
                if line.contains(&format!("\"id\":\"{MISS}\"")) {
                    line.replace("\"status\":\"Survived\"", "\"status\":\"Timeout\"")
                } else {
                    line.to_string()
                }
            })
            .collect();
        let folder = copy.join(share.file_name().unwrap_or_default());
        std::fs::create_dir_all(&folder).unwrap_or_else(|error| panic!("{error}"));
        std::fs::write(folder.join("events.jsonl"), slow.join("\n") + "\n")
            .unwrap_or_else(|error| panic!("{error}"));
    }
}

/// A copy of the pricing sample, run in two shares, and its baseline taken from the same shares
/// with the miss timed out.
struct Taken {
    _held: Scratch,
    sample: PathBuf,
    shares: PathBuf,
}

fn taken_where_the_miss_timed_out(name: &str) -> Taken {
    let held = Scratch::new(name).unwrap_or_else(|error| panic!("{error}"));
    let sample = held.path().join("pricing");
    mutastic_swift::project::copy::copy_package(&repository().join("samples/pricing"), &sample)
        .unwrap_or_else(|error| panic!("{error}"));
    for share in ["--shard=1/2", "--shard=2/2"] {
        let (code, said) = mutastic(&sample, &["run", share, "--threshold=0", "--report=json"]);
        assert_eq!(code, Some(0), "{share}: {said}");
    }
    let shares = sample.join(".build/mutastic/shares");
    let slow = held.path().join("slow-shares");
    timed_out(&shares, &slow);
    let (code, said) = mutastic(
        &sample,
        &["baseline", &format!("--from-shards={}", slow.display())],
    );
    assert_eq!(code, Some(0), "{said}");
    Taken {
        _held: held,
        sample,
        shares,
    }
}

/// `run --from-shards --fail-on-new` on the shares as they finished, in `format`, with `more`.
fn judged(taken: &Taken, format: &str, more: &[&str]) -> (Option<i32>, String) {
    let from_shards = format!("--from-shards={}", taken.shares.display());
    let mut args = vec![
        "run",
        &from_shards,
        "--fail-on-new",
        "--report=none",
        format,
    ];
    args.extend_from_slice(more);
    mutastic(&taken.sample, &args)
}

/// The baseline keeps the miss that timed out under `timeouts:`, after the misses, under the
/// contract's comment line, laid out as the Rust edition's `baseline::write` lays it out.
#[test]
fn a_baseline_keeps_the_mutants_that_timed_out() {
    let taken = taken_where_the_miss_timed_out("baseline-keeps-timeouts");
    let written = std::fs::read_to_string(taken.sample.join(".mutastic/baseline.yaml"))
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(
        written.ends_with(&format!(
            "operators: defaults\n\
             baseline:\n\
             # These timed out when the baseline was taken, which counts as caught: one missed now isn't new.\n\
             timeouts:\n  \
             - id: {MISS}\n    \
             at: 'Pricing.discount, line 12'\n    \
             change: '`>=` becomes `>`'\n"
        )),
        "{written}"
    );
}

/// On a machine that finishes it, the miss is the baseline's timeout, not a new one: the run
/// passes, and the Score row and the agent verdict line end saying it, in the Rust edition's words.
#[test]
fn a_timeout_in_the_baseline_missed_now_is_said_and_isnt_new() {
    let taken = taken_where_the_miss_timed_out("baseline-timeout-missed");
    let (code, said) = judged(&taken, "--format=full", &[]);
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.lines().any(|line| line
            == format!(
                "     Score  90.9%  [PASS] No new misses: 0 in the baseline; 1 timed out in the \
                 baseline and is missed now: {MISS}."
            )),
        "{said}"
    );
    let (code, said) = judged(&taken, "--format=agent", &[]);
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.starts_with(&format!(
            "mutastic: PASS · no new misses, 0 in the baseline; 1 timed out in the baseline and is \
             missed now: {MISS} · score 90.9% (threshold not applied) · "
        )),
        "{said}"
    );
    let (code, said) = judged(&taken, "--format=jsonl", &[]);
    assert_eq!(code, Some(0), "{said}");
    let finished: serde_json::Value = said
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|event| event["reason"] == "run-finished")
        .unwrap_or_else(|| panic!("no run-finished: {said}"));
    assert_eq!(finished["passed"], true);
    assert_eq!(finished["newMisses"], serde_json::json!([]));
    assert_eq!(finished["inBaseline"], 0);
    // A run that fails for another reason, a threshold given with it, still says it.
    let (code, said) = judged(&taken, "--format=agent", &["--threshold=95"]);
    assert_eq!(code, Some(1), "{said}");
    let verdict = said.lines().next().unwrap_or_default();
    assert!(
        verdict.contains(&format!(
            "; 1 timed out in the baseline and is missed now: {MISS} · "
        )),
        "{said}"
    );
}
