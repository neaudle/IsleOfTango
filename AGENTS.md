# Working on Isle of Tango

These rules apply to every agent (Claude Code, Codex, runner workers) and to manual sessions. `CLAUDE.md` only imports this file. Read [HANDOFF.md](HANDOFF.md) for current open issues, then only the relevant code, tests, and links in [docs/README.md](docs/README.md). Do not load old progress logs or the whole wishlist by default.

## No paid services

- Development costs nothing beyond the operator's existing Claude and ChatGPT subscriptions. Never pay for anything, start a paid plan or trial, buy assets, fonts, credits or licences, or call a paid service or API (paid AI image, 3D, video or render generators, cloud builds, hosting, metered APIs), even when a free tier seems to cover it. Use free and open tools and assets with licences that allow use in the game, and record where each asset came from. If something seems to need money, stop and ask the operator; do not look for a workaround that spends it.

## Simulation and content

- A single simulation owns live state. Mutate it only inside `sim_core`; edit detached scenarios before `Sim::restore`. Emit truthful event payloads and keep resident knowledge separate from world truth. Rendering and camera distance do not change simulation rules. Keep canon separate from inventions, preserve authored TOML array order, and don't script outcomes or map social traits to species.

## Worktrees, branches and landing

- Work in your own worktree, never in another agent's. Create one with `powershell -NoProfile -File scripts/new-worktree.ps1 -Name <task> -Branch <agent>/<task>`; it goes under `Worktrees\Game\` in the standard layout. Keep build targets private to each checkout. Never overwrite, stash, or reset edits you did not make.
- Branch prefixes: `<agent>/<task>` for your own work; `pipeline/<job>/aN` belongs to the runner (do not edit, rebase or delete those); `draft/*` holds preserved, unmerged experiments, which change only when someone selects one for integration.
- Land only verified slices, by fast-forward or a reviewed merge, on a clean local `main`. Remove your worktree when the work has landed or been abandoned.
- Keep `main` in sync with `origin`. Before landing, `git fetch origin` and bring local `main` up to `origin/main` (fast-forward, or rebase your branch onto it and re-verify if it moved). Right after a slice lands, `git push origin main`. Push only fast-forwards: never force-push, and if the push is rejected, fetch and integrate rather than overwrite. Push only `main`; `<agent>/*`, `pipeline/*` and `draft/*` branches stay local unless the owner asks.
- How the project folders, the runner and manual sessions fit together is in the runner repository's `OPERATING.md` (in the standard layout, `..\Runner\OPERATING.md`).

## Verification and evidence

- Use the smallest applicable verification in [docs/BUILD.md](docs/BUILD.md): a focused `unit -p CRATE FILTER`, static `check`, or a real preview capture. Reuse proof for unchanged code. No routine unfiltered smoke, integration, or full run per commit or review. Integration already includes smoke; run it on the combined snapshot after several landings or before a risky change lands. Record deferrals and regressions; do not waive a known failure introduced by the change.
- Every test must finish inside its per-test budget (see "Time limits" in [docs/BUILD.md](docs/BUILD.md)). If a test needs longer, shorten it or split it. If it truly must be long, mark it `#[ignore]` with a one-line reason, so it runs only in the `full` tier. Do not raise a budget to make a slow test pass unless the operator agrees. A test that hangs or hits the hard limit is a bug to fix, not a test to rerun.
- Visible or behavioral changes need evidence, not only passing tests: a preview screenshot (`scripts/capture-visual.py`), a before/after pair, or a simulation trace (`sim_cli` stories or `scripts/trace-event.py`). Put it in the change description or `docs/visual/`.
- Update [FEATURES.md](docs/FEATURES.md) for shipped behavior and limits. Leave a short current blocker in HANDOFF.md only when another agent needs it; use Git for old work and log history.

## Writing

- Commit subject: say in plain English what changed and where, in the imperative, in about 72 characters or fewer (for example, "Stop winter fish stocks from pinning harvests at 40%"). A job id, branch name or attempt number must never be the whole subject; if one helps, put it at the end of the body.
- Commit body: a few sentences on why the change was made and how it was checked (which check ran, or which evidence was captured).
- The runner writes subjects like "pipeline: <job> attempt N" (see its `OPERATING.md`, linked above). As part of landing on `main`, reword or squash such a commit into a plain-English message.
- Docs: write for a reader who knows Rust but not this codebase. Use short sentences and everyday words. Explain a term before you use it, or link to where it is explained.
- Give a code name (`Sim::advance`) only next to a plain description of what it does; never let the name be the description. Avoid unexplained shorthand such as "re-baseline" or "slice". State limits and unverified claims plainly.

## How residents decide (decision core)

All choice goes through `crates/sim_core/src/decide.rs`; nothing else scores options.

1. `Sim::choose(i)` builds a `Ctx` (body, hour, `Needs`, the counter they would eat at).
   A workshop job in hand or a queued `agent.plan` is a standing order and is returned unweighed.
2. Every `Provider` in `PROVIDERS` offers options through `Offers::add(need, act, to, score, peer)`:
   `Body`, `Shift`, `Haulage`, `Repose`, `Leisure`, `Festival`, `Company`, `Errands`, `Chores`.
   Chores, errands and talk put forward up to three options each.
3. Every `Bias` in `BIASES` returns a nudge per option, written on the option's `Reason` by name:
   `Urgency` (needs), `Temperament` (personality), `Bonds` (relationships), `Memory`,
   `Commitment` (the held `Intention`), `Agenda` (the next `Step` of the small plan).
4. Illness and the wind bulletin are constraints with the last word; they sign their changes too.
5. The best option is taken. `Plan.why: Reason` rides on the `utility/choose` event;
   `Sim::intend` updates `agent.intention`, `agent.agenda` and `agent.interruptions`.

Scoring lives with its provider: talk partners in `decide.rs` (`talk_partners`), errands in
`decide/outings.rs`, chores in `decide/housework.rs`, the feast in the `Festival` provider.
Friendship and rifts are weighed only by the `Bonds` bias, never by a provider.
Still outside the core: `leisure_offer`/`leisure_appeal` (skills.rs), `order_offer` (supply.rs),
`material_request` (production.rs); Food, Sleep and Purpose do not use the `Needs` curves yet.

To add behaviour, add a `Provider` or a `Bias` and list it in the registry. Read a choice back with
`Sim::why(i)`, `Sim::needs(i)`, or `Reason::explain()` on the event's plan.

## Social fabric (sim_core/src/fabric.rs)

Standing is per observer and lives on the observer's own `Bond`: `trust`, `respect` (largely hearsay), `rivalry`, `owed`, `feud`. Opinions travel only in accepted talk (`confide`), bent in the telling and weighed by the hearer's trust in the teller. Rivalry >= 20 opens a feud (`social/feud`, Outcome::Refused), friends take sides, and the `Standing` bias in decide.rs keeps feuding residents out of each other's rooms; face-to-face dealings, aid (`fabric_owe`) and a mutual friend's good word wear it down to `social/mend`. Read-only queries: `regard`, `renown`, `circles`, `feuds`, `feuding`. Nothing here is covered by tests yet.
