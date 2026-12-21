- **A run no longer leaves a process behind for each test it runs.** Each test run's watcher,
  which kills the run's processes if mutastic is killed, waited with `sleep 1`, and the `sleep`
  running when the watcher was stopped outlived it. In a container whose first process reaps
  nothing, as GitHub Actions starts one, every run left one: over 8,000 in half an hour of
  mutants, until no process could start. The watcher now waits on a pipe from mutastic and starts
  no process while it waits.
