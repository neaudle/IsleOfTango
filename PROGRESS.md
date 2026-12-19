# Progress index

- For current behavior and limitations, see [FEATURES.md](docs/FEATURES.md).
- For open work and current agent ownership, see [HANDOFF.md](HANDOFF.md).
- For timings, test tiers and reproduction commands, see [BUILD.md](docs/BUILD.md).
- For past experiments, measurements, and the original work log, use `git show c6bfd4b:PROGRESS.md`. Do not treat its old branches or next steps as current assignments.

## Homes in rows along streets (village-homes-line-streets)

- All 25 private ground-floor homes in `content/rooms/reach/` and all 9 in `content/rooms/bay/` have moved. No public building, workplace, harbour, cooperative, kelp shed or ferry has moved. The two lofts stay above their halls.
- The streets are the civic paths the router already lays (`walk/roads.rs`). I worked them out by hand from the unchanged civic rooms:
  - Kettle Reach main street: harbour (40, 370) to the square at (260.6, 280).
  - Side street 1: south from the square to the hall yard.
  - Side street 2: east from the square to the workshop door.
  - Lantern Bay main street: ferry landing (20040, 370) to the pier walk.
- Homes sit in rows on both sides of these streets. They stand 8 m apart edge to edge and 8 m back from the middle of the street. The four large annexes (Perch, Apron, Dock, Vault) stand 6 m back. Every house is set back far enough that it never blocks a civic path, so the street lines stay where they were.
- New optional room field `face = [x, y]` (`content.rs`, used in `walk.rs::build_walks`). It is a point the door looks toward, so each home faces its street. Without it, a door still faces the parent room.
- Parents changed:
  - Reach homes now open onto the market walk (`reach-market-walk`), whose network holds all three streets.
  - Tern opens onto the harbour (`reach-harbor`). Eva Holt works at the harbour. Tern's own footpath to the harbour is household path only, about 150 m long. This keeps the seed-42 trail tests in `walk/roads.rs` valid: they walk people[0] from home to the parent and expect every section to be a trail, not a road.
  - Bay homes now open onto the pier walk (`bay-pier-walk`).
- New test: `layout::tests::homes_line_streets`.
- Expected values changed in other tests: none. I could not run any command in this job, so no test has been run, including the new one. Tests to check first, because the result depends on where homes are or how far people walk:
  - `walk::roads::tests::*`, which uses people[0]'s home route.
  - `walk::tests::reversible_portals` and `home_beds_are_unique_and_survive_restore`.
  - The seed-42 run tests: `tests::month`, `island_roster`, `outposts` month and the `affairs` month.
  - The sim_doctor and sim_cli story tests.
- Any value that moves must be listed here with its reason. The hunger bounds in `month` and `island_roster` must not be changed (see HANDOFF.md).
- No preview capture of the new layout has been taken yet. That evidence is still owed.

## Weather web (storms.rs)

- `sim_core::storms`: gales and cold snaps as a pure function of seed and clock (`spell_in/at/ahead`, `Sim::spell`, `Sim::spell_forecast`); `weather_at` folds them into wind, rain and cold, so ferry bulletins, errands and harvest `rough_seas` react for free.
- `storm_day` (daily): forecast heard and acted on (`weather/forecast, secure, check_on, stock_up, batten`), the break (`damage` to roads/trails, `battered` boats, `spoiled` harvest, `shelter`, storm `health/ill`), the morning after (`aftermath`, `mutual_aid`).
- decide.rs: `Foreboding` bias (stay in during a spell, stock up and talk before one) and `Stormwatch` provider (call at a vulnerable neighbour's door).
- Left: buildings take no damage yet; storm repair is only the existing road-patch work (no boat/building repair jobs); stocking up is an event + errand nudge, not real larder purchases; ferry cancellation relies on the wind bump, not an explicit sailing ban; sim_preview shows nothing; no doctor metrics.

## Living history (M7 start)

`sim_core::history` gives the island a memory, saved with `State.history`: every logged event is weighed by its structured system/kind/outcome (`Mark::of`); notable ones become `Moment`s on the place, the people, made things and the island chronicle. Places hold a fading standing, a reputation word and a unique earned nickname; residents hold their own unfading feeling per place; pairs tally a shared past; finished seasons earn a name. `Sim::island_chronicle`, `Sim::tell` and `narrative::lore` tell it (CLI `--chronicle`/`--stories`). The `history` bias (`Lore` in `decide.rs`) sways free-time choices by island standing and personal feeling. Left: weights are untuned (standings skew negative because trouble is logged far more than joy), no tests, road/first-repair moments need a dedicated event kind, object moments only cover postcards and workshop pieces, and the viewer does not show nicknames yet.
