# Feature pipeline runner

A small local tool that takes features written in Markdown, lets one worker try one feature at a time in its own Git worktree of a game checkout, runs one focused check, and hands a human a review manifest. It is a pilot: it does not run in the background, does not merge, and does not push.

Standard-library Python and SQLite only. It lives in its own repository, separate from the game. Commands below are run from the runner folder; `GAME` stands for the root of the game checkout you point it at.

## Try it without touching anything

```powershell
python pipeline.py demo
```

No game checkout needed. This builds a throwaway fixture repo in your temp folder, imports `pipeline-sample.md`, approves one feature, runs the fake worker, and prints the review manifest. It prints the temp folder so you can look around and delete it.

## The loop

Every command except `demo` needs `--repo GAME`. There is no default; the runner never guesses which checkout to use.

1. **Write features** in Markdown (format below) and import them: `python pipeline.py --repo GAME intake my-features.md`. Everything arrives as `proposed`.
2. **A human approves**: `python pipeline.py --repo GAME approve some-id`. Nothing runs without this. If you later edit an approved feature's text and re-import, approval resets.
3. **See what is waiting**: `python pipeline.py --repo GAME list` or `status` (add an id for detail and the next step).
4. **Run one**: `python pipeline.py --repo GAME run-one [some-id]`. It claims the job, makes a worktree and branch at an exact base commit, runs one bounded worker, commits the result, runs the feature's focused check, and checks the evidence. Pass `--base REF` to start from something other than `main`.
5. **Review**: `python pipeline.py --repo GAME review some-id` re-checks the evidence and prints the manifest.
6. **A human merges** the branch in the game checkout however they normally do, then records it: `python pipeline.py --repo GAME mark-landed some-id`. Features that depend on it can start only after that.

The default worker is a fake one that writes a text file. The real one is described under "Sonnet worker" and is off unless you ask.

## Feature format

```markdown
## harbor-tide-label
Title: Show the tide state on the harbor label
Role: presentation
Depends: other-feature-id, another-one
Verify: unit sim_preview tide_label
Brief:
  Plain description of the work. Indented or not; it is read as text.
Acceptance:
- One checkable statement per bullet.
- A human checks these at review; the tool does not judge them.
```

- The id (after `##`) is lowercase letters, digits and dashes.
- `Role` is `simulation`, `presentation`, `content` or `verification`. It is a label for now.
- `Depends` is a comma-separated list of ids, or `none`/blank. A dependency counts only once it is `landed`.
- `Verify` is one of two presets, both run inside the feature's worktree using the **game checkout's own** `scripts/verify.py` (a target without one is parked as `setup-failed`). `check` runs `python scripts/verify.py check`. `unit CRATE FILTER` runs `python scripts/verify.py unit -p CRATE FILTER`, where CRATE is a workspace crate and FILTER is a test name (letters, digits, `_`, `:`). Anything else is rejected, including `smoke`, `integration` and `full`: those are batched later (see the game's `docs/BUILD.md`). Nothing in a brief is ever run as a command.
- Fields come first, then `Brief:` and `Acceptance:` on their own lines. Text before the first `##` is ignored.
- A bad file is rejected whole, with every problem listed by line number.

## Where things live

Runtime files go in `.run/` inside the runner folder unless you pass `--state DIR` (for example a folder under `C:/IoT/`). The runner writes `.run/.gitignore` containing `*`, so its state never shows up in the runner's Git; the runner repo's own `.gitignore` should list `.run/` as well. Nothing is written into the game checkout except the branches and worktree registrations Git itself keeps. A state folder remembers the first `--repo` it was used with and refuses any other; use a separate `--state` per game checkout.

- `pipeline.sqlite`: state and an event history.
- `worktrees/ID-aN/`: the worktree for attempt N, on branch `pipeline/ID/aN`.
- `attempts/ID-aN/`: prompt, `run.json` (exact command), `worker.out`, `worker.err`, `report.txt`, `verify.log`, `status.txt`.
- `manifests/ID-aN.json`: the review manifest.

The pipeline never deletes any of this. Remove old worktrees yourself with `git -C GAME worktree remove PATH` when you are done with them.

## What "review ready" means

All of these must hold, or the job is parked instead:

- the worker exited cleanly, changed something, and touched no protected file (`scripts/verify.py`, `AGENTS.md`, `.cargo/`, `.git*`);
- it gave a non-empty report;
- the pipeline committed the change, and the focused check passed at exactly that commit, with its log hashed;
- the worktree is clean and HEAD is that commit.

The manifest records the exact base commit, candidate commit, branch, changed files, the check command and result with log hash, the worker report, and the acceptance bullets for a human to judge. A passing focused check is not proof the acceptance bullets are met. It is evidence for the reviewer.

A check that already passed for the same commit and command is reused, not rerun.

## When something goes wrong

A failed attempt is **parked** with a reason and a plain next step; look at `status ID`. Worktrees, partial edits and logs are kept. Nothing retries by itself.

| Reason | Meaning |
| --- | --- |
| `timeout` | The worker ran past `--worker-timeout` (default 1800 s) and its process tree was killed. |
| `crash` | The worker exited with an error. |
| `quota` / `auth` | Usage limit or not signed in. The worker is then **halted**: no new run starts until you fix it and run `clear-halt WORKER`. |
| `no-change`, `missing-evidence` | The worker finished but left nothing usable. |
| `protected-path`, `unexpected-head` | The worker touched files it must not, or moved HEAD. |
| `verification-failed`, `verify-timeout` | The focused check failed or ran past `--verify-timeout` (default 900 s). |
| `setup-failed` | The worktree could not be made. Nothing ran. |
| `stale-claim` | A runner disappeared mid-job. See below. |

`retry ID` approves one more attempt, which gets a fresh worktree. A feature gets two attempts in total; after that `retry` refuses and a human decides (`reject ID --reason ...` keeps all files).

**Stale claims.** A claim carries a lease slightly longer than the two timeouts. If the runner is killed (power loss, closed terminal), the job stays `claimed` or `running` and blocks the single worker slot. After the lease passes, `python pipeline.py --repo GAME recover` parks it as `stale-claim` and leaves its worktree alone. If you know the runner is dead sooner, `recover --abandon ID`. Check that no worker is still running first. If a slow runner later wakes up, it cannot overwrite the parked result.

**One at a time.** `run-one` refuses while another job is claimed or running. `--max-active` raises that; the default is 1. Claims are taken inside one SQLite write transaction, so two terminals cannot take the same job.

## Sonnet worker (disabled in this build)

```powershell
python pipeline.py --repo GAME run-one some-id --worker sonnet --allow-real-worker
```

**This currently refuses.** `LIVE_WORKER_ENABLED = False` in `pipeline.py` keeps the live adapter off, because two things have not been checked on a real machine: that the flags below actually confine the worker, and what `claude auth status --json` really prints. Until a human confirms both by hand and flips that constant, only the fake worker runs.

What it would do: run the installed native `claude` CLI once, in the feature's worktree, in print mode with the Sonnet model and:

- `--tools Read,Edit,Write,Glob,Grep`, so no other tool (shell, web, anything) exists in the session; `--allowedTools` with the same list only pre-approves them;
- `--strict-mcp-config --mcp-config '{"mcpServers":{}}'`: no MCP servers;
- `--setting-sources ""` and `--restricted`: no user, project or local settings files, file tools confined to the worktree, bypass refused;
- `--permission-mode acceptEdits --permission-prompts none`: anything that would need a prompt is denied;
- `--effort medium`, `--max-turns 40`, the worker timeout, and `--no-session-persistence`;
- no fallback model, no budget/overage flag, no bypass-permissions flag.

Before anything is claimed it also requires `--allow-real-worker`, refuses npm script shims, and runs a preflight: `claude auth status --json` must report `loggedIn: true`, `authMethod: "claude.ai"` and `apiProvider: "firstParty"`. That output can name the account, so it is parsed and never printed or saved. API-key, token, base-URL and Bedrock/Vertex/Foundry variables are removed from the worker's environment (names logged, never values). Managed (admin) settings still apply and are outside this tool's control.

## What it deliberately does not do

No merge, push, service, scheduler, Git hook or background process. The commit uses a fixed identity and bypasses hooks for that one commit only, via per-command options. No existing repo or Git configuration is changed. No automatic retry.

## Tests

```powershell
python -m unittest test_pipeline -v
```

Run from the runner folder. They use a temporary fixture repo and the fake worker, need no game checkout, take about ten seconds, and never start the real CLI or call a model. Fake failure modes for rehearsal: `run-one --fake-mode timeout|partial-crash|quota|auth|no-change|no-report|breaks-check|protected`.
