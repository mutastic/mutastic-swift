- **A line break or a comment in a condition keeps its mutants' ids.** An id read the code a
  mutant changes as it was written, so a formatter's pass, or a comment added inside a condition,
  gave its mutants new ids, and a baseline or an ignore lost track of them. Each run of whitespace
  and comments outside a string literal now counts as one space, as in the Rust edition; spaces
  added where there were none still make a new id. The contract's `ids` check holds it.
