# Development handoff

## 2026-12-17 / Architectural overhaul on main

Objective complete for this pass. The incoming edits are preserved at 93f90be. The clean baseline was c4b3f3c. The temporary baseline worktree is gone. Earlier agent notes are in Git. The previous inventory syntax, berry tool, favor tracking, save migration and monthly hunger blockers have been resolved.

Read [architecture](docs/ARCHITECTURE.md) and [decisions](docs/decisions/0002-state.md) for ownership. A single ordered roster drives all scheduled residents. Scenario changes go through Sim::initial_state and Sim::restore. Consumers read Sim::state and derived views. Events are atomic. One ItemStack owns count and wear. ResourceStock tracks source, gathered and stored kg. The preview shares the site index and road network. Use fresh v3 saves.

[Verification](PROGRESS.md) covers the release build, formatting, 161 passing tests, a full month, a four-worker resume and a 15-person week. Graphical clients were built and tested without interactive inspection.

## Next work

1. In sites.rs, access.rs, actions.rs and production.rs trace a real door-to-site round trip. Currently regional times are estimates, hauling uses shift arithmetic and outposts have no independent resident schedules.
2. Trace a batch of food into a counter and then a meal. Reconcile direct service harvests and daily replenishment with stored ingredients. Keep private knowledge distinct from availability.
3. Profile realistic population growth before changing simulation resolution. Only 74 residents are active. Synthetic benchmarks override capacities. Tool stacks still identify copies by kind and holder. Resource flows and stock are inspectable but a full economy is open.

Keep the broader [wishlist](docs/WANTED.md) open. No canon or authored population expansion was attempted.
2026-12-17 active objective: investigate multiple seeds, develop persistent social stories and readable evidence-linked chronicles, evaluate and commit samples.
Baseline 7/7d generic accepted exchanges, 42/30d fixed pastimes and 19 hunger checks, 91/14d Spindle shellfish deliveries. In progress binding leisure at start and trying peers pastimes in sim_core.
Trial rules in pastimes.rs, social.rs and actions.rs pass 86 core release tests. Next inspect outcomes and expose linked favor histories.
Seed 7 first week Sid adopted gardening after three sessions. Added aid relief and persistent originating favor links plus resume test. Verifying revised behavior.

87 core tests passed including restored project and repayment chains. Next build CLI story selection, run multiple durations, check workspace and commit artifacts.
CLI --stories and --follow now fold sparse event chains. Checking first output for wording, repetitions and missing context.
First reader showed monotonous repayments and disconnected teaching in seed 91 at 90 days. Added one local return visit for public favors after a day. Next link missed connections, teaching and repayments, then rerun.
87 core tests passed with revisits. Linked training and revisit chains in stories.rs. Next inspect 7,30,90,365-day output and run release workspace.
First 365d run seed 42 saw net making spread from Len through Finn to two others, 332 hunger checks. Reader now prioritizes successful returns, varies trial coverage and follows reported closures. Verify reader again.
Workspace built. Doctor monthly test failed peak hunger 629 versus bound 600 at Kettle Reach. Investigate event history and fix before final samples.
SQLite trace showed Eva waiting for the ferry at minutes 28091 and 28260 to eat packed food at home. Prefer local service while visiting. Retest without relaxing bounds.
Unchanged doctor month now passes. Added CLI chunk-independence and causal venue tests. Rerunning workspace.
Release CLI and core tests pass. Current unchanged monthly checks 9 unmet, 90 days seed 91 45, year seed 42 304. Added context from earlier mutual trust losses before assistance. Recheck reader.
164 workspace tests passed before latest user steering. Replace home-only packed meals with eating on site even at service rooms, audit related logic and rerun samples. Also correct disagreement order.
Bound carried meals to selected inventory item at current room, independent of counter seating. Shared item consumption now emits the same payload at completion as direct use. Checking restore, closure evidence and tests.
Portable first run passed 88 core tests, doctor routine entropy 0.75991 missed 0.76. Fixed bag access, display name, and duplicate bag space, added before-shift takeaway and local counter perception. Rerun without changing bounds.
30 days now 355 portable meals, 1 hunger check but variety 0.75695 below bound. Found rest increased fatigue and residents could buy a second lunch before eating theirs. Corrected both, added stock privacy, visiting and bag restore tests.
90 core tests and unchanged doctor month pass. Reader joins a packed serving to later consumption, omitting ambiguous holder changes. Verify samples and full workspace.

166 release tests passed. Verified real cross-town packed lunch #39349 to #40604 seed 7. Year reader found duplicate drumming aliases. Next exclude equivalent trials and regenerate evidence. CLI changes pending commit.
