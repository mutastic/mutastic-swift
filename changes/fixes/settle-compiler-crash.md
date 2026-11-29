- **A mutant that crashes the compiler is withdrawn, not the run stopped.** A build can fail with
  no error to blame when the compiler crashes on a mutant (swift-service-lifecycle's `try!` in an
  `if` over a merged sequence's `next()`), and settle stopped there. Now it bisects: the live
  mutants of the declaration the crash dump names, else of its files, else every one, half
  switched off a build, until the one the crash goes with is withdrawn as `unviable: the compiler
  crashed (signal 11) building it`. Every one of those builds counts toward the most a settle
  takes, so a crash that never goes away still stops, saying so.
