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

## xcode-runs/

What `xcodebuild`, `xcresulttool`, `xccov` and `simctl` print, recorded with Xcode 26.6 on a Mac on
29 Nov 2026: our own `outcomes-xcode` project, Kingfisher, clean-architecture-swiftui on a
simulator, three projects' listings, and Rectangle's failed build. Its
[README](xcode-runs/README.md) and each folder's say what made each file.
