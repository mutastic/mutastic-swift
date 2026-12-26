- **A run that can't look for mutants stops and says why.** When the program that finds them didn't
  start, stopped with an error or printed something unreadable, mutastic said `0 mutants` and passed,
  as it would for code with nothing to test. It now exits 2 with the reason.
