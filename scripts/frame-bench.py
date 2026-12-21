#!/usr/bin/env python3
"""Run the Preview frame benchmark for two rosters on one executable and compare.

    cargo build --release -p sim_preview
    python3 scripts/frame-bench.py [--exe target/release/sim_preview] [--matrix]
                                   [--rosters village island] [--no-vsync]

Each roster runs `sim_preview 42 --frame-bench --frame-bench-roster R` in its
own window, which writes target/frame-bench-rN.json. This script then prints
one matched line per view and speed, so the two populations can be compared
on the same build, seed, window size and VSync. It writes the pair to
target/frame-bench-compare.json.

The smoke run (harbour paused, 20x and Max) takes about half a minute per
roster after start-up. `--matrix` adds the crowded cafe, the whole island and
Follow+News; it takes about three minutes per roster and belongs in
Validation, not in every commit. Close other heavy apps first: the numbers
are only comparable on a quiet machine.
"""
import argparse, json, pathlib, subprocess, sys

KEYS = [
    ("frame p50", "frame_ms", "p50"),
    ("p95", "frame_ms", "p95"),
    ("p99", "frame_ms", "p99"),
    (">33", "frames_over_33ms", None),
    (">100", "frames_over_100ms", None),
    ("main p95", "main_ms", "p95"),
    ("refresh p95", "refresh_ms", "p95"),
    ("sim min/s", "sim_minutes_per_sec", None),
    ("advance p95", "advance_ms", "p95"),
    ("build p95", "snapshot_build_ms", "p95"),
    ("busy", "worker_busy_share", None),
]


def value(row, key, sub):
    v = row.get(key, 0)
    return v.get(sub, 0) if sub else v


def matched(reports):
    """Pair rows across reports by (view, speed), keeping the first report's order."""
    index = [{(r["view"], r["speed"]): r for r in rep["rows"]} for rep in reports]
    order = [(r["view"], r["speed"]) for r in reports[0]["rows"]]
    return [(key, [ix.get(key) for ix in index]) for key in order]


def main():
    ap = argparse.ArgumentParser()
    exe = "target/release/sim_preview" + (".exe" if sys.platform == "win32" else "")
    ap.add_argument("--exe", default=exe)
    ap.add_argument("--rosters", nargs="+", default=["village", "island"])
    ap.add_argument("--matrix", action="store_true")
    ap.add_argument("--no-vsync", action="store_true")
    ap.add_argument("--seed", default="42")
    a = ap.parse_args()
    if not pathlib.Path(a.exe).exists():
        sys.exit(f"{a.exe} not found; build it with: cargo build --release -p sim_preview")
    reports = []
    for roster in a.rosters:
        cmd = [a.exe, a.seed, "--frame-bench", "--frame-bench-roster", roster]
        cmd += ["--frame-bench-matrix"] if a.matrix else []
        cmd += ["--frame-bench-no-vsync"] if a.no_vsync else []
        out = subprocess.run(cmd, capture_output=True, text=True)
        path = next((line.split(": ", 1)[1].strip() for line in out.stdout.splitlines()
                     if line.startswith("Frame bench report: ")), None)
        if out.returncode != 0 or not path:
            sys.stderr.write(out.stdout[-2000:] + out.stderr[-4000:])
            sys.exit(f"frame bench failed for roster {roster} (exit {out.returncode})")
        reports.append(json.loads(pathlib.Path(path).read_text()))
    meta = reports[0]["meta"]
    print(f"commit {meta.get('commit')}  {meta.get('profile')}  {meta.get('os')}/{meta.get('arch')}  "
          f"{meta.get('adapter', {}).get('name')}  {meta.get('window')}  seed {meta.get('seed')}")
    for rep in reports:
        print(f"  residents {rep['meta']['residents']}: startup {rep['meta']['startup_secs']}")
    print("view/speed".ljust(26) + "residents".rjust(10) + "".join(k[0].rjust(12) for k in KEYS))
    for (view, speed), rows in matched(reports):
        for rep, row in zip(reports, rows):
            cells = "".join(
                (f"{value(row, k, s):12.2f}" if row else "missing".rjust(12)) for _, k, s in KEYS)
            print(f"{view}/{speed}".ljust(26) + str(rep["meta"]["residents"]).rjust(10) + cells)
    pathlib.Path("target/frame-bench-compare.json").write_text(json.dumps(reports, indent=1))
    print("Comparison: target/frame-bench-compare.json")


if __name__ == "__main__":
    main()
