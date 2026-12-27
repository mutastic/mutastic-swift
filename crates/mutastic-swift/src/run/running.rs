//! What the core's run of the mutants asks of the Swift edition ([`Running`]) and its progress
//! ([`Progressing`]): the run itself, coverage, the guard, records and the rest, is every edition's,
//! in the core. The edition gives it its parts, settle in the build among them, and what only it
//! knows: how a catch and a crash read, which test was running, and the toolchain.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::Path;

use mutastic_core::engine::{Caught, Running};
use mutastic_core::failure::{Code, Failure};
use mutastic_core::gate::Names;
use mutastic_core::parts::{Building, Built, Outcome, SiteFinder, Test, TestRunner};
use mutastic_core::progress::{Builder, Progressing, Terminal};
use mutastic_core::project::Project;
use mutastic_core::run::{Flaky, MutantResult};
use mutastic_core::sites::{Crate, Function};
use mutastic_core::status::Status;
use serde_json::{Map, Value};

use super::edition::{OPERATORS, Swift, Toolchain};
use super::parts::{Artifact, ONE_AT_A_TIME, UNCAPTURED};
use super::red;
use super::turned_off::TurnedOff;
use crate::runner::Library;

/// The terminal, as `tastic-terminal` reads it: the family's one crate with unsafe code, which
/// this crate leaves to it.
#[derive(Debug)]
pub struct Tty;

impl Terminal for Tty {
    type Guard = tastic_terminal::Guard;
    type Keys = tastic_terminal::Keys;
    const TAB_CLEARED: &'static str = tastic_terminal::TAB_CLEARED;

    fn guard() -> tastic_terminal::Guard {
        tastic_terminal::Guard::take()
    }
    fn keys() -> tastic_terminal::Keys {
        tastic_terminal::Keys::listen()
    }
    fn listening(keys: &tastic_terminal::Keys) -> bool {
        keys.listening()
    }
    fn tab_progress(var: impl Fn(&str) -> Option<String>) -> bool {
        tastic_terminal::tab_progress(var)
    }
    fn tab_shown(shown: bool) {
        tastic_terminal::tab_shown(shown);
    }
    fn listen_for_signals() {
        tastic_terminal::listen_for_signals();
    }
    fn stopping() -> bool {
        tastic_terminal::stopping()
    }
    fn asked() -> bool {
        tastic_terminal::asked()
    }
    fn width() -> Option<usize> {
        tastic_terminal::width()
    }
}

impl Progressing for Swift {
    /// SwiftPM's words; its build has one step. An Xcode project's are its own: see
    /// [`Running::builder`].
    const BUILDER: Builder = Builder {
        project: Cow::Borrowed("the Swift project"),
        command: Cow::Borrowed("swift"),
        unit: Cow::Borrowed("module"),
        steps: &["build"],
    };
    const COMPILER: &'static str = "swift";
    type Started = ();
    type Terminal = Tty;

    fn started(_: &Value, (): &()) -> Map<String, Value> {
        Map::new()
    }
}

/// The build's settings, as `run-started` gives them: none of the edition's own yet.
static NO_SETTINGS: Value = Value::Null;

impl Running for Swift {
    type BuildExt = ();
    type Own = ();
    type Rank = u8;
    const ONE_AT_A_TIME: &'static str = ONE_AT_A_TIME;
    const UNCAPTURED: &'static str = UNCAPTURED;

    fn find(
        &self,
        project: &Project<Self>,
        operators: &[&str],
        (): &(),
    ) -> Result<Crate<Self>, Failure> {
        SiteFinder::find(self, project, operators)
    }

    /// xcodebuild's words for an Xcode project, its scheme named; SwiftPM's for a package.
    fn builder(&self, project: &Project<Self>) -> Builder {
        let Some(xcode) = &project.ext.xcode else {
            return Self::BUILDER;
        };
        Builder {
            project: Cow::Owned(format!("the Xcode project (scheme {})", xcode.scheme)),
            command: Cow::Borrowed("xcodebuild"),
            unit: Cow::Borrowed("target"),
            steps: &["build-for-testing"],
        }
    }

    fn find_all(&self, project: &Project<Self>) -> Result<Crate<Self>, Failure> {
        SiteFinder::find(self, project, OPERATORS)
    }

    fn build(
        &self,
        project: &Project<Self>,
        found: &Crate<Self>,
        live: &BTreeSet<usize>,
        recorders: &BTreeSet<usize>,
        progress: &(dyn Fn(Building) + Sync),
    ) -> Result<Built<Artifact>, Failure> {
        let writes = crate::run::parts::Writes { live, recorders };
        self.build_recording(project, found, writes, progress)
    }

    /// A rule names a declaration as the site finder does: `Pricing.discount`.
    fn rule_paths(&self, _: &Project<Self>, path: &str) -> Vec<String> {
        vec![path.to_owned()]
    }

    fn profile((): &()) -> &Value {
        &NO_SETTINGS
    }

    fn names(&self, artifacts: &[Artifact], cwd: &Path) -> Result<Names, Failure> {
        if let Some((artifact, xcode)) = artifacts
            .first()
            .and_then(|artifact| Some((artifact, artifact.xcode.as_ref()?)))
        {
            let listed = crate::run::xcode_parts::listed(artifact, xcode)?;
            return Ok(Names {
                run: listed.run.into_iter().collect(),
                ignored: listed.skipped.into_iter().collect(),
            });
        }
        let off = TurnedOff::under(&cwd.join("Tests"));
        let (ignored, run) = self
            .list(artifacts, cwd)?
            .into_iter()
            .map(|test| test.display)
            .partition(|test| off.has(test));
        Ok(Names { run, ignored })
    }

    fn no_tests_ran(&self, project: &Project<Self>, ignored: usize) -> Failure {
        Code::NoTests.with(format!(
            "no test ran in {}, so there's nothing to judge a mutant by: {ignored} {} skipped. \
             Write a test with Swift Testing or XCTest that calls this code",
            project.given,
            if ignored == 1 { "is" } else { "are" }
        ))
    }

    fn nothing_covered(&self, project: &Project<Self>, tests: usize, functions: usize) -> Failure {
        Code::NothingCovered.with(format!(
            "{tests} {} ran and passed in {}, but reached none of the {functions} {} with mutants, \
             so a score would measure nothing. Write a test that calls this code",
            if tests == 1 { "test" } else { "tests" },
            project.given,
            if functions == 1 {
                "declaration"
            } else {
                "declarations"
            }
        ))
    }

    fn tests_fail(
        &self,
        project: &Project<Self>,
        failing: &[(&Artifact, &Test, &Outcome)],
        log: &Path,
    ) -> Failure {
        let tests: Vec<(&Test, &Outcome)> = failing
            .iter()
            .map(|&(_, test, outcome)| (test, outcome))
            .collect();
        let given = project.given.as_str();
        let xcode = project.ext.xcode.as_ref().zip(
            failing
                .first()
                .and_then(|(artifact, _, _)| artifact.xcode.as_ref()),
        );
        let runner = match xcode {
            Some((xcode, artifact)) => red::Runner::Xcode {
                given,
                xcode,
                destination: &artifact.destination,
            },
            None => red::Runner::Package {
                given,
                xctest_bundles: xctest_bundles(failing),
            },
        };
        // Shown from where mutastic runs, as the other editions show it: the workspace is whole.
        let log = mutastic_core::report::files::from_here(log);
        Code::RedBaseline.with(red::message(&tests, &runner, Path::new(&log)))
    }

    fn flaky(
        &self,
        _: &Project<Self>,
        _: &Crate<Self>,
        _: &Artifact,
        test: &Test,
        _: &BTreeSet<usize>,
    ) -> Flaky {
        Flaky {
            test: test.display.clone(),
            fails_alone: false,
            stopped: None,
            reaches: Vec::new(),
            reaches_in_test: Vec::new(),
        }
    }

    fn toolchain(&self) -> String {
        Toolchain::here().version
    }

    /// Swift Testing runs a process's tests side by side, as many as the machine has cores.
    fn test_threads(&self) -> usize {
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
    }

    /// Swift Testing's tests first, then XCTest's.
    fn rank(&self, artifact: &Artifact) -> u8 {
        match artifact.library {
            Library::SwiftTesting => 0,
            Library::XCTest => 1,
        }
    }

    /// The XCTest case that started and didn't finish: the last `Test Case '…' started` with no
    /// line after it saying how it went.
    fn running(&self, stdout: &str) -> Option<String> {
        let mut running = None;
        for line in stdout.lines() {
            let Some(rest) = line.strip_prefix("Test Case '") else {
                continue;
            };
            let Some((name, said)) = rest.split_once("' ") else {
                continue;
            };
            running = said.starts_with("started").then(|| name.to_owned());
        }
        running
    }

    /// A process that died with no test failing: a trap the mutant set off, caught by the crash,
    /// not by a test's check, so no test is named.
    fn crashed(
        &self,
        result: &mut MutantResult,
        _: Option<&str>,
        first: &Outcome,
        again: &Outcome,
    ) {
        let signal = first.signal.or(again.signal).map_or_else(
            || "an abnormal exit".to_owned(),
            |signal| format!("signal {signal}"),
        );
        result.status = Status::Killed;
        result.killed_with = Some(format!("crash: {signal}"));
    }

    /// How a test failed, from what the run said of its first issue: a failed check (`#expect`,
    /// `XCTAssert…`), caught by assertion, or a thrown error, caught by the error, not by an
    /// assertion. Its origin is `assertion` or `unknown` ([`crate::runner::origin`]).
    fn caught(&self, _: &Path, name: Option<&str>, output: &str) -> Caught {
        let origin = name.map_or("unknown", |name| crate::runner::origin::of(output, name));
        Caught {
            with: name.map_or_else(
                || "failed".to_owned(),
                |name| crate::runner::origin::caught_with(output, name),
            ),
            by_assertion: origin == "assertion",
            input: None,
            origin: Some(origin.to_owned()),
        }
    }

    /// The mutant's own tests first, then by name: [`super::edition::listed`].
    fn listed(&self, function: &Function<Self>, tests: &mut [String]) {
        super::edition::listed(&function.path, &function.module, tests);
    }

    /// The probes' suggester, for a SwiftPM package whose build has probes
    /// ([`crate::run::suggest`]).
    fn suggester<'a>(
        &'a self,
        project: &Project<Self>,
        found: &'a Crate<Self>,
        built: &'a Built<Artifact>,
        options: &mutastic_core::engine::Options<Self::Own>,
    ) -> Option<mutastic_core::engine::Suggester<'a>> {
        let suggestions =
            crate::run::suggest::Suggestions::new(self, project, found, built, options)?;
        Some(Box::new(move |result| suggestions.suggest(result)))
    }

    fn run_ext(&self, toolchain: String, _: Option<&()>, (): &()) -> Toolchain {
        Toolchain { version: toolchain }
    }
}

/// The XCTest bundle each failing test's artifact runs, by the artifact's index, as a path in the
/// package: `.build/debug/ShopPackageTests.xctest`. Swift Testing's artifacts and Swift Build's
/// `-test-runner`s, which `xcrun xctest` doesn't load, aren't in it.
fn xctest_bundles(
    failing: &[(&Artifact, &Test, &Outcome)],
) -> std::collections::BTreeMap<usize, std::path::PathBuf> {
    failing
        .iter()
        .filter(|(artifact, _, _)| {
            artifact.library == Library::XCTest
                && artifact.bundle.extension().is_some_and(|e| e == "xctest")
        })
        .filter_map(|(artifact, test, _)| {
            let bundle = artifact.bundle.strip_prefix(&artifact.directory).ok()?;
            Some((test.artifact, bundle.to_path_buf()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_running_test_is_the_one_that_started_and_never_ended() {
        let stdout = "Test Case 'A.testOne' started at 1\n\
                      Test Case 'A.testOne' passed (0.001 seconds)\n\
                      Test Case 'A.testTwo' started at 2\n";
        assert_eq!(
            Swift::default().running(stdout).as_deref(),
            Some("A.testTwo")
        );
        assert_eq!(
            Swift::default().running("Test Case 'A.t' passed (0.1 seconds)\n"),
            None
        );
    }
}
