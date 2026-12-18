# Requirements ledger

Source of truth for items is [WANTED.md](WANTED.md) (one checkbox = one requirement, id `W<area>.<n>` by order within the area). This page tracks status by area and by workstream. A checkbox stays open until the full item is met, tested and on main; "first version" notes record partial work. Recomputed 18 December 2026 at the commit that introduced this file.

## Status summary

- Identified requirements: 805 open checkboxes in 36 areas; 0 complete and integrated (no box is ticked).
- Partially implemented (carry a "first version" note): 40. Unimplemented: 765.
- Verified, awaiting integration: the two workstreams marked in the table below (branch `claude/backlog-sweep`).
- Assigned to other active agents: none found; the 20-odd sibling worktrees and branches are archived or merged work, listed under Branch triage.
- Pending comprehensive verification: `full` on main after this batch lands (see HANDOFF.md).
- Externally blocked: none.

## By area

| Area | Open | With a first version |
| --- | --- | --- |
| 1. Geography and terrain | 18 | 5 |
| 2. Weather and climate | 18 | 12 |
| 3. Ecology | 21 | 0 |
| 4. Settlement generation | 18 | 1 |
| 5. Buildings and interiors | 22 | 0 |
| 6. Physical objects and materials | 25 | 0 |
| 7. Inventory and containment | 22 | 0 |
| 8. Character embodiment | 24 | 0 |
| 9. Physical interactions | 24 | 0 |
| 10. Character cognition and decision-making | 25 | 0 |
| 11. Memory and knowledge | 20 | 0 |
| 12. Emotions and psychology | 18 | 0 |
| 13. Relationships and social behavior | 29 | 0 |
| 14. Communication and information | 22 | 0 |
| 15. Domestic life | 20 | 0 |
| 16. Skills, hobbies, and personal projects | 33 | 0 |
| 17. Crafting and manufacturing | 25 | 0 |
| 18. Food systems | 24 | 0 |
| 19. Economy and commerce | 26 | 0 |
| 20. Occupations and workplaces | 22 | 0 |
| 21. Transportation and logistics | 29 | 1 |
| 22. Utilities and infrastructure | 30 | 0 |
| 23. Healthcare and emergency services | 17 | 0 |
| 24. Governance and institutions | 22 | 0 |
| 25. Culture and community | 20 | 0 |
| 26. Terminal Tango-specific systems | 19 | 0 |
| 27. History and persistent world development | 20 | 1 |
| 28. Emergent storytelling | 17 | 0 |
| 29. Visualization and rendering | 28 | 13 |
| 30. Observer interface | 28 | 7 |
| 31. Audio and ambience | 14 | 0 |
| 32. Optional player interaction | 14 | 0 |
| 33. Simulation experimentation | 25 | 0 |
| 34. Simulation architecture and performance | 26 | 0 |
| 35. Content creation and extensibility | 19 | 0 |
| 36. Autonomous development infrastructure | 21 | 0 |

## Workstreams (requirement groups worked this assignment)

| Id | Group | WANTED areas | Status | Evidence |
| --- | --- | --- | --- | --- |
| WS-1 | Shared hardship: residents turned back together by a gale bond (wishlist decision 2) | 13, 25, 2 | verified, awaiting integration | commit from 39f015e; seed 42, 60 days: 427 turn-backs, 929 bonding pairs; smoke 183 pass |
| WS-2 | Bulletin governs sea outings and sea-resource work, not only ferry legs | 2, 21, 10 | verified, awaiting integration | `forecast::bulletin_warns_of_sea`, test `a_bulletin_that_expects_high_seas_...`; smoke 183 pass; only residents who heard the bulletin stay ashore |
| WS-3 | Station lamp supply (cline/continuous ce6356b, 719163c) | 22, 26 | partially implemented on a branch; conflicts with main's forecast/events | cherry-pick conflicts in forecast.rs and events.rs; port by hand |
| WS-4 | Errands that bring home finds as gifts (claude/backlog 2338f73) | 13, 16 | WIP, uncompiled; unverified | needs port and tests |
| WS-5 | Packed lunch varies by person, companions on errands | 18, 16 | unimplemented (HANDOFF decisions 2, 3) | next |
| WS-6 | Preview playtest bugs and Aleutian relief from NOAA DEM | 1, 29 | open (HANDOFF 17 Dec) | unverified visually |
| WS-7 | Named features from Unangax/Alutiiq words | 1, 25 | unimplemented (decision 6), needs sourced words | |
| WS-8 | Economy: calibrate wages, ownership, repair as social work | 19, 17 | partial, uncalibrated | HANDOFF 17 Dec |

## Branch triage

Merged or ancestors of main: most of the 13 tips listed in HANDOFF. Unique unmerged work: `claude/shared-hardship` (now WS-1), `cline/continuous-20261217` (WS-3), `claude/backlog` (WS-4), `claude/archipelago` (protected, superseded by sites module), `seafaring` (WIP, overlaps vessels already on main). Archived worktrees under `C:\Users\you\IsleOfTango-archive-*` are not active agents.

## Honest scope note

805 wishlist items span a full life-simulation; they cannot be completed in one session. The assignment's completion gate is therefore not met: the remaining items are actionable and unassigned. Work proceeds by workstream; each integrated batch recomputes the counts above.
