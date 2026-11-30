- **mutastic-core at 2d1d1e9.** Tests that depend on their order are found by the core now
  (decision 40), so the edition's own probe goes and the run says so once; a run holds its work
  directory's lock, and a second waits for it (decision 41); a selection's check without the mutant
  runs once unless the run is order-sensitive or has a flaky test (decision 39); the false-catch
  guard's alone runs go on the workers; and a timed-out mutant's `mutant-finished` has `limitMs`.
