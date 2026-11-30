- **A failure in the agent and jsonl formats ends the stream with its `run-failed` event.** A
  mistyped command or option, a directory with no project, or tests that fail without any mutant
  said so on stderr only; a tool reading `--format=jsonl` or `--format=agent` now reads the same
  as every edition gives it, the code, the message and the exit status, as the last line on stdout.
