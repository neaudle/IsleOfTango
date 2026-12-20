# Working on Isle of Tango

These rules apply to every agent (Claude Code, Codex, runner workers) and to manual sessions. `CLAUDE.md` imports CORE_RULES.md and this file.

**Read [CORE_RULES.md](CORE_RULES.md) first.** It holds the only fixed rules, and no agent may change it. Everything in this file is a guideline (core rule 4).

## Guidelines

- **Start here.** For a code task, open the [code map](docs/MAP.md). It names the first file and the focused check for simulation, Preview and content work. [HANDOFF.md](HANDOFF.md) lists what is open, and [docs/README.md](docs/README.md) links the rest.
- **Upcoming work.** Read the relevant part of the [requested feature index](docs/requested-features/README.md) when a job touches another planned system. Live scheduling and status stay in Programs; don't load the whole index.
- **Worktrees.** Work in your own worktree (`git worktree add ../Worktrees/Game/<task> -b <agent>/<task>`), so you don't collide with other sessions or the runner. For ordinary Game jobs, hand the change to the runner to push; don't wait for its tests or push manually.
- **Checking.** Put the check and any needed capture in the job brief. The separate Verification queue checks the exact pushed commit and files repairs. Run a small probe during implementation only if it answers a specific question. Always run `cargo fmt --all` on Rust edits before handing off: it takes about a second, and `verify.py check` fails the landed commit on any formatting diff, including in the graphics crates. See the [testing guide](docs/TESTING.md).
- **Preview.** Make the island interesting to watch and read. Show what named residents are doing, where, and why it matters in plain language. Keep raw diagnostics available separately. Check what the observer actually sees at normal play zoom.
- **Emergent stories.** Use [Story references](docs/story-references/README.md) to guide program direction and judge the feel of ordinary Preview. The notes are examples of what makes island life worth watching, not instructions to add mechanics or recreate scenes.
- **Pilot to ordinary play.** A scripted scene proves a mechanic, not its rollout. Connect new behaviors to existing resident decisions, jobs, or world conditions so they can happen unforced. If this pass only proves the mechanism, link an existing rollout job or file one distinct successor. In normal Preview, show the trigger, action, and consequence across suitable residents, places, or days, not at arbitrary intervals. Keep rare events rare: use an ordinary seed or save that reaches their conditions, and make the missed event findable in News, Chronicle, or replay. Send longer checks and captures to Validation after push.
- **Asset requests.** Start with what players should see in the actual scene. Reuse a suitable model before requesting one. For a single missing prop, one Game pass can make the asset in Blender, wire it in, and capture it. For specialist work, the Game brief requests the exact GLB from Assets and keeps ownership of the integration. Use an `AssetRequest` header, as in [the Reach vise example](docs/asset-requests/repair-bench-vise.md). An export isn’t a visible feature until it’s in the running game.
- **Commits.** A subject that says what changed, in plain words; a body on why, with any proof already collected; don't call pending verification a pass.
