- **`mutastic-swift run` runs a package's mutants, on Linux.** It copies the package, finds its
  sites with the site finder, writes every mutant into the copy and settles the build, runs the
  tests once unmutated, refusing a red baseline, then once with each mutant live, within a limit
  from the baseline's times. It prints a line for each mutant the tests missed and the score, and
  exits 1 below the threshold (`--threshold=N`, 80 unless set). Tests run with the same hash seed
  every time, so a dictionary's order can't make a mutant look caught. `just run [package]` builds
  the site finder and the engine and runs it, on the pricing sample unless one is named.
