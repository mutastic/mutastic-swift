- **The coverage page's test measures the same coverage every time, and runs on macOS.** Its tests
  run one at a time for `llvm-cov`, whose counters can lose a count when two tests call one
  function side by side, and on macOS it reads the tests' binary inside their bundle, with Xcode's
  `llvm-cov`.
