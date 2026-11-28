- **A package's test binary is run directly.** `runner::binary` runs the `.xctest` binary SwiftPM
  built, without `swift test`'s start-up: Swift Testing's tests each selected by a filter of their
  whole ID and read from the event stream, XCTest's selected by name and read from what it prints,
  each named as it was selected. On macOS, `xcode::testing_helper` runs the bundle through
  `swiftpm-testing-helper`, with the platform's private frameworks on `DYLD_FRAMEWORK_PATH` so a
  bundle that links XCTest's Swift support loads under Xcode 26.
