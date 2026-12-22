//! Checks on the project's own GLB props under assets/models/tango/. Each
//! batch of models adds a test that hands its table of files and documented
//! sizes to `check`.
use serde_json::Value;

/// What a model file says about itself, read without loading it into Bevy.
pub struct Glb {
    pub triangles: usize,
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// `metallicFactor` of every material; glTF's default when unset is 1.
    pub metallic: Vec<f32>,
}

/// Read `assets/models/tango/<path>`: the 12-byte header, then the JSON chunk.
pub fn read(path: &str) -> Glb {
    let file = format!("{}/assets/models/tango/{path}", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
    assert_eq!(&bytes[..4], b"glTF", "{path}: not a GLB file");
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    assert_eq!(&bytes[16..20], b"JSON", "{path}: first chunk is not JSON");
    let json: Value = serde_json::from_slice(&bytes[20..20 + length]).unwrap();
    let accessors = json["accessors"].as_array().unwrap();
    let (mut triangles, mut min, mut max) = (0, [f32::MAX; 3], [f32::MIN; 3]);
    for mesh in json["meshes"].as_array().unwrap() {
        for primitive in mesh["primitives"].as_array().unwrap() {
            let indices = primitive["indices"].as_u64().unwrap() as usize;
            triangles += accessors[indices]["count"].as_u64().unwrap() as usize / 3;
            let position = primitive["attributes"]["POSITION"].as_u64().unwrap() as usize;
            for i in 0..3 {
                min[i] = min[i].min(accessors[position]["min"][i].as_f64().unwrap() as f32);
                max[i] = max[i].max(accessors[position]["max"][i].as_f64().unwrap() as f32);
            }
        }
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
    Glb {
        triangles,
        min,
        max,
        metallic,
    }
}

/// The rules every prop keeps: at most 250 triangles, within 5% of its
/// documented width x height x depth (Bevy axes, metres), standing on y = 0
/// with the origin at the floor centre, and matte.
pub fn check(models: &[(&str, [f32; 3])]) {
    check_within(models, 250);
}

/// `check` with a tighter triangle budget, for small batches such as food.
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

/// Batch 1, docs/visual/blender-props/README.md: width x height x depth.
#[test]
fn tango_models_home() {
    check(&[
        ("home/home_door.glb", [3.0, 3.8, 1.04]),
        ("home/home_window.glb", [1.0, 1.2, 0.25]),
        ("home/home_loft_stair.glb", [2.0, 4.0, 3.6]),
        ("home/home_chimney.glb", [0.9, 1.4, 0.9]),
        ("home/pantry_cupboard.glb", [1.6, 2.2, 0.7]),
        ("home/storage_cabinet.glb", [1.4, 1.9, 0.7]),
        ("home/wash_stand.glb", [1.0, 1.0, 0.6]),
        ("home/linen_line.glb", [3.0, 2.0, 0.3]),
        ("home/peg_rail.glb", [1.6, 1.9, 0.3]),
    ]);
}

/// Batch 2, docs/visual/blender-props/README.md: width x height x depth, at
/// most 150 triangles each.
#[test]
fn tango_models_food() {
    check_within(
        &[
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
        ],
        150,
    );
}

/// Batch 3, docs/visual/blender-props/README.md: hand-sized household goods,
/// width x height x depth, at most 150 triangles each.
#[test]
fn tango_models_household() {
    check_within(
        &[
            ("goods/cooking_pot.glb", [0.45, 0.35, 0.37]),
            ("goods/straw_broom.glb", [0.35, 1.5, 0.12]),
            ("goods/wash_basin.glb", [0.6, 0.22, 0.6]),
            ("goods/mending_kit.glb", [0.35, 0.15, 0.25]),
            ("goods/whetstone.glb", [0.3, 0.1, 0.1]),
            ("goods/stove_wood.glb", [0.9, 0.6, 0.5]),
            ("goods/lye_soap.glb", [0.2, 0.08, 0.12]),
            ("goods/tarred_twine.glb", [0.3, 0.15, 0.3]),
            ("goods/tool_oil.glb", [0.15, 0.28, 0.15]),
        ],
        150,
    );
}

/// Batch 4, docs/visual/blender-props/README.md: the Reach repair bench vise,
/// width x height x depth.
#[test]
fn tango_models_workshop() {
    check(&[("workshop/bench_vise.glb", [0.6, 0.46, 0.69])]);
}

/// Batch 5, docs/visual/blender-props/README.md: two bags, a postcard and
/// seven trinkets, width x height x depth, at most 150 triangles each.
#[test]
fn tango_models_keepsakes() {
    check_within(
        &[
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
        ],
        150,
    );
}

/// Batch 6, docs/visual/blender-props/README.md: work tools for the fishery,
/// kelp shed, harbour, hall yard, forge and ferry, width x height x depth.
#[test]
fn tango_models_tools() {
    check(&[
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
    ]);
}

/// The rowing skiff, docs/ASSETS.md: sized to the `boat.rs` stand-ins
/// (width x height to the stem top x length), origin at the centre of the hull
/// bottom, bow facing +Z, under 400 triangles.
#[test]
fn tango_models_skiff() {
    check_within(&[("skiff.glb", [2.7, 0.95, 5.2])], 400);
}

/// The Lantern Bay depot truck, scripts/blender-depot-truck.py: width (mirror
/// to mirror) x height (roof lantern) x length, origin on the road under the
/// middle of the truck, cab facing +Z, under 800 triangles.
#[test]
fn tango_models_depot_truck() {
    check_within(&[("harbor/depot_truck.glb", [2.1, 2.08, 4.4])], 800);
}

/// The Lantern Bay service vehicles, scripts/blender-service-vehicles.py:
/// width (mirror to mirror) x height (destination board, beacon or roof lamp)
/// x length, origin on the road under the middle, facing +Z, under 1000
/// triangles each. Tinted glass is the only translucent paint.
#[test]
fn tango_models_service_vehicles() {
    check_within(
        &[
            ("transport/island_freighter.glb", [15.12, 3.94, 9.92]),
            ("transport/cargo_quad.glb", [1.70, 1.145, 2.22]),
            ("transport/trail_bike.glb", [0.94, 1.145, 2.24]),
            ("transport/bay_shuttle.glb", [2.02, 2.5, 5.44]),
            ("transport/works_van.glb", [2.02, 2.16, 4.53]),
            ("transport/care_van.glb", [2.02, 2.4, 4.44]),
        ],
        1000,
    );
}

/// Batch 7, docs/visual/blender-props/README.md: the Kittiwake smokehouse
/// smoking cabinet with its loading door standing open, width x height x
/// depth, under 1000 triangles. Its anchors are measured from this origin.
#[test]
fn tango_models_smokehouse() {
    check_within(
        &[("smokehouse/smoking_cabinet.glb", [1.641, 2.59, 2.307])],
        1000,
    );
}

/// Batch 8, docs/visual/blender-props/README.md: the Kittiwake weather hut
/// recording console (gauge board, logbook shelf, louvred instrument screen),
/// width x height x depth, under 1250 triangles. Its anchors are measured from
/// this origin.
#[test]
fn tango_models_weather() {
    check_within(
        &[("weather/weather_recording_console.glb", [1.6, 1.869, 0.73])],
        1250,
    );
}
