- **A package with strict memory safety builds the code mutastic writes into it.** The runtime
  each mutated module gets, and the probe each test target gets, used the C library's pointers
  without marking them `unsafe`, so a target with `.strictMemorySafety()` saw a warning for each,
  and one that treats warnings as errors failed the run with `copy-build-failed`. Each unsafe
  expression is now marked `unsafe` for Swift 6.2 and later, and left as it was for older Swift.
