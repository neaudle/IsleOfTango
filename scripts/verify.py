#!/usr/bin/env python3
"""Tiered verification for Isle of Tango. See docs/BUILD.md for the measurements behind it.

    python scripts/verify.py check [--graphics]        static check, seconds
    python scripts/verify.py unit  [-p CRATE] [FILTER] unit tests of the crates you changed
    python scripts/verify.py smoke [FILTER]            every headless unit test, in parallel
    python scripts/verify.py integration               smoke + tests/ binaries + graphics crates
    python scripts/verify.py full [--background]       integration + ignored tests + release replay check
    python scripts/verify.py status                    last result of every tier

Every tier compiles once (`cargo test --no-run`), then runs the test executables directly and in
parallel, so a run never pays for a second cargo invocation. Heavy phases take a machine-wide slot
(see SLOTS below) so concurrent agents in different worktrees queue instead of thrashing the CPU.
Nothing here weakens a test: tiers differ in which tests run, never in how they are judged.

ISLE_TEST_TIMEOUT overrides the per-executable defaults of 180 seconds for unit
and smoke, 360 for integration, and 900 for ignored tests.
Per-test runtimes are reported, not gated by default. ISLE_TEST_BUDGET_UNIT and
ISLE_TEST_BUDGET_INTEGRATION optionally enforce warning and failure times (milliseconds)
for non-ignored tests. ISLE_DOCTEST_TIMEOUT defaults to 300 seconds and
ISLE_REPLAY_TIMEOUT to 1200 seconds. When an executable times out after some of its tests
already failed, those tests run again on their own (ISLE_FAILED_RERUN_TIMEOUT, default 150
seconds) so their panic messages reach the log.
"""
import argparse, json, os, re, shutil, signal, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "target", "verify")
HEADLESS = ["sim_core", "sim_cli", "sim_doctor", "preview_story"]
GRAPHICS = ["sim_preview", "sim_inspector"]
CORES = os.cpu_count() or 4
# Machine-wide concurrency limits shared by every worktree: compiling and running test suites are
# separate resources. Override with ISLE_SLOTS_BUILD / ISLE_SLOTS_TEST / ISLE_SLOTS_FULL.
SLOTS = {k: int(os.environ.get(f"ISLE_SLOTS_{k.upper()}", d)) for k, d in (("build", 2), ("test", 1), ("full", 1))}
LOCKDIR = os.path.join(tempfile.gettempdir(), "isleoftango-locks")


# ---------------------------------------------------------------- machine-wide semaphore
class Slot:
    """One of N lock files in the temp dir; the OS drops it if the holder dies."""

    def __init__(self, name):
        self.name, self.fd = name, None

    def __enter__(self):
        os.makedirs(LOCKDIR, exist_ok=True)
        waited, announced = time.monotonic(), False
        limit = float(os.environ.get("ISLE_SLOT_TIMEOUT", "600"))
        if SLOTS[self.name] < 1:
            raise TimeoutError(f"{self.name} has no configured slots")
        while True:
            for i in range(SLOTS[self.name]):
                fd = os.open(os.path.join(LOCKDIR, f"{self.name}-{i}.lock"), os.O_RDWR | os.O_CREAT)
                try:
                    _lock(fd)
                    self.fd = fd
                    if announced:
                        say(f"[{self.name}] slot acquired after {time.monotonic() - waited:.0f}s")
                    return self
                except OSError:
                    os.close(fd)
            if not announced:
                say(f"[{self.name}] all {SLOTS[self.name]} machine-wide slots busy; queued")
                announced = True
            if time.monotonic() - waited >= limit:
                raise TimeoutError(f"no {self.name} slot opened within {limit:g}s; identify its holder instead of retrying")
            time.sleep(min(0.5, max(0., limit - (time.monotonic() - waited))))

    def __exit__(self, *a):
        _unlock(self.fd)
        os.close(self.fd)


if os.name == "nt":
    import msvcrt

    def _lock(fd):
        os.lseek(fd, 0, 0)
        msvcrt.locking(fd, msvcrt.LK_NBLCK, 1)

    def _unlock(fd):
        os.lseek(fd, 0, 0)
        msvcrt.locking(fd, msvcrt.LK_UNLCK, 1)
else:
    import fcntl

    def _lock(fd):
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)

    def _unlock(fd):
        fcntl.flock(fd, fcntl.LOCK_UN)


class Gate:
    """No-op stand-in for Slot."""

    def __enter__(self):
        return self

    def __exit__(self, *a):
        pass


def say(*a):
    print(*a, flush=True)


# ---------------------------------------------------------------- cargo plumbing
def pkgs(graphics):
    return [x for p in HEADLESS + (GRAPHICS if graphics else []) for x in ("-p", p)]


def build_jobs():
    return os.environ.get("ISLE_BUILD_JOBS") or str(max(4, CORES // SLOTS["build"]))


def run(cmd, **kw):
    kw.setdefault("cwd", ROOT)
    return subprocess.run(cmd, **kw)


def compile_tests(graphics, release=False, crates=None):
    """Compile only the requested packages when a focused unit check chose them."""
    packages = pkgs(graphics) if crates is None else [x for p in dict.fromkeys(crates) for x in ("-p", p)]
    cmd = ["cargo", "test", "--no-run", "--message-format=json-render-diagnostics", "-j", build_jobs()] + packages
    if release:
        cmd.append("--release")
    t = time.monotonic()
    limit = float(os.environ.get("ISLE_TEST_BUILD_TIMEOUT", "900"))
    group = (dict(creationflags=subprocess.CREATE_NEW_PROCESS_GROUP) if os.name == "nt"
             else dict(start_new_session=True))
    with Slot("build"), ThreadPoolExecutor(max_workers=1) as pool:
        say(f"[build] {' '.join(cmd)}")
        start = time.monotonic()
        p = subprocess.Popen(cmd, cwd=ROOT, stdout=subprocess.PIPE, text=True, **group)
        watchdog = pool.submit(wait_test, p, start, limit)
        exes = []
        with p.stdout:
            for line in p.stdout:
                try:
                    m = json.loads(line)
                except ValueError:
                    continue
                if m.get("reason") == "compiler-artifact" and m.get("profile", {}).get("test") and m.get("executable"):
                    kinds = m["target"]["kind"]
                    kind = "integration" if "test" in kinds else "unit"
                    pkg = os.path.basename(os.path.dirname(m["manifest_path"]))
                    exes.append((pkg, kind, m["executable"], os.path.dirname(m["manifest_path"]), m["target"]["name"]))
        rc, _ = watchdog.result()
        if rc is None:
            raise TimeoutError(f"test compilation exceeded {limit:g}s; check Cargo/lock activity before retrying")
        if rc != 0:
            raise RuntimeError("test compilation failed; see Cargo diagnostics")
    say(f"[build] ok in {time.monotonic() - t:.1f}s, {len(exes)} test executables")
    return exes


def wait_test(p, start, timeout):
    try:
        rc = p.wait(timeout=max(0, start + timeout - time.monotonic()))
        return rc, time.monotonic() - start
    except subprocess.TimeoutExpired:
        if os.name == "nt":
            # p.kill alone leaves children running. Walk the tree while the parent exists.
            try:
                run(["taskkill", "/T", "/F", "/PID", str(p.pid)], timeout=5,
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            except (OSError, subprocess.TimeoutExpired):
                pass
            p.kill()
        else:
            try:
                os.killpg(p.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        try:
            p.wait(timeout=5)
        except subprocess.TimeoutExpired:
            say(f"Could not confirm exit of test process {p.pid}")
        return None, time.monotonic() - start


RESULT_LINE = re.compile(
    r"^test (.+?) \.\.\. (?:ok|FAILED(?: \(time limit exceeded\))?|ignored)"
    r"(?: <(\d+(?:\.\d+)?)s>)?", re.MULTILINE)


def show_unfinished(args, cwd, env, text):
    try:
        listing = run(args + ["--list"], cwd=cwd, env=env, capture_output=True,
                      text=True, errors="replace", timeout=5, check=True)
    except (OSError, subprocess.SubprocessError) as error:
        say(f"      Could not list unfinished tests: {error}")
        return
    finished = {name for name, _ in RESULT_LINE.findall(text)}
    pending = [line[:-6] for line in listing.stdout.splitlines()
               if line.endswith(": test") and line[:-6] not in finished]
    say("      Unfinished tests:", ", ".join(pending) or "none listed")
    return pending


FAILED_LINE = re.compile(r"^test (.+?) \.\.\. FAILED\b", re.MULTILINE)


def show_failed_alone(exe, cwd, env, tests, ignored=False):
    """Run tests that already failed inside an executable that later timed out, each on its own.

    libtest prints panic messages only when the whole executable finishes, so a timeout loses
    the reason a finished test failed. Each rerun is the same test, judged the same way, bounded
    by ISLE_FAILED_RERUN_TIMEOUT (default 150 s) for the whole group."""
    limit = float(os.environ.get("ISLE_FAILED_RERUN_TIMEOUT", "150"))
    group = (dict(creationflags=subprocess.CREATE_NEW_PROCESS_GROUP) if os.name == "nt"
             else dict(start_new_session=True))
    start, runs = time.monotonic(), []
    for test in dict.fromkeys(tests):
        out = tempfile.TemporaryFile()
        p = subprocess.Popen([exe, test, "--exact"] + (["--ignored"] if ignored else []), cwd=cwd,
                             env=env, stdout=out, stderr=subprocess.STDOUT, **group)
        runs.append((test, p, out))
    for test, p, out in runs:
        rc, _ = wait_test(p, start, limit)
        out.seek(0)
        lines = out.read().decode("utf-8", errors="replace").splitlines()
        out.close()
        if rc is None:
            say(f"      {test} alone: no result within {limit:g}s")
            continue
        at = next((i for i, l in enumerate(lines) if l.strip() == "failures:"), None)
        if rc == 0 or at is None:
            say(f"      {test} alone: {'passed' if rc == 0 else f'exit {rc}'}")
            excerpt = [] if rc == 0 else lines[-20:]
        else:
            say(f"      {test} alone: failed")
            excerpt = lines[at:at + 60]
        if excerpt:
            say("\n".join("        " + l for l in excerpt))


def rerun_command(pkg, kind, test, ignored=False):
    """The command that runs one test again on its own, as docs/BUILD.md describes."""
    if ignored:
        target = ["--test", kind[1]] if kind[0] == "integration" else ["--lib"] if kind[1] == pkg else ["--bin", kind[1]]
        return " ".join(["cargo", "test", "-p", pkg] + target + [test, "--", "--ignored", "--exact"])
    if kind[0] == "integration":
        return f"python scripts/verify.py integration {test}"
    return f"python scripts/verify.py unit -p {pkg} {test}"


def say_reruns(pkg, kind, tests, ignored=False):
    for test in dict.fromkeys(tests):
        say("      rerun:", rerun_command(pkg, kind, test, ignored))


# The tier `main` is running and the fields of its status file, so run_tests can publish progress
# into status-<tier>.json without new parameters. None outside `main` (no progress is written).
CURRENT_TIER = None
CURRENT_STATUS = {}


def publish_progress(label, done, total, live, pending, t0):
    """Rewrite the current tier's status file with a `progress` object. Never fails the run."""
    if CURRENT_TIER is None:
        return
    progress = dict(phase=label, done=done, total=total,
                    passed=sum(s[3] for s in live.values()), failed=sum(s[4] for s in live.values()),
                    elapsed=round(time.monotonic() - t0, 1),
                    running=[f"{item[0]}/{item[1]}" for item in pending])
    try:
        write_status(CURRENT_TIER, state="running", **CURRENT_STATUS, progress=progress)
    except OSError as error:
        say(f"[{label}] could not update status file: {error}")


def test_time_flags(kind, ignored, environ):
    flags = ["-Z", "unstable-options", "--report-time"]
    if not ignored and environ.get(f"ISLE_TEST_BUDGET_{kind.upper()}"):
        flags.append("--ensure-time")
    return flags


def run_tests(exes, filt=None, ignored=False, label="tests", default_timeout=180):
    """Run test executables concurrently under one test slot. Returns (ok, rows).

    A name-filtered run is a few seconds, so it skips the queue instead of waiting behind a
    35-second smoke run from another worktree."""
    os.makedirs(OUT, exist_ok=True)
    threads = os.environ.get("ISLE_TEST_THREADS") or str(max(2, CORES // SLOTS["test"]))
    timeout = float(os.environ.get("ISLE_TEST_TIMEOUT", 900 if ignored else default_timeout))
    group = (dict(creationflags=subprocess.CREATE_NEW_PROCESS_GROUP) if os.name == "nt"
             else dict(start_new_session=True))
    timings, timeouts, kinds = [], {}, {}
    t0 = time.monotonic()
    with (Gate() if filt else Slot("test")), ThreadPoolExecutor(max_workers=max(1, len(exes))) as pool:
        procs = []
        for pkg, kind, exe, cwd, name in exes:
            args = [exe] + ([filt] if filt else []) + (["--ignored"] if ignored else [])
            flags = test_time_flags(kind, ignored, os.environ)
            log = os.path.join(OUT, f"{pkg}-{name}-{os.path.basename(os.path.dirname(os.path.dirname(exe)))[:8]}.log")
            env = dict(os.environ, RUST_TEST_THREADS=threads, CARGO_MANIFEST_DIR=cwd,
                       RUSTC_BOOTSTRAP="1",
                       RUST_TEST_TIME_UNIT=os.environ.get("ISLE_TEST_BUDGET_UNIT", "10000,30000"),
                       RUST_TEST_TIME_INTEGRATION=os.environ.get("ISLE_TEST_BUDGET_INTEGRATION", "30000,60000"))
            with open(log, "w", encoding="utf-8", errors="replace") as f:
                start = time.monotonic()
                p = subprocess.Popen(args + flags, cwd=cwd, env=env, stdout=f,
                                     stderr=subprocess.STDOUT, **group)
            kinds[log] = (kind, name)
            procs.append((pkg, name, log, args, cwd, env, p, pool.submit(wait_test, p, start, timeout)))
        rows, ok = [], True
        heartbeat = float(os.environ.get("ISLE_PROGRESS_SECS") or 10)
        last_say = time.monotonic()

        def out(line):
            nonlocal last_say
            say(line)
            last_say = time.monotonic()

        live = {}  # log -> [offset, partial line, planned, passed, failed, ignored, warned]
        for pkg, name, log, args, cwd, env, p, future in procs:
            live[log] = [0, "", None, 0, 0, 0, set()]

        def read_new(pkg, name, log):
            st = live[log]
            try:
                with open(log, "rb") as f:
                    f.seek(st[0])
                    data = f.read()
            except OSError:
                return
            st[0] += len(data)
            buf = st[1] + data.decode("utf-8", errors="replace")
            *lines, st[1] = buf.split("\n")
            for line in lines:
                line = line.rstrip("\r")
                m = re.match(r"running (\d+) tests?\b", line)
                if m:
                    st[2] = (st[2] or 0) + int(m.group(1))
                    continue
                m = re.match(r"test (.+?) \.\.\. (ok|FAILED|ignored)", line)
                if m:
                    if m.group(2) == "ok":
                        st[3] += 1
                    elif m.group(2) == "ignored":
                        st[5] += 1
                    else:
                        st[4] += 1
                        out(f"[{label}] FAILED {pkg}/{name} {m.group(1)}")
                    continue
                m = re.match(r"test (.+?) has been running for over 60 seconds", line)
                if m and line not in st[6]:
                    st[6].add(line)
                    out(f"[{label}] {pkg}/{name} {line}")

        def report_failure(pkg, log, text, rc):
            lines = text.splitlines()
            if rc is None:
                unfinished = show_unfinished(*timeouts[log]) or []
                say_reruns(pkg, kinds[log], FAILED_LINE.findall(text) + unfinished, ignored)
                say("\n".join("      " + line for line in lines[-40:]))
                args, cwd, env, _ = timeouts[log]
                if FAILED_LINE.findall(text):
                    show_failed_alone(args[0], cwd, env, FAILED_LINE.findall(text), ignored)
            else:
                start = next((i for i, l in enumerate(lines) if l.strip() == "failures:"), max(0, len(lines) - 40))
                say("\n".join("      " + l for l in lines[start:start + 60]))
                # Long panic output can push libtest's list of failed names past the excerpt.
                for i in range(start + 60, len(lines)):
                    if lines[i].strip() == "failures:":
                        say("\n".join("      " + l for l in lines[i:]))
                        break
                say_reruns(pkg, kinds[log], FAILED_LINE.findall(text), ignored)
            out(f"      full log: {log}")

        pending = list(procs)
        while pending:
            for item in list(pending):
                pkg, name, log, args, cwd, env, p, future = item
                read_new(pkg, name, log)
                if p.poll() is None and not future.done():
                    continue
                pending.remove(item)
                rc, elapsed = future.result()
                read_new(pkg, name, log)
                with open(log, encoding="utf-8", errors="replace") as f:
                    text = f.read()
                timings.extend((float(seconds), pkg, name, test)
                               for test, seconds in RESULT_LINE.findall(text) if seconds)
                res = re.findall(r"test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored", text)
                passed = sum(int(r[1]) for r in res)
                failed = sum(int(r[2]) for r in res)
                if rc is None:
                    failed = max(1, failed)
                    timeouts[log] = (args, cwd, env, text)
                if rc != 0 or failed:
                    ok = False
                rows.append((pkg, name, passed, failed, elapsed, rc, log))
                mark = "TIME" if rc is None else "FAIL" if rc or failed else "ok"
                out(f"[{label}] {len(rows)}/{len(procs)} {mark} {pkg}/{name} "
                    f"{passed} passed {failed} failed {elapsed:.1f}s")
                publish_progress(label, len(rows), len(procs), live, pending, t0)
                if mark != "ok":
                    report_failure(pkg, log, text, rc)
            if pending:
                time.sleep(0.5)
                now = time.monotonic()
                if now - last_say >= heartbeat:
                    done = list(live.values())
                    running = " ".join(
                        f"{pkg}/{name} {live[log][3] + live[log][4] + live[log][5]}/"
                        f"{live[log][2] if live[log][2] is not None else '?'}"
                        for pkg, name, log, *_ in pending)
                    out(f"[{label}] {now - t0:.0f}s elapsed, {sum(s[3] for s in done)} passed, "
                        f"{sum(s[4] for s in done)} failed so far; running: {running}")
                    publish_progress(label, len(rows), len(procs), live, pending, t0)
    say(f"[{label}] {sum(r[2] for r in rows)} passed, {sum(r[3] for r in rows)} failed, wall {time.monotonic() - t0:.1f}s")
    for pkg, name, passed, failed, secs, rc, log in sorted(rows, key=lambda r: -r[4]):
        mark = "TIME" if rc is None else "FAIL" if rc or failed else "ok  "
        say(f"  {mark} {pkg}/{name:<24} {passed:4d} passed {failed} failed {secs:6.1f}s")
    if timings:
        say(f"[{label}] slowest tests")
        for seconds, pkg, name, test in sorted(timings, reverse=True)[:5]:
            say(f"  {seconds:8.3f}s {pkg}/{name} {test}")
    return ok, rows


def changed_crates():
    out = run(["git", "status", "--porcelain", "-uall"], capture_output=True, text=True).stdout
    base = run(["git", "merge-base", "HEAD", "main"], capture_output=True, text=True).stdout.strip()
    if base:
        out += "\n".join(f"?? {f}" for f in run(["git", "diff", "--name-only", base], capture_output=True, text=True).stdout.split())
    files = [l[3:].strip().strip('"') for l in out.splitlines() if len(l) > 3]
    crates = {m.group(1) for f in files if (m := re.match(r"crates/([^/]+)/", f))}
    if any(f.startswith(("content/", "Cargo.", ".cargo/")) for f in files):
        crates |= {"sim_core"}
    return sorted(crates)


# ---------------------------------------------------------------- tiers
def tier_check(a):
    fmt = run(["cargo", "fmt", "--all", "--", "--check"], capture_output=True, text=True)
    if fmt.returncode:
        say("[check] cargo fmt --all -- --check FAILED; run `cargo fmt --all`\n" + fmt.stdout[-2000:])
    cmd = ["cargo", "check", "--all-targets", "-j", build_jobs()] + pkgs(a.graphics)
    with Slot("build"):
        say("[check]", " ".join(cmd))
        return run(cmd).returncode == 0 and fmt.returncode == 0


def tier_unit(a):
    crates = a.p or [c for c in changed_crates() if c in HEADLESS + GRAPHICS]
    if not crates:
        say("[unit] no changed crate found; use -p CRATE or `smoke`")
        return True
    say(f"[unit] crates: {', '.join(crates)}")
    exes = [e for e in compile_tests(any(c in GRAPHICS for c in crates), crates=crates) if e[0] in crates and e[1] == "unit"]
    return run_tests(exes, a.filter, label="unit")[0]


def tier_smoke(a):
    exes = [e for e in compile_tests(False) if e[1] == "unit"]
    return run_tests(exes, a.filter, label="smoke")[0]


def timed_check(tier, cmd, variable, default):
    timeout = float(os.environ.get(variable, default))
    try:
        return run(cmd, timeout=timeout).returncode == 0
    except subprocess.TimeoutExpired:
        say(f"[{tier}] timed out after {timeout:g} s")
        return False


def tier_integration(a):
    exes = compile_tests(True)
    ok = run_tests(exes, a.filter, label="integration", default_timeout=360)[0]
    with Slot("test"):
        d = timed_check("integration", ["cargo", "test", "--doc"] + pkgs(False),
                        "ISLE_DOCTEST_TIMEOUT", 300)
    return ok and d


def tier_full(a):
    with Slot("full"):
        ok = tier_integration(a)
        exes = [e for e in compile_tests(True)]
        ok &= run_tests(exes, ignored=True, label="ignored tests")[0]
        with Slot("build"):
            say("[full] release build of sim_cli")
            ok &= run(["cargo", "build", "--release", "--locked", "-p", "sim_cli", "-j", build_jobs()]).returncode == 0
        shell = shutil.which("pwsh") or shutil.which("powershell")
        if ok and shell:
            with Slot("test"):
                say("[full] replay determinism check")
                ok &= timed_check("full", [shell, "-NoProfile", "-File", "scripts/check-replay.ps1"],
                                  "ISLE_REPLAY_TIMEOUT", 1200)
        return ok


TIERS = {"check": tier_check, "unit": tier_unit, "smoke": tier_smoke, "integration": tier_integration, "full": tier_full}


def format_age(seconds):
    for scale, unit in ((86400, "d"), (3600, "h"), (60, "min")):
        if seconds >= scale:
            return f"{int(seconds // scale)} {unit} ago"
    return f"{max(0, int(seconds))} s ago"


def status():
    head = run(["git", "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    changes = run(["git", "--no-optional-locks", "status", "--porcelain", "-uno"], capture_output=True)
    now = time.time()
    for t in TIERS:
        p = os.path.join(OUT, f"status-{t}.json")
        if os.path.exists(p):
            with open(p) as f:
                s = json.load(f)
                # Progress updates replace the file, so keep the running tier's start time.
                age = format_age(now - s.get("started", os.fstat(f.fileno()).st_mtime))
            commit = s.get("commit") or "?"
            if not head or commit == "?":
                marker = "?"
            elif not head.startswith(commit):
                marker = "stale"
            elif changes.returncode:
                marker = "?"
            else:
                marker = "dirty" if changes.stdout else "clean"
            say(f"{t:<12} {s['state']:<8} {s.get('seconds', 0):6.0f}s  {age:>12}  "
                f"commit {commit}  {marker:<5}  log {s.get('log', '-')}")
            g = s.get("progress")
            if s["state"] == "running" and isinstance(g, dict):
                running = ", ".join(g.get("running") or []) or "none"
                say(f"{'':<12} {g.get('phase', '?')} {g.get('done', '?')}/{g.get('total', '?')} binaries, "
                    f"{g.get('passed', 0)} passed {g.get('failed', 0)} failed, {g.get('elapsed', 0):.0f}s; "
                    f"running {running}")


def write_status(tier, **kw):
    """Write status-<tier>.json atomically: a temporary file in the same directory, then os.replace."""
    os.makedirs(OUT, exist_ok=True)
    fd, tmp = tempfile.mkstemp(prefix=f".status-{tier}-", suffix=".tmp", dir=OUT)
    try:
        with os.fdopen(fd, "w") as f:
            json.dump(kw, f)
        os.replace(tmp, os.path.join(OUT, f"status-{tier}.json"))
    except BaseException:
        try:
            os.remove(tmp)
        except OSError:
            pass
        raise


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("tier", choices=list(TIERS) + ["status"])
    ap.add_argument("filter", nargs="?", help="libtest name filter (unit, smoke, integration)")
    ap.add_argument("-p", action="append", help="crate for `unit` (default: crates changed in the working tree or branch)")
    ap.add_argument("--graphics", action="store_true", help="include sim_preview and sim_inspector in `check`")
    ap.add_argument("--background", action="store_true", help="detach; poll with `status`")
    ap.add_argument("--_child", action="store_true", help=argparse.SUPPRESS)
    a = ap.parse_intermixed_args()
    if a.tier == "status":
        return status()
    commit = run(["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
    os.makedirs(OUT, exist_ok=True)
    log = os.path.join(OUT, f"{a.tier}.log")
    if a.background and not a._child:
        flags = (subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP) if os.name == "nt" else 0
        argv = [sys.executable, os.path.abspath(__file__), a.tier, "--_child"] + (["--graphics"] if a.graphics else [])
        for crate in a.p or []:
            argv.extend(["-p", crate])
        if a.filter:
            argv.append(a.filter)
        write_status(a.tier, state="queued", commit=commit, log=log)
        with open(log, "w") as f:
            subprocess.Popen(argv, cwd=ROOT, stdout=f, stderr=subprocess.STDOUT, creationflags=flags)
        say(f"{a.tier} running in the background; `python scripts/verify.py status` or read {log}")
        return 0
    t = time.time()
    global CURRENT_TIER, CURRENT_STATUS
    CURRENT_TIER, CURRENT_STATUS = a.tier, dict(commit=commit, log=log, started=t)
    write_status(a.tier, state="running", **CURRENT_STATUS)
    try:
        ok = TIERS[a.tier](a)
    except (TimeoutError, RuntimeError) as exc:
        say(f"[{a.tier}] {exc}")
        ok = False
    secs = time.time() - t
    write_status(a.tier, state="pass" if ok else "FAIL", commit=commit, log=log, seconds=secs)
    say(f"== {a.tier}: {'PASS' if ok else 'FAIL'} in {secs:.1f}s")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
