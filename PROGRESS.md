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
