- **The test that crashed a run is named.** One trap ends the whole test process, and Swift
  Testing runs several tests at once, so a run that crashed says only which tests were running.
  `runner::blame` runs each it left unfinished, or never reached, again on its own: the one that
  crashes alone is `Crashed`, every other gets its own result, and a test whose run alone started
  nothing is never blamed for a crash it didn't cause.
