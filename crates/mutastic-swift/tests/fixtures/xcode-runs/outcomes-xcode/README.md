# outcomes-xcode

`project/` is the SwiftPM `outcomes/` fixture's outcomes as an Xcode project: a macOS framework,
`Outcomes`, and one unit-test bundle, `OutcomesTests`, holding an XCTest class and a Swift Testing
suite. The shared scheme is `Outcomes`. xcodegen 2.45.4 wrote `Outcomes.xcodeproj` from
`project.yml`; the `.xcodeproj` is committed, so it builds without xcodegen.

| Test | What it does |
|---|---|
| `OutcomesXCTests/testPasses` | passes |
| `OutcomesXCTests/testFails` | `XCTAssertEqual(1, 2)` |
| `OutcomesXCTests/testSkipped` | `throw XCTSkip("not yet")` |
| `OutcomesXCTests/testCrashes` | `fatalError` |
| `OutcomesSwiftTests/passes()` | passes |
| `OutcomesSwiftTests/fails()` | `#expect(1 == 2)` |
| `OutcomesSwiftTests/skipped()` | `@Test(.disabled("not yet"))` |
| `OutcomesSwiftTests/crashes()` | `fatalError` |
| `OutcomesSwiftTests/knownIssue()` | a failing `#expect` inside `withKnownIssue` (B1) |

Run in `/Users/you/work/outcomes-xcode`, a copy of `project/`. `XR` is
`DD/Build/Products/Outcomes_macosx26.5-arm64.xctestrun`, which is `Outcomes.xctestrun` here.

| Files | Command | Exit |
|---|---|---|
| `build-for-testing.txt`, `.stderr.txt` | `xcodebuild build-for-testing -scheme Outcomes -destination platform=macOS -derivedDataPath DD CODE_SIGNING_ALLOWED=NO` | 0 |
| `Outcomes.xctestrun` | the `.xctestrun` that build wrote | |
| `enumerate.txt`, `.stderr.txt`, `enumerate.json` | `xcodebuild test-without-building -xctestrun XR -destination platform=macOS -enumerate-tests -test-enumeration-format json -test-enumeration-output-path enumerate.json` | 0 |
| `run-all.txt`, `.stderr.txt` | `xcodebuild test-without-building -xctestrun XR -destination platform=macOS -resultBundlePath R1.xcresult -skip-testing:OutcomesTests/OutcomesXCTests/testCrashes '-skip-testing:OutcomesTests/OutcomesSwiftTests/crashes()'` | 65 |
| `R1-tests.json` | `xcrun xcresulttool get test-results tests --path R1.xcresult` | 0 |
| `R1-summary.json` | `xcrun xcresulttool get test-results summary --path R1.xcresult` | 0 |
| `crash-xctest.txt`, `.stderr.txt` | `xcodebuild test-without-building -xctestrun XR -destination platform=macOS -resultBundlePath RX.xcresult -only-testing:OutcomesTests/OutcomesXCTests/testCrashes` | 65 |
| `crash-xctest.tests.json`, `.summary.json` | `xcrun xcresulttool get test-results tests` (and `summary`) `--path RX.xcresult` | 0 |
| `crash-swift-testing.txt`, `.stderr.txt` | `xcodebuild test-without-building -xctestrun XR -destination platform=macOS -resultBundlePath RS.xcresult '-only-testing:OutcomesTests/OutcomesSwiftTests/crashes()'` | 65 |
| `crash-swift-testing.tests.json`, `.summary.json` | `xcrun xcresulttool get test-results tests` (and `summary`) `--path RS.xcresult` | 0 |
| `a2-no-parens.txt`, `.stderr.txt` | `xcodebuild test-without-building -xctestrun XR -destination platform=macOS -resultBundlePath A2N.xcresult -only-testing:OutcomesTests/OutcomesSwiftTests/passes` | 0 |
| `a2-no-parens.summary.json` | `xcrun xcresulttool get test-results summary --path A2N.xcresult` | 0 |
| `a2-parens.txt`, `.stderr.txt` | `xcodebuild test-without-building -xctestrun XR -destination platform=macOS -resultBundlePath A2P.xcresult '-only-testing:OutcomesTests/OutcomesSwiftTests/passes()'` | 0 |
| `a2-parens.summary.json` | `xcrun xcresulttool get test-results summary --path A2P.xcresult` | 0 |

What they show:

- **Enumeration** names XCTest methods with `()` too (`testCrashes()`), and gives Swift Testing
  suites `"kind" : "class"`.
- **The run's summary** (R1) counts 7 tests: 2 passed, 2 failed, 2 skipped, and the known issue as
  `expectedFailures: 1`, not as passed. In `R1-tests.json` the known issue's node is
  `"result" : "Expected Failure"`, with no message under it. Swift Testing's stdout marks it `━`
  and says `passed ... with 1 known issue`.
- **A crash** restarts the bundle: stdout says `Restarting after unexpected exit, crash, or test
  timeout`, then runs the bundle again with nothing left selected (`Executed 0 tests`). The XCTest
  crash restarts once; the Swift Testing crash runs and crashes three times before xcodebuild gives
  up. The failure's text is `Test crashed with signal trap.` for XCTest and `Crash: xctest at
  OutcomesSwiftTests.crashes()` for Swift Testing; each run's summary has 1 failed test.
- **A2:** without `()`, `-only-testing` selects no Swift Testing test: `Test run with 0 tests in 1
  suite passed`, XCTest's `Executed 0 tests`, `** TEST EXECUTE SUCCEEDED **`, exit 0, and a summary
  of `totalTestCount: 0` with `"result" : "unknown"`. With `()`, the one test runs and passes.
- In `run-all.txt`, Swift Testing's skip line (`➜ Test skipped() skipped`) and the line after it
  start with a zero-width space (U+200B) before the symbol.
