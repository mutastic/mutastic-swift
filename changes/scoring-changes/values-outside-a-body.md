- **A stored property's value, a global's and a default argument get mutants.** Only bodies were
  mutated, so `var limit = 2 + 3`, `static let open = start >= 9` and
  `func fee(extra: Int = 4 * 2)` had none, and a run didn't say so. Swift works each out when it's
  read, not when the module compiles, so each is now mutated as a body is, with every operator
  that applies there: a stored or global value as a local's is, a default argument in a ternary
  its parameter's type types, and a `true` or `false` there turned over by
  `mutastic/boolean-constant`. A project with such values gets more mutants, and its score may
  move. An enum case's raw value, an attribute's arguments and a value marked `@const` stay as
  they are, as the compiler works them out (mutastic decision 82).
