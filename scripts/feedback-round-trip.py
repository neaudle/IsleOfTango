#!/usr/bin/env python3
"""Send one synthetic Feedback note through ordinary Preview and Runner, then
capture the Sent notes tab showing Runner's answer.

    python scripts/feedback-round-trip.py --feedback-dir DIR --runner RUNNER \
        --state SCRATCH/State/runner [--exe PATH --no-build] [--restart]

DIR must be an existing private folder outside any Git checkout, given by its
real path (on macOS a temporary folder lives under /private/var or
/private/tmp, not the /var or /tmp symlinks). RUNNER is a Runner checkout with
pipeline.py. --state must be a scratch folder named State/runner so the draft
job Runner proposes never reaches the real queue.

The window is a playtest session (see scripts/playtest-session.py) bound to
the checked-out commit. It opens Feedback, types the note, presses Capture
current view, clicks once on the picture, presses Submit and reads the report
ID from the window's message. Runner's feedback-sync then imports the report.
Back in Preview (a fresh window with --restart), the Sent notes tab must show
'Report <id>' with 'proposed · player-feedback-<id>'; that view is saved as
.pipeline-evidence/screenshot-feedback-sent-notes.png.

Nothing is uploaded. The note is a harmless fixture. Console output names
report IDs and checks only, never the folder path. Exit status is 0 when
every check passes and 1 otherwise.
"""
import argparse, json, os, pathlib, secrets, shutil, subprocess, sys, time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from importlib import import_module

playtest = import_module("playtest-session")
ROOT, Window, git = playtest.ROOT, playtest.Window, playtest.git

NOTE = "Synthetic round-trip check: the circled spot is only a test mark."


def private_folder(text):
    path = pathlib.Path(text)
    if not path.is_absolute() or os.path.realpath(path) != str(path) or not path.is_dir():
        sys.exit("--feedback-dir must be an existing folder given by its real path, with no symlinks")
    if any((parent / ".git").exists() for parent in (path, *path.parents)):
        sys.exit("--feedback-dir must be outside any Git checkout")
    return path


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", default=str(ROOT / "target/release/sim_preview"))
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--minute", type=int, default=5060)
    ap.add_argument("--feedback-dir", required=True)
    ap.add_argument("--runner", required=True, help="Runner checkout containing pipeline.py")
    ap.add_argument("--state", required=True, help="scratch State/runner folder")
    ap.add_argument("--restart", action="store_true", help="read Sent notes in a fresh window")
    ap.add_argument("--evidence", default=str(ROOT / ".pipeline-evidence/screenshot-feedback-sent-notes.png"))
    opts = ap.parse_args()

    mailbox = private_folder(opts.feedback_dir)
    state = pathlib.Path(opts.state).resolve()
    if state.name != "runner" or state.parent.name != "State":
        sys.exit("--state must be a scratch folder named State/runner")
    if (pathlib.Path(opts.runner) / "pipeline.py").is_file() is False:
        sys.exit("--runner must be a Runner checkout with pipeline.py")
    state.mkdir(parents=True, exist_ok=True)

    sha = git("rev-parse", "HEAD")
    if git("status", "--porcelain", "--untracked-files=no"):
        sys.exit("Tracked files differ from HEAD; a playtest binds to an exact commit.")
    env = {**os.environ, "ISLE_FEEDBACK_DIR": str(mailbox)}
    if not opts.no_build:
        subprocess.run(["cargo", "build", "--release", "-p", "sim_preview"], cwd=ROOT,
                       env={**env, "ISLE_BUILD_COMMIT": sha}, check=True)

    failures, record = [], {"build": sha, "seed": opts.seed, "steps": []}

    def expect(label, ok):
        if not ok:
            failures.append(label)
        print(("PASS " if ok else "FAIL ") + label)
        return ok

    def open_window():
        # Window reads the environment it is started with; the feedback folder
        # is the only addition.
        saved = os.environ.get("ISLE_FEEDBACK_DIR")
        os.environ["ISLE_FEEDBACK_DIR"] = str(mailbox)
        try:
            win = Window(opts.exe, "feedback-" + secrets.token_hex(6), sha, opts.seed, opts.minute)
        finally:
            if saved is None:
                os.environ.pop("ISLE_FEEDBACK_DIR", None)
            else:
                os.environ["ISLE_FEEDBACK_DIR"] = saved
        ready = win.reply(600)
        if not ready or not ready.get("ready"):
            sys.exit(f"the window did not announce itself: {ready}")
        return win

    def run(win, label, command, timeout=180):
        got = win.send(command, timeout)
        record["steps"].append({"label": label, "command": command, "reply": got})
        expect(f"{label}: ok", got.get("ok") is True)
        return got

    def result(got):
        return (got.get("steps") or [{}])[0].get("result") or {}

    win = open_window()
    settle = {"do": "wait", "seconds": 1.5}
    run(win, "pause", {"do": "speed", "rate": "pause"})
    run(win, "open Feedback", {"do": "feedback", "tab": "new-note"})
    run(win, "let it draw", settle)
    run(win, "type note", {"do": "feedback-note", "text": NOTE})
    run(win, "capture current view", {"do": "feedback-capture"}, timeout=60)
    run(win, "mark the picture", {"do": "feedback-mark", "at": [0.5, 0.45]})
    sent = run(win, "submit", {"do": "feedback-submit"})
    report = result(sent).get("report", "")
    expect("submit named a report ID", len(report) == 32)
    expect("message names the same ID", report and report in result(sent).get("message", ""))
    run(win, "show the message", settle)
    run(win, "capture submitted message", {"do": "capture", "name": "feedback-submitted"})
    if not report:
        win.send({"do": "leave"})
        sys.exit("no report to follow")

    saved = mailbox / "reports" / f"{report}.json"
    data = json.loads(saved.read_text()) if saved.is_file() else {}
    context = data.get("context", {})
    expect("report has seed and minute", "seed" in context and "minute" in context)
    expect("report has exactly one mark", len(data.get("marks", [])) == 1)
    expect("screenshot sits next to the report", (mailbox / "reports" / f"{report}.png").is_file())
    record["report"] = {"id": report, "seed": context.get("seed"), "minute": context.get("minute"),
                        "build_commit": context.get("build_commit")}

    if opts.restart:
        win.send({"do": "leave"})
        win.proc.wait(timeout=30)

    sync = subprocess.run([sys.executable, "pipeline.py", "--repo", str(ROOT), "--state", str(state),
                           "feedback-sync"], cwd=opts.runner, env=env, capture_output=True, text=True)
    expect("Runner feedback-sync succeeded", sync.returncode == 0)
    answer_path = mailbox / "results" / f"{report}.json"
    answer = json.loads(answer_path.read_text()) if answer_path.is_file() else {}
    job = f"player-feedback-{report}"
    expect("Runner answered for the same ID", answer.get("id") == report and answer.get("job_id") == job)
    expect("the scratch job is only proposed", answer.get("status") == "proposed")

    if opts.restart:
        win = open_window()
        run(win, "pause", {"do": "speed", "rate": "pause"})
    rows = result(run(win, "open Sent notes", {"do": "feedback", "tab": "sent-notes"})).get("sent", [])
    row = next((r for r in rows if r.get("report") == report), {})
    expect("Sent notes lists the report", bool(row))
    expect("Sent notes shows the proposed job", row.get("status") == f"proposed · {job}")
    run(win, "let it draw", settle)
    shot = run(win, "capture Sent notes", {"do": "capture", "name": "feedback-sent-notes"})
    win.send({"do": "leave"})
    win.proc.wait(timeout=30)

    folder = ROOT / "target/playtest" / win.token
    pngs = sorted(folder.glob("*-feedback-sent-notes.png"))
    if expect("Sent notes capture saved", bool(pngs) and shot.get("ok") is True):
        evidence = pathlib.Path(opts.evidence)
        evidence.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(pngs[-1], evidence)
    record["failures"] = failures
    (folder / "feedback-proof.json").write_text(json.dumps(record, indent=2))
    print(f"report {report}: {'all checks passed' if not failures else f'{len(failures)} failed'}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
