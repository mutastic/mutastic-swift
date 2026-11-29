- **A run is the core's, as the Rust edition's is.** The build, the tests run once with no mutant
  in while the runtime records which mutants each reaches, then each mutant against only the tests
  that reach it, on several workers (`--workers`, half the cores up to 4 unless set), the check of
  each catch, the records the next run compares with, and the report. A mutant no test reaches is
  "not covered". Pricing runs 14 tests for its 11 mutants, where it ran 33.
