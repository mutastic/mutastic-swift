- **A card says which inputs the tests passed.** The coverage pass records the whole numbers each
  function with mutants in it is called with, so mutation.json and the events give a mutant's
  `inputs`, and a missed mutant's card its evidence: `inputs seen: 50, 250 (none is 100)` and
  `every test calls discount() away from the boundary`, as the Rust and Java editions say.
