- **A function whose result is inside an `#if` no longer stops the build.** Swift returns the one
  expression in the branch it compiles, without a `return`:

  ```swift
  func wait(line: UInt = #line) -> Int {
    #if os(WASI)
      fatalError("nothing waits here")
    #else
      blockingWait(line: line)
    #endif
  }
  ```

  mutastic records a function's inputs before that expression, and didn't look for it inside an
  `#if`, so the run stopped with `copy-build-failed` and `missing return`. It now does, also in a
  branch of an `if` or a `switch`.
