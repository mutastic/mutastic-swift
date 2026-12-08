- **A SwiftPM package's tests run in mutastic's copy, not in your package.** Under 1.5.0 the test
  binary started wherever mutastic did, usually the package itself, so a test that writes a file by
  a relative path wrote it into your real project, once for each mutant. It now runs in the copy
  under `.build/mutastic/copy`, as the Rust edition's do. The check for tests that write in the
  working directory looked at the copy all along, so it now sees those writes too: a run whose
  tests write a file there names it and runs its mutants on one worker, so some runs that used
  several workers are slower, and no longer race on a shared file. Xcode projects' tests already
  ran in a directory of xcodebuild's own.
