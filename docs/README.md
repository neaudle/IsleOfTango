# Documentation map

Read only the sources relevant to the task. Source code and tests define current behavior; this documentation records intent, setting, decisions and verified evidence.

## Authority

- [WORLD.md](WORLD.md): current setting and simulation-specific inventions. Project Bible v073 supersedes older setting details.
- [BRIEF.md](BRIEF.md): preserved original specification and historical requirements, not a current implementation checklist.
- Implementation docs describe current behavior but defer to code and tests when stale.
- [ROADMAP.md](../ROADMAP.md): planned work. [PROGRESS.md](../PROGRESS.md): completed work and measured results.
- [HANDOFF.md](../HANDOFF.md): immediate shared task state. [STATE.md](../.agents/cline/STATE.md) and [BACKLOG.md](../.agents/cline/BACKLOG.md): this agent's continuation state.

- [Objects and chores](OBJECTS.md). [Wanted features](WANTED.md) covers observable goals and example experiments. [Implemented features](FEATURES.md) describes the baseline.

## Read by task

| Task | Start with |
| --- | --- |
| Simulation rules | [ARCHITECTURE.md](ARCHITECTURE.md), [SIMULATION.md](SIMULATION.md), then the relevant `crates/sim_core/src` module and tests |
| World content or geography | [WORLD.md](WORLD.md), [SPATIAL_MODEL.md](SPATIAL_MODEL.md), then [content index](../content/README.md) and `crates/sim_core/src/layout.rs` |
| Preview or inspector | [ARCHITECTURE.md](ARCHITECTURE.md), [VISUAL.md](VISUAL.md) (ledger, style guide), [ASSETS.md](ASSETS.md), then the relevant crate |
| Build, test or verification speed | [BUILD.md](BUILD.md), then `scripts/verify.py` |
| Performance or scaling | [PERFORMANCE.md](PERFORMANCE.md) and the matching file in `benchmarks/` |
| Feature status | [FEATURES.md](FEATURES.md); verify consequential claims against code or tests |
| Food, meals and hunger | [SIMULATION.md](SIMULATION.md), `crates/sim_core/src/{actions,planning,inventory}.rs`, then the [packing-window](investigations/hunger-2026-12-17.md) and [counter-alongside](investigations/hunger-counter-2026-12-17.md) hunger investigations |
| Social life (quarrels, news, friendships) | [SOCIAL.md](SOCIAL.md), then `crates/sim_core/src/{affairs,social}.rs` |
| Architectural decisions | [decisions/](decisions/) |
| Continuing work | [HANDOFF.md](../HANDOFF.md), [AGENTS.md](../AGENTS.md), then [STATE.md](../.agents/cline/STATE.md) |

Avoid copying implementation detail between these files. Put each detail in its owning reference and link to it from summaries.
