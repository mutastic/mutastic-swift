//! Running `xcodebuild` and `xcresulttool` on a Mac, as [`super::xcodebuild`] writes their command
//! lines and [`super::results`] and [`super::printed`] read what they say.
//!
//! The run of a mutant's tests is limited in time, and past it the run is killed with everything
//! it started: `xcodebuild` runs the tests in an `xctest` process of its own, which a kill of
//! `xcodebuild` alone leaves running (the survey's A4, at 240% CPU), so each starts as its own
//! process group, and the group is killed. A killed run's result bundle can't be read, so what it
//! printed says which tests it was in.
//!
//! The live mutant reaches the tests as `TEST_RUNNER_` variables, which `xcodebuild` passes on to
//! the test process without the prefix, on a Mac and in the simulator alike (checked with Xcode
//! 26.6).

use std::ffi::OsString;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::printed;
use super::results::{self, Summary};
use super::xcodebuild;
use crate::build::settle;
use crate::project::xcode::pbxproj::XcodeVersion;
use crate::runner::{Outcome, Report};

/// Each display name a result bundle has shown, with its test's identifier: a killed run's bundle
/// can't be read, and what it printed names a Swift Testing test with a display name by that name
/// alone.
static DISPLAY_NAMES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// How often a running process is checked on.
const POLL: Duration = Duration::from_millis(50);

/// The prefix `xcodebuild` takes off a variable it passes to the test process.
const TO_TESTS: &str = "TEST_RUNNER_";

/// The variables `environment`, each with the prefix that has `xcodebuild` pass it to the tests.
pub fn for_tests(environment: &[(OsString, OsString)]) -> Vec<(OsString, OsString)> {
    environment
        .iter()
        .map(|(name, value)| {
            let mut prefixed = OsString::from(TO_TESTS);
            prefixed.push(name);
            (prefixed, value.clone())
        })
        .collect()
}

/// `build-for-testing`, in the copy, as the settle builds it: whether it passed, and what it
/// printed, where the compiler's errors are.
pub fn build(build: &xcodebuild::Build, copy: &Path) -> io::Result<settle::Build> {
    let output = Command::new("xcodebuild")
        .args(build.arguments())
        .current_dir(copy)
        .output()?;
    Ok(settle::Build {
        passed: output.status.success(),
        output: format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    })
}

/// The Mac's Xcode, as `xcodebuild -version` says it.
pub fn installed() -> Option<XcodeVersion> {
    let output = Command::new("xcodebuild").arg("-version").output().ok()?;
    XcodeVersion::of_xcodebuild(&String::from_utf8_lossy(&output.stdout))
}

/// What a run of some tests said: each test's result, and what xcodebuild printed on each stream.
#[derive(Debug, Clone, Default)]
pub struct Ran {
    pub report: Report,
    pub stdout: String,
    pub stderr: String,
}

/// A run of some tests, `run`'s, with `environment` passed to them, within `limit`, its result
/// bundle in `run.result_bundle`: each test's result, or for a killed run, the tests it left
/// unfinished, timed out.
pub fn test(
    run: &xcodebuild::Run,
    environment: &[(OsString, OsString)],
    limit: Option<Duration>,
) -> io::Result<Ran> {
    let _ = std::fs::remove_dir_all(&run.result_bundle);
    let mut command = Command::new("xcodebuild");
    command
        .args(run.arguments())
        .envs(for_tests(environment))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let child = command.spawn()?;
    let watcher = watch(child.id());
    let finished = finish(child, limit);
    if let Some(mut watcher) = watcher {
        // The run is over, so its watcher is no longer needed: it's reaped here, not left a
        // zombie for each run.
        let _ = watcher.kill();
        let _ = watcher.wait();
    }
    let finished = finished?;
    let report = judged(run, &finished)?;
    Ok(Ran {
        report,
        stdout: finished.stdout,
        stderr: finished.stderr,
    })
}

/// Each test's result, from the result bundle, or for a killed run, from what it printed.
fn judged(run: &xcodebuild::Run, finished: &Finished) -> io::Result<Report> {
    let printed = printed::read(&finished.stdout, &finished.stderr);
    if finished.timed_out {
        return Ok(timed_out(&run.only, &printed));
    }
    let tests = tool(&["get", "test-results", "tests"], &run.result_bundle);
    let summary = tool(&["get", "test-results", "summary"], &run.result_bundle);
    let (Some(tests), Some(summary)) = (tests, summary) else {
        // No bundle to read: xcodebuild stopped before the tests ran, or they never started.
        return Ok(Report::default());
    };
    remember(results::display_names(&tests));
    let mut report = results::report(&tests).map_err(io::Error::other)?;
    let counts = Summary::read(&summary).map_err(io::Error::other)?;
    let selected: Vec<String> = run.only.iter().map(xcodebuild::Test::identifier).collect();
    if results::ran(&counts, &report, &selected).is_err() {
        // A2: none of the tests given ran, whatever xcodebuild said. No test started, so the run
        // is no verdict.
        return Ok(Report::default());
    }
    report.ended = true;
    Ok(report)
}

/// A killed run, from what it printed: each test given that crashed its process crashed, and each
/// that started and never finished timed out, as it was running when the time ran out. A crash
/// is the run's verdict, whatever was still running: the run was killed only for the time the
/// bundle's restarts took.
fn timed_out(only: &[xcodebuild::Test], printed: &printed::Printed) -> Report {
    let named = DISPLAY_NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let result = |started: &printed::Started, outcome: Outcome| {
        let test = only.iter().find(|test| {
            printed_as(test) == started.name
                || named
                    .iter()
                    .any(|(name, id)| *name == started.name && *id == test.identifier())
        })?;
        Some(crate::runner::TestResult {
            test: crate::runner::TestId {
                library: test.library,
                id: test.identifier(),
            },
            outcome,
            took: None,
        })
    };
    let crashed: Vec<_> = printed
        .crashed
        .iter()
        .filter_map(|started| result(started, Outcome::Crashed))
        .collect();
    let unfinished = printed
        .unfinished
        .iter()
        .filter_map(|started| result(started, Outcome::TimedOut));
    Report {
        timed_out: crashed.is_empty(),
        results: crashed.into_iter().chain(unfinished).collect(),
        ended: false,
        signal: None,
    }
}

/// Keeps the display names a bundle showed, once each.
fn remember(names: Vec<(String, String)>) {
    let mut kept = DISPLAY_NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for name in names {
        if !kept.contains(&name) {
            kept.push(name);
        }
    }
}

/// The name a test's run prints it by: XCTest's `Class/test`, Swift Testing's `test()`.
fn printed_as(test: &xcodebuild::Test) -> String {
    match test.library {
        crate::runner::Library::XCTest => format!(
            "{}/{}",
            test.suites.last().map_or("", String::as_str),
            test.name.trim_end_matches("()")
        ),
        crate::runner::Library::SwiftTesting if test.name.ends_with(')') => test.name.clone(),
        crate::runner::Library::SwiftTesting => format!("{}()", test.name),
    }
}

/// What `xcrun xcresulttool <words> --path <bundle>` prints, when it can read the bundle.
fn tool(words: &[&str], bundle: &Path) -> Option<String> {
    let output = Command::new("xcrun")
        .arg("xcresulttool")
        .args(words)
        .arg("--path")
        .arg(bundle)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// How a run ended: killed for its limit or not, and what it printed on each stream.
struct Finished {
    timed_out: bool,
    stdout: String,
    stderr: String,
}

/// How long the output is waited for once a run is killed: a process the kill missed may still
/// hold its pipes, and the run mustn't wait on it.
const AFTER_A_KILL: Duration = Duration::from_secs(5);

/// A running `xcodebuild`, killed with its group when it's dropped unless it finished: a panic, or
/// a run stopped by Ctrl-C or a kill, leaves no `xcodebuild` or `xctest` behind.
struct Running {
    child: Child,
    finished: bool,
}

impl Drop for Running {
    fn drop(&mut self) {
        if !self.finished {
            kill_group(&mut self.child);
        }
    }
}

/// Waits for `child` until `limit`, or until mutastic is told to stop, then kills its process
/// group: `xcodebuild` and the test process it started.
fn finish(mut child: Child, limit: Option<Duration>) -> io::Result<Finished> {
    let stdout = child.stdout.take().map(read_all);
    let stderr = child.stderr.take().map(read_all);
    let mut running = Running {
        child,
        finished: false,
    };
    let deadline = limit.map(|limit| Instant::now() + limit);
    let timed_out = loop {
        if running.child.try_wait()?.is_some() {
            running.finished = true;
            break false;
        }
        let late = deadline.is_some_and(|deadline| Instant::now() >= deadline);
        if late || tastic_terminal::stopping() {
            kill_group(&mut running.child);
            running.finished = true;
            break true;
        }
        std::thread::sleep(POLL);
    };
    let wait = if timed_out { Some(AFTER_A_KILL) } else { None };
    Ok(Finished {
        timed_out,
        stdout: collected(stdout, wait),
        stderr: collected(stderr, wait),
    })
}

/// What watches a run's process group for mutastic: once mutastic is gone, killed by a signal its
/// handler re-raises or by SIGKILL, which no code of its own outlives, the group and its children
/// are killed too. It ends by itself when the group does.
/// The program `kill`, through `env`: a shell's own `kill` may not take `--` before a group.
const WATCHER: &str = r#"mutastic=$1; group=$2
while env kill -0 "$mutastic" 2>/dev/null && env kill -0 -- "-$group" 2>/dev/null; do sleep 1; done
if ! env kill -0 "$mutastic" 2>/dev/null; then
  pkill -KILL -P "$group" 2>/dev/null
  env kill -s KILL -- "-$group" 2>/dev/null
fi"#;

/// A watcher for the process group `group`, in a group of its own, so a kill of either leaves the
/// other.
fn watch(group: u32) -> Option<Child> {
    watch_for(std::process::id(), group)
}

/// A watcher for the group `group` on behalf of the process `mutastic`.
fn watch_for(mutastic: u32, group: u32) -> Option<Child> {
    let mut watcher = Command::new("sh");
    watcher
        .args(["-c", WATCHER, "mutastic-watch"])
        .arg(mutastic.to_string())
        .arg(group.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut watcher, 0);
    watcher.spawn().ok()
}

/// SIGKILL for `child`, its children, and every process in its group, then waits for it.
fn kill_group(child: &mut Child) {
    let pid = child.id().to_string();
    let group = format!("-{pid}");
    let _ = Command::new("pkill")
        .args(["-KILL", "-P", &pid])
        .stderr(Stdio::null())
        .status();
    let killed = Command::new("kill")
        .args(["-s", "KILL", "--", &group])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !killed {
        let _ = child.kill();
    }
    let _ = child.wait();
}

/// A pipe read on a thread of its own, its bytes sent when it closes.
fn read_all(mut pipe: impl Read + Send + 'static) -> std::sync::mpsc::Receiver<Vec<u8>> {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        let _ = send.send(bytes);
    });
    receive
}

/// What a pipe's reader read, waiting `wait` at most, or until it closes.
fn collected(reader: Option<std::sync::mpsc::Receiver<Vec<u8>>>, wait: Option<Duration>) -> String {
    let Some(reader) = reader else {
        return String::new();
    };
    let bytes = match wait {
        Some(wait) => reader.recv_timeout(wait).unwrap_or_default(),
        None => reader.recv().unwrap_or_default(),
    };
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::Library;

    #[test]
    fn the_mutants_variables_go_to_the_tests_with_xcodebuilds_prefix() {
        let passed = for_tests(&[
            ("MUTASTIC_ACTIVE".into(), "7".into()),
            ("SWIFT_DETERMINISTIC_HASHING".into(), "1".into()),
        ]);
        assert_eq!(
            passed,
            [
                (
                    OsString::from("TEST_RUNNER_MUTASTIC_ACTIVE"),
                    OsString::from("7")
                ),
                (
                    OsString::from("TEST_RUNNER_SWIFT_DETERMINISTIC_HASHING"),
                    OsString::from("1")
                ),
            ]
        );
    }

    #[test]
    fn a_killed_runs_unfinished_tests_timed_out() {
        let only = vec![
            xcodebuild::Test {
                target: "OutcomesTests".to_owned(),
                suites: vec!["OutcomesXCTests".to_owned()],
                name: "testHangs()".to_owned(),
                library: Library::XCTest,
            },
            xcodebuild::Test {
                target: "OutcomesTests".to_owned(),
                suites: vec!["OutcomesSwiftTests".to_owned()],
                name: "hangs".to_owned(),
                library: Library::SwiftTesting,
            },
        ];
        let printed = printed::read(
            "Test Case '-[OutcomesTests.OutcomesXCTests testHangs]' started.\n\
             \u{25c7} Test hangs() started.\n",
            "",
        );
        let report = timed_out(&only, &printed);
        assert!(report.timed_out && !report.ended);
        let ids: Vec<(&str, &Outcome)> = report
            .results
            .iter()
            .map(|result| (result.test.id.as_str(), &result.outcome))
            .collect();
        assert_eq!(
            ids,
            [
                (
                    "OutcomesTests/OutcomesXCTests/testHangs",
                    &Outcome::TimedOut
                ),
                (
                    "OutcomesTests/OutcomesSwiftTests/hangs()",
                    &Outcome::TimedOut
                ),
            ]
        );
    }

    /// A test named by its display name that crashes the bundle, as a killed run printed it, is a
    /// crash, the catch, and the test running after the restart timed out.
    #[test]
    fn a_killed_run_names_a_crashed_test_by_its_display_name() {
        let test = |name: &str| xcodebuild::Test {
            target: "AppTests".to_owned(),
            suites: vec!["Ledger".to_owned()],
            name: name.to_owned(),
            library: Library::SwiftTesting,
        };
        let only = vec![test("paysInFull()"), test("roundsDown()")];
        remember(vec![
            (
                "Pays in full".to_owned(),
                "AppTests/Ledger/paysInFull()".to_owned(),
            ),
            (
                "Rounds down".to_owned(),
                "AppTests/Ledger/roundsDown()".to_owned(),
            ),
        ]);
        let printed = printed::read(
            "\u{25c7} Test \"Pays in full\" started.\n\
             Fatal error: Index out of range\n\
             Restarting after unexpected exit, crash, or test timeout; summary will …\n\
             \u{25c7} Test \"Rounds down\" started.\n",
            "",
        );
        let report = timed_out(&only, &printed);
        assert!(!report.timed_out && !report.ended);
        let ids: Vec<(&str, &Outcome)> = report
            .results
            .iter()
            .map(|result| (result.test.id.as_str(), &result.outcome))
            .collect();
        assert_eq!(
            ids,
            [
                ("AppTests/Ledger/paysInFull()", &Outcome::Crashed),
                ("AppTests/Ledger/roundsDown()", &Outcome::TimedOut),
            ]
        );
    }

    /// Once the process a run belongs to is gone, its watcher kills the run's group: here a
    /// `sleep` stands in for `xcodebuild`, and a process that ends in a second for mutastic.
    #[cfg(unix)]
    #[test]
    fn a_runs_group_is_killed_once_mutastic_is_gone() {
        let start = |seconds: &str| {
            let mut command = Command::new("sleep");
            command.arg(seconds);
            std::os::unix::process::CommandExt::process_group(&mut command, 0);
            command.spawn().unwrap_or_else(|error| panic!("{error}"))
        };
        let mut run = start("600");
        let mut mutastic = start("1");
        let mut watcher =
            watch_for(mutastic.id(), run.id()).unwrap_or_else(|| panic!("no watcher"));
        let _ = mutastic.wait();
        let deadline = Instant::now() + Duration::from_secs(10);
        let ended = loop {
            if let Ok(Some(status)) = run.try_wait() {
                break Some(status);
            }
            if Instant::now() > deadline {
                break None;
            }
            std::thread::sleep(POLL);
        };
        let _ = watcher.wait();
        if ended.is_none() {
            let _ = run.kill();
            let _ = run.wait();
        }
        assert!(ended.is_some(), "the run's group outlived mutastic");
    }
}
