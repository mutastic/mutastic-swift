- **A test in a `private` or `fileprivate` XCTest class runs on macOS.** XCTest's listing names
  such a class with an address that changes from run to run,
  `ShopTests.(unknown context at $10119b70c).Hidden`, so mutastic selected nothing and every mutant
  its tests reach read as one no test reaches. The test now runs by the class's runtime name and
  is shown as `ShopTests.Hidden/testHidden`. A project with private XCTest classes will see more
  mutants covered and its score change. Two private classes of one module with the same name
  can't be told apart, so neither runs, and the run ends with a note naming them. On Linux
  SwiftPM's test discovery skips a private XCTest class, so `swift test` never runs it there; the
  run ends with a note naming each one.
