- **A statement on a line with others after it, `{ x += 1; return x }`, now gets its mutants.** Its
  arm took the statement's `;` with it, leaving the next statement on the line unseparated, so its
  mutants didn't compile and were skipped as unviable. The `;` now stays after the arm. Those
  mutants now run and count, so a score with them can move; in the corpus, swift-collections has
  four, all on one line.
