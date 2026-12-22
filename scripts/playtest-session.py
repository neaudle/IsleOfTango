#!/usr/bin/env python3
"""Drive one isolated Preview window through a short playtest and record proof.

    python scripts/playtest-session.py [--exe PATH] [--no-build] [--seed 42] [--minute 5060]

The script starts its own Preview with `--playtest TOKEN --playtest-build SHA`,
where SHA is the checked-out commit and the binary is built with
ISLE_BUILD_COMMIT set to it (pass --no-build with --exe to reuse a binary built
that way). The window only accepts JSON commands on its standard input that
carry this token and SHA; a normal Preview never reads them.

The fixture finds a place, inspects it, follows one resident, changes and
pauses the speed, compares an ordinary and a scripted frame, flies the
player's free camera down to eye level at the place and saves a photo with
its replayable pose, returns to the ordinary view, and leaves. Along
the way it sends a wrong-session line, a wrong-build line and an unknown
command and checks each is refused without changing the view. Everything the
window answers goes to target/playtest/TOKEN/ (session.jsonl, the PNGs and
proof.json); that folder is ignored by Git and stays on this machine.

proof.json records the build, seed, sim minutes, every camera state and, for
each step, whether it was an ordinary viewer action, a staged (scripted)
frame or a pure observation. The world itself is never staged: the session
refuses scene flags and has no command that writes to the simulation.
Exit status is 0 when every check passes and 1 otherwise.
"""
import argparse, json, os, pathlib, queue, secrets, subprocess, sys, threading, time

PREFIX = "Playtest: "
ROOT = pathlib.Path(__file__).resolve().parent.parent


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()


class Window:
    def __init__(self, exe, token, sha, seed, minute):
        self.token, self.sha, self.next_id = token, sha, 1
        args = [str(exe), str(seed), "--minute", str(minute), "--window-size", "1280", "800",
                "--playtest", token, "--playtest-build", sha]
        self.proc = subprocess.Popen(args, cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                     stderr=subprocess.DEVNULL, text=True, bufsize=1)
        self.replies = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.proc.stdout:
            if line.startswith(PREFIX):
                self.replies.put(json.loads(line[len(PREFIX):]))
        self.replies.put(None)

    def reply(self, timeout):
        try:
            return self.replies.get(timeout=timeout)
        except queue.Empty:
            raise SystemExit(f"no reply within {timeout} s")

    def raw(self, obj, timeout=60):
        self.proc.stdin.write(json.dumps(obj) + "\n")
        self.proc.stdin.flush()
        return self.reply(timeout)

    def send(self, command, timeout=180):
        body = {"session": self.token, "build": self.sha, "id": self.next_id, **command}
        self.next_id += 1
        got = self.raw(body, timeout)
        while got is not None and got.get("id") != body["id"]:
            got = self.reply(timeout)
        if got is None:
            raise SystemExit(f"the window closed during {command}")
        return got


def free_camera_route(run, expect, record, place):
    """An ordinary look-around in the player's free camera: from the normal
    view of a place, fly down to eye level in front of it, look along the
    street and back at the entrance, save one photo, and return. Nothing is
    forced: whoever happens to be there is in the frame.

    Each photo's pose record (target/free-camera/*.json) holds a `replay`
    command that redraws the same frame with --capture-pose, for a matched
    before-and-after check later.
    """
    run("locate place for free camera", {"do": "locate", "target": place})
    run("let the view settle", {"do": "wait", "seconds": 2})
    before = run("ordinary view before", {"do": "state"})["steps"][0]["result"]
    entered = run("free camera on", {"do": "player-camera", "on": True})
    on = entered["state"]
    expect("free camera kept the speed", on["speed"] == before["speed"])
    expect("free camera kept the selection", on["selected"] == before["selected"])
    expect("free camera kept following as it was", on["following"] == before["following"])
    expect("free camera is showing", on["camera"]["framing"] == "player free camera")
    eye = on["camera"]["eye"]
    aim = before["camera"]["aim"]
    pitch = on["camera"]["pitch_deg"]
    # Level the eye, cross most of the way to the place, then come down to
    # standing height in front of it.
    reach = ((aim[0] - eye[0]) ** 2 + (aim[1] - eye[2]) ** 2) ** 0.5
    level = run("level the view", {"do": "fly", "turn": [0, -pitch]})
    above = level["steps"][0]["result"]["eye_above_floor"]
    run("fly toward the place", {"do": "fly", "move": [0, 0, max(reach - 16, 0)]})
    down = run("come down to eye level", {"do": "fly", "move": [0, -(above - 1.7), 0]})
    height = down["steps"][0]["result"]["eye_above_floor"]
    expect("eye is near standing height", height is not None and height < 4)
    run("look along the street", {"do": "fly", "turn": [70, 0]})
    run("street view settles", {"do": "wait", "seconds": 1})
    run("free camera street capture", {"do": "capture", "name": "free-street"})
    run("look back at the entrance", {"do": "fly", "turn": [-70, 3]})
    run("entrance view settles", {"do": "wait", "seconds": 1})
    shot = run("free camera photo", {"do": "photo"})
    photo = shot["steps"][0].get("result", {})
    expect("photo records a replay command", "--capture-pose" in photo.get("replay", []))
    run("photo is written", {"do": "wait", "seconds": 1})
    back = run("free camera off", {"do": "player-camera", "on": False})["state"]
    expect("returned to the ordinary camera", back["camera"]["framing"] == "ordinary")
    expect("returned to the same view",
           back["camera"]["aim"] == before["camera"]["aim"]
           and back["camera"]["span"] == before["camera"]["span"]
           and back["camera"]["yaw_deg"] == before["camera"]["yaw_deg"])
    expect("speed unchanged after the free camera", back["speed"] == before["speed"])
    record["free_camera_replay"] = photo.get("replay")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", default=str(ROOT / "target/release/sim_preview"))
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--minute", type=int, default=5060)
    opts = ap.parse_args()

    sha = git("rev-parse", "HEAD")
    if git("status", "--porcelain", "--untracked-files=no"):
        sys.exit("Tracked files differ from HEAD; a playtest binds to an exact commit, so commit or test a clean checkout.")
    if not opts.no_build:
        env = {**os.environ, "ISLE_BUILD_COMMIT": sha}
        subprocess.run(["cargo", "build", "--release", "-p", "sim_preview"], cwd=ROOT, env=env, check=True)
    token = "fixture-" + secrets.token_hex(6)
    win = Window(opts.exe, token, sha, opts.seed, opts.minute)
    ready = win.reply(600)
    if not ready or not ready.get("ready"):
        sys.exit(f"the window did not announce itself: {ready}")

    failures, record = [], {"build": sha, "seed": opts.seed, "token": token,
                            "opening": ready["state"], "steps": []}

    def expect(label, ok):
        if not ok:
            failures.append(label)
        print(("PASS " if ok else "FAIL ") + label)

    def run(label, command, timeout=180):
        got = win.send(command, timeout)
        record["steps"].append({"label": label, "command": command, "reply": got})
        expect(f"{label}: ok", got.get("ok") is True)
        return got

    # Refusals first: none may change the view.
    before = run("state", {"do": "state"})["state"]["view"]
    wrong = win.raw({"session": "someone-else-1", "build": sha, "id": 900, "do": "camera", "reset": True})
    expect("wrong session refused", wrong.get("error") == "wrong-session")
    stale = win.raw({"session": token, "build": "f" * 40, "id": 901, "do": "camera", "reset": True})
    expect("wrong build refused", stale.get("error") == "wrong-build")
    unknown = win.send({"do": "shell", "cmd": "ls"})
    expect("unknown command refused", unknown.get("error") == "unknown-command")
    after = run("state after refusals", {"do": "state"})["state"]["view"]
    expect("refusals left the view alone", before == after)

    run("orient", {"do": "routine", "name": "orient"})
    places = run("find market", {"do": "find", "query": "market"})["steps"][0]["result"]
    place = next((row["id"] for row in places if row["id"].startswith("place:")), None)
    expect("found a place", place is not None)
    if place:
        run("inspect place", {"do": "routine", "name": "inspect-place", "target": place})
    people = run("find residents", {"do": "find", "query": "happening now"})["steps"][0]["result"]
    resident = next((row["id"] for row in people if row["id"].startswith("resident:")), None)
    expect("found a resident", resident is not None)
    if resident:
        run("speed 50", {"do": "speed", "rate": 50})
        follow = run("follow", {"do": "routine", "name": "follow-action", "target": resident})
        expect("following the resident", follow["state"]["following"] == resident)
        start = follow["state"]["minute"]
        waited = run("wait 10 sim minutes", {"do": "wait", "minutes": 10})
        expect("sim time moved", waited["state"]["minute"] >= start + 10)
        run("pause", {"do": "speed", "rate": "pause"})
        compare = run("compare framing", {"do": "routine", "name": "compare-views", "target": resident})
        shots = [s["result"] for s in compare["steps"] if s["do"] == "capture"]
        expect("compare saved an ordinary and a scripted frame",
               [s["framing"] for s in shots] == ["ordinary", "scripted"])
        expect("camera back to ordinary", compare["state"]["camera"]["framing"] == "ordinary")
        run("sequence", {"do": "sequence", "name": "after", "frames": 3, "every_seconds": 0.5})
    run("unfollow", {"do": "unfollow"})
    if place:
        free_camera_route(run, expect, record, place)
    bye = run("leave", {"do": "leave"})
    try:
        code = win.proc.wait(timeout=30)
    except subprocess.TimeoutExpired:
        win.proc.kill()
        code = None
    expect("window left cleanly", code == 0)

    steps = [s for entry in record["steps"] for s in entry["reply"].get("steps", [])]
    record["captures"] = [s["result"] for s in steps if s["do"] == "capture" and "result" in s]
    photos = [s["result"] for s in steps if s["do"] == "photo" and "result" in s]
    record["free_camera_photos"] = photos
    missing_photos = [p[k] for p in photos for k in ("image", "record") if not (ROOT / p[k]).is_file()]
    expect("every free camera photo and pose record is on disk", not missing_photos)
    record["actions"] = {kind: sum(1 for s in steps if s["origin"] == kind)
                         for kind in ("ordinary", "staged", "observe", "session")}
    record["closing"] = bye.get("state")
    missing = [c["file"] for c in record["captures"] if not (ROOT / c["file"]).is_file()]
    expect("every capture is on disk", not missing)
    record["failures"] = failures
    out = ROOT / "target" / "playtest" / token / "proof.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(record, indent=1) + "\n")
    print(f"proof: {out.relative_to(ROOT)}  actions: {record['actions']}  captures: {len(record['captures'])}")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
