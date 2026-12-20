# How the simulation works

[Back to the feature list](FEATURES.md). These notes include observations and limits from earlier builds. “The kernel” means the part of the simulation that decides what residents do and keeps the island’s state.

## Simulation kernel

On days 0–4, residents give work extra weight during the hours named in their
`[craft]` section. The default day runs from 08:00 to 16:00. The bakery,
fishing crews and early cafe staff start at 04:30 and finish at 11:00.
The later cafe cook works the day shift. Lighthouse keepers and the signal
engineer work from 19:00 through midnight until 03:00. Days 5 and 6 are
free from the shift bonus, and chores can start at 09:00. These windows
affect choices. They do not force attendance or interrupt a duty in progress.

- Every resident keeps the same ID for the whole game, and the order in which residents act comes from the seed, so the same seed always plays out the same way.
- Three kinds of resident live on the island: ordinary people (biological residents), people whose minds were designed (engineered "sophonts"), and Icons, who are autonomous persons and not people in the biological sense (they do not sleep or eat meals; see "Icons" under Social behavior).
- Each resident has daily needs: hunger, tiredness, strain, wanting company, and keeping warm or cool.
- Residents sleep, work, rest, eat, travel, spend free time, visit each other and talk.
- Each resident scores their options and takes the best one. Travel is split into legs from place to place. When two residents want the same thing at once, the same one always wins.
- A meal or a trip is shared by the residents who take part in it. Seats and places are held ahead for them. When a saved game is loaded, the game works out again who is in which room from the saved end times.
- A resident at the Lantern Bay depot can send a physical postcard with a different
  resident already carrying a station part to Storm Cape Light. The carrier keeps
  the card until they arrive at the station store with the named keeper present and
  awake. The delivery event identifies the sender, carrier, keeper and card serial.
- Weather changes with the seasons. The game can tell you the temperature, wind, fog and rain at any time.
- In Preview, foggy and wet hours bring world-space cloud: a cap on Needle Peak that leans downwind and a broken deck over the island, both drifting with the wind. Winter's cold air lowers the cloud base so the cap hides most of the mountain, while in summer only the summit is hidden. Clear hours have no cloud. `--clouds off|low|high` sets the quality (`sim_preview/src/clouds.rs`).
- Sunrise, sunset, twilight and the phase of the moon follow the island's latitude (`sky.rs`).
- The tide rises and falls twice a day. It swings wider at new and full moon (spring tides) and narrower between (neap tides). The game says when the flats are bare, and gives wave height and sea state from the wind (`tides.rs`).
- The game tells rain from snow, and gives snow depth, ground frost, humidity and how far you can see, all depending on height above the sea (`conditions.rs`).
- Weather forecasts cover a stretch of time, and the further ahead they look, the less sure they are (`forecast.rs`).
- Each place has a wind direction, and hills shelter some spots or leave them open to the wind (`wind.rs`).
- Skill families built by the work and leisure a resident actually does, with
  self-efficacy, interest, rust and a night's settling.
- Authored leisure activities with their own venues, indoor hours and appeal to
  the body, taken up in the hours the day leaves over.
- Food sources that can be eaten grow back with the seasons, and only a limited amount can be taken from each one.
- Fish and wild plants gathered from the island go to the local meal counters.
- Every material is labelled with where it came from: made, or recovered.
- Food that is harvested goes to the meal counters written into the content.
- Materials that are not food are kept in stores that remember what they hold and have a size limit.
- Rooms have pantries, and residents have backpacks and bags. Items can be moved in and out up to a size limit, and a saved game keeps them.
- Each resource is defined by name in the content files. There is no upper limit on how many resources can be defined.
- Workplace recipes take several stored materials and make lasting tools. The recipes are written in the content files.
- A recipe has a limit on how much it can make and keeps some stock back for daily use. Tools wear out, and each piece of crafting is logged as an event.
- The content files set out the meals on offer, the items residents carry, and the household and shop containers.
- Items move in and out of pantries, backpacks and shopping bags. The game checks that there is room and that the item belongs to the person.
- The content files set how much water and basalt the island's upkeep needs. It is taken at the turn of each day.
- If the clock jumps ahead by many days, the use and renewal of supplies for all those days is worked out in one go.
- Counters keep a meal reserve and a backup counter takes over if one runs out. Residents pick work with the available supplies in mind.
- Each shift is spent on one authored duty of the resident's workplace (102 across 21 workplaces, `content/craft/duties/`), chosen by role, hour and a seeded roll. The duty sets shift length and strain and logs a `work/duty` event; it does not change what production yields. The preview places workers by stance (bench, desk, front, walking rounds or carrying). Limits: no counters or desks are drawn, and outdoor workplaces keep the old spot.
- Residents who know the current wind bulletin can change their plans before a ferry crossing or an offshore outing. The `weather/heed` event records a choice changed by the forecast.
- Residents are less keen to work when a source has run dry or a store is full.
- Ferries have a set number of seats, and seats are shared between both directions. Strong wind stops a ferry and fog delays it.
- Running the same seed again gives exactly the same island history. A game can be saved as a JSON file, loaded and continued. Loading only accepts saves in the current format, version 3 (`SAVE_VERSION`), which come from this game's own local files and are trusted as they are.
- The command-line tool can keep the island's history in a SQLite database file, and writes it in batches that either all succeed or all fail (`storage.rs`). The game itself keeps only the last 4,096 events in memory (the "event ring"), and older ones drop out of it.
- Each event can name the event that caused it. Events can be filtered, and anyone can look at a public view of the game's state.
- Each resident remembers only a limited number of things. This covers what they have seen, what they believe and how much they trust others.

## Verification

- The release build uses the exact dependency versions that are locked in the project, and there are workflows that run the tests for the whole project.
- Tests check that the same seed gives the same history, and that a saved and resumed game ends up the same as one that was never stopped.
- Tests check the content files, check that saves in the wrong format are turned away, and check that loading a save puts everything back.
- Tests cover dining seats, beds, doors, stairs, who may enter, and how many a ferry can carry.
- Tests cover how resources are sent to counters, how full stores can get, and how supplies run down at the turn of the day.
- Runs of a month and of a year check that the world's basic rules always hold. Further checks replay a run, and benchmarks show how the game copes with more residents.
- World-invariant audit (`sim_core/src/invariants.rs`): `Sim::audit()` returns every broken structural invariant as a `Violation` (families Reference, Placement, Occupancy, Stock, Claim, Resume) instead of panicking; debug builds run it once per simulated day into `Sim::violations()`, `Sim::check()` is its asserting form, and `sim_doctor` lists violations under `invariants` and exits 3 on any. Limits: stackable goods are bounds-checked, not conserved across the whole island; beds and workstations carry no explicit claim to audit; `audit_resume` compares an in-memory restore, the serialized round trip stays in `sim_doctor`.
- Native preview screenshots for visual inspection on supported graphics hardware.

Workplace tools start in local storage. Workers can take them, return them before travel and pass them during accepted help. Exchange and handover events remain separately inspectable. Berry tools and recipes are at the upper meadow. Tool identity is by item kind and holder.

Midnight applies accumulated skill rust before actions finish, including when no resident is due at midnight.

The day turns at minute `day * 1440` exactly: `Sim::advance` stops the clock at each midnight to run the daily systems (street weather, storms, supplies, skills, loans, orders, community, ecology), so their events carry the midnight minute and a run ends in the same state however it is cut into `advance` calls. Before this the daily systems ran at the first minute a resident came due after midnight, or at the caller's `end` when that fell on midnight, so a chunked (audited, previewed) run and an unbroken run disagreed on event times and on deadlines reckoned from the clock (storm illness, order `asked`, overdue loans).

The island map and report share town centres, annex membership and resource sites. Map marker size indicates resource activity. Regional walk times are estimates. Bedtime meal decisions include travel home and to breakfast.

Stored and carried tools use the same item stack and wear rules. The final use retires a tool. Harvest and haul use the same selection logic. The CLI, preview, inspector and doctor read live state through the kernel. Scenario edits happen before initialization.

The doctor bounds hunger over long runs. For each resident it reports peak hunger, the number of samples above the kernel's 430 threshold, and hungry mornings (the time between waking and the first meal). Mornings are bucketed near, middle or far by the kernel's own walk estimate from home to the nearest counter (`Sim::walk_estimate`, read-only). The report states pass or fail for a maximum peak and for the maximum share of hungry mornings, overall and for far homes. Limits: the result is sampled on the doctor's grid, the default bounds are a first yardstick rather than tuned values, and the buckets are the village's own thirds. See [DOCTOR.md](DOCTOR.md#hunger-at-year-scale).
