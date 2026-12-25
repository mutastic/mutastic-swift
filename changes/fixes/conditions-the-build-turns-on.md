- **Code under `#if` has its mutants in the branch the build compiles.** mutastic took `DEBUG`, a
  package's own `.define("FEATURE")` and its traits for off, and every target for Swift 6: code that
  runs got no mutants, and the `#else` beside it got ones no test could reach. Each target is now
  read as it's built, `-Xswiftc -D…` and `--traits` after `--` among it. An Xcode project's
  conditions aren't read yet.
