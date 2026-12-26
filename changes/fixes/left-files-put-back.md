- **A mutant that damages a test's data file no longer fails the run.** A test can read a file beside
  it by its whole path, from `#filePath`. Once a mutant emptied or deleted that file, every test that
  read it failed with or without a mutant, and a clean copy of the directory didn't help, so the run
  exited 3 and called them flaky, as in swift-nio. Such files are now put back as the package has
  them, in mutastic's copy, and each test runs once more. One that passes is named under
  `left files`, and the run doesn't fail for it.
