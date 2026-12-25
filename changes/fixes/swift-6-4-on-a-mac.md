- **SwiftPM packages work on a Mac with Swift 6.4 (Xcode 27).** Swift 6.4 builds packages with Swift
  Build, which on macOS makes a `<Target>.xctest` for each test target instead of one
  `<Package>PackageTests.xctest`. A run didn't find them and said the package had no test target.
  It now runs each target's bundle.
- **A mutant that doesn't compile is set aside under Swift 6.4 again.** The compiler now colours its
  errors even where no terminal reads them, so a run couldn't tell where the error was and stopped
  with `the build failed without an error to blame`. The colours are now taken out first.
- **A deleted test target's tests no longer run.** Swift Build leaves a deleted or renamed test
  target's binary in the build directory, and a run took it for one of the package's. Only the
  targets the package has are now run.
