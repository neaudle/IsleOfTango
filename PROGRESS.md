# Progress index

- For current behavior and limitations, see [FEATURES.md](docs/FEATURES.md).
- For open work and current agent ownership, see [HANDOFF.md](HANDOFF.md).
- For timings, test tiers and reproduction commands, see [BUILD.md](docs/BUILD.md).
- For past experiments, measurements, and the original work log, use `git show c6bfd4b:PROGRESS.md`. Do not treat its old branches or next steps as current assignments.

## Weather web (storms.rs)

- `sim_core::storms`: gales and cold snaps as a pure function of seed and clock (`spell_in/at/ahead`, `Sim::spell`, `Sim::spell_forecast`); `weather_at` folds them into wind, rain and cold, so ferry bulletins, errands and harvest `rough_seas` react for free.
- `storm_day` (daily): forecast heard and acted on (`weather/forecast, secure, check_on, stock_up, batten`), the break (`damage` to roads/trails, `battered` boats, `spoiled` harvest, `shelter`, storm `health/ill`), the morning after (`aftermath`, `mutual_aid`).
- decide.rs: `Foreboding` bias (stay in during a spell, stock up and talk before one) and `Stormwatch` provider (call at a vulnerable neighbour's door).
- Left: buildings take no damage yet; storm repair is only the existing road-patch work (no boat/building repair jobs); stocking up is an event + errand nudge, not real larder purchases; ferry cancellation relies on the wind bump, not an explicit sailing ban; sim_preview shows nothing; no doctor metrics.

## Living history (M7 start)

`sim_core::history` gives the island a memory, saved with `State.history`: every logged event is weighed by its structured system/kind/outcome (`Mark::of`); notable ones become `Moment`s on the place, the people, made things and the island chronicle. Places hold a fading standing, a reputation word and a unique earned nickname; residents hold their own unfading feeling per place; pairs tally a shared past; finished seasons earn a name. `Sim::island_chronicle`, `Sim::tell` and `narrative::lore` tell it (CLI `--chronicle`/`--stories`). The `history` bias (`Lore` in `decide.rs`) sways free-time choices by island standing and personal feeling. Left: weights are untuned (standings skew negative because trouble is logged far more than joy), no tests, road/first-repair moments need a dedicated event kind, object moments only cover postcards and workshop pieces, and the viewer does not show nicknames yet.
