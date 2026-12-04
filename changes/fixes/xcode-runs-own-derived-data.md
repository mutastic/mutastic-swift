- **An Xcode project's test runs stay out of your DerivedData.** Each `test-without-building` a
  run made had no `-derivedDataPath`, so Xcode made a folder for it in
  `~/Library/Developer/Xcode/DerivedData`, with its logs and coverage: one for every mutant run,
  never removed, about 2.5 MB each, so a run of a few thousand mutants filled gigabytes of the
  disk. Each now writes beside its result bundle in `.build/mutastic`, removed with it, as the
  build already did.
