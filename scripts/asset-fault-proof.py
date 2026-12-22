#!/usr/bin/env python3
"""Prove that broken model files show as placeholders and recover live.

    python scripts/asset-fault-proof.py [--exe PATH] [--no-build] [--skip-window]

Builds Preview for the checked-out commit (or reuses --exe built with
ISLE_BUILD_COMMIT set to it, with --no-build) and runs three sessions, each
against its own asset root. The real asset folder is never changed.

1. Windowless mailbox, broken root (scripts/asset-fault-fixture.py: the skiff
   is missing and the deck crate is cut short). The opening must arrive
   without waiting for the two broken models and carry exactly two
   `asset_faults`. Then skiff.glb is copied back while the session runs; it
   keeps answering ordinary `observe` requests, and the skiff must leave its
   `placeholders` list within a minute while the crate stays.
2. Windowed playtest, a fresh broken root, seed 42 minute 5100, the harbour
   camera at play zoom (the same aim, span, yaw and tilt as --capture-harbor).
   Captures `harbour-broken` (pink skiff and crate boxes, corner note), copies
   skiff.glb back, waits for the live recovery and captures
   `harbour-recovered` from the same camera.
3. Windowed playtest on the ordinary asset folder, same seed and camera:
   `harbour-clean` with no placeholders and no faults reported.

Sessions 2 and 3 open a window and need an unlocked desktop; --skip-window
runs only the first. Everything lands in target/playtest/asset-fault-ID/
(ignored by Git): proof.json, the windowless frames and preview.log, and the
three harbour PNGs. Exit status: 0 every check passed, 1 a check failed,
3 a deadline passed, 4 no GPU adapter, 2 the build or checkout was unusable.
"""
import argparse, importlib.util, json, os, pathlib, secrets, shutil, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parent.parent
ASSETS = ROOT / "crates" / "sim_preview" / "assets"
SKIFF = "models/tango/skiff.glb"
CRATE = "models/kenney/pirate/crate.glb"
# View::harbor() in crates/sim_preview/src/main.rs, in the playtest camera's units.
HARBOUR = {"do": "camera", "aim": [39, 323], "span": 165, "yaw_deg": -29.79, "tilt_deg": 39.53}
SEED, MINUTE = 42, 5100
RECOVERY_SECS = 60


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), ROOT / "scripts" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


smoke, playtest = load("windowless-smoke"), load("playtest-session")


def broken_root(folder):
    """A fresh fixture root; returns the BEVY_ASSET_ROOT value."""
    subprocess.run([sys.executable, str(ROOT / "scripts" / "asset-fault-fixture.py"), str(folder)],
                   check=True, stdout=subprocess.DEVNULL)
    return folder


def restore_skiff(root):
    # Copy to a side name and rename, so Preview never reads a half-written file.
    target = root / "assets" / SKIFF
    partial = target.with_name(".skiff.glb.partial")
    shutil.copyfile(ASSETS / SKIFF, partial)
    partial.rename(target)


def with_root(root, start):
    """Starts a Preview with BEVY_ASSET_ROOT set to `root`. Always set: a
    binary started directly would otherwise look for assets beside itself."""
    saved = os.environ.pop("BEVY_ASSET_ROOT", None)
    os.environ["BEVY_ASSET_ROOT"] = str(root)
    try:
        return start()
    finally:
        os.environ.pop("BEVY_ASSET_ROOT", None)
        if saved is not None:
            os.environ["BEVY_ASSET_ROOT"] = saved


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", default=str(ROOT / "target/release/sim_preview"))
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--skip-window", action="store_true")
    ap.add_argument("--cold-start", type=float, default=900.)
    ap.add_argument("--action", type=float, default=30.)
    opts = ap.parse_args()

    sha = smoke.git("rev-parse", "HEAD")
    if smoke.git("status", "--porcelain", "--untracked-files=no"):
        sys.exit("Tracked files differ from HEAD; the session binds to an exact commit, so test a clean checkout.")
    if not opts.no_build:
        env = {**os.environ, "ISLE_BUILD_COMMIT": sha}
        if subprocess.run(["cargo", "build", "--release", "-p", "sim_preview"], cwd=ROOT, env=env).returncode:
            sys.exit(2)
    exe = pathlib.Path(opts.exe)
    folder = ROOT / "target" / "playtest" / f"asset-fault-{secrets.token_hex(4)}"
    (folder / "frames").mkdir(parents=True)
    failures, record = [], {"build": sha, "seed": SEED, "minute": MINUTE, "camera": HARBOUR}

    def expect(label, ok):
        if not ok:
            failures.append(label)
        print(("PASS " if ok else "FAIL ") + label)

    status = 0
    session = None
    try:
        # 1. Windowless: the opening does not wait for broken models.
        root = broken_root(folder / "root-windowless")
        session = with_root(root, lambda: smoke.Session(exe, sha, folder, True))
        opening = session.reply(opts.cold_start, "the windowless opening")
        record["windowless_cold_start_seconds"] = round(time.monotonic() - session.started, 1)
        record["windowless"] = [opening]
        faults = faults_of_any(opening)
        expect(f"windowless opening observed ({opening.get('summary')})", opening.get("status") == "observed")
        expect(f"windowless opening carries two asset_faults {faults}",
               faults == {SKIFF: "missing", CRATE: "unreadable"})
        shown = opening.get("presentation", {}).get("placeholders")
        expect(f"windowless opening shows both placeholders {shown}", sorted(shown or []) == sorted([CRATE, SKIFF]))
        restore_skiff(root)
        began, recovered, slowest = time.monotonic(), False, 0.
        while time.monotonic() - began < RECOVERY_SECS:
            asked = time.monotonic()
            reply = session.ask({"action": "observe", "speed": "1x", "seconds": 5}, opts.action)
            slowest = max(slowest, time.monotonic() - asked - 5)
            record["windowless"].append(reply)
            expect(f"windowless step {session.step - 1} observed", reply.get("status") == "observed")
            expect("no fault reported twice", not faults_of_any(reply))
            shown = reply.get("presentation", {}).get("placeholders") or []
            if SKIFF not in shown:
                recovered = True
                expect(f"crate still a placeholder after the skiff recovered {shown}", shown == [CRATE])
                break
        record["windowless_recovery_seconds"] = round(time.monotonic() - began, 1)
        record["windowless_slowest_reply_overhead_seconds"] = round(slowest, 1)
        expect(f"skiff recovered live within {RECOVERY_SECS} s", recovered)
        for reply in record["windowless"]:
            for name in reply.get("images", []):
                if (session.mailbox / name).is_file():
                    shutil.copy(session.mailbox / name, folder / "frames" / name)
        code = session.close()
        session = None
        expect("windowless Preview exited cleanly", code == 0)
        log = (folder / "preview.log").read_text(errors="replace")
        expect("log names the restored skiff", f"Model restored: {SKIFF}" in log)

        if not opts.skip_window:
            harbour(exe, sha, folder, broken_root(folder / "root-window"), True, expect, record)
            harbour(exe, sha, folder, ASSETS.parent, False, expect, record)
        status = 1 if failures else 0
    except smoke.NoGpu as why:
        expect(str(why), False)
        status = 4
    except smoke.Deadline as why:
        expect(str(why), False)
        status = 3
    finally:
        if session is not None:
            session.close()
    record["failures"] = failures
    (folder / "proof.json").write_text(json.dumps(record, indent=1) + "\n")
    print(f"proof: {(folder / 'proof.json').relative_to(ROOT)}")
    sys.exit(status)


def harbour(exe, sha, folder, root, broken, expect, record):
    """One windowed session at the harbour camera, on the real asset folder
    or on a broken fixture that is repaired mid-session."""
    kind = "broken" if broken else "clean"
    token = f"asset-{kind}-{secrets.token_hex(4)}"
    win = with_root(root, lambda: playtest.Window(exe, token, sha, SEED, MINUTE))
    steps, faults = [], {}

    def run(command, timeout=180):
        asked = time.monotonic()
        got = win.send(command, timeout)
        steps.append({"command": command, "seconds": round(time.monotonic() - asked, 2), "reply": got})
        faults.update(faults_of_any(got))
        expect(f"{kind}: {command['do']} ok", got.get("ok") is True)
        return got

    try:
        ready = win.reply(600)
        if not ready or not ready.get("ready"):
            raise SystemExit(f"the {kind} window did not announce itself: {ready}")
        faults.update(faults_of_any(ready))
        run({"do": "speed", "rate": "pause"})
        run(HARBOUR)
        run({"do": "wait", "seconds": 8})
        state = run({"do": "state"})["state"]
        camera = state["camera"]
        if not broken:
            expect(f"clean: no placeholders {state.get('placeholders')}", state.get("placeholders") == [])
            run({"do": "capture", "name": "harbour-clean"})
            expect(f"clean: no asset faults reported {faults}", not faults)
        else:
            expect(f"broken: both placeholders shown {state.get('placeholders')}",
                   sorted(state.get("placeholders") or []) == sorted([CRATE, SKIFF]))
            run({"do": "capture", "name": "harbour-broken"})
            restore_skiff(root)
            began = time.monotonic()
            while time.monotonic() - began < RECOVERY_SECS:
                run({"do": "wait", "seconds": 5})
                state = run({"do": "state"})["state"]
                if SKIFF not in (state.get("placeholders") or []):
                    break
            record["window_recovery_seconds"] = round(time.monotonic() - began, 1)
            expect(f"broken: skiff recovered live {state.get('placeholders')}", state.get("placeholders") == [CRATE])
            expect("broken: camera unchanged for the recovered shot", state["camera"] == camera)
            run({"do": "wait", "seconds": 2})
            run({"do": "capture", "name": "harbour-recovered"})
            expect(f"broken: each fault reported once {faults}", faults == {SKIFF: "missing", CRATE: "unreadable"})
        expect(f"{kind}: every reply within 60 s", all(s["seconds"] < 60 for s in steps))
        run({"do": "leave"})
        win.proc.wait(timeout=30)
    finally:
        if win.proc.poll() is None:
            win.proc.kill()
        shots = ROOT / "target" / "playtest" / token
        for png in shots.glob("*.png") if shots.is_dir() else []:
            shutil.copy(png, folder / png.name.split("-", 1)[-1])
        record[f"window_{kind}"] = {"camera": HARBOUR, "faults": faults, "steps": steps}


def faults_of_any(reply):
    return {f.get("model_path", "").removeprefix("crates/sim_preview/assets/"): f.get("failure")
            for f in (reply or {}).get("asset_faults", [])}


if __name__ == "__main__":
    main()
