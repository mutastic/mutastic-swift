- **mutastic runs on the corpus's real packages every night.** The nightly only listed them. Each
  SwiftPM package in `corpus/corpus.yaml` is now a job of its own on Linux, on Swift 6.3.3 and
  6.4.4, and a few on a Mac with Xcode 27.3: cloned at its pin, its own tests, then a share of its
  mutants as events and again for an agent, held to its `expect:`. The run's page has a table of
  them all against the last good night. `gh workflow run corpus.yml -f only=<name>` runs one.
