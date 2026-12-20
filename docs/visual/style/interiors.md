# Interiors with the roof hidden

## What the references show

- **Home.** In r172 a pale quilt fills the foreground while books fit under the slope of the roof and baskets tuck under the bed. Warm boards cover even the ceiling in r172, where 77% of pixels are warm and median mid-tone saturation is 0.51.
- **Cooking and sleeping.** In the side cutaway r83, a pot and hood mark the stove and a pale pillow and pink blanket pick out the bed. Grey wall panels show between clusters of equipment in r83, where median mid-tone saturation is only 0.09.
- **Eating.** A cup, a dish and a cloth describe a small outdoor table in r49. Indoors in r118, a long counter leads past a cluster of pastries to a diner whose dark sleeve and raised cup stand out against the pale window. Blue-grey `#4d6879` and off-white `#e4e5e8` are whole-image swatches in r118.
- **Working.** In r104, equipment lines both sides of a narrow strip of clear floor. In r244 the desk is crowded, but a patch of light picks out the face, hands and paper. In tanny-05 the tool touching the arm has a crisp outline while the tools nearest the viewer blur together against grey-green surfaces.
- **Light.** In r57 the orange sky stops at the window frame and the kitchen stays deep plum. Cool light falls across just the window side of the room in r176. In r256 warm light reaches the people, the table and a patch of floor, then falls away towards the shelves.

## Where the preview differs today

Source files here and below are in `crates/sim_preview/src/`. The captures show earlier rooms. The current comparison comes from reading the code.

- **The orange walls.** At 13:00 in [before.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/why-readout/before.png) and [after.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/why-readout/after.png), the two long walls of Tern draw the eye away from Eva Holt between the beds and table. Both captures measure `#e1a25d` on the left wall and `#a57852` on the floor at pixels (303, 303) and (392, 333) respectively. These are lit pixels. The [playtest](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md) describes an earlier colour boost. Today `style.rs` sets `CHROMA` and `CONTRAST` to 1.0. `interior.rs` uses `Wall::mesh` to put `LIMEWASH` (`#e5dfca`) inside and `PAINT` outside. Neither face emits light. A fresh capture would tell us how much orange remains.
- **Floor.** A road cuts through Tern in both captures. Today `scene.rs` clips road strips in `road_strip_pieces` and `interior.rs` lays staggered planks over a solid deck in `floor`. It uses `style.rs` · `HOME_BOARDS` at home and the same `WORN_BOARDS` in the cafe and workshop.
- **What stays in view.** `scene.rs` builds the roof in `setup`. In `main.rs`, `animate` hides it with Roofs off, during inspection of that building or below a 45 m span. Inspection below 90 m also hides walls on the camera side. The separate Cutaway control hides all walls. `interior.rs` batches the furniture with the floor in `build`, so tall shelves stay up even when their wall disappears. `props.rs` handles harbour clutter in `build`.
- **Repeated detail.** [resident.png](../resident.png) shows the low bed and table close up. [shopfront.png](../shopfront.png) shows just three long tables. Today `furniture.rs` uses `kind` and `layout` to fill the cafe with 18 tables and 64 chairs. `Piece::blocks` puts a runner and plant on every table and 15 individually lidded jars on each shelf. At 12 triangles per box in `infra.rs` (`Soup::boxed`), one stocked shelf costs 432 triangles. *Inference* — those repeated light and dark marks will compete with hands and faces more than the grouped clutter in r118 and r244.
- **After dark.** In [changed-plans.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/why-readout/changed-plans.png) a bright rectangle and a hard-edged pool stand out beside Cloud. The bed and table are dim. In `lights.rs`, `build` adds unlit outer panes and outdoor pools. `shine` shows them in low sun or fog when someone inside is awake and staying put. Neither lights the indoor work surface. `scene.rs` sets the shared sun and ambient light in `atmosphere`.

## Targets

*Inferred design choices.* Keep the warmth in the wood, bedding and light falling on a task. At normal play zoom, look for the resident first, then the object they are using. The colours below are proposed sRGB material inputs before lighting. Dimensions and counts follow Tango's room data and current furniture footprints. Triangle limits are proposed budgets.

| Room | Inside wall | Floor | Where to make the change |
| --- | --- | --- | --- |
| Home | Chalk `#deddd1` | Honey-brown boards `#a68c72` | `style.rs` · `LIMEWASH`, `HOME_BOARDS` |
| Cafe | Chalk `#deddd1` | Worn oak `#a39481` | `style.rs` · `LIMEWASH`, `WORN_BOARDS` |
| Workshop and inspection rooms | Chalk `#deddd1` | Grey-brown boards `#928c80` | `style.rs` · `LIMEWASH` and a workshop board set, `interior.rs` · `build`, `floor` |

In `interior.rs`, keep the matte finish, dark cut edge and staggered boards. Vary each board by at most six steps per RGB channel around its floor colour. Keep the floor continuous from the threshold to the beds or work stations, with the loft stair opening clear. In `Wall::mesh`, keep exterior paint off the inner face even at the door.

**Furniture.** Use `furniture.rs` (`layout` and `Piece::blocks`) for each row unless indicated. Sizes are width × depth × height in metres, including protruding parts. Each limit covers one piece with its dressing. Room totals exclude the shell, floorboards, residents and changing stock.

| Room and piece | Count | Size in metres | Max triangles each | Shape and detail |
| --- | ---: | --- | ---: | --- |
| Tern bed | 2 | 2.00 × 3.53 × 1.44 | 96 | Low oak frame, one pale pillow, one broad folded quilt in faded red or teal |
| Tern stove | 1 | 2.18 × 1.86 × 3.48 | 144 | Iron body on a slate hearth, narrow flue, one light pot against the dark top |
| Tern table | 1 | 3.20 × 1.46 × 1.23 | 120 | Thick top at 0.95 m, four legs, one cup near an end |
| Tern mat | 1 | 6.20 × 4.60 × 0.04 | 60 | Quiet blue-grey weave under the chairs, two narrow bands at each end in `interior.rs` · `floor` |
| Tern and cafe chair | 4 and 64 | 0.80 × 0.80 × 1.17 | 72 | Plain seat and one low back rail |
| Tern, cafe and workshop shelf | 1, 2 and 1 | 4.02 × 0.95 × 2.65 | 180 | Open uprights and four boards, up to three groups of jars with a gap between groups |
| Cafe table for four | 14 | 2.92 × 1.46 × 1.23 | 96 | Leave most tops bare, put a cup on the occasional outer table |
| Cafe table for two | 4 | 1.38 × 1.46 × 0.98 | 72 | Short top with a single cloth strip |
| Cafe counter | 1 | 9.00 × 1.52 × 1.25 | 84 | Long pale edge over subdued teal panels, clear top for the day's goods |
| Cafe range | 1 | 4.18 × 1.86 × 3.48 | 144 | Wider version of the home stove behind the counter |
| Workshop bench | 6 | 2.70 × 1.50 × 1.70 | 72 | Grey top at 1.20 m, one dark tool at the end, centre clear for hands |
| Workshop crate | 4 | 1.19 × 1.19 × 1.15 | 24 | Plain box and slightly wider lid |
| Inspection bench | 1 | 2.70 × 1.50 × 1.70 | 72 | Same bench as the main workshop |
| Repair bench | 1 | 2.70 × 1.50 × 2.80 | 288 | Keep the tool rail at the back of the bench and the pale paddle in the vice |

- **Tern, 984 triangles.** In `content/rooms/reach/0013-reach-tern.toml` the 20 × 14 m home has beds at (−5, −4) and (5, −4). Keep one bed per authored spot in every home. Keep `furniture.rs` · `home_table` aligned with `activity.rs` · `STOOLS` and `seat`. Leave a clear view of a seated resident over the cup.
- **Cafe, 6,828 triangles.** Keep the 32 × 22 m room in `0001-reach-cafe.toml` open down the middle. Preserve the three assigned groups in `content/services/0000-reach-main.toml` and the 1.7 m seat spacing in `furniture.rs`. Keep `COUNTER` shared with `goods.rs` · `build` and `activity.rs` · `station` so the server, food and counter line up.
- **Workshop, 708 triangles.** In the 32 × 22 m `0005-reach-workshop.toml` room, follow `activity.rs` · `bench_x` along the back and group supplies at the side. Budget the two 8 × 8 m rooms in `9998-reach-prep-room.toml` and `9999-reach-repair-room.toml` separately at 72 and 288 triangles. Each gets just its own bench.

**Light and visibility.** In `lights.rs` · `build` and `shine`, keep the existing occupancy rule. By day aim for cool window light on the floor. After dusk try one soft pool of warm light across the occupied table or bench, fading out within 2 m. Keep the far wall cool. When everyone sleeps, let the pillow and quilt stay distinct in the blue ambient light. In `interior.rs` · `build`, let a tall shelf hide with its supporting wall if it covers a resident when the camera turns.

**Check at normal play zoom.** Revisit seed 42 at minute 5100 with resident 0 and at minute 2530 with resident 65. With labels hidden, can you find Eva between the beds and table? Centre the view on Cloud and turn the camera a quarter turn. Check that a cut wall takes its lit panes with it. In a busy cafe and workshop, look for the server among the diners and check that you can tell which end of the bench a worker is using.

## Open questions for the operator

1. Should some homes have timber-lined walls like r172, or should all homes share chalk walls with the warmth confined to furniture and floors?
2. When a shelf hides a resident, should it disappear with the near wall or stay visible at half height so the observer can still see where supplies are kept?
