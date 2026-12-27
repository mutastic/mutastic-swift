- **The gate notices a test turned off in a SwiftPM package.** `swift test list` names a disabled
  test as any other, so a task that added `.disabled(…)` to a failing test passed `gate check`.
  mutastic now reads which tests and suites the package's own code turns off, and XCTest methods
  that throw `XCTSkip`, and sends the task back when there are more than when it started.
