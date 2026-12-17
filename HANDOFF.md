# Development handoff

## Current objective

2026-12-17 Codex on main at 0cc0330. Extracted service observations and sharing into sim_core/src/knowledge.rs. All 40 core tests passed after extraction and the month remained byte-identical (SHA-256 00F8FDC26C2B88AF40475938125D5913391E493AC5344AE8907B6E77B204FC7E). User priority at 30082eb: split content by domain and stable ID range. Full parsed TOML equality passed with tomllib across all 11 files. Core passed 40 tests and the same month hash matched after the content split. Next implement renewable directional favors in social.rs. Baseline locked release core passed 40 tests, month had 3,974 accepted conversations and 725 assists.

## Coordination

Check git status, worktrees and .agents/ before editing. Preserve cline resource-types, tools and sim-doctor records and observability CLI audit claim. Their earlier no-target, roster and CLI failures predate integration. See .agents/agent-{tools,observability,sim-doctor}.md and .agents/cline/. No push requested.

## Current state

74 people in two villages. Keyed resources, multi-input recipes, tool wear, carried items and storage are integrated at 1e52c37. CLI audit and sim_doctor diagnostics are present. Keep simulation authoritative, knowledge private and local inventions separate from canon. See ROADMAP.md and docs/ARCHITECTURE.md.

## Verification

Run cargo test --release --workspace --locked and cargo build --release --workspace --locked. Compare fresh and resumed CLI saves at identical minutes. Use a separate directory for preview captures.
