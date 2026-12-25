use super::*;
use bevy::{
    asset::RenderAssetUsages,
    math::DVec2,
    mesh::{Indices, PrimitiveTopology},
};
use std::collections::{HashMap, HashSet};
#[derive(Component)]
pub struct Part {
    pub room: usize,
    pub roof: bool,
    pub wall: bool,
}
#[derive(Component)]
pub struct HomeDoor;
#[derive(Component)]
pub struct Figure(pub usize);
/// A thin ring at a resident's feet; its colour shows the current activity.
#[derive(Component)]
pub struct Base(pub usize);
/// Paint each resident's ring in the style module's colour for their current
/// act, so work, meals, talk, rest and sleep read from across the village.
pub fn show_activity(
    watch: Res<observer::Watch>,
    feed: Res<Feed>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    walking: Res<activity::Walking>,
    dragons: Query<(), With<cast::dragon::Rig>>,
    figures: Query<&GlobalTransform, With<Figure>>,
    mut bases: Query<(
        &Base,
        &ChildOf,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Visibility,
    )>,
    mut inks: Local<HashMap<u32, Handle<StandardMaterial>>>,
) {
    for (Base(i), parent, mut marker, mut m, mut seen) in &mut bases {
        let Some(p) = feed.view.poses.get(*i) else {
            continue;
        };
        // A ring belongs on the floor under someone standing or seated. On a
        // figure laid down (asleep in bed, floating in a pool) it would stand
        // on edge at their feet, so it is not drawn.
        let upright = figures
            .get(parent.parent())
            .map_or(true, |at| ring_lies_flat(at.up().y));
        seen.set_if_neq(if upright && watch.subtitle().is_none() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        // Undo the runner's lean and vertical bounce in figure space.
        // Dragons take their stride from a separate animation clip.
        let mut at = activity_marker_transform();
        if let Some(step) = walking.1.get(*i).filter(|step| step.running)
            && !dragons.contains(parent.parent())
        {
            let lean = Quat::from_rotation_x(step.pitch());
            at.translation = lean.inverse() * (at.translation - step.body_offset(lean));
            at.rotation = lean.inverse() * at.rotation;
        }
        marker.set_if_neq(at);
        // Use the existing ring for the team so the feet stay visible.
        let c = field_game::player(&feed.view, *i).map_or_else(
            || crate::style::activity(p.act),
            |(_, slot)| field_game::TEAM_COLORS[slot % 2],
        );
        let h = inks
            .entry(c)
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: color(c),
                    emissive: color(c).to_linear() * 0.16,
                    perceptual_roughness: 0.9,
                    ..default()
                })
            })
            .clone();
        if m.0 != h {
            m.0 = h;
        }
    }
}
/// Whether a figure whose own up axis has this world height is upright enough
/// for the ring at its feet to lie on the floor (within about 35 degrees).
fn ring_lies_flat(up_y: f32) -> bool {
    up_y > 0.82
}
#[cfg(test)]
mod ring_tests {
    #[test]
    fn a_ring_is_drawn_under_the_upright_and_not_beside_a_sleeper() {
        assert!(super::ring_lies_flat(1.));
        // A runner leans well forward and keeps the ring.
        assert!(super::ring_lies_flat(25f32.to_radians().cos()));
        // Lying on a bed, on either side or on the back.
        assert!(!super::ring_lies_flat(0.));
        assert!(!super::ring_lies_flat(70f32.to_radians().cos()));
    }
}
/// The planar mesh faces up and sits a little off the floor to avoid flicker.
pub fn activity_marker_transform() -> Transform {
    Transform::from_xyz(0., 0.05, 0.)
        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
}

#[derive(Component)]
pub struct Limb(pub usize, pub f32);
/// A beast-folk part that idles: `amp` is the side-to-side (tail) and
/// up-down (head) travel about `home`, phased by the resident's id.
#[derive(Component)]
pub struct Sway {
    pub id: usize,
    pub amp: [f32; 2],
    pub home: Vec3,
}
/// The Sunbeam head rotates at the neck rather than bobbing on its mount.
#[derive(Component)]
pub struct SunbeamHead;
#[derive(Component)]
pub struct RelayDish;
#[derive(Component)]
pub struct DragonTail;

/// The idle clock beast-folk sway on. It is driven by the preview's visual
/// clock: it only advances while the sim runs (or a paused step moves the
/// visual time), at a steady real-time pace so high speeds do not jitter.
#[derive(Default)]
pub struct SwayClock {
    pub seconds: f32,
    last: Option<f64>,
}
impl SwayClock {
    pub fn tick(&mut self, visual: f64, speed: u32, delta: f32) -> f32 {
        let moved = self.last.is_some_and(|l| visual != l);
        if speed != 0 || moved {
            self.seconds += delta;
        }
        self.last = Some(visual);
        self.seconds
    }
}
pub fn sway(
    time: Res<Time>,
    feed: Res<Feed>,
    mut clock: Local<SwayClock>,
    walk: Res<crate::activity::Walking>,
    mut parts: Query<(
        &Sway,
        &mut Transform,
        Has<SunbeamHead>,
        Has<RelayDish>,
        Has<DragonTail>,
        Option<&crate::cast::tail::Tail>,
    )>,
    mut bones: Query<&mut Transform, Without<Sway>>,
) {
    let now = clock.tick(feed.view.visual_time(), feed.view.speed, time.delta_secs());
    for (s, mut tr, sunbeam, relay, dragon_tail, tail) in &mut parts {
        let phase = s.id as f32 * 1.37;
        if relay {
            tr.translation = s.home;
            let working = matches!(feed.view.poses[s.id].act, Act::Work | Act::Assist);
            tr.rotation = Quat::from_rotation_y(
                (now * 0.78 + phase).sin() * if working { 0.68 } else { 0.16 },
            );
            continue;
        }
        if sunbeam {
            tr.translation = s.home;
            let scan = crate::activity::sunbeam_watch(&feed.data, &feed.view.poses[s.id], s.id);
            tr.rotation =
                Quat::from_rotation_y((now * 0.87 + phase).sin() * if scan { 0.20 } else { 0.07 })
                    * Quat::from_rotation_x((now * 1.12 + phase).sin() * 0.027);
            continue;
        }
        if dragon_tail || tail.is_some() {
            let pose = &feed.view.poses[s.id];
            let walking = walk.0.get(s.id).copied().unwrap_or(false);
            let seated = crate::table_game::seated(&feed, s.id)
                .or_else(|| crate::dice::seated(&feed, s.id))
                .map(|_| 1.)
                .or_else(|| crate::dining_settle(&feed, pose))
                .unwrap_or_else(|| {
                    let resting =
                        matches!(pose.act, Act::Rest | Act::Eat);
                    let seated_pastime =
                        pose.act == Act::Personal && crate::activity::seat(&feed, s.id).is_some();
                    let wash_seated = crate::occupancy::wash_house_seat(&feed.data, pose).is_some();
                    if !walking && (resting || seated_pastime || wash_seated) {
                        1.
                    } else {
                        0.
                    }
                });
            if let Some(tail) = tail {
                let stride = walking.then(|| walk.1[s.id]);
                let sleeping = matches!(pose.act, Act::Sleep | Act::Wake);
                let turns = crate::cast::tail::bend(now, phase, stride, seated, sleeping);
                for (&bone, rotation) in tail.0.iter().zip(turns) {
                    if let Ok(mut joint) = bones.get_mut(bone) {
                        joint.rotation = rotation;
                    }
                }
                continue;
            }
            let sweep = (now * 1.45 + phase).sin() * if walking { 0.10 } else { 0.045 };
            // Swing at the pelvis. When the hip lowers, angle the tail
            // beside the seat and lift the tip clear of the floor.
            tr.translation = s.home;
            tr.rotation = Quat::from_rotation_y(sweep - 0.28 * seated)
                * Quat::from_rotation_x(if walking { 0.045 } else { 0.27 * seated });
            continue;
        }
        tr.translation = s.home
            + Vec3::new(
                (now * 2.1 + phase).sin() * s.amp[0],
                (now * 1.6 + phase).sin() * s.amp[1],
                0.,
            );
    }
}
pub fn center(r: &sim_core::Room) -> Vec3 {
    Vec3::new(r.x as f32, r.z as f32, r.y as f32)
}
pub fn world([x, y, z]: sim_core::Waypoint) -> Vec3 {
    Vec3::new(x as f32, z as f32, y as f32)
}
pub fn facing(d: &sim_core::Content, j: usize) -> Quat {
    Quat::from_rotation_y(d.yaw(j) as f32)
}
pub use crate::style::{color, fade};
use crate::{
    exterior::{Role, TRIM},
    style::{SLATE, WOOD},
};
/// Piers, sheds and scattered trees are laid out by hand for the two towns
/// first built. A station or island has only its rooms and its ground.
fn hand_placed(key: &str) -> bool {
    matches!(key, "reach" | "bay")
}

/// A triangular prism: base one metre wide on y = 0, apex one metre up,
/// one metre deep, centred on x and z. Scaled into a gable end.
fn prism() -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::PrimitiveTopology;
    let (a, b, c) = ([-0.5, 0., 0.], [0.5, 0., 0.], [0., 1., 0.]);
    let face = |z: f32| [[a[0], a[1], z], [b[0], b[1], z], [c[0], c[1], z]];
    let mut pos: Vec<[f32; 3]> = vec![];
    let mut nor: Vec<[f32; 3]> = vec![];
    let mut tri = |p: [[f32; 3]; 3], n: [f32; 3]| {
        pos.extend(p);
        nor.extend([n; 3]);
    };
    tri([face(0.5)[0], face(0.5)[1], face(0.5)[2]], [0., 0., 1.]);
    tri([face(-0.5)[0], face(-0.5)[2], face(-0.5)[1]], [0., 0., -1.]);
    // Sloped sides.
    let n = [0.9, 0.42, 0.];
    tri([[b[0], 0., 0.5], [c[0], 1., 0.5], [c[0], 1., -0.5]], n);
    tri([[b[0], 0., 0.5], [c[0], 1., -0.5], [b[0], 0., -0.5]], n);
    let n = [-0.9, 0.42, 0.];
    tri([[a[0], 0., -0.5], [c[0], 1., -0.5], [c[0], 1., 0.5]], n);
    tri([[a[0], 0., -0.5], [c[0], 1., 0.5], [a[0], 0., 0.5]], n);
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
}

/// The end wall under a vaulted roof: half an ellipse one unit wide and one
/// unit high, as thick as `prism`, so it scales the same way.
fn arch() -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::PrimitiveTopology;
    const STEPS: usize = 16;
    let rim = |k: usize, z: f32| {
        let t = k as f32 / STEPS as f32 * std::f32::consts::PI;
        [0.5 * t.cos(), t.sin(), z]
    };
    let mut pos: Vec<[f32; 3]> = vec![];
    let mut nor: Vec<[f32; 3]> = vec![];
    for k in 0..STEPS {
        pos.extend([[0., 0., 0.5], rim(k, 0.5), rim(k + 1, 0.5)]);
        nor.extend([[0., 0., 1.]; 3]);
        pos.extend([[0., 0., -0.5], rim(k + 1, -0.5), rim(k, -0.5)]);
        nor.extend([[0., 0., -1.]; 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
}

fn sunbeam_visor() -> Mesh {
    // Cross-sections follow the broad brow into the downturned tip.
    // The face is one continuous shell, not overlapping spheres.
    let rings: [(f32, f32, f32, f32); 7] = [
        (0.17, 2.18, 0.08, 0.08),
        (0.26, 2.18, 0.275, 0.245),
        (0.40, 2.14, 0.280, 0.247),
        (0.54, 2.08, 0.242, 0.232),
        (0.66, 2.01, 0.195, 0.210),
        (0.75, 1.94, 0.128, 0.148),
        (0.80, 1.91, 0.055, 0.071),
    ];
    const SIDES: u32 = 20;
    let mut points = Vec::with_capacity(rings.len() * SIDES as usize + 2);
    let mut indices = Vec::new();
    for (z, y, rx, ry) in rings {
        for i in 0..SIDES {
            let (s, c) = (std::f32::consts::TAU * i as f32 / SIDES as f32).sin_cos();
            points.push([rx * c, y + ry * s, z]);
        }
    }
    let last = (rings.len() as u32 - 1) * SIDES;
    let back = points.len() as u32;
    points.extend([[0., 2.18, 0.14], [0., 1.91, 0.82]]);
    for ring in 0..rings.len() as u32 - 1 {
        for j in 0..SIDES {
            let a = ring * SIDES + j;
            let b = ring * SIDES + (j + 1) % SIDES;
            indices.extend([a, b, a + SIDES, b, b + SIDES, a + SIDES]);
        }
    }
    for j in 0..SIDES {
        let next = (j + 1) % SIDES;
        indices.extend([back, next, j, back + 1, last + j, last + next]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_indices(Indices::U32(indices));
    mesh.compute_smooth_normals();
    mesh
}

#[derive(Component)]
pub struct IslandSun;

#[derive(Component)]
pub struct PierLight;

/// A walkway for hand carts and row boats, not a ship berth.
pub const PIER_WIDTH: f32 = 6.;
const PIER_THICKNESS: f32 = 0.8;
/// Weathered fish-box colours: faded blue, bleached red, grey green, sun-worn
/// timber.
const FISH_BOXES: [u32; 5] = [0x6d8590, 0x8f5f52, 0x74806c, 0x9a8f7c, 0x7f8a8c];
/// Silvered, unpainted timber for the derrick.
const DERRICK: u32 = 0x8b8a82;

fn pier_centre(origin_x: f32) -> Vec3 {
    Vec3::new(origin_x - 34., -0.26, 370.)
}

/// Height of the pier's walking surface (top of the deck slab).
pub(crate) fn deck_top() -> f32 {
    pier_centre(0.).y + PIER_THICKNESS / 2.
}

/// Piles along both edges of the pier: (centre, size). Each stops just
/// under the deck top so none pokes through the walking surface.
fn pier_piles(origin_x: f32) -> Vec<(Vec3, Vec3)> {
    let pier = pier_centre(origin_x);
    let (side, foot) = (0.6, pier.y - 4.);
    let top = deck_top() - 0.02;
    let mut out = vec![];
    for t in 0..9 {
        for sign in [-1., 1.] {
            out.push((
                Vec3::new(
                    pier.x + t as f32 * 11. - 75.,
                    (foot + top) / 2.,
                    pier.z + sign * (PIER_WIDTH / 2. - side / 2.),
                ),
                Vec3::new(side, top - foot, side),
            ));
        }
    }
    out
}

/// Where each pier lamp's light hangs: under a lamp head on a post standing
/// on the deck edge, one on each side, near the landward end.
pub fn pier_lamps(origin_x: f32) -> [Vec3; 2] {
    let pier = pier_centre(origin_x);
    let edge = PIER_WIDTH / 2. - 0.35;
    [
        Vec3::new(origin_x - 20., 4.3, pier.z + edge),
        Vec3::new(origin_x - 60., 4.3, pier.z - edge),
    ]
}


pub fn solar_elevation(minute: u64) -> f32 {
    // Approximate daylight at 53 degrees north; local clock noon is solar noon.
    let day = (minute / 1440 % 365) as f32;
    let hour_angle = (minute % 1440) as f32 / 1440. * std::f32::consts::TAU - std::f32::consts::PI;
    let latitude = 53_f32.to_radians();
    let declination = 23.44_f32.to_radians() * (std::f32::consts::TAU * (day - 80.) / 365.).sin();
    (latitude.sin() * declination.sin() + latitude.cos() * declination.cos() * hour_angle.cos())
        .asin()
}

pub fn day_amount(minute: u64) -> f32 {
    fade(-0.13, 0.22, solar_elevation(minute))
}

pub fn lamp_direction(minute: u64, elevation: f32, moon: f32) -> Vec3 {
    let az = (minute % 1440) as f32 / 1440. * std::f32::consts::TAU;
    // The lamp is dark between sunset's end and moonrise, so the swap from
    // the sun's side of the sky to the moon's is never seen.
    if moon > 0. {
        let az = az + std::f32::consts::PI;
        Vec3::new(az.sin(), 0.85_f32.tan(), -az.cos()).normalize()
    } else {
        Vec3::new(az.sin(), elevation.max(0.025).tan(), -az.cos()).normalize()
    }
}

pub fn atmosphere(
    feed: Res<Feed>,
    view: Res<View>,
    mut sun: Single<(&mut DirectionalLight, &mut Transform), With<IslandSun>>,
    mut pier_lights: Query<&mut PointLight, With<PierLight>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut seen: Local<Option<(u64, bool, bool, bool, bool, u64)>>,
) {
    let (minute, weather) = lighting_inputs(&feed, &view);
    let key = (
        minute,
        view.atmosphere,
        weather.is_some_and(|w| w.fog),
        weather.is_some_and(|w| w.precip),
        weather.is_some_and(|w| w.celsius <= 1),
        weather.map_or(0, |w| w.wind_kmh),
    );
    if *seen == Some(key) {
        return;
    }
    *seen = Some(key);
    let elevation = solar_elevation(minute);
    let m = crate::style::mood(elevation, weather);
    let direction = lamp_direction(minute, elevation, m.moon);
    let (light, transform) = &mut *sun;
    light.illuminance = m.sun_lux;
    light.color = m.sun;
    light.shadows_enabled = m.shadows;
    **transform = Transform::from_translation(direction * 500.).looking_at(Vec3::ZERO, Vec3::Y);
    ambient.color = m.fill;
    ambient.brightness = m.fill_brightness;
    for mut pier in &mut pier_lights {
        pier.intensity = (1. - m.day) * 35_000.;
    }
    // Weather changes the island lighting, not the camera's depth layers.
    // Camera-distance fog painted a band across the old orthographic pans,
    // and the eye's distance still changes with zoom.
    clear.0 = m.sky;
}

pub(crate) fn lighting_inputs<'a>(
    feed: &'a Feed,
    view: &View,
) -> (u64, Option<&'a sim_core::Weather>) {
    // The island map is lit as a chart, the same at any hour and in any weather.
    if view.atmosphere && !view.atlas {
        (feed.view.minute, Some(&feed.view.weather))
    } else {
        (172 * 1440 + 660, None)
    }
}


pub const OVERHEAD_FOV: f32 = std::f32::consts::FRAC_PI_6;

pub fn main_projection() -> Projection {
    Projection::Perspective(PerspectiveProjection {
        fov: OVERHEAD_FOV,
        near: 1.,
        far: 10_000.,
        ..default()
    })
}

/// Eye distance for a vertical span in metres at the focus.
pub fn overhead_distance(span: f32, fov: f32) -> f32 {
    span / (2. * (fov / 2.).tan())
}

/// Clear intervening terrain without changing the tracked subject’s apparent size.
pub fn clear_tilt(
    focus: Vec3,
    yaw: f32,
    tilt: f32,
    distance: f32,
    floor: impl Fn(f32, f32) -> f32,
) -> f32 {
    let back = Quat::from_rotation_y(yaw) * Vec3::Z;
    let reach = distance * tilt.cos();
    if reach < 6. {
        return tilt;
    }
    let mut needed = tilt;
    let mut station: f32 = 6.;
    // Keep nearby samples fixed as the eye moves. The last sample checks
    // the eye itself, and coincides with each station as it passes it.
    loop {
        let along = station.min(reach);
        let at = focus + back * along;
        // Clear the ground by a little more the farther it is from the
        // subject, so a long grazing slope does not fill the lower view.
        let rise = floor(at.x, at.z) + 2. + along * 0.03 - focus.y;
        if rise > 0. {
            needed = needed.max(rise.atan2(along));
        }
        if along == reach {
            break;
        }
        station *= 1.55;
    }
    needed.min(1.57)
}


/// Shadow cascades for the overhead camera. Cascade bounds are depths from
/// the eye, and the perspective eye stands about 1.9 view-heights back, so
/// fixed bounds would cut shadows off mid-screen when zoomed out and spend
/// the sharpest cascade on empty air. These start just in front of the
/// nearest visible ground and put the second cascade on the focus.
pub fn overhead_cascades(distance: f32) -> bevy::light::CascadeShadowConfig {
    // About a 1070 m span. The old lens's shadows had already left the
    // focus by then, and drawing town-wide shadow casters from farther out
    // would cost frame time for shadows too small to see.
    if distance > 2_000. {
        return default_cascades();
    }
    bevy::light::CascadeShadowConfigBuilder {
        minimum_distance: distance * 0.25,
        first_cascade_far_bound: distance * 0.9,
        maximum_distance: distance * 2. + 600.,
        ..default()
    }
    .build()
}

/// The sun's cascades for every other lens (free camera, capture poses).
pub fn default_cascades() -> bevy::light::CascadeShadowConfig {
    bevy::light::CascadeShadowConfigBuilder {
        first_cascade_far_bound: 80.,
        maximum_distance: 1900.,
        ..default()
    }
    .build()
}

/// Fits the sun's shadow cascades to the main camera while it uses the
/// overhead lens, and puts the fixed ones back for any other lens.
pub fn overhead_shadows(
    view: Res<View>,
    camera: Single<(&Transform, &Projection), With<crate::pip::MainCam>>,
    mut sun: Single<&mut bevy::light::CascadeShadowConfig, With<IslandSun>>,
    mut fitted: Local<Option<f32>>,
) {
    let (eye, lens) = *camera;
    let overhead = matches!(lens, Projection::Perspective(p) if p.fov == OVERHEAD_FOV);
    let distance = overhead.then(|| eye.translation.distance(view.camera_focus()));
    // Refit only when the eye has moved noticeably nearer or farther, so a
    // steady view keeps steady shadow texels.
    let same = match (*fitted, distance) {
        (Some(a), Some(b)) => (a - b).abs() <= a * 0.02,
        (None, None) => true,
        _ => false,
    };
    if same {
        return;
    }
    *fitted = distance;
    **sun = distance.map_or_else(default_cascades, overhead_cascades);
}

/// Find the first natural waterline south of the landing, beyond the dug slip.
fn bay_shore_crossing(ground: &sim_core::geography::ground::Ground, x: f64) -> Option<f64> {
    let level = f64::from(crate::water::LEVEL);
    // Search in short intervals and interpolate within the crossing interval.
    let mut land = ground.height(x, 480.);
    if land <= level {
        return None;
    }
    for z in (485..=800).step_by(5) {
        let water = ground.height(x, f64::from(z));
        if water <= level {
            let fraction = (land - level) / (land - water);
            return Some(f64::from(z) - 5. * (1. - fraction));
        }
        land = water;
    }
    None
}


pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut clads: ResMut<Assets<crate::cladding::CladMaterial>>,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    windowless: Res<crate::Windowless>,
) {
    let d = &feed.data;
    commands.spawn((
        Camera3d::default(),
        crate::playtest::presentation::camera_target(windowless.0.is_some()),
        crate::pip::MainCam,
        bevy::core_pipeline::prepass::DepthPrepass,
        bevy_egui::PrimaryEguiContext,
        main_projection(),
        Transform::from_xyz(500., 750., 850.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: color(0xe3f1ff),
        brightness: 310.,
        ..default()
    });
    commands.spawn((
        IslandSun,
        DirectionalLight {
            illuminance: 6100.,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(-400., 660., 300.).looking_at(Vec3::ZERO, Vec3::Y),
        default_cascades(),
    ));
    // Warm dock fixtures make each pier legible even when the town goes dark.
    // Each hangs under a lamp head on a post (drawn with the pier below).
    for town in d.settlements.iter().filter(|t| hand_placed(&t.key)) {
        let Some(port) = feed.fleet.piers.origin(town.origin_x as f32) else {
            continue;
        };
        for lamp in pier_lamps(town.origin_x as f32) {
            let lamp = port.at(lamp);
            commands.spawn((
                PierLight,
                PointLight {
                    intensity: 0.,
                    color: crate::style::raw(crate::style::LAMP),
                    range: 34.,
                    radius: 0.3,
                    ..default()
                },
                Transform::from_translation(lamp),
            ));
        }
    }
    let cube = meshes.add(Cuboid::default());
    let rock = meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap());
    let cone = meshes.add(Cone::new(0.5, 1.0));
    let mut palette = HashMap::new();
    let mut mat = |c| {
        palette
            .entry(c)
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: color(c),
                    perceptual_roughness: 0.87,
                    ..default()
                })
            })
            .clone()
    };
    // A box built while `finish` is set wears that cladding instead of flat paint.
    let finish = std::cell::Cell::new(None::<(crate::cladding::Finish, f32)>);
    let mut clad_palette = HashMap::new();
    let mut make = |mesh: &Handle<Mesh>, c, u: Vec3, q: Quat, size: Vec3, part: Option<Part>| {
        let mut ent = commands.spawn((
            Mesh3d(mesh.clone()),
            Transform {
                translation: u,
                rotation: q,
                scale: size,
            },
        ));
        match finish.get() {
            Some((kind, wear)) => {
                let key = (c, kind, (wear * 6.) as u8);
                let h = clad_palette
                    .entry(key)
                    .or_insert_with(|| {
                        clads.add(crate::cladding::material(color(c), kind, key.2 as f32 / 6.))
                    })
                    .clone();
                ent.insert(MeshMaterial3d(h));
            }
            None => {
                ent.insert(MeshMaterial3d(mat(c)));
            }
        }
        if let Some(p) = part {
            ent.insert(p);
        }
    };
    let id = Quat::IDENTITY;
    // The sea is `water::build`'s animated material.
    if let Some((town, bay)) = d
        .settlements
        .iter()
        .enumerate()
        .find(|(_, town)| town.key == "bay")
    {
        let shore_rock = meshes.add(Sphere::new(0.5).mesh().ico(0).unwrap());
        // A low bank behind the stand leaves the curb and the meeting open.
        let stand = center(&d.rooms[d.center(town)]) + crate::services::SHUTTLE_STAND_OFFSET;
        for (dx, dz, width) in [
            (-4., 8., 2.1),
            (-1., 9., 3.2),
            (2.5, 8., 2.7),
            (5., 9.5, 1.8),
        ] {
            let mut p = stand + Vec3::new(dx, 0., dz);
            p.y = crate::terrain::surface(&feed.ground, f64::from(p.x), f64::from(p.z)) as f32;
            make(
                &rock,
                0x70834b,
                p + Vec3::Y * 0.15,
                Quat::from_rotation_y(dx),
                Vec3::new(width, width * 0.28, width * 0.8),
                None,
            );
        }

        let waterline = crate::water::LEVEL;
        // Low outcrops on the natural bank south of the ferry slip. The
        // darker toe sits in the wash and the exposed crown catches light.
        for (offset, span, turn) in [
            (-64., 5.8, 0.46),
            (-28., 3.6, 1.25),
            (8., 6.4, -0.34),
            (29., 4.2, 0.95),
            (76., 5.2, 0.18),
            (106., 3.2, -1.1),
        ] {
            let x = bay.origin_x + offset;
            let Some(z) = bay_shore_crossing(&feed.ground.kernel, x) else {
                continue;
            };
            let p = Vec3::new(x as f32, waterline, z as f32);
            make(
                &shore_rock,
                0x454541,
                p - Vec3::Y * 0.38,
                Quat::from_rotation_y(turn),
                Vec3::new(span, 1.75, span * 0.70),
                None,
            );
            make(
                &shore_rock,
                0x62615b,
                p + Vec3::new(0.3, 0.03, -0.7),
                Quat::from_rotation_y(turn + 0.30),
                Vec3::new(span * 0.67, 2.15, span * 0.50),
                None,
            );
        }

        // The same basalt and shingle on the dry ground behind the Quay.
        // These pockets lie clear of its entrance and of the Pier walk.
        if let Some(quay) = d.rooms.iter().find(|room| room.key == "bay-quay") {
            for (dx, dz, width, turn) in [
                (14., 34., 7.0, 0.42),
                (22., 31., 5.4, 0.75),
                (29., 24., 6.6, -0.50),
                (34., 19., 4.0, -0.83),
                (7., 43., 4.8, 0.28),
            ] {
                let (x, z) = (quay.x + dx, quay.y + dz);
                if feed.ground.kernel.gap(x, z) < 5. {
                    continue;
                }
                let h = crate::terrain::surface(&feed.ground, x, z) as f32;
                let p = Vec3::new(x as f32, h, z as f32);
                make(
                    &shore_rock,
                    crate::style::SHINGLE,
                    p,
                    Quat::from_rotation_y(turn),
                    Vec3::new(width, 0.36, width * 0.61),
                    None,
                );
                for (offset, scale) in [(-0.29, 0.31), (0.08, 0.20), (0.31, 0.16)] {
                    make(
                        &shore_rock,
                        crate::style::ROCK,
                        p + Vec3::new(width * offset, 0.15, width * offset * turn),
                        Quat::from_rotation_y(turn + offset),
                        Vec3::new(width * scale, 0.55, width * scale * 0.72),
                        None,
                    );
                }
            }
        }
    }
    for town in d.settlements.iter().filter(|t| hand_placed(&t.key)) {
        let x = town.origin_x as f32;
        for k in 0..390 {
            let p = Vec3::new(
                x + 15. + (k * 281 % 961) as f32,
                0.,
                (k * k * 7 % 983) as f32 - 85.,
            );
            let p = Vec3::new(
                p.x,
                feed.ground.kernel.height(p.x as f64, p.z as f64) as f32,
                p.z,
            );
            if p.y < 2.
                || d.rooms.iter().any(|r| p.distance(center(r)) < 32.)
                || d.streets().iter().any(|edge| {
                    let a = world(edge.a);
                    let v = world(edge.b) - a;
                    p.distance(a + v * ((p - a).dot(v) / v.length_squared().max(1.)).clamp(0., 1.))
                        < 6.
                })
            {
                continue;
            }
            // Treeless tundra: low tussock mounds and scattered basalt boulders.
            let w = 1.4 + (k % 7) as f32 * 0.45;
            make(
                &rock,
                0x70834b,
                p + Vec3::Y * 0.2 * w,
                Quat::from_rotation_y(k as f32),
                Vec3::new(w * 1.6, w * 0.55, w * 1.3),
                None,
            );
            if k % 4 == 0 {
                make(
                    &rock,
                    [0x55575a, 0x68645c, 0x4a4c50][k % 3],
                    p + Vec3::new(3., 0.3, 2.),
                    Quat::from_rotation_y(k as f32 * 1.7),
                    Vec3::new(2.2 + (k % 5) as f32 * 0.5, 1.1, 1.8),
                    None,
                );
            }
        }
        let Some(port) = feed.fleet.piers.origin(x) else {
            continue;
        };
        let access = world(d.anchor(port.room));
        let yard_real = port.at(Vec3::new(x + 40., 0., 370.));
        let run = access - yard_real;
        if port.reach && run.length() > 8. {
            make(
                &cube,
                0x687474,
                (access + yard_real) / 2. - Vec3::Y * 0.03,
                Quat::from_rotation_y(run.x.atan2(run.z)),
                Vec3::new(8., 0.10, run.length() + 5.),
                None,
            );
        }
        let apron = (!port.reach)
            .then(|| d.rooms.iter().find(|r| r.key == "bay-working-apron"))
            .flatten();
        if let Some(apron) = apron {
            let center = Vec3::new(apron.x as f32, 0., apron.y as f32);
            // Cover both the working apron and the ferry entrance so residents
            // and cargo meet the same deck that passengers walk out on.
            let min = (center - Vec3::new(apron.width as f32 / 2., 0., apron.depth as f32 / 2.))
                .min(access - Vec3::new(4., 0., 4.));
            let max = (center + Vec3::new(apron.width as f32 / 2., 0., apron.depth as f32 / 2.))
                .max(access + Vec3::new(4., 0., 4.));
            make(
                &cube,
                0x747b77,
                ((min + max) / 2.).with_y(deck_top() - 0.18),
                id,
                (max - min).with_y(0.36),
                None,
            );
        }
        let mut place = |mesh: &Handle<Mesh>, colour, at, turn, scale, part| {
            make(
                mesh,
                colour,
                port.at(at),
                port.rotation() * turn,
                scale,
                part,
            );
        };
        if town.key == "reach" {
            // A low boat-repair shed on the sheltered side, away from the
            // simulated road. The painted door and paired lamps face the water.
            let shed = Vec3::new(x + 2.5, 0., 308.);
            place(
                &cube,
                0x514b42,
                shed + Vec3::Y * 0.12,
                id,
                Vec3::new(24., 0.3, 28.),
                None,
            );
            place(
                &cube,
                0xaebba9,
                shed + Vec3::Y * 3.15,
                id,
                Vec3::new(19., 6., 24.),
                None,
            );
            for side in [-1., 1.] {
                place(
                    &cube,
                    0x35444b,
                    shed + Vec3::new(side * 5.1, 6.9, 0.),
                    Quat::from_rotation_z(-side * 0.22),
                    Vec3::new(10.9, 0.32, 26.),
                    None,
                );
            }
            for i in -5..=5 {
                let z = i as f32 * 2.;
                place(
                    &cube,
                    0x889a8b,
                    shed + Vec3::new(-9.53, 3.65, z),
                    id,
                    Vec3::new(0.07, 4.7, 0.12),
                    None,
                );
            }
            place(
                &cube,
                0x24545b,
                shed + Vec3::new(-9.64, 2.3, 0.),
                id,
                Vec3::new(0.24, 4.55, 7.4),
                None,
            );
            place(
                &cube,
                0x829e98,
                shed + Vec3::new(-9.79, 2.32, 0.),
                id,
                Vec3::new(0.07, 4.55, 0.11),
                None,
            );
            for side in [-1., 1.] {
                place(
                    &cube,
                    0x473f36,
                    shed + Vec3::new(-9.77, 3.55, side * 7.8),
                    id,
                    Vec3::new(0.14, 2.1, 3.2),
                    None,
                );
                place(
                    &cube,
                    0xe6b875,
                    shed + Vec3::new(-9.87, 3.55, side * 7.8),
                    id,
                    Vec3::new(0.1, 1.59, 2.72),
                    None,
                );
            }
            let ramp_start = Vec3::new(x + 5.5, 0.012, 322.);
            let ramp_end = Vec3::new(x + 17., 0.012, 349.);
            let line = ramp_end - ramp_start;
            place(
                &cube,
                0x777260,
                ramp_start.lerp(ramp_end, 0.5),
                Quat::from_rotation_y(line.x.atan2(line.z)),
                Vec3::new(4.8, 0.045, line.length()),
                None,
            );
            let loft = shed + Vec3::new(-7., 0.05, 16.5);
            place(&cube, 0x8a7054, loft, id, Vec3::new(14., 0.18, 6.5), None);
            for i in 0..3 {
                place(
                    &cube,
                    0x8c6441,
                    loft + Vec3::new(i as f32 * 2.05 - 2., 0.71, 0.8),
                    id,
                    Vec3::new(1.62, 1.2, 1.7),
                    None,
                );
            }
        }
        // Waterfront landing apron. Decorative only: a small timber fishing
        // landing, so fish boxes on pallets and one hand derrick, nothing
        // industrial.
        let yard = Vec3::new(x + 40., 0., 370.);
        if port.reach {
            place(&cube, 0x687474, yard, id, Vec3::new(54., 0.13, 51.), None);
        }
        for k in 0..if port.reach { 6 } else { 0 } {
            // Two short rows of pallets, each with a low stack of fish boxes.
            let pallet =
                yard + Vec3::new(17. + (k % 3) as f32 * 2.1, 0.14, (k / 3) as f32 * 2.4 - 6.);
            place(&cube, 0x6f6555, pallet, id, Vec3::new(1.2, 0.15, 1.0), None);
            let stack = 2 + (k * 5 + 1) % 3;
            for h in 0..stack {
                place(
                    &cube,
                    FISH_BOXES[(k + h) % FISH_BOXES.len()],
                    pallet + Vec3::new(0., 0.255 + h as f32 * 0.36, 0.),
                    Quat::from_rotation_y(((k + h) % 2) as f32 * 0.06 - 0.03),
                    Vec3::new(1.0, 0.34, 0.7),
                    None,
                );
            }
        }
        // One small timber derrick on the quay head, boom reaching over the
        // water beside the pier root.
        let foot = Vec3::new(x - 4., deck_top(), if port.reach { 377. } else { 372. });
        place(
            &cube,
            DERRICK,
            foot + Vec3::Y * 0.15,
            id,
            Vec3::new(1.6, 0.3, 1.6),
            None,
        );
        place(
            &cube,
            DERRICK,
            foot + Vec3::Y * 3.5,
            id,
            Vec3::new(0.34, 7., 0.34),
            None,
        );
        let lean: f32 = 0.6;
        let (boom_from, boom_len) = (foot + Vec3::Y * 1.5, 8.);
        let tip = boom_from + Vec3::new(-lean.cos(), lean.sin(), 0.) * boom_len;
        place(
            &cube,
            DERRICK,
            boom_from.lerp(tip, 0.5),
            Quat::from_rotation_z(-lean),
            Vec3::new(boom_len, 0.26, 0.26),
            None,
        );
        let mast_top = foot + Vec3::Y * 7.;
        let lift = tip - mast_top;
        place(
            &cube,
            0x3b3a36,
            mast_top.lerp(tip, 0.5),
            Quat::from_rotation_z(lift.y.atan2(lift.x)),
            Vec3::new(lift.length(), 0.05, 0.05),
            None,
        );
        place(
            &cube,
            0x3b3a36,
            tip - Vec3::Y * 1.5,
            id,
            Vec3::new(0.05, 3., 0.05),
            None,
        );
        place(
            &cube,
            0x4a4843,
            tip - Vec3::Y * 3.1,
            id,
            Vec3::new(0.3, 0.3, 0.3),
            None,
        );
        if port.reach {
            // Retain the landward edge of the preview-only slip. The open end of
            // the basin stays clear; this wall joins the pier to the dry apron.
            place(
                &cube,
                0x747b77,
                Vec3::new(x + 15., 0.02, 370.),
                id,
                Vec3::new(27., 0.24, 51.),
                None,
            );
            let quay = Vec3::new(x - 1., -1.7, 370.);
            place(&cube, 0x626866, quay, id, Vec3::new(3., 3.8, 51.), None);
            place(
                &cube,
                0x8a8980,
                Vec3::new(x - 1., 0.25, 370.),
                id,
                Vec3::new(4., 0.2, 51.),
                None,
            );
        }
        let pier = pier_centre(x);
        let half = PIER_WIDTH / 2.;
        // Match the kit end to the particular harbor's boarding head.
        let tip = if port.reach { -90. } else { -113. };
        let root = if port.reach {
            45.
        } else {
            port.shore.z - access.z
        };
        let length = root - tip;
        let deck_center = Vec3::new(x + (tip + root) / 2., pier.y, pier.z);
        place(
            &cube,
            WOOD,
            deck_center,
            id,
            Vec3::new(length, PIER_THICKNESS, PIER_WIDTH),
            None,
        );
        if town.key == "reach" {
            for board in 0..35 {
                place(
                    &cube,
                    [0xa28059, 0x9c7953, 0xa7835e, 0x977651][board % 4],
                    pier + Vec3::new(board as f32 * 4.48 - 76.2, 0.421, 0.),
                    id,
                    Vec3::new(4.36, 0.06, PIER_WIDTH - 0.9),
                    None,
                );
            }
            for side in [-1., 1.] {
                place(
                    &cube,
                    0x66534a,
                    pier + Vec3::new(-13., 0.55, side * (half - 0.25)),
                    id,
                    Vec3::new(124., 0.36, 0.5),
                    None,
                );
            }
        }
        for (centre, size) in pier_piles(x)
            .into_iter()
            .filter(|(p, _)| port.reach && p.x >= x + tip + 1.)
        {
            place(&cube, SLATE, centre, id, size, None);
        }
        if !port.reach {
            // Carry the deck from the foundation across the intertidal bank.
            // Each pair reaches the rendered seabed, including at low tide.
            let span = root - (tip + 3.);
            let bays = (span / 11.).ceil() as usize;
            for bay in 0..=bays {
                let along = root - span * bay as f32 / bays as f32;
                for side in [-1., 1.] {
                    let pile = Vec3::new(x + along, 0., pier.z + side * (half - 0.48));
                    let world = port.at(pile);
                    let bottom = crate::terrain::surface(
                        &feed.ground,
                        f64::from(world.x),
                        f64::from(world.z),
                    ) as f32
                        - 0.45;
                    let top = deck_top() - 0.04;
                    place(
                        &cube,
                        0x51443b,
                        pile.with_y((top + bottom) / 2.),
                        id,
                        Vec3::new(0.96, top - bottom, 0.96),
                        None,
                    );
                }
            }
            // The ferry boards here. Keep the deck edge open at its gangway.
            for side in [-1., 1.] {
                place(
                    &cube,
                    0xb28c58,
                    Vec3::new(
                        x - 107. + side * 4.,
                        deck_top() + 0.42,
                        pier.z + half - 0.46,
                    ),
                    id,
                    Vec3::new(0.72, 0.84, 0.72),
                    None,
                );
            }
        }
        // The pier shelters the small-craft pocket from the east. Its
        // open end faces the surveyed approach, clear of the ferry berth.
        for (offset, reach) in port.working_floats(d, &feed.ground) {
            let side = -1.;
            let dz = 370. + side * (half + reach / 2. - 0.2);
            let y = crate::water::LEVEL + 0.48;
            place(
                &cube,
                0x8d7865,
                Vec3::new(x + offset, y, dz),
                id,
                Vec3::new(4.2, 0.8, reach),
                None,
            );
            for rib in [-(reach * 0.32), 0., reach * 0.32] {
                place(
                    &cube,
                    0x655c56,
                    Vec3::new(x + offset, y + 0.44, dz + rib),
                    id,
                    Vec3::new(4.4, 0.12, 0.23),
                    None,
                );
            }
            for side in [-1., 1.] {
                place(
                    &cube,
                    SLATE,
                    Vec3::new(x + offset + side * 1.7, y + 0.2, dz),
                    id,
                    Vec3::new(0.3, 1.55, 0.3),
                    None,
                );
            }
            let low = Vec3::new(x + offset, y + 0.4, 370. + side * (half + reach * 0.65));
            let high = Vec3::new(x + offset, deck_top(), 370. + side * (half - 0.6));
            let v = low - high;
            place(
                &cube,
                0xa69783,
                (low + high) / 2.,
                Quat::from_rotation_x(-v.y.atan2(v.z)),
                Vec3::new(2., 0.19, v.length()),
                None,
            );
        }
        // Lamp posts: a weathered timber post, a dark head and its pane.
        for lamp in pier_lamps(x) {
            let top = lamp.y + 0.1;
            let base = deck_top();
            place(
                &cube,
                0x5e5a52,
                Vec3::new(lamp.x, (base + top) / 2., lamp.z),
                id,
                Vec3::new(0.22, top - base, 0.22),
                None,
            );
            place(
                &cube,
                0x2b2f35,
                lamp + Vec3::Y * 0.55,
                id,
                Vec3::new(0.75, 0.3, 0.75),
                None,
            );
            place(
                &cube,
                crate::style::LAMP,
                lamp + Vec3::Y * 0.3,
                id,
                Vec3::new(0.45, 0.22, 0.45),
                None,
            );
        }
    }
    if let Some(port) = feed.fleet.piers.crosswind {
        let room = &d.rooms[port.room];
        let apron = world(d.anchor(port.room));
        let end = port.shore.z + sim_core::geography::ground::CROSSWIND_DECK as f32;
        make(
            &cube,
            0x747b77,
            apron - Vec3::Y * 0.09,
            id,
            Vec3::new(room.width as f32, 0.2, room.depth as f32),
            None,
        );
        let start = apron.z + room.depth as f32 / 2.;
        make(
            &cube,
            WOOD,
            Vec3::new(apron.x, deck_top() - 0.22, (end + start) / 2.),
            id,
            Vec3::new(crate::boat::crosswind::DECK_HALF * 2., 0.44, end - start),
            None,
        );
        for i in 0..=((end - start) / 9.) as usize {
            let z = end - 2. - i as f32 * 9.;
            for x in [apron.x - 2.4, apron.x + 2.4] {
                let bottom =
                    crate::terrain::surface(&feed.ground, x as f64, z as f64) as f32 - 0.35;
                let top = deck_top() - 0.12;
                make(
                    &cube,
                    SLATE,
                    Vec3::new(x, (bottom + top) / 2., z),
                    id,
                    Vec3::new(0.65, top - bottom, 0.65),
                    None,
                );
            }
        }
    }

    // Exterior kit on every closed building: gable fills, ridge cap, corner
    // boards, a door canopy with steps, a wood stack. Cosmetic, drawn
    // from room size and the door the layout already has; roof pieces hide with
    // the roof, the rest with the walls, so the cutaway keeps working.
    let gable = meshes.add(prism());
    let arch = meshes.add(arch());
    let barrel = meshes.add(Cylinder::new(0.5, 1.));
    let wedge = meshes.add(crate::plot::wedge());
    // Ground a yard may not take: every room on the ground, every street,
    // and whatever a neighbour's yard already holds.
    let grounds: Vec<(usize, Footprint)> = d
        .rooms
        .iter()
        .enumerate()
        .filter(|(j, r)| r.z == 0. && (d.yaw(*j) as f32).is_finite())
        .map(|(j, r)| {
            (
                j,
                Footprint {
                    centre: center(r),
                    yaw: d.yaw(j) as f32,
                    half: Vec2::new(r.width as f32 / 2., r.depth as f32 / 2.),
                },
            )
        })
        .collect();
    let lanes: Vec<(Vec2, Vec2, f32)> = d
        .streets()
        .iter()
        .map(|s| {
            (
                Vec2::new(s.a[0] as f32, s.a[1] as f32),
                Vec2::new(s.b[0] as f32, s.b[1] as f32),
                if s.road { 4.6 } else { 1.8 },
            )
        })
        .collect();
    let mut taken: Vec<(Vec2, f32)> = vec![];
    for (j, r) in d.rooms.iter().enumerate() {
        if r.building == "outside"
            || r.outdoor
            || (r.z == 0. && d.rooms[r.parent].building == r.building)
        {
            continue;
        }
        let base = center(r);
        let q = facing(d, j);
        let (w, l) = (r.width as f32, r.depth as f32);
        let h = interior::wall_height(d, j);
        let duplex = d.rooms.iter().any(|o| o.parent == j && o.z > r.z);
        let role = Role::of(d, j);
        let (paint, roof) = role.finishes(j, &r.town, &r.building);
        let (walling, wear) = role.cladding(&r.town, &r.building);
        let roofing = roof;
        let trim = TRIM;
        let mut put =
            |mesh: &Handle<Mesh>, c, p: Vec3, rot: Quat, size: Vec3, roof: bool, wall: bool| {
                finish.set(if c == roofing {
                    let roofing = if c == crate::exterior::TAR {
                        crate::cladding::Finish::Felt
                    } else {
                        crate::cladding::Finish::Sheet
                    };
                    Some((roofing, wear))
                } else if c == paint {
                    Some((walling, wear))
                } else {
                    None
                });
                make(
                    mesh,
                    c,
                    base + q * p,
                    q * rot,
                    size,
                    Some(Part {
                        room: j,
                        roof,
                        wall,
                    }),
                );
                finish.set(None);
            };
        if matches!(r.key.as_str(), "kitt-wash-house" | "kitt-hall") {
            // The wash-house tank sits under its roof feed. The hall has a
            // smaller, stand-alone cistern for the spring reserve.
            let wash = r.key == "kitt-wash-house";
            let x = w / 2. - 2.1;
            let z = l / 2. + 2.3;
            let body = if wash { 0x366c78 } else { 0x677e72 };
            for (mesh, color, y, size) in [
                (&cube, 0x77766e, 0.25, Vec3::new(4.5, 0.5, 4.5)),
                (&barrel, body, 2.15, Vec3::new(3.8, 3.3, 3.8)),
                (&barrel, 0xbdc7bb, 1.3, Vec3::new(3.9, 0.18, 3.9)),
                (&barrel, 0xbdc7bb, 3.1, Vec3::new(3.9, 0.18, 3.9)),
                (&barrel, body, 3.85, Vec3::new(4.1, 0.28, 4.1)),
            ] {
                put(mesh, color, Vec3::new(x, y, z), id, size, false, false);
            }
            if wash {
                let pipe = (h - 3.9).max(0.2);
                put(
                    &cube,
                    TRIM,
                    Vec3::new(x, 3.9 + pipe / 2., z),
                    id,
                    Vec3::new(0.24, pipe, 0.24),
                    false,
                    false,
                );
                put(
                    &cube,
                    TRIM,
                    Vec3::new(x, 3.9 + pipe, l / 2. + 1.15),
                    id,
                    Vec3::new(0.24, 0.24, 2.5),
                    false,
                    false,
                );
            }
        }
        for sx in [-1., 1.] {
            for sz in [-1., 1.] {
                put(
                    &cube,
                    trim,
                    Vec3::new(sx * (w / 2. + 0.05), h / 2., sz * (l / 2. + 0.05)),
                    id,
                    Vec3::new(0.42, h + 0.1, 0.42),
                    false,
                    true,
                );
            }
        }
        if !duplex {
            let rear = if r.key == "light-cottage" {
                d.home_annexes(j)
                    .into_iter()
                    .map(|room| d.rooms[room].depth as f32)
                    .fold(0., f32::max)
            } else {
                0.
            };
            let l = l + rear;
            // A long ridge, with both slopes meeting the walls at the same height.
            let angle = role.pitch(r);
            let ridge = h + l / 2. * angle.tan();
            let run = l / 2. + 0.48;
            let slope = run / angle.cos();
            let mut cover = |mesh, c, pos, rot, size| {
                put(mesh, c, pos - Vec3::Z * (rear / 2.), rot, size, true, false)
            };
            // Workshops, and the homes made of them, keep the wartime hut's
            // vaulted sheet roof.
            let vault = role.form(r) == crate::exterior::Form::Hut;
            for side in [-1., 1.] {
                cover(
                    if vault { &arch } else { &gable },
                    paint,
                    Vec3::new(side * w / 2., h, 0.),
                    Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                    Vec3::new(l, ridge - h, 0.4),
                );
                if role == Role::Home {
                    let window_center = (ridge - h - 0.7 * angle.tan() - 0.8).min(1.55);
                    let frame = Vec3::new(side * (w / 2. + 0.22), h + window_center, 0.);
                    cover(&cube, trim, frame, id, Vec3::new(0.12, 1.55, 1.4));
                    cover(
                        &cube,
                        0x394e57,
                        frame + Vec3::X * side * 0.08,
                        id,
                        Vec3::new(0.08, 1.13, 0.98),
                    );
                }
                if vault {
                    let rise = ridge + 0.13 - h;
                    let point = |t: f32| Vec3::new(0., h + rise * t.sin(), side * run * t.cos());
                    let lie = |along: Vec3| {
                        let along = if along.z < 0. { -along } else { along };
                        Quat::from_rotation_x((-along.y).atan2(along.z))
                    };
                    const BAYS: usize = 6;
                    for k in 0..BAYS {
                        let quarter = std::f32::consts::FRAC_PI_2 / BAYS as f32;
                        let (a, b) = (point(k as f32 * quarter), point((k + 1) as f32 * quarter));
                        let (mid, tilt, span) = ((a + b) / 2., lie(b - a), (b - a).length() + 0.08);
                        cover(&cube, roof, mid, tilt, Vec3::new(w + 0.88, 0.22, span));
                        for end in [-1., 1.] {
                            cover(
                                &cube,
                                trim,
                                mid + Vec3::X * end * (w / 2. + 0.45),
                                tilt,
                                Vec3::new(0.16, 0.3, span),
                            );
                        }
                    }
                    // A framed bank high on the sunnier flank.
                    let cols = ((w * 0.65) / 1.25).min(12.) as i32;
                    if side == (q * Vec3::Z).z.signum() && cols >= 3 {
                        let t = 0.62 * std::f32::consts::FRAC_PI_2;
                        let tilt = lie(Vec3::new(0., rise * t.cos(), -side * run * t.sin()));
                        let (width, height) = (cols as f32 * 1.25, if run > 7. { 3.4 } else { 1.7 });
                        let at = point(t) + tilt * Vec3::Y * 0.34;
                        cover(&cube, 0x8fa4a6, at, tilt, Vec3::new(width + 0.14, 0.13, height + 0.14));
                        for col in 0..cols {
                            let x = (col as f32 + 0.5) * 1.25 - width * 0.5;
                            let glass = [0x233e59, 0x264563, 0x294861][col as usize % 3];
                            cover(&cube, glass, at + tilt * Vec3::new(x, 0.085, 0.),
                                tilt, Vec3::new(1.20, 0.06, height));
                        }
                    }
                    continue;
                }
                let tilt = Quat::from_rotation_x(side * angle);
                let mid = Vec3::Y * (ridge + 0.13) + tilt * Vec3::Z * (side * slope / 2.);
                cover(&cube, roof, mid, tilt, Vec3::new(w + 0.88, 0.32, slope));
                for end in [-1., 1.] {
                    cover(
                        &cube,
                        trim,
                        mid + Vec3::X * end * (w / 2. + 0.45),
                        tilt,
                        Vec3::new(0.16, 0.4, slope),
                    );
                }
                // A bank on the sunnier slope, set clear of the ridge, flues
                // and (on workshops) the central strip of roof lights.
                let south = (q * Vec3::Z).z;
                if side == south.signum() && role != Role::Other {
                    let workshop = role == Role::Workshop;
                    let depth = if workshop { slope * 0.5 - 2.8 } else { slope - 2. };
                    let rows = (depth / 1.7).min(3.) as i32;
                    let cols = ((w * 0.65) / 1.25).min(12.) as i32;
                    if cols >= 3 && rows > 0 {
                        let width = cols as f32 * 1.25;
                        let height = rows as f32 * 1.7;
                        let down = if workshop { slope * 0.5 - 0.8 - height * 0.5 } else { 0. };
                        let at = mid + tilt * Vec3::new(0., 0.23, side * down);
                        cover(&cube, 0x8fa4a6, at, tilt, Vec3::new(width + 0.14, 0.13, height + 0.14));
                        for col in 0..cols {
                            let x = (col as f32 + 0.5) * 1.25 - width * 0.5;
                            let glass = [0x233e59, 0x264563, 0x294861][col as usize % 3];
                            cover(&cube, glass, at + tilt * Vec3::new(x, 0.085, 0.),
                                tilt, Vec3::new(1.20, 0.06, height));
                        }
                        for row in 1..rows {
                            let z = row as f32 * 1.7 - height * 0.5;
                            cover(&cube, 0x829da8, at + tilt * Vec3::new(0., 0.12, z),
                                tilt, Vec3::new(width, 0.025, 0.055));
                        }
                    }
                }
                // Banks of roof lights over the work floor read even from the back.
                if role == Role::Workshop {
                    for x in [-0.21 * w, 0.21 * w] {
                        let at = mid + Vec3::X * x;
                        cover(
                            &cube,
                            0x34454b,
                            at + tilt * Vec3::Y * 0.21,
                            tilt,
                            Vec3::new(8.6, 0.24, 3.5),
                        );
                        for pane in -2..=2 {
                            cover(
                                &cube,
                                0x9cbec0,
                                at + tilt * Vec3::new(pane as f32 * 1.6, 0.34, 0.),
                                tilt,
                                Vec3::new(1.43, 0.08, 2.95),
                            );
                        }
                    }
                }
            }
            if !vault {
                cover(
                    &cube,
                    0x30393e,
                    Vec3::Y * (ridge + 0.28),
                    id,
                    Vec3::new(w + 1.12, 0.25, 0.56),
                );
            }
        }
        let offset = r.door_x as f32;
        if let Some((width, depth)) = crate::exterior::door_canopy(d, j) {
            // Keep the covered threshold legible when the observer removes
            // the shop wall. The entrance remains part of the street.
            let cut_with_wall = r.key != crate::room_cutaway::COVERED_SHOP;
            let z = l / 2.;
            let planned = role.plotted(r) && interior::home_door(d, j);
            let stripes = match role {
                _ if planned => 0,
                Role::Shop => 13,
                _ => 1,
            };
            let stripe = width / stripes.max(1) as f32;
            let tilt = Quat::from_rotation_x(0.17);
            for i in 0..stripes {
                let c = match role {
                    Role::Shop if i % 2 == 0 && r.key == "bay-bakery" => 0x9c4a35,
                    Role::Shop if i % 2 == 0 => 0x28716d,
                    Role::Shop => trim,
                    Role::Workshop => 0xc78c38,
                    _ => roof,
                };
                let x = offset - width / 2. + (i as f32 + 0.5) * stripe;
                put(
                    &cube,
                    c,
                    Vec3::new(x, 3.48 - depth * 0.085, z + depth / 2.),
                    tilt,
                    Vec3::new(stripe, 0.18, depth + 0.1),
                    false,
                    cut_with_wall,
                );
                put(
                    &cube,
                    c,
                    Vec3::new(x, 3.38 - depth * 0.17, z + depth),
                    id,
                    Vec3::new(stripe, 0.32, 0.12),
                    false,
                    cut_with_wall,
                );
            }
            for side in [-1., 1.] {
                if planned {
                    break;
                }
                let height = 3.48 - depth * 0.17;
                put(
                    &cube,
                    trim,
                    Vec3::new(
                        offset + side * (width / 2. - 0.25),
                        height / 2.,
                        z + depth - 0.2,
                    ),
                    id,
                    Vec3::new(0.26, height, 0.26),
                    false,
                    cut_with_wall,
                );
            }
            if !interior::home_door(d, j) {
                put(
                    &cube,
                    trim,
                    Vec3::new(offset, 3.09, z + 0.12),
                    id,
                    Vec3::new(3.4, 0.3, 0.42),
                    false,
                    cut_with_wall,
                );
                if r.key == "kitt-weather-hut" {
                    // Bridge the gap left where the road is clipped at the footprint.
                    put(
                        &cube,
                        0xb0a38c,
                        Vec3::new(offset, 0.07, z + 0.95),
                        id,
                        Vec3::new(4.2, 0.7, 1.9),
                        false,
                        cut_with_wall,
                    );
                } else {
                    for (i, c) in [0x967956, 0x78634f, 0x655542].into_iter().enumerate() {
                        let step = i as f32;
                        put(
                            &cube,
                            c,
                            Vec3::new(offset, 0.14 - step * 0.05, z + 0.68 + step * 0.56),
                            id,
                            Vec3::new(3.5 + step * 0.22, 0.28 - step * 0.1, 0.56),
                            false,
                            cut_with_wall,
                        );
                    }
                }
            }
            // Public buildings hang a signboard with a pictogram by function
            // (no text rendering in this build): cross for care, cup for food,
            // striped awning for shops, gear block for work, flag for offices.
            let name = r.name.to_lowercase();
            let public = !r.private && !d.people.iter().any(|p| p.home == j);
            if public {
                let kind = match role {
                    Role::Workshop => Some(("workshop", 0x4a5560)),
                    Role::Shop if name != "cafe" => Some(("shop", 0x2f6f73)),
                    _ => [
                        ("clinic", 0xf2efe6),
                        ("cafe", 0xd9a441),
                        ("office", 0x8a3b32),
                    ]
                    .iter()
                    .find(|(k, _)| name.contains(k))
                    .copied(),
                };
                if let Some((k, board)) = kind {
                    let (sy, sz) = (2.25, z + 0.29);
                    let offset = w / 2. - 2.2;
                    put(
                        &cube,
                        board,
                        Vec3::new(offset, sy, sz),
                        id,
                        Vec3::new(3.2, 2.0, 0.14),
                        false,
                        true,
                    );
                    put(
                        &cube,
                        0x2b2f35,
                        Vec3::new(offset, sy + 1.08, sz + 0.05),
                        id,
                        Vec3::new(3.5, 0.14, 0.22),
                        false,
                        true,
                    );
                    const K: f32 = 1.8;
                    let glyph = Vec3::new(offset, sy, sz + 0.1);
                    match k {
                        "clinic" => {
                            put(
                                &cube,
                                0xb3302a,
                                glyph,
                                id,
                                Vec3::new((0.8) * K, (0.22) * K, 0.06),
                                false,
                                true,
                            );
                            put(
                                &cube,
                                0xb3302a,
                                glyph,
                                id,
                                Vec3::new((0.22) * K, (0.8) * K, 0.06),
                                false,
                                true,
                            );
                        }
                        "cafe" => {
                            put(
                                &barrel,
                                0xf2efe6,
                                glyph,
                                Quat::from_rotation_x(1.5708),
                                Vec3::new(0.5, 0.06, 0.5),
                                false,
                                true,
                            );
                            put(
                                &cube,
                                0xf2efe6,
                                glyph + Vec3::new(0.34, 0., 0.),
                                id,
                                Vec3::new((0.14) * K, (0.3) * K, 0.06),
                                false,
                                true,
                            );
                        }
                        "workshop" => {
                            put(
                                &barrel,
                                0xd9cfb5,
                                glyph,
                                Quat::from_rotation_x(1.5708),
                                Vec3::new(0.6, 0.06, 0.6),
                                false,
                                true,
                            );
                            put(
                                &cube,
                                0xd9cfb5,
                                glyph,
                                id,
                                Vec3::new((0.9) * K, (0.16) * K, 0.06),
                                false,
                                true,
                            );
                        }
                        "office" => {
                            put(
                                &cube,
                                0xf2efe6,
                                glyph + Vec3::new(-0.3, 0., 0.),
                                id,
                                Vec3::new((0.08) * K, (0.8) * K, 0.06),
                                false,
                                true,
                            );
                            put(
                                &cube,
                                0xf2efe6,
                                glyph + Vec3::new(0.05, 0.2, 0.),
                                id,
                                Vec3::new((0.7) * K, (0.4) * K, 0.06),
                                false,
                                true,
                            );
                        }
                        _ => {
                            for i in 0..5 {
                                let c = if i % 2 == 0 { 0xf2efe6 } else { 0xd9a441 };
                                put(
                                    &cube,
                                    c,
                                    glyph + Vec3::new(-0.64 + i as f32 * 0.32, 0., 0.),
                                    id,
                                    Vec3::new((0.3) * K, (0.6) * K, 0.06),
                                    false,
                                    true,
                                );
                            }
                        }
                    }
                }
            }
            // A home gets a small, believable wood stack. The old solid
            // rectangle looked like an outdoor chest from above; separate
            // rounds catch side light and read as actual firewood in free cam.
            // Keep it out of shops and workshops, which do not all need a
            // private household pile and rain barrel by their public door.
            if role == Role::Home {
                let key_seed = r.key.bytes().fold(0_u32, |hash, byte| {
                    hash.wrapping_mul(31).wrapping_add(u32::from(byte))
                });
                let side = if key_seed % 2 == 0 { 1. } else { -1. };
                let logs_along_wall = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
                for layer in 0..3 {
                    for log in 0..2 {
                        let tint = if (key_seed as usize + layer + log) % 3 == 0 {
                            0x997451
                        } else {
                            0x79583e
                        };
                        put(
                            &barrel,
                            tint,
                            Vec3::new(
                                offset + side * 4.25,
                                0.15 + layer as f32 * 0.17,
                                z + 0.52 + log as f32 * 0.18,
                            ),
                            logs_along_wall,
                            Vec3::new(0.18, 0.92, 0.18),
                            false,
                            true,
                        );
                    }
                }
                // Rain collection is common but not identical on every plot.
                // Stable by house key, so camera moves and reloads do not
                // reshuffle the little details.
                if key_seed % 3 != 0 {
                    put(
                        &barrel,
                        0x4d6b74,
                        Vec3::new(offset - side * 3.9, 0.55, z + 0.7),
                        id,
                        Vec3::new(0.9, 1.1, 0.9),
                        false,
                        true,
                    );
                }
            }
        }
        // What the household has made of the place: see `plot`.
        if role.plotted(r) {
            let planned = crate::exterior::door_canopy(d, j).is_some() && interior::home_door(d, j);
            let hut = role.form(r) == crate::exterior::Form::Hut;
            let lot = crate::plot::Lot {
                key: &r.key,
                w,
                l,
                h,
                door_x: r.door_x as f32,
                paint,
                roofing,
                walling,
                wear,
                pitch: role.pitch(r),
                sunny: (q * Vec3::Z).z.signum(),
                pitched: !duplex && !hut,
                entry: !planned,
            };
            let ground = &feed.ground;
            let mut claim = |at: Vec2, radius: f32, keep: bool| {
                let p = base + q * Vec3::new(at.x, 0., at.y);
                let flat = p.xz();
                let y = crate::terrain::surface(ground, f64::from(p.x), f64::from(p.z)) as f32;
                let free = (y - base.y).abs() < 0.8
                    && !grounds.iter().any(|(k, f)| {
                        d.rooms[*k].building != r.building
                            && footprint_clearance(p, f) < radius + 0.8
                    })
                    && !lanes.iter().any(|&(a, b, half)| {
                        let v = b - a;
                        let t = ((flat - a).dot(v) / v.length_squared().max(0.001)).clamp(0., 1.);
                        flat.distance(a + v * t) < half + radius
                    })
                    && !taken
                        .iter()
                        .any(|&(other, size)| other.distance(flat) < size + radius);
                if free && keep {
                    taken.push((flat, radius));
                }
                free
            };
            for piece in crate::plot::home(&lot, &mut claim) {
                use crate::plot::Shape;
                let mut p = base + q * piece.at;
                if piece.ground {
                    p.y = crate::terrain::surface(ground, f64::from(p.x), f64::from(p.z)) as f32
                        + piece.at.y;
                }
                finish.set(piece.finish);
                make(
                    match piece.shape {
                        Shape::Box => &cube,
                        Shape::Drum => &barrel,
                        Shape::Prism => &gable,
                        Shape::Wedge => &wedge,
                        Shape::Ball => &rock,
                    },
                    piece.color,
                    p,
                    q * piece.turn,
                    piece.size,
                    (!piece.ground).then_some(Part {
                        room: j,
                        roof: piece.roof,
                        wall: piece.wall,
                    }),
                );
                finish.set(None);
            }
        }
    }
    for (j, r) in d.rooms.iter().enumerate() {
        let base = center(r);
        let q = facing(d, j);
        if r.building == "outside" || interior::open_station(d, j) {
            continue;
        }
        let w = r.width as f32;
        let l = r.depth as f32;
        let mut block = |c, x, y, z, a, b, f, rot, roof, wall| {
            make(
                &cube,
                c,
                base + q * Vec3::new(x, y, z),
                q * Quat::from_rotation_z(rot),
                Vec3::new(a, b, f),
                Some(Part {
                    room: j,
                    roof,
                    wall,
                }),
            )
        };
        let h = interior::wall_height(d, j);
        let fitted_lookout = r.key == "reach-lookout";
        if r.z == 0. && !fitted_lookout {
            block(
                0x596069,
                0.,
                -0.28,
                0.,
                w + 1.,
                0.7,
                l + 1.,
                0.,
                false,
                false,
            )
        }
        if r.outdoor {
            if !fitted_lookout {
                block(0xcfa978, 0., 0.11, 0., w, 0.15, l, 0., false, false);
            }
            for sign in [-1., 1.] {
                for t in [-1., 1.] {
                    block(
                        SLATE,
                        sign * (w / 2. - 0.5),
                        h / 2.,
                        t * (l / 2. - 0.5),
                        0.7,
                        h,
                        0.7,
                        0.,
                        false,
                        false,
                    )
                }
            }
        } else if !interior::home_door(d, j) {
            // The cutaway wall faces, floor and contents are batched in interior::build.
            let gap = interior::door_width(d, j);
            let offset = r.door_x as f32;
            for sign in [-1., 1.] {
                if gap > 0. {
                    block(
                        TRIM,
                        offset + sign * gap / 2.,
                        h / 2.,
                        l / 2.,
                        0.3,
                        h,
                        0.55,
                        0.,
                        false,
                        true,
                    );
                }
            }
            if r.key == "kitt-boatshed" {
                for side in [-1., 1.] {
                    block(
                        WOOD,
                        offset + side * (gap / 2. + 1.45),
                        1.65,
                        l / 2. + 0.28,
                        2.9,
                        3.3,
                        0.18,
                        0.,
                        false,
                        true,
                    );
                }
                block(
                    TRIM,
                    offset,
                    3.42,
                    l / 2. + 0.42,
                    12.,
                    0.14,
                    0.16,
                    0.,
                    false,
                    true,
                );
            } else if gap > 0. {
                block(
                    WOOD,
                    offset - gap / 2. + 0.12,
                    1.45,
                    l / 2. - 1.3,
                    0.15,
                    2.8,
                    2.7,
                    0.,
                    false,
                    true,
                );
            }
        }
    }
    drop(make);
    if let Some(port) = feed.fleet.piers.crosswind {
        crate::boat::crosswind::build(&mut commands, &server, &feed, port);
    }
    for (j, loft) in d.rooms.iter().enumerate() {
        if !matches!(loft.portal, sim_core::Portal::Stairs) {
            continue;
        }
        let points = d.leg(j, loft.parent).points();
        // Match the walked leg and the loft opening, including the top landing.
        let top = world(points[1]);
        let foot = world(points[2]);
        let run = (foot - top).xz();
        commands.spawn((
            SceneRoot(server.load("models/tango/home/home_loft_stair.glb#Scene0")),
            Transform::from_translation(Vec3::new(
                (foot.x + top.x) / 2.,
                foot.y + interior::FLOOR,
                (foot.z + top.z) / 2.,
            ))
            .with_rotation(Quat::from_rotation_y(run.x.atan2(run.y)))
            .with_scale(Vec3::new(1., (top.y - foot.y) / 4., run.length() / 3.6)),
            Part {
                room: loft.parent,
                roof: false,
                wall: false,
            },
        ));
    }
    let outerwear = mat(0xca7135);
    for j in 0..d.rooms.len() {
        if !crate::interior::home_door(d, j) || interior::light_cottage_annex(&d.rooms[j].key) {
            continue;
        }
        let room = &d.rooms[j];
        let rail = crate::furniture::home_fixtures(
            Vec2::new(room.width as f32, room.depth as f32),
            room.door_x as f32,
        )[2]
        .pose;
        let local = rail.transform_point(Vec3::new(0.98, 1.28, 0.02));
        let q = facing(d, j);
        let coat = commands
            .spawn((
                RainGear(sim_core::Place::Room(j), "windbreak-poncho"),
                Mesh3d(cube.clone()),
                MeshMaterial3d(outerwear.clone()),
                Transform::from_translation(
                    center(room) + q * (local + Vec3::Y * crate::interior::FLOOR),
                )
                .with_rotation(q * rail.rotation)
                .with_scale(Vec3::new(0.58, 0.88, 0.16)),
                Visibility::Hidden,
            ))
            .id();
        commands
            .spawn((
                Part {
                    room: j,
                    roof: false,
                    wall: false,
                },
                Transform::default(),
                Visibility::Inherited,
            ))
            .add_child(coat);
    }
    // The outfitter's coat rail: one hanging coat per label and size, each
    // shown only while that piece is still on the rail, so a sale leaves a
    // gap a viewer can see and the inspector can explain.
    if let Some(market) = d.rooms.iter().position(|r| r.key == sim_core::OUTFITTER)
        && let Some(rail) = d
            .containers
            .iter()
            .position(|c| c.room == Some(market) && c.key.ends_with("-pantry"))
    {
        let room = &d.rooms[market];
        let q = facing(d, market);
        let back = -(room.depth as f32) / 2. + 1.2;
        let span = sim_core::RAIL_OUTERWEAR.len() as f32 * 0.75;
        let at = |x: f32, y: f32| center(room) + q * Vec3::new(x, crate::interior::FLOOR + y, back);
        let bar = commands
            .spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(mat(0x5b4a3a)),
                Transform::from_translation(at(0., 1.75))
                    .with_rotation(q)
                    .with_scale(Vec3::new(span + 0.4, 0.06, 0.06)),
            ))
            .id();
        let mut parts = vec![bar];
        for (n, key) in sim_core::RAIL_OUTERWEAR.iter().enumerate() {
            let Some(&(_, cloth, ..)) = WORN_CUTS.iter().find(|cut| cut.0 == *key) else {
                continue;
            };
            let x = -span / 2. + 0.375 + n as f32 * 0.75;
            parts.push(
                commands
                    .spawn((
                        RainGear(sim_core::Place::Stored(rail), *key),
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(mat(cloth)),
                        Transform::from_translation(at(x, 1.25))
                            .with_rotation(q)
                            .with_scale(Vec3::new(0.55, 0.9, 0.16)),
                        Visibility::Hidden,
                    ))
                    .id(),
            );
        }
        commands
            .spawn((
                Part {
                    room: market,
                    roof: false,
                    wall: false,
                },
                Transform::default(),
                Visibility::Inherited,
            ))
            .add_children(&parts);
    }
    commands.insert_resource(ResidentMeshes {
        cube,
        rock,
        cone,
        oval: meshes.add(Sphere::new(0.5).mesh().ico(0).unwrap()),
        point: meshes.add(Cone::new(0.5, 1.).mesh().resolution(8)),
        body: meshes.add(Capsule3d::new(0.29, 0.53)),
        visor: meshes.add(sunbeam_visor()),
        marker: meshes.add(Annulus::new(0.49, 0.62)),
        canopy: meshes.add(umbrella_canopy()),
    });
    commands.insert_resource(crate::cast::Scales::default());
}

#[derive(Resource, Clone)]
pub struct ResidentMeshes {
    pub(crate) cube: Handle<Mesh>,
    rock: Handle<Mesh>,
    cone: Handle<Mesh>,
    oval: Handle<Mesh>,
    point: Handle<Mesh>,
    body: Handle<Mesh>,
    visor: Handle<Mesh>,
    marker: Handle<Mesh>,
    canopy: Handle<Mesh>,
}

/// The roster only appends slots during play. A birth uses the same figure
/// setup as residents who were already present when Preview opened.
pub fn spawn_residents(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    meshes: Res<ResidentMeshes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut palette: Local<HashMap<u32, Handle<StandardMaterial>>>,
    mut cast_scales: ResMut<crate::cast::Scales>,
) {
    let d = &feed.data;
    let first = cast_scales.0.len();
    if first == d.people.len() {
        return;
    }
    cast_scales.0.resize(d.people.len(), None);
    cast_scales.1.resize(d.people.len(), 0.7);
    let ResidentMeshes {
        cube,
        rock,
        cone,
        oval,
        point,
        body,
        visor,
        marker,
        canopy,
    } = (*meshes).clone();
    let mut mat = |c| {
        palette
            .entry(c)
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: color(c),
                    perceptual_roughness: 0.87,
                    ..default()
                })
            })
            .clone()
    };
    let use_cast = crate::cast::enabled();
    let patch = mat(0xe6bd80);
    let soil = mat(0x6d5842);
    let worn_cuts: Vec<_> = WORN_CUTS
        .iter()
        .map(|&(key, cloth, trim, widen, drop, hang)| {
            (key, mat(cloth), mat(trim), widen, drop, hang)
        })
        .collect();
    let canopy_cloth = mat(0x267e83);
    let shaft = mat(0x293239);
    for p in d.people[first..].iter().filter(|p| p.is_active()) {
        let coat = mat(crate::style::COATS[p.id % crate::style::COATS.len()]);
        // A modelled design, where this resident has one and its file is
        // there; otherwise the block figures below.
        let kind = crate::figure::resident_kind(d, p);
        if let Some((design, scale)) = crate::cast::design_for(p, kind)
            .filter(|(design, _)| use_cast && crate::cast::on_disk(design.key))
        {
            let tones = crate::figure::model(kind);
            let (body, mut pale) = crate::cast::fur(design.key, p.body_tone_source())
                .unwrap_or((tones.body_tone(p.body_tone_source()), tones.pale));
            if crate::cast::is_human(design.key) {
                pale = crate::cast::hair(p.body_tone_source());
            }
            let coat_hue = crate::style::COATS[p.id % crate::style::COATS.len()];
            let cloth = crate::cast::cloth(p.id, coat_hue);
            let dress = crate::cast::Dress {
                body_line: p.body_tone_source(),
                trim: crate::cast::trim(design.key, p.id, coat_hue, cloth),
                coat: coat.clone(),
                cloth: mat(cloth),
                body: mat(body),
                pale: mat(pale),
                ink: mat(0x191619),
            };
            let (root, arm, left_arm, chest) = crate::cast::spawn(
                &mut commands,
                &server,
                &mut mat,
                &marker,
                p.id,
                design,
                scale,
                &dress,
                crate::cast::is_human(design.key)
                    && d.rooms
                        .get(p.job)
                        .is_some_and(|room| room.key == crate::workbenches::NEEDLE_COVE),
            );
            cast_scales.0[p.id] = Some(scale);
            cast_scales.1[p.id] = design
                .parts
                .iter()
                .find(|part| matches!(part.role, crate::cast::Role::Leg(_)))
                .map_or(0.7, |part| part.pivot[1]);
            // What the resident carries, placed against this design's back
            // and hip, and the tools in its right hand.
            let [sx, sy, sz] = design.shoulder();
            commands.entity(chest).with_children(|children| {
                for (key, cloth, trim, widen, drop, hang) in &worn_cuts {
                    children.spawn(parka(
                        p.id,
                        Vec3::new(0., sy - 0.24 - drop, sz),
                        sx * 2.9 * widen,
                        *hang,
                        &cube,
                        cloth,
                        trim,
                        &patch,
                        &soil,
                        *key,
                    ));
                }
            });

            let packs = [
                (0, 0x8a6a44, Vec3::new(0., sy - 0.2, sz - 0.33)),
                (1, 0xf2dec0, Vec3::new(-sx - 0.16, sy - 0.62, sz)),
                // A dish carried to someone, held in front of the chest.
                (2, 0xe8dcc0, Vec3::new(0., sy - 0.42, sz + 0.36)),
            ];
            for (slot, colour, at) in packs {
                let pack = commands
                    .spawn((
                        crate::activity::Pack(p.id, slot),
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(mat(colour)),
                        Transform::from_translation(at),
                        Visibility::Hidden,
                    ))
                    .id();
                commands.entity(if slot == 1 { root } else { chest }).add_child(pack);
            }
            // The raincoat's box (`parka`, width 3 x sx) stands 0.48 of its
            // width behind the shoulders.
            if let Some(bag) = crate::keepsakes::worn(
                &server,
                d,
                p.id,
                Vec3::new(0., sy, design.back()),
                sz - 1.44 * sx,
                scale,
            ) {
                let bag = commands.spawn(bag).id();
                commands.entity(chest).add_child(bag);
            }
            // The left fist, mirrored from the right hand's grip.
            let [_, hy, hz] = design.hand;
            if let Some(left) = left_arm
                && let Some(bag) = crate::keepsakes::hung(
                    &server,
                    d,
                    p.id,
                    Vec3::new(-0.03, hy + 0.056, hz),
                    scale,
                )
            {
                let bag = commands.spawn(bag).id();
                commands.entity(left).add_child(bag);
            }
            if let Some(left) = left_arm {
                commands.entity(left).with_child((
                    crate::household_goods::LeftHouseholdGrip(p.id),
                    Transform::from_xyz(0., hy, hz),
                    Visibility::Inherited,
                ));
            }
            let grip = commands
                .spawn((
                    crate::activity::Grip(p.id),
                    Transform::from_translation(design.hand.into()),
                    Visibility::Inherited,
                ))
                .id();
            commands.entity(arm).add_child(grip);
            commands.entity(grip).with_children(|hand| {
                hand.spawn(umbrella(
                    p.id,
                    umbrella_height(design),
                    &cube,
                    &shaft,
                    &canopy,
                    &canopy_cloth,
                ));
                hand.spawn(folded_umbrella(p.id, &server));
                hand.spawn(crate::activity::open_comic(&server, p.id));
            });
            for (tool, parts) in crate::activity::implements() {
                let held = commands
                    .spawn((
                        crate::activity::Tool(p.id, tool),
                        crate::activity::implement_transform(tool),
                        Visibility::Hidden,
                    ))
                    .id();
                for (colour, at, size) in parts {
                    let piece = commands
                        .spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(mat(colour)),
                            Transform::from_translation(at).with_scale(size),
                        ))
                        .id();
                    commands.entity(held).add_child(piece);
                }
                commands.entity(grip).add_child(held);
            }
            continue;
        }
        let raven = p
            .machine
            .as_ref()
            .is_some_and(|m| m.platform.contains("Sunbeam"));
        if raven {
            let mut unit = commands.spawn((
                Figure(p.id),
                Transform::from_scale(Vec3::splat(5.)),
                Visibility::default(),
            ));
            unit.with_children(|c| {
                let mut armor =
                    |mesh: &Handle<Mesh>, color, xyz: [f32; 3], size: [f32; 3], pitch, roll| {
                        c.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(mat(color)),
                            Transform::from_translation(Vec3::from_array(xyz))
                                .with_rotation(
                                    Quat::from_rotation_z(roll) * Quat::from_rotation_x(pitch),
                                )
                                .with_scale(Vec3::from_array(size)),
                        ));
                    };
                // Tanny's black face shield is the primary silhouette; color belongs
                // on the helmet rim, cape and solar panels rather than on the frame.
                let shell = 0x102426;
                let frame = 0x293a43;
                let mint = 0x9beac0;
                let jade = 0x279e80;
                let coral = 0xe0886c;
                let solar = 0x252254;
                let busbar = 0x807bc0;
                armor(&rock, shell, [0., 1.26, 0.], [0.49, 1.02, 0.46], -0.09, 0.);
                armor(
                    &rock,
                    frame,
                    [0., 1.55, 0.015],
                    [0.58, 0.61, 0.43],
                    0.12,
                    0.,
                );
                armor(&rock, shell, [0., 1.88, 0.10], [0.30, 0.67, 0.31], 0.32, 0.);
                armor(&rock, jade, [0., 2.20, 0.15], [0.59, 0.44, 0.61], 0.12, 0.);
                armor(&rock, mint, [0., 2.34, 0.20], [0.61, 0.20, 0.63], 0.08, 0.);
                armor(&rock, coral, [0., 2.39, 0.13], [0.51, 0.14, 0.49], 0.09, 0.);
                armor(&visor, shell, [0., 0., 0.], [1., 1., 1.], 0., 0.);
                armor(&rock, jade, [0., 1.96, 0.42], [0.40, 0.075, 0.34], 0.34, 0.);
                armor(
                    &rock,
                    shell,
                    [0., 1.01, -0.20],
                    [0.32, 0.22, 0.57],
                    -0.32,
                    0.,
                );
                for side in [-1., 1.] {
                    // A subdued display mark, recessed in the near-black visor.
                    armor(
                        &rock,
                        jade,
                        [side * 0.237, 2.18, 0.49],
                        [0.038, 0.10, 0.15],
                        0.14,
                        0.,
                    );
                    armor(
                        &rock,
                        coral,
                        [side * 0.252, 2.17, 0.51],
                        [0.023, 0.053, 0.090],
                        0.14,
                        0.,
                    );
                    // Thin head panels. Two rise up, while the rest trail behind.
                    for n in 0..3 {
                        let n = n as f32;
                        let x = side * (0.15 + n * 0.074);
                        let y = 2.49 - n * 0.065;
                        let z = -0.08 - n * 0.105;
                        let pitch: f32 = -0.40 - n * 0.34;
                        let roll = -side * (0.18 + n * 0.13);
                        let length = 0.61 - n * 0.020;
                        armor(&cube, jade, [x, y, z], [0.168, length, 0.063], pitch, roll);
                        armor(
                            &cube,
                            solar,
                            [x, y, z + 0.034],
                            [0.137, length - 0.056, 0.020],
                            pitch,
                            roll,
                        );
                        for offset in [-0.14, 0., 0.14] {
                            let band_x = x - offset * pitch.cos() * roll.sin();
                            let band_y = y + offset * pitch.cos() * roll.cos();
                            let band_z = z + 0.048 + offset * pitch.sin();
                            armor(
                                &cube,
                                busbar,
                                [band_x, band_y, band_z],
                                [0.132, 0.012, 0.012],
                                pitch,
                                roll,
                            );
                        }
                        armor(
                            &cube,
                            coral,
                            [x + side * 0.073, y, z],
                            [0.018, length - 0.028, 0.073],
                            pitch,
                            roll,
                        );
                    }
                    // Side vanes and the long mint-edged shoulder drape break up
                    // the stock humanoid torso and keep the face readable at a distance.
                    for n in 0..2 {
                        let n = n as f32;
                        let x = side * (0.27 + n * 0.055);
                        let y = 2.06 - n * 0.25;
                        let z = 0.003 - n * 0.04;
                        armor(
                            &cube,
                            mint,
                            [x, y, z],
                            [0.17, 0.34, 0.065],
                            0.23,
                            side * 0.41,
                        );
                        armor(
                            &cube,
                            solar,
                            [x, y, z + 0.039],
                            [0.137, 0.274, 0.020],
                            0.23,
                            side * 0.41,
                        );
                    }
                    armor(
                        &rock,
                        mint,
                        [side * 0.33, 1.47, 0.07],
                        [0.245, 0.481, 0.34],
                        -0.08,
                        side * 0.20,
                    );
                    armor(
                        &rock,
                        coral,
                        [side * 0.365, 1.52, 0.16],
                        [0.173, 0.315, 0.225],
                        -0.04,
                        side * 0.23,
                    );
                    armor(
                        &rock,
                        mint,
                        [side * 0.23, 1.02, 0.18],
                        [0.338, 1.035, 0.19],
                        0.05,
                        side * 0.20,
                    );
                    armor(
                        &rock,
                        shell,
                        [side * 0.25, 1.04, 0.207],
                        [0.276, 0.929, 0.17],
                        0.05,
                        side * 0.20,
                    );
                    armor(
                        &cube,
                        frame,
                        [side * 0.36, 1.04, -0.18],
                        [0.44, 0.08, 0.12],
                        0.,
                        -side * 0.28,
                    );
                    for n in 0..3 {
                        let n = n as f32;
                        let x = side * (0.51 + n * 0.078);
                        let y = 1.09 - n * 0.112;
                        let z = -0.18 - n * 0.031;
                        let roll = -side * (0.38 + n * 0.32);
                        armor(&cube, jade, [x, y, z], [0.24, 0.48, 0.056], -0.18, roll);
                        armor(
                            &cube,
                            solar,
                            [x, y, z + 0.033],
                            [0.203, 0.42, 0.020],
                            -0.18,
                            roll,
                        );
                        armor(
                            &cube,
                            busbar,
                            [x, y, z + 0.048],
                            [0.201, 0.012, 0.012],
                            -0.18,
                            roll,
                        );
                    }
                    armor(
                        &rock,
                        frame,
                        [side * 0.33, 1.40, -0.03],
                        [0.17, 0.28, 0.22],
                        0.,
                        0.,
                    );
                    armor(
                        &rock,
                        frame,
                        [side * 0.40, 1.16, 0.01],
                        [0.145, 0.49, 0.158],
                        -0.17,
                        side * 0.18,
                    );
                    armor(
                        &rock,
                        shell,
                        [side * 0.46, 0.88, 0.13],
                        [0.161, 0.41, 0.175],
                        -0.38,
                        0.,
                    );
                    for digit in 0..3 {
                        armor(
                            &cone,
                            shell,
                            [side * 0.46 + (digit as f32 - 1.) * 0.049, 0.68, 0.27],
                            [0.059, 0.20, 0.062],
                            2.73,
                            0.,
                        );
                    }
                    armor(
                        &rock,
                        shell,
                        [side * 0.15, 0.87, 0.04],
                        [0.238, 0.57, 0.31],
                        -0.23,
                        0.,
                    );
                    armor(
                        &rock,
                        frame,
                        [side * 0.17, 0.55, 0.06],
                        [0.223, 0.54, 0.27],
                        0.43,
                        0.,
                    );
                    armor(
                        &rock,
                        shell,
                        [side * 0.18, 0.23, -0.04],
                        [0.196, 0.41, 0.23],
                        -0.19,
                        0.,
                    );
                    armor(
                        &rock,
                        mint,
                        [side * 0.18, 0.19, 0.15],
                        [0.217, 0.20, 0.28],
                        -0.25,
                        0.,
                    );
                    armor(
                        &rock,
                        shell,
                        [side * 0.18, 0.082, 0.14],
                        [0.245, 0.16, 0.50],
                        0.,
                        0.,
                    );
                }
            });
            continue;
        }
        use crate::figure::{Feature, FigureKind, Part, Shape, Slot, model};
        let scale = if p.machine.is_some() {
            4.
        } else if kind == FigureKind::Human {
            1.
        } else {
            1.24
        };
        let dark = mat(SLATE);
        let organic = kind != FigureKind::Machine;
        let design = model(kind);
        let skin = mat(if organic {
            design.body_tone(p.body_tone_source())
        } else {
            [0xcaa273, 0x987054, 0x564846][p.id % 3]
        });
        let pale = mat(design.pale);
        let cloth = mat(crate::figure::CLOTH);
        let ink = mat(0x191619);
        let dress = |slot: Slot| match slot {
            Slot::Coat => coat.clone(),
            Slot::Cloth => cloth.clone(),
            Slot::Body => skin.clone(),
            Slot::Pale => pale.clone(),
            Slot::Ink => ink.clone(),
        };
        let render = |part: &Part| {
            let mesh = match part.mesh {
                Shape::Oval => &oval,
                Shape::Point => &point,
                Shape::Block => &cube,
                Shape::Dome => &rock,
            };
            let material = match part.slot {
                Slot::Coat => &coat,
                Slot::Cloth => &cloth,
                Slot::Body => &skin,
                Slot::Pale => &pale,
                Slot::Ink => &ink,
            };
            let [x, y, z] = part.rotation;
            (
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(part.at.into())
                    .with_rotation(Quat::from_euler(EulerRot::XYZ, x, y, z))
                    .with_scale(part.size.into()),
            )
        };
        commands
            .spawn((
                Figure(p.id),
                Transform::from_scale(Vec3::splat(scale)),
                Visibility::default(),
            ))
            .with_children(|c| {
                if organic {
                    let shoulder = design.parts.iter().find(|p| p.slot == Slot::Coat);
                    if let Some(torso) = shoulder {
                        for (key, cloth, trim, widen, drop, hang) in &worn_cuts {
                            c.spawn(parka(
                                p.id,
                                Vec3::from_array(torso.at) - Vec3::Y * *drop,
                                torso.size[0] * 1.35 * widen,
                                *hang,
                                &cube,
                                cloth,
                                trim,
                                &patch,
                                &soil,
                                *key,
                            ));
                        }
                    }
                }
                for part in design.parts.iter().filter(|p| p.feature != Feature::Paw) {
                    let mut entity = c.spawn(render(part));
                    if part.amp != [0.; 2] {
                        entity.insert(Sway {
                            id: p.id,
                            amp: part.amp,
                            home: part.at.into(),
                        });
                    }
                }
                c.spawn((
                    Base(p.id),
                    Mesh3d(marker.clone()),
                    MeshMaterial3d(coat.clone()),
                    activity_marker_transform(),
                    bevy::light::NotShadowCaster,
                ));
                if !organic {
                    c.spawn((
                        Mesh3d(if p.machine.is_some() {
                            cube.clone()
                        } else {
                            body.clone()
                        }),
                        MeshMaterial3d(coat.clone()),
                        Transform::from_xyz(0., 1.05, 0.).with_scale(if p.machine.is_some() {
                            Vec3::new(0.84, 0.84, 1.12)
                        } else {
                            Vec3::ONE
                        }),
                    ));
                    c.spawn((
                        Mesh3d(rock.clone()),
                        MeshMaterial3d(skin.clone()),
                        Transform::from_xyz(0., 1.71, 0.).with_scale(Vec3::splat(0.57)),
                    ));
                }
                // What the resident carries, from the kernel's own bag: a tool
                // roll across the back and a pail on the hip for a packed meal.
                c.spawn((
                    crate::activity::Pack(p.id, 0),
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(mat(0x8a6a44)),
                    Transform::from_xyz(0., 1.2, -0.34),
                    Visibility::Hidden,
                ));
                c.spawn((
                    crate::activity::Pack(p.id, 1),
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(mat(0xf2dec0)),
                    Transform::from_xyz(-0.42, 0.78, 0.),
                    Visibility::Hidden,
                ));
                c.spawn((
                    crate::activity::Pack(p.id, 2),
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(mat(0xe8dcc0)),
                    Transform::from_xyz(0., 1.0, 0.36),
                    Visibility::Hidden,
                ));
                // On the chest oval's back (depth 3/4 of its width) and,
                // in the rain, on the back of the raincoat's box, 0.48 of
                // its width (1.41 x the waist oval's) behind the body.
                let (back, coat_back) = if organic {
                    let waist = design
                        .parts
                        .iter()
                        .find(|p| p.slot == Slot::Coat)
                        .map_or(0.4, |torso| torso.size[0]);
                    (-design.shoulder * 0.75, -0.68 * waist)
                } else {
                    (-0.22, -0.32)
                };
                if let Some(bag) = crate::keepsakes::worn(
                    &server,
                    d,
                    p.id,
                    Vec3::new(0., 1.4, back),
                    coat_back,
                    scale,
                ) {
                    c.spawn(bag);
                }
                if !organic {
                    c.spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(dark.clone()),
                        Transform::from_xyz(0., 1.65, 0.27).with_scale(Vec3::new(0.22, 0.12, 0.21)),
                    ));
                }
                for f in [-1., 1.] {
                    if p.machine.is_some() {
                        c.spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(dark.clone()),
                            Transform::from_xyz(f * 0.51, 1.19, -0.21)
                                .with_rotation(Quat::from_rotation_x(-0.41))
                                .with_scale(Vec3::new(0.19, 0.42, 1.4)),
                        ));
                    }
                    if kind != FigureKind::Human && !organic {
                        c.spawn((
                            Mesh3d(cone.clone()),
                            MeshMaterial3d(skin.clone()),
                            Transform::from_xyz(0.19 * f, 2., 0.).with_scale(Vec3::splat(0.25)),
                        ));
                    }
                    c.spawn((
                        Limb(p.id, f),
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(if organic {
                            dress(design.legs)
                        } else {
                            dark.clone()
                        }),
                        Transform::from_xyz(
                            f * if organic {
                                design.shoulder * 0.47
                            } else {
                                0.16
                            },
                            0.36,
                            0.,
                        )
                        .with_scale(if organic {
                            Vec3::new(design.shoulder * 0.83, 0.7, 0.16)
                        } else {
                            Vec3::new(0.21, 0.7, 0.24)
                        }),
                    ))
                    .with_children(|leg| {
                        if organic {
                            // Big paw; the leg's own scale flattens it.
                            leg.spawn((
                                Mesh3d(oval.clone()),
                                MeshMaterial3d(skin.clone()),
                                Transform::from_xyz(0., -0.42, 0.3)
                                    .with_scale(Vec3::new(1.15, 0.19, 1.55)),
                            ));
                        }
                    });
                    // The arm hangs from the shoulder so it can swing, and the
                    // right hand holds whatever the resident is working with.
                    c.spawn((
                        crate::activity::Arm(p.id, f),
                        Transform::from_xyz(
                            f * if organic { design.shoulder } else { 0.35 },
                            1.335,
                            0.,
                        ),
                        Visibility::default(),
                    ))
                    .with_children(|arm| {
                        arm.spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(if organic {
                                dress(design.sleeve)
                            } else {
                                coat.clone()
                            }),
                            Transform::from_xyz(0., -0.295, 0.)
                                .with_scale(Vec3::new(0.17, 0.59, 0.19)),
                        ));
                        for part in design.parts.iter().filter(|p| p.feature == Feature::Paw) {
                            arm.spawn(render(part));
                        }
                        // A shopping bag hangs from the left paw (at -0.6), a
                        // little outboard so it clears the belly.
                        if f < 0.
                            && let Some(bag) = crate::keepsakes::hung(
                                &server,
                                d,
                                p.id,
                                Vec3::new(-0.05, -0.6, 0.02),
                                scale,
                            )
                        {
                            arm.spawn(bag);
                        }
                        if f < 0. {
                            arm.spawn((
                                crate::household_goods::LeftHouseholdGrip(p.id),
                                Transform::from_xyz(0., -0.62, 0.1),
                                Visibility::Inherited,
                            ));
                        }
                        if f > 0. {
                            arm.spawn((
                                crate::activity::Grip(p.id),
                                Transform::from_xyz(0., -0.62, 0.1),
                                Visibility::Inherited,
                            ))
                            .with_children(|grip| {
                                grip.spawn(umbrella(
                                    p.id,
                                    1.55,
                                    &cube,
                                    &shaft,
                                    &canopy,
                                    &canopy_cloth,
                                ));
                                grip.spawn(folded_umbrella(p.id, &server));
                                grip.spawn(crate::activity::open_comic(&server, p.id));
                                for (kind, parts) in crate::activity::implements() {
                                    grip.spawn((
                                        crate::activity::Tool(p.id, kind),
                                        crate::activity::implement_transform(kind),
                                        Visibility::Hidden,
                                    ))
                                    .with_children(|t| {
                                        for (colour, at, size) in parts {
                                            t.spawn((
                                                Mesh3d(cube.clone()),
                                                MeshMaterial3d(mat(colour)),
                                                Transform::from_translation(at).with_scale(size),
                                            ));
                                        }
                                    });
                                }
                            });
                        }
                    });
                }
            });
    }
}

#[derive(Component)]
pub struct Pavement(usize, bool);

/// A strip one metre wide and as long as the street, draped on the one ground:
/// local x spans -0.5..0.5 (scaled to the road's width), local z the street's
/// length, and local y follows the surface beneath so no slope or hollow
/// buries it. Over water it keeps the street's own deck height.
fn approach_scale(distance: f32, terminal: bool) -> f32 {
    if terminal {
        0.25 + 0.75 * (distance / 12.).min(1.)
    } else {
        1.
    }
}

fn strip(
    a: Vec3,
    b: Vec3,
    lift: f32,
    ground: &crate::terrain::Surface,
    terminal: [bool; 2],
    bed: Option<(&crate::terrain::HillsideGround, f32)>,
) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let len = (b - a).xz().length().max(0.01);
    let along = if bed.is_some() { 0.8 } else { 2.5 };
    let n = (len / along).ceil().max(1.) as usize;
    let across = if bed.is_some() { 4 } else { 1 };
    let side = Vec3::Y.cross(b - a).normalize_or_zero();
    let (mut pos, mut idx) = (vec![], vec![]);
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let p = a.lerp(b, t);
        let z = (t - 0.5) * len;
        let taper =
            approach_scale(t * len, terminal[0]).min(approach_scale((1. - t) * len, terminal[1]));
        for j in 0..=across {
            let x = (j as f32 / across as f32 - 0.5) * taper;
            let h = if let Some((drawn, width)) = bed {
                let sample = p + side * (x * width);
                crate::terrain::drawn_surface(ground, drawn, sample.x as f64, sample.z as f64)
            } else {
                crate::terrain::surface(ground, p.x as f64, p.z as f64)
            } as f32;
            let y = if h >= 0. { h } else { p.y.max(0.) } + lift;
            pos.push([x, y, z]);
        }
        if k < n {
            for j in 0..across {
                let i = (k * (across + 1) + j) as u32;
                let next = i + across as u32 + 1;
                idx.extend([i, next, i + 1, i + 1, next, next + 1]);
            }
        }
    }
    let count = pos.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count])
    .with_inserted_indices(Indices::U32(idx))
}

/// Radius of the turning circle: a little over a road's width each way, and
/// room for the ring residents form around an open-air place's centre.
const TURNAROUND_RADIUS: f32 = 7.5;

/// A flat round pad draped on the ground: the turning circle where a road
/// ends at an open-air destination with no building to meet it.
fn turnaround(centre: Vec3, radius: f32, lift: f32, ground: &crate::terrain::Surface) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    const SIDES: u32 = 28;
    const RINGS: u32 = 3;
    let height = |x: f32, z: f32| {
        let h = crate::terrain::surface(ground, x as f64, z as f64) as f32;
        (if h >= 0. { h } else { centre.y.max(0.) }) + lift
    };
    let mut pos = vec![[0., height(centre.x, centre.z) - centre.y, 0.]];
    for ring in 1..=RINGS {
        let r = radius * ring as f32 / RINGS as f32;
        for k in 0..SIDES {
            let (s, c) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            let (x, z) = (c * r, s * r);
            pos.push([x, height(centre.x + x, centre.z + z) - centre.y, z]);
        }
    }
    let mut idx = vec![];
    let at = |ring: u32, k: u32| 1 + (ring - 1) * SIDES + k % SIDES;
    for k in 0..SIDES {
        idx.extend([0, at(1, k + 1), at(1, k)]);
        for ring in 1..RINGS {
            let (a, b, c, e) = (
                at(ring, k),
                at(ring, k + 1),
                at(ring + 1, k),
                at(ring + 1, k + 1),
            );
            idx.extend([a, b, c, b, e, c]);
        }
    }
    let count = pos.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count])
    .with_inserted_indices(Indices::U32(idx))
}

/// Road ends that stop at the middle of an open-air place (a rise, a strand)
/// rather than at a door. They get a turning circle instead of a taper.
fn open_air_road_ends(d: &sim_core::Content) -> HashSet<RoadNode> {
    d.rooms
        .iter()
        .enumerate()
        .filter(|(_, r)| r.building == "outside" && r.z == 0.)
        .map(|(j, _)| road_node(d.anchor(j)))
        .collect()
}

/// A paved round (turning circle or junction square) and the road sections
/// whose wear it shares, so its gravel darkens with the roads running in.
#[derive(Component)]
pub(crate) struct RoadPad(Vec<usize>);

/// Width of a road's shoulder, the widest strip drawn for it.
const ROAD_SHOULDER: f32 = 6.4;
/// Streets meeting at a node before it counts as a busy junction. An
/// ordinary fork or a spur joining a road (up to four ends) stays as it is.
const JUNCTION_MIN_ENDS: usize = 5;
/// Largest junction square: a small village green's worth of gravel.
const JUNCTION_MAX_RADIUS: f32 = 12.;

/// Largest rise or fall under a junction square's rim, in metres. More than
/// this and the draped disc tilts off the road like a lid on a bank.
const JUNCTION_MAX_RELIEF: f32 = 1.;
/// Dry ground kept beyond the shoulder before the water's edge.
const JUNCTION_SHORE_MARGIN: f32 = 2.;

/// Whether a square of this radius round `centre` reads as paving on the
/// town's flat: its shoulder rim and a strip beyond stay dry, and the
/// ground under the rim stays within a metre of the centre.
fn square_sits_flat(ground: &crate::terrain::Surface, centre: Vec3, radius: f32) -> bool {
    const SIDES: usize = 32;
    let h = |x: f32, z: f32| crate::terrain::surface(ground, x as f64, z as f64) as f32;
    let middle = h(centre.x, centre.z);
    if middle < 0. {
        return false;
    }
    (0..SIDES).all(|k| {
        let (s, c) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
        let rim = radius + 0.8;
        let at = |r: f32| h(centre.x + c * r, centre.z + s * r);
        at(rim + JUNCTION_SHORE_MARGIN) >= 0.
            && [rim * 0.5, rim].into_iter().all(|r| {
                let y = at(r);
                y >= 0. && (y - middle).abs() <= JUNCTION_MAX_RELIEF
            })
    })
}

/// Distance on the ground from `p` to the nearest point of a footprint.
fn footprint_clearance(p: Vec3, f: &Footprint) -> f32 {
    let l = Quat::from_rotation_y(-f.yaw) * (p - f.centre);
    let dx = (l.x.abs() - f.half.x).max(0.);
    let dz = (l.z.abs() - f.half.y).max(0.);
    dx.hypot(dz)
}

/// Busy flat junctions: five or more drawn streets meet at one point, two
/// of them at a sharp angle (a town centre with infill homes around it). Their
/// strips would cross over one another in a star; a paved square covers the
/// overlap so every road and path runs into one shared surface. Returns the
/// centre, radius and the road sections meeting there.
fn junction_squares(
    d: &sim_core::Content,
    footprints: &[Footprint],
    ground: &crate::terrain::Surface,
) -> Vec<(RoadNode, Vec3, f32, Vec<usize>)> {
    struct Spokes {
        centre: Vec3,
        ends: Vec<(RoadNode, Vec2)>,
        roads: Vec<usize>,
        hillside: bool,
    }
    let mut nodes = HashMap::<RoadNode, Spokes>::new();
    for (id, street) in d.streets().iter().enumerate() {
        // A surveyed open-ground line is hidden until feet wear it in.
        if d.crossing_of_section(id).is_some() {
            continue;
        }
        let hillside = on_reach_hillside(street);
        for (p, q) in [(street.a, street.b), (street.b, street.a)] {
            let (wp, wq) = (world(p), world(q));
            let dir = (wq - wp).xz().normalize_or_zero();
            if dir == Vec2::ZERO {
                continue;
            }
            let node = nodes.entry(road_node(p)).or_insert_with(|| Spokes {
                centre: wp,
                ends: vec![],
                roads: vec![],
                hillside: false,
            });
            if !node.ends.iter().any(|(n, _)| *n == road_node(q)) {
                node.ends.push((road_node(q), dir));
            }
            if street.road && !node.roads.contains(&id) {
                node.roads.push(id);
            }
            node.hillside |= hillside;
        }
    }
    let mut out = vec![];
    for (key, node) in nodes {
        // Reach's hillside strips already join with round tips on their own
        // ground mesh; a flat square there would float or sink.
        if node.hillside || node.roads.is_empty() || node.ends.len() < JUNCTION_MIN_ENDS {
            continue;
        }
        let mut sharpest = std::f32::consts::PI;
        for (i, (_, a)) in node.ends.iter().enumerate() {
            for (_, b) in &node.ends[i + 1..] {
                let angle = a.angle_to(*b).abs();
                // Collinear duplicates are one road, not a junction.
                if angle > 0.02 {
                    sharpest = sharpest.min(angle);
                }
            }
        }
        if sharpest >= 60f32.to_radians() {
            continue;
        }
        // Two shoulders at this angle overlap out to this far from the node.
        let overlap = ROAD_SHOULDER / 2. / (sharpest / 2.).tan();
        let clear = footprints
            .iter()
            .map(|f| footprint_clearance(node.centre, f))
            .fold(f32::INFINITY, f32::min)
            - ROAD_MARGIN
            - 0.8;
        let mut radius = (overlap + 1.)
            .clamp(TURNAROUND_RADIUS, JUNCTION_MAX_RADIUS)
            .min(clear);
        // Pull the square in until its shoulder rim stands on the levelled
        // town ground: no edge over the water, none climbing a bank.
        while radius >= ROAD_SHOULDER && !square_sits_flat(ground, node.centre, radius) {
            radius -= 0.5;
        }
        if radius < ROAD_SHOULDER {
            continue;
        }
        let mut roads = node.roads;
        roads.sort_unstable();
        out.push((key, node.centre, radius, roads));
    }
    out.sort_by_key(|(key, ..)| *key);
    out
}

/// Gravel tint of a road at this wear: grey-brown, darker as it wears.
fn road_tint(wear: u8) -> u32 {
    if wear >= 55 {
        0x7f776a
    } else if wear >= 30 {
        0x8b8273
    } else {
        0x9a8f7c
    }
}

/// A footpath is dusty soil, not a dark groove cut into the island. It can
/// darken where it is repeatedly trodden, but its fresh state stays close to
/// the surrounding peat and gravel at the same camera distance.
fn trail_tint(tread: u8) -> u32 {
    if tread >= 65 {
        0x7b6e5b
    } else if tread >= 20 {
        0x8a7b63
    } else {
        0x9a8a6d
    }
}


/// A closed room's ground footprint: centre, yaw, and half width / half depth.
#[derive(Clone, Copy)]
pub struct Footprint {
    pub centre: Vec3,
    pub yaw: f32,
    pub half: Vec2,
}

/// Extra metres kept clear around a house wall.
const ROAD_MARGIN: f32 = 1.5;

/// The ground-floor footprint of every closed building.
pub(crate) fn ground_footprints(d: &sim_core::Content) -> Vec<Footprint> {
    d.rooms
        .iter()
        .enumerate()
        .filter(|(_, r)| !r.outdoor && r.building != "outside" && r.z == 0.)
        .map(|(j, r)| Footprint {
            centre: center(r),
            yaw: d.yaw(j) as f32,
            half: Vec2::new(r.width as f32 / 2., r.depth as f32 / 2.),
        })
        .filter(|f| f.yaw.is_finite())
        .collect()
}

/// Splits the edge `a`-`b` into the parts outside every footprint (grown by
/// `margin`). A clear edge comes back whole, as a single piece.
pub fn road_strip_pieces(a: Vec3, b: Vec3, rooms: &[Footprint], margin: f32) -> Vec<(Vec3, Vec3)> {
    let mut out = outside_rooms(a, b, rooms, margin);
    // Drop slivers on isolated streets only. Small sections of a continuous
    // regional ribbon must survive or the ribbon will have gaps.
    out.retain(|(p, q)| (*q - *p).xz().length() > 0.5);
    out
}

pub(crate) fn outside_rooms(
    a: Vec3,
    b: Vec3,
    rooms: &[Footprint],
    margin: f32,
) -> Vec<(Vec3, Vec3)> {
    let mut cuts: Vec<(f32, f32)> = vec![];
    for r in rooms {
        let q = Quat::from_rotation_y(-r.yaw);
        let (la, lb) = (q * (a - r.centre), q * (b - r.centre));
        let (mut t0, mut t1) = (0f32, 1f32);
        let mut hit = true;
        for (s, e, h) in [
            (la.x, lb.x, r.half.x + margin),
            (la.z, lb.z, r.half.y + margin),
        ] {
            let d = e - s;
            if d.abs() < 1e-6 {
                if s.abs() > h {
                    hit = false;
                }
            } else {
                let (u, v) = ((-h - s) / d, (h - s) / d);
                t0 = t0.max(u.min(v));
                t1 = t1.min(u.max(v));
            }
        }
        if hit && t0 < t1 {
            cuts.push((t0, t1));
        }
    }
    cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = vec![];
    let mut from = 0f32;
    for (c0, c1) in cuts {
        if c0 > from {
            out.push((a.lerp(b, from), a.lerp(b, c0)));
        }
        from = from.max(c1);
    }
    if from < 1. {
        out.push((if from == 0. { a } else { a.lerp(b, from) }, b));
    }
    out
}

type RoadNode = (u64, u64);
type RoadEdge = (RoadNode, RoadNode);

fn road_node([x, z, _]: sim_core::Waypoint) -> RoadNode {
    (x.to_bits(), z.to_bits())
}

fn road_edge(a: sim_core::Waypoint, b: sim_core::Waypoint) -> RoadEdge {
    let (a, b) = (road_node(a), road_node(b));
    (a.min(b), a.max(b))
}

/// Regional ribbons whose walking surface is already drawn by a street.
#[derive(Resource, Default)]
pub struct ReachTrailSurfaces(HashSet<RoadEdge>);

impl ReachTrailSurfaces {
    pub fn covers(&self, a: sim_core::Waypoint, b: sim_core::Waypoint) -> bool {
        self.0.contains(&road_edge(a, b))
    }
}

/// Junction squares laid in town centres, as plan centre (x, z) and gravel
/// radius. A regional route passing through a hub stops at the rim so it
/// runs into the square like the streets do, instead of lying across it.
#[derive(Resource, Default)]
pub struct JunctionSquares(pub Vec<([f64; 2], f64)>);

fn on_reach_hillside(street: &sim_core::Street) -> bool {
    // The land around Hill Path and Relay Yard and the regional approaches
    // that cross it. All of this is on the coarse ground, east of the quay.
    let west = if street.trail { 280. } else { 360. };
    [street.a, street.b]
        .into_iter()
        .all(|[x, z, _]| (west..=950.).contains(&x) && (80.0..=540.).contains(&z))
}

#[derive(Component)]
pub(crate) struct HillsideStrip {
    ids: Vec<usize>,
    ends: [DVec2; 2],
    round: [bool; 2],
    width: f32,
    lift: f32,
}

impl HillsideStrip {
    fn mesh(&self, ground: &crate::terrain::HillsideGround, width: f32) -> Mesh {
        use bevy::asset::RenderAssetUsages;
        use bevy::mesh::PrimitiveTopology;
        let [a, b] = self.ends;
        let radius = f64::from(width) / 2.;
        let side = (b - a).normalize_or_zero().perp() * radius;
        let mut positions = vec![];
        ground.pave(
            &[a + side, b + side, b - side, a - side],
            self.lift,
            &mut positions,
        );
        // One incident strip owns the round tip at each shared node. Its
        // semicircle fills the outside of the joint without covering its body.
        for ((end, left), round) in [(a, -side), (b, side)].into_iter().zip(self.round) {
            if round {
                let tip: [DVec2; 9] = std::array::from_fn(|k| {
                    let angle = -(k as f64) * std::f64::consts::PI / 8.;
                    end + DVec2::from_angle(angle).rotate(left)
                });
                ground.pave(&tip, self.lift, &mut positions);
            }
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.compute_flat_normals();
        mesh
    }
}

pub fn build_roads(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
    ground: Res<crate::terrain::HillsideGround>,
) {
    let shoulder = materials.add(color(0x82765b));
    let d = &feed.data;
    if let Some((id, room)) = d
        .rooms
        .iter()
        .enumerate()
        .find(|(_, r)| r.key == "reach-lookout")
    {
        // Fit the pad to the same terrain triangles as the roads meeting it.
        // A flat slab here cuts through the slope and loses parts of its edge.
        let footprint = [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)].map(|(x, z)| {
            let local = Vec3::new(x * room.width as f32 / 2., 0., z * room.depth as f32 / 2.);
            (center(room) + facing(d, id) * local).xz().as_dvec2()
        });
        let mut positions = vec![];
        ground.pave(&footprint, 0.12, &mut positions);
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.compute_flat_normals();
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(color(0xcfa978))),
            Transform::default(),
            bevy::light::NotShadowCaster,
        ));
    }
    if let Some(room) = d.rooms.iter().find(|r| r.key == "bay-pier-walk") {
        let at = center(room) + crate::services::SHUTTLE_STAND_OFFSET;
        let width = 7.;
        commands.spawn((
            Mesh3d(meshes.add(strip(
                at - Vec3::X * 8.,
                at + Vec3::X * 8.,
                0.07,
                &feed.ground,
                [false; 2],
                Some((&ground, width)),
            ))),
            MeshMaterial3d(materials.add(color(crate::style::SHINGLE))),
            Transform::from_translation(at.with_y(0.))
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::new(width, 1., 1.)),
            bevy::light::NotShadowCaster,
        ));
    }
    let footprints = ground_footprints(d);
    let streets = d.streets();
    let mut neighbors = HashMap::<RoadNode, HashSet<RoadNode>>::new();
    for street in streets {
        let (a, b) = (road_node(street.a), road_node(street.b));
        neighbors.entry(a).or_default().insert(b);
        neighbors.entry(b).or_default().insert(a);
    }
    let open_air = open_air_road_ends(d);
    let mut circles = HashMap::<RoadNode, (Vec3, Vec<usize>)>::new();
    let mut trails = ReachTrailSurfaces::default();
    let mut groups = HashMap::<(RoadEdge, bool, Option<usize>), Vec<usize>>::new();
    let mut joins = HashMap::<(RoadNode, bool, Option<usize>), (usize, usize)>::new();
    for (id, street) in streets
        .iter()
        .enumerate()
        .filter(|(_, s)| on_reach_hillside(s))
    {
        let key = road_edge(street.a, street.b);
        let crossing = d.crossing_of_section(id);
        let group = groups.entry((key, street.road, crossing)).or_default();
        group.push(id);
        if group.len() == 1 {
            for p in [street.a, street.b] {
                let (_, degree) = joins
                    .entry((road_node(p), street.road, crossing))
                    .or_insert((id, 0));
                *degree += 1;
            }
        }
        if crossing.is_none() {
            trails.0.insert(key);
        }
    }
    for (id, street) in streets.iter().enumerate() {
        let crossing = d.crossing_of_section(id);
        let (a, b) = (world(street.a), world(street.b));
        let flat = Vec3::new(b.x - a.x, 0., b.z - a.z).normalize_or_zero();
        let yaw = Quat::from_rotation_y(flat.x.atan2(flat.z));
        let pieces = road_strip_pieces(a, b, &footprints, ROAD_MARGIN);
        let bay_approach = d.settlements[street.town].key == "bay"
            && [a, b]
                .iter()
                .all(|p| (20010.0..=20340.0).contains(&p.x) && (240.0..=445.0).contains(&p.z));
        if bay_approach && crossing.is_none() {
            trails.0.insert(road_edge(street.a, street.b));
        }

        if let Some(ids) = groups
            .get(&(road_edge(street.a, street.b), street.road, crossing))
            .filter(|ids| ids.contains(&id))
        {
            if ids[0] != id {
                continue;
            }
            for (pa, pb) in pieces {
                let round = [(pa == a, street.a), (pb == b, street.b)].map(|(intact, p)| {
                    let (owner, degree) = joins[&(road_node(p), street.road, crossing)];
                    intact && owner == id && degree > 1
                });
                let ends = [pa, pb].map(|p| p.xz().as_dvec2());
                if street.road {
                    let verge = HillsideStrip {
                        ids: vec![],
                        ends,
                        round,
                        width: 6.4,
                        lift: 0.06,
                    };
                    commands.spawn((
                        Mesh3d(meshes.add(verge.mesh(&ground, verge.width))),
                        MeshMaterial3d(shoulder.clone()),
                        Transform::default(),
                        bevy::light::NotShadowCaster,
                    ));
                }
                let (width, lift) = if street.road {
                    (5.2, 0.10)
                } else {
                    (1.35, 0.035)
                };
                let strip = HillsideStrip {
                    ids: ids.clone(),
                    ends,
                    round,
                    width,
                    lift,
                };
                commands.spawn((
                    Pavement(id, crossing.is_some()),
                    if crossing.is_some() {
                        Visibility::Hidden
                    } else {
                        Visibility::Inherited
                    },
                    Mesh3d(meshes.add(strip.mesh(&ground, width))),
                    MeshMaterial3d(materials.add(color(0xb5aa91))),
                    Transform::default(),
                    strip,
                    bevy::light::NotShadowCaster,
                ));
            }
            continue;
        }
        for (pa, pb) in pieces {
            // Approach outdoor destinations on the existing walking line.
            // Keep the full width where another segment carries traffic on.
            let [lead, tail] = [(pa == a, street.a), (pb == b, street.b)].map(|(intact, p)| {
                if intact && neighbors[&road_node(p)].len() > 1 {
                    0.6
                } else {
                    0.
                }
            });
            let terminal = [(pa == a, street.a), (pb == b, street.b)].map(|(intact, p)| {
                let node = road_node(p);
                let dead_end = street.road && intact && neighbors[&node].len() == 1;
                // An open-air place gets a turning circle: keep the full
                // width into it instead of fading out on bare grass.
                if dead_end && open_air.contains(&node) {
                    circles.insert(node, (world(p), vec![id]));
                    return false;
                }
                dead_end
            });
            let (a2, b2) = (pa - flat * lead, pb + flat * tail);
            let mid = (a2 + b2) * 0.5;
            let mut transform =
                Transform::from_translation(Vec3::new(mid.x, 0., mid.z)).with_rotation(yaw);
            transform.scale = Vec3::new(6.4, 1., 1.);
            if street.road {
                commands.spawn((
                    Mesh3d(meshes.add(strip(
                        a2,
                        b2,
                        if bay_approach { 0.09 } else { 0.32 },
                        &feed.ground,
                        terminal,
                        bay_approach.then_some((&*ground, 6.4)),
                    ))),
                    MeshMaterial3d(shoulder.clone()),
                    transform,
                    bevy::light::NotShadowCaster,
                ));
            }
            commands.spawn((
                Pavement(id, crossing.is_some()),
                if crossing.is_some() {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
                Mesh3d(meshes.add(strip(
                    a2,
                    b2,
                    if bay_approach {
                        0.14
                    } else if street.road {
                        0.37
                    } else {
                        0.35
                    },
                    &feed.ground,
                    terminal,
                    bay_approach.then_some((&*ground, if street.road { 5.2 } else { 1.35 })),
                ))),
                MeshMaterial3d(materials.add(color(0xb5aa91))),
                transform,
                bevy::light::NotShadowCaster,
            ));
        }
    }
    // Turning circles at open-air dead ends, and junction squares where a
    // star of streets would otherwise cross over itself. Same shoulder and
    // gravel as the road, slightly above it so the pad reads as one surface
    // where each strip runs in. The gravel takes the roads' wear tint.
    let mut pads: Vec<(Vec3, f32, Vec<usize>)> = circles
        .into_values()
        .map(|(centre, ids)| (centre, TURNAROUND_RADIUS, ids))
        .collect();
    pads.sort_by(|a, b| (a.0.x, a.0.z).partial_cmp(&(b.0.x, b.0.z)).unwrap());
    let squares = junction_squares(d, &footprints, &feed.ground);
    commands.insert_resource(JunctionSquares(
        squares
            .iter()
            .map(|(_, c, r, _)| ([c.x as f64, c.z as f64], *r as f64))
            .collect(),
    ));
    pads.extend(
        squares
            .into_iter()
            .map(|(_, centre, radius, ids)| (centre, radius, ids)),
    );
    for (centre, radius, ids) in pads {
        // Vertices come back relative to the centre, which the transform places.
        let at = Vec3::new(centre.x, 0., centre.z);
        let gravel = materials.add(color(road_tint(0)));
        for (radius, lift, material, tinted) in [
            (radius + 0.8, 0.33, shoulder.clone(), false),
            (radius, 0.38, gravel, true),
        ] {
            let mesh = turnaround(at, radius, lift, &feed.ground);
            let mut pad = commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material),
                Transform::from_translation(at),
                bevy::light::NotShadowCaster,
            ));
            if tinted {
                pad.insert(RoadPad(ids.clone()));
            }
        }
    }
    commands.insert_resource(trails);
}


pub(crate) fn refresh_roads(
    feed: Res<Feed>,
    view: Res<crate::View>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    ground: Res<crate::terrain::HillsideGround>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut surfaces: Query<(
        &Pavement,
        &mut Transform,
        &mut Visibility,
        &MeshMaterial3d<StandardMaterial>,
        &Mesh3d,
        Option<&mut HillsideStrip>,
    )>,
    pads: Query<(&RoadPad, &MeshMaterial3d<StandardMaterial>)>,
    mut last: Local<Option<(u64, i32)>>,
) {
    // Far out every road widens so it still reads, whatever town it is in.
    let far = crate::terrain::road_width(view.span);
    let step = (far.max(1.).ln() / 1.12f32.ln()).round() as i32;
    // Only what the loop below reads decides whether it must run again.
    let mut sig = feed.view.surfaces.len() as u64;
    for s in &feed.view.surfaces {
        let wear = (s.wear >= 55) as u64 + (s.wear >= 30) as u64;
        sig = sig
            .wrapping_mul(1_000_003)
            .wrapping_add(wear * 1000 + s.tread as u64);
    }
    if *last == Some((sig, step)) {
        return;
    }
    *last = Some((sig, step));
    for (&Pavement(id, crossing), mut transform, mut visible, material, mesh, hillside) in
        &mut surfaces
    {
        let mut s = feed.view.surfaces[id];
        let street = &feed.data.streets()[id];
        let road = street.road;
        if let Some(strip) = &hillside {
            for &shared in &strip.ids {
                s.tread = s.tread.max(feed.view.surfaces[shared].tread);
            }
        }
        if crossing {
            // A surveyed line only leaves a mark while it has live tread.
            visible.set_if_neq(if s.tread == 0 {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
            if s.tread == 0 {
                continue;
            }
        }
        let (width, tint) = if crossing {
            (0.40 + 0.014 * s.tread as f32, trail_tint(s.tread))
        } else if road {
            (5.2, road_tint(s.wear))
        } else {
            (0.36 + 0.026 * s.tread as f32, trail_tint(s.tread))
        };
        if let Some(mut strip) = hillside {
            let width = if crossing {
                width.max(1.12f32.powi(step) * 0.18)
            } else if street.trail {
                width.max(1.35).max(1.12f32.powi(step) * 0.6)
            } else {
                width.max(1.12f32.powi(step) * if road { 0.6 } else { 0.3 })
            };
            if strip.width != width {
                if let Some(asset) = meshes.get_mut(&mesh.0) {
                    *asset = strip.mesh(&ground, width);
                    strip.width = width;
                }
            }
        } else {
            let scale = width.max(
                far * if crossing {
                    0.18
                } else if road {
                    0.6
                } else {
                    0.3
                },
            );
            if transform.scale.x != scale {
                transform.scale.x = scale;
            }
        }
        // Footfall moves `tread` on some path almost every Max snapshot, so
        // this loop reruns often, but a colour only changes when a surface
        // crosses a wear band. `get_mut` marks the material modified, and Bevy
        // re-prepares every modified material for the GPU on the next frame.
        // So read first, and write only the few that really change.
        let tint = color(
            if !crossing && street.trail && on_reach_hillside(street) && s.tread < 20 {
                0x9a8a6d
            } else {
                tint
            },
        );
        if materials
            .get(&material.0)
            .is_some_and(|m| m.base_color != tint)
            && let Some(m) = materials.get_mut(&material.0)
        {
            m.base_color = tint;
        }
    }
    // A paved round wears with the roads that run into it.
    for (RoadPad(ids), material) in &pads {
        let wear = ids
            .iter()
            .filter_map(|&id| feed.view.surfaces.get(id))
            .map(|s| s.wear)
            .max()
            .unwrap_or(0);
        let tint = color(road_tint(wear));
        if materials
            .get(&material.0)
            .is_some_and(|m| m.base_color != tint)
            && let Some(m) = materials.get_mut(&material.0)
        {
            m.base_color = tint;
        }
    }
}

/// The worn model of every outerwear cut: its authored colour and trim, how
/// much wider than the torso it sits, how far below the shoulder it starts and
/// how long it hangs against a hip-length coat. Each cut has its own outline,
/// so the coat on a resident reads as the garment they chose, not a tint.
pub(crate) const WORN_CUTS: [(&str, u32, u32, f32, f32, f32); 5] = [
    ("windbreak-poncho", 0xca7135, 0x603624, 1.0, 0.0, 1.0),
    ("ridgeline-broad-parka", 0xca7135, 0x603624, 1.1, 0.02, 1.0),
    (sim_core::RAINCOAT, 0xc28a2c, 0xe4b93b, 1.04, 0.09, 1.3),
    ("tidewalk-shell", 0x4f6475, 0x2b3a45, 0.97, 0.02, 0.75),
    ("saltmarsh-smock", 0xd9cdb0, 0x8f7f62, 1.12, 0.05, 1.1),
];

#[derive(Component)]
pub struct RainGear(sim_core::Place, &'static str);

#[derive(Component)]
pub(crate) struct FoldedUmbrella;

#[derive(Component)]
pub struct CoatDetail(RainGear, CoatMark);

#[derive(Clone, Copy)]
enum CoatMark {
    Frayed,
    Patch,
    Soil,
}

fn parka(
    id: usize,
    at: Vec3,
    width: f32,
    hang: f32,
    mesh: &Handle<Mesh>,
    cloth: &Handle<StandardMaterial>,
    binding: &Handle<StandardMaterial>,
    patch: &Handle<StandardMaterial>,
    soil: &Handle<StandardMaterial>,
    key: &'static str,
) -> impl Bundle {
    let mesh = mesh.clone();
    let cloth = cloth.clone();
    let binding = binding.clone();
    let patch = patch.clone();
    let soil = soil.clone();
    let gear = || RainGear(sim_core::Place::Worn(id), key);
    (
        gear(),
        Transform::from_translation(at),
        Visibility::Hidden,
        children![
            (
                Mesh3d(mesh.clone()),
                MeshMaterial3d(cloth),
                // Lengthen downward from the same collar line.
                Transform::from_xyz(0., -0.05 - width * 0.465 * (hang - 1.), -width * 0.16)
                    .with_scale(Vec3::new(width, width * 0.93 * hang, width * 0.64)),
            ),
            (
                Mesh3d(mesh.clone()),
                MeshMaterial3d(binding),
                Transform::from_xyz(0., width * 0.39, -width * 0.14).with_scale(Vec3::new(
                    width * 0.66,
                    width * 0.17,
                    width * 0.69
                )),
            ),
            (
                CoatDetail(gear(), CoatMark::Frayed),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(patch.clone()),
                Visibility::Hidden,
                Transform::from_xyz(-width * 0.28, -width * 0.43 * hang, width * 0.08)
                    .with_rotation(Quat::from_rotation_z(0.25))
                    .with_scale(Vec3::new(width * 0.34, width * 0.08, width * 0.2)),
            ),
            (
                CoatDetail(gear(), CoatMark::Patch),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(patch),
                Visibility::Hidden,
                Transform::from_xyz(width * 0.27, -width * 0.20 * hang, width * 0.16)
                    .with_rotation(Quat::from_rotation_z(-0.18))
                    .with_scale(Vec3::new(width * 0.28, width * 0.24, width * 0.04)),
            ),
            (
                CoatDetail(gear(), CoatMark::Soil),
                Mesh3d(mesh),
                MeshMaterial3d(soil),
                Visibility::Hidden,
                Transform::from_xyz(0., -width * 0.40 * hang, width * 0.01).with_scale(Vec3::new(
                    width * 1.005,
                    width * 0.12,
                    width * 0.65
                )),
            ),
        ],
    )
}

// The shaft runs from the fist to the crown. Allow for the bent
// arm's drop below the shoulder, the slope of the cloth and head bob.
fn umbrella_height(design: &crate::cast::Design) -> f32 {
    design.top - design.shoulder()[1] + 0.68
}

#[derive(Component)]
pub(crate) struct OpenUmbrella;

/// After animation, cancel wrist roll and pitch around the grip. The
/// hand still carries the weight up and down with the resident's gait.
pub fn steady_umbrellas(
    chain: Query<(&Transform, Option<&ChildOf>, Has<Figure>), Without<OpenUmbrella>>,
    mut umbrellas: Query<(&ChildOf, &Visibility, &mut Transform), With<OpenUmbrella>>,
) {
    for (parent, visible, mut pole) in &mut umbrellas {
        if *visible != Visibility::Hidden {
            pole.rotation = crate::activity::level_grip(&chain, parent.parent());
        }
    }
}

/// Eight bowed panels, with the cloth drawn in between rib tips.
/// Wind the underside separately so it shades from below as well.
fn umbrella_canopy() -> Mesh {
    let mut points = Vec::new();
    let mut indices = Vec::new();
    for underside in [false, true] {
        for panel in 0..8 {
            let rib = |i: i32| {
                let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                Vec3::new(angle.sin(), 0., angle.cos())
            };
            let start = points.len() as u32;
            points.push(Vec3::ZERO.to_array());
            for row in 1..=5 {
                let r = row as f32 / 5.;
                for col in 0..=4 {
                    let t = col as f32 / 4.;
                    let arch = 4. * t * (1. - t);
                    let edge = rib(panel).lerp(rib(panel + 1), t);
                    let drop = r * r * (0.34 - 0.06 * arch);
                    let p = edge * (0.84 * r) - Vec3::Y * drop;
                    let i = points.len() as u32;
                    points.push(p.to_array());
                    if col > 0 {
                        let mut triangle = |a, b, c| {
                            indices.extend(if underside { [a, c, b] } else { [a, b, c] });
                        };
                        if row == 1 {
                            triangle(start, i - 1, i);
                        } else {
                            triangle(i - 6, i - 1, i);
                            triangle(i - 6, i, i - 5);
                        }
                    }
                }
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_indices(Indices::U32(indices))
        .with_computed_smooth_normals()
}

fn umbrella(
    id: usize,
    height: f32,
    pole: &Handle<Mesh>,
    metal: &Handle<StandardMaterial>,
    canopy: &Handle<Mesh>,
    cloth: &Handle<StandardMaterial>,
) -> impl Bundle {
    (
        RainGear(sim_core::Place::Carried(id), sim_core::UMBRELLA),
        OpenUmbrella,
        Transform::IDENTITY,
        Visibility::Hidden,
        children![
            (
                Mesh3d(pole.clone()),
                MeshMaterial3d(metal.clone()),
                Transform::from_xyz(0., height / 2. - 0.04, 0.)
                    .with_scale(Vec3::new(0.025, height + 0.14, 0.025)),
            ),
            (
                Mesh3d(canopy.clone()),
                MeshMaterial3d(cloth.clone()),
                Transform::from_xyz(0., height, 0.),
            ),
        ],
    )
}

fn folded_umbrella(id: usize, server: &AssetServer) -> impl Bundle {
    (
        RainGear(sim_core::Place::Carried(id), sim_core::UMBRELLA),
        FoldedUmbrella,
        SceneRoot(server.load("models/tango/fungus/folding-umbrella.glb#Scene0")),
        // The authored umbrella lies along X, with its hook at the negative
        // end. Turn it upright and hang the canopy below the hand.
        Transform::from_xyz(0., -0.14, 0.)
            .with_rotation(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2)),
        Visibility::Hidden,
    )
}

pub fn show_rain_gear(
    feed: Res<Feed>,
    mut models: Query<(&RainGear, Option<&FoldedUmbrella>, &mut Visibility), Without<CoatDetail>>,
    mut details: Query<(&CoatDetail, &mut Visibility), Without<RainGear>>,
) {
    let mut coats = std::collections::BTreeMap::new();
    for thing in &feed.view.storied_objects {
        if let Some(item) = thing.item {
            let entry = coats.entry((item, thing.place)).or_insert(thing);
            if thing.left > entry.left {
                *entry = thing;
            }
        }
    }
    let at = |model: &RainGear| {
        let item = feed.data.item_id(model.1)?;
        coats.get(&(item, model.0)).map(|&coat| (item, coat))
    };
    let visibility_for = |shown| {
        if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    for (model, folded, mut visibility) in &mut models {
        let equipped = match model.0 {
            sim_core::Place::Carried(i) if folded.is_some() => {
                !feed.view.poses[i].umbrella_open && at(model).is_some()
            }
            sim_core::Place::Carried(i) => feed.view.poses[i].umbrella_open,
            _ => at(model).is_some(),
        };
        visibility.set_if_neq(visibility_for(equipped));
    }
    for (detail, mut visibility) in &mut details {
        let shown = at(&detail.0).is_some_and(|(item, coat)| match detail.1 {
            CoatMark::Frayed => sim_core::garment_worn(coat.left, feed.data.items[item].uses),
            CoatMark::Patch => coat.garment_mended,
            CoatMark::Soil => feed
                .view
                .garment_soil
                .get(&coat.serial)
                .is_some_and(|soil| soil.dirt >= 24),
        });
        visibility.set_if_neq(visibility_for(shown));
    }
}

#[test]
fn umbrella_stays_above_the_grip_through_a_stride() {
    let mut app = App::new();
    app.add_systems(Update, steady_umbrellas);
    let lean = Quat::from_euler(EulerRot::YXZ, 0.6, 0.15, 0.);
    let root = app.world_mut().spawn((Figure(0), Transform::from_rotation(lean))).id();
    let arm = app.world_mut().spawn((Transform::IDENTITY, ChildOf(root))).id();
    let wrist = Quat::from_rotation_x(crate::activity::UMBRELLA_ELBOW);
    let hand = app.world_mut().spawn((Transform::from_rotation(wrist), ChildOf(arm))).id();
    let pole = app.world_mut().spawn((
        OpenUmbrella,
        Transform::IDENTITY,
        Visibility::Inherited,
        ChildOf(hand),
    )).id();
    for frame in 0..60 {
        let t = std::f32::consts::TAU * frame as f32 / 60.;
        let shoulder = Quat::from_rotation_z(0.18 * t.cos())
            * Quat::from_rotation_x(crate::activity::UMBRELLA_SHOULDER + 0.2 * t.sin());
        app.world_mut().get_mut::<Transform>(arm).unwrap().rotation = shoulder;
        app.update();
        let tr = app.world().get::<Transform>(pole).unwrap();
        assert_eq!(tr.translation, Vec3::ZERO);
        assert!((lean * shoulder * wrist * tr.rotation * Vec3::Y).abs_diff_eq(Vec3::Y, 1e-5));
    }
}

#[test]
fn umbrella_clears_the_ears_of_each_skinned_walker() {
    use crate::activity::{UMBRELLA_ELBOW, UMBRELLA_SHOULDER};
    let canopy = umbrella_canopy();
    let points = canopy.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
    for design in crate::cast::DESIGNS {
        if !crate::cast::skin::applies(design.key) {
            continue;
        }
        let half = Vec3::from_array(design.hand) * crate::cast::skin::MID;
        let hand = Vec3::from_array(design.shoulder())
            + Quat::from_rotation_x(UMBRELLA_SHOULDER)
                * (half + Quat::from_rotation_x(UMBRELLA_ELBOW) * half);
        assert!(hand.z > 0.34 && hand.xz().length() < 0.55, "{}", design.key);
        let crown = hand.y + umbrella_height(design);
        // Allow for a head turn and the far ear reaching the sloping panel.
        for &[x, y, z] in points {
            if (Vec2::new(x, z) + hand.xz()).length() < 0.29 {
                assert!(crown + y > design.top + 0.05, "{}", design.key);
            }
        }
    }
}
