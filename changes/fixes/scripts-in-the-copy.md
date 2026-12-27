- **A project whose build runs its own scripts builds.** mutastic's copy of the project left out
  which files can be run, so an Xcode build phase or scheme action that ran a script stopped with
  `Permission denied`, and the run said `the build failed without an error to blame`.
