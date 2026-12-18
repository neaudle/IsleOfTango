"""Focused tests for the standalone runner. Run from the runner folder: python -m unittest test_pipeline -v

Every test works in a temporary fixture repo with the scripted fake worker. Nothing here starts the
real `claude` CLI, uses the network, needs a game checkout, or writes to the runner's own .run/.
"""
import contextlib, io, json, os, shutil, stat, subprocess, sys, tempfile, threading, unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import pipeline, pipeline_fixture  # noqa: E402

FEATURES = """# test intake
## alpha
Title: Alpha
Role: content
Verify: check
Brief:
  Do alpha.
Acceptance:
- alpha works

## beta
Title: Beta
Role: simulation
Depends: alpha
Verify: unit sim_core beta_test
Brief:
  Do beta.
Acceptance:
- beta works
- beta is tested

## gamma
Title: Gamma
Role: verification
Verify: check
Brief:
  Do gamma.
Acceptance:
- gamma works
"""


def rmtree(path):
    def fix(fn, p, exc):
        os.chmod(p, stat.S_IWRITE)
        fn(p)
    shutil.rmtree(path, onerror=fix)


class Env(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp(prefix="isle-pipeline-test-")
        self.addCleanup(rmtree, self.root)
        self.repo = pipeline_fixture.make_fixture_repo(os.path.join(self.root, "repo"))
        self.state = os.path.join(self.root, "state")
        self.intake_file = os.path.join(self.root, "features.md")
        with open(self.intake_file, "w") as f:
            f.write(FEATURES)

    def cli(self, *args):
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = pipeline.main(["--repo", self.repo, "--state", self.state, *args])
        return code, buf.getvalue()

    def conn(self):
        c = pipeline.connect(self.state)
        self.addCleanup(c.close)
        return c

    def row(self, fid):
        return self.conn().execute("SELECT * FROM jobs WHERE id=?", (fid,)).fetchone()

    def ready(self, *ids):
        self.assertEqual(self.cli("intake", self.intake_file)[0], 0)
        self.assertEqual(self.cli("approve", *ids)[0], 0)

    def run_one(self, fid, mode="ok", **kw):
        extra = ["--worker-timeout", str(kw.get("timeout", 60)), "--verify-timeout", "60"]
        return self.cli("run-one", fid, "--fake-mode", mode, *extra)

    def git(self, *a):
        return subprocess.run(["git", "-C", self.repo, *a], capture_output=True, text=True).stdout.strip()


class IntakeTests(Env):
    def test_sample_file_parses(self):
        specs = pipeline.parse_intake(pipeline.read_text(os.path.join(HERE, "pipeline-sample.md")))
        self.assertEqual([s["id"] for s in specs], ["sample-tide-label", "sample-tide-tests"])
        self.assertEqual(specs[0]["verify"], {"kind": "unit", "crate": "sim_preview", "filter": "tide_label"})

    def test_rejects_non_preset_verification_and_shell_text(self):
        for bad in ("smoke", "integration", "full", "check; rm -rf /", "unit sim_core a b", "unit evil_crate x",
                    "unit sim_core x$(id)", "cargo test", "python -c 1"):
            text = FEATURES.replace("Verify: check", f"Verify: {bad}", 1)
            with self.assertRaises(pipeline.PipelineError, msg=bad):
                pipeline.parse_intake(text)

    def test_reports_every_problem_and_imports_nothing(self):
        text = "## Bad Id\n## ok\nTitle: x\nColor: red\nAcceptance:\nnot a bullet\n"
        with self.assertRaises(pipeline.PipelineError) as cm:
            pipeline.parse_intake(text)
        msg = str(cm.exception)
        for needle in ("Bad Id", "Color", "Brief", "'- '", "Role"):
            self.assertIn(needle, msg)

    def test_unknown_dependency_and_cycle(self):
        c = self.conn()
        with self.assertRaises(pipeline.PipelineError):
            pipeline.intake(c, pipeline.parse_intake(FEATURES.replace("Depends: alpha", "Depends: nope")))
        cyc = FEATURES.replace("Verify: check\nBrief:\n  Do alpha.", "Depends: beta\nVerify: check\nBrief:\n  Do alpha.")
        with self.assertRaises(pipeline.PipelineError):
            pipeline.intake(c, pipeline.parse_intake(cyc))

    def test_changed_text_resets_approval_but_not_work_in_flight(self):
        self.ready("alpha")
        self.cli("intake", self.intake_file)  # unchanged: stays approved
        self.assertEqual(self.row("alpha")["status"], "approved")
        with open(self.intake_file, "w") as f:
            f.write(FEATURES.replace("alpha works", "alpha works differently"))
        self.cli("intake", self.intake_file)
        self.assertEqual(self.row("alpha")["status"], "proposed")
        self.cli("approve", "alpha")
        self.run_one("alpha")  # lands in review_ready
        code, out = self.cli("intake", self.intake_file)  # same text: fine
        self.assertEqual(code, 0)
        with open(self.intake_file, "w") as f:
            f.write(FEATURES.replace("alpha works", "alpha changed again"))
        code, out = self.cli("intake", self.intake_file)
        self.assertEqual(code, 1)
        self.assertIn("refused", out)
        self.assertEqual(self.row("alpha")["status"], "review_ready")


class ClaimTests(Env):
    def test_unapproved_cannot_run(self):
        self.cli("intake", self.intake_file)
        code, out = self.run_one("alpha")
        self.assertEqual(code, 3)
        self.assertIn("not approved", out)

    def test_dependency_must_be_landed_not_just_ready(self):
        self.ready("alpha", "beta")
        code, out = self.run_one("beta")
        self.assertEqual(code, 3)
        self.assertIn("waiting for 'alpha'", out)
        self.assertEqual(self.run_one("alpha")[0], 0)
        self.assertEqual(self.run_one("beta")[0], 3)  # alpha is only review_ready
        self.cli("mark-landed", "alpha")
        self.assertEqual(self.run_one("beta")[0], 0)

    def test_two_concurrent_claims_cannot_take_the_same_job(self):
        self.ready("alpha")
        results, barrier = [], threading.Barrier(8)

        def attempt(i):
            conn = pipeline.connect(self.state)  # one connection per runner, like separate processes
            try:
                barrier.wait()
                results.append(pipeline.claim(conn, "alpha", f"r{i}", 60, "fake", max_active=8))
            except pipeline.ClaimError as e:
                results.append(e)
            finally:
                conn.close()
        threads = [threading.Thread(target=attempt, args=(i,)) for i in range(8)]
        [t.start() for t in threads]
        [t.join() for t in threads]
        won = [r for r in results if isinstance(r, dict)]
        self.assertEqual(len(won), 1, results)
        self.assertEqual(self.row("alpha")["attempts"], 1)
        self.assertEqual(self.conn().execute("SELECT COUNT(*) FROM attempts").fetchone()[0], 1)

    def test_one_worker_at_a_time_by_default(self):
        self.ready("alpha", "gamma")
        c = self.conn()
        pipeline.claim(c, "alpha", "a", 60, "fake")
        with self.assertRaises(pipeline.ClaimError) as cm:
            pipeline.claim(c, "gamma", "b", 60, "fake")
        self.assertIn("limit 1", str(cm.exception))

    def test_claims_from_two_cli_processes_are_exclusive(self):
        self.ready("alpha")
        script = os.path.join(HERE, "pipeline.py")
        cmd = [sys.executable, script, "--repo", self.repo, "--state", self.state, "claim", "alpha"]
        procs = [subprocess.Popen(cmd, stdout=subprocess.PIPE, text=True) for _ in range(2)]
        outs = [p.communicate()[0] for p in procs]
        self.assertEqual(sorted(p.returncode for p in procs), [0, 3], outs)

    def test_stale_claim_is_parked_not_retried_and_late_runner_cannot_overwrite(self):
        self.ready("alpha")
        c = self.conn()
        held = pipeline.claim(c, "alpha", "dead-runner", -1, "fake")  # lease already expired
        self.assertEqual([f for f, _ in pipeline.recover(c)], ["alpha"])
        r = self.row("alpha")
        self.assertEqual((r["status"], r["park_reason"]), ("parked", "stale-claim"))
        self.assertIn("retry alpha", r["next_action"])
        self.assertFalse(pipeline.settle(c, held, "review_ready", "review_ready"))
        self.assertEqual(self.row("alpha")["status"], "parked")
        self.assertEqual(pipeline.recover(c), [])  # nothing left to recover; nothing retried
        self.assertEqual(self.run_one("alpha")[0], 3)  # parked jobs do not run until a human retries


class RunTests(Env):
    def test_fake_worker_end_to_end_makes_a_review_manifest(self):
        self.ready("alpha")
        base = self.git("rev-parse", "main")
        code, out = self.run_one("alpha")
        self.assertEqual(code, 0, out)
        r = self.row("alpha")
        self.assertEqual(r["status"], "review_ready")
        a = self.conn().execute("SELECT * FROM attempts WHERE job_id='alpha'").fetchone()
        m = json.loads(pipeline.read_text(a["manifest"]))
        self.assertEqual(m["base"]["sha"], base)
        self.assertEqual(m["candidate"]["sha"], self.git("rev-parse", "pipeline/alpha/a1"))
        self.assertEqual(m["changed_files"], ["features/alpha.txt"])
        self.assertEqual(m["verification"]["exit_code"], 0)
        self.assertEqual(m["verification"]["ran_at_sha"], m["candidate"]["sha"])
        self.assertEqual(m["verification"]["argv"][1:], ["scripts/verify.py", "check"])
        self.assertEqual(m["acceptance_for_human_review"], ["alpha works"])
        self.assertTrue(os.path.isdir(m["candidate"]["worktree"]))
        self.assertEqual(self.git("rev-parse", "main"), base, "the pipeline must never move main")
        self.assertEqual(self.cli("review", "alpha")[0], 0)

    def test_unit_preset_uses_fixed_argv(self):
        self.ready("alpha", "beta")
        self.run_one("alpha")
        self.cli("mark-landed", "alpha")
        self.assertEqual(self.run_one("beta")[0], 0)
        v = self.conn().execute("SELECT argv FROM verifications WHERE argv LIKE '%beta_test%'").fetchone()
        self.assertEqual(json.loads(v["argv"])[1:], ["scripts/verify.py", "unit", "-p", "sim_core", "beta_test"])

    def assert_parked(self, fid, reason, mode, kept_file=None, **kw):
        code, out = self.run_one(fid, mode, **kw)
        r = self.row(fid)
        self.assertEqual(code, 1, out)
        self.assertEqual((r["status"], r["park_reason"]), ("parked", reason), out)
        self.assertTrue(r["next_action"])
        a = self.conn().execute("SELECT * FROM attempts WHERE job_id=?", (fid,)).fetchone()
        self.assertIsNone(a["manifest"], "a parked attempt must not have a review manifest")
        self.assertTrue(os.path.isdir(a["worktree"]), "failed worktrees are preserved")
        if kept_file:
            self.assertTrue(os.path.isfile(os.path.join(a["worktree"], kept_file)), "partial edits are preserved")
        return out

    def test_missing_report_is_not_review_ready(self):
        self.ready("alpha")
        self.assert_parked("alpha", "missing-evidence", "no-report", "features/alpha.txt")

    def test_no_change_failed_check_and_protected_edit_all_park(self):
        self.ready("alpha", "gamma")
        self.assert_parked("alpha", "no-change", "no-change")
        self.cli("retry", "alpha")
        # attempt 2 of alpha: the check fails, candidate commit stays on its branch
        code, out = self.run_one("alpha", "breaks-check")
        self.assertEqual(code, 1)
        self.assertEqual(self.row("alpha")["park_reason"], "verification-failed")
        self.assertTrue(self.git("rev-parse", "pipeline/alpha/a2"))
        self.assert_parked("gamma", "protected-path", "protected")

    def test_failure_modes_preserve_work_and_never_repeat(self):
        for fid, mode, reason, kept in (("alpha", "timeout", "timeout", "features/alpha.txt"),
                                        ("gamma", "partial-crash", "crash", "features/gamma.txt")):
            self.cli("intake", self.intake_file)
            self.cli("approve", fid)
            self.assert_parked(fid, reason, mode, kept, timeout=2)
            self.assertEqual(self.row(fid)["attempts"], 1)
            self.assertEqual(self.cli("run-one")[0], 3, "a parked job is not picked up again")
            self.assertEqual(self.row(fid)["attempts"], 1)

    def test_quota_and_auth_halt_the_worker_until_a_human_clears_it(self):
        self.ready("alpha", "gamma")
        out = self.assert_parked("alpha", "quota", "quota")
        self.assertIn("clear-halt fake", out)
        code, out = self.run_one("gamma")  # would work, but the worker is halted
        self.assertEqual(code, 2)
        self.assertIn("halted", out)
        self.assertEqual(self.row("gamma")["status"], "approved")
        self.assertIn("HALTED fake", self.cli("status")[1])
        self.cli("clear-halt", "fake")
        self.assert_parked("gamma", "auth", "auth")
        self.assertIn("sign in", self.row("gamma")["next_action"])

    def test_retries_are_bounded(self):
        self.ready("alpha")
        self.run_one("alpha", "no-change")
        self.assertEqual(self.cli("retry", "alpha")[0], 0)
        self.run_one("alpha", "no-change")
        code, out = self.cli("retry", "alpha")
        self.assertEqual(code, 1)
        self.assertIn("used all 2 attempts", out)
        self.assertEqual(self.row("alpha")["status"], "parked")
        self.assertTrue(os.path.isdir(os.path.join(self.state, "worktrees", "alpha-a1")))
        self.assertTrue(os.path.isdir(os.path.join(self.state, "worktrees", "alpha-a2")))

    def test_evidence_gate_catches_a_missing_or_changed_log(self):
        self.ready("alpha")
        self.run_one("alpha")
        c = self.conn()
        a = c.execute("SELECT * FROM attempts").fetchone()
        argv = pipeline.verify_argv({"kind": "check"})
        args = (c, {"id": "alpha", "token": a["token"]}, a["worktree"], a["base_sha"], a["candidate_sha"], argv,
                os.path.join(a["dir"], "report.txt"))
        self.assertEqual(pipeline.evidence_gaps(*args), [])
        with open(os.path.join(a["dir"], "verify.log"), "a") as f:
            f.write("edited after the fact")
        self.assertIn("verification log missing or changed", pipeline.evidence_gaps(*args))
        self.assertEqual(self.cli("review", "alpha")[0], 1)  # review re-checks the evidence too
        os.remove(os.path.join(a["dir"], "report.txt"))
        self.assertIn("worker report missing or empty", pipeline.evidence_gaps(*args))
        self.assertEqual(pipeline.evidence_gaps(c, args[1], a["worktree"], a["base_sha"], None, argv, "x"), ["no candidate commit"])

    def test_list_and_status_explain_state(self):
        self.ready("alpha", "beta")
        code, out = self.cli("list")
        self.assertIn("approved (blocked: waiting for 'alpha'", out)
        self.run_one("alpha", "no-change")
        code, out = self.cli("status")
        self.assertIn("parked", out)
        self.assertIn("retry alpha", out)
        code, out = self.cli("status", "alpha")
        self.assertIn("attempts used: 1/2", out)


class SonnetAdapterTests(Env):
    def guard_against_real_calls(self):
        """Git (repo checks) may run; any other process, such as the claude CLI, fails the test."""
        real = subprocess.Popen

        def only_git(argv, *a, **kw):
            if argv[0] != "git":
                raise AssertionError(f"a process was started: {argv[0]}")
            return real(argv, *a, **kw)
        p = mock.patch("subprocess.Popen", side_effect=only_git)
        p.start()
        self.addCleanup(p.stop)

    def assert_untouched(self):
        self.assertEqual(self.row("alpha")["status"], "approved")
        self.assertEqual(self.row("alpha")["attempts"], 0)
        self.assertFalse(os.path.exists(os.path.join(self.state, "worktrees")))

    def test_live_adapter_is_disabled_in_this_build(self):
        self.assertFalse(pipeline.LIVE_WORKER_ENABLED)
        self.ready("alpha")
        self.guard_against_real_calls()
        code, out = self.cli("run-one", "alpha", "--worker", "sonnet", "--allow-real-worker")
        self.assertEqual(code, 2)
        self.assertIn("disabled", out)
        self.assert_untouched()

    def test_sonnet_requires_explicit_opt_in_and_changes_nothing_without_it(self):
        self.ready("alpha")
        self.guard_against_real_calls()
        with mock.patch.object(pipeline, "LIVE_WORKER_ENABLED", True):
            code, out = self.cli("run-one", "alpha", "--worker", "sonnet")
        self.assertEqual(code, 2)
        self.assertIn("--allow-real-worker", out)
        self.assert_untouched()

    def test_subscription_preflight_runs_before_any_claim_and_hides_output(self):
        self.ready("alpha")
        self.guard_against_real_calls()
        cases = [(0, '{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "email": "who@x"}', True),
                 (0, '{"loggedIn": true, "authMethod": "api_key", "apiProvider": "firstParty", "email": "who@x"}', False),
                 (0, '{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "bedrock", "email": "who@x"}', False),
                 (0, '{"loggedIn": true, "authMethod": "claude.ai", "email": "who@x"}', False),
                 (1, '{"loggedIn": false}', False), (0, "who@x signed in", False)]
        for rc, out, ok in cases:
            done = subprocess.CompletedProcess([], rc, out, "")
            with mock.patch("subprocess.run", return_value=done) as run:
                if ok:
                    pipeline.subscription_preflight("claude.exe", {})
                else:
                    with self.assertRaises(pipeline.PipelineError) as cm:
                        pipeline.subscription_preflight("claude.exe", {})
                    self.assertNotIn("who@x", str(cm.exception))
            self.assertEqual(run.call_args[0][0], ["claude.exe", "auth", "status", "--json"])
        bad = subprocess.CompletedProcess([], 0, '{"loggedIn": true, "authMethod": "api_key", "email": "who@x"}', "")
        real_run = subprocess.run
        fake_claude = lambda argv, *a, **kw: real_run(argv, *a, **kw) if argv[0] == "git" else bad
        with mock.patch.object(pipeline, "LIVE_WORKER_ENABLED", True), \
                mock.patch("shutil.which", return_value=r"C:\x\claude.exe"), \
                mock.patch("subprocess.run", side_effect=fake_claude):
            code, out = self.cli("run-one", "alpha", "--worker", "sonnet", "--allow-real-worker")
        self.assertEqual(code, 2)
        self.assertNotIn("who@x", out)
        self.assert_untouched()

    def test_opt_in_still_refuses_without_the_native_cli(self):
        self.ready("alpha")
        self.guard_against_real_calls()
        enabled = mock.patch.object(pipeline, "LIVE_WORKER_ENABLED", True)
        enabled.start()
        self.addCleanup(enabled.stop)
        with mock.patch("shutil.which", return_value=None):
            code, out = self.cli("run-one", "alpha", "--worker", "sonnet", "--allow-real-worker")
        self.assertEqual(code, 2)
        self.assertEqual(self.row("alpha")["attempts"], 0)
        with mock.patch("shutil.which", return_value=r"C:\x\claude.cmd"):
            self.assertEqual(self.cli("run-one", "alpha", "--worker", "sonnet", "--allow-real-worker")[0], 2)

    def test_command_is_subscription_only_and_scrubs_paid_env(self):
        argv = pipeline.sonnet_argv("claude")
        self.assertEqual(argv[:2], ["claude", "-p"])
        self.assertIn(pipeline.SONNET_MODEL, argv)
        for banned in ("--dangerously-skip-permissions", "--allow-dangerously-skip-permissions", "bypassPermissions",
                       "--fallback-model", "--settings", "--bare", "--max-budget-usd"):
            self.assertNotIn(banned, argv)
        self.assertFalse([a for a in argv if "key" in a.lower() or "token" in a.lower()])

        def after(flag):
            return argv[argv.index(flag) + 1]
        self.assertEqual(after("--tools"), "Read,Edit,Write,Glob,Grep")  # availability, not just pre-approval
        self.assertEqual(after("--allowedTools"), after("--tools"))
        self.assertIn("--strict-mcp-config", argv)
        self.assertEqual(json.loads(after("--mcp-config")), {"mcpServers": {}})
        self.assertEqual(after("--setting-sources"), "")
        self.assertIn("--restricted", argv)
        self.assertIn(after("--effort"), ("low", "medium"))
        self.assertEqual(after("--permission-mode"), "acceptEdits")
        self.assertEqual(after("--permission-prompts"), "none")
        self.assertEqual(after("--max-turns"), "40")
        fake_env = {"ANTHROPIC_API_KEY": "secret", "CLAUDE_CODE_USE_BEDROCK": "1", "PATH": os.environ.get("PATH", "")}
        with mock.patch.dict(os.environ, fake_env, clear=True):
            env, removed = pipeline.clean_env()
        self.assertNotIn("ANTHROPIC_API_KEY", env)
        self.assertNotIn("CLAUDE_CODE_USE_BEDROCK", env)
        self.assertEqual(removed, ["ANTHROPIC_API_KEY", "CLAUDE_CODE_USE_BEDROCK"])  # names only, never values


class StandaloneTests(Env):
    def test_game_commands_require_an_explicit_repo(self):
        for args in (["status"], ["intake", self.intake_file], ["run-one"]):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                code = pipeline.main(["--state", self.state, *args])
            self.assertEqual(code, 2, args)
            self.assertIn("--repo", buf.getvalue())
        self.assertFalse(os.path.exists(self.state), "nothing is created without --repo")

    def test_default_state_is_the_runners_own_run_dir(self):
        repo, state = pipeline.paths(pipeline.build_parser().parse_args(["--repo", self.repo, "status"]))
        self.assertEqual(state, os.path.join(HERE, ".run"))
        self.assertEqual(repo, os.path.abspath(self.repo))

    def test_state_ignores_itself_and_is_bound_to_one_repo(self):
        self.assertEqual(self.cli("status")[0], 0)
        self.assertEqual(pipeline.read_text(os.path.join(self.state, ".gitignore")).strip(), "*")
        other = pipeline_fixture.make_fixture_repo(os.path.join(self.root, "other"))
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = pipeline.main(["--repo", other, "--state", self.state, "status"])
        self.assertEqual(code, 2)
        self.assertIn("belongs to", buf.getvalue())
        sub = os.path.join(self.repo, "scripts")
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(pipeline.main(["--repo", sub, "--state", self.state + "2", "status"]), 2)

    def test_presets_run_the_target_repos_verify_script(self):
        self.ready("alpha")
        self.assertEqual(self.run_one("alpha")[0], 0)
        a = self.conn().execute("SELECT * FROM attempts").fetchone()
        run = json.loads(pipeline.read_text(os.path.join(a["dir"], "run.json")))
        self.assertTrue(os.path.normcase(run["cwd"]).startswith(os.path.normcase(self.state)))
        # the fixture's stub printed this, so the check ran the target repo's scripts/verify.py in its worktree
        self.assertIn("verify ['check'] ok", pipeline.read_text(os.path.join(a["dir"], "verify.log")))

    def test_repo_without_verify_script_parks_as_setup_failed(self):
        bare = os.path.join(self.root, "noverify")
        pipeline_fixture.make_fixture_repo(bare)
        subprocess.run(["git", "-C", bare, "rm", "-q", "scripts/verify.py"], check=True)
        subprocess.run(["git", "-C", bare, "-c", "user.name=F", "-c", "user.email=f@localhost", "commit", "-q",
                        "--no-verify", "-m", "drop"], check=True)
        self.repo = bare
        self.ready("alpha")
        code, out = self.run_one("alpha")
        self.assertEqual((code, self.row("alpha")["park_reason"]), (1, "setup-failed"), out)


class EntryPointTests(unittest.TestCase):
    def test_demo_runs_from_the_command_line(self):
        p = subprocess.run([sys.executable, os.path.join(HERE, "pipeline.py"), "demo"], capture_output=True, text=True, timeout=300)
        try:
            self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
            self.assertIn("review_ready", p.stdout)
            self.assertIn("READY FOR HUMAN REVIEW", p.stdout)
        finally:
            for line in p.stdout.splitlines():
                if line.startswith("Throwaway fixture repo and state: "):
                    d = line.split(": ", 1)[1].split("  (kept")[0]
                    if os.path.basename(d).startswith("isle-pipeline-demo-"):
                        rmtree(d)


if __name__ == "__main__":
    unittest.main()
