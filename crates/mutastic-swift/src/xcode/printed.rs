//! What `xcodebuild test-without-building` prints, stdout and stderr together: which tests started
//! and which finished, in each library's words, whether the bundle was restarted after a crash,
//! and how xcodebuild said the run went. A run killed for its time limit leaves a result bundle
//! that can't be read (the survey's A4), so this is all there is to say which test it was in.
//!
//! XCTest says `Test Case '-[Module.Class test]' started.` and then `passed`, `failed` or
//! `skipped`; Swift Testing says `◇ Test passes() started.` and then `✔ … passed`, `✘ … failed`
//! or `━ … passed … with 1 known issue`, its test named without its suite. Some of Swift
//! Testing's lines start with a zero-width space, which is passed over. xcodebuild puts its last
//! word on a failed run, `** TEST EXECUTE FAILED **`, on stderr, and on a run that passed on
//! stdout.

use crate::runner::Library;

/// How xcodebuild said the run went, on its last line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    Succeeded,
    /// The tests ran and some failed or crashed.
    Failed,
    /// The build `test-without-building` checks first failed: nothing ran.
    BuildFailed,
}

/// A test that started, by its library and its name as it printed it: XCTest's `Class/test`,
/// Swift Testing's `test()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    pub library: Library,
    pub name: String,
}

/// What the output says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Printed {
    /// The tests that started and never said how they went, in the order they started: the one a
    /// killed run was in.
    pub unfinished: Vec<Started>,
    /// How many times the bundle was started again after a crash.
    pub restarts: usize,
    /// xcodebuild's last word, if it had one.
    pub said: Option<Said>,
}

impl Printed {
    /// `started` began, or, `finished`, said how it went: the last of its name that began ended.
    fn saw(&mut self, started: Started, finished: bool) {
        if !finished {
            self.unfinished.push(started);
            return;
        }
        if let Some(at) = self.unfinished.iter().rposition(|s| *s == started) {
            self.unfinished.remove(at);
        }
    }
}

/// What `stdout` and `stderr`, a run's output, say.
pub fn read(stdout: &str, stderr: &str) -> Printed {
    let mut printed = Printed::default();
    for line in stdout.lines().chain(stderr.lines()) {
        let line = line.trim_start_matches('\u{200b}').trim_end();
        if line.starts_with("Restarting after unexpected exit, crash, or test timeout") {
            printed.restarts += 1;
            continue;
        }
        match line {
            "** TEST EXECUTE SUCCEEDED **" => printed.said = Some(Said::Succeeded),
            "** TEST EXECUTE FAILED **" => printed.said = Some(Said::Failed),
            "** TEST BUILD FAILED **" | "** BUILD FAILED **" => {
                printed.said = Some(Said::BuildFailed);
            }
            _ => {}
        }
        if let Some((started, finished)) = xctest(line).or_else(|| swift_testing(line)) {
            printed.saw(started, finished);
        }
    }
    printed
}

/// XCTest's `Test Case '-[Module.Class test]' started.`, or one saying how it went: the test, and
/// whether it finished.
fn xctest(line: &str) -> Option<(Started, bool)> {
    let rest = line.strip_prefix("Test Case '-[")?;
    let (name, said) = rest.split_once("]' ")?;
    let (class, test) = name.split_once(' ')?;
    let class = class.rsplit('.').next().unwrap_or(class);
    let finished = ["passed", "failed", "skipped"]
        .iter()
        .any(|word| said.starts_with(word));
    if !finished && !said.starts_with("started") {
        return None;
    }
    Some((
        Started {
            library: Library::XCTest,
            name: format!("{class}/{test}"),
        },
        finished,
    ))
}

/// Swift Testing's `◇ Test passes() started.`, or `✔`, `✘` or `━` saying it ended: the test, and
/// whether it finished. A test's issue (`recorded an issue`) isn't its end.
fn swift_testing(line: &str) -> Option<(Started, bool)> {
    let mut characters = line.chars();
    let symbol = characters.next()?;
    let rest = characters.as_str().strip_prefix(" Test ")?;
    let (name, said) = rest
        .split_once(") ")
        .map(|(name, said)| (format!("{name})"), said))?;
    let finished = match symbol {
        '◇' if said.starts_with("started") => false,
        '✔' | '✘' | '━' if said.starts_with("passed") || said.starts_with("failed") => true,
        _ => return None,
    };
    Some((
        Started {
            library: Library::SwiftTesting,
            name,
        },
        finished,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_that_started_and_never_ended_is_unfinished() {
        let stdout = "Test Case '-[OutcomesTests.OutcomesXCTests testPasses]' started.\n\
                      Test Case '-[OutcomesTests.OutcomesXCTests testPasses]' passed (0.091 seconds).\n\
                      Test Case '-[OutcomesTests.OutcomesXCTests testHangs]' started.\n\
                      \u{25c7} Test passes() started.\n\
                      \u{2714} Test passes() passed after 0.001 seconds.\n\
                      \u{200b}\u{25c7} Test knownIssue() started.\n\
                      \u{2501} Test knownIssue() recorded a known issue at A.swift:10:57: x\n\
                      \u{2501} Test knownIssue() passed after 0.001 seconds with 1 known issue.\n\
                      \u{25c7} Test hangs() started.\n";
        let printed = read(stdout, "");
        assert_eq!(
            printed.unfinished,
            [
                Started {
                    library: Library::XCTest,
                    name: "OutcomesXCTests/testHangs".to_owned()
                },
                Started {
                    library: Library::SwiftTesting,
                    name: "hangs()".to_owned()
                },
            ]
        );
        assert_eq!(printed.said, None);
    }

    #[test]
    fn reads_the_last_word_on_either_stream_and_each_restart() {
        let printed = read(
            "Restarting after unexpected exit, crash, or test timeout; summary will include …\n",
            "Failing tests:\n\tOutcomesXCTests.testCrashes()\n\n** TEST EXECUTE FAILED **\n",
        );
        assert_eq!(printed.restarts, 1);
        assert_eq!(printed.said, Some(Said::Failed));
        assert_eq!(
            read("** TEST EXECUTE SUCCEEDED **\n", "").said,
            Some(Said::Succeeded)
        );
    }
}
