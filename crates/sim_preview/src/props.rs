//! Harbour clutter: bollards, barrels, crates on pallets, net piles, float
//! stacks, fish racks, moored buoys. Placement follows the working waterfront
//! (the pier edge, the service apron, the shed yard), not a random scatter, so
//! a quay reads differently from a house yard. Static scenery is decorative;
//! cargo crates below follow the exact placed records and locations.
use crate::{Feed, bridge::BayCrateModel, infra::Soup, scene::color};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

fn roll(k: usize, salt: usize) -> f32 {
    (((k * 7919 + salt * 104729) as f32 * 12.9898).sin() * 43758.545)
        .fract()
        .abs()
}

// Reach adds a board layer above the slab (see scene::build).
pub(crate) fn prop_height(reach: bool) -> f32 {
    crate::scene::deck_top() + if reach { 0.051 } else { 0. }
}

pub(crate) fn rack_base(ox: f32) -> Vec3 {
    Vec3::new(ox - 29., prop_height(true), 368.)
}

const FLOATS: [&str; 2] = [
    "models/tango/harbor/harbor_mooring_float_orange.glb#Scene0",
    "models/tango/harbor/harbor_mooring_float_ochre.glb#Scene0",
];

#[derive(Component)]
pub struct HarborFloat {
    anchor: Vec3,
    phase: f32,
}

/// Keep the old alternating mooring rows; move a marker seaward if explicit
/// terrain or newer shoreline work put its original position on the beach.
pub(crate) fn float_anchor(feed: &Feed, origin_x: f32, slot: usize) -> Option<Vec3> {
    let port = feed.fleet.piers.origin(origin_x)?;
    let x = origin_x - (if port.reach { 82. } else { 106. }) + slot as f32 * 11.;
    let side = if slot.is_multiple_of(2) { -1. } else { 1. };
    let level = crate::water::LEVEL;
    (0..=9).find_map(|offset| {
        let z = 370. + side * (19. + 2.0 * offset as f32);
        let at = port.at(Vec3::new(x, level, z));
        let wet = [(0., 0.), (1.4, 0.), (-1.4, 0.), (0., 1.4), (0., -1.4)]
            .iter()
            .all(|(dx, dz)| {
                crate::terrain::surface(&feed.ground, f64::from(at.x) + dx, f64::from(at.z) + dz)
                    < f64::from(level) - 0.60
            });
        wet.then_some(at)
    })
}

fn float_pose(anchor: Vec3, phase: f32, seconds: f32, wind_kmh: f32, drift: Vec2) -> Transform {
    let chop = (wind_kmh / 55.).clamp(0., 1.);
    let wave = seconds * (1.9 + 1.5 * chop) + phase;
    let drag = Vec3::new(drift.x, 0., drift.y);
    // Bounded excursions around each mooring, not free-floating traffic.
    let offset = drag * (0.15 + 0.24 * chop) * (1. + 0.45 * wave.cos())
        + Vec3::Y * (0.04 + 0.19 * chop) * wave.sin();
    Transform::from_translation(anchor + offset).with_rotation(Quat::from_euler(
        EulerRot::YXZ,
        phase + 0.13 * (wave * 0.5).sin(),
        (0.05 + 0.16 * chop) * wave.sin(),
        (0.05 + 0.16 * chop) * (wave + 0.8).cos(),
    ))
}

pub fn move_floats(
    feed: Res<Feed>,
    time: Res<Time>,
    mut floats: Query<(&HarborFloat, &mut Transform)>,
) {
    let drift = crate::smoke::drift(&feed);
    let wind = crate::water::wind_kmh(&feed);
    for (buoy, mut transform) in &mut floats {
        *transform = float_pose(buoy.anchor, buoy.phase, time.elapsed_secs(), wind, drift);
    }
}

#[test]
fn harbor_floats_stay_anchored_and_exports_straddle_the_waterline() {
    let anchor = Vec3::new(64., crate::water::LEVEL, 404.);
    let pose_a = float_pose(anchor, 1., 0., 40., Vec2::X);
    let pose_b = float_pose(anchor, 1., 0.7, 40., Vec2::X);
    assert_ne!(pose_a.translation.y, pose_b.translation.y);
    assert_ne!(pose_a.rotation, pose_b.rotation);
    for frame in 0..100 {
        let pose = float_pose(anchor, 0.7, frame as f32, 90., Vec2::X);
        assert!(pose.translation.distance(anchor) < 0.65);
    }
    for path in FLOATS {
        let glb = crate::tango_models::read(
            path.strip_prefix("models/tango/")
                .unwrap()
                .strip_suffix("#Scene0")
                .unwrap(),
        );
        assert!((360..=440).contains(&glb.triangles));
        assert!(glb.min[1] < -0.30 && glb.max[1] > 1.30);
    }
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
    server: Res<AssetServer>,
) {
    let rgb = |c| color(c).to_linear().to_f32_array();
    let decor = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.9,
        ..default()
    });
    for (t, town) in feed
        .data
        .settlements
        .iter()
        .filter(|t| matches!(t.key.as_str(), "reach" | "bay"))
        .enumerate()
    {
        let ox = town.origin_x as f32;
        let Some(port) = feed.fleet.piers.origin(ox) else {
            continue;
        };
        let mut s = Soup::default();
        let deck = prop_height(town.key == "reach");
        if town.key == "reach" {
            // Keep the handles between two rails, behind the walking lane.
            let base = rack_base(ox);
            for side in [-1., 1.] {
                s.boxed(
                    base + Vec3::new(side * 2.9, 0.77, 0.),
                    Vec3::new(0.08, 0.77, 0.2),
                    Quat::IDENTITY,
                    rgb(0x554336),
                );
                s.boxed(
                    base + Vec3::new(0., 1.37, side * 0.14),
                    Vec3::new(2.9, 0.07, 0.05),
                    Quat::IDENTITY,
                    rgb(0xc99a61),
                );
            }
        }
        let edge = crate::scene::PIER_WIDTH / 2.;
        // Bollards and life rings along both pier edges.
        for k in 0..11 {
            for side in [-1., 1.] {
                let p = Vec3::new(ox - 88. + k as f32 * 12., deck, 370. + side * (edge - 0.5));
                s.drum(p, 0.28, 0.65, rgb(0x2b2f35));
                s.drum(p + Vec3::Y * 0.65, 0.36, 0.12, rgb(0x2b2f35));
            }
        }
        for k in [2usize, 6, 9] {
            let p = Vec3::new(
                ox - 88. + k as f32 * 12. + 5.,
                deck + 0.9,
                370. + edge - 0.3,
            );
            s.boxed(
                p,
                Vec3::new(0.45, 0.45, 0.06),
                Quat::IDENTITY,
                rgb(0xd9532f),
            );
            s.boxed(
                p,
                Vec3::new(0.25, 0.25, 0.08),
                Quat::IDENTITY,
                rgb(0xf2f0e6),
            );
            s.beam(
                p - Vec3::Y * 0.45,
                Vec3::new(p.x, deck, p.z),
                0.04,
                rgb(0x2b2f35),
            );
        }
        // Crates on pallets and barrel clusters on the service apron's seaward edge.
        for k in 0..if town.key == "reach" { 9 } else { 0 } {
            let (x, z) = (
                ox + 14. + (k % 3) as f32 * 7.5 + roll(k + t * 9, 1) * 2.,
                384. + (k / 3) as f32 * 3.4 + roll(k + t * 9, 2),
            );
            let yaw = Quat::from_rotation_y(roll(k + t * 9, 3) * 0.5);
            s.boxed(
                Vec3::new(x, 0.22, z),
                Vec3::new(1.5, 0.1, 1.2),
                yaw,
                rgb(0x8c6441),
            );
            let stack = 1 + (roll(k + t * 9, 4) * 3.) as usize;
            for h in 0..stack {
                let c = [0xa17454, 0x7d8c6a, 0xb98a52, 0x5f7480][(k + h) % 4];
                s.boxed(
                    Vec3::new(x, 0.32 + 0.55 + h as f32 * 1.1, z),
                    Vec3::new(1.3, 0.55, 1.0),
                    yaw,
                    rgb(c),
                );
            }
        }
        for g in 0..3 {
            let c0 = Vec3::new(
                ox + 18. + g as f32 * 14.,
                0.1,
                352. + roll(g + t * 3, 7) * 3.,
            );
            for k in 0..4 {
                let a = k as f32 * 1.7 + g as f32;
                s.drum(
                    c0 + Vec3::new(a.cos() * 0.9, 0., a.sin() * 0.9),
                    0.45,
                    1.05,
                    rgb([0x3f6a8a, 0x8a3f2f, 0x4a5a3a][g % 3]),
                );
            }
        }
        // Net piles and orange float stacks beside the boat shed.
        for k in 0..3 {
            let p = Vec3::new(ox + 12. + k as f32 * 5., 0.3, 322. + roll(k + t, 11) * 3.);
            s.boxed(
                p,
                Vec3::new(2.0, 0.3, 1.5),
                Quat::from_rotation_y(k as f32),
                rgb(0x5d6b55),
            );
            for f in 0..4 {
                s.boxed(
                    p + Vec3::new(f as f32 * 0.7 - 1., 0.4, 0.4),
                    Vec3::splat(0.26),
                    Quat::from_euler(EulerRot::XYZ, 0.6, 0.6, 0.),
                    rgb(0xe8762c),
                );
            }
        }
        // A fish-drying rack: two A-frames and a rail hung with pale fillets.
        for r in 0..2 {
            let o = Vec3::new(ox + 26., 0., 334. + r as f32 * 10.);
            for end in [-1., 1.] {
                s.beam(
                    o + Vec3::new(end * 3., 0., -0.6),
                    o + Vec3::new(end * 3., 2.4, 0.),
                    0.07,
                    rgb(0x6c5238),
                );
                s.beam(
                    o + Vec3::new(end * 3., 0., 0.6),
                    o + Vec3::new(end * 3., 2.4, 0.),
                    0.07,
                    rgb(0x6c5238),
                );
            }
            s.beam(
                o + Vec3::new(-3., 2.4, 0.),
                o + Vec3::new(3., 2.4, 0.),
                0.06,
                rgb(0x6c5238),
            );
            for f in 0..9 {
                s.boxed(
                    o + Vec3::new(-2.6 + f as f32 * 0.65, 1.85, 0.),
                    Vec3::new(0.12, 0.5, 0.03),
                    Quat::from_rotation_z(roll(f + r, 5) * 0.2 - 0.1),
                    rgb([0xd8c7a6, 0xc9b48f][f % 2]),
                );
            }
        }
        // Same harbor mooring rows, with individually animated Blender models.
        for slot in 0..6 {
            if let Some(anchor) = float_anchor(&feed, ox, slot) {
                commands.spawn((
                    HarborFloat {
                        anchor,
                        phase: (slot + t * 6) as f32 * 1.67,
                    },
                    SceneRoot(server.load(FLOATS[slot % FLOATS.len()])),
                    Transform::from_translation(anchor),
                ));
            }
        }
        commands.spawn((
            Mesh3d(meshes.add(s.mesh())),
            MeshMaterial3d(decor.clone()),
            Transform::from_translation(port.at(Vec3::ZERO)).with_rotation(port.rotation()),
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

const YARD_RACK_TOP: f32 = 0.72;

#[derive(Component)]
pub struct DockCrate {
    serial: u32,
    slot: usize,
    model: BayCrateModel,
    wet_variant: bool,
    dry: Handle<StandardMaterial>,
    wet: Handle<StandardMaterial>,
}

/// Authored variants correspond only to the original, matching placed crates.
/// Generic or newly spawned cargo keeps the existing robust fallback mesh.
fn crate_model_path(model: BayCrateModel, wet: bool) -> Option<&'static str> {
    Some(match (model, wet) {
        (BayCrateModel::Rope, false) => "models/tango/fungus/bay-rope-crate.glb#Scene0",
        (BayCrateModel::Rope, true) => "models/tango/fungus/bay-rope-crate-wet.glb#Scene0",
        (BayCrateModel::Floats, false) => "models/tango/fungus/bay-floats-crate.glb#Scene0",
        (BayCrateModel::Floats, true) => "models/tango/fungus/bay-floats-crate-wet.glb#Scene0",
        (BayCrateModel::Fittings, false) => "models/tango/fungus/bay-fittings-crate.glb#Scene0",
        (BayCrateModel::Fittings, true) => "models/tango/fungus/bay-fittings-crate-wet.glb#Scene0",
        (BayCrateModel::Generic, _) => return None,
    })
}

#[derive(Component)]
pub enum ApronMarker {
    Warning,
    Closed,
    Water,
    Gangway { sound: bool },
    LooseRamp(Vec3),
    ShoreJack,
    RampBlocks,
}

pub fn build_apron(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let Some(apron) = feed
        .data
        .rooms
        .iter()
        .find(|r| r.key == "bay-working-apron")
    else {
        return;
    };
    let mut wood = Soup::default();
    let rgb = color(0x9e6738).to_linear().to_f32_array();
    let trim = color(0xffc575).to_linear().to_f32_array();
    wood.boxed(Vec3::ZERO, Vec3::new(0.96, 0.64, 0.76), Quat::IDENTITY, rgb);
    for x in [-0.70, 0.70] {
        wood.boxed(
            Vec3::X * x,
            Vec3::new(0.10, 0.68, 0.80),
            Quat::IDENTITY,
            trim,
        );
    }
    let mesh = meshes.add(wood.mesh());
    let dry = materials.add(StandardMaterial::from(Color::WHITE));
    let wet = materials.add(StandardMaterial::from(color(0x758f9e)));
    let spare = materials.add(StandardMaterial::from(color(0x86c6eb)));
    for (slot, cargo) in feed.view.bay_cargo.iter().enumerate() {
        let dry = if cargo.spare { &spare } else { &dry };
        let mut crate_ = commands.spawn((
            DockCrate {
                serial: cargo.serial,
                slot,
                model: cargo.model,
                wet_variant: cargo.wet,
                dry: dry.clone(),
                wet: wet.clone(),
            },
            Transform::default(),
            Visibility::Hidden,
        ));
        if let Some(path) = crate_model_path(cargo.model, cargo.wet) {
            crate_.insert(SceneRoot(server.load(path)));
        } else {
            crate_.insert((Mesh3d(mesh.clone()), MeshMaterial3d(dry.clone())));
        }
    }

    if let Some(yard) = feed.data.rooms.iter().find(|r| r.key == "bay-pier-walk") {
        let at = crate::scene::center(yard);
        let mut rack = Soup::default();
        let oak = color(0x806044).to_linear().to_f32_array();
        for x in [-3.8, 0., 3.8] {
            rack.boxed(
                Vec3::new(x, 0.25, 0.),
                Vec3::new(0.20, 0.25, 1.2),
                Quat::IDENTITY,
                oak,
            );
        }
        for z in [-0.9, -0.45, 0., 0.45, 0.9] {
            rack.boxed(
                Vec3::new(0., YARD_RACK_TOP - 0.11, z),
                Vec3::new(4., 0.11, 0.20),
                Quat::IDENTITY,
                oak,
            );
        }
        commands.spawn((
            Mesh3d(meshes.add(rack.mesh())),
            MeshMaterial3d(dry.clone()),
            Transform::from_translation(at),
        ));
    }

    let deck = crate::scene::deck_top();
    let p = crate::scene::center(apron);
    let mut barrier = Soup::default();
    for x in [-4.5, 4.5] {
        barrier.boxed(
            Vec3::new(x, 0.95, 0.),
            Vec3::new(0.12, 0.95, 0.12),
            Quat::IDENTITY,
            color(0x45474a).to_linear().to_f32_array(),
        );
    }
    for stripe in -4..=4 {
        barrier.boxed(
            Vec3::new(stripe as f32, 1.5, 0.),
            Vec3::new(0.51, 0.26, 0.09),
            Quat::IDENTITY,
            color(if stripe % 2 == 0 { 0xce331e } else { 0xf9eacb })
                .to_linear()
                .to_f32_array(),
        );
    }
    let barrier = meshes.add(barrier.mesh());
    commands.spawn((
        ApronMarker::Closed,
        Mesh3d(barrier.clone()),
        MeshMaterial3d(dry.clone()),
        Transform::from_xyz(p.x, deck, p.z - 5.1),
        Visibility::Hidden,
    ));
    commands.spawn((
        ApronMarker::Warning,
        Mesh3d(meshes.add(Cuboid::new(2.8, 1.1, 0.18))),
        MeshMaterial3d(materials.add(StandardMaterial::from(color(0xffad12)))),
        Transform::from_xyz(p.x - 6.5, deck + 1.4, p.z - 5.1),
        Visibility::Hidden,
    ));
    commands.spawn((
        ApronMarker::Water,
        Mesh3d(meshes.add(Cuboid::new(apron.width as f32, 0.06, apron.depth as f32))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.10, 0.39, 0.53, 0.76),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.23,
            ..default()
        })),
        Transform::from_xyz(p.x, deck + 0.30, p.z),
        Visibility::Hidden,
    ));

    if let Some(pier) = feed
        .data
        .rooms
        .iter()
        .position(|r| r.key == "bay-ferry")
        .and_then(|room| feed.fleet.piers.room(room))
    {
        let head = pier.head();
        let mut ramp = Soup::default();
        let timber = color(0x846645).to_linear().to_f32_array();
        let rail = color(0xc6a576).to_linear().to_f32_array();
        ramp.boxed(
            Vec3::ZERO,
            Vec3::new(3., 0.13, 1.25),
            Quat::IDENTITY,
            timber,
        );
        for side in [-1., 1.] {
            ramp.boxed(
                Vec3::new(0., 0.75, side * 1.24),
                Vec3::new(3., 0.07, 0.07),
                Quat::IDENTITY,
                rail,
            );
            for x in [-2.9, 0., 2.9] {
                ramp.boxed(
                    Vec3::new(x, 0.38, side * 1.24),
                    Vec3::new(0.07, 0.38, 0.07),
                    Quat::IDENTITY,
                    rail,
                );
            }
        }
        let ramp = meshes.add(ramp.mesh());
        commands.spawn((
            ApronMarker::Gangway { sound: true },
            Mesh3d(ramp.clone()),
            MeshMaterial3d(dry.clone()),
            Transform::from_translation(head + Vec3::new(5.9, 0.27, 0.))
                .with_rotation(Quat::from_rotation_z(0.05)),
            Visibility::Hidden,
        ));
        commands.spawn((
            ApronMarker::LooseRamp(head),
            Mesh3d(ramp),
            MeshMaterial3d(dry.clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
        let mut blocks = Soup::default();
        for z in [-0.63, 0.63] {
            blocks.boxed(
                Vec3::new(0., 0., z),
                Vec3::new(0.44, 0.24, 0.36),
                Quat::IDENTITY,
                timber,
            );
        }
        commands.spawn((
            ApronMarker::RampBlocks,
            Mesh3d(meshes.add(blocks.mesh())),
            MeshMaterial3d(dry.clone()),
            Transform::from_translation(head + Vec3::new(3.07, -0.10, 0.9)),
            Visibility::Hidden,
        ));
        let mut jack = Soup::default();
        let metal = color(0xb56e24).to_linear().to_f32_array();
        jack.boxed(
            Vec3::ZERO,
            Vec3::new(0.48, 0.12, 0.46),
            Quat::IDENTITY,
            metal,
        );
        jack.boxed(
            Vec3::Y * 0.52,
            Vec3::new(0.18, 0.52, 0.18),
            Quat::IDENTITY,
            metal,
        );
        jack.boxed(
            Vec3::new(-0.58, 0.61, 0.),
            Vec3::new(0.64, 0.055, 0.055),
            Quat::from_rotation_z(-0.22),
            metal,
        );
        commands.spawn((
            ApronMarker::ShoreJack,
            Mesh3d(meshes.add(jack.mesh())),
            MeshMaterial3d(dry.clone()),
            Transform::from_translation(head + Vec3::new(3.3, -0.72, 0.95)),
            Visibility::Hidden,
        ));
        commands.spawn((
            ApronMarker::Gangway { sound: false },
            Mesh3d(barrier),
            MeshMaterial3d(dry),
            Transform::from_translation(head + Vec3::X * 2.8)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::new(0.35, 1., 1.)),
            Visibility::Hidden,
        ));
    }
}

// The salvage arms grip the outboard rail as the ramp rises onto the blocks.
const FALLEN_RAMP: Vec3 = Vec3::new(5.7, -0.65, 1.1);
const LIFTED_RAMP: Vec3 = Vec3::new(5.7, 0.27, 0.9);
pub const SALVAGE_ARM_PITCH: f32 = -0.95;

pub fn salvage_at_ramp(feed: &Feed, i: usize) -> Option<f32> {
    let (worker, _) = feed.view.bay_gangway_lift?;
    let t = crate::progress(&feed.view, &feed.view.poses[i]) as f32;
    (worker == i && (0.34..=0.66).contains(&t)).then_some(t)
}

fn lift_fraction(t: f32) -> f32 {
    let u = ((t - 0.36) / 0.22).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

pub fn salvage_pose(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let (worker, ferry) = feed.view.bay_gangway_lift?;
    if worker != i {
        return None;
    }
    let a = &feed.view.poses[i];
    let reach = feed.fleet.piers.room(a.room)?.head();
    let bay = feed.fleet.piers.room(ferry)?.head();
    let t = crate::progress(&feed.view, a) as f32;
    let ramp = FALLEN_RAMP.lerp(LIFTED_RAMP, lift_fraction(t));
    let (design, scale) =
        crate::cast::design_for(&feed.data.people[i], crate::figure::FigureKind::Human)?;
    let grip = scale
        * (Vec3::from_array(design.shoulder())
            + Quat::from_rotation_x(SALVAGE_ARM_PITCH) * Vec3::from_array(design.hand));
    let rail = Vec3::new(0., 0.75, 1.24);
    let braced = bay + ramp + rail + Vec3::new(0., -grip.y, grip.z);
    if salvage_at_ramp(feed, i).is_some() {
        return Some((braced, Some(-std::f64::consts::FRAC_PI_2), false));
    }

    let waterline = crate::water::LEVEL - 1.4;
    let reach_water = (reach + Vec3::Z * 22.).with_y(waterline);
    let bay_water = (bay + Vec3::Z * 22.).with_y(waterline);
    let passage = [reach, reach_water, bay_water, braced];
    let outbound = t < 0.34;
    let u = (if outbound { t } else { 1. - t }) / 0.34;
    let (segment, phase) = if u < 0.2 {
        (0, u / 0.2)
    } else if u < 0.8 {
        (1, (u - 0.2) / 0.6)
    } else {
        (2, ((u - 0.8) / 0.2).min(1.))
    };
    let from = passage[segment];
    let to = passage[segment + 1];
    let direction = if outbound { to - from } else { from - to };
    Some((
        from.lerp(to, phase),
        Some(f64::from(direction.z.atan2(direction.x))),
        false,
    ))
}

pub fn update_apron(
    feed: Res<Feed>,
    server: Res<AssetServer>,
    figures: Query<(&crate::Figure, &Transform), Without<DockCrate>>,
    mut crates: Query<(
        &mut DockCrate,
        &mut Transform,
        Option<&mut MeshMaterial3d<StandardMaterial>>,
        Option<&mut SceneRoot>,
        &mut Visibility,
    )>,
    mut markers: Query<
        (&ApronMarker, &mut Transform, &mut Visibility),
        (Without<DockCrate>, Without<crate::Figure>),
    >,
) {
    use sim_core::{ApronStatus, Place};
    let status = feed.view.bay_apron;
    for (marker, mut transform, mut visibility) in &mut markers {
        let show = match marker {
            ApronMarker::Warning => status == ApronStatus::Warned,
            ApronMarker::Closed => matches!(
                status,
                ApronStatus::Flooded | ApronStatus::AwaitingInspection
            ),
            ApronMarker::Water => status == ApronStatus::Flooded,
            ApronMarker::Gangway { sound } => feed.view.bay_gangway_sound == Some(*sound),
            ApronMarker::RampBlocks => feed.view.bay_gangway_on_blocks,
            ApronMarker::ShoreJack => feed.view.bay_gangway_jacking.is_some(),
            ApronMarker::LooseRamp(head) => {
                let lift = if feed.view.bay_gangway_on_blocks {
                    1.
                } else if let Some((worker, _)) = feed.view.bay_gangway_lift {
                    lift_fraction(crate::progress(&feed.view, &feed.view.poses[worker]) as f32)
                } else if let Some((_, left)) = feed.view.bay_gangway_jacking {
                    let elapsed = (feed.view.visual_time() - feed.view.minute as f64).clamp(0., 1.);
                    (1. - (left as f32 - elapsed as f32) / 8.).clamp(0., 1.)
                } else if feed.view.bay_gangway_worker.is_some()
                    && feed.view.bay_gangway_measuring.is_none()
                {
                    1.
                } else {
                    0.
                };
                transform.translation = *head + FALLEN_RAMP.lerp(LIFTED_RAMP, lift);
                transform.rotation = Quat::from_rotation_z(-0.42 * (1. - lift));
                feed.view.bay_gangway_sound == Some(false)
            }
        };
        visibility.set_if_neq(if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (mut crate_, mut transform, material, scene, mut visibility) in &mut crates {
        let place = feed
            .view
            .bay_cargo
            .iter()
            .find(|cargo| cargo.serial == crate_.serial);
        let authored = crate_model_path(crate_.model, crate_.wet_variant).is_some();
        let at =
            match place.map(|cargo| cargo.place) {
                Some(Place::Room(room)) if feed.data.rooms[room].key == "bay-ferry" => {
                    feed.fleet.piers.room(room).map(|pier| {
                        pier.head() + Vec3::new(0.0, if authored { 0.0 } else { 0.64 }, 1.6)
                    })
                }
                Some(Place::Room(room)) => {
                    let r = &feed.data.rooms[room];
                    let x = r.x + (crate_.slot as f64 - 1.) * 2.5;
                    let z = r.y;
                    let y = match r.key.as_str() {
                        "bay-pier-walk" => YARD_RACK_TOP,
                        "bay-working-apron" => crate::scene::deck_top(),
                        _ => feed.ground.kernel.height(x, z) as f32,
                    };
                    Some(Vec3::new(
                        x as f32,
                        y + if authored { 0.0 } else { 0.64 },
                        z as f32,
                    ))
                }
                Some(Place::Carried(who)) => figures
                    .iter()
                    .find(|(person, _)| person.0 == who)
                    .map(|(_, tr)| {
                        tr.transform_point(Vec3::new(0., if authored { 1.03 } else { 1.35 }, 0.85))
                    }),
                _ => None,
            };
        visibility.set_if_neq(if at.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some(at) = at {
            let wet = place.is_some_and(|cargo| cargo.wet);
            transform.translation = at;
            if let Some(mut material) = material {
                material.0 = if wet {
                    crate_.wet.clone()
                } else {
                    crate_.dry.clone()
                };
            }
            if wet != crate_.wet_variant {
                if let (Some(path), Some(mut scene)) = (crate_model_path(crate_.model, wet), scene)
                {
                    scene.0 = server.load(path);
                }
                crate_.wet_variant = wet;
            }
        }
    }
}

#[test]
fn bay_crate_assets_have_drawable_dry_wet_pairs() {
    for model in [
        BayCrateModel::Rope,
        BayCrateModel::Floats,
        BayCrateModel::Fittings,
    ] {
        let dry = crate_model_path(model, false).unwrap();
        let wet = crate_model_path(model, true).unwrap();
        assert_ne!(dry, wet);
        let mut triangle_counts = Vec::new();
        for path in [dry, wet] {
            let asset = path
                .strip_prefix("models/tango/")
                .and_then(|path| path.strip_suffix("#Scene0"))
                .unwrap_or_else(|| panic!("invalid bay crate scene path: {path}"));
            let glb = crate::tango_models::read(asset);
            // The parser reports mesh-local accessor bounds, not the scene's
            // transformed dimensions. The generator manifest records the
            // re-imported Blender scene bounds; check drawable pairs here.
            assert!(glb.triangles > 0, "{path} has no drawable geometry");
            triangle_counts.push(glb.triangles);
        }
        assert_eq!(triangle_counts[0], triangle_counts[1]);
    }
}
