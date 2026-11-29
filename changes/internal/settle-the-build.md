- **The one build settles.** `build::settle` writes every live mutant, builds, and withdraws each
  mutant the compiler's errors blame as `unviable:` with its message, until the build passes. An
  error in a mutant's copy names it; one outside every copy is blamed on the arm around it, else
  on the innermost closure holding its line, else on the declaration's mutants, so an error the
  type checker reports beside a change doesn't stall the loop. Each round takes every error it
  reads. An error no mutant is near stops the loop and says where it is.
