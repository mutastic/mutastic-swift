- **An Xcode project is run.** A directory with an `.xcodeproj` or `.xcworkspace` and no
  `Package.swift` is a project: its scheme is the only one with tests for macOS or iOS, or the one
  `--scheme` names, and with several and none named, it names them, each with the command that
  chooses it. The targets its tests test are mutated, built once with every mutant in by
  `xcodebuild build-for-testing`, unsigned and in mutastic's own folder, and each mutant run
  against its tests with `test-without-building`, on the Mac or an iPhone simulator, one run on
  the simulator at a time. A run that ran none of the tests it was given is no verdict, and a
  failed build of a project saved by a newer Xcode says so, with both versions.
