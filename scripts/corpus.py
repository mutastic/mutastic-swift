"""The corpus's judgements, for scripts/corpus-run.sh: which entries to run and where, what a run's
output says, and the night's table. The shell script runs things; this reads what they left.

    corpus.py matrix ONLY PLATFORMS WHOLE < entries
                                               check the entries, print the runs picked as JSON
    corpus.py judge KEY RED STATUS SECONDS EVENTS LOG AGENT AGENT_STATUS ALL PROJECT < entry
    corpus.py summary DIR PREV KEY… < entries  the results in DIR as a table, against PREV
    corpus.py whole DIR KEY…                   a whole run's parts in DIR, added up, as a table
    corpus.py limit SECONDS COMMAND…           run a command, killed when it takes longer

The entries are corpus.yaml's projects as JSON, one to a line (yq -o=json -I=0 '.projects[]'). A
KEY is a project on a platform, swift-log@linux-6.3.3, and in a whole run a part of it,
swift-log@linux-6.3.3_2-of-4. Python 3.9 or later, the standard library
only.
"""

import json
import os
import re
import signal
import subprocess
import sys

# Where a project runs, by the name a run's key ends with: the system, and the Swift it has. The
# workflow holds each one's image or Xcode.
PLATFORMS = {
    "linux-6.3.3": "linux",
    "linux-6.4.4": "linux",
    "macos-6.4.4": "macos",
}
# The exit status of a run `limit` stopped, as `timeout` gives it.
STOPPED = 124
# The lines the agent format's head may have between the verdict and the rules.
HEAD = (
    "reports: ",
    "vs last run: ",
    "likely flaky: ",
    "flaky: ",
    "order-dependent: ",
    "left files: ",
    "left out nothing: ",
    "no tests: ",
    "watched: ",
    "note: ",
    "stale ignores: ",
)
# The lines that name code left out of a run by the project's own names, so inside the fence.
LEFT_OUT = ("not mutated: const (", "not built here: ")
# What became of a run's mutants, by the last event's names: together, all it ran.
COUNTS = ("killed", "timeout", "survived", "noCoverage", "runtimeError", "ignored", "notReached")
# What a night counts as good: a pass, a refusal it expects, a known gap still there.
GOOD = ("pass", "known")


# A run's key, and a part's, when the run is a whole one.
KEY = re.compile(r"(?P<name>.+)@(?P<platform>[^_]+)(?:_(?P<part>[0-9]+)-of-(?P<parts>[0-9]+))?")


def named_by(key):
    """The project and the platform a key names."""
    match = KEY.fullmatch(key)
    return match.group("name"), match.group("platform")


def read_entries():
    return [json.loads(line) for line in sys.stdin if line.strip()]


def expected(entry, system):
    """What the entry expects on this system: its own there when it has one."""
    return str((entry.get(system) or {}).get("expect") or entry.get("expect") or "")


def problems_of(entry, where):
    """What's wrong with one entry, as sentences."""
    problems = []
    if not isinstance(entry.get("git"), str) or not entry["git"]:
        problems.append(f"{where}: no git")
    if not re.fullmatch(r"[0-9a-f]{40}", str(entry.get("commit", ""))):
        problems.append(f"{where}: commit is a whole hash, 40 hex digits")
    if entry.get("kind") not in ("spm", "xcode"):
        problems.append(f"{where}: kind is spm or xcode")
    platforms = entry.get("platforms") or []
    if not platforms or not set(platforms) <= {"macos", "linux"}:
        problems.append(f"{where}: platforms is macos, linux or both")
    shard = entry.get("shard")
    if entry.get("kind") == "xcode":
        if platforms != ["macos"]:
            problems.append(f"{where}: an Xcode project's platforms is macos alone")
        if bool(entry.get("project")) == bool(entry.get("workspace")):
            problems.append(f"{where}: an Xcode project has a project or a workspace")
    if not isinstance(shard, int) or not 1 <= shard <= 64:
        problems.append(f"{where}: shard is N for --shard=1/N, 1 to 64")
    parts = entry.get("parts", 1)
    if not isinstance(parts, int) or not 1 <= parts <= 64:
        problems.append(f"{where}: parts is how many jobs a whole run takes, 1 to 64")
    here = [entry] + [entry.get(system) or {} for system in platforms]
    for args in [part.get(name, []) for part in here for name in ("args", "night-args")]:
        if not isinstance(args, list) or not all(isinstance(arg, str) and arg.startswith("--") for arg in args):
            problems.append(f"{where}: args and night-args are lists of options")
    skips = [part["skip-tests"] for part in here if "skip-tests" in part]
    if not all(isinstance(tests, list) and all(isinstance(test, str) for test in tests) for tests in skips):
        problems.append(f"{where}: skip-tests is a list of tests")
    elif skips and not entry.get("note"):
        problems.append(f"{where}: skip-tests needs a note saying why")
    if entry.get("nightly-mac") and "macos" not in platforms:
        problems.append(f"{where}: nightly-mac is for a project that runs on macos")
    for system in platforms:
        expect = expected(entry, system)
        if not re.fullmatch(r"score|refused:[a-z][a-z0-9-]*|known:[A-Z][0-9]+[a-z]?", expect):
            problems.append(f"{where}: expect is score, refused:<code> or known:<card>")
        elif expect != "score" and not entry.get("note"):
            problems.append(f"{where}: {expect} needs a note saying why")
    if not entry.get("shapes"):
        problems.append(f"{where}: shapes says what it covers that the others don't")
    return problems


def runs_on(entry, platform, named, asked):
    """Whether this entry runs on this platform: Macs are few, so a project runs on one when its
    entry says every night does, or when it and the platform are both asked for by name."""
    system = PLATFORMS[platform]
    if system not in entry["platforms"]:
        return False
    if asked and platform not in asked:
        return False
    return system != "macos" or bool(entry.get("nightly-mac")) or bool(named and asked)


def matrix(only, platforms, whole):
    """Every entry checked, then the runs `only` and `platforms` pick (every night's when they're
    empty), as {"linux": […], "macos": […], "keys": […]}: a matrix for each system, and every
    run's key. With `whole`, each run is all its parts."""
    picked = only.replace(",", " ").split()
    asked = platforms.replace(",", " ").split()
    entries = read_entries()
    problems = []
    names = []
    for index, entry in enumerate(entries, 1):
        name = entry.get("name")
        where = f"entry {index} ({name or 'no name'})"
        if not isinstance(name, str) or not re.fullmatch(r"[A-Za-z0-9_.-]+", name):
            problems.append(f"{where}: name is one word of letters, digits, _, . or -")
        elif name in names:
            problems.append(f"{where}: another entry is called {name}")
        names.append(name)
        problems.extend(problems_of(entry, where))
    unknown = [name for name in picked if name not in names]
    if unknown:
        problems.append("no entry called " + ", ".join(unknown))
    strange = [platform for platform in asked if platform not in PLATFORMS]
    if strange:
        problems.append(f"no platform {', '.join(strange)}: they are {', '.join(PLATFORMS)}")
    if problems:
        print("\n".join("corpus: " + problem for problem in problems), file=sys.stderr)
        return 2
    chosen = {"linux": [], "macos": [], "keys": []}
    for entry in entries:
        if picked and entry["name"] not in picked:
            continue
        for platform, system in PLATFORMS.items():
            if runs_on(entry, platform, picked, asked):
                run = f"{entry['name']}@{platform}"
                parts = entry.get("parts", 1)
                split = [(f"{run}_{k}-of-{parts}", f"{k}/{parts}") for k in range(1, parts + 1)]
                for key, part in split if whole else [(run, "")]:
                    chosen[system].append({"key": key, "platform": platform, "part": part, "entry": entry})
                    chosen["keys"].append(key)
    if not chosen["keys"]:
        print("corpus: nothing to run: an Xcode project isn't run yet, and the rest run on "
              "the platforms their entries name", file=sys.stderr)
        return 2
    # GitHub runs no matrix longer than this, and says so only once the run has started.
    if max(len(chosen["linux"]), len(chosen["macos"])) > 256:
        print("corpus: over 256 jobs on one system: pick fewer projects or one platform", file=sys.stderr)
        return 2
    print(json.dumps(chosen))
    return 0


def limit(seconds, command):
    """Runs a command in a session of its own, and kills it, and what it started there, when it
    takes longer: with SIGKILL, never SIGTERM, which a package's tests may take as a graceful
    shutdown and outlive (docs/running.md, "Time limits"). `timeout` isn't on every Mac."""
    process = subprocess.Popen(command, start_new_session=True)
    try:
        status = process.wait(timeout=int(seconds))
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.wait()
        return STOPPED
    return status if status >= 0 else 128 - status


def first_line(event):
    message = event.get("message") or ""
    return message.splitlines()[0] if message else ""


def read(path):
    try:
        with open(path, encoding="utf-8", errors="replace") as file:
            return file.read()
    except OSError:
        return ""


def last_event(text):
    """The run's last run-finished or run-failed."""
    last = None
    for line in text.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            event = json.loads(line)
        except ValueError:
            continue
        if event.get("reason") in ("run-finished", "run-failed"):
            last = event
    return last


def without_hints(lines):
    """The head without the hints it ends with: at most two `hint: `<command>` (<why>)` lines,
    after the fence when there is one (contract decision 74)."""
    hints = 0
    while hints < 2 and len(lines) > 1 and re.match(r"hint: `[^`]+` \(.+\)$", lines[-1]):
        lines = lines[:-1]
        hints += 1
    return lines


def fence_shape(lines):
    """What's wrong with what follows the head: the fence, alone, its token matching."""
    opening = re.match(r"<<mutastic-data (?P<token>[0-9a-f]{8})>> ", lines[0]) if lines else None
    if not opening:
        return "after the head, a line outside the fence: " + (lines[0][:80] if lines else "nothing")
    if lines[-1] != f"<<end mutastic-data {opening.group('token')}>>":
        return "the fence doesn't close with its token on the last line"
    markers = [line for line in lines if re.match(r"<<(end )?mutastic-data ", line)]
    if len(markers) != 2:
        return f"{len(markers)} fence markers, not one fence"
    return "ok"


def agent_gaps(verdict):
    """How many mutants the agent run's own verdict says were missed or not covered. The other run's
    count won't do: a mutant a flaky test catches can go either way between the two."""
    counts = re.search(r" · (\d+) [^,·]+, (\d+) [^,·]+, \d+ .+ of \d+ mutants?\b", verdict)
    return int(counts.group(1)) + int(counts.group(2)) if counts else None


def full_marks_shape(rest):
    """What's wrong after the head when nothing was missed: there's nothing to write a test for, so
    no rules: or decline: (decision 35), and a fence only for code this build doesn't have, whose
    names are the project's to quote (decision 82)."""
    if rest and rest[0].startswith("not mutated: "):
        rest = rest[1:]
    if not rest:
        return "ok"
    shape = fence_shape(rest)
    if shape != "ok":
        return shape
    inside = [line for line in rest[1:-1] if line]
    if not inside or not all(line.startswith(LEFT_OUT) for line in inside):
        return "a fence at full marks holds more than the code left out"
    return "ok"


def agent_shape(path, status):
    """What's wrong with the agent run's head, or "ok". The verdict first; then the head's lines,
    reports: among them; then, with a mutant missed or not covered, rules:, decline:, maybe
    tasks:, and one fence with matching tokens around the rest; last, any hints."""
    if status == STOPPED:
        return "stopped at the time limit"
    if status != 0:
        return f"the agent run exited {status}, where the events run finished"
    lines = without_hints(read(path).rstrip("\n").split("\n"))
    if not re.match(r"mutastic: (PASS|FAIL)\b", lines[0]):
        return "line 1 isn't the verdict: " + lines[0][:80]
    gaps = agent_gaps(lines[0])
    if gaps is None:
        return "the verdict doesn't count its mutants: " + lines[0][:80]
    rest = lines[1:]
    head = []
    while rest and rest[0].startswith(HEAD):
        head.append(rest[0])
        rest = rest[1:]
    if not any(line.startswith("reports: ") for line in head):
        return "no reports: line"
    ruled = bool(rest) and rest[0].startswith("rules: ")
    if not gaps:
        return "a rules: line, with no mutant missed" if ruled else full_marks_shape(rest)
    if not ruled:
        return "no rules: line, with mutants missed"
    if len(rest) < 2 or not rest[1].startswith("decline: "):
        return "decline: doesn't follow rules:"
    rest = rest[2:]
    for label in ("tasks: ", "not mutated: "):
        if rest and rest[0].startswith(label):
            rest = rest[1:]
    return fence_shape(rest)


def reports_missing(finished, project):
    """Whether the run named no report, or one it named isn't there."""
    reports = finished.get("reports") or []
    if not reports:
        return "named no report"
    for report in reports:
        if not os.path.isfile(os.path.join(project, report)):
            return f"named {report}, which isn't there"
    return ""


def what_it_did(status, last, text, project):
    """What the run came to: ("score", "") when it ended as a score should, else a code and why."""
    if status == STOPPED:
        return "time-limit", f"stopped at the time limit (exit {status})"
    if last is None:
        if status == 4:
            return "internal", "an internal error, with no last event"
        return "no-last-event", f"ended with no last event (exit {status}): it crashed or was stopped"
    if last["reason"] == "run-failed":
        return last.get("code") or "other", first_line(last)
    if status == 4:
        return "internal", "an internal error after it finished"
    if status == 3 or "without any mutant" in text:
        return "tests-fail-without-any-mutant", "the tests fail without any mutant"
    unnamed = [left["test"] for left in last.get("testsLeftOut") or [] if not left.get("matched")]
    if unnamed:
        return "skips-no-test", "skip-tests names no test of its: " + ", ".join(unnamed)
    if not last.get("mutants"):
        return "no-mutants", "finished with 0 mutants"
    if last.get("score") is None:
        return "no-score", "run-finished has no score"
    if status != 0:
        return f"exit-{status}", f"finished, but exited {status} at threshold 0"
    missing = reports_missing(last, project)
    if missing:
        return "no-report", "finished, but " + missing
    return "score", ""


def judge(key, red, status, seconds, events, log, agent, agent_status, counted, project):
    """The result line, and whether it failed. The entry is on stdin, as JSON."""
    entry = json.loads(sys.stdin.read())
    name, platform = named_by(key)
    part = KEY.fullmatch(key).group("part")
    expect = expected(entry, PLATFORMS[platform])
    result = {
        "key": key,
        "name": name,
        "platform": platform,
        "expect": expect,
        "outcome": "fail",
        "exit": None,
        "mutants": None,
        "all": int(counted) if counted.isdigit() else None,
        "unviable": None,
        "score": None,
        "seconds": None,
        "got": None,
        "reason": "",
        "agent": None,
    }

    def done(outcome, reason):
        result["outcome"] = outcome
        result["reason"] = reason
        print(json.dumps(result))
        return 1 if outcome in ("fail", "fixed") else 0

    if red:
        return done("project-red", red)
    status = int(status)
    result["exit"] = status
    result["seconds"] = int(seconds)
    text = read(events) + read(log)
    last = last_event(read(events))
    if last and last["reason"] == "run-finished":
        result["mutants"] = last.get("mutants")
        result["score"] = last.get("score")
        result["unviable"] = (last.get("build") or {}).get("unviable")
        for count in COUNTS:
            result[count] = last.get(count)
        result["flaky"] = len(last.get("flaky") or [])
    got, why = what_it_did(status, last, text, project)
    # A part of a whole run has no agent run, and a small project's last part may hold no mutant.
    if part and got == "no-mutants":
        got, why = "score", ""
    if got == "score" and not part:
        result["agent"] = agent_shape(agent, int(agent_status))
        if result["agent"] != "ok":
            got, why = "agent-head", "agent head: " + result["agent"]
    result["got"] = got

    if expect == "score":
        return done("pass", "") if got == "score" else done("fail", f"{got}: {why}")
    if expect.startswith("refused:"):
        if got == expect.split(":", 1)[1]:
            return done("pass", why)
        if got == "score":
            return done("fixed", f"expected {expect}, but it scores now: update expect")
        return done("fail", f"expected {expect}, got {got}: {why}")
    card = expect.split(":", 1)[1]
    if got == "score":
        return done("fixed", f"{card} now passes, update expect to score")
    return done("known", f"{card}: {got}: {why}")


def cell(text):
    return str(text).replace("|", "\\|").replace("\n", " ")


def shown(result, regressed):
    outcome = result["outcome"]
    if outcome == "pass" and str(result["expect"]).startswith("refused:"):
        return "✓ refused, as expected"
    if outcome == "pass":
        return "✓ pass"
    if outcome == "known":
        return "○ known: " + cell(result["reason"])
    if outcome == "fixed":
        return f"**↑ {cell(result['reason'])}**"
    if outcome == "project-red":
        return "– project red: " + cell(result["reason"])
    if outcome == "no-runner":
        return "– not run: " + cell(result["reason"])
    if regressed:
        return f"**✗ fails now: {cell(result['reason'])}**"
    return "✗ " + cell(result["reason"])


def results_in(results_dir, keys, corpus):
    """Each run's result line from DIR, or a failure for a job that stopped before it wrote one. A
    job no runner took, as DIR/no-runner.txt lists them, ran nothing, so it isn't one."""
    untaken = read(os.path.join(results_dir, "no-runner.txt")).splitlines()
    results = []
    for key in keys:
        lines = read(os.path.join(results_dir, key + ".result.json")).strip().splitlines()
        try:
            results.append(json.loads(lines[-1]))
            continue
        except (ValueError, IndexError):
            pass
        name, platform = named_by(key)
        expect = expected(corpus.get(name, {}), PLATFORMS.get(platform, ""))
        outcome, reason = "fail", "no result: its job stopped before it wrote one"
        if key in untaken:
            outcome, reason = "no-runner", "GitHub had no runner for it"
        results.append({"key": key, "name": name, "platform": platform, "expect": expect,
                        "outcome": outcome, "reason": reason})
    return results


def summary(results_dir, previous, keys):
    """DIR's results as one file, DIR/corpus-results.jsonl, and a Markdown table for the job
    summary, against PREV, the last good night's file. A project that was good then and fails now
    is what the night is for: it's named, red, and the exit is 1. So is one whose known gap is
    closed, until its expect says score."""
    corpus = {entry["name"]: entry for entry in read_entries()}
    results = results_in(results_dir, keys, corpus)
    earlier = {}
    for line in read(previous).splitlines():
        if line.strip():
            result = json.loads(line)
            earlier[result["key"]] = result
    before = {key: result["outcome"] for key, result in earlier.items()}
    # What didn't run this time keeps its last result in the file, so a night with no Mac, or a run
    # of one project, doesn't hide a project that stopped working from the run after it.
    ran = {r["key"] for r in results if r["outcome"] != "no-runner"}
    kept = [r for key, r in earlier.items() if key not in ran and r["name"] in corpus]
    replaced = {r["key"] for r in kept}
    with open(os.path.join(results_dir, "corpus-results.jsonl"), "w", encoding="utf-8") as merged:
        for result in [r for r in results if r["key"] not in replaced] + kept:
            merged.write(json.dumps(result) + "\n")

    regressed = {r["key"] for r in results if r["outcome"] == "fail" and before.get(r["key"]) in GOOD}
    fixed = [r for r in results if r["outcome"] == "fixed"]
    counts = {}
    for result in results:
        counts[result["outcome"]] = counts.get(result["outcome"], 0) + 1
    print(f"## Corpus: {len({r['name'] for r in results})} projects, {len(results)} runs")
    print()
    tally = ", ".join(f"{count} {outcome}" for outcome, count in sorted(counts.items()))
    print(tally + ("" if before else "; no earlier results to compare with"))
    print()
    for result in results:
        key, reason = result["key"], result["reason"]
        if key in regressed:
            print(f"- **✗ {key} was good last time and fails now:** {cell(reason)}")
            print(f"::error title=Corpus: {key} fails now::{key} was good last time: {reason}", file=sys.stderr)
    for result in fixed:
        key, reason = result["key"], result["reason"]
        print(f"- **↑ {key}:** {cell(reason)} in corpus/corpus.yaml")
        print(f"::error title=Corpus: {key} now passes::{reason} in corpus/corpus.yaml", file=sys.stderr)
    if regressed or fixed:
        print()
    print("| Project | Platform | Expect | Result | Mutants | Score | Took | Last time |")
    print("| --- | --- | --- | --- | ---: | ---: | ---: | --- |")
    for result in results:
        key = result["key"]
        score = "" if result.get("score") is None else f"{result['score']}%"
        mutants = "" if result.get("mutants") is None else result["mutants"]
        if mutants != "" and result.get("all"):
            mutants = f"{mutants} of {result['all']}"
        took = "" if result.get("seconds") is None else f"{result['seconds']}s"
        print(
            f"| {result['name']} | {result['platform']} | {result['expect']} "
            f"| {shown(result, key in regressed)} | {mutants} | {score} | {took} | {before.get(key, '—')} |"
        )
    xcode = [entry["name"] for entry in corpus.values() if entry.get("kind") == "xcode"]
    print()
    print(f"Xcode projects, run only when asked for by name: {', '.join(xcode)}.")
    return 1 if regressed or fixed else 0


def whole(results_dir, keys):
    """A whole run's parts, added up a project at a time, as a Markdown table, and the same as JSON
    lines in DIR/corpus-whole.jsonl. A project is done when each part ended as expected and their
    mutants come to all it has; one that isn't makes the exit 1."""
    projects = {}
    for result in results_in(results_dir, keys, {}):
        projects.setdefault(named_by(result["key"]), []).append(result)
    rows = [added_up(name, platform, parts) for (name, platform), parts in projects.items()]
    with open(os.path.join(results_dir, "corpus-whole.jsonl"), "w", encoding="utf-8") as out:
        out.writelines(json.dumps(row) + "\n" for row in rows)
    done = sum(row["done"] for row in rows)
    unscored = sum(row["done"] and not row["scored"] for row in rows)
    apart = f", and {unscored} stopped as expected" if unscored else ""
    print(f"## Corpus, every mutant: {done - unscored} of {len(rows)} runs complete{apart}")
    print()
    print("| Project | Platform | Result | Parts | Mutants | Caught | Missed | No test | Flaky | Hours |")
    print("| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for row in rows:
        result = "✗ " + cell("; ".join(row["problems"]))
        if row["done"]:
            result = "✓ complete" if row["scored"] else "✓ stopped, as expected"
        print(
            f"| {row['name']} | {row['platform']} | {result} | {row['ended']} of {row['parts']} "
            f"| {row['mutants']} of {row['all'] or '?'} | {row['killed'] + row['timeout']} | {row['survived']} "
            f"| {row['noCoverage']} | {row['flaky']} | {row['seconds'] / 3600:.1f} |"
        )
        for problem in row["problems"]:
            print(f"::error title=Corpus: {row['name']}@{row['platform']}::{problem}", file=sys.stderr)
    return 0 if done == len(rows) else 1


def added_up(name, platform, parts):
    """One project's parts as one row: the sums, and what stopped it being done, if anything."""
    ended = [part for part in parts if part["outcome"] in GOOD]
    row = {"name": name, "platform": platform, "parts": len(parts), "ended": len(ended)}
    for count in ("mutants", "seconds", "flaky", *COUNTS):
        row[count] = sum(part.get(count) or 0 for part in parts)
    row["all"] = max((part.get("all") or 0 for part in parts), default=0)
    # Many parts can stop for one reason: each reason once, with the first part it stopped.
    problems = {}
    for part in parts:
        if part not in ended:
            problems.setdefault(part["reason"], part["key"])
    row["problems"] = [f"{key}: {reason}" for reason, key in problems.items()]
    scored = any(part.get("got") == "score" for part in ended)
    if not problems and scored and not row["all"]:
        row["problems"].append("none of its parts counted the project's mutants")
    elif not problems and scored and row["mutants"] != row["all"]:
        row["problems"].append(f"its parts ran {row['mutants']} mutants, and it has {row['all']}")
    row["done"] = not row["problems"]
    # One refused, or stopped by a known gap, as expected is done, but ran no mutant.
    row["scored"] = scored
    return row


def main(args):
    if args[:1] == ["matrix"] and len(args) == 4 and args[3] in ("", "whole"):
        return matrix(args[1], args[2], args[3] == "whole")
    if args[:1] == ["whole"] and len(args) >= 3:
        return whole(args[1], args[2:])
    if args[:1] == ["judge"] and len(args) == 11:
        return judge(*args[1:])
    if args[:1] == ["summary"] and len(args) >= 3:
        return summary(args[1], args[2], args[3:])
    if args[:1] == ["limit"] and len(args) >= 3:
        return limit(args[1], args[2:])
    print("corpus.py matrix ONLY PLATFORMS WHOLE | judge … | summary DIR PREV KEY… | whole DIR KEY… | "
          "limit SECONDS COMMAND…",
          file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
