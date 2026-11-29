- **A run leaves nothing in the temporary directory.** SwiftPM leaves a lock file and an empty
  directory there each time mutastic starts it, which added up over runs; the Swift tools mutastic
  starts now keep theirs in the package's `.build/mutastic/tmp`, which goes with the build.
