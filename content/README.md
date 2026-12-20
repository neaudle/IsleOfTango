# Editing the island

The island is a tree of small files, one thing per file. [`build.rs`](../crates/sim_core/build.rs) embeds the TOML at compile time. The [loader](../crates/sim_core/src/layout/tree.rs) uses each file’s folder to decide what it contains. After adding or editing content, rebuild so the change is included. The loader rejects unknown folders, duplicate keys, and references to missing keys.

| Directory | One file is | Notes |
| --- | --- | --- |
| `world/world.toml` | the island: place, size, climate, population | the only file with several things in it |
| `world/settlements/` | a settlement | names its centre, gathering, trail and shore rooms and its counters by key |
| `world/landmarks/` | a point landmark | resources point at one with `site` |
| `bodies/` | a body kind (physiology) | residents point at one with `body` |
| `items/{meals,tools,clothing}/` | an item | the subfolder is for people; `category` decides |
| `containers/{storage,personal}/` | a cabinet, pantry, bag | `location` is a room key, `owner` a resident key |
| `resources/{natural,manufactured}/` | a harvestable stock | `site` is a landmark key, `work` and `destination` room keys |
| `recipes/<workplace>/` | a recipe | inputs name resources, `output` an item, `container` a container |
| `services/` | a dining counter and its menu | `location` is a room key, `meals` item keys |
| `craft/duties/` | a kind of shift at a workplace | `room` is a workplace key; `stance` is `bench`, `counter`, `desk`, `rounds` or `carry`; `minutes`, `effort` (strain, 100 is ordinary), optional `roles`, `from`, `until`. Keep each workplace's mean near 100 minutes or the month's routine spread moves |
| `craft/errands/` | a small adventure or off-work task | `venue` is a kind of room (`gather`, `center`, `shop`, `market`, `trail`, `shore`, `outing`) or `home`; `domain` a skill family; `minutes`, `mood`, `indoor`; `line` and `thin` are how it reads when it went well or came to nothing; optional `low_tide`, `storm`, `novel`, `weight` (`social`, `duty`, `community`), `from`. A resident takes at most one a day |
| `craft/hobbies/`, `hours/`, `specialties/`, `skill-families/` | a pastime, a working hour, a learnable specialty, a skill family | residents name a pastime in `likes` |
| `rooms/<town>/` | a room | `parent` is a room key |
| `people/<town>/` | a resident | see below |

## Residents

A resident file groups what is about them, so personality can be read or retuned apart from the rest. The sections are flattened on load:

```toml
key = "eva-holt"
[identity]     # name, age, role, body (body key for founders and Icons)
[place]        # home, job (room keys)
[personality]  # social, duty, community, trust, likes, dislikes
[story]        # task, goal, history, memory
[relations]    # friend (resident key)
[craft]        # skill, specialties (keys), hours (hour keys)
[family]       # optional: parents and caregivers (arrays of resident keys)
[machine]      # optional: an Icon's platform
```

A resident with no known biological parents has an authored body. With one
known parent, the resident inherits that parent's body plan and natural tone.
With two, even resident IDs follow the lower parent ID and odd IDs follow the
higher one. This keeps a single body plan in mixed-species families and passes
down a compatible tone from the same line. Biological parents must be older
than their child. Icons and caregivers contribute no inherited traits.
Earlier saves keep the bodies they recorded, with empty links where the save
has no family records.

## References and order

Things refer to each other by `key`, never by position. Keys are unique within a kind. The loader turns keys into the indices the simulation uses.

Those indices (persistent ids) come from the order of file names within a kind, so every file is `NNNN-key.toml`. Give a new thing the next number; leave existing numbers alone, even when the new thing belongs to an earlier district, because renumbering changes every id after it. The folder a file sits in does not affect order.

### What the number prefix means

The `NNNN` prefix is a sort order, not an id that is read anywhere. The loader sorts all files of one kind (the rows of the table above: every file under `items/`, every file under `rooms/`, and so on) by numeric filename prefix and then filename, ignoring the folder, and gives each thing its position in that list. A thing's id is therefore its position, which the number fixes. Because the whole file name is compared, two files with the same number still sort by the rest of the name (`0157-a…` before `0157-b…`), so a shared number does not break loading, but the order then depends on the name instead of the number.

The rules:

- **Within one folder, every number is used once.** The test `content_number_prefixes_are_unique_within_each_folder` in [tree.rs](../crates/sim_core/src/layout/tree.rs) fails, naming both files, when two files in one folder share a number. This usually means a file was copied and its number was not changed.
- **Within one kind, use the next free number across all its folders.** For example, a new item takes the next number after the highest one in any `items/` subfolder, a new room the next after the highest in any `rooms/<town>/`, and a new recipe the next after the highest in any `recipes/<workplace>/`. Numbers start again from `0000` for each kind. Rooms `9990` to `9999` are a fixed block that keeps older positions: `rooms/reach/` holds `9990-reach-prep-room` and `9991-reach-repair-room`, and `rooms/bay/` holds the doorsteps `9992` to `9998` and `9999-bay-council-bedroom`. A new room appends after the highest prefix, which is above 10000. Never use a number inside the `9990` to `9999` block.
- **Never renumber or rename existing files to tidy up**: that changes the load order, the ids and so the simulation results.

Known overlaps that were there before this rule and are kept on purpose: `items/equipment/` and `items/trinkets/` both use 0157 to 0161, and `items/supplies/` and `items/trinkets/` both use 0162 and 0163. They load in a fixed order (by the name after the number), and renaming them would shift item ids, so they stay. Do not add new ones.

The default simulation contains the curated roster and two additional civilians per curated resident. Update `VILLAGE` in [lib.rs](../crates/sim_core/src/lib.rs) if the number of authored profiles changes; `ISLAND` (the default playable roster) follows from it. Tests use the curated `VILLAGE` fixture; [population.rs](../crates/sim_core/src/population.rs) fits the new households into each settlement without adding Icons. To check that the shipped tree assembles, run from the repository root:

```sh
python scripts/verify.py unit -p sim_core the_shipped_tree_assembles
```

Use the [verification guide](../docs/BUILD.md) to choose checks for behavior changes. For structural edits, compare fresh seed-42 month saves before and after. See [world constraints](../docs/WORLD.md) before adding setting details.

## Tool components

Singleton tools may declare `[[components]]` with a name, `abilities` (inline tables with `kind = "harvest"` or `"carry"` and positive `value`) and `faults` (a name and `at_uses` threshold). At or below the threshold that component stops contributing abilities; base `harvest_bonus` and `carry_kg` still apply. Faults derive from the tool remaining uses and cannot yet be repaired separately. Components are currently restricted to tools.
## Stations and islands

An outlying settlement needs an entry in `world/settlements/`, two meal counters in `services/`, rooms under `rooms/<key>/`, residents under `people/<key>/`, and duties for its workplaces.

- **Station reached on foot:** Give the centre room `portal = "trail"` and set `parent` to a room in the town the trail starts from. If you omit `trail`, [`outposts.rs`](../crates/sim_core/src/outposts.rs) uses the regional road between the settlements. A landmark within 1,500 m of the station’s centre belongs to the station, and expedition work at that landmark ends there.
- **Settlement reached by ferry:** Give the landing room `portal = "ferry"` and set `parent` to a room on the home shore. For example, use `ferry = { capacity = 8, max_wind_kmh = 48, fog_delay_minutes = 15, minutes = 24 }` for Kittiwake’s service. `minutes` is the clear-weather crossing time and defaults to 36.
