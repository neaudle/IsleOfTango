# Visual development ledger and style guide

Owner of this page: the visual-development assignment (branch `claude/visual`). It records the requirements that came out of the documentation audit and the baseline screenshots, their status and evidence, and the style the previewer aims at. Implementation lives in `crates/sim_preview`; the simulation is untouched (the preview reads `sim_core`, never writes).

Baseline screenshots (before any change) are in [visual/baseline](visual/baseline); current reference scenes are in [visual](visual) and are regenerated with `python scripts/capture-visual.py` (fixed seed 42, fixed minute, fixed cameras; it fails on a panic, a missing screenshot or a blank image; appearance is judged by looking).

## Baseline audit (what the first screenshots showed)

1. The sea was one flat cuboid; the harbour view showed a brown plane with a pier on dry land.
2. Terrain was a beige/khaki surface with oblong lens-shaped hills and a visible lattice; orange "holiday sand" beaches.
3. Treeless Aleutian setting, yet each hand-placed town was seeded with ~390 pines.
4. Roads were straight cuboids that sank into the relief.
5. Buildings are untextured cuboid boxes with slab roofs, no gable ends, no foundations, no signage.
6. Residents are capsule-and-box figures; few visible differences between residents.
7. Plate ground (village) is a flat single colour.

## Style guide (short)

- **Palette:** muted maritime. Sea: pale teal shallows (0x335f5f) to slate (0x09202b). Land: olive moss (0x56733f–0x7d8a45), ochre dead grass (0x9c8b52), dark peat (0x4a4a34), basalt (0x4b4b4e–0x6b665d), dark shingle beaches (0x5d5a52), snow (0xe4edf0). Painted buildings in weathered brick red, ochre, teal, grey-blue and cream (`scene.rs::PAINT`) against dark slate or rust roofs.
- **Materials:** matte (roughness 0.87–0.95), no photoreal textures. One tileable procedural detail texture on the ground (`terrain.rs::detail_texture`, generated at start-up from fixed noise parameters, nothing to download); the sea is a custom shader (`water.wgsl`).
- **Model complexity:** low-poly, cuboid and cone/ico primitives or small generated meshes; no model over a few hundred triangles except terrain.
- **Scale:** characters ~1.7 m, doors 2 m, house wall 3.8 m, terrain mesh 40 m cells (2.5 m near harbours), road 5-6 m wide.
- **Light:** warm low winter sun, blue ambient, fog tinted by the sky; windows glow when a room is occupied after dark.
- **Naming/organisation:** shaders as `*.wgsl` beside their Rust module (embedded at build time, no runtime asset directory). Third-party assets: none so far; if one is added it goes in [ASSETS.md](ASSETS.md) with source, licence and modifications.

## Requirements ledger

Statuses: `U` unimplemented, `P` partial, `I` in progress, `V` implemented and verified in the running previewer on `claude/visual` (awaiting integration), `C` complete and integrated on main, `X` externally assigned or blocked.

| ID | Requirement (source) | Status | Evidence / limits |
| --- | --- | --- | --- |
| V01 | Shoreline transitions: dark shingle tide line, wet band, animated surf (WANTED 29 water) | V | `terrain.rs::paint`, `water.wgsl`; docs/visual/village.png, island.png |
| V02 | Fine relief, gullies and spurs on hills (HANDOFF playtest "elevation redesign") | P | `terrain.rs::detail` adds ridged/rolling relief outside settlements; the kernel's oblong hill masses in `sim_core::geography` are unchanged (needs a kernel decision) |
| V03 | Terrain materials by height, slope, moisture; no uniform colour | V | moss/ochre/peat mosaic, basalt on slopes, snow on the summit, mip-mapped detail texture; island.png, street.png |
| V04 | Streams, ponds, wetlands | P | `streams.rs` draws the kernel's drainage channels (28+ catchment cells) as wandering water ribbons on the ground and every third pool as a pond; faint at island scale, no carved gullies (the ribbons lie on the surface), no wetland vegetation |
| V05 | Treeless vegetation (no pines) | V | pines removed; tussock mounds and basalt boulders around towns; existing heath (`flora.rs`) stays |
| V10 | Animated sea, depth tint, wind chop | V | `water.rs`/`water.wgsl`, wind from the kernel weather; the sea now blends over the shallows using the camera's depth prepass (exact shoreline foam, translucent shelf); before/after harbor.png |
| V11 | Shoreline foam and surf | V | animated foam bands from per-vertex depth |
| V12 | Sheltered harbour water with the pier over water | V | `terrain.rs::dig_harbours` and 2.5 m harbour patches (presentation-only slip) |
| V13 | Reflections / sky reflection, horizon blending | U | |
| V14 | Boats and vessels | P | `boat.rs` exists (preview boats on offshore legs); no new work yet |
| V15 | Maritime clutter (buoys, nets, floats, crates) | V | `props.rs`: bollards, life rings, crates on pallets, barrels, net piles with floats, fish racks, moored buoys at the Reach and Bay quays; no boats' own gear yet |
| V20 | Building exteriors: gable ends, trim, foundations, doors, chimneys | P | `scene.rs` exterior kit: gable fills, ridge cap, corner boards, shutters and sills, door canopy with steps, firewood and rain barrel; house.png. Not yet: siding texture, per-function silhouettes (V21) |
| V21 | Building families by function | U | |
| V22 | Signage | P | public buildings (clinic, cafe, shops, co-op, workshop, office) hang a coloured board with a pictogram beside the door (`scene.rs`); no text rendering in this build, harbour/lighthouse buildings unsigned |
| V23 | Exterior and street lighting | V | `infra.rs` street lamps with light pools, lit from dusk or in fog from the kernel clock/weather; night.png; window glow (`lights.rs`) pre-existing |
| V30 | Roads drape on the ground, curves | V | `scene.rs::strip`, `terrain.rs::ribbon` sample `terrain::surface`; street.png |
| V31 | Sidewalks, junction detail, streetlights, utility poles, bridges, culverts | P | utility poles with sagging wires and street lamps done (`infra.rs`); sidewalks, junction markings, bridges, culverts not |
| V40 | Context-sensitive props | U | |
| V50 | Character models, clothing, differentiation | U | |
| V51 | Animations (walk/sit/work exist, first versions) | P | |
| V60 | Weather, day/night, seasons | P | exists (ambient.rs); not re-audited except lighting |
| V61 | Clouds / sky as visible objects | U | cloud shadows only |
| V70 | Camera presets, screenshot/regression tooling | V | `scripts/capture-visual.py` |
| V71 | UI typography and layout | P | top bar split into observation controls and a Diagnostics menu (fps, chart, event log, road wear, cutaway, overlays), rounded buttons and one accent colour (`panel.rs`); inspector/news/event panels not restyled |
| V80 | Asset provenance manifest | V | [ASSETS.md](ASSETS.md): nothing third-party in use |

Totals after batch 3: 25 requirements; 11 verified and integrated or awaiting integration (see the handoff for the revision), 8 partial, 6 unimplemented (V13, V21, V22, V40 beyond the harbour, V50, V61); V02 and V51/V60 remain partial because they need a kernel or animation decision.

## Performance (debug-profile preview, RTX 3090, seed 42, minute 5100)

Frame rate is read from the previewer's own counter a few seconds after launch on a debug-profile build (opt-level 1), so it includes shader compilation and is only indicative. Baseline: 76-101 fps in the harbor and village scenes. After batch 2 (sea with depth prepass and blending, 1.05 M-cell ground, merged pole/wire/prop meshes): village 100 fps at span 300, harbor 55-64 fps, house close-up 20-99 fps (the low readings coincide with first-frame pipeline compilation). The prepass roughly costs 10-30 fps in the harbor view on a debug build; there is no release-profile measurement yet, so the cost is unresolved rather than accepted.
