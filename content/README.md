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
[identity]     # name, age, role, body (body key for founders and Icons),
               # optional stature (short, middle, tall) and build (narrow, middle, broad)
[place]        # home, job (room keys)
[personality]  # social, duty, community, trust, likes, dislikes
[story]        # task, goal, history, memory
[relations]    # friend (resident key)
[craft]        # skill, specialties (keys), hours (hour keys)
[family]       # optional: parents and caregivers (arrays of resident keys)
[machine]      # optional: an Icon's platform
[style]        # optional: favorite_colour, favorite_fabric, favorite_brand
```

Clothes fit the body, not the species. A garment's `[garment]` table names the
statures and builds its cut fits (empty means any), the largest tail it clears
(`none`, `slender`, `thick`) and whether its hem clears digitigrade heels. The
body plan supplies `tail` and `stance`; the resident file supplies `stature`
and `build` (both `middle` when left out). Residents only wear what fits, and
choose between fitting garments by their `[style]`, their budget, how exposed
their work is and what their friend wears.

A size is its own item: the Ridgeline parka comes in a fitted cut and a broad
cut, each a separate file with its own fit. Only the outfitter (`OUTFITTER` in
`wardrobe.rs`, the Bay Market) keeps a coat rail, one piece of each entry in
`RAIL_OUTERWEAR`. A new garment for sale needs a line there, and a worn model
in `WORN_CUTS` in `sim_preview/src/scene.rs`.

A resident with no known biological parents has an authored body. With one
known parent, the resident inherits that parent's body plan and natural tone.
With two, even resident IDs follow the lower parent ID and odd IDs follow the
higher one. This keeps a single body plan in mixed-species families and passes
down a compatible tone from the same line. Biological parents must be older
than their child. Icons and caregivers contribute no inherited traits.
Earlier saves keep the bodies they recorded, with empty links where the save
has no family records.

## References and order

Use a `key` to refer to something from another file: for example,
`home = "reach-tern"`. Keys must be unique within each kind of content.

### What the number prefix means

When the game loads, it sorts all files of a kind by the number at the
front of the filename. The position in that sorted list becomes the ID used
in saves and replays. The folder is not part of the sort: room files from
different towns all share the same list.

- **Add at the end.** Give a new room the next number after the highest
  number anywhere under `rooms/`. Do the same separately for items, recipes,
  people, and other kinds. New rooms go above the current highest prefix, not
  in the reserved `9990–9999` block.
- **Don't tidy by renumbering.** Changing an existing prefix can move later
  entries to new IDs. Removing a file or changing its sort position also needs
  a save and replay review. Prefer editing the contents when an existing
  entry just needs a correction.
- **Don't add duplicate prefixes.** The loader breaks older ties by the
  rest of the filename. Leave the existing ties between equipment,
  trinkets and supplies alone. The
  `content_number_prefixes_are_unique_within_each_folder` test names clashes
  in one folder; check the other folders in the same kind yourself.

The default simulation contains the curated roster and two additional civilians per curated resident. Update `VILLAGE` in [lib.rs](../crates/sim_core/src/lib.rs) if the number of authored profiles changes; `ISLAND` (the default playable roster) follows from it. Tests use the curated `VILLAGE` fixture; [population.rs](../crates/sim_core/src/population.rs) fits the new households into each settlement without adding Icons. To check that the shipped tree assembles, run from the repository root:

```sh
python scripts/verify.py unit -p sim_core the_shipped_tree_assembles
```

Use the [verification guide](../docs/BUILD.md) to choose checks for behavior changes. If you change how entries are numbered or loaded, send the save and replay comparison to Validation. See [world constraints](../docs/WORLD.md) before adding setting details.

## Tool components

Singleton tools may declare `[[components]]` with a name, `abilities` (inline tables with `kind = "harvest"` or `"carry"` and positive `value`) and `faults` (a name and `at_uses` threshold). At or below the threshold that component stops contributing abilities; base `harvest_bonus` and `carry_kg` still apply. Faults derive from the tool remaining uses and cannot yet be repaired separately. Components are currently restricted to tools.
## Stations and islands

An outlying settlement needs an entry in `world/settlements/`, two meal counters in `services/`, rooms under `rooms/<key>/`, residents under `people/<key>/`, and duties for its workplaces.

Diners walk in from the door along the room's centre line, then along an aisle behind their row of chairs. Keep each service table at least 3.1 m off the centre line (for example `[-5.0, -3.0]`, not `[-3.0, -3.0]`) and keep the rows at least 2.1 m apart. A blocked table stops every scenario from loading, and the error names each service and table to move.

- **Station reached on foot:** Give the centre room `portal = "trail"` and set `parent` to a room in the town the trail starts from. If you omit `trail`, [`outposts.rs`](../crates/sim_core/src/outposts.rs) uses the regional road between the settlements. A landmark within 1,500 m of the station’s centre belongs to the station, and expedition work at that landmark ends there.
- **Settlement reached by ferry:** Give the landing room `portal = "ferry"` and set `parent` to a room on the home shore. For example, use `ferry = { capacity = 8, max_wind_kmh = 48, fog_delay_minutes = 15, minutes = 24 }` for Kittiwake’s service. `minutes` is the clear-weather crossing time and defaults to 36.
