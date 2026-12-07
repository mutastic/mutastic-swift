- **A package built by Swift 6.4 runs its tests.** Swift 6.4 builds with Swift Build, which leaves
  a `<Target>-test-runner` for each test target where SwiftPM's own build system left one
  `<Package>PackageTests.xctest`, so a run stopped saying the package had no test target. Each
  runner's tests are now run, and a function's suggested test is found through the runner that
  holds its probe.
