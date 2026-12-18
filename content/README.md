# Editing the island

The island is a tree of small files, one thing per file. `crates/sim_core/build.rs` embeds every `.toml` under `content/` at compile time and [the loader](../crates/sim_core/src/layout/tree.rs) gathers them by the directory they sit in. Nothing lists the files: add, move or delete one and rebuild. A file in a directory the loader does not know, a duplicate key, or a reference to a key that does not exist stops the build of the world with the file named.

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

Update `VILLAGE` in [lib.rs](../crates/sim_core/src/lib.rs) when growing the roster. Run `cargo test --release -p sim_core --locked`. For structural edits compare fresh seed-42 month saves before and after. See [world constraints](../docs/WORLD.md) before adding setting details.

## Tool components

Singleton tools may declare `[[components]]` with a name, `abilities` (inline tables with `kind = "harvest"` or `"carry"` and positive `value`) and `faults` (a name and `at_uses` threshold). At or below the threshold that component stops contributing abilities; base `harvest_bonus` and `carry_kg` still apply. Faults derive from the tool remaining uses and cannot yet be repaired separately. Components are currently restricted to tools.
## Stations and islands

A settlement away from the villages is still a settlement: its own `world/settlements/` file, two counters in `services/`, rooms under `rooms/<key>/`, residents under `people/<key>/` and duties for its workplaces. It is entered one of two ways. A **station** on this island has a centre room with `portal = "trail"` whose `parent` is a room of the town it is walked from; leave `trail` out and the kernel lays the road between the two settlements as its path (`outposts.rs`). An **island** has a room with `portal = "ferry"` whose parent is a room on the home shore; `ferry = { capacity, max_wind_kmh, fog_delay_minutes, minutes }` where `minutes` is the clear-weather crossing (36 when left out). A landmark within 1,500 m of a station's centre belongs to it and its expedition work ends at the station. Raise `VILLAGE` in `lib.rs` for new residents.
