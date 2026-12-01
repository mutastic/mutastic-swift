- **A run after a source file is renamed or deleted builds the package as it is now.** The copy
  mutants are built in kept every file a run had copied, so the next run built a renamed file
  beside its old self and stopped at `invalid redeclaration`, until `.build/mutastic` was removed;
  a CI cache of `.build/mutastic` met it on any commit that renamed a file. What the package no
  longer has is now removed from the copy, and what SwiftPM, Xcode and the run wrote there stays,
  so builds stay warm.
