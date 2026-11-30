"""Joins the site finder's JSON with `mutants`' listing: the mutants 61d88cb skips by #54's rule.

join.py OUT: reads OUT/mutants-{before,after}.txt and OUT/synsites-{before,after}/*.jsonl, writes
OUT/newly-arid.tsv, OUT/newly-arid.txt (ids) and OUT/counts.json.
"""

import collections
import glob
import json
import os
import re
import sys

out = sys.argv[1]
NEW = ("only calls a function that only writes output", "only feeds a function that only writes output")
LINE = re.compile(r"^(m[0-9a-f]+) (.+?):(\d+):(\d+) (\S+) (.*) in (.*)$")


def listing(side):
    rows = []
    for text in open(os.path.join(out, f"mutants-{side}.txt"), encoding="utf-8", errors="replace"):
        m = LINE.match(text.rstrip("\n"))
        if m:
            rows.append(
                dict(id=m[1], file=m[2], line=int(m[3]), col=int(m[4]), op=m[5], change=m[6], fn=m[7])
            )
    return rows


def sites(side):
    found = {}
    for path in glob.glob(os.path.join(out, f"synsites-{side}", "*.jsonl")):
        for text in open(path, encoding="utf-8", errors="replace"):
            try:
                record = json.loads(text)
            except ValueError:
                continue
            for site in record.get("sites", []):
                key = (record["file"], site["line"], site["column"], site["operator"])
                found.setdefault(key, set()).add(site.get("arid") or "")
    return found


def place(listed_file, site_files):
    for f in site_files:
        if f == listed_file or f.endswith("/" + listed_file):
            return f
    return None


counts = {}
arid_by_side = {}
for side in ("before", "after"):
    rows = listing(side)
    found = sites(side)
    files = sorted({k[0] for k in found})
    cache = {}
    arid = {}
    reasons = collections.Counter()
    for row in rows:
        if row["file"] not in cache:
            cache[row["file"]] = place(row["file"], files)
        f = cache[row["file"]]
        got = found.get((f, row["line"], row["col"], row["op"]), set()) if f else set()
        reason = "; ".join(sorted(r for r in got if r))
        if reason:
            arid[row["id"]] = (row, reason)
            reasons[reason] += 1
    arid_by_side[side] = (rows, arid)
    counts[side] = dict(
        mutants=len(rows), arid=len(arid), reasons=dict(reasons), synsites_files=len(files)
    )

before_rows, before_arid = arid_by_side["before"]
after_rows, after_arid = arid_by_side["after"]
before_ids = {r["id"] for r in before_rows}
newly = [
    (i, row, reason)
    for i, (row, reason) in after_arid.items()
    if i not in before_arid and any(n in reason for n in NEW)
]
newly.sort(key=lambda x: (x[1]["file"], x[1]["line"], x[1]["col"]))
counts["newly_arid"] = len(newly)
counts["newly_arid_missing_before"] = [i for i, _, _ in newly if i not in before_ids]
counts["arid_lost"] = [i for i in before_arid if i not in after_arid]
with open(os.path.join(out, "newly-arid.tsv"), "w", encoding="utf-8") as tsv:
    for i, row, reason in newly:
        tsv.write(
            "\t".join(
                [i, f'{row["file"]}:{row["line"]}:{row["col"]}', row["op"], row["change"], row["fn"], reason]
            )
            + "\n"
        )
with open(os.path.join(out, "newly-arid.txt"), "w", encoding="utf-8") as ids:
    for i, _, _ in newly:
        if i in before_ids:
            ids.write(i + "\n")
with open(os.path.join(out, "counts.json"), "w", encoding="utf-8") as f:
    json.dump(counts, f, indent=1)
print(json.dumps(counts, indent=1))
