- **An Xcode project's build arguments are xcodebuild's.** What follows `--`, or
  `MUTASTIC_BUILD_ARGS`, was checked as `swift build`'s even for an Xcode project, so a build
  setting such as `SWIFT_ACTIVE_COMPILATION_CONDITIONS=CI`, or `-jobs 2`, was refused as "a word
  that isn't an option can't be passed to swift build". They're now checked as `xcodebuild`'s, and
  one that would choose what mutastic chooses, `-scheme` or `-destination` say, is refused by name.
