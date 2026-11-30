//! Running a project's tests, and reading what they did. Each test library says what it ran in its
//! own way, so each has a reader here, and every reader gives the same [`Report`]: a result for
//! each test it saw, and whether the run reached its end. A run that didn't (a trap, a signal, a
//! kill) is a crash, and the tests it started but didn't finish are named, so the one that crashed
//! it can be found by running them again on their own.

pub mod baseline;
pub mod binary;
pub mod blame;
pub mod origin;
pub mod swift_testing;
pub mod xctest;

/// The test library that ran a test, kept with it: a test is selected again in its library's own
/// words, and each library says what it did in its own output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Library {
    /// Swift Testing (`@Test`), which says what it does in its event stream.
    SwiftTesting,
    /// XCTest (`XCTestCase`), which says it in its xUnit file and on stdout.
    XCTest,
}

/// A test, as its library names it: Swift Testing's ID,
/// `Module.Suite/name()/File.swift:12:6`, or XCTest's `Module.Class/testName`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TestId {
    /// The library that runs it.
    pub library: Library,
    /// Its name in that library.
    pub id: String,
}

/// What became of one test in one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It ran and recorded no issue.
    Passed,
    /// It recorded an issue, each with what the library said of it.
    Failed {
        /// What each issue says, in the order they were recorded.
        issues: Vec<String>,
    },
    /// It didn't run: skipped or disabled, with what the library said of why.
    Skipped {
        /// The library's words for it, if it said any.
        reason: Option<String>,
    },
    /// It started and the run ended before it did: the run crashed, or was killed, while it ran.
    Unfinished,
    /// Run on its own, it ended the process: a trap, or a signal, that the run it was in ended on
    /// too. Only crash blame says it, having run the test alone ([`blame`]).
    Crashed,
    /// It was still running when the run's time limit ran out, and the run was killed.
    TimedOut,
}

/// One test's result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestResult {
    /// The test.
    pub test: TestId,
    /// What became of it.
    pub outcome: Outcome,
    /// How long it took, as its library timed it, when it says: a mutant's run is limited by what
    /// its tests took in the baseline.
    pub took: Option<std::time::Duration>,
}

/// What a run of tests did, as one library's output says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Each test it saw, in the order it started them; a test it skipped where it skipped it.
    pub results: Vec<TestResult>,
    /// Whether the run reached its end. One that didn't crashed, whatever its tests say.
    pub ended: bool,
    /// Whether the run was killed for running past its time limit: it didn't end, and didn't crash.
    pub timed_out: bool,
    /// The signal that ended the process, when one did and it wasn't the run's own for a timeout.
    pub signal: Option<i32>,
}

impl Report {
    /// This run's report and `other`'s, of the same run: their results together, and ended only if
    /// both did.
    pub fn join(&mut self, other: Report) {
        self.results.extend(other.results);
        self.ended &= other.ended;
        self.timed_out |= other.timed_out;
        self.signal = self.signal.or(other.signal);
    }

    /// The run was killed for its time limit: it didn't end, and the tests it was in timed out.
    pub fn mark_timed_out(&mut self) {
        self.ended = false;
        self.timed_out = true;
        for result in &mut self.results {
            if result.outcome == Outcome::Unfinished {
                result.outcome = Outcome::TimedOut;
            }
        }
    }

    /// Whether the run ended before its end, not for its time limit: a trap or a signal ends a
    /// test process whole.
    pub fn crashed(&self) -> bool {
        !self.ended && !self.timed_out
    }

    /// Whether any test started. A run that ended or crashed before one did judged nothing: a
    /// launcher that couldn't load the bundle, never a catch.
    pub fn started_any(&self) -> bool {
        self.results
            .iter()
            .any(|result| !matches!(result.outcome, Outcome::Skipped { .. }))
    }

    /// The tests that started and didn't finish: one of them crashed the run.
    pub fn unfinished(&self) -> impl Iterator<Item = &TestId> {
        self.results
            .iter()
            .filter(|result| result.outcome == Outcome::Unfinished)
            .map(|result| &result.test)
    }

    /// The tests that recorded an issue.
    pub fn failed(&self) -> impl Iterator<Item = &TestId> {
        self.results
            .iter()
            .filter(|result| matches!(result.outcome, Outcome::Failed { .. }))
            .map(|result| &result.test)
    }
}
