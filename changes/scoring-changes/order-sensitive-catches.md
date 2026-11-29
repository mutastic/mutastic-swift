- **A catch by a test that depends on its order counts only if the test fails alone with the
  mutant too.** Swift Testing runs a process's tests side by side, in an order that differs from
  run to run, so a test that fails after another has run (swift-log's, once its global logger is
  set up) failed in some mutants' runs whatever the mutant did: an equivalent mutant read as caught
  about one run in seven. Once the tests are listed, the suite now runs once one test at a time
  with no mutant in, and when tests fail there the run says so: `tests depend on order: 23 fail
  when run one at a time in declaration order (…), so a catch by one of them counts only if it
  fails alone with the mutant too`. A mutant's failure by one of those tests that passes alone
  with the mutant in is dropped; the test isn't named flaky, and its other catches stand. Each
  drop is a line in `runs/swift-testing/order.log`. Scores can fall where such catches were false;
  a package whose suite passes one at a time runs nothing more.
