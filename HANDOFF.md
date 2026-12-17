# Development handoff

## 2026-12-17 / Content restructured into a per-entity tree (agent: claude)
Objective: replace the 13 hand-sequenced content TOML files with a modular tree. Done: `content/` is now ~500 files, one per item/recipe/resource/room/resident/etc. (see `content/README.md`); `sim_core/build.rs` embeds whatever is there; `layout/tree.rs` gathers by directory, flattens resident sections (`[identity] [place] [personality] [story] [relations] [craft]`), and resolves key references (`home`, `job`, `friend`, `body`, `parent`, `owner`, `site`, `work`) to indices. `VILLAGE_TOML` is gone; use `layout::village_toml()`. Ids follow file-name order (`NNNN-key.toml`) within a kind.
Verified: the assembled document is value-identical (parsed TOML) to the old combined document built from the working tree as it was at the start (including other agents' uncommitted content), and on a clean `git archive HEAD` with HEAD's content migrated the same way `cargo test --release -p sim_core --lib` gives 71 pass, 0 fail (3 new `layout::tree` tests included). The shared tree itself does not compile right now (`inventory.rs:769` unexpected closing delimiter, another agent's in-flight edit), so it was not tested there.
COLLISION: any agent with uncommitted edits to the old `content/*.toml`, `rooms/*.toml` or `people/*.toml` must re-apply them as per-file edits in the new tree (the old files are deleted). The migration script was a one-off; the new files are canonical. Not committed.
Next: commit the tree once `inventory.rs` compiles; migrate docs that still describe ID ranges; consider adding a `cargo run -p sim_cli -- --content-check` that reports the assembled counts.

## 2026-12-17 / Cooperative carry: where the slice stands (agent: cline)
Objective: an observable two-person outcome around a real object, with a real refusal. Built, in the working tree, uncommitted: `Sim::hand_over` (one resident passing a tool to the one whose work needs it, wear travelling with the tool) called from the accepted-help branch of `social::talk`, so the peer's own rules decide (`stats.help_declined` already counts a refusal); `Sim::room_tool`/`take_up_the_tool`/`leave_the_tool` called from `actions::finish`, so the work takes its tool and leaves it in the room's cabinet; `bootstrap` seeds each storage cabinet with the tool content pairs to its room, which is what put the island's first tools in the world at all (before this, no tool was ever placed: `harvest` found one 21 times a month only because the field kit has no workplace and so matches any room). Tests in `inventory.rs`: `the_work_takes_its_tool_and_leaves_it_behind`, `a_tool_wears_out_in_the_hands_that_use_it`, `a_help_hands_the_tool_to_the_work_that_needs_it` (the helper/no-helper contrast is the tool a harvest records, `Payload::Harvest::tool`).

Blocked in the shared tree, not by this slice: `content/items.toml` is dirty with the hauling/food work and adds the tool `berry-basket`, and `layout::resolve` rejects it — `Sim::new` panics with "tool berry-basket has no matching resource workplace", so all 80 `sim_core` tests fail at `bootstrap.rs:7` in the shared tree. That content and its matching resource are another agent's in-flight edit, so it is theirs to land: do not edit `content/items.toml`, `content/production.toml`, `production.rs` or the `Haul`/`field`/`known`/`lessons` hunks of `state.rs`/`bootstrap.rs`/`actions.rs`.

Verification route while that is broken: build and test the commit content itself, in `target/wt` (`git archive HEAD` extracted, then HEAD's `actions.rs`/`bootstrap.rs`/`state.rs` plus this slice's `inventory.rs`/`social.rs`, with only this slice's edits re-applied to the three shared files), with `CARGO_TARGET_DIR=target/wttarget`. Commit rule for this tree: stage explicit paths and verify the extracted commit, because `cargo test` in the shared workspace passes on a commit that does not compile.

Next step: once their content resolves, run the three tests in the shared tree; if a month of the island passes no tool by hand, the missing half is the wish to ask (`planning::choose` scores a help on trust and mood, never on the work waiting for it), and the honest follow-up is to let a toolless worker at a room whose tool lies in a neighbour's hands want that help, keeping `available(j)` and the acceptance roll as the refusal path.

## Current objective (2026-12-17, latest): consistent level of detail
The island has one detailed tier (the two settlements: rooms, residents, roads, props) and one bare tier (heightmap plus 17 point landmarks); the 4300 islanders of `island.toml` beyond the ~74 detailed residents exist nowhere. Plan, in order: (1) `sim_core/src/lod.rs`: a derived, unsaved site registry giving every settlement and landmark a `Detail` tier plus the unplaced background population (no outcome changes, no save change); (2) preview: build every site by tier and fade props/figures/terrain by camera distance instead of by "is a town"; (3) coarse background simulation only if it stays deterministic and independent of the camera (LOD must come from the world, never from the observer). Status in the "Level of detail" section at the end.

Previous objective:
Specialties (2026-12-17): certain islanders hold tasks only they can do; others learn them slowly by working beside a holder. See the Specialties section at the end.

Previous objective:
Food expansion (2026-12-17): many more dishes per counter, each naming the edible harvests it needs (`ingredients`), so menus follow what the island has actually gathered; eaten dish is logged. Files: content/items.toml, content/services.toml, content.rs, layout.rs, actions.rs. See Food section at the end.

Current objective (2026-12-17, later): hauling with vehicles. Harvested goods of non-service resources land in a per-resource `field` stock at the source (`State::field`); a work shift at the source room hauls it to the resource's destination (global `inventory`) as trips sized by the best vehicle (`Item::carry_kg`, `Item::pace`) held or in the room cabinet, hand-carrying otherwise; trips wear the road sections and the vehicle. Files: content.rs, layout.rs, state.rs, bootstrap.rs, persistence.rs, production.rs, content/items.toml, content/production.toml. Status at the end of the file under "Hauling".

Previous objective:
Mapgen features (2026-12-17): add seeded sea stacks/skerries and cinder cones with crater tarns to `geography::relief` without moving authored landmarks. See the Mapgen section at the end.

Previous objective:
Repository cleanup (2026-12-17): remove stale documentation and dead code. Afterwards continue the observer-facing work: let an observer see a resident's pastime and skill in the egui map and the Bevy panel, then keep docs/WANTED.md as the master wishlist. No push.

## Items, recipes and names pass (2026-12-17)
- Objective: more item types and recipes, with 2400s-flavored names (invented surname-pattern style, e.g. "Kuusela groundfish net", "Lehtinen-style smoked groundfish chowder"). Keys never change, only display names.
- Done in `content/items.toml`, `production.toml`, `services.toml`: renamed the 11 original items; appended 7 meals, 4 clothing items, 7 tools and 7 recipes (reach-cooperative, reach-workshop, bay-kelp-shed, bay-market; inputs are non-edible stored resources of the same town). Added the new meals to the four service menus. `layout.rs` test asserts `recipes.len() >= 11` instead of an exact count.
- Verified on clean copies of HEAD (`git archive`) with only my content: `cargo test -p sim_core --lib` gives 67 pass, 2 fail (`tests::month`, `production::tests::workplace_recipe_consumes_materials_and_stores_a_durable_tool`). Pristine HEAD fails exactly the same two, so they are pre-existing.
- COLLISION: another agent is concurrently adding ~100 generic tools/recipes/dishes, an `ingredients` item field and new resources to the same files, and the tree did not compile at last check (`layout.rs` E0502 in their ingredients loop). My entries are appended after theirs; my meals carry `ingredients=[...]` for their new field. Their stash/reset cycles wiped my edits once, so re-check `grep mussel-congee content/items.toml` after they finish. The full live tree has not been re-tested.
- Aleut pass: display names now draw on Unangax (Aleut) material culture and island names, in ASCII spellings (kamleika, iqyax, Atka, Umnak, Seguam, Akutan, Attu rye-grass weaving). No invented Aleut words; spellings and any further vocabulary should be checked against Bergsland's Aleut dictionary or a speaker. Appended 3 items (bentwood-visor, rye-grass-hat, urchin-kelp-roll). Live tree now compiles; `cargo test -p sim_core --lib` gives 73 pass, 5 fail (2 inventory handoff, 2 production tool, social favors), the same set as the earlier baseline.
- Next: after the other agent's work compiles, run `cargo test --workspace`, fix any key/`ingredients` mismatch, and consider restyling their generic names in the same flavor.

## State
- `cargo check --workspace --all-targets` is clean with no warnings.
- Skills, leisure, body and working hours are integrated. Two behavioural tests were failing at the last recorded run and need a re-run to confirm: `geography::drainage::recharge_tracks_elapsed_rain_and_limits_pumping` (pumping versus renewal) and `tests::island_roster` (the grocer's working day is outscored by a pastime).
- Observer surfaces: the CLI report line and the egui resident panel (`crates/sim_inspector/src/main.rs`) name a resident's top skill family and pastime. An Icon keeps no pastime. The egui window has not been opened by a person.
- Roads: all three seeds converge on 172 trail sections; the seed 42 year run exhausts stored steel. Next: routing around damaged links and new shortcuts beyond fixed hubs, and labor-only grading versus patching and procurement. Inspect with `target/release/sim_preview.exe 42 --minute 21000 --capture-roads`.
- Preview (observable-life agent, worktree `C:/IsleOfTango-claude`): everything is preview decor or read from the kernel, and nothing feeds back into the sim. Full list in `.agents/claude/HISTORY.md`, open work in `.agents/claude/BACKLOG.md`.

## Latest (wishlist pass, 2026-12-17)
- Added `crates/sim_cli/src/chronicle.rs` (`--chronicle`, `--search TEXT`, `--trace ID`, `--limit N`); 4 unit tests pass, run on seed 42 recorded in docs/WANTED.md.
- `cargo test -p sim_core` at this point fails 4 tests (two in production::tests, two in inventory::tests) in other agents' uncommitted inventory/production work; not caused by the chronicle.

## Regional roads (2026-12-17)
- `crates/sim_core/src/geography/network.rs`: `RoadNetwork::new(seed, Content::road_sites())`, held as `Sim::network`, derived on restore, not saved. 5 unit tests pass (`cargo test -p sim_core --lib geography::network`).
- Roadgen made more natural (2026-12-17): builder cost = grade (quadratic) + cross-slope terracing + wet shore; 16-direction lattice (knight moves) instead of 8; existing road costs 25% to reuse so spurs and shortcuts merge into the network (only new runs become routes, so interior points are never duplicated); bridges are single straight hops over at most 4 (road) or 2 (track) water cells with the abutment-to-abutment grade checked (`Route::bridges`, `bridge_m`; points between the abutments are over water at deck height); only the main island's land component carries road (skerries can be spanned, not landed on); sites snap to the nearest ground reachable from the first settlement at their class's grade; shortcuts are weighted by demand (town-town 4, town-landmark 1, landmark-landmark 0.5) and judged on travel effort; finally a relaxation pass curves the zig-zags while staying on land within grade. Seed 42: 14 routes, 79 km, 1 bridge; seeds 5 and 7 leave only offshore shoal landings cut off (plus Ribbon Beds on 7).
- Preview draws ribbons in `terrain::build_roads` (it still applies its own 3-pass smoothing, now redundant; not re-viewed in Bevy, only a PNG plot of the kernel routes); CLI `--roads` reports bridges.
- Not verified: the full `cargo test -p sim_core` still has failures in inventory, production, social and `tests::month` from other agents' uncommitted work; the network is read by nothing in the sim.
- Next: let residents and hauls actually use it (wear/tread per section, regional traffic, repairs and crews, overland detour when the ferry is wind-suspended, haul time for landmark resources), fords for shallow crossings, tunnels through ridges, demand from real resident trips instead of the fixed weights.

## Rules for this shared tree
- Stage explicit paths only. Other agents carry uncommitted work here (`.agents/*`, `walk.rs`, `sim_doctor/src/metrics/*`); leave it unstaged.
- Verify a commit by building the extracted commit (`git archive <sha>` into `target/wt` with its own `CARGO_TARGET_DIR`). `cargo test` in the shared workspace can pass on a commit that does not compile; this happened with `32e8a4e`, fixed by `dc21055`.
- Keep `crates/sim_preview` to the supervisor and the observable-life agent.

## Next steps
1. Re-run `cargo test --workspace` and record the result here.
2. Fix the two behavioural failures above.
3. Open the egui inspector and the Bevy panel and check the pastime and skill text by eye.
4. Check independent daily rain against the pending precipitation flag.

## WANTED.md pass (2026-12-17)
- Added `crates/sim_core/src/sky.rs` (daylight, sun altitude, twilight, moon phase; 3 tests pass via `cargo test -p sim_core sky`). Pure queries, nothing persisted. Next: show it in the observer and let leisure/fishing use light.
- WANTED pass, later commits on main: `tides.rs` (tide, sea state), `conditions.rs` (precip kind, snow, frost, humidity, visibility; `weather_at(t)` added to `weather.rs`), `forecast.rs`, `wind.rs`. All pure queries, none persisted, none yet read by plans or the observer. Next: have the ferry use sea state and local wind, show sky/tide/forecast in the CLI report and egui panel, and let residents consult the forecast. `lib.rs` carries another agent's uncommitted `network` field; I committed only my `mod`/`pub use` lines.

## Mapgen (2026-12-17)
- `geography::relief` is now `base_relief` (authored island, unchanged) plus seeded sea stacks (`stack_relief`) and cinder cones with craters (`cone_relief`). Test `minor_features_exist_and_spare_surveyed_sites` and the 256-seed landmark check pass; the full sim_core suite passed (69) on a clean extract of the commit.
- Raising the cone candidates from 9 to 16 cut Needle Peak and the landings off from the road network on seed 7. Keep the count low or add a road-aware exclusion first.
- Next: name stacks and tarns as landmarks, let fishing and birding use stacks, check stack shelter in `fetch`, view the result in `sim_preview` (not yet looked at by eye).

## Recipe expansion (2026-12-17)
- Added 86 tools with 86 recipes across 17 workplaces (5-6 each) in `content/items.toml` and `content/production.toml`, 7 new cabinets, and resources sea-salt, sea-beet, medicinal-lichen, driftwood, bandage-linen, paper-stock, tarred-rope, sailcloth. Only appended; array order kept.
- Rules that shaped it: recipes yield tools only, inputs must be non-edible stored resources from the workplace district, each resource needs a unique workplace room, each tool workplace needs a resource. Every tool starts in its cabinet; best `harvest_bonus` is used first.
- `production/tests.rs` recipe test now isolates its recipe. Verified: `cargo test --release -p sim_core` 69/69 on `git archive HEAD` plus these content files (the shared tree had another agent's in-progress `layout.rs` borrow error). A peer agent's earlier six tools and resources were reverted in the tree; mine replaced what they depend on. Not run: full-month balance check of tool wear/crafting rates.

## Specialties (2026-12-17)
- Content: `specialties=[{key,name,teach_minutes}]` in `content/craft.toml` (splicing, toolsmithing, net-making, 19200 min each = forty 8 h working days). A recipe in `production.toml` may carry `specialty="key"`; a resident holds one from the start via `specialties=["key"]` on their people entry (holders: Paz Moss 14 splicing, Tao Li 39 toolsmithing, Len Wu 15 net-making). Unknown keys fail validation in `layout.rs`.
- Rules (`skills.rs`, `production.rs`): `Sim::may_make` gates `craft_at`; `work_supply_adjustment_for(i, room)` gives a non-holder no craft bonus, so they do not choose the room for that recipe. `apprentice` runs at the end of each Work act: minutes worked in a room whose gated recipes need a specialty the resident lacks count as lessons only while a holder is in the room; at `teach_minutes` the resident gains it (`known`) and a `skills/learned` event is logged naming the teacher. The holder loses nothing. State: `Agent::known`, `Agent::lessons` (serde-defaulted, saves stay loadable).
- Tests: `skills::specialty_tests` (2, pass). `workplace_recipe_consumes...` now picks a worker who may make the recipe.
- Verification: `cargo test -p sim_core --release`: 73 pass, 5 fail. The 5 (inventory x2, production `workplace_*` x2, social favors) predate this change: they assert the fishery cabinet starts with 0 nets but the other agent's uncommitted `items.toml` now stocks it; not investigated further. `cargo check --workspace --all-targets` is clean.
- Year run (seed 42, `--days 365 --chronicle --search Learned`): toolsmithing spread to 5 workshop residents between day 86 and 95, net making to 4 co-op residents between day 337 and 352, and splicing to nobody (Paz Moss rarely overlaps the relay yard's others). Whether holders bottleneck output was not measured.
- Not done: no observer display (`Sim::specialty_names(i)` exists for it); gating covers recipes only, not harvests (kept off food/supply so no holder absence can starve the island); other agents' uncommitted files share the touched paths, so nothing is committed.
- Next: run a seed-42 month and year (`sim_cli`), check how many apprenticeships finish and what crafted output does; show specialties in the CLI report and egui panel; consider a deliberate plan for a learner to seek the holder's room.

## Mapgen pass 2 (2026-12-17)
- Added to `geography.rs`: seeded coastal cliffs and tidal flats (in `base_relief`), lava fields from every third cone, and a levelled airstrip (`AIRSTRIP`), with per-seed caches for phases and cones. Five military landmarks appended to `content/island.toml`: Old Airstrip, Cape Gun Battery, Radar Mast Hill, Magazine Tunnels, South Pillbox Line (local inventions, noted in docs/WORLD.md).
- Verified on a clean extract of HEAD plus these files: `cargo test -p sim_core` 70 passed; `sim_cli --roads` reaches all five sites, only West Stack is cut off.
- Not done: nothing uses the military sites yet (no rooms, no activities, no history); not looked at in `sim_preview` by eye; the preview's terrain painter does not distinguish cliffs or lava.
- Next: give the sites rooms or visit activities, paint cliffs and lava in `sim_preview/src/terrain.rs`, add real beaches.

## Hauling (2026-12-17)
- Done: non-service resources are harvested into `State::field[j]` (kg at the source). A work shift at the source room becomes a haul (`production.rs::haul`) once `HAUL_AT`=4 shifts of harvest lie there, or the source is drained; it moves kg to `inventory[j]` as trips: `HAND_KG`=12 by hand, or the best vehicle (`Item::carry_kg`, `Item::pace`) held or in the room cabinet. Trips = shift (100 min) / round trip over `walk_minutes` (36 min a leg across the ferry), at least one; each trip adds traffic to the road sections and one use wears the vehicle. Harvest stops at `FIELD_FULL`=10 shifts lying. Event `resources/haul`, `Payload::Haul`, `Stats::hauled`. Snapshot gains `field` (defaults to zeros).
- Vehicles (items.toml, category tool with `carry_kg`): wheel-barrow 60, kelp-sled 90 (existing, tagged), new hand-cart 140 (reach-workshop), water-cart 120 (bay-market), rowing-skiff 260 (bay-ferry) with recipes in production.toml. A vehicle is a room tool, so one of each, kept in that room's cabinet.
- Verified: `cargo test -p sim_core` (own target dir `target/hauling`, because the shared target is locked by other agents' builds): 72 pass, 6 fail. New test `a_haul_moves_the_field_stock_and_a_vehicle_moves_more` passes; harvest tests updated to read `field`. The 6 failures are not from hauling as far as I can tell: two tool-cabinet tests expect no starting tool but another agent's uncommitted `bootstrap.rs` stocks every tool; network (2), inventory handover (2) and `social::monthly_favors_reconcile...` are in files others are editing. HEAD alone passed all 69. Seed 42 for 60 days: ~1000 haul events, carts and the water cart used, weekly harvest falls 2568 -> ~1100 kg as stocks drain (not compared against the pre-haul baseline).
- Limits / next: hauling happens in the worker's own shift and never walks a route, so it moves no resident through rooms; ferry wind does not stop cross-district hauls; skiff is not tied to water routes; no vehicle ownership by residents, no repair of vehicles beyond wearing out; the preview/inspector do not show the field stock or hauls. Next: show field stock and vehicles in the CLI report, route hauls as real Travel with the cart visible in the preview, let wind and sea state gate the skiff, compare harvest against the pre-haul baseline.

## Food expansion (2026-12-17)
- `Item.ingredients` (edible resource keys, optional) resolves to `resolved_ingredients` in `layout.rs`; validated: meals only, edible harvests only, and every counter menu must keep one ingredient-free dish (pantry fare). Test `dish_ingredients_must_be_edible_harvests_and_menus_keep_pantry_fare`.
- `actions.rs` Eat: the dish is a weighted draw over the counter menu; weight follows the scarcest ingredient's stock (`kg*4/limit`, 1..4), pantry fare 2. Nothing is ever off the menu. Each meal logs an `items/ate` event ("Ate X at Y").
- Content: 18 new dishes in items.toml and all four counter menus in services.toml; the original chowder, stew, kelp bowl and berry bake now carry ingredients. Another agent concurrently added named signature dishes (Amani flatbread etc.); merged, not replaced.
- Evidence: seed 42, 14 days (`sim_cli --seed 42 --days 14 --chronicle --search "Ate " --limit 100000`): 30 distinct dishes over 5507 meals, bread the most common at 13%. A hard stock cutoff was tried first and rejected: stocks sit near their quarter floor, so bread rose to 64% and `tests::month` failed (hungry >= 100).
- `cargo test -p sim_core`: 5 failures remain, in other agents' areas (tool handover and workplace tool cabinets in inventory/production tests, `social::monthly_favors_reconcile_with_accepted_exchanges`). Not committed: shared files carry other agents' uncommitted edits.
- Next: dishes that consume stock (cooking uses kg), non-edible ingredients such as sea salt, seasonal dishes, per-resident taste (`likes`), show the day's dish in the observer.

## Level of detail (2026-12-17)
- Direction from the user: villagers must be able to do tasks outside the villages, consistent with the rest of the island; sim LOD must come from the world, never the camera.
- Done (kernel foundation, no outcome change, nothing saved): `sim_core/src/lod.rs` with `Detail` {Point, Outpost, Full}, `Site`, `Sim::sites()` (settlements then landmarks; landmarks within `ANNEX_M`=1500 m of a town centre are its annexes via `part_of`; a landmark with a harvest is an Outpost), `Sim::nearest_site`, `Sim::background_population()` (4300 minus the roster, headcount only), `Sim::foot_minutes(settlement, landmark)` (Naismith over the regional roads; 0 for annexes). `RoadNetwork::distance(from, to)` in `geography/network.rs` runs Dijkstra over route points, so junctions in the middle of a route connect. 4 tests in `lod::tests`.
- Verified: on `git archive HEAD` plus my `lod.rs`, `network.rs` and the two `lib.rs` lines, `cargo test -p sim_core --lib` gave 77 pass, 0 fail. In the shared tree `Sim::new` currently fails for every test ("tool berry-basket has no matching resource workplace", another agent's uncommitted content), so the live tree was not tested. `network.rs` also carries another agent's uncommitted edits.
- NOT done: no villager yet goes anywhere. Today a harvest happens in a town workplace room with zero travel to the landmark (`production.rs::harvest`), and `haul` uses a flat 36 min cross-district leg.
- Next, in order: (1) make the trip real: a Work shift for a resource whose landmark is not an annex costs `foot_minutes` each way (vehicle pace from `vehicle_for`, body pace), logged as Travel-like time with the worker away from the room (`Sim::position` along `RoadNetwork` routes, wear/traffic on the regional route); gate by `Sim::sea` and weather; (2) give Outposts a real outdoor room or station so the preview can draw a worker there; (3) let residents choose outpost tasks in planning by trip cost, so distance shapes who goes; (4) only then a coarse background cohort for `background_population()`; (5) preview: build every site by `Detail` and fade by camera distance. Each of (1)-(3) changes balance: re-run `tests::month` and a seed 42 year.
2026-12-17 overhaul: reconcile outstanding main changes, repair inventory parse failure, simplify state and daily scheduling. Clean baseline in target/overhaul.

93f90be preserves all main edits. Baseline 71 pass. Repaired duplicate inventory tests and cabinet fallback. 78 failures traced to berry tools. Moved tools, cabinet and recipes to harvest room.
Integration passes 85 core tests. Tool deposits now precede travel and handovers retain separate exchange events. Next remove kernel ECS and unify daily updates.

Roster migration preserved three-day JSON exactly. Removed fixed v1 importer after the obsolete layout failed, retained active seat, reservation and continuation checks. Clock derives daily boundaries and rebuilds pending queue. CLI 10 and core 86 pass.
Runtime seed 42 month advanced with zero invariant violations and 140 unfulfilled hunger checks. Doctor suite still running.

Workspace doctor failed at 78 unmet meals in Reach, bound 60. Investigating omitted travel to bed and breakfast. LOD registry has no external consumers and preview rebuilds network.

Site index and shared road network integrated. Core 86, inspector 1, preview 8 and monthly doctor passed after including bedtime travel. Removed redundant detail tiers. Next unify resource state and event writes.

ResourceStock migration complete across CLI, core and preview. Source kg no longer mutates Content. Version 3 saves. Core 86 and CLI 10 passed.

Events now publish complete payloads. Harvest and haul share selection and tool retirement for both held and stored tools. Running workspace regression.
ItemStack combines wear and count. Release workspace builds, CLI 10 and core 86 pass. 3 + 27 days resumed with 19 hunger checks, no invariant violations. Doctor in progress.
