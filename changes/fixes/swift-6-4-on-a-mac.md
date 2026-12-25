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
- **A target with strict memory safety and warnings as errors builds under Swift 6.4.** Swift 6.4 no
  longer asks for `unsafe` before one call in the code mutastic adds to its copy, and warns of it,
  which stopped the run.
- **A failed `#expect` shows the value it got under Swift 6.4.** `(total(2, 3) → 5) == 6` had become
  `total(2, 3) == 6`, as Swift Testing now gives the value apart.
