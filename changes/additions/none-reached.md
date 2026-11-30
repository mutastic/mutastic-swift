- **A run whose tests reached none of its mutants says so.** A shard, `--since`, `--only` or a run
  with tests left out whose tests reached none of its mutants passed in silence, every one not
  covered; it now warns that the score says nothing of the tests, and that the coverage may not have
  recorded, in the summary, the agent format and `run-finished` (`noTestReached`).
