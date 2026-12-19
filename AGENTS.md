# Working on Isle of Tango

These rules apply to every agent (Claude Code, Codex, runner workers) and to manual sessions. `CLAUDE.md` imports CORE_RULES.md and this file.

**Read [CORE_RULES.md](CORE_RULES.md) first.** It holds the only fixed rules, and no agent may change it. Everything in this file is a guideline (core rule 4).

## Guidelines

- **Start here.** [HANDOFF.md](HANDOFF.md) lists what is open; [docs/README.md](docs/README.md) links the rest. How the code fits together is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
- **Worktrees.** Work in your own worktree (`git worktree add ../Worktrees/Game/<task> -b <agent>/<task>`), so you don't collide with other sessions or the runner. Land on local `main` when the work is checked.
- **Checking.** Run whatever check fits the change: `python scripts/verify.py check`, the tests you touched, the game itself. For visible changes a screenshot helps ([scripts/capture-visual.py](scripts/capture-visual.py)); for behavior, a story run (`sim_cli --stories`). Don't hide a failure you caused.
- **Preview.** Make the island interesting to watch and read. Show what named residents are doing, where, and why it matters in plain language. Keep raw diagnostics available separately. Check what the observer actually sees at normal play zoom.
- **Commits.** A subject that says what changed, in plain words; a body on why and how it was checked.
