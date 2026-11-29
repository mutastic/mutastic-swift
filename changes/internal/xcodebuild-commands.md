- **The xcodebuild command lines.** `build-for-testing` once, unsigned and in mutastic's own
  derived data, with the scheme's test plan; `test-without-building` from its `.xctestrun`, with
  parallel testing off and an `-only-testing` for each test, a Swift Testing test with its `()`,
  as without them Xcode runs none and says it succeeded; and `-enumerate-tests`. macOS and the iOS
  Simulator are the destinations, and watchOS, tvOS and visionOS are refused by name. Nothing runs
  them yet.
