#!/usr/bin/env python3
"""Feature pipeline runner (standalone): Markdown intake, SQLite state, one bounded worker at a time.

Every command except `demo` needs an explicit target game checkout: `--repo PATH`.

    python pipeline.py --repo PATH intake FILE.md      read features (they start as "proposed")
    python pipeline.py --repo PATH approve ID...       a human approves a proposed feature
    python pipeline.py --repo PATH list | status [ID]  what is waiting, running, parked, ready
    python pipeline.py --repo PATH run-one [ID]        claim one approved feature and run one worker on it
    python pipeline.py --repo PATH recover             park claims whose lease ran out (never retries)
    python pipeline.py --repo PATH retry ID            a human sends a parked feature back for one more attempt
    python pipeline.py --repo PATH review ID           re-check and print the review manifest
    python pipeline.py --repo PATH mark-landed ID      record that a human merged it (this never merges)
    python pipeline.py demo                            fake worker, end to end, in a throwaway fixture repo

Runtime state and worktrees default to `.run/` beside this file (it ignores itself). Guide: PIPELINE.md. Standard library only. Nothing here merges, pushes, installs a
service, adds a Git hook or stays running. Every subprocess uses a fixed argument list; brief text and
model output are never executed.
"""
import argparse, hashlib, json, os, re, shutil, signal, sqlite3, subprocess, sys, tempfile, time, uuid

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_STATE = os.path.join(HERE, ".run")

ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,47}$")
FILTER_RE = re.compile(r"^[A-Za-z0-9_:]{1,100}$")
SHA_RE = re.compile(r"^[0-9a-f]{40}$")
ROLES = ("simulation", "presentation", "content", "verification")
UNIT_CRATES = ("sim_core", "sim_cli", "sim_doctor", "sim_preview", "sim_inspector")
FIELDS = ("title", "role", "depends", "verify")
ACTIVE = ("claimed", "running")
# Files a worker may not change: they decide what counts as passing.
PROTECTED = ("scripts/verify.py", ".git", ".cargo/", "AGENTS.md")
# Anything that could switch the Claude CLI from the subscription login to paid or third-party billing.
PAID_ENV = ("ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL", "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_USE_VERTEX", "CLAUDE_CODE_USE_FOUNDRY", "AWS_BEARER_TOKEN_BEDROCK", "ANTHROPIC_FOUNDRY_API_KEY")
SONNET_MODEL = "claude-sonnet-5-5"
WORKER_TOOLS = "Read,Edit,Write,Glob,Grep"
WORKER_EFFORT = "medium"
# The live Sonnet adapter stays off until a human confirms on this machine that (a) sonnet_argv really
# confines the worker and (b) `claude auth status --json` reports the fields subscription_preflight
# expects. Neither has been verified; tests never start the real CLI.
LIVE_WORKER_ENABLED = False
AUTH_RE = re.compile(r"not logged in|please run /login|/login|invalid api key|authentication[_ ]error|\b401\b|unauthori[sz]ed", re.I)
QUOTA_RE = re.compile(r"usage limit|rate limit|limit reached|quota|\b429\b|too many requests|overloaded", re.I)

NEXT_ACTION = {
    "timeout": "The worker ran out of time. Read {dir}/worker.err and the partial edits in {worktree}. Split the feature or `retry {id}`.",
    "crash": "The worker exited with an error. Read {dir}/worker.err; partial edits are kept in {worktree}. Fix the cause, then `retry {id}`.",
    "quota": "Subscription usage limit reached. Wait for the reset, then `clear-halt {worker}` and `retry {id}`.",
    "auth": "The CLI is not signed in. Run `claude` yourself and sign in with the subscription, then `clear-halt {worker}` and `retry {id}`.",
    "no-change": "The worker finished but changed nothing. Read {dir}/worker.out, sharpen the brief, then `retry {id}`.",
    "missing-evidence": "Evidence is incomplete ({detail}). Draft kept in {worktree}. Read {dir}, fix the gap, then `retry {id}`.",
    "verification-failed": "The focused check failed. Candidate commit kept on its branch; see {dir}/verify.log. `retry {id}` or fix by hand.",
    "verify-timeout": "The focused check timed out. See {dir}/verify.log. `retry {id}` once the check is fast enough.",
    "protected-path": "The worker touched protected files ({detail}). Draft kept in {worktree}. Review it by hand or `reject {id}`.",
    "unexpected-head": "The worker moved HEAD itself. Draft kept in {worktree}. Review by hand or `reject {id}`.",
    "dirty-after-verify": "The check changed the worktree ({detail}). Kept in {worktree}; inspect before any retry.",
    "setup-failed": "Could not create the worktree ({detail}). Nothing was run. Fix the repo state, then `retry {id}`.",
    "stale-claim": "The runner stopped without finishing (lease expired). Anything it did is kept in {worktree}. `retry {id}` after checking nothing is still running.",
}


class PipelineError(Exception):
    pass


def now():
    return time.time()


def stamp(t=None):
    return time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(t or now()))


# ------------------------------------------------------------------ Markdown intake
def parse_verify(text):
    """A typed preset from the short list the repo's verification policy allows; never a command line."""
    parts = text.split()
    if parts == ["check"]:
        return {"kind": "check"}
    if len(parts) == 3 and parts[0] == "unit" and parts[1] in UNIT_CRATES and FILTER_RE.match(parts[2]):
        return {"kind": "unit", "crate": parts[1], "filter": parts[2]}
    raise PipelineError(
        f"Verify '{text}' is not a known preset. Use `check` or `unit <crate> <test-name-filter>` "
        f"(crates: {', '.join(UNIT_CRATES)}). Smoke, integration and full are batched later, not per feature.")


def verify_argv(preset):
    """Fixed argv for a stored preset. Re-validates, so a tampered database cannot smuggle in arguments."""
    p = parse_verify(preset["kind"] if preset["kind"] == "check" else f"unit {preset['crate']} {preset['filter']}")
    base = [sys.executable, "scripts/verify.py"]
    return base + ["check"] if p["kind"] == "check" else base + ["unit", "-p", p["crate"], p["filter"]]


def parse_intake(text):
    """Parse the narrow feature format. Returns a list of specs or raises PipelineError listing every problem."""
    errors, specs, seen = [], [], {}
    cur, section = None, None

    def err(n, msg):
        errors.append(f"line {n}: {msg}")

    for n, raw in enumerate(text.splitlines(), 1):
        line = raw.rstrip()
        if line.startswith("## "):
            fid = line[3:].strip()
            cur, section = None, None
            if not ID_RE.match(fid):
                err(n, f"feature id '{fid}' must be lowercase letters, digits and dashes (max 48)")
                continue
            if fid in seen:
                err(n, f"feature '{fid}' already defined on line {seen[fid]}")
                continue
            seen[fid] = n
            cur = {"id": fid, "line": n, "brief": [], "acceptance": [], "seen": set()}
            specs.append(cur)
            continue
        if cur is None:
            continue  # prose before the first feature
        m = re.match(r"^(Brief|Acceptance):\s*$", line)
        if m:
            section = m.group(1).lower()
            continue
        if section:
            if line.strip():
                cur[section].append((n, line))
            continue
        if not line.strip():
            continue
        m = re.match(r"^([A-Za-z]+):\s*(.*)$", line)
        if not m or m.group(1).lower() not in FIELDS:
            err(n, f"expected one of Title/Role/Depends/Verify/Brief/Acceptance, got '{line.strip()[:60]}'")
            continue
        key = m.group(1).lower()
        if key in cur["seen"]:
            err(n, f"{m.group(1)} given twice")
        cur["seen"].add(key)
        cur[key] = m.group(2).strip()

    out = []
    for c in specs:
        at = c["line"]
        for key in ("title", "role", "verify"):
            if not c.get(key):
                err(at, f"feature '{c['id']}' is missing {key.title()}")
        if c.get("role") and c["role"] not in ROLES:
            err(at, f"Role '{c['role']}' must be one of {', '.join(ROLES)}")
        preset = None
        if c.get("verify"):
            try:
                preset = parse_verify(c["verify"])
            except PipelineError as e:
                err(at, str(e))
        deps = [d.strip() for d in c.get("depends", "").split(",") if d.strip() and d.strip().lower() != "none"]
        for d in deps:
            if not ID_RE.match(d):
                err(at, f"dependency '{d}' is not a valid id")
        brief = " ".join(l.strip() for _, l in c["brief"]).strip()
        if not brief:
            err(at, f"feature '{c['id']}' needs a Brief:")
        acceptance = []
        for n, l in c["acceptance"]:
            if l.lstrip().startswith("- "):
                acceptance.append(l.lstrip()[2:].strip())
            elif acceptance:
                acceptance[-1] += " " + l.strip()
            else:
                err(n, "Acceptance items must start with '- '")
        if not acceptance:
            err(at, f"feature '{c['id']}' needs at least one '- ' item under Acceptance:")
        out.append({"id": c["id"], "title": c.get("title", ""), "role": c.get("role", ""), "depends": deps,
                    "verify": preset, "brief": brief, "acceptance": acceptance})
    if errors:
        raise PipelineError("intake rejected, nothing was imported:\n  " + "\n  ".join(errors))
    if not out:
        raise PipelineError("intake rejected: no '## feature-id' sections found")
    return out


def spec_hash(spec):
    keys = ("id", "title", "role", "depends", "verify", "brief", "acceptance")
    return hashlib.sha256(json.dumps({k: spec[k] for k in keys}, sort_keys=True).encode()).hexdigest()


# ------------------------------------------------------------------ SQLite state
SCHEMA = """
CREATE TABLE IF NOT EXISTS jobs(
  id TEXT PRIMARY KEY, title TEXT, role TEXT, depends TEXT, verify TEXT, brief TEXT, acceptance TEXT,
  spec_hash TEXT, status TEXT, attempts INTEGER DEFAULT 0, max_attempts INTEGER DEFAULT 2,
  claim_token TEXT, claim_owner TEXT, lease_expires REAL, park_reason TEXT, next_action TEXT, updated REAL);
CREATE TABLE IF NOT EXISTS attempts(
  id INTEGER PRIMARY KEY, job_id TEXT, n INTEGER, token TEXT, owner TEXT, worker TEXT, started REAL,
  finished REAL, outcome TEXT, detail TEXT, branch TEXT, worktree TEXT, base_ref TEXT, base_sha TEXT,
  candidate_sha TEXT, dir TEXT, manifest TEXT);
CREATE TABLE IF NOT EXISTS verifications(
  candidate_sha TEXT, argv TEXT, exit_code INTEGER, log_path TEXT, log_sha256 TEXT, finished REAL,
  PRIMARY KEY(candidate_sha, argv));
CREATE TABLE IF NOT EXISTS events(id INTEGER PRIMARY KEY, ts REAL, job_id TEXT, message TEXT);
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT);
"""


def connect(state):
    os.makedirs(state, exist_ok=True)
    conn = sqlite3.connect(os.path.join(state, "pipeline.sqlite"), timeout=30, isolation_level=None)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA busy_timeout=30000")
    conn.executescript(SCHEMA)
    return conn


def event(conn, job_id, message):
    conn.execute("INSERT INTO events(ts, job_id, message) VALUES(?,?,?)", (now(), job_id, message))


class Tx:
    """BEGIN IMMEDIATE takes the write lock up front, so two runners cannot both read 'approved'."""

    def __init__(self, conn):
        self.conn = conn

    def __enter__(self):
        self.conn.execute("BEGIN IMMEDIATE")
        return self.conn

    def __exit__(self, et, ev, tb):
        self.conn.execute("ROLLBACK" if et else "COMMIT")


def job_blockers(conn, row):
    """Reasons an approved/proposed job cannot start yet."""
    out = []
    if row["status"] == "proposed":
        out.append("not approved")
    for d in json.loads(row["depends"]):
        dep = conn.execute("SELECT status FROM jobs WHERE id=?", (d,)).fetchone()
        if dep is None:
            out.append(f"depends on unknown '{d}'")
        elif dep["status"] != "landed":
            out.append(f"waiting for '{d}' ({dep['status']}, must be landed)")
    if row["attempts"] >= row["max_attempts"]:
        out.append(f"used all {row['max_attempts']} attempts")
    return out


def intake(conn, specs):
    """Insert new features as proposed. Changed text resets approval; work in flight is never rewritten."""
    known = {r["id"]: json.loads(r["depends"]) for r in conn.execute("SELECT id, depends FROM jobs")}
    graph = dict(known)
    graph.update({s["id"]: s["depends"] for s in specs})
    for s in specs:
        for d in s["depends"]:
            if d not in graph:
                raise PipelineError(f"'{s['id']}' depends on '{d}', which is neither in this file nor already imported")

    def cyclic(node, trail):
        if node in trail:
            return True
        return any(cyclic(d, trail + [node]) for d in graph.get(node, []))
    for s in specs:
        if cyclic(s["id"], []):
            raise PipelineError(f"dependency cycle through '{s['id']}'")
    added = changed = same = 0
    refused = []
    with Tx(conn):
        for s in specs:
            h = spec_hash(s)
            row = conn.execute("SELECT status, spec_hash FROM jobs WHERE id=?", (s["id"],)).fetchone()
            cols = (s["title"], s["role"], json.dumps(s["depends"]), json.dumps(s["verify"]), s["brief"],
                    json.dumps(s["acceptance"]), h)
            if row is None:
                conn.execute("INSERT INTO jobs(id,title,role,depends,verify,brief,acceptance,spec_hash,status,updated)"
                             " VALUES(?,?,?,?,?,?,?,?,'proposed',?)", (s["id"],) + cols + (now(),))
                event(conn, s["id"], "imported as proposed")
                added += 1
            elif row["spec_hash"] == h:
                same += 1
            elif row["status"] in ("proposed", "approved"):
                conn.execute("UPDATE jobs SET title=?,role=?,depends=?,verify=?,brief=?,acceptance=?,spec_hash=?,"
                             "status='proposed',updated=? WHERE id=?", cols + (now(), s["id"]))
                event(conn, s["id"], "text changed; approval reset to proposed")
                changed += 1
            else:
                refused.append(f"{s['id']} is {row['status']}; its text differs from the file. Use a new id for new work.")
    return added, changed, same, refused


# ------------------------------------------------------------------ claims and recovery
class ClaimError(PipelineError):
    pass


def claim(conn, job_id, owner, lease_s, worker, max_active=1):
    """Atomically move one approved job to 'claimed'. Raises ClaimError when it cannot."""
    with Tx(conn):
        busy = conn.execute("SELECT COUNT(*) FROM jobs WHERE status IN ('claimed','running')").fetchone()[0]
        if busy >= max_active:
            raise ClaimError(f"{busy} job(s) already active (limit {max_active}); finish or `recover` first")
        if job_id:
            row = conn.execute("SELECT * FROM jobs WHERE id=?", (job_id,)).fetchone()
            if row is None:
                raise ClaimError(f"no such feature '{job_id}'")
            if row["status"] != "approved":
                raise ClaimError(f"'{job_id}' is {row['status']}, not approved")
            why = job_blockers(conn, row)
            if why:
                raise ClaimError(f"'{job_id}' cannot start: " + "; ".join(why))
        else:
            row = next((r for r in conn.execute("SELECT * FROM jobs WHERE status='approved' ORDER BY rowid")
                        if not job_blockers(conn, r)), None)
            if row is None:
                raise ClaimError("nothing is approved and unblocked")
        n, token = row["attempts"] + 1, uuid.uuid4().hex
        cur = conn.execute("UPDATE jobs SET status='claimed', attempts=?, claim_token=?, claim_owner=?, "
                           "lease_expires=?, updated=? WHERE id=? AND status='approved'",
                           (n, token, owner, now() + lease_s, now(), row["id"]))
        if cur.rowcount != 1:
            raise ClaimError("lost the race for this job")
        conn.execute("INSERT INTO attempts(job_id,n,token,owner,worker,started) VALUES(?,?,?,?,?,?)",
                     (row["id"], n, token, owner, worker, now()))
        event(conn, row["id"], f"claimed by {owner} (attempt {n})")
    return {"id": row["id"], "n": n, "token": token}


def settle(conn, c, status, outcome, detail="", reason=None, action=None, **cols):
    """Finish an attempt, but only if this runner still holds the claim (recover may have taken it)."""
    with Tx(conn):
        cur = conn.execute("UPDATE jobs SET status=?, park_reason=?, next_action=?, claim_token=NULL, lease_expires=NULL,"
                           " updated=? WHERE id=? AND claim_token=? AND status IN ('claimed','running')",
                           (status, reason, action, now(), c["id"], c["token"]))
        if cur.rowcount != 1:
            event(conn, c["id"], f"runner finished ({outcome}) after losing its claim; result not applied")
            return False
        sets = ["finished=?", "outcome=?", "detail=?"] + [f"{k}=?" for k in cols]
        conn.execute(f"UPDATE attempts SET {', '.join(sets)} WHERE token=?",
                     [now(), outcome, detail] + list(cols.values()) + [c["token"]])
        event(conn, c["id"], f"{status}: {outcome}" + (f" ({detail})" if detail else ""))
    return True


def attempt_row(conn, c):
    return conn.execute("SELECT * FROM attempts WHERE token=?", (c["token"],)).fetchone()


def park(conn, c, reason, detail="", worker="fake"):
    a = attempt_row(conn, c)
    action = NEXT_ACTION[reason].format(id=c["id"], dir=a["dir"] or "(none)", worktree=a["worktree"] or "(none)",
                                        detail=detail, worker=worker)
    ok = settle(conn, c, "parked", reason, detail, reason, action)
    if ok and reason in ("quota", "auth"):
        conn.execute("INSERT OR REPLACE INTO meta VALUES(?,?)", (f"halt:{worker}", f"{reason} at {stamp()}: {action}"))
    return action


def recover(conn, abandon=()):
    """Park claims whose lease expired (or that a human names). Never retries; never touches worktrees."""
    parked = []
    with Tx(conn):
        rows = conn.execute("SELECT * FROM jobs WHERE status IN ('claimed','running')").fetchall()
        for r in rows:
            if r["lease_expires"] < now() or r["id"] in abandon:
                a = conn.execute("SELECT * FROM attempts WHERE token=?", (r["claim_token"],)).fetchone()
                action = NEXT_ACTION["stale-claim"].format(id=r["id"], worktree=(a and a["worktree"]) or "(none created)")
                conn.execute("UPDATE jobs SET status='parked', park_reason='stale-claim', next_action=?, claim_token=NULL,"
                             " lease_expires=NULL, updated=? WHERE id=?", (action, now(), r["id"]))
                conn.execute("UPDATE attempts SET finished=?, outcome='stale-claim' WHERE token=?", (now(), r["claim_token"]))
                event(conn, r["id"], "stale claim parked by recover")
                parked.append((r["id"], action))
    return parked


# ------------------------------------------------------------------ subprocess helpers
def git(repo, *args, check=True, env=None):
    p = subprocess.run(["git", "-C", repo, *args], capture_output=True, text=True, env=env,
                       stdin=subprocess.DEVNULL)
    if check and p.returncode != 0:
        raise PipelineError(f"git {' '.join(args[:2])} failed: {(p.stderr or p.stdout).strip()[:300]}")
    return p


def clean_env():
    env = {k: v for k, v in os.environ.items() if k not in PAID_ENV}
    env["GIT_TERMINAL_PROMPT"] = "0"
    return env, sorted(k for k in PAID_ENV if k in os.environ)


def kill_tree(proc):
    if os.name == "nt":
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(proc.pid)], capture_output=True)
    else:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
    proc.kill()


def run_bounded(argv, cwd, env, out_path, err_path, timeout, stdin_path=None):
    """Run a fixed argv with output going to files. Returns (exit code or None, timed_out, seconds)."""
    t0 = time.time()
    kw = {"start_new_session": True} if os.name != "nt" else {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP}
    with open(out_path, "wb") as out, open(err_path, "wb") as err:
        stdin = open(stdin_path, "rb") if stdin_path else subprocess.DEVNULL
        try:
            proc = subprocess.Popen(argv, cwd=cwd, env=env, stdin=stdin, stdout=out, stderr=err, **kw)
        except OSError as e:
            err.write(f"could not start worker: {e}\n".encode())
            return None, False, 0.0
        finally:
            if stdin_path:
                stdin.close()
        try:
            rc = proc.wait(timeout=timeout)
            return rc, False, time.time() - t0
        except subprocess.TimeoutExpired:
            kill_tree(proc)
            proc.wait()
            err.write(f"\n[pipeline] killed after {timeout}s\n".encode())
            return None, True, time.time() - t0


def tail(path, n=4000):
    try:
        with open(path, "rb") as f:
            f.seek(0, 2)
            f.seek(max(0, f.tell() - n))
            return f.read().decode("utf-8", "replace")
    except OSError:
        return ""


def read_bytes(path):
    with open(path, "rb") as f:
        return f.read()


def read_text(path):
    return read_bytes(path).decode("utf-8", "replace")


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def classify_failure(rc, out_path, err_path):
    text = tail(err_path) + "\n" + tail(out_path)
    if AUTH_RE.search(text):
        return "auth"
    if QUOTA_RE.search(text):
        return "quota"
    return "crash"


# ------------------------------------------------------------------ workers
def find_native_claude():
    """The installed native CLI, found on PATH. Refuses script shims (npm .cmd/.js) so it is the first-party binary."""
    path = shutil.which("claude")
    if not path:
        raise PipelineError("the `claude` CLI is not on PATH; install the native CLI and sign in with your subscription")
    if os.path.splitext(path)[1].lower() not in (".exe", ""):
        raise PipelineError(f"{path} is a script shim, not the native CLI; refusing to run it")
    return path


def sonnet_argv(claude_path):
    """--tools limits which tools exist at all; --allowedTools only pre-approves them. No MCP servers, no
    user/project/local settings, no bypass, no fallback model, nobody to answer a permission prompt."""
    return [claude_path, "-p", "--model", SONNET_MODEL, "--effort", WORKER_EFFORT,
            "--tools", WORKER_TOOLS, "--allowedTools", WORKER_TOOLS,
            "--strict-mcp-config", "--mcp-config", '{"mcpServers":{}}',
            "--setting-sources", "", "--restricted",
            "--permission-mode", "acceptEdits", "--permission-prompts", "none",
            "--no-session-persistence", "--max-turns", "40", "--output-format", "text"]


def subscription_preflight(claude_path, env):
    """Before any claim: the CLI must be signed in through claude.ai (subscription), first-party.
    The status output can name the account, so it is parsed here and never printed or stored."""
    try:
        p = subprocess.run([claude_path, "auth", "status", "--json"], capture_output=True, text=True,
                           env=env, stdin=subprocess.DEVNULL, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        raise PipelineError("could not run `claude auth status`") from None
    try:
        info = json.loads(p.stdout)
    except ValueError:
        raise PipelineError("`claude auth status --json` gave no JSON; cannot confirm a subscription login") from None
    if p.returncode != 0 or not isinstance(info, dict) or info.get("loggedIn") is not True:
        raise PipelineError("the CLI is not signed in; run `claude` yourself and sign in with the subscription")
    if info.get("authMethod") != "claude.ai" or info.get("apiProvider") != "firstParty":
        raise PipelineError("the CLI is not on a first-party claude.ai subscription login; refusing")


def build_prompt(row):
    acc = "\n".join(f"- {a}" for a in json.loads(row["acceptance"]))
    return (f"You are implementing one feature in this repository checkout. Edit files only inside the current "
            f"directory. Do not run git or any other command; the pipeline commits and checks your work.\n"
            f"Read AGENTS.md first. Do not edit AGENTS.md, scripts/verify.py, .cargo/ or anything under .git.\n\n"
            f"Feature: {row['id']} - {row['title']} (role: {row['role']})\n\nBrief:\n{row['brief']}\n\n"
            f"Acceptance criteria:\n{acc}\n\nWhen finished, reply with a short report: one line per acceptance "
            f"criterion saying how it is met and in which file.\n")


def worker_command(kind, mode):
    """Fixed argv for the chosen worker. `mode` only selects a scripted fake behaviour."""
    if kind == "fake":
        return [sys.executable, "-I", os.path.join(HERE, "pipeline_fixture.py"), "worker", mode]
    return sonnet_argv(find_native_claude())


# ------------------------------------------------------------------ one attempt
def changed_files(worktree):
    git(worktree, "add", "-A")
    p = git(worktree, "diff", "--cached", "--name-only", "-z")
    return [f for f in p.stdout.split("\0") if f]


def evidence_gaps(conn, c, worktree, base_sha, candidate, preset_argv, report_path):
    """Everything a reviewer needs must exist and agree. Returns a list of what is missing."""
    gaps = []
    if not candidate or not SHA_RE.match(candidate):
        return ["no candidate commit"]
    if git(worktree, "rev-parse", "HEAD", check=False).stdout.strip() != candidate:
        gaps.append("worktree HEAD is not the candidate")
    if git(worktree, "status", "--porcelain", check=False).stdout.strip():
        gaps.append("worktree has uncommitted changes")
    if not git(worktree, "diff", "--name-only", base_sha, candidate, check=False).stdout.strip():
        gaps.append("candidate has no diff against base")
    v = conn.execute("SELECT * FROM verifications WHERE candidate_sha=? AND argv=?",
                     (candidate, json.dumps(preset_argv))).fetchone()
    if v is None:
        gaps.append("no verification recorded for this candidate")
    elif v["exit_code"] != 0:
        gaps.append("verification did not pass")
    elif not os.path.isfile(v["log_path"]) or sha256_file(v["log_path"]) != v["log_sha256"]:
        gaps.append("verification log missing or changed")
    if not os.path.isfile(report_path) or not read_text(report_path).strip():
        gaps.append("worker report missing or empty")
    return gaps


def write_manifest(state, conn, row, c, worktree, branch, base_ref, base_sha, candidate, preset_argv, report_path, worker):
    v = conn.execute("SELECT * FROM verifications WHERE candidate_sha=? AND argv=?",
                     (candidate, json.dumps(preset_argv))).fetchone()
    files = git(worktree, "diff", "--name-only", base_sha, candidate).stdout.split()
    manifest = {
        "feature": row["id"], "title": row["title"], "role": row["role"], "attempt": c["n"], "worker": worker,
        "created": stamp(), "spec_sha256": row["spec_hash"],
        "base": {"ref": base_ref, "sha": base_sha},
        "candidate": {"sha": candidate, "branch": branch, "worktree": worktree},
        "changed_files": files,
        "diffstat": git(worktree, "diff", "--stat", base_sha, candidate).stdout.strip(),
        "verification": {"argv": preset_argv, "exit_code": v["exit_code"], "ran_at_sha": v["candidate_sha"],
                         "log": v["log_path"], "log_sha256": v["log_sha256"]},
        "worker_report": {"path": report_path, "sha256": sha256_file(report_path)},
        "acceptance_for_human_review": json.loads(row["acceptance"]),
        "policy": "Focused check only; broader integration is batched later. Nothing has been merged or pushed.",
    }
    os.makedirs(os.path.join(state, "manifests"), exist_ok=True)
    path = os.path.join(state, "manifests", f"{row['id']}-a{c['n']}.json")
    with open(path, "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=2)
    return path


def run_attempt(conn, state, repo, c, args):
    """Worktree, worker, commit, focused check, evidence gate. Every failure parks and keeps the files."""
    row = conn.execute("SELECT * FROM jobs WHERE id=?", (c["id"],)).fetchone()
    worker = args.worker
    adir = os.path.join(state, "attempts", f"{c['id']}-a{c['n']}")
    os.makedirs(adir, exist_ok=True)
    conn.execute("UPDATE attempts SET dir=? WHERE token=?", (adir, c["token"]))
    fail = lambda reason, detail="": (park(conn, c, reason, detail, worker), reason)[1]
    # 1. owned, isolated worktree on its own branch at an exact base commit
    branch = f"pipeline/{c['id']}/a{c['n']}"
    worktree = os.path.join(state, "worktrees", f"{c['id']}-a{c['n']}")
    try:
        if args.base.startswith("-"):
            raise PipelineError("base ref may not start with '-'")
        base_sha = git(repo, "rev-parse", "--verify", f"{args.base}^{{commit}}").stdout.strip()
        if os.path.exists(worktree):
            raise PipelineError(f"{worktree} already exists; refusing to reuse or delete it")
        os.makedirs(os.path.dirname(worktree), exist_ok=True)
        git(repo, "worktree", "add", "-b", branch, worktree, base_sha)
        if not os.path.isfile(os.path.join(worktree, "scripts", "verify.py")):
            raise PipelineError("the target repo has no scripts/verify.py at this base")
    except PipelineError as e:
        return fail("setup-failed", str(e)[:200])
    conn.execute("UPDATE attempts SET branch=?, worktree=?, base_ref=?, base_sha=? WHERE token=?",
                 (branch, worktree, args.base, base_sha, c["token"]))
    conn.execute("UPDATE jobs SET status='running' WHERE id=? AND claim_token=?", (c["id"], c["token"]))
    # 2. one bounded worker
    prompt = os.path.join(adir, "prompt.txt")
    with open(prompt, "w", encoding="utf-8") as f:
        f.write(build_prompt(row))
    env, stripped = clean_env()
    out_p, err_p = os.path.join(adir, "worker.out"), os.path.join(adir, "worker.err")
    try:
        argv = worker_command(worker, args.fake_mode) + ([row["id"]] if worker == "fake" else [])
    except PipelineError as e:
        return fail("setup-failed", str(e)[:200])
    with open(os.path.join(adir, "run.json"), "w") as f:
        json.dump({"argv": argv, "cwd": worktree, "worker_timeout_s": args.worker_timeout,
                   "env_removed": stripped, "base_sha": base_sha}, f, indent=2)
    rc, timed_out, secs = run_bounded(argv, worktree, env, out_p, err_p, args.worker_timeout, prompt)
    with open(os.path.join(adir, "status.txt"), "w") as f:
        f.write(git(worktree, "status", "--porcelain", check=False).stdout)
    if timed_out:
        return fail("timeout", f"{args.worker_timeout}s")
    if rc != 0:
        return fail(classify_failure(rc, out_p, err_p), f"exit {rc}")
    # 3. what the worker left behind
    if git(worktree, "rev-parse", "HEAD").stdout.strip() != base_sha:
        return fail("unexpected-head")
    files = changed_files(worktree)
    if not files:
        return fail("no-change")
    bad = [f for f in files if f.startswith(PROTECTED)]
    if bad:
        return fail("protected-path", ", ".join(bad[:4]))
    report = os.path.join(adir, "report.txt")
    shutil.copyfile(out_p, report)
    if not read_text(report).strip():
        return fail("missing-evidence", "worker gave no report")
    # 4. candidate commit: fixed identity, no hooks, no signing, no repo config changes
    nohooks = os.path.join(adir, "no-hooks")
    os.makedirs(nohooks, exist_ok=True)
    git(worktree, "-c", "user.name=Pipeline", "-c", "user.email=pipeline@localhost", "-c", f"core.hooksPath={nohooks}",
        "-c", "commit.gpgsign=false", "commit", "--no-verify", "-q", "-m", f"pipeline: {c['id']} attempt {c['n']}")
    candidate = git(worktree, "rev-parse", "HEAD").stdout.strip()
    conn.execute("UPDATE attempts SET candidate_sha=? WHERE token=?", (candidate, c["token"]))
    # 5. focused check, reusing an earlier pass for the same commit and argv
    preset_argv = verify_argv(json.loads(row["verify"]))
    key = json.dumps(preset_argv)
    prior = conn.execute("SELECT * FROM verifications WHERE candidate_sha=? AND argv=? AND exit_code=0", (candidate, key)).fetchone()
    if prior is None:
        vlog, verr = os.path.join(adir, "verify.log"), os.path.join(adir, "verify.err")
        vrc, vto, vsecs = run_bounded(preset_argv, worktree, env, vlog, verr, args.verify_timeout)
        with open(vlog, "ab") as f:  # one log for the reviewer: stdout then stderr
            f.write(b"\n--- stderr ---\n" + read_bytes(verr))
        if vto:
            return fail("verify-timeout", f"{args.verify_timeout}s")
        conn.execute("INSERT OR REPLACE INTO verifications VALUES(?,?,?,?,?,?)",
                     (candidate, key, vrc if vrc is not None else -1, vlog, sha256_file(vlog), now()))
        if vrc != 0:
            return fail("verification-failed", f"exit {vrc}")
    left = git(worktree, "status", "--porcelain").stdout.strip()
    if left:
        return fail("dirty-after-verify", left.splitlines()[0][:80])
    # 6. evidence gate, then the manifest, then (and only then) review_ready
    gaps = evidence_gaps(conn, c, worktree, base_sha, candidate, preset_argv, report)
    if gaps:
        return fail("missing-evidence", "; ".join(gaps))
    manifest = write_manifest(state, conn, row, c, worktree, branch, args.base, base_sha, candidate, preset_argv, report, worker)
    if settle(conn, c, "review_ready", "review_ready", "", None, None, candidate_sha=candidate, manifest=manifest):
        return "review_ready"
    return "lost-claim"


# ------------------------------------------------------------------ commands
def say(*a):
    print(*a, flush=True)


def paths(args):
    repo = os.path.abspath(args.repo) if args.repo else None
    state = os.path.abspath(args.state or DEFAULT_STATE)
    return repo, state


def prepare(repo, state):
    """Check the explicit target repo, keep state out of Git, and bind the state to that one repo."""
    top = git(repo, "rev-parse", "--show-toplevel", check=False)
    if top.returncode != 0:
        raise PipelineError(f"--repo {repo} is not a Git checkout")
    if os.path.normcase(os.path.abspath(top.stdout.strip())) != os.path.normcase(repo):
        raise PipelineError(f"--repo must be the checkout root ({top.stdout.strip()})")
    os.makedirs(state, exist_ok=True)
    ignore = os.path.join(state, ".gitignore")
    if not os.path.exists(ignore):
        with open(ignore, "w") as f:
            f.write("*\n")
    conn = connect(state)
    try:
        with Tx(conn):
            row = conn.execute("SELECT value FROM meta WHERE key='repo'").fetchone()
            if row is None:
                conn.execute("INSERT INTO meta VALUES('repo', ?)", (repo,))
            elif os.path.normcase(row["value"]) != os.path.normcase(repo):
                raise PipelineError(f"state {state} belongs to {row['value']}; pass --state DIR for another repo")
    except PipelineError:
        conn.close()
        raise
    return conn


def cmd_intake(args, conn, repo, state):
    specs = parse_intake(read_text(args.file))
    added, changed, same, refused = intake(conn, specs)
    say(f"{added} added (proposed), {changed} changed (approval reset), {same} unchanged")
    for r in refused:
        say("refused: " + r)
    say("Nothing runs until a human approves it: pipeline.py --repo PATH approve ID")
    return 1 if refused else 0


def cmd_approve(args, conn, repo, state):
    code = 0
    for fid in args.ids:
        with Tx(conn):
            cur = conn.execute("UPDATE jobs SET status='approved', updated=? WHERE id=? AND status='proposed'", (now(), fid))
            if cur.rowcount:
                event(conn, fid, "approved by a human")
        say(f"{fid}: approved" if cur.rowcount else f"{fid}: not approved (unknown, or not in 'proposed')")
        code |= 0 if cur.rowcount else 1
    return code


def describe(conn, r):
    s = r["status"]
    if s in ("proposed", "approved"):
        why = [w for w in job_blockers(conn, r) if w != "not approved"]
        if why:
            s += " (blocked: " + "; ".join(why) + ")"
    return s


def cmd_list(args, conn, repo, state):
    rows = conn.execute("SELECT * FROM jobs ORDER BY rowid").fetchall()
    for r in rows:
        if args.status and r["status"] != args.status:
            continue
        say(f"{r['id']:<28} {r['role']:<12} {describe(conn, r)}")
    if not rows:
        say("no features yet; run `intake FILE.md`")
    return 0


def cmd_status(args, conn, repo, state):
    if args.id:
        r = conn.execute("SELECT * FROM jobs WHERE id=?", (args.id,)).fetchone()
        if r is None:
            say(f"no such feature '{args.id}'")
            return 1
        say(f"{r['id']}: {describe(conn, r)}\n  {r['title']}\n  attempts used: {r['attempts']}/{r['max_attempts']}")
        if r["park_reason"]:
            say(f"  parked because: {r['park_reason']}\n  what to do: {r['next_action']}")
        for a in conn.execute("SELECT * FROM attempts WHERE job_id=? ORDER BY n", (r["id"],)):
            say(f"  attempt {a['n']}: {a['outcome'] or 'in progress'} worker={a['worker']} base={a['base_sha']} "
                f"candidate={a['candidate_sha']}\n    worktree={a['worktree']}\n    logs={a['dir']}\n    manifest={a['manifest']}")
        for e in conn.execute("SELECT * FROM events WHERE job_id=? ORDER BY id DESC LIMIT 8", (r["id"],)):
            say(f"  {stamp(e['ts'])}  {e['message']}")
        return 0
    counts = {}
    for r in conn.execute("SELECT status, COUNT(*) n FROM jobs GROUP BY status"):
        counts[r["status"]] = r["n"]
    say("state: " + (", ".join(f"{k}={v}" for k, v in sorted(counts.items())) or "empty") + f"   dir: {state}")
    for h in conn.execute("SELECT * FROM meta WHERE key LIKE 'halt:%'"):
        say(f"HALTED {h['key'][5:]}: {h['value']}")
    for r in conn.execute("SELECT * FROM jobs WHERE status IN ('claimed','running','parked','review_ready') ORDER BY rowid"):
        extra = {"parked": f"{r['park_reason']} -> {r['next_action']}", "review_ready": f"review: pipeline.py review {r['id']}"}
        say(f"  {r['id']}: {r['status']}  {extra.get(r['status'], 'lease until ' + stamp(r['lease_expires']))}")
    return 0


def cmd_claim(args, conn, repo, state):
    try:
        c = claim(conn, args.id, args.owner, args.lease, "manual")
    except ClaimError as e:
        say(f"not claimed: {e}")
        return 3
    say(f"claimed {c['id']} attempt {c['n']}; `recover` parks it if the lease ({args.lease}s) runs out")
    return 0


def cmd_run_one(args, conn, repo, state):
    if args.worker == "sonnet":
        if not LIVE_WORKER_ENABLED:
            say("Refusing: the live sonnet adapter is disabled in this build until its tool confinement and "
                "subscription preflight are confirmed by hand. Use the default fake worker.")
            return 2
        if not args.allow_real_worker:
            say("Refusing: the sonnet worker calls the real Claude CLI on your subscription. Re-run with "
                "--allow-real-worker if you mean it. (Use the default fake worker to rehearse.)")
            return 2
        try:
            subscription_preflight(find_native_claude(), clean_env()[0])
        except PipelineError as e:
            say(f"Refusing: {e}")
            return 2
    halt = conn.execute("SELECT value FROM meta WHERE key=?", (f"halt:{args.worker}",)).fetchone()
    if halt:
        say(f"Not starting: {args.worker} is halted. {halt['value']}")
        return 2
    lease = args.worker_timeout + args.verify_timeout + 300
    try:
        c = claim(conn, args.id, f"{os.environ.get('COMPUTERNAME', 'local')}:{os.getpid()}", lease, args.worker, args.max_active)
    except ClaimError as e:
        say(f"Nothing started: {e}")
        return 3
    say(f"claimed {c['id']} (attempt {c['n']}); running {args.worker} worker...")
    try:
        result = run_attempt(conn, state, repo, c, args)
    except BaseException as e:  # keep whatever exists, park, and say so
        a = attempt_row(conn, c)
        park(conn, c, "crash", f"runner error: {type(e).__name__}: {str(e)[:150]}", args.worker)
        say(f"runner error: {e}")
        result = "crash"
    r = conn.execute("SELECT * FROM jobs WHERE id=?", (c["id"],)).fetchone()
    if result == "review_ready":
        a = attempt_row(conn, c)
        say(f"{c['id']}: review_ready\n  candidate {a['candidate_sha']}\n  manifest  {a['manifest']}\n"
            f"  Next: pipeline.py --repo PATH review {c['id']}  (a human merges; this tool never does)")
        return 0
    say(f"{c['id']}: parked ({r['park_reason']})\n  {r['next_action']}")
    return 1


def cmd_recover(args, conn, repo, state):
    parked = recover(conn, set(args.abandon or ()))
    for fid, action in parked:
        say(f"{fid}: parked as stale-claim. {action}")
    if not parked:
        say("no expired claims")
    return 0


def cmd_retry(args, conn, repo, state):
    with Tx(conn):
        r = conn.execute("SELECT * FROM jobs WHERE id=?", (args.id,)).fetchone()
        if r is None or r["status"] != "parked":
            say(f"{args.id}: only a parked feature can be retried")
            return 1
        if r["attempts"] >= r["max_attempts"]:
            say(f"{args.id}: used all {r['max_attempts']} attempts. Review the parked work by hand, or `reject {args.id}`.")
            return 1
        conn.execute("UPDATE jobs SET status='approved', park_reason=NULL, next_action=NULL, updated=? WHERE id=?", (now(), args.id))
        event(conn, args.id, "retry approved by a human; earlier worktrees and logs are kept")
    say(f"{args.id}: approved for one more attempt (earlier worktrees and logs stay). Run: pipeline.py run-one {args.id}")
    return 0


def cmd_clear_halt(args, conn, repo, state):
    conn.execute("DELETE FROM meta WHERE key=?", (f"halt:{args.worker}",))
    say(f"{args.worker}: halt cleared")
    return 0


def latest_manifest(conn, fid):
    r = conn.execute("SELECT * FROM attempts WHERE job_id=? AND manifest IS NOT NULL ORDER BY n DESC LIMIT 1", (fid,)).fetchone()
    return r["manifest"] if r else None


def cmd_review(args, conn, repo, state):
    j = conn.execute("SELECT status FROM jobs WHERE id=?", (args.id,)).fetchone()
    path = latest_manifest(conn, args.id)
    if j is None or not path:
        say(f"{args.id}: no review manifest")
        return 1
    m = json.loads(read_text(path))
    problems = []
    if j["status"] != "review_ready":
        problems.append(f"status is {j['status']}, not review_ready")
    wt, cand, base = m["candidate"]["worktree"], m["candidate"]["sha"], m["base"]["sha"]
    if git(repo, "rev-parse", f"refs/heads/{m['candidate']['branch']}", check=False).stdout.strip() != cand:
        problems.append("branch no longer points at the candidate")
    if git(repo, "merge-base", "--is-ancestor", base, cand, check=False).returncode != 0:
        problems.append("base is not an ancestor of the candidate")
    v = m["verification"]
    if v["ran_at_sha"] != cand or not os.path.isfile(v["log"]) or sha256_file(v["log"]) != v["log_sha256"]:
        problems.append("verification evidence does not match the candidate")
    if not os.path.isfile(m["worker_report"]["path"]) or sha256_file(m["worker_report"]["path"]) != m["worker_report"]["sha256"]:
        problems.append("worker report changed or missing")
    say(json.dumps(m, indent=2))
    if problems:
        say("NOT READY: " + "; ".join(problems))
        return 1
    say(f"\nREADY FOR HUMAN REVIEW. Human merges it, e.g. `git merge --no-ff {m['candidate']['branch']}` on a clean main,"
        f" then: pipeline.py mark-landed {args.id}")
    return 0


def cmd_mark_landed(args, conn, repo, state):
    if args.commit and not SHA_RE.match(args.commit):
        say("--commit must be a full 40-character lowercase SHA")
        return 2
    with Tx(conn):
        cur = conn.execute("UPDATE jobs SET status='landed', updated=? WHERE id=? AND status='review_ready'", (now(), args.id))
        if cur.rowcount:
            event(conn, args.id, "recorded as landed by a human" + (f" at {args.commit}" if args.commit else ""))
    say(f"{args.id}: landed (recorded only)" if cur.rowcount else f"{args.id}: only a review_ready feature can be marked landed")
    return 0 if cur.rowcount else 1


def cmd_reject(args, conn, repo, state):
    with Tx(conn):
        cur = conn.execute("UPDATE jobs SET status='rejected', updated=? WHERE id=? AND status IN "
                           "('proposed','approved','parked','review_ready')", (now(), args.id))
        if cur.rowcount:
            event(conn, args.id, f"rejected by a human: {args.reason}")
    say(f"{args.id}: rejected (worktrees and logs kept)" if cur.rowcount else f"{args.id}: cannot reject from its current status")
    return 0 if cur.rowcount else 1


def cmd_demo(args, conn, repo, state):
    sys.path.insert(0, HERE)
    import pipeline_fixture
    root = tempfile.mkdtemp(prefix="isle-pipeline-demo-")
    fx = pipeline_fixture.make_fixture_repo(os.path.join(root, "repo"))
    dstate = os.path.join(root, "state")
    say(f"Throwaway fixture repo and state: {root}  (kept; delete it when done)")
    base = ["--repo", fx, "--state", dstate]
    steps = [["intake", os.path.join(HERE, "pipeline-sample.md")], ["approve", "sample-tide-label"],
             ["run-one", "sample-tide-label"], ["status"], ["review", "sample-tide-label"]]
    code = 0
    for s in steps:
        say(f"\n$ pipeline.py {' '.join(s[:2] if s[0] != 'intake' else s[:1])}")
        code = main(base + s) or code
    return code


def build_parser():
    p = argparse.ArgumentParser(description="Feature pipeline runner (see PIPELINE.md)")
    p.add_argument("--repo", help="target game checkout root; required for everything except demo")
    p.add_argument("--state", help="runtime directory (default: .run/ beside this file, self-ignored)")
    sub = p.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("intake"); s.add_argument("file"); s.set_defaults(fn=cmd_intake)
    s = sub.add_parser("approve"); s.add_argument("ids", nargs="+"); s.set_defaults(fn=cmd_approve)
    s = sub.add_parser("list"); s.add_argument("--status"); s.set_defaults(fn=cmd_list)
    s = sub.add_parser("status"); s.add_argument("id", nargs="?"); s.set_defaults(fn=cmd_status)
    s = sub.add_parser("claim", help="claim without running (for testing leases)")
    s.add_argument("id"); s.add_argument("--owner", default="manual"); s.add_argument("--lease", type=int, default=600)
    s.set_defaults(fn=cmd_claim)
    s = sub.add_parser("run-one", help="claim one approved feature and run one worker")
    s.add_argument("id", nargs="?")
    s.add_argument("--worker", choices=("fake", "sonnet"), default="fake")
    s.add_argument("--allow-real-worker", action="store_true", help="required for --worker sonnet")
    s.add_argument("--fake-mode", default="ok", help="scripted fake behaviour (tests and the demo)")
    s.add_argument("--base", default="main", help="Git ref the worktree starts from (default main)")
    s.add_argument("--worker-timeout", type=int, default=1800)
    s.add_argument("--verify-timeout", type=int, default=900)
    s.add_argument("--max-active", type=int, default=1)
    s.set_defaults(fn=cmd_run_one)
    s = sub.add_parser("recover"); s.add_argument("--abandon", nargs="*", metavar="ID"); s.set_defaults(fn=cmd_recover)
    s = sub.add_parser("retry"); s.add_argument("id"); s.set_defaults(fn=cmd_retry)
    s = sub.add_parser("clear-halt"); s.add_argument("worker", choices=("fake", "sonnet")); s.set_defaults(fn=cmd_clear_halt)
    s = sub.add_parser("review"); s.add_argument("id"); s.set_defaults(fn=cmd_review)
    s = sub.add_parser("mark-landed"); s.add_argument("id"); s.add_argument("--commit"); s.set_defaults(fn=cmd_mark_landed)
    s = sub.add_parser("reject"); s.add_argument("id"); s.add_argument("--reason", required=True); s.set_defaults(fn=cmd_reject)
    s = sub.add_parser("demo", help="fake worker end to end in a throwaway fixture repo"); s.set_defaults(fn=cmd_demo)
    return p


def main(argv=None):
    args = build_parser().parse_args(argv)
    repo, state = paths(args)
    if args.cmd == "demo":
        return cmd_demo(args, None, repo, state)
    if repo is None:
        say("error: --repo PATH (the target game checkout root) is required for this command")
        return 2
    conn = None
    try:
        conn = prepare(repo, state)
        return args.fn(args, conn, repo, state)
    except PipelineError as e:
        say(f"error: {e}")
        return 2
    finally:
        if conn is not None:
            conn.close()


if __name__ == "__main__":
    sys.exit(main())
