- **A run after the first takes about a third to a half less time.** Each run compiled every file
  it mutates again, though neither the code nor its mutants had changed. A file is now written only
  when what it holds has changed, so the Swift compiler keeps what it built. A run no longer sleeps
  up to a second after its build either, and it notices sooner that a mutant's tests have ended. On
  the pricing sample a repeat run went from 2.9 to 1.5 seconds, and with 40 copies of it from 34 to
  24.
