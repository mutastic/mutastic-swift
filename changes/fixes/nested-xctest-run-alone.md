- **A red baseline's test in a nested XCTest class gets a command that runs it on macOS.** XCTest
  there selects a class declared inside another type, or named with `@objc(…)`, only by its
  runtime name, and `swift test --filter` hands it the Swift name, so the command ran no test and
  passed. The command now builds the tests and runs the test with `xcrun xctest -XCTest
  '<runtime class>/<test>' <bundle>`, as proptastic's rerun line does.
