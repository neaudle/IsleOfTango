# Development handoff

## Current objective
Continue observable living-world development. User prioritized roads, trail formation and maintenance. The deduplicated master list is in docs/WANTED.md with eight milestones in ROADMAP.md. Leave the concurrent docs/FEATURES.md edit alone. No push.

## 2026-12-17 / Completed
Counter accounting, spring catchments, shared approaches and road maintenance. See PROGRESS.md, docs/ARCHITECTURE.md and docs/RESEARCH.md. Inspect via target/release/sim_preview.exe 42 --minute 21000 --capture-roads or the Roads toggle. Core files include walk/roads.rs, actions.rs, production.rs and persistence.rs. Preview uses scene.rs, panel.rs and bridge.rs.

## Verification and next steps
Isolated release build and 121 tests passed, plus three seed months, year and byte-identical parallel continuation. Concurrent uncommitted skills work in the shared tree failed cargo check with 26 errors including duplicate mood_of. Preserve its edits, .agents and docs/FEATURES.md. Recheck status and coordinate before integration. Check independent daily rain versus the pending precip flag.

All three seeds converged on 172 trail sections. Next investigate routing around damaged links and new shortcuts beyond fixed hubs. The seed 42 year run exhausted stored steel and 70 sections reached maximum wear. Compare labor-only grading against patching and procurement. Local survey ground remains flat. Global counter preference remains.
Commit 9c6c331 source, manifests and content match the isolated release tree. Shared compile recheck still has 26 concurrent errors. Corrected checklist and roadmap UTF-8 separators and verified all 36 area links and 805 unique entries.
