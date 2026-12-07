- **The time left counts each test run's start-up.** It was the tests' own time, scaled from
  what was done, and a run of millisecond tests inside seconds of `xcodebuild` start-up said
  thousands of minutes were left a minute in. Each run's start-up, measured from the mutants
  finished so far, is now counted for every run still to come.
