- **Every mutant is written into the build's copy.** `build::sites` reads the site finder's JSON,
  refusing a schema it wasn't built for, and `build::write` writes each file's mutants into it as
  the contract says: the sites of an arm together, arms from the inside out, a statement or a
  local's value in an `if`, a condition in a ternary, an insert at its place, and no line break
  added. It says where each mutant's copy is in what it wrote, so an error the compiler finds
  there names the mutant to withdraw. `build::runtime` is the `__mutastic` switch, read once from
  `MUTASTIC_ACTIVE` with `getenv`.
