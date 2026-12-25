- **A deleted test target's tests no longer run.** Swift Build leaves a deleted or renamed test
  target's binary in the build directory, and a run took it for one of the package's. Only the
  targets the package has are now run.
