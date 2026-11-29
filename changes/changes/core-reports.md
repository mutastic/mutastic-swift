- **A run prints what every edition prints.** Its results are the core's model, and the core's
  reports print them: the full, brief, concise, grouped, agent and jsonl formats (`--format`, full
  on a terminal, concise elsewhere, agent for a coding agent), and `mutation.json`, its page and
  SARIF in `.build/mutastic` (`--report`). A missed mutant's card says what the other editions'
  say: "no test checks `discount()` at `total == 100`", with its `-` and `+` lines, the tests that
  reach it and what to test. The run passes or fails as the core judges it.
