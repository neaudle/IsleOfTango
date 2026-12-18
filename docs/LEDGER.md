# Requirements ledger

Source of truth for items is [WANTED.md](WANTED.md) (one checkbox = one requirement, id `W<area>.<n>` by order within the area). This page tracks status by area and by workstream. A checkbox stays open until the full item is met, tested and on main; "first version" notes record partial work. Recomputed 18 December 2026 at the commit that introduced this file.

## Status summary

- Identified requirements: 805 open checkboxes in 36 areas; 0 complete and integrated (no box is ticked).
- Partially implemented (carry a "first version" note): 40. Unimplemented: 765.
- Verified, awaiting integration: none.
- Assigned to other active agents: none found; the 20-odd sibling worktrees and branches are archived or merged work, listed under Branch triage.
- Comprehensive verification: `full` passed (143 s, replay check included) on ed5be42, which is on main.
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
| WS-1 | Shared hardship: residents turned back together by a gale bond (wishlist decision 2) | 13, 25, 2 | complete and integrated (ed5be42) | commit from 39f015e; seed 42, 60 days: 427 turn-backs, 929 bonding pairs; smoke 183 pass |
| WS-2 | Bulletin governs sea outings and sea-resource work, not only ferry legs | 2, 21, 10 | complete and integrated (ed5be42) | `forecast::bulletin_warns_of_sea`, test `a_bulletin_that_expects_high_seas_...`; smoke 183 pass; only residents who heard the bulletin stay ashore |
| WS-3 | Station lamp supply: keeper carries a spare lamp over the cape when the light runs out; duties spend lamps | 22, 26 | complete and integrated (this commit); integration pass | supply.rs tests; island unmet meals unchanged across seeds 5,7,11,42 |
| WS-4 | Errands that bring home finds as gifts (claude/backlog 2338f73) | 13, 16 | WIP, uncompiled; unverified | needs port and tests |
| WS-5 | Packed lunch varies by person, companions on errands | 18, 16 | unimplemented (HANDOFF decisions 2, 3) | next |
| WS-6 | Preview playtest bugs and Aleutian relief from NOAA DEM | 1, 29 | open (HANDOFF 17 Dec) | unverified visually |
| WS-7 | Named features from Unangax/Alutiiq words | 1, 25 | unimplemented (decision 6), needs sourced words | |
| WS-8 | Economy: calibrate wages, ownership, repair as social work | 19, 17 | partial, uncalibrated | HANDOFF 17 Dec |

## Branch triage

Merged or ancestors of main: most of the 13 tips listed in HANDOFF. Unique unmerged work: `claude/shared-hardship` (now WS-1), `cline/continuous-20261217` (WS-3), `claude/backlog` (WS-4), `claude/archipelago` (protected, superseded by sites module), `seafaring` (WIP, overlaps vessels already on main). Archived worktrees under `C:\Users\you\IsleOfTango-archive-*` are not active agents.

## Honest scope note

805 wishlist items span a full life-simulation; they cannot be completed in one session. The assignment's completion gate is therefore not met: the remaining items are actionable and unassigned. Work proceeds by workstream; each integrated batch recomputes the counts above.

## Feature tally (user's completion rule: ten interesting features integrated)

1 shared-hardship bonding at the ferry; 2 bulletin governs sea outings and sea work; 3 lighthouse lamp supply; 4 errand finds and gifts; 5 drifting bulletin news and residents who ignore it; 6 weather slows walking; 7 lunch habits by person; 8 chronicle stories for finds, gifts and strandings; 9 sea turn-backs bond crews; 10 a lit lighthouse halves ferry fog delay. Evidence per feature is in [FEATURES.md](FEATURES.md); `integration` passed on the final tree.

### Second batch (community life, branch claude/finds)

11 weather moods; 12 birthdays; 13 birthday and feast keepsake gifts; 14 feast evenings that gather towns and make acquaintances; 15 tales of finds that stir interest; 16 crew pride in a kept light; 17 keepsakes cheer a rest at home; 18 colds that keep people in; 19 colds that go round a household or workplace; 20 neighbours bringing a meal or keepsake to the ill; 21 recovery; 22 first autumn gale and first summer fog; 23 moonlit evenings draw people out; 24 storm nights fill the hall; 25-27 chronicle stories for birthdays and feasts, colds and care, season firsts and tales. Evidence in FEATURES.md; `integration` passed.
