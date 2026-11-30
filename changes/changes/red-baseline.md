- **A red baseline says what the other editions say.** When tests fail with no mutant in, mutastic
  names each with how it failed, says how to leave it out until it's fixed (`exclude-tests:` in
  `mutastic.yaml`, or `--exclude-tests` for one run), where its output is, and the command that runs
  it alone: `swift test --filter` for a package, `xcodebuild test -only-testing:` for an Xcode
  project. An agent is told to find out whether the change or the test is wrong, and to ask before
  leaving a test out. It said only which tests failed, and the gate read no tests from it.
