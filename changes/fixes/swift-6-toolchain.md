- **A Swift older than 6.0 is refused by name.** Only `just run` checked the toolchain, so the
  installed edition went on with an older `swift`, or none, and failed later in the build. Every
  command now says which `swift` is on the `PATH` and that it needs 6.0 or later, and where to get
  one, before anything runs.
