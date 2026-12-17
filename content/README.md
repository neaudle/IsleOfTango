# Editing the island

[VILLAGE_TOML](../crates/sim_core/src/layout.rs) lists the files in load order. Cargo embeds them at compile time. New simulations validate the combined document through `Content::parse`. Saved games carry their own content.

| Edit | File | References to check |
| --- | --- | --- |
| Geography, climate, settlements | [island](island.toml) | Landmark indices, settlement keys and named counters |
| Physiology | [bodies](bodies.toml) | Resident body indices |
| Meals, equipment, bags, cabinets | [items](items.toml) | Workplace keys, owner IDs and storage locations |
| Trades, skills and pastimes | [craft](craft.toml) | Skill family keys, work keys, room kinds, and the `skill` and `likes` lines of residents |
| Harvest and crafting | [production](production.toml) | Site and work indices, keyed destinations and recipe inputs |
| Dining capacity and menus | [services](services.toml) | Room and meal keys |
| Rooms | [Kettle Reach](rooms/reach.toml) 0–39, [Lantern Bay](rooms/bay.toml) 40–61, [wild places](rooms/wild.toml) 62–65 | Parent indices and entrance policy |
| Residents | [Reach](people/reach.toml) 0–41, [Bay](people/bay.toml) 42–49, [Icons](people/icons.toml) 50–53, [Bay continued](people/bay-extension.toml) 54–73 | Home, job and friend indices |

Root fields must come before the first `[[rooms]]` or `[[people]]` table. Keep existing arrays in order. Append new rooms and people after the last entry of their type, even when expanding an earlier district. Update `VILLAGE` in [lib.rs](../crates/sim_core/src/lib.rs) when growing the roster.

Run `cargo test --release -p sim_core --locked`. For structural edits compare fresh seed-42 month saves before and after. See [world constraints](../docs/WORLD.md) before adding setting details.
