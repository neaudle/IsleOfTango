//! Checks on the project's own GLB props under assets/models/tango/. Each
//! batch of models adds a test that hands its table of files and documented
//! sizes to `check`. Preview itself uses `parse` and `documented` to size
//! the placeholder for a broken model (`asset_watch`), so the module is part
//! of the normal build; the file-reading checks are test-only.
use serde_json::Value;

/// What a model file says about itself, read without loading it into Bevy.
pub struct Glb {
    #[cfg_attr(not(test), allow(dead_code))]
    pub triangles: usize,
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// `metallicFactor` of every material; glTF's default when unset is 1.
    #[cfg_attr(not(test), allow(dead_code))]
    pub metallic: Vec<f32>,
}



/// The JSON chunk of a GLB, or why the bytes are not one.
fn json_chunk(bytes: &[u8]) -> Result<Value, String> {
    if bytes.len() < 20 || &bytes[..4] != b"glTF" {
        return Err("not a GLB file".into());
    }
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    if &bytes[16..20] != b"JSON" {
        return Err("first chunk is not JSON".into());
    }
    let chunk = bytes
        .get(20..20 + length)
        .ok_or("JSON chunk runs past the end of the file")?;
    serde_json::from_slice(chunk).map_err(|e| format!("unreadable JSON chunk: {e}"))
}

/// What a GLB says about itself. `only` limits the bounds and triangles to
/// one `(mesh, primitive)`, as a resident's body part is loaded. A file that
/// is truncated or malformed returns why instead of panicking, so Preview
/// can size a stand-in for it (`asset_watch`).
pub fn parse(bytes: &[u8], only: Option<(usize, usize)>) -> Result<Glb, String> {
    let json = json_chunk(bytes)?;
    let accessors = json["accessors"].as_array().ok_or("no accessors")?;
    let (mut triangles, mut min, mut max) = (0, [f32::MAX; 3], [f32::MIN; 3]);
    let meshes = json["meshes"].as_array().ok_or("no meshes")?;
    for (m, mesh) in meshes.iter().enumerate() {
        let primitives = mesh["primitives"]
            .as_array()
            .ok_or("mesh without primitives")?;
        for (p, primitive) in primitives.iter().enumerate() {
            if only.is_some_and(|only| only != (m, p)) {
                continue;
            }
            let position = primitive["attributes"]["POSITION"]
                .as_u64()
                .ok_or("primitive without positions")? as usize;
            let position = accessors.get(position).ok_or("missing position accessor")?;
            // Unindexed primitives draw their vertices in threes.
            let counted = match primitive["indices"].as_u64() {
                Some(indices) => accessors.get(indices as usize).unwrap_or(position),
                None => position,
            };
            triangles += counted["count"].as_u64().unwrap_or(0) as usize / 3;
            for i in 0..3 {
                let (lo, hi) = (position["min"][i].as_f64(), position["max"][i].as_f64());
                let (Some(lo), Some(hi)) = (lo, hi) else {
                    return Err("positions without min and max".into());
                };
                min[i] = min[i].min(lo as f32);
                max[i] = max[i].max(hi as f32);
            }
        }
    }
    if triangles == 0 || min[0] > max[0] {
        return Err("no drawable geometry".into());
    }
    let metallic = json["materials"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|m| {
                    m["pbrMetallicRoughness"]["metallicFactor"]
                        .as_f64()
                        .unwrap_or(1.) as f32
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Glb {
        triangles,
        min,
        max,
        metallic,
    })
}

/// The documented width x height x depth of a project model, by its path
/// under `assets/models/tango/`, from the same tables the checks below hold
/// every file to. Models sit on y = 0 centred on their origin.
pub fn documented(path: &str) -> Option<[f32; 3]> {
    [
        HOME,
        FOOD,
        HOUSEHOLD,
        WORKSHOP,
        KEEPSAKES,
        TOOLS,
        SKIFF,
        FISHING_BOAT,
        DEPOT_TRUCK,
        VEHICLES,
        SMOKEHOUSE,
        WEATHER,
        TIDE,
        RELAY_PUMP,
        RELAY_GENERATOR,
        SHOP,
        NET_FRAME,
        WASH_HOUSE,
    ]
    .iter()
    .flat_map(|batch| batch.iter())
    .find(|(file, _)| *file == path)
    .map(|&(_, size)| size)
}



type Batch = &'static [(&'static str, [f32; 3])];

/// Batch 1, reference/visual/blender-props/README.md: width x height x depth.
const HOME: Batch = &[
    ("home/home_door.glb", [3.0, 3.8, 1.04]),
    ("home/home_window.glb", [1.0, 1.2, 0.25]),
    ("home/home_loft_stair.glb", [2.0, 4.0, 3.6]),
    ("home/home_chimney.glb", [0.9, 1.4, 0.9]),
    ("home/pantry_cupboard.glb", [1.6, 2.2, 0.7]),
    ("home/storage_cabinet.glb", [1.4, 1.9, 0.7]),
    ("home/wash_stand.glb", [1.0, 1.0, 0.6]),
    ("home/linen_line.glb", [3.0, 2.0, 0.3]),
    ("home/peg_rail.glb", [1.6, 1.9, 0.3]),
];

/// Batch 2: groceries and meal dishes, at most 150 triangles each.
const FOOD: Batch = &[
    ("food/smoked_fish.glb", [0.5, 0.1, 0.2]),
    ("food/dried_kelp.glb", [0.5, 0.15, 0.2]),
    ("food/berry_preserve.glb", [0.14, 0.2, 0.14]),
    ("food/rye_flour.glb", [0.45, 0.6, 0.35]),
    ("food/coarse_salt.glb", [0.25, 0.3, 0.25]),
    ("food/meal_bowl.glb", [0.3, 0.12, 0.3]),
    ("food/meal_loaf.glb", [0.35, 0.18, 0.2]),
    ("food/meal_pie.glb", [0.35, 0.08, 0.35]),
    ("food/meal_flatbread.glb", [0.45, 0.06, 0.3]),
    ("food/meal_skillet.glb", [0.5, 0.1, 0.3]),
    ("food/meal_cakes.glb", [0.3, 0.076, 0.3]),
    ("food/meal_roll.glb", [0.36, 0.1, 0.16]),
    ("food/meal_greens.glb", [0.3, 0.091, 0.3]),
    ("food/meal_bake.glb", [0.43, 0.076, 0.233]),
    ("food/meal_noodles.glb", [0.341, 0.128, 0.24]),
    ("food/meal_pancakes.glb", [0.28, 0.1, 0.28]),
    ("food/meal_platter.glb", [0.42, 0.06, 0.26]),
    ("food/meal_strips.glb", [0.24, 0.05, 0.24]),
    ("food/meal_frittata.glb", [0.411, 0.079, 0.22]),
    ("food/meal_pickles.glb", [0.31, 0.236, 0.19]),
    ("food/meal_pilaf.glb", [0.28, 0.126, 0.28]),
];

/// Batch 3: hand-sized household goods, at most 150 triangles each.
const HOUSEHOLD: Batch = &[
    ("goods/cooking_pot.glb", [0.45, 0.35, 0.37]),
    ("goods/straw_broom.glb", [0.35, 1.5, 0.12]),
    ("goods/wash_basin.glb", [0.6, 0.22, 0.6]),
    ("goods/mending_kit.glb", [0.35, 0.15, 0.25]),
    ("goods/whetstone.glb", [0.3, 0.1, 0.1]),
    ("goods/stove_wood.glb", [0.9, 0.6, 0.5]),
    ("goods/lye_soap.glb", [0.2, 0.08, 0.12]),
    ("goods/tarred_twine.glb", [0.3, 0.15, 0.3]),
    ("goods/tool_oil.glb", [0.15, 0.28, 0.15]),
];

/// Batch 4: the Reach repair bench vise.
const WORKSHOP: Batch = &[("workshop/bench_vise.glb", [0.6, 0.46, 0.69])];

/// Batch 5: two bags, a postcard and seven trinkets, at most 150 triangles each.
const KEEPSAKES: Batch = &[
    ("keepsakes/backpack.glb", [0.45, 0.6, 0.3]),
    ("keepsakes/tote.glb", [0.45, 0.5, 0.15]),
    ("keepsakes/postcard.glb", [0.15, 0.01, 0.1]),
    ("keepsakes/glass_float.glb", [0.3, 0.32, 0.3]),
    ("keepsakes/driftwood_burl.glb", [0.35, 0.2, 0.25]),
    ("keepsakes/urchin_test.glb", [0.12, 0.07, 0.12]),
    ("keepsakes/chiton_plate.glb", [0.06, 0.015, 0.04]),
    ("keepsakes/ptarmigan_feather.glb", [0.15, 0.01, 0.04]),
    ("keepsakes/agate_pebble.glb", [0.06, 0.04, 0.05]),
    ("keepsakes/whale_vertebra.glb", [0.4, 0.25, 0.3]),
];

/// Batch 6: work tools for the fishery, kelp shed, harbour, hall yard, forge
/// and ferry.
const TOOLS: Batch = &[
    ("tools/groundfish_net.glb", [0.9, 0.3, 0.7]),
    ("tools/fish_basket.glb", [0.6, 0.4, 0.45]),
    ("tools/gaff_pole.glb", [0.15, 2.2, 0.1]),
    ("tools/kelp_knife.glb", [0.4, 0.03, 0.08]),
    ("tools/drying_rack.glb", [1.8, 1.6, 0.6]),
    ("tools/clam_rake.glb", [0.4, 1.6, 0.1]),
    ("tools/shell_bucket.glb", [0.35, 0.4, 0.35]),
    ("tools/wheel_barrow.glb", [1.5, 0.7, 0.7]),
    ("tools/garden_fork.glb", [0.25, 1.2, 0.08]),
    ("tools/anvil_stand.glb", [0.8, 0.85, 0.45]),
    ("tools/bellows.glb", [0.9, 0.3, 0.5]),
    ("tools/signal_lamp.glb", [0.3, 0.5, 0.3]),
];

/// The rowing skiff, docs/ASSETS.md: sized to the `boat.rs` stand-ins
/// (width x height to the stem top x length), origin at the centre of the hull
/// bottom, bow facing +Z.
const SKIFF: Batch = &[("skiff.glb", [2.7, 0.95, 5.2])];

/// The 7 m open fishing boat, scripts/blender-fishing-boat.py: width over the
/// rubbing strakes x height to the bow roller x length from the outboard
/// cowling to the bow roller. The skiff's frame: keel and skeg on y = 0, bow
/// facing +Z, the box centred on the origin.
const FISHING_BOAT: Batch = &[("harbor/fishing_boat.glb", [2.56, 1.47, 6.99])];

/// The Lantern Bay depot truck, scripts/blender-depot-truck.py: width (mirror
/// to mirror) x height (roof lantern) x length, origin on the road under the
/// middle of the truck, cab facing +Z.
const DEPOT_TRUCK: Batch = &[("harbor/depot_truck.glb", [2.1, 2.08, 4.4])];

/// The Lantern Bay service vehicles, scripts/blender-service-vehicles.py:
/// width (mirror to mirror) x height (destination board, beacon or roof lamp)
/// x length, origin on the road under the middle, facing +Z.
const VEHICLES: Batch = &[
    ("transport/island_freighter.glb", [15.12, 3.94, 9.92]),
    ("transport/cargo_quad.glb", [1.70, 1.145, 2.22]),
    ("transport/trail_bike.glb", [0.94, 1.145, 2.24]),
    ("transport/bay_shuttle.glb", [2.02, 2.5, 5.44]),
    ("transport/works_van.glb", [2.02, 2.16, 4.53]),
    ("transport/care_van.glb", [2.02, 2.4, 4.44]),
];

/// Batch 7: the Kittiwake smokehouse smoking cabinet with its loading door
/// standing open. Its anchors are measured from this origin.
const SMOKEHOUSE: Batch = &[("smokehouse/smoking_cabinet.glb", [1.641, 2.59, 2.307])];

/// Batch 8: the Kittiwake weather hut recording console (gauge board, logbook
/// shelf, louvred instrument screen). Its anchors are measured from this origin.
const WEATHER: Batch = &[("weather/weather_recording_console.glb", [1.6, 1.869, 0.73])];

/// Batch 9: the Kittiwake strand tide staff, a painted board on a weathered
/// post in a concrete foot. The board's zero mark is 0.55 m over the origin.
const TIDE: Batch = &[("weather/tide_staff.glb", [0.64, 2.5, 0.64])];

/// The Reach Relay Yard hand-crank petrol dispenser,
/// scripts/blender-relay-yard-petrol-dispenser.py: concrete pad width x globe
/// height x pad depth, origin on the ground under the pad centre, dial and
/// drip tray facing +Z, crank on +X, hose and nozzle on -X.
const RELAY_PUMP: Batch = &[(
    "transport/relay_yard_petrol_dispenser.glb",
    [0.79, 1.48, 0.62],
)];

/// The Relay Yard generator housing, scripts/blender-relay-yard-generator.py:
/// plinth width x stack height x plinth depth, origin on the ground under the
/// plinth centre, grille, doors and pilot lamp mount facing +Z, stack on -X.
/// It matches the blocks `power.rs` draws, and leaves the live pilot lamp's
/// volume at (-1.65, 3.35, 2.2) empty inside its mount.
const RELAY_GENERATOR: Batch = &[("infrastructure/relay_yard_generator.glb", [10.0, 6.89, 6.0])];

/// The empty slatted produce crate for a shop stall out front,
/// scripts/blender-stall-crate.py: width x height x depth of the stall crate
/// footprint in `storefront.rs`, origin under the floor centre on the skids,
/// stencilled front facing +Z, handholds at both X ends.
///
/// The shop window's board-and-batten shutter leaf,
/// scripts/blender-shutter-leaf.py: one 0.6 x 1.9 m leaf of the pair in
/// `storefront.rs`, origin under the bottom centre, battened face toward +Z,
/// strap hinges and pintle knuckles on the +X edge.
const SHOP: Batch = &[
    ("shop/stall_crate_empty.glb", [0.62, 0.3, 0.64]),
    ("shop/shutter_leaf.glb", [0.6, 1.9, 0.06]),
];

/// The Needle Cove shed's net-mending frame, scripts/blender-net-frame.py:
/// posts 3.2 m apart under a 3.5 m head beam topping out at 2.5 m, on 0.7 m
/// sole plates, matching the stand-in frame in `workbenches.rs`. The net hangs
/// on the +Z face toward the mender and has its own node, so Preview can show
/// it only while a repair is under way.
const NET_FRAME: Batch = &[("workshop/needle_cove_net_frame.glb", [3.5, 2.5, 0.7])];

/// Kittiwake wash house, wash_house/README.md: the soaking tub fills the
/// 2.6 x 1.7 m footprint of the block stand-in in `furniture.rs`.
const WASH_HOUSE: Batch = &[
    ("wash_house/coopered_tub.glb", [2.6, 1.18, 1.7]),
    ("wash_house/waiting_settle.glb", [3.4, 1.4, 0.8]),
    ("wash_house/laundry_basin.glb", [1.4, 1.15, 0.93]),
    ("wash_house/laundry_drying_rack.glb", [1.63, 2.0, 0.5]),
];
