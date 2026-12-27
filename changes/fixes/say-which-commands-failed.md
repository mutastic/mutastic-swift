- **A build that fails with no compiler error says which commands failed.** An Xcode build can fail
  in a script, a resource or the linker, and mutastic then showed the last 20 lines, mostly notes.
  It now names the commands `xcodebuild` lists as failed, each with the last of what it printed.
