# Fixtures

What Swift's test runners print, recorded from real runs, so the readers are tested on Linux against
what the tools really write. Recorded with Swift 6.3.3 in `swift:6.3.3-noble`, CI's image, on 28 Nov
2026. Paths in them are the container's (`/work/...`).

## swift-testing/

Swift Testing's event stream, `swift test --skip-build --event-stream-output-path FILE
--event-stream-version N`.

| File | From |
|---|---|
| `outcomes-v0.jsonl`, `-v1`, `-v2` | `outcomes/`, a package with a test of each kind, `--skip Crashing`, at each version |
| `outcomes-crash.jsonl` | `outcomes/`, `--filter Crashing`: a test that traps, so the stream ends with no `runEnded` |
| `known-issues-v0.jsonl`, `-v1`, `-v2` | `outcomes/`, `--filter KnownIssues`, at each version: tests under `withKnownIssue`, whose issue happens, throws, never happens, or is intermittent. Recorded with Swift 6.3.3 on a Mac on 12 Dec 2026, its paths written as the container's |
| `swift-log-v0.jsonl` | apple/swift-log at b8b0487e6f78, `--filter InMemoryLogHandlerTests` |
| `swift-collections-v0.jsonl` | apple/swift-collections at 3b10d15a65b1, `--filter DequeTests`: XCTest and Swift Testing mixed |
| `swift-nio-v0.jsonl` | apple/swift-nio at 039d70fe6072, `--filter NIOCoreTests.ByteBufferTest`: XCTest alone, so no tests in the stream |
| `swift-algorithms-v0.jsonl` | apple/swift-algorithms at 8fdd7fe21dc0, `--filter ChunkedTests`: XCTest alone |

To record them again, build each project's tests (`swift build --build-tests`) and run the command
above in the image.

## xctest/

XCTest's results, which never reach the event stream.

| File | From |
|---|---|
| `outcomes-parallel.xml` | `outcomes/`, `swift test --skip-build --skip Crashing --skip XCTestCrash --parallel --xunit-output FILE` |
| `outcomes-direct.txt` | `outcomes/`'s test binary run directly, `OutcomesTests.XCTestOutcomes` |
| `outcomes-crash.txt` | the same, `OutcomesTests.XCTestCrash`: a test that traps, exit 132 |
| `outcomes-swift-test.txt` | `outcomes/`, `swift test --skip-build --skip Crashing`: both libraries' stdout |
| `swift-nio-parallel.xml` | apple/swift-nio at 039d70fe6072, `--parallel --filter NIOCoreTests.ByteBufferTest` |
| `swift-collections-parallel.xml` | apple/swift-collections at 3b10d15a65b1, `--parallel --filter DequeTests` |
| `swift-algorithms-parallel.xml` | apple/swift-algorithms at 8fdd7fe21dc0, `--parallel --filter ChunkedTests` |
| `swift-log-swift-test.txt` | apple/swift-log at b8b0487e6f78, `swift test --skip-build --xunit-output FILE`: Swift Testing alone, and XCTest's `Executed 0 tests` |

The macOS form of a test's name, `-[Module.Class test]`, is in `tests/xctest.rs` as text: it was
written from what the Mac's survey saw, and is checked against a recording on a Mac later.

## xcode/

Xcode projects' own files, not recorded output: what the Xcode readers (`project::xcode`) are
tested on. Each project's `project.pbxproj`, shared schemes, workspace contents, test plans and
`.xcconfig` files, at the commit `corpus/corpus.yaml` pins, with their paths kept; `NOTICE` has
each one's licence.

| Directory | What it holds |
|---|---|
| `kingfisher/` | A workspace over a framework project and a demo; tests for five platforms |
| `clean-architecture-swiftui/` | An iOS app with one test target |
| `alamofire/` | A workspace of three projects, seven schemes with spaces in their names, a test plan each |
| `rectangle/` | A macOS app saved by Xcode 27 (`LastUpgradeCheck = 2700`): the survey's A5 |
| `netnewswire/` | Settings in `.xcconfig` files, test plans naming local packages' tests |
| `home-assistant/` | Twenty schemes, twenty-seven packages, `.xcconfig` files |
| `local-ios-packages/` | Made by hand after IceCubesApp: an iOS app and its local packages' tests |
| `synced-folders/` | Made by hand: Xcode 16's folders kept in step with the disk, with exceptions both ways, and their files |
| `hosted/` | Made by hand: a macOS app whose unit tests run inside it (`TEST_HOST`), sandboxed, with its sources: `tests/xcode_hosted.rs` builds and runs it on a Mac |

To copy them again, check each project out at its pin and copy those files, keeping their paths.

## xcode-runs/

What `xcodebuild`, `xcresulttool`, `xccov` and `simctl` print, recorded with Xcode 26.6 on a Mac on
29 Nov 2026: our own `outcomes-xcode` project, Kingfisher, clean-architecture-swiftui on a
simulator, three projects' listings, and Rectangle's failed build. Its
[README](xcode-runs/README.md) and each folder's say what made each file.

## swiftui-body/

A SwiftUI view whose `body` is one expression of about 240 lines, as an app's main view can be,
with `Bool`s passed to its modifiers (`.animation(_:value: x != nil)`, `.disabled(a == nil &&
!b)`). Written for mutastic-swift#153, from the shape of a private app's view: when each such
argument's mutants copied the whole `body`, the build took minutes and, on a bigger view, the
compiler gave up on it. `swiftui.rs` builds it on macOS.
