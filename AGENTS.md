# Working on Isle of Tango

These rules apply to every agent (Claude Code, Codex, runner workers) and to manual sessions. `CLAUDE.md` only imports this file.

## Core rules (only the operator changes these)

1. **Don't spend the operator's money.** No purchases, paid plans, trials, credits, paid assets, fonts or licences, and no paid or metered services or APIs (paid AI image, 3D, video or render generators such as the Blender MCP `generate_3d`, `generate_image`, `generate_video` and `render_cloud`; cloud builds; hosting), even when a free tier seems to cover it. Only the operator's existing Claude and ChatGPT subscriptions are used. Use free assets whose licence allows use in the game, and note where each came from. If something seems to need money, stop and ask; don't look for a workaround that spends it.
2. **Keep the reference repository private.** The reference repository (`Refs/` in the project folder) and everything in it may be read and used for direction, but never copied into the game or the runner, committed to another repository, uploaded or published, and never name who made its contents in the game or the repositories.
3. **Don't put personal details on the internet.** Never push, publish, upload or send the operator's personal or sensitive details (names, email addresses, account names, home paths, credentials, tokens, keys, private messages) to GitHub, a website or any other outside service. Keep them out of commits, docs, logs and job briefs that may be pushed.
4. **Every other rule is a guideline.** Everything outside these core rules (in this file, other docs, job briefs, the runner and its checks) is guidance only. Break or change it whenever the work needs it, and say why in the commit. Rules 1 to 3 are the exception: they are never guidelines and hold even when breaking them would help the work.

No agent, job or runner step may weaken, remove or work around these rules.

## Guidelines (see core rule 4)

- **Start here.** [HANDOFF.md](HANDOFF.md) lists what is open; [docs/README.md](docs/README.md) links the rest. How the code fits together is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
- **Worktrees.** Work in your own worktree (`git worktree add ../Worktrees/Game/<task> -b <agent>/<task>`), so you don't collide with other sessions or the runner. Land on local `main` when the work is checked.
- **Checking.** Run whatever check fits the change: `python scripts/verify.py check`, the tests you touched, the game itself. For visible changes a screenshot helps ([scripts/capture-visual.py](scripts/capture-visual.py)); for behavior, a story run (`sim_cli --stories`). Don't hide a failure you caused.
- **Commits.** A subject that says what changed, in plain words; a body on why and how it was checked.
