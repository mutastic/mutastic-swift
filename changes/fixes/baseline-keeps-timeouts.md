- **A baseline keeps the mutants that timed out, and `--fail-on-new` doesn't call one new.** A
  timeout counts as caught, so the baseline left it out, and on a faster machine the same mutant
  could finish with no test failing: `run --fail-on-new` then failed on a miss that wasn't new.
  `mutastic baseline` now writes them under `timeouts:`, after the misses, and a run that misses
  one says so after its verdict (`; 1 timed out in the baseline and is missed now: m…`) and
  passes. `gate`, `next` and `--prune` read the misses alone, and a baseline without the list
  reads as before (mutastic decision 85).
