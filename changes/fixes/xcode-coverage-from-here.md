- **An Xcode project run from `.` reads which tests reach each mutant.** Run as `mutastic run` or
  `mutastic run .`, an Xcode project's tests were given a relative path for what they reached, and
  xcodebuild runs them in a directory of its own, so nothing was recorded: every mutant was one no
  test reaches, and a shard passed with all of them not covered. The project's paths are now whole.
