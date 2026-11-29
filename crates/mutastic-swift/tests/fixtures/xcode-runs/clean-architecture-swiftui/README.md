# clean-architecture-swiftui

[nalexn/clean-architecture-swiftui](https://github.com/nalexn/clean-architecture-swiftui) at
9eca97b8cfff96a14084b564b1fefd949c93d232 (MIT), scheme `CountriesSwiftUI`, on the iPhone 17
simulator (iOS 26.5). Its tests are Swift Testing, in the `UnitTests` bundle; the A2 pair runs
`RefreshCountriesListTests/happyPath()`. `-parallel-testing-enabled NO` keeps Xcode from cloning
the simulator: no clone was made, and the simulator was shut down afterwards.

Run in `/Users/you/work/clean`. `XR` is
`DD/Build/Products/CountriesSwiftUI_CountriesSwiftUI_iphonesimulator26.5-arm64.xctestrun`.

| Files | Command | Exit |
|---|---|---|
| `simctl-devices.json` | `xcrun simctl list devices available -j` | 0 |
| `showdestinations.txt` | `xcodebuild -showdestinations -scheme CountriesSwiftUI` | 0 |
| `build-for-testing.txt` | `xcodebuild build-for-testing -project CountriesSwiftUI.xcodeproj -scheme CountriesSwiftUI -destination 'platform=iOS Simulator,name=iPhone 17' -derivedDataPath DD CODE_SIGNING_ALLOWED=NO` | 0 |
| `a2-no-parens.txt`, `.stderr.txt` | `xcodebuild test-without-building -xctestrun XR -destination 'platform=iOS Simulator,name=iPhone 17' -derivedDataPath DD -parallel-testing-enabled NO -resultBundlePath A2N.xcresult -only-testing:UnitTests/RefreshCountriesListTests/happyPath` | 0 |
| `a2-no-parens.summary.json` | `xcrun xcresulttool get test-results summary --path A2N.xcresult` | 0 |
| `a2-parens.txt`, `.stderr.txt` | the same with `'-only-testing:UnitTests/RefreshCountriesListTests/happyPath()'` and `-resultBundlePath A2P.xcresult` | 0 |
| `a2-parens.summary.json` | `xcrun xcresulttool get test-results summary --path A2P.xcresult` | 0 |

What they show:

- **A2:** without `()`, nothing runs and it succeeds: XCTest's `Executed 0 tests`, `** TEST
  EXECUTE SUCCEEDED **`, exit 0, and a summary of `totalTestCount: 0`, `"result" : "unknown"`.
  Unlike on macOS (`outcomes-xcode/a2-no-parens.txt`), Swift Testing prints nothing at all here:
  no `Test run started`, no `0 tests`. With `()`, the one test runs and passes.
- `-showdestinations` resolves the scheme's packages first (EnvironmentOverrides 0.0.4,
  ViewInspector 0.10.5), and its stdout carries that resolution before the list. The list's first
  entries are the Mac and a connected iPhone, renamed `Your iPhone` with a zeroed id here.
- The app's own log line (`You've implemented -[<UIApplicationDelegate> ...`) lands in the test
  run's stdout.
