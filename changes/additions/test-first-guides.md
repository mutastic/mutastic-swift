- **The test-first guides.** [Working test-first](docs/test-first.md), its refactor and its agent
  page take `samples/pricing` through a cycle at a time: a failing test from the spec, the least
  code, mutastic on the cycle's lines with `--since=HEAD`, the tests its cards ask for, and a commit,
  then a refactor checked the same way, and the same cycle under an agent's gate. Every command's
  output is captured from a run, as the other editions' guides are.
