# Style pass: the harbour, piers and boats

This pass sets how the waterfront should look. It answers question 5 of the [playtest pass](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#needs-the-style-folder): is the harbour a working industrial port or a small timber fishing landing, and how big should piers, boats and lifting gear be?

**Answer: a small timber fishing landing.** Every reference that shows a settlement the size of the island's hamlets has a short, narrow timber jetty or a bare beach, a few open boats of 4 to 7 m, and no cranes or containers. Heavy port gear appears in only two references, and both show something far larger than a hamlet. Targets: a pier **4 m wide**, rowing boats **4.5 m by 1.6 m**, open fishing boats **7 m by 2.4 m**, and one hand derrick no taller than 4.5 m. A derrick is a simple crane: one post and one swinging arm.

**How this was done.** The catalogue in [README.md](README.md) was read in full. Twenty-one images were opened and looked at. Sixteen are tagged for the harbour: r19, r35, r54, r72, r101, r114, r119, r122, r160, r192, r206, r240, r255, r257, r258 and r283. Five more were opened because the catalogue mentions a boat, a pile bridge or stacked crates: r46, r51, r89, r161 and r179. The seventeenth tagged image, r260, shows a walled city with no water and was read through the catalogue only. The rest of the set is character art, interiors and inland scenes. It was skimmed through the catalogue for boats, piers and quay goods, and nothing more was found.

Words used below: a *pile* is a post driven into the seabed that holds the pier up. A *bent* is one row of piles across the pier. A *bollard* is a short post that a boat is tied to. The *quay* is the solid edge where land meets the harbour water, and the *apron* is the flat working ground behind it. *Beam* is a boat's width. The *gunwale* is the top edge of a boat's side.

Three kinds of value appear below:

- `#rrggbb` with no mark is a swatch quoted from the private `measurements.md`.
- A size in metres from a reference is always *(inferred)*: it was worked out from a person, a seated figure or a vehicle in the same image, taking a standing adult as 1.7 m. Treat it as good to about one part in four.
- `#rrggbb` *(by eye)* is a colour estimated while looking.

The preview's default camera matters for every size. It shows 316 m of ground from top to bottom (`main.rs`, `View::default`, `span: 316.`), so one pixel covers about 0.3 to 0.6 m. A 4.5 m boat is 8 to 15 pixels long. Anything under half a metre is a dot.

## What the references show

### Port or landing

- The two hamlets closest to the island have no port works at all. r240 shows about fifteen houses and sheds above a calm fjord. Grass runs down to a dark shingle beach, and there is no quay wall, no paved yard and no crane. r255 shows a few huts on a snowy shore with one thin jetty.
- Where a village does have a built edge, it is small and made by hand. r192 has a low stone platform with steps and a row of posts joined by a sagging rope, a few metres across. r72 has a stone causeway on low arches.
- Industrial gear appears only at a much larger scale. In r101 the docks, long sheds and ships sit across the bay from a town of several hundred buildings, and the near shore of the same bay is a plain beach with a road. r160 is an offshore platform on concrete legs, not a harbour.
- The largest vessel in the set is a small tug, in r257 and r258. It is about 15 to 18 m long *(inferred from the figures on deck in r258)*. Nothing ship-sized is moored at any small settlement.
- No reference shows a shipping container, a gantry crane or a fork-lift (r101, r240, r255, r192, r206 were checked for them).
- Lifting and loading at this scale is done by hand, with rope and simple frames. r35 and r283 show a vehicle moved over water on a raft of inflatable boats, with ropes, ladders used as ramps, and men holding lines. No small-landing image shows a derrick (r240, r255, r192).

### Piers and jetties

- Piers are timber and narrow. The jetty in r255 is about 1.5 to 2 m wide *(inferred from the figure standing near it)* and a few boat lengths long. The pile bridge in r51 carries one vehicle at a time, so its deck is about 3 to 3.5 m wide *(inferred)*.
- The widest deck is a town promenade, not a working pier. r122 shows a plank deck about 5 to 6 m wide *(inferred from the seated figure and the bench)*, with a bench, a bin and lamps on it.
- Decks sit low over the water. In r122 a seated figure's feet hang just above the surface, so the deck is under 1 m up *(inferred)*. The jetty in r255 is close to the ice. The bridge in r51 is higher, about 2.5 m or more *(inferred from the vehicles)*.
- Deck boards read as lines, not as slabs. In r122 the boards run along the pier and are about a hand's width to 0.2 m each *(inferred)*, so from above the deck is one colour with fine stripes.
- Weathered timber is grey, not orange. The unlit deck in r122 is `#8d807a`. The bridge in r51 is a dull grey-brown against turquoise water. The unpainted sheds in r240 are silver-grey, near its swatches `#888773` and `#a9ada7`.
- A working deck has a low rail or none. r51 has a post-and-rail fence about 1 m high *(inferred)* on both sides. r122 has no rail on the water side, only lamps and a mooring bollard. r255 has a few thin poles.

### Piles and bollards

- Piles are dark, round and slim. In r206 they are near-black brown, close to the swatch `#333129`, and about 0.3 to 0.4 m thick *(inferred from the rower beside them)*.
- Piles stand in tight groups with bracing. r51 has a bent of three or four piles about every 2.5 m *(inferred from the vehicle length)*, tied together with crossed diagonal braces.
- Free-standing piles rise above head height and end unevenly. In r206 the tops stand about 2 to 2.5 m above the water *(inferred)*, each at a slightly different height, some leaning, with flat sawn tops that catch the light.
- Old stumps stand alone in the water near a pier. r206 has two or three broken piles away from the main group.
- The waterline is marked by a darker band. The legs in r160 are stained dark at the bottom with pale patches above. The rocks in r72 and r54 carry dark weed at water level.
- Mooring bollards are small and plain. r122 has one twin bollard, two short dark cylinders on a base plate, about 0.4 m high *(inferred)*. The posts on the quay in r192 are waist high and joined by rope.

### Quay clutter

- No reference shows fishing nets, fish boxes or net floats on a quay (all sixteen tagged images were checked, among them r240, r255, r122 and r206). Every net, box and float in this document is therefore inferred from the subject, not seen.
- What the references do show at the water's edge is little and practical. r122 has a bench, a bin, a flask, a fishing rod and a gull. r255 has gulls on posts, a warning sign, a bicycle against a hut and a tall vertical sign on the main building.
- Rope is the commonest working prop. r35 shows coiled and thrown lines. r114 shows a coiled anchor line on the foredeck and a mooring line running out to a small dark float. r54 shows a coil on the deck of a skin boat.
- Old tyres serve as fenders. A fender is a soft bumper between a hull and a pier. r257 and r258 show a row of tyres along the whole side of the tug.
- Stacked crates are the nearest thing to fish boxes. r46 shows orange plastic crates stacked two wide and four high beside a tent, each about 0.5 m across *(inferred)*.
- Loose gear rides in or on the boats, not on the quay. r119 has oars and a small box at the stern. r114, r35 and r283 have outboard motors. r35 has a red fuel can. r179 has a basket and a lantern on a bent pole at the bow of a raft.
- Floating marks are few, small and dark or dull. r206 has two or three small barrels or buoys low in the water. r114 has one float no bigger than a fist.
- Waterfront sheds are plain and grey. r19 shows a depot of grey corrugated sheet with a roller door and a canopy. r240 shows small weathered timber sheds a few steps from the beach.

### Boat shapes and sizes

- The standard boat is an open rowing boat about 4 to 5 m long and 1.5 m wide *(inferred from the seated figures)*. r119 shows one from above: a pointed bow, a flat stern, a thick top edge, two seats and a short covered foredeck. r206 shows two more with a raised, pointed stem at each end.
- The next size up is an open motor boat about 7 m long and 2.3 m wide *(inferred from the swimmer beside it)*. r114 shows it from directly above: one pointed hull shape, a flat stern with an outboard, and a canvas cover over the middle. It has no cabin.
- Hulls are curved in plan. In r114 and r119 the sides bow out from the stern and meet at a point, and the widest part is just behind the middle. No boat in the set is a rectangle with a wedge added (r114, r119, r206, r192).
- Boats sit low. The gunwale in r119 and r206 is about 0.4 to 0.5 m above the water *(inferred)*, and a seated person's shoulders are the highest thing aboard.
- The third type is a long, narrow skin boat for one or two paddlers, 5 to 6 m long and well under 1 m wide *(inferred)*, with an upturned, split bow (r54, r89, r161). [kit-models.md](kit-models.md) reads these the same way.
- A larger work boat exists once. The tug in r257 and r258 has a high bow, a low open stern, a two-level wheelhouse set forward of the middle, one mast and one funnel. Its wheelhouse is about a third of its length.
- Boats at a village rest on the shore or a jetty in ones and twos. r192 shows two or three long boats with curled stems drawn up by a spit. r255 shows one small boat at the jetty end. r240 shows none on the water.

### Boat colours

- Small boats carry two or three flat colours in clear bands. In r119 the gunwale and inside are red-brown, the outer planking is pale grey-white with one near-black band, and the foredeck is pale blue-grey. [kit-models.md](kit-models.md) measured the red-brown at `#895951` and the blue-grey at `#7aabbe`.
- One boat is a single warm accent on cool water. r114 has a pale yellow hull, about `#d8c26a` *(by eye, as in [palette.md](palette.md))*, with a grey cover, on water of `#379f7c`. The skin boat in r54 is a dull yellow ochre on grey-green surf.
- Working boats are dark below and pale above. The tug in r257 has a dark hull and an off-white wheelhouse, with red only on the mast and trim.
- Unpainted boats are very dark. The rowing boats in r206 are tarred brown-black, close to `#333129`. The long boats in r192 are dark silhouettes.
- Utility craft are plain grey. The inflatable boats in r35 and r283 are a mid grey near `#909397`.
- A two-colour split with one small mark reads well on a working vehicle. r19 shows grey-teal below, cream above and one yellow badge. *(Inferred: the same split suits a boat hull.)*

### Pier lights

- Pier lights are warm, low and many. r122 has lamps about 1.1 m high *(inferred from the seated figure)* along both edges of the deck, about 5 to 6 m apart *(inferred)*. Each has a black post and a glowing yellow top, about `#f6d86b` *(by eye)*.
- Each low lamp lights only the boards near it. The pools in r122 are 3 to 4 m across *(inferred)* and barely touch. The water beside the pier stays dark blue, `#39436a`.
- Tall lamps are few. r122 has two or three posts about 5 m high *(inferred)* with one or two arms and a shaded head that throws light down. r255 has one lamp on a tall pole at the root of the jetty.
- Warm light is a small part of the picture. r122 measures 6% warm pixels against 62% cool, and its lightness runs only from 0.24 to 0.48.
- Buildings and boats carry their own lamps. r19 has a shaded lamp hanging under the depot canopy. r179 has a lantern on a pole at the bow. The tug in r258 shows lit wheelhouse windows.

## Where the preview differs today

All files are in `crates/sim_preview/src`. The code has changed since the playtest, and no capture has been taken since. [harbor.png](../harbor.png), [preview-shore/harbor-before.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/preview-shore/harbor-before.png) and [preview-shore/harbor-after.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/preview-shore/harbor-after.png) all still show the 14 m wide pier, six containers, two orange gantries and box boats. Everything marked *(code only)* below was found by reading the code and needs a fresh capture to confirm.

**Already in line with the references.**

- The containers and gantry cranes are gone. `scene.rs::setup` ("Waterfront landing apron") now draws six pallets of fish boxes in the weathered colours of `FISH_BOXES`, and one timber derrick in grey `DERRICK` *(code only)*.
- The pier is narrower. `scene.rs::PIER_WIDTH` is 6 m, down from 14 m *(code only)*.
- The piles no longer poke through the deck. `scene.rs::pier_piles` stops each one just under the deck top *(code only)*.
- The pier lamps have posts and heads. `scene.rs::setup` draws a post, a dark head and a lit pane at each position from `scene.rs::pier_lamps` *(code only)*.
- The moored boats have a bow. `scene.rs::setup` adds a `prism` wedge to each hull and uses `BOAT_BEAM` of 3 m *(code only)*.

**Still different.**

- **The pier is long and its deck is high.** `scene.rs::PIER_LENGTH` is 158 m. About 100 m of that stands over water, and the other 58 m lies on top of the apron. The references show jetties of a few boat lengths (r255) and a promenade of a few tens of metres (r122). The deck top is at 0.14 m and `water.rs::LEVEL` is −3.2 m, so the deck stands 3.3 m above the water. Reference decks stand under 1 m to about 2.5 m up (r122, r255, r51). No ladder or steps lead down to the boats *(code only)*.
- **6 m is a promenade width.** It matches the town pier in r122, not the working jetties in r255 and r51, which are 2 to 3.5 m.
- **The piles are thick, blue and far apart.** `scene.rs::pier_piles` draws 0.6 m square posts in `style.rs::SLATE` (`0x2f4558`, a blue slate) in nine pairs 11 m apart, with no bracing. The references show round, tar-brown piles 0.3 to 0.4 m thick in braced groups every few metres (r206, r51). No pile rises above the deck, so the uneven row of tall posts in r206 is missing.
- **The deck is orange and striped in slabs.** The deck is `style.rs::WOOD` (`0xa6714a`). At Kettle Reach, `scene.rs::setup` lays 35 boards, each 4.36 m long, in four tan colours. Reference decks are grey timber with fine board lines (r122, r51, r240). The old captures show the slab stripes clearly ([harbor.png](../harbor.png)). Lantern Bay's pier gets no boards and no edge rails at all *(code only)*.
- **The bollards float and half stand on land.** `props.rs::build` puts 11 bollards on each edge at a height of 0.55 m, but the deck top is at 0.14 m, so they hang 0.1 to 0.4 m above the boards *(code only)*. Four of each 11 stand landward of the quay wall, where no boat can reach them. The life rings are flat squares 0.9 m across, and one of the three is also on land *(code only)*.
- **The apron is a large concrete yard.** `scene.rs::setup` draws two grey slabs (`0x687474` and `0x747b77`) that together cover about 80 m by 51 m, larger than the whole built area in r240. The references show a beach, a few metres of stone, or nothing (r240, r192, r255). The captures show this yard as the biggest flat shape in the harbour ([harbor.png](../harbor.png)).
- **The fish boxes are far from the fish.** The six pallets in `scene.rs::setup` stand at the road end of the apron, about 70 m from the quay edge *(code only)*.
- **The derrick is tall and does not reach the water.** `scene.rs::setup` gives it a 7 m mast and an 8 m boom. Its foot is 9.5 m behind the quay face, so by the numbers the boom tip stops about 3 m short of the water *(code only)*. No reference supports a mast taller than the houses beside it (r240, r255).
- **Crates and barrels are oversized and bright.** `props.rs::build` takes half-sizes, so its "crates on pallets" are 2.6 m by 2.0 m and 1.1 m high, stacked up to three high. Its barrels are 0.9 m across in clear blue `0x3f6a8a` and red `0x8a3f2f`. The nearest reference goods are crates about 0.5 m across (r46).
- **Cargo is drawn twice.** `kenney.rs::harbour` adds a kit barrel and crate (`CARGO`) on the deck every 14 m as well. [kit-models.md](kit-models.md) reports this and the kit's bright pastel colours.
- **Two fleets share one pier.** `scene.rs::setup` moors four box boats tight against the pier, and `kenney.rs::harbour` moors about seven kit rowing boats and canoes in a second row 8.6 m from the centre line *(code only)*. The references show ones and twos (r255, r192). *(Since changed: `kenney.rs::harbour` now moors three or four of the project skiffs per pier in ones and twos, from `skiff_berths`.)*
- **The box boats are too big and too boxy.** Each is 8.7 m long with its bow, 3 m wide, straight-sided, and carries a cabin 2.2 m long with a dark roof. The reference fishing boat is 7 m by 2.3 m, curved in plan and open (r114). The hull paints (`0x4f7f7c`, `0x5f84a2`, `0x84403c`, `0x6d7a6a`) are in line with [palette.md](palette.md), but there is no dark band, no pale inside and no white or yellow boat (r119, r114).
- **The sea-leg boat does not match the moored ones.** `boat.rs::build` draws a kit rowing boat about 5.1 m long, with a box stand-in in brown `0x704a35`. It is a third kind of boat next to the two fleets above. *(Since fixed: the sea leg and the moored rowing boats both use `models/tango/skiff.glb`.)*
- **The pier is lit from two points.** `scene.rs::pier_lamps` returns two lamps 4.3 m up, both within 60 m of the quay, each with a `PointLight` range of 34 m. The seaward 50 m of the pier has no lamp *(code only)*. r122 lights a pier with many low lamps and small pools. [night.png](../night.png) does not frame the harbour, so no capture shows the pier at night.
- **Nets lie where no shed stands.** `props.rs::build` places its net piles and float stacks "beside the boat shed" at both towns, but `scene.rs::setup` builds that shed only at Kettle Reach *(code only)*.
- **The mooring buoys are large and bright.** `props.rs::build` draws six drums 1 m across in orange-red `0xd9532f` and yellow `0xf1b851`. Reference floats are small and dull (r206, r114).

## Targets

All files are in `crates/sim_preview/src`. Every number that does not come straight from a reference is marked *(inferred)*.

### Pier

| What | Today | Target | File | References |
| --- | --- | --- | --- | --- |
| Deck width | 6 m | **4 m** (3.5 to 4.5). Wide enough for two residents and a hand cart to pass, narrow enough to read as a jetty. | `scene.rs` (`PIER_WIDTH`, and the range in the test `pier_is_a_narrow_walkway_with_piles_under_the_deck`) | r51, r255, r122 |
| Pier head | none | One wider platform at the seaward end, **6 m by 10 m** *(inferred)*, for the bench, the lamp and the boxes waiting for a boat. | `scene.rs` (`setup`) | r122 |
| Length | 158 m | No change in this pass. `terrain.rs::basin` and the bollard line depend on it. See open question 1. | `scene.rs` (`PIER_LENGTH`) | r255, r122 |
| Deck colour | `0xa6714a` | Silvered timber, about `0x8d8273`, for the pier only. `style.rs::WOOD` stays for other timber. | `scene.rs` (`setup`) | r122, r240, r51 |
| Boards | 35 slabs, 4.36 m each | Strips about 1 m long across the deck in three close greys (`0x857a6c`, `0x92877a`, `0x7d7468` *(by eye)*), at both towns. Real boards are too fine to see at this camera. | `scene.rs` (`setup`) | r122 |
| Deck height | 3.3 m above water | No change in this pass. Add two ladders per side and one low landing stage, **1.0 m** above the water and 2 m by 6 m *(inferred)*, so boats have a way up. See open question 2. | `scene.rs` (`setup`) | r122, r255, r35 |
| Edge | kerb rail at Kettle Reach only | A low kerb, 0.2 m high, on both piers. No handrail on the working side. | `scene.rs` (`setup`) | r122, r51 |

### Piles and bollards

| What | Today | Target | File | References |
| --- | --- | --- | --- | --- |
| Bearing piles | 0.6 m square, 11 m apart, slate blue | **0.32 m** thick, in bents of two every **5.5 m**, with one diagonal brace per bent. Top at the underside of the deck, so about **2.9 m** shows above the water. | `scene.rs` (`pier_piles`) | r51, r206 |
| Mooring piles | none | One tall pile outside the deck edge every 11 m on each side. Top **1.0 m above the deck**, which is **4.3 m above the water**, varied by up to 0.15 m so the row is uneven. A paler flat top. | `scene.rs` (`pier_piles`, `setup`) | r206 |
| Pile colour | `0x2f4558` | Tarred brown-black, about `0x383530`. The lowest 0.5 m above the water one step darker, `0x26241f` *(by eye)*. | `scene.rs` (`setup`) | r206, r160, r72 |
| Stumps | none | Two or three broken piles, 0.5 to 1.2 m above the water, a few metres off the pier head. | `props.rs` (`build`) | r206 |
| Bollards | 11 per side, floating, four on land | Remove the ones landward of the quay wall. Remove any that share a spot with a mooring pile. Seat the rest on the deck top. Keep the size (0.56 m across, 0.77 m high) and the iron colour `0x2b2f35`. Add two on the quay edge. | `props.rs` (`build`) | r122, r192 |

### Boats

| Boat | Length | Beam | Shape | File | References |
| --- | --- | --- | --- | --- | --- |
| Rowing boat | **4.5 m** | **1.6 m** | Open. Pointed bow, flat stern, thick gunwale, two seats, oars laid inside. Gunwale 0.45 m above the water. | `kenney.rs` (`harbour`), `boat.rs` (`build`) | r119, r206 |
| Fishing boat | **7 m** | **2.4 m** | Open. Sides curved in plan, widest just behind the middle. No cabin: a canvas cover or a waist-high shelter at most. An outboard at the stern. Gunwale 0.6 m above the water. | `scene.rs` (`setup`, `BOAT_BEAM`) | r114 |
| Skin boat | 5.5 m | 0.7 m | As [kit-models.md](kit-models.md) sets out. Kept ashore on a rack, not moored *(inferred)*. | `kenney.rs` (`harbour`) | r54, r89, r161 |
| Work boat | 14 to 16 m | 4.5 m | At most one in the whole preview, and only if the operator wants it (open question 4). High bow, wheelhouse a third of the length, tyres along the side. | `scene.rs` (`setup`) | r257, r258 |

- **How many.** Two fishing boats and three or four rowing boats per pier, in one row, with gaps *(inferred from the ones and twos in r255 and r192)*. Draw each boat once: the `scene.rs` boats become the fishing boats, and the kit boats become the rowing boats.
- **One boat for the sea leg.** `boat.rs::build` should draw the same rowing boat that is moored at the pier, in the same colours.
- **Colour layout.** Each boat has one hull paint, one darker band under the gunwale, and a pale inside (r119). No boat has more than three colours.

| Part | Colour | Source | References |
| --- | --- | --- | --- |
| Hull paint, one per boat | `PAINT[0]` to `PAINT[3]` and oxblood `0x84403c`, as [palette.md](palette.md) proposes | `style.rs` (`PAINT`) | r119, r114 |
| White boat, about one in four | `0xd8cfb4` (lime wash, `PAINT[5]`) with a near-black band | `style.rs` (`PAINT`) | r119, r257 |
| Yellow boat, at most one per pier | about `0xc9b266` *(by eye, a step quieter than r114's `#d8c26a`)* | `scene.rs` (`setup`) | r114, r54 |
| Tarred boat, about one in four | `0x383530`, no band | `scene.rs` (`setup`) | r206, r192 |
| Band under the gunwale | `0x2b2f35`, 0.15 m deep | `scene.rs` (`setup`) | r119 |
| Inside and thwarts (the seats) | pale timber `0xb9b09a`, already used for the cabin | `scene.rs` (`setup`) | r119, r114 |
| Canvas cover | grey `0x9aa39a` *(by eye)* | `scene.rs` (`setup`) | r114 |

### Lifting gear

- **Keep one derrick, and make it small.** Mast **4 m**, boom **4.5 m** *(inferred: no reference shows one, so it should stay below the eaves of the nearest shed)*. Keep the silver-grey `DERRICK` timber. File: `scene.rs` (`setup`).
- **Move it to the water.** Stand the foot within 1.5 m of the quay face so the boom swings over a moored boat. File: `scene.rs` (`setup`).
- **Nothing else lifts.** No cranes, gantries, containers or fork-lifts anywhere on the island (r240, r255, r192).

### Quay props

| Prop | Decision | Detail | File | References |
| --- | --- | --- | --- | --- |
| Fish boxes on pallets | Keep, move | Same size and `FISH_BOXES` colours. Put four pallets within 6 m of the quay edge and two on the pier head. *(Inferred: no reference shows fish boxes.)* | `scene.rs` (`setup`) | r46 |
| Large crates on pallets | Remove | The 2.6 m crates read as freight. The fish boxes replace them. | `props.rs` (`build`) | r46, r240 |
| Barrel clusters | Keep one, recolour | One cluster of three by the shed, 0.6 m across and 0.9 m high, in barrel timber `0x8c6441` with iron bands, as [kit-models.md](kit-models.md) sets out. | `props.rs` (`build`) | r206 |
| Kit barrels and crates on the deck | Remove | Drawn twice today. The deck stays clear for walking. | `kenney.rs` (`harbour`, `CARGO`) | r122 |
| Net piles | Keep, shrink | 2 m by 1.5 m and 0.4 m high, dull green `0x5d6b55`. One on the pier head, one by the shed. Only where a shed stands. *(Inferred.)* | `props.rs` (`build`) | r240 |
| Net floats | Keep, fewer | Three or four per pile. This orange `0xe8762c` is the one bright accent on the quay, so nothing else nearby is orange. *(Inferred.)* | `props.rs` (`build`) | r46, r114 |
| Fish-drying racks | Keep | No change. *(Inferred: a fishing hamlet's own prop, not seen in any reference.)* | `props.rs` (`build`) | r240 |
| Life rings | Keep two, reshape | A round ring 0.7 m across on a post at the pier root and the pier head. Red-orange with white quarters. | `props.rs` (`build`) | r258 |
| Mooring buoys | Keep three, shrink | 0.5 m across, one dull red `0x8f5f52`, two tarred. | `props.rs` (`build`) | r206, r114 |
| Tyre fenders | Add | Dark rings 0.7 m across on every second mooring pile and along the quay face. | `props.rs` (`build`) | r257, r258 |
| Mooring lines | Add | One thin line from each boat's bow to the nearest pile or bollard. | `scene.rs` (`setup`) | r114, r35 |
| Rope coils | Add | A flat coil 0.6 m across beside every second bollard, pale hemp `0xb9a98a` *(by eye)*. | `props.rs` (`build`) | r35, r114, r54 |
| Ladders | Add | Two per side of the pier, deck to water, 0.5 m wide. | `scene.rs` (`setup`) | r35, r283 |
| Bench | Add | One plain plank bench on the pier head, facing the sea. | `props.rs` (`build`) | r122 |
| Oars and outboards | Add | Two oars laid in each rowing boat. A dark outboard on each fishing boat's stern. | `scene.rs` (`setup`), `kenney.rs` (`harbour`) | r119, r114, r283 |
| Fuel can | Add | One dull red can by the derrick. | `props.rs` (`build`) | r35 |
| Hauled-out boats | Add | One or two rowing boats upside down on the shingle beside the slip. *(Inferred from the boats on the shore in r192.)* | `props.rs` (`build`) | r192, r240 |
| Harbour sign | Add | One tall, narrow painted board on the boat shed's sea-facing wall. | `scene.rs` (`setup`) | r255 |
| Apron slab | Shrink | A working strip **14 m deep** behind the quay edge and as wide as now, in worn stone grey `0x747b77`. The rest goes back to grass and shingle. See open question 3. | `scene.rs` (`setup`) | r240, r192 |

### Pier lights

| What | Today | Target | File | References |
| --- | --- | --- | --- | --- |
| Tall lamps | two, 4.3 m up, both near the quay | Keep two, at **4.3 m**. One at the pier root and one on the pier head. Shaded head, light thrown down. | `scene.rs` (`pier_lamps`) | r122, r255 |
| Low lamps | none | A post **1.1 m** high with a lit top, every **16 m** on alternate edges, about six per pier *(spacing inferred: wider than r122's 5 to 6 m, to suit a working pier)*. | `scene.rs` (`pier_lamps`, `setup`) | r122 |
| Pool size | range 34 m | Low lamps light the deck for about **4 m** around them and leave the water dark. Tall lamps keep a wide, weak reach of about 20 m. If many point lights cost too much, give the low lamps a glowing top and a painted pool on the deck with no real light *(inferred)*. | `scene.rs` (`setup`, `PierLight`) | r122 |
| Colour | `0xffc866` | Keep `style.rs::LAMP`. It is close to the glow in r122. | `style.rs` (`LAMP`) | r122, r255 |
| Shed lamp | paired lamps at the Kettle Reach shed | Keep. One shaded lamp over the door is enough. | `scene.rs` (`setup`) | r19 |
| Boat lamp | none | One small lantern on a pole on one fishing boat per pier, lit at night. | `scene.rs` (`setup`) | r179, r258 |

### Checks before any of this lands

- A fresh seed 42 `harbor` capture from [scripts/capture-visual.py](../../../scripts/capture-visual.py), to replace the three out-of-date captures.
- A close view of one pier, before and after, from the same camera. The `--capture-harbor` camera is too far away to judge a 4.5 m boat, as [kit-models.md](kit-models.md) also notes.
- The same pier at 22:00, since no capture shows the pier lights.

## Open questions for the operator

1. **How long should the pier be?** The references suggest a few tens of metres (r255, r122). Today 100 m stands over water and 58 m lies on the apron. Shortening it means changing `terrain.rs::basin` and the slip, which other code relies on. Is a pier of about 60 m over water worth that change, or should the length stay?
2. **How high should the deck sit?** It is 3.3 m above the water, level with the land. The references sit lower (r122, r255). The targets above keep the height and add ladders and a low landing stage. The other choice is a pier that slopes down to about 1.5 m. Is there a tide in this world that the height should allow for?
3. **May the apron shrink?** A 14 m strip in place of the 80 m yard would let grass and shingle reach the harbour, as in r240. Does the simulation place residents or work on the far part of the apron?
4. **Is there one larger boat?** The simulation has a ferry with eight seats. A work boat of 14 to 16 m, like the tug in r257 and r258, could be that ferry. Or the ferry could be the 7 m open boat, and nothing larger exists. Which is it?
5. **Keep the derrick?** No reference shows lifting gear at a small landing. A 4 m hand derrick is my inference from the subject. It could also go, leaving boxes to be handed up the ladders.
6. **Nets, fish boxes, floats and drying racks.** None of these appears in the references. They are kept because the hamlets fish. If you have pictures of the gear you have in mind, adding them to the reference set would replace the guesses in the quay props table.
7. **Should the two harbours differ?** Today Kettle Reach has the boat shed, the deck boards and the edge rails, and Lantern Bay has none of them. One could stay a timber landing and the other be a stone quay like r192 and r72. Or both could be the same kit.
8. **Kit boats or drawn boats?** [kit-models.md](kit-models.md) proposes recolouring the kit rowing boats. This pass needs a curved 7 m hull that the kit does not have. Should all boats be modelled for the project in one hand, or is a mix acceptable?
