- **`mutastic-swift run` runs on macOS too.** Swift Testing's tests run through Xcode's
  `swiftpm-testing-helper`, given the bundle's binary, with Xcode's frameworks, private ones too,
  on its paths; XCTest's through `xcrun xctest`, read from stderr, since the helper asked for XCTest
  exits 0 having run nothing. Xcode is the one `xcode-select -p` names. A mutant whose run starts
  none of the tests of a library the baseline ran is not run, never missed, on either platform.
  And a run prints a line for each mutant that timed out, as for each it missed.
