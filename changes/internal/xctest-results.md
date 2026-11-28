- **XCTest's results are read.** `runner::xctest` reads them from the xUnit file `swift test
  --parallel --xunit-output` writes, the only one with XCTest's tests in it, and from what XCTest
  prints when the test binary is run directly, which also names a skip: each test passed, failed
  with what XCTest said, skipped, or unfinished, and whether the run ended. A run of Swift Testing
  alone, which still prints XCTest's `Executed 0 tests`, is no XCTest result.
