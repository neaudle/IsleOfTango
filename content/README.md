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
[identity]     # name, age, body (body key), role
[place]        # home, job (room keys)
[personality]  # social, duty, community, trust, likes, dislikes
[story]        # task, goal, history, memory
[relations]    # friend (resident key)
[craft]        # skill, specialties (keys), hours (hour keys)
[machine]      # optional: an Icon's platform
```

## References and order

Things refer to each other by `key`, never by position. Keys are unique within a kind. The loader turns keys into the indices the simulation uses.

Those indices (persistent ids) come from the order of file names within a kind, so every file is `NNNN-key.toml`. Give a new thing the next number; leave existing numbers alone, even when the new thing belongs to an earlier district, because renumbering changes every id after it. The folder a file sits in does not affect order.

Update `VILLAGE` in [lib.rs](../crates/sim_core/src/lib.rs) when growing the standard roster. To check that the shipped tree assembles, run from the repository root:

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
