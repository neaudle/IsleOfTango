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

/// Read `assets/models/tango/<path>`: the 12-byte header, then the JSON chunk.
#[cfg(test)]
pub fn read(path: &str) -> Glb {
    let file = format!("{}/assets/models/tango/{path}", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
    parse(&bytes, None).unwrap_or_else(|why| panic!("{path}: {why}"))
}

/// Bevy's glTF loader (gltf-json 1.4) rejects a scene with no `nodes` list,
/// so the whole file loads as a pink placeholder. Blender writes stray empty
/// scenes that way unless `use_active_scene` is set, and
/// scripts/glb-trim-scenes.py fixes files already exported. This checks the
/// file the way Preview reads it: gltf 1.4.1 parses it and every scene lists
/// its nodes.
#[cfg(test)]
fn assert_preview_loads(path: &str) {
    let file = format!("{}/assets/models/tango/{path}", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
    gltf::Gltf::from_slice(&bytes).unwrap_or_else(|e| panic!("{path}: gltf 1.4.1: {e}"));
    let json = json_chunk(&bytes).unwrap();
    for (i, s) in json["scenes"].as_array().into_iter().flatten().enumerate() {
        assert!(s["nodes"].is_array(), "{path}: scene {i} has no nodes list");
    }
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

/// The rules every prop keeps: at most 250 triangles, within 5% of its
/// documented width x height x depth (Bevy axes, metres), standing on y = 0
/// with the origin at the floor centre, and matte.
#[cfg(test)]
pub fn check(models: &[(&str, [f32; 3])]) {
    check_within(models, 250);
}

/// `check` with a tighter triangle budget, for small batches such as food.
#[cfg(test)]
pub fn check_within(models: &[(&str, [f32; 3])], max_triangles: usize) {
    for &(path, size) in models {
        let glb = read(path);
        assert!(
            glb.triangles > 0 && glb.triangles <= max_triangles,
            "{path}: {} triangles",
            glb.triangles
        );
        for i in 0..3 {
            let got = glb.max[i] - glb.min[i];
            assert!(
                (got - size[i]).abs() <= size[i] * 0.05,
                "{path}: axis {i} is {got} m, documented {} m",
                size[i]
            );
        }
        assert!(
            glb.min[1].abs() <= 0.01,
            "{path}: lowest point {}",
            glb.min[1]
        );
        for i in [0, 2] {
            let mid = (glb.min[i] + glb.max[i]) / 2.;
            assert!(mid.abs() <= 0.01, "{path}: axis {i} centred on {mid}");
        }
        assert!(!glb.metallic.is_empty(), "{path}: no materials");
        assert!(
            glb.metallic.iter().all(|&m| m == 0.),
            "{path}: metallic {:?}",
            glb.metallic
        );
    }
}

type Batch = &'static [(&'static str, [f32; 3])];

/// Batch 1, docs/visual/blender-props/README.md: width x height x depth.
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

#[test]
fn tango_models_home() {
    check(HOME);
}

#[test]
fn tango_models_food() {
    check_within(FOOD, 150);
}

#[test]
fn tango_models_household() {
    check_within(HOUSEHOLD, 150);
}

#[test]
fn tango_models_workshop() {
    check(WORKSHOP);
}

/// The hand-held stone chisel, scripts/blender-stone-chisel.py. Unlike the
/// floor props its origin is the grip, where the resident's `Grip` socket
/// holds it, so `check` (bottom-centre origin) does not apply: the edge points
/// +Z, the struck head -Z, and the 320 mm length matches the item file.
#[test]
fn tango_models_stone_chisel() {
    let glb = read("workshop/stone_chisel.glb");
    assert!(
        glb.triangles > 0 && glb.triangles <= 250,
        "{} triangles",
        glb.triangles
    );
    let length = glb.max[2] - glb.min[2];
    assert!((length - 0.32).abs() <= 0.005, "length {length} m");
    assert!(glb.max[2] > 0.2 && glb.min[2] < -0.08, "edge +Z, head -Z");
    for i in [0, 1] {
        let mid = (glb.min[i] + glb.max[i]) / 2.;
        assert!(mid.abs() <= 0.002, "axis {i} centred on {mid}");
        assert!(
            glb.max[i] - glb.min[i] <= 0.05,
            "axis {i} too thick for a fist"
        );
    }
    assert!(!glb.metallic.is_empty() && glb.metallic.iter().all(|&m| m == 0.));
}

/// The open comic held at the home table, scripts/blender-open-comic.py. Its
/// origin is the middle of the spread so the held implement transform can
/// centre the 0.96 x 0.57 footprint between the reader's paws.
#[test]
fn tango_models_open_comic() {
    let glb = read("props/open_comic.glb");
    assert_preview_loads("props/open_comic.glb");
    // `activity.rs` loads `#Scene0`: the file must hold just the comic's own
    // scene, with the spread as its single root, as the default.
    let file = format!(
        "{}/assets/models/tango/props/open_comic.glb",
        env!("CARGO_MANIFEST_DIR")
    );
    let json = json_chunk(&std::fs::read(&file).unwrap()).unwrap();
    let scenes = json["scenes"].as_array().expect("scenes");
    assert_eq!(scenes.len(), 1, "{} scenes", scenes.len());
    assert_eq!(scenes[0]["name"].as_str(), Some("open_comic"));
    assert_eq!(scenes[0]["nodes"].as_array().map(Vec::len), Some(1));
    assert_eq!(json["scene"].as_u64(), Some(0));
    assert!(
        glb.triangles > 0 && glb.triangles <= 400,
        "{} triangles",
        glb.triangles
    );
    for (i, want) in [(0, 0.96), (2, 0.57)] {
        let span = glb.max[i] - glb.min[i];
        assert!((span - want).abs() <= 0.005, "axis {i} spans {span}");
        let mid = (glb.min[i] + glb.max[i]) / 2.;
        assert!(mid.abs() <= 0.002, "axis {i} centred on {mid}");
    }
    assert!(glb.min[1] >= -0.075 && glb.max[1] <= 0.04, "lies flat");
    assert!(!glb.metallic.is_empty() && glb.metallic.iter().all(|&m| m == 0.));
}

/// The sailcloth neckerchief, scripts/blender-sailcloth-neckerchief.py. It
/// is authored at unit width in the frame of `neckerchief()` in scene.rs
/// (scaled by that function's `width`), origin in the middle of the collar
/// loop, so `check` (bottom-centre origin) does not apply: it must keep the
/// stand-in band's footprint, with the knot and tails in front (+Z).
#[test]
fn tango_models_sailcloth_neckerchief() {
    let path = "clothing/sailcloth_neckerchief.glb";
    // `scene.rs` loads `#Scene0`. Stray empty scenes from the Blender
    // session, written with no `nodes` list, make Bevy's glTF loader refuse
    // the file and draw a placeholder; scripts/glb-trim-scenes.py strips them.
    assert_preview_loads(path);
    let file = format!("{}/assets/models/tango/{path}", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let json = json_chunk(&bytes).unwrap();
    let scenes = json["scenes"].as_array().expect("scenes");
    assert_eq!(scenes.len(), 1, "{path}: {} scenes", scenes.len());
    assert_eq!(
        scenes[0]["nodes"].as_array().map(Vec::len),
        Some(1),
        "{path}: scene 0 roots"
    );
    let glb = read(path);
    assert!(
        glb.triangles > 0 && glb.triangles <= 400,
        "{} triangles",
        glb.triangles
    );
    let span = |i: usize| glb.max[i] - glb.min[i];
    assert!((1.1..=1.25).contains(&span(0)), "width {}", span(0));
    let mid = (glb.min[0] + glb.max[0]) / 2.;
    assert!(mid.abs() <= 0.02, "x centred on {mid}");
    assert!(
        glb.min[2] >= -0.7 && glb.min[2] <= -0.6,
        "back of the loop at z {}",
        glb.min[2]
    );
    assert!(
        glb.max[2] >= 0.5 && glb.max[2] <= 0.65,
        "knot in front at z {}",
        glb.max[2]
    );
    assert!(
        glb.max[1] <= 0.15 && glb.min[1] >= -0.5,
        "y {} to {}",
        glb.min[1],
        glb.max[1]
    );
    assert!(!glb.metallic.is_empty() && glb.metallic.iter().all(|&m| m == 0.));
}

#[test]
fn tango_models_keepsakes() {
    check_within(KEEPSAKES, 150);
}

#[test]
fn tango_models_tools() {
    check(TOOLS);
}

#[test]
fn tango_models_skiff() {
    check_within(SKIFF, 400);
}

#[test]
fn tango_models_fishing_boat() {
    check_within(FISHING_BOAT, 4500);
}

#[test]
fn tango_models_depot_truck() {
    check_within(DEPOT_TRUCK, 800);
}

/// Tinted glass is the only translucent paint.
#[test]
fn tango_models_service_vehicles() {
    check_within(VEHICLES, 1000);
}

#[test]
fn tango_models_smokehouse() {
    check_within(SMOKEHOUSE, 1000);
}

#[test]
fn tango_models_weather() {
    check_within(WEATHER, 1250);
}

#[test]
fn tango_models_needle_cove_net_frame() {
    check_within(NET_FRAME, 2000);
    let path = NET_FRAME[0].0;
    let file = format!("{}/assets/models/tango/{path}", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let json = json_chunk(&bytes).unwrap();
    // Frame and net are separate meshes on untransformed nodes, so the net
    // can be toggled by name and both share the frame's floor-centre origin.
    let nodes = json["nodes"].as_array().expect("nodes");
    for (name, mesh) in [("net_frame", 0), ("net_frame_net", 1)] {
        let node = nodes
            .iter()
            .find(|n| n["name"] == name)
            .unwrap_or_else(|| panic!("{path}: no {name} node"));
        assert_eq!(node["mesh"].as_u64(), Some(mesh), "{path}: {name} mesh");
        for key in ["translation", "rotation", "scale", "matrix"] {
            assert!(node[key].is_null(), "{path}: {name} has a {key}");
        }
    }
    // Every part of the net clears the foot rail and hangs on the mender's side.
    let parts: Vec<Glb> = (0..)
        .map_while(|p| parse(&bytes, Some((1, p))).ok())
        .collect();
    assert!(!parts.is_empty(), "{path}: empty net");
    for net in parts {
        assert!(net.min[1] > 0.39, "{path}: net reaches the foot rail");
        assert!(net.min[2] > 0.0, "{path}: net hangs behind the frame");
    }
}

/// The tub is a room fixture, not a hand prop, so it gets a fixture budget.
#[test]
fn tango_models_wash_house() {
    check_within(WASH_HOUSE, 900);
}

#[test]
fn tango_models_shop() {
    check(SHOP);
}

#[test]
fn tango_models_tide() {
    check(TIDE);
}

#[test]
fn tango_models_relay_pump() {
    check_within(RELAY_PUMP, 3000);
}

#[test]
fn tango_models_relay_generator() {
    check_within(RELAY_GENERATOR, 4000);
}

/// The Crosswind berth fittings, scripts/blender-crosswind-berth-fittings.py.
/// Its origin is the deck top on the pier's west face at one berth's z, with
/// the water on -X: the face gear has to reach 5 m down past spring low water
/// and stay inside the 8 m spacing of `CROSSWIND_BERTH_OFFSETS`.
#[test]
fn tango_models_crosswind_berth_fittings() {
    let path = "harbor/crosswind-berth-fittings.glb";
    // `boat::crosswind::build` loads `#Scene0`. Stray empty scenes from the
    // Blender session, written with no `nodes` list, make Bevy's glTF loader
    // refuse the file and draw a placeholder; scripts/glb-trim-scenes.py
    // strips them.
    assert_preview_loads(path);
    let file = format!("{}/assets/models/tango/{path}", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let json = json_chunk(&bytes).unwrap();
    let scenes = json["scenes"].as_array().expect("scenes");
    assert_eq!(scenes.len(), 1, "{path}: {} scenes", scenes.len());
    assert_eq!(
        scenes[0]["nodes"].as_array().map(Vec::len),
        Some(4),
        "{path}: scene 0 roots"
    );
    let glb = read(path);
    assert!(
        glb.triangles > 0 && glb.triangles <= 2500,
        "{path}: {} triangles",
        glb.triangles
    );
    let (min, max) = ([-0.77, -5.0, -3.2], [1.13, 0.99, 3.2]);
    for i in 0..3 {
        assert!(
            (glb.min[i] - min[i]).abs() <= 0.05 && (glb.max[i] - max[i]).abs() <= 0.05,
            "{path}: axis {i} spans {}..{} m, documented {}..{} m",
            glb.min[i],
            glb.max[i],
            min[i],
            max[i]
        );
    }
    assert!(glb.metallic.iter().all(|&m| m == 0.), "{path}: metallic");
}

/// The Hot Springs pool set, scripts/blender-hot-springs-pools.py. Unlike a
/// prop it is a whole site, so its origin is not the middle of its box: it is
/// the ground under the thermal pool's centre (`hot_springs::pool` minus the
/// 0.7 m waterline), with the entry steps and shelter on -X and the overflow
/// basin on +X, and footings reaching 0.7 m down into uneven ground.
#[test]
fn tango_models_hot_springs_pools() {
    let path = "hot_springs/pools.glb";
    for (asset, roots) in [(path, 3), ("hot_springs/soak_clips.glb", 7)] {
        let file = format!("{}/assets/models/tango/{asset}", env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
        let json = json_chunk(&bytes).unwrap();
        let scene = crate::hot_springs::SPRINGS_SCENE;
        assert_eq!(
            json["scenes"][scene]["nodes"].as_array().map(Vec::len),
            Some(roots),
            "{asset}: Preview scene {scene}"
        );
        assert_preview_loads(asset);
    }
    let glb = read(path);
    assert!(
        glb.triangles > 0 && glb.triangles <= 3000,
        "{path}: {} triangles",
        glb.triangles
    );
    let (min, max) = ([-12.48, -0.7, -7.89], [12.6, 2.9, 7.89]);
    for i in 0..3 {
        assert!(
            (glb.min[i] - min[i]).abs() <= 0.1 && (glb.max[i] - max[i]).abs() <= 0.1,
            "{path}: axis {i} spans {}..{} m, documented {}..{} m",
            glb.min[i],
            glb.max[i],
            min[i],
            max[i]
        );
    }
    assert!(glb.metallic.iter().all(|&m| m == 0.), "{path}: metallic");
}

/// The Hot Springs soak clips, scripts/blender-soak-clips.py: the seven
/// resident bodies skinned on the crew rig's bone contract, each a
/// `soak-<kind>` armature node placed like pools.glb and turned to face
/// pool +X, with the StepIn, Soak and StepOut clips the preview will play.
#[test]
fn tango_models_hot_springs_soak_clips() {
    let path = "hot_springs/soak_clips.glb";
    assert_preview_loads(path);
    let file = format!("{}/assets/models/tango/{path}", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let glb = parse(&bytes, None).unwrap_or_else(|why| panic!("{path}: {why}"));
    assert!(
        glb.triangles > 0 && glb.triangles <= 12000,
        "{path}: {} triangles",
        glb.triangles
    );
    assert!(glb.metallic.iter().all(|&m| m == 0.), "{path}: metallic");
    let json = json_chunk(&bytes).unwrap();
    let clips: Vec<&str> = json["animations"]
        .as_array()
        .expect("animations")
        .iter()
        .filter_map(|a| a["name"].as_str())
        .collect();
    assert_eq!(clips, ["StepIn", "Soak", "StepOut"], "{path}: clips");
    let nodes = json["nodes"].as_array().expect("nodes");
    for kind in ["human", "wolf", "fox", "lynx", "bear", "otter", "seal"] {
        let name = format!("soak-{kind}");
        let node = nodes
            .iter()
            .find(|n| n["name"] == name.as_str())
            .unwrap_or_else(|| panic!("{path}: no {name}"));
        // +90 degrees about Y: the body's +Z front looks along pool +X.
        let y = node["rotation"][1].as_f64().unwrap_or(0.);
        assert!((y - 0.7071).abs() < 0.01, "{path}: {name} turned {y}");
        assert!(
            node["extras"]["pool_frame"].is_string(),
            "{path}: {name} pool_frame"
        );
    }
    assert_eq!(json["skins"].as_array().map(Vec::len), Some(7), "{path}");
}

/// A truncated or foreign file is reported, not panicked on, so Preview can
/// keep running and size a stand-in from the documented table instead.
#[test]
fn tango_models_parse_rejects_broken_files_without_panicking() {
    assert!(parse(b"not a model at all", None).is_err());
    let file = format!(
        "{}/assets/models/tango/skiff.glb",
        env!("CARGO_MANIFEST_DIR")
    );
    let bytes = std::fs::read(file).unwrap();
    assert!(parse(&bytes[..40], None).is_err());
    let whole = parse(&bytes, None).unwrap();
    assert!((whole.max[2] - whole.min[2] - 5.2).abs() < 0.3);
    assert_eq!(documented("skiff.glb"), Some([2.7, 0.95, 5.2]));
    assert_eq!(documented("nowhere/missing.glb"), None);
}
