- **A mutant that crashes an Xcode project's test with a display name is caught.** Swift Testing
  prints a test with a display name by that name, `◇ Test "Pays in full" started.`, which wasn't
  read, so a mutant that crashed such tests, and was killed at its limit while xcodebuild
  restarted the bundle for each, was `not run: no test started` and left out of the score. The
  test that crashed is now named, and the mutant caught by it; one still running at the limit
  timed out.
