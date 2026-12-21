- **mutastic runs on every pull request's own lines.** A change to the engine fails when its tests
  miss a mutant on the lines it changed that wasn't missed before, judged by mutastic-rs pinned
  to one commit against the baseline in `crates/mutastic-swift/.mutastic/baseline.yaml`. Main's
  protection is written down in `scripts/protect-main.sh`, with `--check` to say whether it
  still holds.
