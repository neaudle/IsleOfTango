# Landmark forms

Four named landmarks now have a form you can recognise without their label. One source,
`crates/sim_core/src/geography/landmark_forms.rs`, holds their positions. The relief, the
outpost trails, which say how a walker enters, and Preview's scenery
(`crates/sim_preview/src/ruins.rs`) all read it. The keys, names and outpost room keys
are the same as before.

The military works are inert historical ruins. They have no guns, no aircraft and no
working parts.

| Landmark | Pin (x, y m) | Form | Way in |
| --- | --- | --- | --- |
| Basalt Cut | 4900, −3200 | A quarry bench cut into the slope. Its floor sits 9 m below the natural ground at the pin, and at seed 42 it is about 65 m long. It has two side walls and a back face up to about 17 m high. Seven bands show in the walls: hard dark flows stand out, and red scoria and pale ash between them have worn back. The beds dip gently towards the mouth. There are blocks of scree along the foot of the walls and a stack of squared blocks near the mouth. | The mouth, 32 m down the axis (4870, −3211) |
| Old Airstrip | 23800, −800 | A 3 km runway, 44 m wide, on levelled ground. Grass breaks through the worn panels near the ends. The centreline dashes have faded and the threshold bars remain. Whitewashed edge stones mark the sides. A taxi link leads to a 190 × 90 m hardstand of cracked slabs. Beside the gate are the base of a hut, its wall stubs and fallen rusted ribs. | The gate (23800, −560), then the hardstand centre (23800, −640), then up the taxi link |
| Cape Gun Battery | 9500, −6940 (middle pit) | On the north cliff top, about 90 m back from a drop of about 170 m at seed 42. Three empty circular gun pits stand at (9380, −6945), (9500, −6940) and (9620, −6948). Each has a broken parapet, a rear opening, empty recesses and a bare holdfast ring. Two earth-covered shelters stand between the pits, and an observation post sits at the edge (9500, −6985). | The rear track (9500, −6840) |
| South Pillbox Line | 24450, 4440 (fourth pillbox) | Six hexagonal pillboxes along the bluff top of the south coast east of Lantern Bay: (22700, 3080), (23300, 3860), (23900, 4150), (24450, 4440), (25100, 4150) and (25700, 3880). A worn path joins them. Their embrasures face the sea and their doorways face inland. The west end is half silted up and the east end has slumped. Anti-tank cubes lie on the shore shelf below the pin. | Along the line, from the end nearer the road |

The pin moved for two landmarks. Cape Gun Battery moved from (9500, −6400), which was about 600 m inland, to the cliff top. South Pillbox Line moved from (24000, 800), which was 3.5 km inland, to the coast. The surveyed `z` values now match the seed 42 ground.

## Ground

- The cut and the ruin footings are applied after Ground's 70 m averaging, as at West Stack, so the floor stays flat and the walls stay steep. The floor is level at `natural(pin) − 9`. Walls rise 6 m per metre outward from the edge of the floor. Downhill, where the natural ground lies below the floor, the cut opens out.
- Each pillbox, gun pit and the post has a 4 m knoll footing within 12 m. With any seed's coastline, the ruin and the pin stay on dry land. At seed 42 the footing changes nothing, because the bluff stands 70 to 85 m high.
- At Driftbank strand (21740, 1220), the regional ground stays at or above the surveyed 3 m across the 45 × 18 m strand. The shelf blends into the natural coast over the next 80 m. The settlement foundations still set the local floor heights.
- The airstrip levelling now includes the hardstand and taxi link.
- Preview's decorative height detail fades out over all four forms (`preview_flat`). The cut has a fine 2.5 m mesh window, (4790..4960, −3270..−3150).
- Island labels are drawn at ground height on the pin instead of at sea level.

## Validation

At seed 42, minute 5100, at normal play zoom:

- `--capture-town 4880 -3205 260` shows Basalt Cut.
- `--capture-town 23800 -700 900` shows the runway, hardstand and gate.
- `--capture-town 9500 -6930 400` shows the battery on the cliff.
- `--capture-town 24300 4300 2200` shows the pillbox line along the coast.
- The island preset shows the four labels on their places.

Tests:

- `sim_core` lib `geography::landmark_forms::tests::each_form_puts_its_pin_on_the_shipped_landmark`
- `geography::landmark_forms::tests::the_cut_is_a_floor_with_steep_walls_and_the_ruins_stand_on_land`
- `geography::exposed_water_and_shelter`, which checks land and water at the pins over 256 seeds
- `sites::tests::outposts_are_a_walk_away_by_the_regional_roads`
- `sim_preview` bin `ruins::tests::forms_stand_where_the_landmarks_are_pinned`
- `terrain::tests::west_stack_mesh_retains_the_shared_cliff_and_water_gap`

Heights were sampled from a standalone port of the regional relief. The port leaves out
lava and the mainland spine, neither of which affects these sites at seed 42. The
in-engine figures, frame time and captures are pending.
