- **A Swift Testing test that hits its known issue passes, as Swift Testing counts it.** A test
  whose `withKnownIssue` closure recorded its issue was read as failing, so the run stopped before
  any mutant: the test failed without one, mutastic said, and had to be left out with
  `exclude-tests`. It now counts as passed and catches mutants like any other test. A known issue
  that never happens still fails the test, as Swift Testing has it.
