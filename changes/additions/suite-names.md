- **`--exclude-tests` takes a suite's name.** A test's name is split at `.` and `/`, and a name
  leaves it out from its first part (`App`, `App/Suite`) or, for a test in a suite, from the suite
  (`Suite`, `Suite/test()`), as the Java edition takes a class's name with its package or without
  it. A suite's name alone matched no Xcode test.
