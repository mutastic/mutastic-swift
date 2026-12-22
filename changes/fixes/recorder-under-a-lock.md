- **Inputs seen are recorded whole when tests run side by side.** Swift Testing runs a target's
  tests at once in one process, and the recorder behind `inputs seen` counted and checked for
  repeats without a lock, so two threads could lose a count, or a value a test passed. It now
  keeps them under one, as the Rust edition does.
