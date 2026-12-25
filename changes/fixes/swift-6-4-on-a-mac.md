- **SwiftPM packages work on a Mac with Swift 6.4 (Xcode 27).** Swift 6.4 builds packages with Swift
  Build, which on macOS makes a `<Target>.xctest` for each test target instead of one
  `<Package>PackageTests.xctest`. A run didn't find them and said the package had no test target.
  It now runs each target's bundle.
