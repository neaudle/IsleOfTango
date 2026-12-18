use super::*;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    pbr::{DistanceFog, FogFalloff},
};
use std::collections::HashMap;
#[derive(Component)]
pub struct Part {
    pub room: usize,
    pub roof: bool,
    pub wall: bool,
}
#[derive(Component)]
pub struct Figure(pub usize);
/// The disc a resident stands on; its colour is what they are doing.
#[derive(Component)]
pub struct Base(pub usize);
/// Paint each resident's base in the style module's colour for their current
/// act, so work, meals, talk, rest and sleep read from across the village.
pub fn show_activity(
    feed: Res<Feed>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut bases: Query<(&Base, &mut MeshMaterial3d<StandardMaterial>)>,
    mut inks: Local<HashMap<u32, Handle<StandardMaterial>>>,
) {
    for (Base(i), mut m) in &mut bases {
        let Some(p) = feed.view.poses.get(*i) else {
            continue;
        };
        let c = crate::style::activity(p.act);
        let h = inks
            .entry(c)
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: color(c),
                    emissive: color(c).to_linear() * 0.6,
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
    mut parts: Query<(&Sway, &mut Transform)>,
) {
    let now = clock.tick(feed.view.visual_time(), feed.view.speed, time.delta_secs());
    for (s, mut tr) in &mut parts {
        let phase = s.id as f32 * 1.37;
        tr.translation = s.home
            + Vec3::new(
                (now * 2.1 + phase).sin() * s.amp[0],
                (now * 1.6 + phase).sin() * s.amp[1],
                0.,
            );
    }
}
pub fn chair(obj: &sim_core::Object, slot: usize) -> Vec3 {
    let [x, y] = obj.chair(slot).expect("physical dining seat");
    Vec3::new(x as f32, 0., y as f32)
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
use crate::style::{CREAM, PAINT, SLATE, WOOD};
pub use crate::style::{color, fade};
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
/// Shrink an axis-aligned hill just enough to clear a protected room.
/// Use the nearest point of a conservative footprint envelope so the
/// slope cannot rise through the building or its close-follow camera.
#[cfg(test)]
fn hill_clearance(hill: Vec3, half_extents: Vec2, room: Vec3, margin: f32) -> f32 {
    let nearest = ((hill.xz() - room.xz()).abs() - Vec2::splat(margin)).max(Vec2::ZERO);
    (nearest / half_extents).length().min(1.)
}

#[cfg(test)]
mod landscape_tests {
    use super::*;

    #[test]
    fn hill_footprint_clears_an_authored_envelope() {
        let radii = Vec2::new(165., 145.);
        let hill = Vec3::new(0., -20., -124.);
        assert_eq!(hill_clearance(hill, radii, hill, 30.), 0.);
        assert_eq!(
            hill_clearance(hill, radii, Vec3::new(0., 0., -336.), 30.),
            1.
        );
        let scale = hill_clearance(hill, radii, Vec3::new(0., 0., 6.), 30.);
        assert!((scale - 100. / 145.).abs() < 0.0001);
    }
}
#[test]
fn sway_freezes_while_the_sim_is_paused() {
    let mut c = SwayClock::default();
    assert_eq!(c.tick(100., 10, 0.5), 0.5);
    assert_eq!(c.tick(100.1, 10, 0.5), 1.0);
    // Paused: speed 0 and the visual clock holds still, so the pose holds.
    assert_eq!(c.tick(100.2, 0, 0.5), 1.5);
    assert_eq!(c.tick(100.2, 0, 0.5), 1.5);
    assert_eq!(c.tick(100.2, 0, 0.5), 1.5);
    // A single paused step moves the visual clock and nudges the idle once.
    assert_eq!(c.tick(101., 0, 0.5), 2.0);
    assert_eq!(c.tick(101., 0, 0.5), 2.0);
}
#[derive(Component)]
pub struct IslandSun;

#[derive(Component)]
pub struct PierLight;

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

pub fn atmosphere(
    feed: Res<Feed>,
    view: Res<View>,
    mut sun: Single<(&mut DirectionalLight, &mut Transform), With<IslandSun>>,
    mut haze: Single<&mut DistanceFog, With<crate::pip::MainCam>>,
    mut pier_lights: Query<&mut PointLight, With<PierLight>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut seen: Local<Option<(u64, bool, bool, u32)>>,
) {
    let minute = if view.atmosphere {
        feed.view.minute
    } else {
        172 * 1440 + 660
    };
    let foggy = view.atmosphere && feed.view.weather.fog;
    let span = view.span.round() as u32;
    let key = (
        minute,
        foggy,
        view.atmosphere && feed.view.weather.precip,
        span,
    );
    if *seen == Some(key) {
        return;
    }
    *seen = Some(key);
    let elevation = solar_elevation(minute);
    let m = crate::style::mood(elevation, view.atmosphere.then_some(&feed.view.weather));
    let az = (minute % 1440) as f32 / 1440. * std::f32::consts::TAU;
    let direction = Vec3::new(az.sin(), elevation.max(0.025).tan(), -az.cos()).normalize();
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
    // Match the moving orthographic camera boom: the subject stays clear and
    // everything behind it steps back into the haze in layers.
    let camera_boom = span as f32 * 0.95 + 20.;
    haze.color = m.haze;
    haze.directional_light_color = m.glow.with_alpha(0.5 * m.day * (1. - m.murk));
    haze.directional_light_exponent = 12.;
    haze.falloff = FogFalloff::Linear {
        start: camera_boom + (260. + span as f32 * 0.45) * m.reach,
        end: camera_boom + (2600. + span as f32 * 1.3) * m.reach + 300.,
    };
    clear.0 = m.sky;
}

#[test]
fn approximate_aleutian_light_has_shorter_and_lower_winter_days() {
    assert!(solar_elevation(720) > 0.);
    assert!(solar_elevation(0) < -0.3);
    assert!(solar_elevation(172 * 1440 + 720) > solar_elevation(720));
    assert!(solar_elevation(172 * 1440 + 300) > solar_elevation(300));
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let d = &feed.data;
    commands.spawn((
        Camera3d::default(),
        crate::pip::MainCam,
        bevy::core_pipeline::prepass::DepthPrepass,
        bevy_egui::PrimaryEguiContext,
        DistanceFog::default(),
        Projection::Orthographic(OrthographicProjection {
            near: -3000.,
            far: 5000.,
            ..OrthographicProjection::default_3d()
        }),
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
        bevy::light::CascadeShadowConfigBuilder {
            first_cascade_far_bound: 80.,
            maximum_distance: 1900.,
            ..default()
        }
        .build(),
    ));
    // Warm dock fixtures make each pier legible even when the town goes dark.
    for town in d.settlements.iter().filter(|t| hand_placed(&t.key)) {
        for z in [358., 383.] {
            commands.spawn((
                PierLight,
                PointLight {
                    intensity: 0.,
                    color: crate::style::raw(crate::style::LAMP),
                    range: 34.,
                    radius: 0.3,
                    ..default()
                },
                Transform::from_xyz(town.origin_x as f32 + 24., 4.5, z),
            ));
        }
    }
    let cube = meshes.add(Cuboid::default());
    let rock = meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap());
    let ball = meshes.add(Sphere::new(0.5).mesh().ico(3).unwrap());
    let pine = meshes.add(Cone::new(0.5, 1.0));
    let body = meshes.add(Capsule3d::new(0.29, 0.53));
    let visor = meshes.add(sunbeam_visor());
    let mut palette = HashMap::new();
    let mut mat = |c| {
        palette
            .entry(c)
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: color(c),
                    perceptual_roughness: 0.87,
                    // Coats carry a little light of their own so a resident
                    // still reads against dark ground, in haze and at night.
                    emissive: if crate::style::COATS.contains(&c) {
                        color(c).to_linear() * 0.3
                    } else {
                        LinearRgba::BLACK
                    },
                    ..default()
                })
            })
            .clone()
    };
    let mut make = |mesh: &Handle<Mesh>, c, u: Vec3, q: Quat, size: Vec3, part: Option<Part>| {
        let mut ent = commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat(c)),
            Transform {
                translation: u,
                rotation: q,
                scale: size,
            },
        ));
        if let Some(p) = part {
            ent.insert(p);
        }
    };
    let id = Quat::IDENTITY;
    // The sea is `water::build`'s animated material.
    for town in d.settlements.iter().filter(|t| hand_placed(&t.key)) {
        let x = town.origin_x as f32;
        for k in 0..390 {
            let p = Vec3::new(
                x + 15. + (k * 281 % 961) as f32,
                0.,
                (k * k * 7 % 983) as f32 - 85.,
            );
            let p = Vec3::new(p.x, feed.ground.height(p.x as f64, p.z as f64) as f32, p.z);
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
        if town.key == "reach" {
            // A low boat-repair shed on the sheltered side, away from the
            // simulated road. The painted door and paired lamps face the water.
            let shed = Vec3::new(x + 2.5, 0., 308.);
            make(
                &cube,
                0x514b42,
                shed + Vec3::Y * 0.12,
                id,
                Vec3::new(24., 0.3, 28.),
                None,
            );
            make(
                &cube,
                0xaebba9,
                shed + Vec3::Y * 3.15,
                id,
                Vec3::new(19., 6., 24.),
                None,
            );
            for side in [-1., 1.] {
                make(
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
                make(
                    &cube,
                    0x889a8b,
                    shed + Vec3::new(-9.53, 3.65, z),
                    id,
                    Vec3::new(0.07, 4.7, 0.12),
                    None,
                );
            }
            make(
                &cube,
                0x24545b,
                shed + Vec3::new(-9.64, 2.3, 0.),
                id,
                Vec3::new(0.24, 4.55, 7.4),
                None,
            );
            make(
                &cube,
                0x829e98,
                shed + Vec3::new(-9.79, 2.32, 0.),
                id,
                Vec3::new(0.07, 4.55, 0.11),
                None,
            );
            for side in [-1., 1.] {
                make(
                    &cube,
                    0x473f36,
                    shed + Vec3::new(-9.77, 3.55, side * 7.8),
                    id,
                    Vec3::new(0.14, 2.1, 3.2),
                    None,
                );
                make(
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
            make(
                &cube,
                0x777260,
                ramp_start.lerp(ramp_end, 0.5),
                Quat::from_rotation_y(line.x.atan2(line.z)),
                Vec3::new(4.8, 0.045, line.length()),
                None,
            );
            let loft = shed + Vec3::new(-7., 0.05, 16.5);
            make(&cube, 0x8a7054, loft, id, Vec3::new(14., 0.18, 6.5), None);
            for i in 0..3 {
                make(
                    &cube,
                    0x8c6441,
                    loft + Vec3::new(i as f32 * 2.05 - 2., 0.71, 0.8),
                    id,
                    Vec3::new(1.62, 1.2, 1.7),
                    None,
                );
            }
        }
        // Waterfront service apron and mooring equipment. Decorative only.
        let yard = Vec3::new(x + 40., 0., 370.);
        make(&cube, 0x687474, yard, id, Vec3::new(54., 0.13, 51.), None);
        for k in 0..6 {
            let offset = Vec3::new(20., 1.35, k as f32 * 3.7 - 8.);
            make(
                &cube,
                PAINT[k % 6],
                yard + offset,
                id,
                Vec3::new(9., 2.6, 3.),
                None,
            );
            for t in 0..6 {
                make(
                    &cube,
                    SLATE,
                    yard + offset + Vec3::new(t as f32 * 1.5 - 4., 1.34, 0.),
                    id,
                    Vec3::new(0.08, 0.12, 3.),
                    None,
                );
            }
        }
        for sign in [-1., 1.] {
            let foot = Vec3::new(x - 4., 0., 370. + sign * 12.);
            make(
                &cube,
                0xd89837,
                foot + Vec3::Y * 7.,
                id,
                Vec3::new(1.7, 14., 1.7),
                None,
            );
            make(
                &cube,
                0xd89837,
                foot + Vec3::new(-6., 14., 0.),
                Quat::from_rotation_z(-0.12),
                Vec3::new(22., 1.4, 1.6),
                None,
            );
            make(
                &cube,
                SLATE,
                foot + Vec3::new(-16., 11., 0.),
                id,
                Vec3::new(0.19, 8., 0.19),
                None,
            );
            make(
                &cube,
                CREAM,
                foot + Vec3::Y * 12.,
                id,
                Vec3::new(3., 2.8, 3.),
                None,
            );
        }
        // Retain the landward edge of the preview-only slip. The open end of
        // the basin stays clear; this wall joins the pier to the dry apron.
        make(
            &cube,
            0x747b77,
            Vec3::new(x + 1., 0.02, 370.),
            id,
            Vec3::new(27., 0.24, 51.),
            None,
        );
        let quay = Vec3::new(x - 12., -1.7, 370.);
        make(&cube, 0x626866, quay, id, Vec3::new(3., 3.8, 51.), None);
        make(
            &cube,
            0x8a8980,
            Vec3::new(x - 12., 0.25, 370.),
            id,
            Vec3::new(4., 0.2, 51.),
            None,
        );
        let pier = Vec3::new(x - 34., -0.26, 370.);
        make(&cube, WOOD, pier, id, Vec3::new(158., 0.8, 14.), None);
        if town.key == "reach" {
            for board in 0..35 {
                make(
                    &cube,
                    [0xa28059, 0x9c7953, 0xa7835e, 0x977651][board % 4],
                    pier + Vec3::new(board as f32 * 4.48 - 76.2, 0.421, 0.),
                    id,
                    Vec3::new(4.36, 0.06, 13.1),
                    None,
                );
            }
            for side in [-1., 1.] {
                make(
                    &cube,
                    0x66534a,
                    pier + Vec3::new(-13., 0.55, side * 6.75),
                    id,
                    Vec3::new(124., 0.36, 0.57),
                    None,
                );
            }
        }
        for t in 0..9 {
            for sign in [-1., 1.] {
                make(
                    &cube,
                    SLATE,
                    pier + Vec3::new(t as f32 * 11. - 75., -1., 7. * sign),
                    id,
                    Vec3::new(1.6, 6., 1.6),
                    None,
                );
            }
        }
        for k in 0..4 {
            let p = pier
                + Vec3::new(
                    -62. + 18. * k as f32,
                    -1.8,
                    if k % 2 == 0 { 14. } else { -14. },
                );
            make(&cube, PAINT[k], p, id, Vec3::new(15., 2.3, 5.), None);
            make(
                &cube,
                CREAM,
                p + Vec3::Y * 2.,
                id,
                Vec3::new(7., 2.5, 4.),
                None,
            );
        }
    }
    // Exterior kit on every closed building: gable fills, ridge cap, corner
    // boards, shutters, a door canopy with steps, a wood stack. Cosmetic, drawn
    // from room size and the door the layout already has; roof pieces hide with
    // the roof, the rest with the walls, so the cutaway keeps working.
    let gable = meshes.add(prism());
    let barrel = meshes.add(Cylinder::new(0.5, 1.));
    for (j, r) in d.rooms.iter().enumerate() {
        if r.building == "outside" || r.outdoor || r.z != 0. {
            continue;
        }
        let base = center(r);
        let q = facing(d, j);
        let (w, l) = (r.width as f32, r.depth as f32);
        let tall = d.people.iter().any(|p| p.machine.is_some() && p.home == j);
        let h = if tall { 10. } else { 3.8 };
        let duplex = d.rooms.iter().any(|o| o.parent == j && o.z > r.z);
        let paint = PAINT[j % 6];
        let trim = [CREAM, 0x4d8686, 0xd9cfb5, 0x354959][j % 4];
        let mut put =
            |mesh: &Handle<Mesh>, c, p: Vec3, rot: Quat, size: Vec3, roof: bool, wall: bool| {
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
                )
            };
        for sx in [-1., 1.] {
            for sz in [-1., 1.] {
                put(
                    &cube,
                    trim,
                    Vec3::new(sx * (w / 2. + 0.05), h / 2., sz * (l / 2. + 0.05)),
                    id,
                    Vec3::new(0.5, h + 0.1, 0.5),
                    false,
                    true,
                );
            }
        }
        if !duplex {
            let rise = 0.107 * w;
            for sz in [-1., 1.] {
                put(
                    &gable,
                    paint,
                    Vec3::new(0., h, sz * (l / 2.)),
                    id,
                    Vec3::new(w + 0.1, rise, 0.4),
                    true,
                    false,
                );
            }
            put(
                &cube,
                0x2b2f35,
                Vec3::new(0., h + rise + 0.1, 0.),
                id,
                Vec3::new(0.6, 0.3, l + 1.4),
                true,
                false,
            );
        }
        let door = d.door(j).is_some();
        let offset = r.door_x as f32;
        for sx in [-1., 1.] {
            for sz in [-1., 1.] {
                let (wx, wz) = (sx * w * 0.32, sz * (l / 2. + 0.3));
                for side in [-1., 1.] {
                    put(
                        &cube,
                        trim,
                        Vec3::new(wx + side * 2.2, 2., wz),
                        id,
                        Vec3::new(0.7, 1.9, 0.1),
                        false,
                        true,
                    );
                }
                put(
                    &cube,
                    trim,
                    Vec3::new(wx, 0.95, wz + sz * 0.2),
                    id,
                    Vec3::new(3.8, 0.14, 0.45),
                    false,
                    true,
                );
            }
        }
        if door && !tall {
            let z = l / 2.;
            put(
                &cube,
                trim,
                Vec3::new(offset, 3.25, z + 1.1),
                Quat::from_rotation_x(0.12),
                Vec3::new(4.6, 0.18, 2.4),
                false,
                true,
            );
            for sx in [-1., 1.] {
                put(
                    &cube,
                    0x66534a,
                    Vec3::new(offset + sx * 2.1, 1.6, z + 2.0),
                    id,
                    Vec3::new(0.18, 3.2, 0.18),
                    false,
                    true,
                );
            }
            put(
                &cube,
                0x7d7566,
                Vec3::new(offset, 0.1, z + 1.3),
                id,
                Vec3::new(3.4, 0.3, 1.6),
                false,
                true,
            );
            put(
                &cube,
                0x7d7566,
                Vec3::new(offset, -0.02, z + 2.2),
                id,
                Vec3::new(3.4, 0.15, 0.9),
                false,
                true,
            );
            // Public buildings hang a signboard with a pictogram by function
            // (no text rendering in this build): cross for care, cup for food,
            // striped awning for shops, gear block for work, flag for offices.
            let name = r.name.to_lowercase();
            let public = !r.private && !d.people.iter().any(|p| p.home == j);
            if public {
                let kind = [
                    ("clinic", 0xf2efe6),
                    ("cafe", 0xd9a441),
                    ("shop", 0x2f6f73),
                    ("co-op", 0x2f6f73),
                    ("workshop", 0x4a5560),
                    ("office", 0x8a3b32),
                    ("cooperative", 0x2f6f73),
                ]
                .iter()
                .find(|(k, _)| name.contains(k))
                .copied();
                if let Some((k, board)) = kind {
                    let (sy, sz) = (2.5, z + 0.12);
                    let offset = offset + 5.5;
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
            // Firewood and a rain barrel against the wall.
            put(
                &cube,
                0x8c6441,
                Vec3::new(offset + 4.4, 0.5, z + 0.55),
                id,
                Vec3::new(2.4, 1., 0.9),
                false,
                true,
            );
            put(
                &barrel,
                0x4d6b74,
                Vec3::new(offset - 3.9, 0.55, z + 0.7),
                id,
                Vec3::new(0.9, 1.1, 0.9),
                false,
                true,
            );
        }
    }
    for (j, r) in d.rooms.iter().enumerate() {
        let base = center(r);
        let q = facing(d, j);
        if r.building == "outside" {
            continue;
        }
        let w = r.width as f32;
        let l = r.depth as f32;
        let paint = PAINT[j % 6];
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
        let tall = d.people.iter().any(|p| p.machine.is_some() && p.home == j);
        let h = if tall { 10. } else { 3.8 };
        let duplex = d.rooms.iter().any(|o| o.parent == j && o.z > r.z);
        if r.z == 0. {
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
        if r.z > 0. {
            for sign in [-1., 1.] {
                block(
                    0xcfa978,
                    sign * (w + 2.4) / 4.,
                    0.11,
                    0.,
                    (w - 2.4) / 2.,
                    0.15,
                    l,
                    0.,
                    false,
                    false,
                );
                block(
                    0xcfa978,
                    0.,
                    0.11,
                    sign * (l + 8.) / 4.,
                    2.4,
                    0.15,
                    (l - 8.) / 2.,
                    0.,
                    false,
                    false,
                );
            }
        } else {
            block(0xcfa978, 0., 0.11, 0., w, 0.15, l, 0., false, false);
        }
        if r.outdoor {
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
        } else {
            block(paint, 0., h / 2., -l / 2., w, h, 0.36, 0., false, true);
            let gap = if d.door(j).is_none() {
                0.
            } else if tall {
                12.
            } else {
                3.
            };
            let offset = r.door_x as f32;
            for sign in [-1., 1.] {
                block(
                    paint,
                    sign * (w + gap) / 4. + offset / 2.,
                    h / 2.,
                    l / 2.,
                    (w - gap) / 2. - sign * offset,
                    h,
                    0.35,
                    0.,
                    false,
                    true,
                );
                block(paint, sign * w / 2., h / 2., 0., 0.4, h, l, 0., false, true);
                if gap > 0. {
                    block(
                        CREAM,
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
                for z in [-1., 1.] {
                    block(
                        CREAM,
                        sign * w * 0.32,
                        2.,
                        z * (l / 2. + 0.21),
                        3.5,
                        1.9,
                        0.11,
                        0.,
                        false,
                        true,
                    );
                    block(
                        0x365362,
                        sign * w * 0.32,
                        2.,
                        z * (l / 2. + 0.29),
                        3.1,
                        1.55,
                        0.1,
                        0.,
                        false,
                        true,
                    );
                }
                if !duplex {
                    block(
                        if j % 3 == 1 { 0x923f32 } else { SLATE },
                        sign * w * 0.25,
                        h + w * 0.052,
                        0.,
                        w * 0.54,
                        0.38,
                        l + 1.2,
                        -sign * 0.21,
                        true,
                        false,
                    )
                }
            }
            if gap > 0. {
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
            if !r.beds.is_empty() {
                for &[x, y] in &r.beds {
                    let (x, z) = (x as f32, y as f32);
                    block(WOOD, x, 0.45, z, 2., 0.52, 3.5, 0., false, false);
                    block(0xe8decb, x, 0.78, z, 1.9, 0.25, 3.4, 0., false, false);
                    block(
                        0x43727c,
                        x,
                        0.94,
                        z + 0.45,
                        1.94,
                        0.12,
                        2.45,
                        0.,
                        false,
                        false,
                    );
                    block(CREAM, x, 1.01, z - 1.05, 1.44, 0.21, 0.68, 0., false, false);
                    block(WOOD, x, 1., z - 1.72, 2., 1.35, 0.12, 0., false, false);
                }
                // A home is lived in beyond its beds: a rug, a table with stools,
                // a stove with its pipe, and a shelf of what the household keeps.
                let (ex, fz) = (w / 2. - 1.4, l / 2. - 5.);
                block(
                    0x66849b,
                    -w * 0.12,
                    0.03,
                    fz,
                    7.5,
                    0.05,
                    5.2,
                    0.,
                    false,
                    false,
                );
                block(
                    0x4a3a30,
                    -w * 0.12,
                    0.4,
                    fz,
                    2.6,
                    0.8,
                    1.3,
                    0.,
                    false,
                    false,
                );
                block(WOOD, -w * 0.12, 0.84, fz, 3.2, 0.14, 1.8, 0., false, false);
                for (sx, sz) in [(-2.1, 0.), (2.1, 0.), (0., -1.5), (0., 1.5)] {
                    block(
                        0x486472,
                        -w * 0.12 + sx,
                        0.3,
                        fz + sz,
                        0.8,
                        0.6,
                        0.8,
                        0.,
                        false,
                        false,
                    );
                }
                block(
                    CREAM,
                    -w * 0.12 - 0.7,
                    0.98,
                    fz,
                    0.7,
                    0.14,
                    0.7,
                    0.,
                    false,
                    false,
                );
                block(
                    0x2d2f33,
                    ex,
                    0.8,
                    -l / 2. + 2.,
                    1.5,
                    1.6,
                    1.5,
                    0.,
                    false,
                    false,
                );
                block(
                    0x2d2f33,
                    ex,
                    2.4,
                    -l / 2. + 2.,
                    0.3,
                    1.8,
                    0.3,
                    0.,
                    false,
                    false,
                );
                block(
                    0x7d8a92,
                    ex - 0.2,
                    1.75,
                    -l / 2. + 2.,
                    0.7,
                    0.3,
                    0.7,
                    0.,
                    false,
                    false,
                );
                block(WOOD, w / 2. - 0.7, 1.3, 1.5, 0.6, 2.4, 5., 0., false, false);
                for (k, c) in [0xb95740, 0xf1b851, 0x4d8686, 0xd9cfb5]
                    .into_iter()
                    .enumerate()
                {
                    block(
                        c,
                        w / 2. - 1.05,
                        0.9 + (k % 2) as f32 * 1.1,
                        -0.2 + k as f32 * 1.2,
                        0.4,
                        0.5,
                        0.7,
                        0.,
                        false,
                        false,
                    );
                }
            } else {
                block(
                    CREAM,
                    w * 0.31,
                    1.65,
                    -l * 0.37,
                    w * 0.35,
                    3.2,
                    0.2,
                    0.,
                    false,
                    true,
                );
                if d.objects.iter().any(|o| o.room == j) {
                    // An eating house keeps a single serving bench by the wall.
                    block(
                        WOOD,
                        -w * 0.26,
                        0.66,
                        -l * 0.38,
                        4.,
                        1.,
                        1.7,
                        0.,
                        false,
                        false,
                    );
                    block(
                        CREAM,
                        -w * 0.26,
                        1.21,
                        -l * 0.38,
                        3.9,
                        0.2,
                        1.65,
                        0.,
                        false,
                        false,
                    );
                } else {
                    // One bench per place `activity::station` offers a worker,
                    // with what the trade leaves lying on it.
                    for k in 0..crate::activity::BENCHES {
                        let x = crate::activity::bench_x(k);
                        let z = -l * 0.38;
                        block(WOOD, x, 0.66, z, 2.6, 1., 1.4, 0., false, false);
                        block(0x718c9d, x, 1.21, z, 2.7, 0.2, 1.5, 0., false, false);
                        let stuff = [0x7d8a92, 0xb95740, 0xf1b851, 0x4d8686][k % 4];
                        block(
                            stuff,
                            x - 0.6,
                            1.5,
                            z - 0.1,
                            0.5,
                            0.4,
                            0.5,
                            0.3 * k as f32,
                            false,
                            false,
                        );
                        block(0x3a2f2a, x + 0.7, 1.4, z, 0.7, 0.2, 0.4, 0., false, false);
                    }
                    // Stock stands against the back wall and the east wall.
                    for k in 0..8 {
                        let x = -w * 0.4 + k as f32 * w * 0.1;
                        let up = 0.7 + ((k * 5) % 3) as f32 * 0.35;
                        block(
                            [0xa17454, 0x775342, 0xc89a5a][k % 3],
                            x,
                            up / 2. + 0.05,
                            -l / 2. + 1.1,
                            1.6,
                            up,
                            1.3,
                            0.,
                            false,
                            false,
                        );
                    }
                    for k in 0..5 {
                        let z = -l * 0.2 + k as f32 * 2.4;
                        block(
                            [0x4d8686, 0x66849b, 0xa17454][k % 3],
                            w / 2. - 1.3,
                            0.55,
                            z,
                            1.1,
                            1.1,
                            1.1,
                            0.,
                            false,
                            false,
                        );
                    }
                }
            }
            if let Some(obj) = d.objects.iter().find(|o| o.room == j) {
                block(0xd48446, 8., 0.78, 6., 9., 1.3, 1.4, 0., false, false);
                for k in 0..obj.slots {
                    let s = chair(obj, k);
                    block(0x486472, s.x, 0.46, s.z, 0.84, 0.56, 0.81, 0., false, false);
                    if k % 6 == 0 {
                        block(
                            0x775342,
                            s.x + 1.7,
                            0.65,
                            s.z + 1.35,
                            4.6,
                            0.96,
                            1.25,
                            0.,
                            false,
                            false,
                        );
                        block(
                            CREAM,
                            s.x + 1.7,
                            1.15,
                            s.z + 1.35,
                            5.3,
                            0.18,
                            1.6,
                            0.,
                            false,
                            false,
                        );
                    }
                }
            }
        }
        if duplex {
            for k in 0..16 {
                let a = k as f32;
                block(
                    WOOD,
                    0.,
                    0.125 + a * 0.25,
                    4. - a * 0.5,
                    2.,
                    0.25,
                    0.54,
                    0.,
                    false,
                    false,
                )
            }
        }
    }
    drop(make);
    commands.insert_resource(crate::ambient::Seasonal {
        grass: Some(mat(0x728769)),
        pines: [0x435f51, 0x4d705c, 0x627a51].map(|c| Some(mat(c))),
        shrub: Some(mat(0x70834b)),
    });
    commands.insert_resource(crate::ambient::PineMesh(pine.clone()));
    for p in &d.people {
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
                            &pine,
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
        let scale = if p.machine.is_some() {
            4.
        } else if p.body == 0 {
            1.
        } else {
            1.24
        };
        let coat = mat(crate::style::COATS[p.id % crate::style::COATS.len()]);
        let dark = mat(SLATE);
        let skin = mat(if p.body == 0 {
            0xd49972
        } else {
            [0xcaa273, 0x987054, 0x564846][p.id % 3]
        });
        // Beast-folk: every resident who is not a machine is a chunky
        // creature — oversized head, round belly, big paws, thick tail, a
        // ruff at the neck — varied deterministically by id.
        let beast = p.machine.is_none();
        let coat_hex = crate::style::COATS[p.id % crate::style::COATS.len()];
        let accent = mat(if coat_hex == 0xf4ead2 {
            0xf2643c
        } else {
            CREAM
        });
        let mane_hex = crate::style::COATS[(p.id * 3 + 2) % crate::style::COATS.len()];
        let mane = mat(if mane_hex == coat_hex {
            0xffffff
        } else {
            mane_hex
        });
        let horn = mat(0xf6e2be);
        let white = mat(0xffffff);
        let species = p.id % 3;
        let tail_len = 4 + (p.id / 3) % 3;
        commands
            .spawn((
                Figure(p.id),
                Transform::from_scale(Vec3::splat(scale)),
                Visibility::default(),
            ))
            .with_children(|c| {
                if beast {
                    let idle = std::cell::Cell::new([0f32; 2]);
                    let mut part = |mesh: &Handle<Mesh>,
                                    m: &Handle<StandardMaterial>,
                                    at: [f32; 3],
                                    size: [f32; 3],
                                    rot: Quat| {
                        c.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(m.clone()),
                            Sway {
                                id: p.id,
                                amp: idle.get(),
                                home: at.into(),
                            },
                            Transform::from_translation(at.into())
                                .with_rotation(rot)
                                .with_scale(size.into()),
                        ));
                    };
                    let id = Quat::IDENTITY;
                    // Stocky body with a contrasting belly.
                    part(&ball, &coat, [0., 0.98, 0.], [0.86, 0.92, 0.76], id);
                    part(&ball, &accent, [0., 0.92, 0.13], [0.64, 0.72, 0.58], id);
                    idle.set([0., 0.025]);
                    // Oversized head, pale muzzle, nose and large eyes.
                    part(&ball, &coat, [0., 1.78, 0.04], [1.04, 0.96, 0.98], id);
                    part(&ball, &accent, [0., 1.63, 0.42], [0.52, 0.36, 0.44], id);
                    part(&ball, &dark, [0., 1.71, 0.63], [0.14, 0.1, 0.1], id);
                    for f in [-1., 1.] {
                        part(&ball, &white, [f * 0.24, 1.88, 0.4], [0.28, 0.32, 0.2], id);
                        part(&ball, &dark, [f * 0.24, 1.87, 0.48], [0.15, 0.2, 0.1], id);
                        let out = Quat::from_rotation_z(-f * 0.45);
                        if species != 1 {
                            // Horns: long and swept on dragons, stubs on the mixed kind.
                            let l = if species == 0 { 0.56 } else { 0.3 };
                            part(
                                &pine,
                                &horn,
                                [f * 0.3, 2.2 + l * 0.4, -0.08],
                                [0.2, l, 0.2],
                                out * Quat::from_rotation_x(-0.35),
                            );
                        }
                        if species != 0 {
                            // Ears: tall points on foxes, round on the mixed kind.
                            let (mesh, size, y) = if species == 1 {
                                (&pine, [0.4, 0.66, 0.16], 2.36)
                            } else {
                                (&ball, [0.4, 0.4, 0.14], 2.1)
                            };
                            let x = if species == 1 { 0.34 } else { 0.56 };
                            part(mesh, &coat, [f * x, y, 0.], size, out);
                            part(
                                mesh,
                                &accent,
                                [f * x, y - 0.04, 0.05],
                                [size[0] * 0.6, size[1] * 0.7, size[2]],
                                out,
                            );
                        }
                    }
                    idle.set([0., 0.]);
                    // Fluffy ruff round the neck and tufts on the crown.
                    for k in 0..8 {
                        let a = k as f32 * std::f32::consts::TAU / 8.;
                        part(
                            &ball,
                            &mane,
                            [a.sin() * 0.4, 1.36 + 0.04 * (k % 2) as f32, a.cos() * 0.36],
                            [0.4, 0.34, 0.4],
                            id,
                        );
                    }
                    idle.set([0., 0.025]);
                    for (k, x) in [-0.16, 0., 0.16].into_iter().enumerate() {
                        part(
                            &ball,
                            &mane,
                            [x, 2.26 + 0.07 * (k % 2) as f32, 0.08 - 0.1 * k as f32],
                            [0.26, 0.3, 0.3],
                            id,
                        );
                    }
                    // Long thick tail curling up behind, tipped in the mane colour.
                    for k in 0..tail_len {
                        let t = k as f32 / (tail_len - 1) as f32;
                        let s = 0.42 - 0.2 * t;
                        idle.set([0.26 * t * t, 0.03 * t]);
                        let reach = 0.22 * tail_len as f32;
                        part(
                            &ball,
                            if k + 1 == tail_len { &mane } else { &coat },
                            [0., 0.62 + 0.5 * t * t, -0.36 - reach * t],
                            if k + 1 == tail_len {
                                [0.36, 0.36, 0.4]
                            } else {
                                [s, s, s + 0.12]
                            },
                            id,
                        );
                    }
                }
                // A pawn's base in the coat colour: from across the village a
                // resident is a bright dot before the body resolves.
                c.spawn((
                    Base(p.id),
                    Mesh3d(rock.clone()),
                    MeshMaterial3d(coat.clone()),
                    Transform::from_xyz(0., 0.04, 0.).with_scale(Vec3::new(1.7, 0.05, 1.7)),
                    bevy::light::NotShadowCaster,
                ));
                if !beast {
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
                    crate::activity::Pack(p.id, 2),
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(mat(0xe4b93b)),
                    Transform::from_xyz(0., 1.0, -0.28),
                    Visibility::Hidden,
                ));
                c.spawn((
                    crate::activity::Pack(p.id, 1),
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(mat(0xf2dec0)),
                    Transform::from_xyz(-0.42, 0.78, 0.),
                    Visibility::Hidden,
                ));
                if !beast {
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
                    if p.body != 0 && !beast {
                        c.spawn((
                            Mesh3d(pine.clone()),
                            MeshMaterial3d(skin.clone()),
                            Transform::from_xyz(0.19 * f, 2., 0.).with_scale(Vec3::splat(0.25)),
                        ));
                    }
                    c.spawn((
                        Limb(p.id, f),
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(if beast { coat.clone() } else { dark.clone() }),
                        Transform::from_xyz(f * if beast { 0.22 } else { 0.16 }, 0.36, 0.)
                            .with_scale(if beast {
                                Vec3::new(0.3, 0.7, 0.32)
                            } else {
                                Vec3::new(0.21, 0.7, 0.24)
                            }),
                    ))
                    .with_children(|leg| {
                        if beast {
                            // Big paw; the leg's own scale flattens it.
                            leg.spawn((
                                Mesh3d(ball.clone()),
                                MeshMaterial3d(accent.clone()),
                                Transform::from_xyz(0., -0.42, 0.3)
                                    .with_scale(Vec3::new(1.5, 0.34, 1.8)),
                            ));
                        }
                    });
                    // The arm hangs from the shoulder so it can swing, and the
                    // right hand holds whatever the resident is working with.
                    c.spawn((
                        crate::activity::Arm(p.id, f),
                        Transform::from_xyz(f * 0.35, 1.335, 0.),
                        Visibility::default(),
                    ))
                    .with_children(|arm| {
                        arm.spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(coat.clone()),
                            Transform::from_xyz(0., -0.295, 0.)
                                .with_scale(Vec3::new(0.17, 0.59, 0.19)),
                        ));
                        if beast {
                            arm.spawn((
                                Mesh3d(ball.clone()),
                                MeshMaterial3d(accent.clone()),
                                Transform::from_xyz(0., -0.6, 0.02)
                                    .with_scale(Vec3::new(0.3, 0.28, 0.32)),
                            ));
                        }
                        if f > 0. {
                            for (kind, parts) in crate::activity::implements() {
                                arm.spawn((
                                    crate::activity::Tool(p.id, kind),
                                    Transform::from_xyz(0., -0.62, 0.1),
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
                        }
                    });
                }
            });
    }
}

#[derive(Component)]
pub struct Pavement(usize);

/// A strip one metre wide and as long as the street, draped on the one ground:
/// local x spans -0.5..0.5 (scaled to the road's width), local z the street's
/// length, and local y follows the surface beneath so no slope or hollow
/// buries it. Over water it keeps the street's own deck height.
fn strip(
    a: Vec3,
    b: Vec3,
    mid_y: f32,
    lift: f32,
    ground: &sim_core::geography::ground::Ground,
) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let len = (b - a).xz().length().max(0.01);
    let n = (len / 2.5).ceil().max(1.) as usize;
    let dir = (b - a).xz().normalize_or_zero();
    let (mut pos, mut idx) = (vec![], vec![]);
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let p = a.lerp(b, t);
        let h = crate::terrain::surface(ground, p.x as f64, p.z as f64) as f32;
        let y = if h >= 0. { h } else { p.y.max(0.) } + lift - mid_y;
        let z = (t - 0.5) * len;
        pos.push([-0.5, y, z]);
        pos.push([0.5, y, z]);
        if k < n {
            let i = 2 * k as u32;
            idx.extend([i, i + 2, i + 1, i + 1, i + 2, i + 3]);
        }
    }
    let _ = dir;
    let count = pos.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count])
    .with_inserted_indices(Indices::U32(idx))
}

pub fn build_roads(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let shoulder = materials.add(color(0x82765b));
    for (id, street) in feed.data.streets().iter().enumerate() {
        let (a, b) = (world(street.a), world(street.b));
        let v = b - a;
        let mid = (a + b) * 0.5;
        // Extend a little past each end so joints overlap.
        let dir = Vec3::new(v.x, 0., v.z).normalize_or_zero();
        let (a2, b2) = (a - dir * 0.6, b + dir * 0.6);
        let yaw = Quat::from_rotation_y(dir.x.atan2(dir.z));
        let mut transform =
            Transform::from_translation(Vec3::new(mid.x, 0., mid.z)).with_rotation(yaw);
        transform.scale = Vec3::new(6.4, 1., 1.);
        if street.road {
            commands.spawn((
                Mesh3d(meshes.add(strip(a2, b2, 0., 0.32, &feed.ground))),
                MeshMaterial3d(shoulder.clone()),
                transform,
                bevy::light::NotShadowCaster,
            ));
        }
        commands.spawn((
            Pavement(id),
            Mesh3d(meshes.add(strip(
                a2,
                b2,
                0.,
                if street.road { 0.37 } else { 0.35 },
                &feed.ground,
            ))),
            MeshMaterial3d(materials.add(color(0xb5aa91))),
            transform,
            bevy::light::NotShadowCaster,
        ));
    }
}

pub fn refresh_roads(
    feed: Res<Feed>,
    view: Res<crate::View>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut surfaces: Query<(&Pavement, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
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
    for (&Pavement(id), mut transform, material) in &mut surfaces {
        let s = feed.view.surfaces[id];
        let road = feed.data.streets()[id].road;
        let (width, tint) = if road {
            (
                5.2,
                if s.wear >= 55 {
                    0xb48d68
                } else if s.wear >= 30 {
                    0xd0bd98
                } else {
                    0xeadfc4
                },
            )
        } else {
            (
                0.36 + 0.026 * s.tread as f32,
                if s.tread >= 65 {
                    0xc7aa79
                } else if s.tread >= 20 {
                    0x9a875f
                } else {
                    0x757b50
                },
            )
        };
        transform.scale.x = width.max(far * if road { 0.6 } else { 0.3 });
        if let Some(m) = materials.get_mut(&material.0) {
            m.base_color = color(tint);
        }
    }
}
