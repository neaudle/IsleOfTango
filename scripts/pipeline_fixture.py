#!/usr/bin/env python3
"""Test and demo support for pipeline.py (the standalone runner): a scripted fake worker and a throwaway fixture repo.

The fake worker never calls a model or the network. The pipeline runs it as
`python -I pipeline_fixture.py worker MODE FEATURE-ID` inside the feature's worktree.
"""
import os, subprocess, sys, time

# What each scripted mode does. Chosen by the operator with --fake-mode, never by a brief.
MODES = ("ok", "no-change", "no-report", "breaks-check", "protected", "partial-crash", "timeout", "quota", "auth")


def worker(mode, fid):
    if mode not in MODES:
        print(f"unknown fake mode {mode}", file=sys.stderr)
        return 64
    if mode == "quota":
        print("Claude usage limit reached. Your limit will reset at 5pm.", file=sys.stderr)
        return 1
    if mode == "auth":
        print("Not logged in - Please run /login", file=sys.stderr)
        return 1
    if mode == "no-change":
        print("Report: nothing needed changing.")
        return 0
    os.makedirs("features", exist_ok=True)
    with open(os.path.join("features", f"{fid}.txt"), "w") as f:
        f.write("BREAK\n" if mode == "breaks-check" else f"fake implementation of {fid}\n")
    if mode == "protected":
        with open(os.path.join("scripts", "verify.py"), "a") as f:
            f.write("# tampered\n")
    if mode == "partial-crash":
        print("Traceback: simulated crash after a partial edit", file=sys.stderr)
        return 3
    if mode == "timeout":
        time.sleep(600)
    if mode != "no-report":
        print(f"Report: acceptance met in features/{fid}.txt")
    return 0


VERIFY_STUB = '''import sys, pathlib
# Stand-in for scripts/verify.py: `check` and `unit -p CRATE FILTER` pass unless a file contains BREAK.
bad = [str(p) for p in pathlib.Path("features").glob("*.txt") if "BREAK" in p.read_text()]
print("verify", sys.argv[1:], "FAIL" if bad else "ok", bad)
sys.exit(1 if bad else 0)
'''


def make_fixture_repo(path):
    """A tiny Git repo on branch main with a stub scripts/verify.py. Local identity only; no global config."""
    os.makedirs(os.path.join(path, "scripts"), exist_ok=True)
    with open(os.path.join(path, "scripts", "verify.py"), "w") as f:
        f.write(VERIFY_STUB)
    with open(os.path.join(path, "README.md"), "w") as f:
        f.write("fixture\n")
    ident = ["-c", "user.name=Fixture", "-c", "user.email=fixture@localhost", "-c", "commit.gpgsign=false"]
    for argv in (["init", "-q", "-b", "main"], ["add", "-A"], [*ident, "commit", "-q", "--no-verify", "-m", "fixture base"]):
        subprocess.run(["git", "-C", path, *argv], check=True, capture_output=True)
    return path


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "worker":
        sys.exit(worker(sys.argv[2], sys.argv[3]))
    sys.exit("usage: pipeline_fixture.py worker MODE FEATURE-ID")
