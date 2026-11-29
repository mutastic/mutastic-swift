# kingfisher

[onevcat/Kingfisher](https://github.com/onevcat/Kingfisher) at
4203444ccbf482c885e0b601fa50b9a609660ef4 (MIT), scheme `Kingfisher`, `platform=macOS`. Its scheme
has `codeCoverageEnabled = "YES"`, so the build is already instrumented for coverage.

Run in `/Users/you/work/kingfisher`. `XR` is `DD/Build/Products/Kingfisher_macosx26.5-arm64.xctestrun`,
which is `Kingfisher.xctestrun` here.

| Files | Command | Exit |
|---|---|---|
| `build-for-testing.txt`, `.stderr.txt` | `xcodebuild build-for-testing -workspace Kingfisher.xcworkspace -scheme Kingfisher -destination platform=macOS -derivedDataPath DD CODE_SIGNING_ALLOWED=NO` | 0 |
| `Kingfisher.xctestrun` | the `.xctestrun` that build wrote | |
| `enumerate.txt`, `.stderr.txt`, `enumerate.json` | `xcodebuild test-without-building -xctestrun XR -destination platform=macOS -derivedDataPath DD -enumerate-tests -test-enumeration-format json -test-enumeration-output-path enumerate.json` | 0 |
| `image-cache.txt`, `.stderr.txt` | `xcodebuild test-without-building -xctestrun XR -destination platform=macOS -derivedDataPath DD -resultBundlePath IC.xcresult -only-testing:KingfisherTests/ImageCacheTests` | 0 |
| `image-cache.tests.json` | `xcrun xcresulttool get test-results tests --path IC.xcresult` | 0 |
| `image-cache.summary.json` | `xcrun xcresulttool get test-results summary --path IC.xcresult` | 0 |
| `coverage-run.txt`, `.stderr.txt` | `xcodebuild test-without-building -xctestrun XR -destination platform=macOS -derivedDataPath DD -resultBundlePath COV.xcresult -enableCodeCoverage YES -only-testing:KingfisherTests/ImageCacheTests` | 0 |
| `coverage.json` | `xcrun xccov view --report --json COV.xcresult` | 0 |

What they show:

- Enumeration lists 533 tests in 28 classes of one target, `KingfisherTests`, all XCTest.
- `ImageCacheTests` runs 61 tests, all passing.
- `coverage.json` (one line, 1.2 MB) has two targets: `Kingfisher.framework` (68 files, 2204 of
  13444 lines, 16.4%) and the test bundle itself, `KingfisherTests.xctest` (27 files, 8.6%). A
  reader scoring the code under test has to leave the `.xctest` row out.
