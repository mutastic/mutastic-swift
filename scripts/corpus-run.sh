#!/usr/bin/env bash
# One project of the corpus (corpus/corpus.yaml) on one platform, run as the nightly runs it: cloned
# at its pinned commit, its own tests first, then a share of its mutants as events, then the same
# share for an agent. The samples hold the shapes we thought of; the corpus holds the ones people
# write, where the bugs that matter turned up.
#
#   scripts/corpus-run.sh NAME PLATFORM                    run one project, print its result line
#   scripts/corpus-run.sh NAME PLATFORM K/N                run part K of N of a whole run
#   scripts/corpus-run.sh --matrix [NAMES] [PLATFORMS] [whole]
#                                                          check corpus.yaml, print its runs as JSON
#   scripts/corpus-run.sh --summary DIR PREV KEY…          the results in DIR as a table, against PREV
#   scripts/corpus-run.sh --whole DIR KEY…                 a whole run's parts, added up, as a table
#
# PLATFORM is linux-6.3.3, linux-6.4.4 or macos-6.4.4, the system and the Swift it runs on: it's
# what the result is filed under, and which `expect:` it's held to. A run's KEY is NAME@PLATFORM.
#
# A whole run does every mutant of a project, not a share: `parts:` jobs, each a part of its own, its
# KEY NAME@PLATFORM_K-of-N. A part runs as events only, and the project's own tests run with the first
# part alone, as the others would only repeat them.
#
# Corpus projects are other people's code, cloned, built and run: in GitHub Actions only. Outside
# it, this runs only an entry whose git is a file:// URL, a fixture standing in for a project, from
# a corpus file CORPUS_FILE names.
#
# A project passes when its expectation holds:
# - score: the run ends with run-finished, a score, at least one mutant, the reports it names
#   written and exit 0 (the threshold is 0: a project's own threshold isn't what's checked), with
#   no internal error and no "tests fail without any mutant"; each of its skip-tests names a test;
#   and the agent run's head has the agent format's shape.
# - refused:<code>: the run ends with run-failed and that code.
# - known:<card>: it fails, as the gap makes it today. Once it scores, it fails the night saying
#   so, so its expect moves to score with the fix.
# A project whose own tests fail is "project-red" and skipped, not failed, unless a refusal is
# what's expected (a red test is often why). Anything else fails, and exits 1. scripts/corpus.py
# judges.
#
# The result is one JSON line, printed and written to KEY.result.json beside the runs' events, logs
# and mutation.json, in CORPUS_OUT ($RUNNER_TEMP/corpus/out, else $TMPDIR's). The clone is in
# $RUNNER_TEMP/corpus/src/NAME.
#
# CORPUS_LIMIT (1800) is each mutastic run's time limit in seconds, CORPUS_TEST_LIMIT (900) the
# project's own tests'. MUTASTIC_BIN is the mutastic-swift to run, with synsites beside it.
# CORPUS_ENTRY is the project's entry as JSON, as --matrix printed it, for a machine with no yq.
set -u

cd "$(dirname "$0")/.." || exit 2
corpus=${CORPUS_FILE:-corpus/corpus.yaml}
limit=${CORPUS_LIMIT:-1800}
test_limit=${CORPUS_TEST_LIMIT:-900}
base="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/corpus"
root=$PWD

# The judgements, in Python: scripts/corpus.py.
corpus_py() {
  python3 -I "$root/scripts/corpus.py" "$@"
}

die() {
  echo "corpus: $1" >&2
  exit 2
}

need() {
  local tool
  for tool in "$@"; do
    command -v "$tool" > /dev/null || die "needs $tool on the PATH"
  done
}

# The corpus as JSON, one entry to a line.
entries() {
  need yq python3
  [ -f "$corpus" ] || die "no corpus file $corpus"
  yq -o=json -I=0 '.projects[]' "$corpus"
}

# Clones commit $2 of $1 into $3, the commit alone, not the history: GitHub serves any commit by its
# hash. What git said is in $4.
clone() {
  { git -C "$3" init -q && git -C "$3" fetch -q --depth=1 "$1" "$2" &&
    git -C "$3" -c advice.detachedHead=false checkout -q FETCH_HEAD; } > "$4" 2>&1 &&
    [ "$(git -C "$3" rev-parse HEAD 2> /dev/null)" = "$2" ]
}

# The project's own tests, in $1, as its people run them; what they printed is in $2. The packages
# it depends on are fetched first, again after a minute when that fails: a clone turned away isn't a
# red project. Tests that fail are run once more, as some fail by chance on a busy machine; tests that
# ran out of time aren't. The rest are its entry's skip-tests, which may fail: `swift test --skip`
# names every other test on one command line, which on Linux is too long for a large project.
#
# An Xcode project's are its scheme's, unsigned and in no cloned simulator, as mutastic runs them:
# `xcode`, which run_one sets, has the options that name it, and is empty for a package.
own_tests() {
  local printed=$2
  cd "$1" || return 1
  shift 2
  local resolve=(swift package resolve) tests=(swift test)
  if [ "${#xcode[@]}" -gt 0 ]; then
    resolve=(xcodebuild -resolvePackageDependencies "${xcode[@]}")
    tests=(xcodebuild test "${xcode[@]}" -derivedDataPath "$base/derived"
      -parallel-testing-enabled NO CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY=)
  fi
  corpus_py limit "$test_limit" "${resolve[@]}" > "$printed" 2>&1 || {
    sleep 60
    corpus_py limit "$test_limit" "${resolve[@]}" >> "$printed" 2>&1
  }
  local status=0
  corpus_py limit "$test_limit" "${tests[@]}" >> "$printed" 2>&1 || status=$?
  if [ "$status" -eq 1 ] && only_failed "$printed" "$@"; then
    echo "corpus: only the entry's skip-tests failed" >&2
    return 0
  fi
  if [ "$status" -ne 0 ] && [ "$status" -ne 124 ]; then
    echo "corpus: they failed (exit $status), so once more. What failed:" >&2
    failures "$printed"
    status=0
    corpus_py limit "$test_limit" "${tests[@]}" > "$printed.again" 2>&1 || status=$?
    cat "$printed.again" >> "$printed"
    rm "$printed.again"
  fi
  return "$status"
}

# Whether the tests that failed in the log $1 are all among the rest, each as mutastic names it,
# `Module.Class/test()`: XCTest says `Test Case 'Class.test' failed`. One that crashed started and
# never ended, and the tests after it didn't run: mutastic's own first run, which leaves these out,
# says how they went. An issue of Swift Testing's is none of them.
only_failed() {
  local log=$1 test names=""
  shift
  [ $# -gt 0 ] || return 1
  grep -qE "recorded an issue|^✘" "$log" && return 1
  for test in "$@"; do
    test=${test#*.}
    test=${test%()}
    names+="${test/\//.}"$'\n'
  done
  local failed
  failed=$(sed -n "s/^Test Case '\([^']*\)' failed.*/\1/p" "$log" | sort -u)
  if grep -qE "Fatal error|unexpected signal" "$log"; then
    local crashed
    crashed=$(comm -23 \
      <(sed -n "s/^Test Case '\([^']*\)' started.*/\1/p" "$log" | sort -u) \
      <(sed -n "s/^Test Case '\([^']*\)' \(passed\|failed\|skipped\).*/\1/p" "$log" | sort -u))
    [ -n "$crashed" ] || return 1
    failed+=$'\n'$crashed
  fi
  failed=$(sed '/^$/d' <<< "$failed")
  [ -n "$failed" ] && ! grep -vxFf <(printf '%s' "$names") <<< "$failed" > /dev/null
}

# The lines of the test log $1 that say what failed, which its last lines often don't: the tests that
# passed are printed after them.
failures() {
  grep -E "error:|Fatal error|recorded an issue|^✘|' failed \\(" "$1" | head -n 40 | sed 's/^/    /' >&2
}

# The mutastic run of a share $2, K/N, of the project in $1, with its entry's args and any more options
# after.
run_share() {
  local project=$1 share=$2
  shift 2
  (cd "$project" && corpus_py limit "$limit" "$mutastic" run . --shard="$share" --threshold=0 "$@")
}

# The project's files its tests left changed in mutastic's copy of the project in $1: a mutant can
# empty one the tests read, and then a good test fails with no mutant in. The sources are changed
# by mutastic itself.
damaged() {
  [ -d "$1/.build/mutastic/copy" ] || return 0
  local found
  found=$(diff -rq --exclude=.build --exclude=.git --exclude=.swiftpm --exclude='*.swift' \
    "$1" "$1/.build/mutastic/copy" 2>&1 | head -n 20)
  [ -z "$found" ] || printf 'corpus: files that differ from the project after the run:\n%s\n' "$found" >&2
}

# What mutastic kept of its run in $1, beside the events, for a failure to be read from the
# artifact: the tests' output and the share's report.
keep_logs() {
  local file
  while IFS= read -r file; do
    tail -c 20000000 "$file" > "$2.$(basename "$file")"
  done < <(find "$1/.build/mutastic" -maxdepth 3 \( -name '*.log' -o -name mutation.json \) -type f 2> /dev/null)
}

run_one() {
  local name=$1 platform=$2 part=${3:-} entry=${CORPUS_ENTRY:-}
  need jq python3 git swift
  if [ -z "$entry" ]; then
    entries | corpus_py matrix "$name" "$platform" "" > /dev/null || exit 2
    entry=$(CORPUS_NAME=$name yq -o=json -I=0 '.projects[] | select(.name == strenv(CORPUS_NAME))' "$corpus")
  fi
  field() { jq -r ".$1 // \"\"" <<< "$entry"; }
  # What the entry says for this system, linux or macos, else for both.
  here() { jq -r --arg system "${platform%%-*}" "(.[\$system].$1 // .$1) // empty | if type == \"array\" then .[] else . end" <<< "$entry"; }
  local git commit shard expect args=() arg
  git=$(field git) commit=$(field commit) shard=$(field shard) expect=$(here expect)
  while IFS= read -r arg; do args+=("$arg"); done < <(here args)
  if [ -z "$part" ]; then
    while IFS= read -r arg; do args+=("$arg"); done < <(here '"night-args"')
  fi
  # The Xcode project's container, scheme and destination, as xcodebuild takes them. mutastic is told
  # the scheme, where the entry names one, and that the build is Xcode's.
  local xcode=() container=project scheme destination
  if [ "$(field kind)" = xcode ]; then
    [ -n "$(field project)" ] || container=workspace
    scheme=$(field scheme) destination=$(field destination)
    xcode=("-$container" "$(field "$container")")
    [ -z "$scheme" ] || { xcode+=(-scheme "$scheme") && args+=("--scheme=$scheme"); }
    [ -z "$destination" ] || xcode+=(-destination "$destination")
    args+=(--build-system=xcode)
  fi
  local skips=()
  # What lists its mutants: which tests run doesn't change them, so `mutants` takes no
  # --exclude-tests.
  local listed=(${args[@]+"${args[@]}"})
  while IFS= read -r arg; do args+=("--exclude-tests=$arg") skips+=("$arg"); done < <(here '"skip-tests"')
  # The share it runs: the night's, or its part of the whole.
  local share=${part:-1/$shard}
  if [ "${GITHUB_ACTIONS:-}" != true ] && [[ "$git" != file://* ]]; then
    die "$name is someone else's code: corpus projects run in GitHub Actions only. Here, only an entry whose git is a file:// URL runs."
  fi

  local mutastic=${MUTASTIC_BIN:-}
  [ -x "$mutastic" ] || die "no mutastic-swift at '$mutastic': just install, then set MUTASTIC_BIN to the one it installed"
  mutastic=$(cd "$(dirname "$mutastic")" && pwd)/$(basename "$mutastic")
  local src=$base/src/$name out=${CORPUS_OUT:-$base/out} key=$name@$platform${part:+_${part%/*}-of-${part#*/}}
  rm -rf "$src" && mkdir -p "$src" "$out"
  out=$(cd "$out" && pwd)
  rm -f "$out/$key".*
  out=$out/$key

  echo "corpus: $key, $git at $commit" >&2
  if ! clone "$git" "$commit" "$src" "$out.clone.log"; then
    cat "$out.clone.log" >&2
    die "couldn't fetch $commit from $git"
  fi

  # A project's misses aren't this repository's: no annotations or job summary from mutastic.
  export MUTASTIC_GITHUB=off

  swift --version > "$out.swift-version.log" 2>&1
  local status=0 red=""
  # An Xcode project with no scheme named has no tests to run by themselves: mutastic picks a scheme.
  if [ "$(field kind)" = xcode ] && [ -z "$scheme" ]; then
    echo "corpus: $name names no scheme, so its own tests aren't run first" >&2
  elif [ -z "$part" ] || [ "${part%%/*}" -eq 1 ]; then
    echo "corpus: $name's own tests…" >&2
    (own_tests "$src" "$out.own-tests.log" ${skips[@]+"${skips[@]}"})
    status=$?
  fi
  if [ "$status" -ne 0 ] && [[ "$expect" != refused:* ]]; then
    red="its own tests fail (exit $status), so mutastic didn't run"
    [ "$status" -eq 124 ] && red="its own tests took over ${test_limit}s, so mutastic didn't run"
    failures "$out.own-tests.log"
    tail -n 40 "$out.own-tests.log" >&2
  fi

  local seconds=0 began agent_status=0 all=""
  : > "$out.events.jsonl"
  : > "$out.run.log"
  : > "$out.agent.txt"
  if [ -z "$red" ]; then
    # How many mutants the project has in all: a line of its own, after the mutants `mutants` lists
    # and before the code it left out.
    (cd "$src" && corpus_py limit "$limit" "$mutastic" mutants ${listed[@]+"${listed[@]}"}) > "$out.mutants.txt" 2> "$out.mutants.log"
    all=$(sed -n 's/^\([0-9][0-9,]*\) mutants\{0,1\}$/\1/p' "$out.mutants.txt" | tail -n 1 | tr -d ,)
    [ -n "$all" ] || tail -n 5 "$out.mutants.log" | sed "s/^/corpus: $name's mutants weren't counted: /" >&2
    echo "corpus: $name, share $share of ${all:-?} mutants as events…" >&2
    began=$SECONDS
    run_share "$src" "$share" ${args[@]+"${args[@]}"} --format=jsonl > "$out.events.jsonl" 2> "$out.run.log"
    status=$?
    seconds=$((SECONDS - began))
    keep_logs "$src" "$out"
    # What the run said of itself: a test that fails alone, say, is named here and nowhere else in
    # the job's log.
    echo "corpus: what $name's run said:" >&2
    { grep -v '^$' "$out.run.log" | tail -n 40
      grep '"reason":"run-finished"' "$out.events.jsonl" | cut -c1-8000; } | sed 's/^/    /' >&2
    if [ -z "$part" ] && grep -q '"reason":"run-finished"' "$out.events.jsonl"; then
      echo "corpus: $name, the same share for an agent…" >&2
      MUTASTIC_AGENT=1 run_share "$src" "$share" ${args[@]+"${args[@]}"} > "$out.agent.txt" 2> "$out.agent.log"
      agent_status=$?
    fi
  fi

  local line verdict
  line=$(corpus_py judge "$key" "$red" "$status" "$seconds" "$out.events.jsonl" "$out.run.log" \
    "$out.agent.txt" "$agent_status" "$all" "$src" <<< "$entry")
  verdict=$?
  echo "$line" | tee "$out.result.json"
  if [ "$verdict" -ne 0 ]; then
    tail -n 60 "$out.run.log" | sed 's/^/    /' >&2
    damaged "$src"
  fi
  return "$verdict"
}

case ${1:-} in
  --matrix) entries | corpus_py matrix "${2:-}" "${3:-}" "${4:-}" ;;
  --whole) shift && corpus_py whole "$@" ;;
  --summary) shift && entries | corpus_py summary "$@" ;;
  "" | -*) die "scripts/corpus-run.sh NAME PLATFORM [K/N], --matrix [NAMES] [PLATFORMS] [whole], --summary DIR PREV KEY… or --whole DIR KEY…" ;;
  *)
    if [ $# -lt 2 ] || [ $# -gt 3 ] || { [ $# -eq 3 ] && ! [[ "$3" =~ ^[1-9][0-9]*/[1-9][0-9]*$ ]]; }; then
      die "scripts/corpus-run.sh NAME PLATFORM [K/N]: linux-6.3.3, linux-6.4.4 or macos-6.4.4"
    fi
    run_one "$@"
    ;;
esac
