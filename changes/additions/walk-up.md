- **A directory inside a package runs the package.** `mutastic run Sources/Pricing`, or `mutastic
  run` from inside a package or an Xcode project's directory, runs the nearest package or Xcode
  project above it, as `swift build` finds the package and as the Java and Rust editions walk up
  to theirs. A directory with no project in it or above it is still refused, and now says it
  looked above too.
