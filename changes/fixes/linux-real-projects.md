- **Three things that went wrong on Linux only:**
  - A package beside an Xcode project was refused, to say which to use. There's only the package to
    use there.
  - A Swift Testing test had `/dev/null` for its stdout, not the pipe `swift test` gives it, so one
    that hands its stdout to `epoll` failed without any mutant.
  - A package that uses an `.xcframework` stopped on a build error. It's refused as
    `apple-only-on-linux` now, and named.
