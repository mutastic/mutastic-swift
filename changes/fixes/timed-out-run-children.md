- **A test run killed for its time limit takes the processes it started with it.** On a Swift
  package, only the test binary mutastic started was killed. Swift Testing starts the binary again
  for each exit test, and a test may start processes of its own; they were left running, orphaned,
  and a soak found them still alive four days on. Each run now starts in a process group of its
  own, as an Xcode project's already did, and the whole group is killed: at the time limit, at
  Ctrl-C, and when mutastic itself is killed.
