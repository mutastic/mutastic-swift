- **A test whose coverage run wrote no event stream no longer makes its code look untested.** A
  Swift Testing run that exited before it wrote its event stream read as passed, with no test
  started and nothing recorded, so the coverage pass took the test to reach no code, and the gate
  said no test reached code a test does run. Such a test now runs again, as a failing one does, up
  to three times; one that never starts leaves the mutants no other test reaches skipped as `not
  run: no test started`, not `not covered`. A disabled test, which Swift Testing says it skipped,
  is taken as it was.
