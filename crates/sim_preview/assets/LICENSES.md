# Third-party assets

The textures in the first table are CC0 1.0 (public domain dedication), from Poly Haven (https://polyhaven.com/license).
Downloaded as 1k JPG diffuse maps from https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/<slug>/<file>.
For per-asset author credit see the asset page (CC0 requires none).

| File | Asset page | Licence | In use |
|---|---|---|---|

## Fonts

`fonts/NotoSans-Regular.ttf` is Noto Sans Regular (copyright 2012 Google Inc.), copied unmodified.
It is under the SIL Open Font License 1.1; the full notice is in `fonts/NotoSans-LICENSE.txt` and must stay
beside the font. In use: all interface writing (src/theme.rs). egui's bundled Ubuntu Light stays behind it
for symbols the face lacks.

## Kenney models

CC0 1.0, by Kenney (https://kenney.nl). Credit is not required. GLB files copied unmodified
(the Pirate Kit models share `models/kenney/pirate/Textures/colormap.png`).

| Folder | Kit | Kit page | Licence | In use |
|---|---|---|---|---|
| models/kenney/nature/ | Nature Kit 2.1 | https://kenney.nl/assets/nature-kit | CC0 | rocks, bushes, logs, stumps and summer-only flowers scattered on the heath (src/kenney.rs, placements from src/flora.rs) |
| models/kenney/pirate/ | Pirate Kit 2.1 | https://kenney.nl/assets/pirate-kit | CC0 | barrels, crates at the piers (src/kenney.rs) |

Reach pier loading rack in `src/kenney.rs` uses `tool-paddle.glb`, `tool-shovel.glb`,
`crate-bottles.glb` and their shared `Textures/colormap.png` from the unmodified
[Kenney Pirate Kit 2.1](https://kenney.nl/assets/pirate-kit) GLB folder.
The pack's License.txt confirms [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).

## Original models

Not third-party: these were modelled in Blender for this project (through the Blender MCP addon, from
plain boxes and lathed rings, with no imported or generated assets) and belong to it. Flat-shaded, a few
solid materials, no textures, in metres with the origin at the floor centre.

| File | What | Triangles | Source | In use |
|---|---|---|---|---|
| models/tango/table.glb | driftwood plank table, 3.2 x 1.8 m, 0.9 m high | 168 | original, made for this project | household table in every home (src/furniture.rs) |
| models/tango/stove.glb | cast-iron home stove: slate plinth, iron body with dark oven door and brass handle, bevelled top plate, two hotplates, kettle, square flue; 2.18 x 1.86 m, 3.48 m high, door facing +Z | 322 | original, made for this project in Blender from primitives | home stoves and the café range (src/furniture.rs `appliance_scene`) |
| models/tango/range.glb | cafe range, the same design with a 3.8 m body; 4.18 x 1.86 m, 3.48 m high, door facing +Z | 322 | original, made for this project in Blender from primitives | home stoves and the café range (src/furniture.rs `appliance_scene`) |
| models/tango/shelf.glb | open plank shelf: two oak uprights, four wood boards, no back; fifteen six-sided crocks in teal, cream, terracotta, slate and straw with narrower oak lids on the three lower boards; 4.02 x 0.95 m, 2.65 m high, open side facing +Z | 552 | original, made for this project in Blender from primitives | co-op shop counter shelf (src/furniture.rs) |
| models/tango/workshop/bench_vise.glb | cast-iron swivel bench vise in worn red-oxide paint, 0.14 m jaw gap, short T-handle; 0.60 x 0.69 m, 0.46 m high, screw and handle facing +Z | 240 | original, made for this project in Blender from primitives by scripts/blender-props.py (batch `workshop`) | mounted on repair benches (src/furniture.rs `repair_vise_scene`) |
| models/tango/workshop/{service_lift, tool_chest, welding_bay, lathe, drill_press, parts_rack, metal_printer, mending_table, outboard_stand, gantry_hoist, scrap_raven, assembly_table, stock_rack, forge_hearth, anvil_stand}.glb | the repair shops' floor: a scissor lift with a wheel off, a rolling tool chest, a welding table with a bicycle frame in a jig, gas bottles and a folding screen, an engine lathe, a pillar drill, parts racking, a wartime cabinet converted to print metal, a table of things awaiting repair, an outboard on a trestle, a gantry hoist with an engine, a raven welded from scrap, an assembly table with a hand cart half built, a bar-stock rack, a brick forge hearth and an anvil on its stump; metres, origin on the floor under the middle, working side facing +Z, Y up | 360 to 2128 each | original, made for this project in Blender from primitives by assets/blender-workshop.py | Kettle Reach Workshop and Lantern Bay Forge (src/workshop_floor.rs) |
| models/tango/tools/{hand_cart, cart_wheel, cart_load_stone, cart_load_bundle, cable_drum}.glb | a two-wheeled plank hand cart with teal slatted sides, an oxide tailboard, two shafts and a cross bar (nose +Z, origin on the ground under the axle; bed top at 0.54 m), its eight-spoke iron-tyred wheel (0.40 m radius, axis X, one spoke painted so the turn reads), a load of basalt blocks and a lashed tarp bundle (origin on the bed), and a wooden cable drum (0.30 m radius, axis X) | 100 to 900 each | original, made for this project in Blender from primitives by assets/blender-cart.py | a hauled load that gets away on a hill (src/runaway.rs) |
| models/tango/bot/cooler_bot.glb | the player's delivery bot in fourteen rigid pieces with colour in the vertices: a worn teal cooler tub and cream lid with latches, hinges, grab handles, stickers, lamps and a works plate on a rusty steel frame with a bumper tube; one lugged tyre and dished rim; a swing arm, coil, damper and rod; an arm link, elbow drum, claw jaw and wrist bar; metres, origin on the ground under the middle, nose facing -Z, Y up | 10000 in all | original, made for this project in Blender from primitives by assets/blender-bot.py | the player's bot (src/rover/body.rs reads it into the program; src/rover.rs) |
| models/tango/workshop/stone_chisel.glb | worn 320 mm all-steel stone chisel: octagonal forged bar, mushroomed and burred striking head, leather grip bound with tarred twine at both ends, flat 42 mm edge honed bright with one chipped corner; origin at the middle of the grip, edge facing +Z, head -Z, blade width along X, Y up | 216 | original, made for this project in Blender from primitives by scripts/blender-stone-chisel.py | checked-out `stone-chisel` hand object in src/hand_objects.rs |
| models/tango/props/open_comic.glb | small worn paperback comic lying open, spine down: faded teal cover in a shallow V, curved cream page blocks with colourful panels, speech bubbles and a sharp-eared hero on both pages, creased spine, scuffed corners, a dog-eared page and a tea ring; origin at the middle of the spread, 0.96 x 0.57 along X and Z, spine along Z, pages facing +Y, page tops -Z, Y up | 320 | original, made for this project in Blender from primitives by scripts/blender-open-comic.py | held by seated readers at the household table |
| models/tango/skiff.glb | open flat-bottomed rowing skiff: eight-station faceted hull in weathered brown 0x704a35 with a teal 0x4f7f7c band, raised pointed bow, narrow transom, pale-wood 0xd4c4a1 gunwale rail, two thwarts, two oars and a coiled painter at the bow; 2.7 x 5.2 m, 0.95 m high at the stem, origin at the centre of the hull bottom, bow facing +Z, Y up | 356 | original, made for this project in Blender from primitives | offshore work skiffs and the Lantern Bay fleet (src/boat.rs), Kettle Reach scenery boats (src/kenney.rs) |
| models/tango/harbor/fishing_boat.glb | 7 m open outboard fishing boat: lofted round-bilge V hull with a raked, curved stem and a sheer that dips aft of midships and sweeps up to the bow, weathered cream 0xd9cfb5 topsides, the skiff's teal 0x4f7f7c sheer strake, faded red 0x8f4a3a bottom paint to a 0.34 m waterline, dark rubbing strakes and stem band, pale-wood 0xd4c4a1 gunwale cap and thwarts; plywood floor at 0.42 m, short foredeck with bow roller, anchor and coiled rode; a starboard line hauler with rail roller and paint rubbed through where the line comes aboard; fish totes with ice, buoys, old groundline, a fuel tank under the stern seat, two port fenders and a starboard tyre; a tiller-steered outboard whose skeg sits level with the keel; 2.56 x 6.99 m, 1.47 m to the bow roller, origin on the keel line under the middle of the boat's length overall, bow facing +Z, starboard -X, Y up, metres | 4137 | original, made for this project in Blender from primitives by scripts/blender-fishing-boat.py | not yet wired; meant for the Lantern Bay fishing berths and offshore fishing voyages, replacing the skiff stretched to 7 m (src/ports.rs) |
| models/tango/harbor/depot_truck.glb | Lantern Bay depot truck: small cab-over flatbed in teal 0x326866 with a cream 0xe7d6a9 roof cap and waist stripe, amber roof lantern, raked windscreen, eight-sided tyres with cream hubs, open plank bed with teal stake sides and an empty floor at 1.06 m for the preview's cargo crates; 2.1 x 4.4 m, 2.08 m high, origin on the road under the middle of the truck, cab facing +Z, Y up | 690 | original, made for this project in Blender from boxes and prisms by scripts/blender-depot-truck.py | depot freight truck (src/freight.rs) |
| models/tango/transport/trail_bike.glb | Blue trail motorcycle with cream panniers, steel fork and amber suspension | 496 | original, made for this project with scripts/blender-service-vehicles.py --rides | shared motorcycles (src/road_rides.rs) |
| models/tango/transport/bicycle_frame.glb, bicycle_fork.glb, bicycle_wheel.glb, bicycle_crank.glb, bicycle_board.glb | Step-through roadster bicycle in four moving parts (frame with saddle, rack, chain case and rear mudguard; fork with bars, lamp, front mudguard and a slatted fish crate; a 0.34 m spoked wheel; cranks and pedals), paint on the `slot:paint` material for the owner's colour; origin on the ground under the cranks, front +Z, Y up, metres. And a roadside post with a plank lettered SLOW | about 9,000 together | original, made for this project in Blender from primitives by assets/blender-bicycle.py | residents' bicycles and the boards put up at bad bends (src/cycling.rs) |
| models/tango/transport/cargo_quad.glb | Orange work ATV with flared wheel arches and open cargo rack | 680 | original, made for this project with scripts/blender-service-vehicles.py --rides | shared ATVs (src/road_rides.rs) |
| models/tango/transport/bay_shuttle.glb | Lantern Bay ridge shuttle: long blue 0x2f6fb3 bus with cream waist and roof lip, amber destination board, translucent tinted glass band over seven dark seat backs for the preview's heads; 2.02 x 5.44 m, 2.5 m high | 856 | original, made for this project in Blender from boxes and prisms by scripts/blender-service-vehicles.py | Bay shuttle (src/services.rs) |
| models/tango/transport/works_van.glb | Lantern Bay works van: orange 0xe0782a crew cab with tinted side glass and an amber beacon, steel-decked flatbed (deck top 0.85 m) with low rails, headache rack and a striped tail, bed left clear for the preview's pole and toolbox; 2.02 x 4.53 m, 2.16 m high | 704 | original, made for this project in Blender from boxes and prisms by scripts/blender-service-vehicles.py | works van (src/services.rs) |
| models/tango/transport/care_van.glb | Lantern Bay care van: tall white 0xeeeeea box van with a green 0x2f9e5a band and roof stripe, green crosses on both sides and the back doors, amber roof lamp, tinted glass over the driver and the two rear seats; 2.02 x 4.44 m, 2.4 m high | 764 | original, made for this project in Blender from boxes and prisms by scripts/blender-service-vehicles.py | care van (src/services.rs) |
| models/tango/transport/relay_yard_petrol_dispenser.glb | Reach Relay Yard hand-crank petrol dispenser: compact faded red-oxide 0x9a4a35 steel cabinet with a sun-bleached door, padlocked hasp and vapour louvres, cream 0xe0d0a2 cap and milk-glass globe, brass-bezelled litre dial and amber price lens, side crank with a wooden grip and a wiping rag, rubber hose hanging in a U into a holstered nozzle, drip tray, dented funnel and a chalked slate tally board, all on a cracked, oil-stained concrete pad; rust at the feet, seams and runs, primer chips; pad 0.78 x 0.62 m, 0.79 x 0.62 m overall and 1.48 m high, origin on the ground under the pad centre, dial facing +Z, crank on +X, hose on -X, Y up, metres | 2972 | original, made for this project in Blender from primitives by scripts/blender-relay-yard-petrol-dispenser.py | Relay Yard fuel stop (src/road_rides.rs, placed at `sim_core::fuel_stop`) |
| models/tango/infrastructure/relay_yard_generator.glb | Reach Relay Yard Generator housing: skid-mounted weathered ochre 0x9a672f enamel diesel set with a sun-bleached roof band, nine-louvre intake grille in a grey-blue 0x34434a frame (centred x = +1.1 on the front), two padlocked service doors with a brass rating plate and chalked running-hours tally, a pilot lamp mount (backing plate, rain hood, cheeks and gusseted shelf) that leaves the live lamp's 0.85 x 0.75 x 0.85 m volume at (-1.65, 3.35, 2.2) empty, round fan guard on the +X radiator end, muffler and soot-black exhaust stack with a rain flap at (-3, +0.5), café (cream tag) and Workshop (green tag) feeder conduits into the plinth on -X, a day-tank fill cap and gauge on the back, storm wires from the roof lugs to plinth anchors, a timber step, rust runs, primer chips and oil and soot stains on a 10 x 6 x 0.6 m concrete plinth; 10.0 x 6.89 x 6.0 m overall, origin on the ground under the plinth centre, front facing +Z, Y up, metres | 3744 | original, made for this project in Blender from primitives by scripts/blender-relay-yard-generator.py | Relay Yard backup generator in src/power.rs |

The Blender source of `stove.glb` and `range.glb` (both objects and their materials) is `assets/blend/stove.blend` at the repository root.
The Blender source of `shelf.glb` (the object, its materials and a `shelf` scene to open it in) is `assets/blend/shelf.blend`.
The Blender source of `harbor/depot_truck.glb` (the object, its nine materials and a `depot_truck` scene with camera, sun and road plane) is `assets/blend/depot_truck.blend` (saved uncompressed), rebuilt by `scripts/blender-depot-truck.py`.
`assets/blend/depot_truck_road_check.blend` (scene `depot_truck_road_check`) places that GLB with the preview's crates on a road strip at the seed 42 loaded pose under the play-zoom camera; it is original review staging, made in Blender for this project with nothing imported except the truck itself.
The Blender source of `transport/bay_shuttle.glb`, `transport/works_van.glb` and `transport/care_van.glb` is `assets/blend/service_vehicles.blend` (scene `service_vehicles`, saved uncompressed), rebuilt by `scripts/blender-service-vehicles.py`; its `preview_*` heads, pole and toolbox and the `sv_play_zoom (38 m)` camera are review staging at the preview's anchors and are not exported.
The Blender source of `skiff.glb` (the object, its three materials and a `skiff` scene to open it in) is `assets/blend/skiff.blend`.
The Blender source of `workshop/bench_vise.glb` (scene `TangoWorkshop`) is `assets/blend/workshop.blend`.

The original home fixtures under `models/tango/home/` come from
`assets/blend/home.blend` (scene `TangoHome`). See the
[historical original fixture inventory](https://github.com/neaudle/IsleOfTango-private/blob/main/archive/tango1-creative/visual/blender-props/README.md#batch-1-home-fixtures) (private; older implementation, not current bindings).

## Original procedural audio

Preview synthesizes wind, surf, harbor water, footsteps, door, workbench and skiff sounds in
[`soundscape/output.rs`](../src/soundscape/output.rs) from filtered noise, tones and
wave envelopes written for Isle of Tango. There are no third-party recordings,
samples or audio asset licenses.


The otter and seal residents (`models/tango/cast/otter.glb` and `seal.glb`)
are original project geometry built from primitives by
`assets/blender-cast.py`, like the rest of the generated cast.

The organic dragon meshes `models/tango/cast/dragon.glb` and
`models/tango/cast/dragon-swept.glb` are original project geometry
exported by `scripts/blender-cast.py`.
The three playable skins in `models/tango/cast/dragon-rigged.glb`,
`models/tango/cast/dragon-curled-rigged.glb` and
`models/tango/cast/dragon-swept-rigged.glb` use original geometry and
weights built by [dragons.py](../tools/dragons.py). They retain the
project's original armatures and Walk, Turn and Sit animations from
`scripts/blender-dragon-rigged.py`. None uses third-party assets.

The human residents (`models/tango/cast/human.glb`, `human-b`, `human-c`,
`human-d`) and the wolf, fox and lynx residents (`models/tango/cast/wolf.glb`, `fox.glb`,
`lynx.glb` and their variants `wolf-b`, `wolf-c`, `fox-b`, `fox-c`, `lynx-b`,
`lynx-c`) are original project geometry generated from primitives by
`assets/blender-cast.py`; no third-party mesh or texture is used.
