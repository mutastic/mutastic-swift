- **The summary gives a total only beside both counts.** `Files  1 clean` and `0 clean | 1 with
  misses` no longer repeat their one count in brackets; `1 clean | 1 with misses (2)` keeps it. A
  PASS at `--threshold=0` says `with no threshold to reach.`, not `with no threshold set.`
- **The line saying no test reached a mutant is labelled `note:`.**
- **A run outside git says what to do.** The messages for a directory that isn't in git, or git
  that can't be run, name the next step.
