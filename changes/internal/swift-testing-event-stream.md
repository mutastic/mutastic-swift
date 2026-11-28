- **Swift Testing's event stream is read.** `runner::swift_testing` reads what `swift test
  --event-stream-output-path` writes, versions 0 to 2: each test passed, failed with what its
  issues say, skipped with why, or unfinished, and whether the run reached its end, so a crash is
  told from a run that finished and the test it was in is named. Tested on streams recorded from
  real runs in CI's image.
