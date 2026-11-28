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
