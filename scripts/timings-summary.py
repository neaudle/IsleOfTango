#!/usr/bin/env python3
"""Summarize a `cargo build --timings` HTML report: wall time, unit time by class, slowest units.

usage: python scripts/timings-summary.py [report.html] [--top N]
Defaults to target/cargo-timings/cargo-timing.html.
"""
import json, re, sys

args = [a for a in sys.argv[1:] if not a.startswith("--")]
top = int(sys.argv[sys.argv.index("--top") + 1]) if "--top" in sys.argv else 15
if "--top" in sys.argv:
    args = [a for a in args if a != str(top)]
path = args[0] if args else "target/cargo-timings/cargo-timing.html"
html = open(path, encoding="utf-8").read()
m = re.search(r"UNIT_DATA = (\[.*?\n\]);?\n", html, re.S)
units = json.loads(m.group(1))
wall = max(u["start"] + u["duration"] for u in units)
total = sum(u["duration"] for u in units)
print(f"units {len(units)}  wall {wall:.1f}s  summed unit time {total:.1f}s  (parallelism {total / wall:.1f}x)")
by = {}
for u in units:
    kind = "build-script" if "build-script" in (u.get("target") or "") else "lib/bin"
    by[kind] = by.get(kind, 0) + u["duration"]
for k, v in by.items():
    print(f"  {k}: {v:.1f}s")
local = [u for u in units if "IsleOfTango" in json.dumps(u) or u["name"].startswith("sim_")]
print(f"  workspace crates: {sum(u['duration'] for u in local):.1f}s")
print(f"slowest {top} units:")
for u in sorted(units, key=lambda u: -u["duration"])[:top]:
    cg = ""
    s = u.get("sections")
    if s:
        parts = {n: v["end"] - v["start"] for n, v in ((x[0], x[1]) for x in s) if v.get("end") is not None}
        cg = "  " + " ".join(f"{n}={d:.1f}" for n, d in parts.items())
    print(f"  {u['duration']:6.1f}s start {u['start']:6.1f}  {u['name']} {u['version']} {u.get('target','').strip()}{cg}")
