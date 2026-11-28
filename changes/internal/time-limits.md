- **Tests are timed, and a run that hangs is killed.** Each test's time is read from what its
  library says (Swift Testing's event instants, XCTest's printed seconds and xUnit `time`). A run
  given a limit is killed when it passes it: the run is `timed_out`, not crashed, and the tests it
  was in are `TimedOut`. `runner::baseline` refuses a red baseline, naming the tests that failed,
  hung or crashed (`red-baseline`), and a baseline in which nothing started; a green one limits
  each mutant's run to five times what its tests took, and a second, or ten seconds.
