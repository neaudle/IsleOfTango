"""Count what a reader opens to find the entry file for three matched tasks.

Each task walks a fixed chain of documents in the order the entry docs link
them. The walk stops at the first document that names the entry file. If no
document names it, the walk falls back to searching the crate for one keyword
from the task, and opens the files in order of most matches until it reaches
the entry file. The "before" walk reads documents from a git revision (default
HEAD). The "after" walk reads the working tree. Source files are read from the
working tree for both walks, so only the guidance differs.

A wrong entry is a file that was opened but did not name the entry file and is
not the entry file itself. The check document is opened only when the walk
has not already shown the exact test command.

    python3 scripts/nav-cost.py [--before REV]
"""

import argparse
import os
import re
import subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

TASKS = [
    {
        "name": "decision",
        "brief": "Make owing someone a favour pull a resident towards helping them.",
        "entry": "crates/sim_core/src/decide/company.rs",
        "crate": "crates/sim_core/src",
        "keyword": "owed",
        "check": "decide::tests::",
        # README row "How residents make choices".
        "before": ["AGENTS.md", "HANDOFF.md", "docs/README.md", "docs/SIMULATION.md", "docs/ARCHITECTURE.md"],
        "after": ["AGENTS.md", "docs/MAP.md"],
    },
    {
        "name": "preview",
        "brief": "When News opens the stalled-truck story, frame the truck instead of the driver.",
        "entry": "crates/preview_story/src/incidents/road.rs",
        "crate": "crates/sim_preview/src",
        "keyword": "stalled",
        "check": "incidents::tests::freight_incident_targets",
        # README row "How the island looks", then ARCHITECTURE from AGENTS.
        "before": ["AGENTS.md", "HANDOFF.md", "docs/README.md", "docs/VISUAL.md", "docs/ASSETS.md", "docs/ARCHITECTURE.md"],
        "after": ["AGENTS.md", "docs/MAP.md"],
    },
    {
        "name": "asset",
        "brief": "Show a new counter dish model at the eating houses.",
        "entry": "crates/sim_preview/src/goods.rs",
        "crate": "crates/sim_preview/src",
        "keyword": "meal_",
        "check": "tango_models::tango_models_food",
        # README row "How the island looks".
        "before": ["AGENTS.md", "HANDOFF.md", "docs/README.md", "docs/VISUAL.md", "docs/ASSETS.md"],
        "after": ["AGENTS.md", "docs/MAP.md"],
    },
]

CHECK_DOC = "docs/TESTING.md"


def read(path, rev):
    if rev is None:
        with open(os.path.join(ROOT, path), "rb") as f:
            return f.read()
    out = subprocess.run(["git", "show", f"{rev}:{path}"], cwd=ROOT, capture_output=True)
    return out.stdout if out.returncode == 0 else None


def names(text, entry):
    tail = entry.split("/src/", 1)[1]
    return tail.encode() in text


def grep_order(crate, keyword):
    hits = []
    for base, _, files in os.walk(os.path.join(ROOT, crate)):
        for f in files:
            if f.endswith(".rs"):
                p = os.path.join(base, f)
                with open(p, "rb") as h:
                    n = len(re.findall(keyword.encode(), h.read(), re.I))
                if n:
                    hits.append((-n, os.path.relpath(p, ROOT)))
    return [p for _, p in sorted(hits)]


def walk(task, rev, chain):
    opened, wrong, shown_check = [], 0, False
    found = False
    for doc in chain:
        text = read(doc, rev)
        if text is None:
            continue
        opened.append((doc, len(text)))
        shown_check |= task["check"].encode() in text
        if names(text, task["entry"]):
            found = True
            break
        if doc not in ("AGENTS.md", "docs/README.md"):
            wrong += 1
    if not found:
        for path in grep_order(task["crate"], task["keyword"]):
            text = read(path, None)
            opened.append((path, len(text)))
            if path == task["entry"]:
                break
            wrong += 1
    if not any(p == task["entry"] for p, _ in opened):
        opened.append((task["entry"], len(read(task["entry"], None))))
    if not shown_check:
        opened.append((CHECK_DOC, len(read(CHECK_DOC, rev))))
    return opened, wrong


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--before", default="HEAD")
    ap.add_argument("--verbose", action="store_true")
    a = ap.parse_args()
    total = {"before": [0, 0, 0], "after": [0, 0, 0]}
    print("task      side    files  guide bytes  source bytes  wrong")
    for t in TASKS:
        for side, rev in (("before", a.before), ("after", None)):
            opened, wrong = walk(t, rev, t[side])
            src = sum(n for p, n in opened if p.endswith(".rs"))
            docs = sum(n for p, n in opened if not p.endswith(".rs"))
            print(f"{t['name']:<9} {side:<7} {len(opened):>5}  {docs:>11}  {src:>12}  {wrong:>5}")
            if a.verbose:
                for p, n in opened:
                    print(f"            {n:>7}  {p}")
            for i, v in enumerate((len(opened), docs + src, wrong)):
                total[side][i] += v
    for side, (files, nbytes, wrong) in total.items():
        print(f"total     {side:<7} {files:>5}  {nbytes:>26}  {wrong:>5}")


if __name__ == "__main__":
    main()
