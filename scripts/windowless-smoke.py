#!/usr/bin/env python3
"""Smoke-test the windowless isolated Preview mailbox, with no model involved.

    python scripts/windowless-smoke.py [--exe PATH] [--no-build] [--compare-window]
                                       [--cold-start 900] [--action 30]

Run it on an awake Mac, locked or not, from a clean checkout. It builds Preview
with ISLE_BUILD_COMMIT set to the checked-out commit (or reuses --exe built that
way with --no-build), then starts it exactly as the Runner would:

    sim_preview --isolated-playtester-v1 MAILBOX BUILD_SHA --windowless

There is no window and no Winit: the ordinary main camera and UI draw into an
image. The script writes requests into a fresh mailbox and checks every reply:
the opening composed world and UI, orient, find, follow what Find returned,
MAX speed then 1x speed (the clock must advance), Back, and a clean exit once
the mailbox is removed. Every frame must be a fresh PNG of the action that
asked for it, at the windowless viewport; Preview itself refuses blank or
wrong-sized frames. The seed, minute and camera of each reply are recorded.

With --compare-window it also opens the ordinary windowed mailbox session
(this needs an unlocked desktop) and compares its opening seed, viewport and
camera with the windowless one. Pixels are not compared: the window may draw at
a different display scale.

Startup and actions have separate deadlines: --cold-start covers shader
compilation and model loading before the first frame; --action covers each
later request. Everything lands in target/playtest/windowless-ID/ (ignored by
Git): frames, preview.log and proof.json.

Exit status: 0 every check passed, 1 a check failed, 3 a deadline passed,
4 no GPU adapter was available, 2 the build or checkout was not usable.
"""
import argparse, json, os, pathlib, re, secrets, shutil, struct, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parent.parent
FLAG, WINDOWLESS = "--isolated-playtester-v1", "--windowless"
VIEWPORT = [1440, 900]
NO_GPU = re.compile(r"Unable to find a GPU|no suitable (graphics )?adapter|RequestAdapterError", re.I)


class Deadline(Exception):
    pass


class NoGpu(Exception):
    pass


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()


def png_size(path):
    data = path.read_bytes()[:24]
    if len(data) < 24 or not data.startswith(b"\x89PNG\r\n\x1a\n"):
        return None
    return list(struct.unpack(">II", data[16:24]))


class Session:
    def __init__(self, exe, sha, folder, windowless):
        self.sha, self.step = sha, 0
        self.mailbox = folder / ("mailbox" if windowless else "mailbox-window")
        self.mailbox.mkdir(parents=True)
        self.log = folder / ("preview.log" if windowless else "preview-window.log")
        args = [str(exe), FLAG, str(self.mailbox.resolve()), sha] + ([WINDOWLESS] if windowless else [])
        self.started = time.monotonic()
        with open(self.log, "w") as log:
            self.proc = subprocess.Popen(args, cwd=ROOT, stdin=subprocess.DEVNULL, stdout=log, stderr=log)

    def reply(self, timeout, what):
        path = self.mailbox / f"response-{self.step}.json"
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if path.is_file():
                reply = json.loads(path.read_text())
                self.step += 1
                return reply
            if self.proc.poll() is not None:
                text = self.log.read_text(errors="replace")
                if NO_GPU.search(text):
                    raise NoGpu(f"Preview found no GPU adapter during {what}; see {self.log.relative_to(ROOT)}")
                raise SystemExit(f"Preview exited with code {self.proc.returncode} during {what}; see {self.log.relative_to(ROOT)}")
            time.sleep(0.1)
        raise Deadline(f"no reply to {what} within {timeout:.0f} s")

    def ask(self, action, timeout):
        pending = self.mailbox / f".request-{self.step}"
        pending.write_text(json.dumps(action))
        pending.rename(self.mailbox / f"request-{self.step}.json")
        return self.reply(timeout, action["action"])

    def close(self, timeout=30):
        shutil.rmtree(self.mailbox, ignore_errors=True)
        try:
            return self.proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", default=str(ROOT / "target/release/sim_preview"))
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--compare-window", action="store_true")
    ap.add_argument("--cold-start", type=float, default=900.)
    ap.add_argument("--action", type=float, default=30.)
    opts = ap.parse_args()

    sha = git("rev-parse", "HEAD")
    if git("status", "--porcelain", "--untracked-files=no"):
        sys.exit("Tracked files differ from HEAD; the mailbox binds to an exact commit, so test a clean checkout.")
    if not opts.no_build:
        env = {**os.environ, "ISLE_BUILD_COMMIT": sha}
        subprocess.run(["cargo", "build", "--release", "-p", "sim_preview"], cwd=ROOT, env=env, check=True)
    folder = ROOT / "target" / "playtest" / f"windowless-{secrets.token_hex(4)}"
    frames = folder / "frames"
    frames.mkdir(parents=True)
    failures, record = [], {"build": sha, "steps": []}

    def expect(label, ok):
        if not ok:
            failures.append(label)
        print(("PASS " if ok else "FAIL ") + label)

    def check(label, action, reply, seconds):
        meta = reply.get("presentation", {})
        record["steps"].append({"label": label, "action": action, "seconds": round(seconds, 2), "reply": reply})
        expect(f"{label}: exact build and step", reply.get("build") == sha)
        expect(f"{label}: observed ({reply.get('summary')})", reply.get("status") == "observed")
        expect(f"{label}: windowless", meta.get("mode") == "windowless" and meta.get("viewport") == VIEWPORT)
        for name in reply.get("images", []):
            path = session.mailbox / name
            expect(f"{label}: {name} is a fresh frame of this step",
                   name.startswith(f"frame-{session.step - 1}-") and png_size(path) is not None)
            if path.is_file():
                shutil.copy(path, frames / name)
        return meta

    session = None
    try:
        session = Session(pathlib.Path(opts.exe), sha, folder, True)
        opening = session.reply(opts.cold_start, "the opening (cold startup)")
        record["cold_start_seconds"] = round(time.monotonic() - session.started, 1)
        first = check("opening", None, opening, record["cold_start_seconds"])
        expect("opening shows a frame", len(opening.get("images", [])) == 1)
        record["seed"] = first.get("seed")
        sizes = [f.get("size") for f in first.get("frames", [])]
        expect(f"opening frame is the full viewport {sizes}", sizes and all(s == VIEWPORT for s in sizes))
        minutes = [first.get("minute")]

        def act(label, action):
            began = time.monotonic()
            reply = session.ask(action, opts.action)
            meta = check(label, action, reply, time.monotonic() - began)
            minutes.append(meta.get("minute"))
            return reply, meta

        act("orient", {"action": "orient"})
        found, _ = act("find", {"action": "find", "query": "happening now"})
        match = re.search(r"\((resident:\d+)\)", found.get("summary", ""))
        expect("find returned a resident", match is not None)
        target = match.group(1) if match else "resident:0"
        _, follow = act("follow", {"action": "follow", "target": target})
        expect("following the found resident", follow.get("following") == target)
        _, fast = act("speed MAX", {"action": "observe", "speed": "MAX", "seconds": 3})
        expect("speed reached MAX", fast.get("speed") == "max")
        _, normal = act("speed 1x", {"action": "observe", "speed": "1x", "seconds": 1})
        expect("speed back to 1x", normal.get("speed") == 1)
        act("back", {"action": "back"})
        known = [m for m in minutes if isinstance(m, int)]
        expect(f"island clock advanced {known[:1]} -> {known[-1:]}",
               len(known) == len(minutes) and known == sorted(known) and known[-1] > known[0])
        code = session.close()
        session = None
        expect("Preview exited cleanly when the mailbox closed", code == 0)

        if opts.compare_window:
            window = Session(pathlib.Path(opts.exe), sha, folder, False)
            try:
                shown = window.reply(opts.cold_start, "the windowed opening").get("presentation", {})
            finally:
                window.close()
            record["window_opening"] = shown
            same = {k: (shown.get(k), first.get(k)) for k in ("seed", "viewport")}
            cam = lambda m: {k: m.get("camera", {}).get(k) for k in ("framing", "aim", "span", "yaw_deg", "tilt_deg")}
            expect(f"windowed and windowless openings share seed and viewport {same}",
                   all(a == b and a is not None for a, b in same.values()))
            expect("windowed and windowless openings share the camera", cam(shown) == cam(first))
            expect("windowed and windowless openings are within an island hour",
                   abs((shown.get("minute") or 0) - (first.get("minute") or 0)) <= 60)
        status = 1 if failures else 0
    except NoGpu as why:
        print(f"FAIL {why}")
        failures.append(str(why))
        status = 4
    except Deadline as why:
        print(f"FAIL {why}")
        failures.append(str(why))
        status = 3
    finally:
        if session is not None:
            session.close()
    record["failures"] = failures
    (folder / "proof.json").write_text(json.dumps(record, indent=1) + "\n")
    print(f"proof: {(folder / 'proof.json').relative_to(ROOT)}  frames: {len(list(frames.iterdir()))}")
    sys.exit(status)


if __name__ == "__main__":
    main()
