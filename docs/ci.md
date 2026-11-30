# Running in CI

In CI, mutastic is a check like the tests: a score below the bar fails the job. A pull request
needs only the lines it changed, which is quick; a whole run is for `main`, or at night, and can be
split across jobs when it takes too long for one. This page has each of those for a SwiftPM
package and an Xcode project, on GitHub Actions and GitLab CI.

The examples install the `mutastic` command with its installer, which fetches the Swift edition the
first time it meets a Swift project, from 1.5.0 (see [Installing mutastic](install.md)). A SwiftPM
package runs on Linux or macOS: GitHub's Ubuntu and macOS runners have Swift, and on GitLab the
jobs run in Swift's own image, which needs `curl` installed for the installer. An Xcode project runs
on a Mac, as `xcodebuild` does, so its jobs use GitHub's macOS runners; name its scheme with
`--scheme` when it has several (see [Xcode projects](concepts/xcode.md)). Everything a run writes
is under `.build/mutastic/` in the project, an Xcode project's build too.

Actions are pinned to a commit, with the version beside it, as a tag can be moved. A GitLab example
is jobs to add to `.gitlab-ci.yml`.

## Fail the build on a low score

`--threshold` is the score a run must reach, 80 unless set. Below it, the run fails:

```sh
mutastic run --threshold=70
```

`mutastic` exits 0 when the score reaches the threshold and 1 when it doesn't, so the step fails
with it. The other codes aren't about the score: 2 when mutastic couldn't run, such as an option it
doesn't know or a directory with no Package.swift, and 3 for tests that fail with no mutant in.
Each is in [exit codes](reference/commands.md#exit-codes).

Off a terminal, mutastic prints the `concise` format, a line for each missed mutant, made for logs.
`--format` or `MUTASTIC_FORMAT` chooses another. Where a score has to hold, `--confirm-catches` runs
each catching test again on its own, to confirm the catch.

## Fail only on new misses

A package that comes to mutastic with years of code may have a score far below any threshold worth
holding, and a job that fails on every run is soon ignored. `--fail-on-new` fails the run only on
misses that are new: it passes while every mutant no test catches is in the package's baseline, and
fails on any that isn't, whatever the score. Take the baseline once, from `main`, and commit it:

```sh
mutastic baseline
git add .mutastic/baseline.yaml
git commit -m "chore: take a mutastic baseline"
```

Then CI runs with `--fail-on-new`. Without a baseline, it stops with exit code 2.
`mutastic baseline --prune` drops the baseline's mutants that tests catch now.

```sh
mutastic run --fail-on-new
```

## On GitHub Actions

On GitHub Actions (where `GITHUB_ACTIONS=true`), a full run also annotates the line of each of its
first ten misses, so the pull request's changed files show them, and adds a summary to the job's
page. It needs no token or permission. `MUTASTIC_GITHUB=off` leaves both out.

## Only what a pull request changed

`--since=REF` mutates only the lines changed since the branch left `REF`, so a pull request's run
tries its own mutants, not the whole run's. It needs the base branch, and the history back to where
the branch left it, which a CI checkout doesn't have unless asked. Name the base branch as the
remote has it, since the checkout has no local branch of that name. The threshold applies to the
change's mutants alone, and a change that touches no line mutastic mutates has nothing to score,
and passes.

On GitHub Actions, a pull request is checked out as one commit, with no other history;
`fetch-depth: 0` fetches every branch's. A SwiftPM package on Linux, and an Xcode project on a Mac:

```yaml
name: Mutants

on:
  pull_request:

jobs:
  package:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          fetch-depth: 0
      - run: |
          curl -fsSL https://mutastic.io/install.sh | sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"
      - run: mutastic run --since=origin/${{ github.base_ref }} --threshold=80

  app:
    runs-on: macos-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          fetch-depth: 0
      - run: |
          curl -fsSL https://mutastic.io/install.sh | sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"
      - run: mutastic run --scheme=Shop --since=origin/${{ github.base_ref }} --threshold=80
```

On GitLab CI, `GIT_DEPTH: 0` fetches the whole history, and the job fetches the target branch:

```yaml
mutants-changed-lines:
  image: swift:6.4.3-bookworm
  before_script:
    - apt-get update -qq && apt-get install -y -qq curl
    - curl -fsSL https://mutastic.io/install.sh | sh
    - export PATH="$HOME/.local/bin:$PATH"
  rules:
    - if: $CI_PIPELINE_SOURCE == "merge_request_event"
  variables:
    GIT_DEPTH: 0
  script:
    - git fetch origin "$CI_MERGE_REQUEST_TARGET_BRANCH_NAME:refs/remotes/origin/$CI_MERGE_REQUEST_TARGET_BRANCH_NAME"
    - mutastic run --since=origin/$CI_MERGE_REQUEST_TARGET_BRANCH_NAME --threshold=80
```

## Keep the build and the record between runs

mutastic builds a copy of the project in `.build/mutastic/`, and rewrites a file in the copy only
when its bytes change, so the copy stays warm from run to run: only what changed is built again,
whatever a fresh checkout's file times. The same folder keeps the record of the last full run,
which the next compares with: the score line says how far it moved (`= vs last run (same code)`).
A CI job starts from a fresh checkout, where every run would build the project and its
dependencies from nothing and compare with nothing. Cache `.build/mutastic/`, keyed on
`Package.resolved` so new dependencies start a fresh entry, and save it even when the run fails.

On GitHub Actions, a cache entry can't be replaced, so each run saves its own and the next
restores the newest:

```yaml
name: Mutants

on:
  push:
    branches: [main]

jobs:
  whole-package:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - run: |
          curl -fsSL https://mutastic.io/install.sh | sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"
      - uses: actions/cache/restore@55cc8345863c7cc4c66a329aec7e433d2d1c52a9 # v6.1.0
        with:
          path: .build/mutastic/
          key: mutastic-${{ hashFiles('**/Package.resolved') }}-${{ github.run_id }}
          restore-keys: |
            mutastic-${{ hashFiles('**/Package.resolved') }}-
            mutastic-
      - run: mutastic run --threshold=70
      - uses: actions/cache/save@55cc8345863c7cc4c66a329aec7e433d2d1c52a9 # v6.1.0
        if: always()
        with:
          path: .build/mutastic/
          key: mutastic-${{ hashFiles('**/Package.resolved') }}-${{ github.run_id }}
```

An Xcode project's job is the same on `macos-latest`, with its `--scheme`: `**/Package.resolved`
finds the one inside the project too.

On GitLab CI, a job's cache is restored before its script and saved after it, under the same key,
so each run replaces the last; `when: always` saves it when the run fails too:

```yaml
mutants-whole-package:
  image: swift:6.4.3-bookworm
  before_script:
    - apt-get update -qq && apt-get install -y -qq curl
    - curl -fsSL https://mutastic.io/install.sh | sh
    - export PATH="$HOME/.local/bin:$PATH"
  rules:
    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH
  script:
    - mutastic run --threshold=70
  cache:
    key:
      files: [Package.resolved]
      prefix: mutastic
    paths:
      - .build/mutastic/
    when: always
```

The baseline and the ignores aren't in the cache: they're files in `.mutastic/` to commit, so every
checkout has them.

## One run across CI jobs

A whole run can take longer than one CI job should, an Xcode project's most of all. `--shard=N/M`
runs only the Nth of M shares of its mutants, so M jobs side by side each run one share, and
`--from-shards` puts their results back together as the whole run:

```sh
mutastic run --shard=2/4 --threshold=0
mutastic run --from-shards=shares --threshold=70
```

Each mutant is dealt to a share by its id alone, so every mutant is in exactly one share. Each job
still makes its own build and runs every test in the coverage pass, so a mutant's result is the one
a whole run would give it; that build is each share's setup, so splitting a run shares out the
mutants' time, not the build's. A share's score is only that share's, so give each share
`--threshold=0` and the threshold you mean to the run that puts them together.

A share keeps what that run needs in one folder, `.build/mutastic/shares/N-of-M/`: its results, as
`--format=jsonl`'s events, and its own report files and record. `--from-shards=DIR` runs no
mutants: it takes each mutant's result from the share that ran it, wherever the share's folder is
under `DIR`, and then is the whole run, with its summary, reports and threshold. It refuses, with
exit code 2, shares that aren't every share of one run. Put them together on the same commit, with
the same options and `mutastic.yaml`.

On GitHub Actions, a matrix of shares, each uploading its folder, and a last job that downloads
them all. For an Xcode project, use `macos-latest` and its `--scheme` in both jobs:

```yaml
jobs:
  mutants:
    runs-on: ubuntu-latest
    strategy:
      fail-fast: false
      matrix:
        share: [1, 2, 3, 4]
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - run: |
          curl -fsSL https://mutastic.io/install.sh | sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"
      - run: mutastic run --shard=${{ matrix.share }}/4 --threshold=0
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        if: always()
        with:
          name: share-${{ matrix.share }}
          path: .build/mutastic/shares/${{ matrix.share }}-of-4/
          include-hidden-files: true

  mutation-score:
    needs: mutants
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - run: |
          curl -fsSL https://mutastic.io/install.sh | sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"
      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          pattern: share-*
          path: shares
      - run: mutastic run --from-shards=shares --threshold=70
```

On GitLab CI, `parallel:` runs the shares:

```yaml
mutants:
  image: swift:6.4.3-bookworm
  parallel: 4
  before_script:
    - apt-get update -qq && apt-get install -y -qq curl
    - curl -fsSL https://mutastic.io/install.sh | sh
    - export PATH="$HOME/.local/bin:$PATH"
  script:
    - mutastic run --shard=$CI_NODE_INDEX/$CI_NODE_TOTAL --threshold=0
  artifacts:
    when: always
    paths:
      - .build/mutastic/shares/

mutation-score:
  image: swift:6.4.3-bookworm
  needs:
    - job: mutants
      artifacts: true
  before_script:
    - apt-get update -qq && apt-get install -y -qq curl
    - curl -fsSL https://mutastic.io/install.sh | sh
    - export PATH="$HOME/.local/bin:$PATH"
  script:
    - mutastic run --from-shards=.build/mutastic/shares --threshold=70
```

## Reports as artifacts

Each full run writes its report files to `.build/mutastic/`, `mutation.json` and `mutation.html`
unless `--report` chooses others: the HTML is the whole report in one file, which opens from disk,
and the JSON is what report viewers, dashboards and badges read. Upload them even when the run
fails, since that's when they're read.

On GitHub Actions:

```yaml
      - run: mutastic run --threshold=70
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        if: always()
        with:
          name: mutation-report
          path: .build/mutastic/mutation.*
          include-hidden-files: true
```

On GitLab CI:

```yaml
mutants:
  script:
    - mutastic run --threshold=70
  artifacts:
    when: always
    paths:
      - .build/mutastic/mutation.*
```

`--report=sarif` writes `mutation.sarif` too, for code scanning. `--report` replaces the defaults,
so name each file you want: `--report=json --report=html --report=sarif`.
