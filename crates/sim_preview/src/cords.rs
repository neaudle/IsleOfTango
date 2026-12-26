//! The long extension cord, drawn. What is plugged into what, which breaker
//! is off and why is `sim_core::cords`; this is what you see of it:
//!
//! - every home on the grid has a steel breaker box by its door with a lever
//!   that stands up when the house has power and hangs down when it has not;
//! - a household that owns a long cord has it on a reel under the box;
//! - every such home has a work bench against its side wall;
//! - a cord run out lies on the ground from the reel to the bench it serves,
//!   across whatever is between, with a bar heater, a clamp lamp and
//!   sometimes a kettle on the block at the far end;
//! - a tripped house says what was on it.
//!
//! Click a breaker box to throw its lever, either way. Drive the bot through
//! a cord and it comes out of its socket.

use crate::scene::{center, color, facing};
use crate::Feed;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use sim_core::cords::{BENCH_KIND, BREAKER_KIND, CALL_KIND};
use std::collections::HashMap;

/// How near the pointer's ray must pass a box to throw it, in metres.
const REACH: f32 = 0.75;
/// How far off a box can be thrown from.
const FAR: f32 = 140.;
/// The bot going faster than this takes a cord with it, in metres a second.
const SNAG_SPEED: f32 = 1.6;

#[derive(Resource)]
struct Kit {
    cube: Handle<Mesh>,
    drum: Handle<Mesh>,
    ball: Handle<Mesh>,
    steel: Handle<StandardMaterial>,
    dark: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    cord: Handle<StandardMaterial>,
    red: Handle<StandardMaterial>,
    brass: Handle<StandardMaterial>,
    tin: Handle<StandardMaterial>,
    cold_bar: Handle<StandardMaterial>,
    hot_bar: Handle<StandardMaterial>,
    steam: Handle<StandardMaterial>,
}

/// The lever of one home's breaker.
#[derive(Component)]
struct Lever {
    home: usize,
    /// 1 up (on), 0 down (off).
    at: f32,
    /// Speed, for the overshoot when it snaps.
    v: f32,
}

/// The flash at a box when it goes.
#[derive(Component)]
struct Arc {
    home: usize,
    left: f32,
}

#[derive(Component)]
struct Steam(f32);

#[derive(Resource, Default)]
pub struct Drawn {
    fixed: bool,
    /// Everything drawn for the cords now out, and what it was drawn for.
    runs: Vec<Entity>,
    seen: Option<Vec<sim_core::RunView>>,
    /// Which breakers were off last frame.
    off: HashMap<usize, bool>,
    /// Where the bot was last frame.
    bot: Option<Vec3>,
    /// The box the pointer is on.
    hover: Option<usize>,
    /// A box thrown by hand just now, and how long ago.
    thrown: Option<(usize, f32)>,
}

pub struct CordsPlugin;
impl Plugin for CordsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drawn>()
            .add_systems(Startup, kit)
            .add_systems(Update, (fixtures, runs, levers, steam, snag));
    }
}

fn kit(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |c: u32, rough: f32, metal: f32| {
        materials.add(StandardMaterial {
            base_color: color(c),
            perceptual_roughness: rough,
            metallic: metal,
            reflectance: 0.3,
            ..default()
        })
    };
    let steel = paint(0x7f8a86, 0.55, 0.4);
    let dark = paint(0x2b2f31, 0.7, 0.2);
    let wood = paint(0x8a6a44, 0.9, 0.);
    let cord = paint(0xe2701c, 0.6, 0.);
    let red = paint(0xc2362b, 0.5, 0.1);
    let brass = paint(0xc9a24a, 0.4, 0.7);
    let tin = paint(0xb9c1c4, 0.35, 0.8);
    let cold_bar = paint(0x4a3b36, 0.6, 0.3);
    let hot_bar = materials.add(StandardMaterial {
        base_color: color(0xff7a2a),
        emissive: LinearRgba::new(9., 2.2, 0.35, 1.),
        ..default()
    });
    let steam = materials.add(StandardMaterial {
        base_color: Color::srgba(0.95, 0.96, 0.98, 0.35),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    commands.insert_resource(Kit {
        cube: meshes.add(Cuboid::default()),
        drum: meshes.add(Cylinder::new(0.5, 1.)),
        ball: meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap()),
        steel,
        dark,
        wood,
        cord,
        red,
        brass,
        tin,
        cold_bar,
        hot_bar,
        steam,
    });
}

fn grounded(feed: &Feed, mut at: Vec3) -> Vec3 {
    at.y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.z));
    at
}

/// A point of a home in its own frame (x along the front, z out of the
/// door), in the world, at the height of the home's floor.
fn local(feed: &Feed, home: usize, x: f32, z: f32) -> Vec3 {
    let r = &feed.data.rooms[home];
    center(r) + facing(&feed.data, home) * Vec3::new(x, 0., z)
}

/// Which side of the door the box hangs: away from the nearer corner.
fn box_side(feed: &Feed, home: usize) -> f32 {
    if feed.data.rooms[home].door_x > 0. { -1. } else { 1. }
}

/// Where a home's breaker box hangs on its front wall, and the way out
/// from the wall.
pub fn box_at(feed: &Feed, home: usize) -> (Vec3, Vec3) {
    let r = &feed.data.rooms[home];
    let out = facing(&feed.data, home) * Vec3::Z;
    // Near the front corner, clear of any porch.
    let x = box_side(feed, home) * (r.width as f32 / 2. - 0.5);
    let foot = grounded(feed, local(feed, home, x, r.depth as f32 / 2. + 0.14));
    (foot + Vec3::Y * 1.45, out)
}

/// Where a home's yard bench stands, and the way its worker faces.
pub fn bench_at(feed: &Feed, home: usize) -> (Vec3, Vec3) {
    let r = &feed.data.rooms[home];
    let q = facing(&feed.data, home);
    // Just past the front corner on the box's side, out in the front yard
    // where the lane can see it.
    let side = box_side(feed, home);
    let x = side * (r.width as f32 / 2. + 1.1);
    let at = grounded(feed, local(feed, home, x, r.depth as f32 / 2. + 0.5));
    (at, q * Vec3::X * -side)
}

fn heading(toward: Vec3) -> f64 {
    f64::from(std::f32::consts::FRAC_PI_2 - toward.x.atan2(toward.z))
}

/// Where someone at the bench, at the breaker box or calling at a bench
/// stands: the place, the heading (kernel convention) and whether moving.
pub fn stand(feed: &Feed, i: usize) -> Option<(Vec3, f64, bool)> {
    let a = &feed.view.poses[i];
    let kind = feed.data.chores[a.chore?].kind.as_str();
    match kind {
        BENCH_KIND => {
            let (bench, face) = bench_at(feed, a.room);
            Some((grounded(feed, bench - face * 0.75), heading(face), false))
        }
        BREAKER_KIND => {
            let (at, out) = box_at(feed, a.room);
            Some((grounded(feed, at + out * 0.6), heading(-out), false))
        }
        CALL_KIND => {
            let run = feed.view.cord_scene.runs.iter().find(|r| r.caller == Some(i))?;
            let (bench, face) = bench_at(feed, run.bench);
            let along = Vec3::new(face.z, 0., -face.x);
            let at = grounded(feed, bench - face * 0.9 + along * 1.25);
            Some((at, heading((bench - at).normalize_or_zero()), false))
        }
        _ => None,
    }
}

/// The arms of someone working at the bench or reaching for the lever.
pub fn arm(feed: &Feed, i: usize, side: f32, now: f32) -> Option<f32> {
    let a = &feed.view.poses[i];
    match feed.data.chores[a.chore?].kind.as_str() {
        // Filing, planing: one hand holds the work, the other goes to and fro.
        BENCH_KIND if side > 0. => Some(-0.85 + 0.32 * (now * 2.6 + i as f32).sin()),
        BENCH_KIND => Some(-0.7),
        // One hand up on the lever.
        BREAKER_KIND if side > 0. => Some(-1.55),
        // A mug held in both hands.
        CALL_KIND => Some(-0.95 + 0.05 * (now * 0.9 + side).sin()),
        _ => None,
    }
}

/// The box, the lever, the reel and the bench of every home on the grid.
fn fixtures(mut commands: Commands, feed: Res<Feed>, kit: Res<Kit>, mut drawn: ResMut<Drawn>) {
    if drawn.fixed || feed.view.cord_scene.homes.is_empty() {
        return;
    }
    drawn.fixed = true;
    for h in &feed.view.cord_scene.homes {
        if !crate::interior::home_door(&feed.data, h.home) {
            continue;
        }
        let (at, out) = box_at(&feed, h.home);
        let turn = Quat::from_rotation_y(out.x.atan2(out.z));
        let root = commands
            .spawn((Transform::from_translation(at).with_rotation(turn), Visibility::Inherited))
            .id();
        let mut part = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| {
            commands
                .spawn((ChildOf(root), Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t))
                .id()
        };
        // The box: a steel case, a darker door, a conduit down to the ground.
        part(&kit.cube, &kit.steel, Transform::from_scale(Vec3::new(0.46, 0.62, 0.16)));
        part(
            &kit.cube,
            &kit.dark,
            Transform::from_translation(Vec3::new(0., 0.05, 0.085)).with_scale(Vec3::new(0.3, 0.36, 0.02)),
        );
        part(
            &kit.cube,
            &kit.steel,
            Transform::from_translation(Vec3::new(0.14, -1.0, -0.03)).with_scale(Vec3::new(0.05, 1.4, 0.05)),
        );
        // The lever turns about a pin at the middle of the door.
        let pivot = commands
            .spawn((
                ChildOf(root),
                Lever { home: h.home, at: 1., v: 0. },
                Transform::from_translation(Vec3::new(0., 0.05, 0.11)),
                Visibility::Inherited,
            ))
            .id();
        commands.spawn((
            ChildOf(pivot),
            Mesh3d(kit.cube.clone()),
            MeshMaterial3d(kit.red.clone()),
            Transform::from_translation(Vec3::new(0., 0.13, 0.05)).with_scale(Vec3::new(0.07, 0.3, 0.06)),
        ));
        commands.spawn((
            ChildOf(pivot),
            Mesh3d(kit.ball.clone()),
            MeshMaterial3d(kit.brass.clone()),
            Transform::from_translation(Vec3::new(0., 0.29, 0.06)).with_scale(Vec3::splat(0.12)),
        ));
        commands.spawn((
            ChildOf(root),
            Arc { home: h.home, left: 0. },
            PointLight {
                color: Color::srgb(0.7, 0.85, 1.),
                intensity: 0.,
                range: 9.,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_translation(Vec3::new(0., 0.1, 0.4)),
        ));
        if h.reel {
            // A drum of orange cord on a bracket under the box.
            let mut part = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| {
                commands.spawn((ChildOf(root), Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t));
            };
            let drum = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
            part(
                &kit.drum,
                &kit.cord,
                Transform::from_translation(Vec3::new(-0.45, -0.75, 0.2))
                    .with_rotation(drum)
                    .with_scale(Vec3::new(0.5, 0.22, 0.5)),
            );
            for x in [-0.6, -0.3] {
                part(
                    &kit.drum,
                    &kit.dark,
                    Transform::from_translation(Vec3::new(x, -0.75, 0.2))
                        .with_rotation(drum)
                        .with_scale(Vec3::new(0.62, 0.03, 0.62)),
                );
            }
            part(
                &kit.cube,
                &kit.steel,
                Transform::from_translation(Vec3::new(-0.45, -0.75, 0.03)).with_scale(Vec3::new(0.5, 0.08, 0.3)),
            );
        }
        // The bench: a thick top on a trestle, a vice, a shelf of tins.
        let (bench, face) = bench_at(&feed, h.home);
        let turn = Quat::from_rotation_y(face.x.atan2(face.z));
        let root = commands
            .spawn((Transform::from_translation(bench).with_rotation(turn), Visibility::Inherited))
            .id();
        let mut part = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| {
            commands.spawn((ChildOf(root), Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t));
        };
        part(
            &kit.cube,
            &kit.wood,
            Transform::from_translation(Vec3::new(0., 0.92, 0.)).with_scale(Vec3::new(1.9, 0.09, 0.7)),
        );
        for x in [-0.8, 0.8] {
            for z in [-0.26, 0.26] {
                part(
                    &kit.cube,
                    &kit.wood,
                    Transform::from_translation(Vec3::new(x, 0.45, z)).with_scale(Vec3::new(0.09, 0.9, 0.09)),
                );
            }
        }
        part(
            &kit.cube,
            &kit.wood,
            Transform::from_translation(Vec3::new(0., 0.25, 0.)).with_scale(Vec3::new(1.7, 0.04, 0.55)),
        );
        part(
            &kit.cube,
            &kit.dark,
            Transform::from_translation(Vec3::new(-0.7, 1.05, -0.2)).with_scale(Vec3::new(0.2, 0.17, 0.3)),
        );
        part(
            &kit.cube,
            &kit.steel,
            Transform::from_translation(Vec3::new(-0.7, 1.08, -0.42)).with_scale(Vec3::new(0.24, 0.1, 0.05)),
        );
        for (k, x) in [0.15_f32, 0.38, 0.6].into_iter().enumerate() {
            part(
                &kit.drum,
                if (h.home + k) % 2 == 0 { &kit.tin } else { &kit.red },
                Transform::from_translation(Vec3::new(x, 0.33, 0.1)).with_scale(Vec3::new(0.16, 0.14, 0.16)),
            );
        }
    }
}

/// The way a cord lies from a reel to a bench: out from the wall, across
/// the ground with the slack it was thrown down with, up to the bench top.
pub fn lay(feed: &Feed, run: &sim_core::RunView) -> Vec<Vec3> {
    let (boxed, out) = box_at(feed, run.reel);
    let (bench, face) = bench_at(feed, run.bench);
    let socket = boxed + Vec3::new(0., -0.25, 0.) + out * 0.1;
    let from = grounded(feed, boxed + out * 1.2);
    let to = grounded(feed, bench - face * 0.35 + Vec3::new(face.z, 0., -face.x) * 1.15);
    let mut points = vec![];
    if run.plugged {
        points.push(socket);
        points.push(socket + out * 0.25 - Vec3::Y * 0.5);
    } else {
        // Dragged out: the plug lies a couple of metres off the wall.
        points.push(grounded(feed, boxed + out * 2.6 + Vec3::new(out.z, 0., -out.x) * 0.9) + Vec3::Y * 0.04);
    }
    let span = to - from;
    let length = span.length().max(0.1);
    let across = Vec3::new(span.z, 0., -span.x).normalize_or_zero();
    let steps = (length / 0.9).ceil().max(2.) as usize;
    let seed = (run.reel * 31 + run.bench * 7) as f32;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        // Slack: two lazy bends, none at the ends.
        let ends = (t * std::f32::consts::PI).sin();
        let sway = ends
            * (0.9 * (t * 5.3 + seed).sin() + 0.45 * (t * 12.7 + seed * 1.7).sin())
            * (length / 18.).clamp(0.4, 1.4);
        let p = grounded(feed, from + span * t + across * sway);
        points.push(p + Vec3::Y * 0.045);
    }
    // Up the bench leg to the block on the top.
    let top = bench + Vec3::new(face.z, 0., -face.x) * 0.8 + Vec3::Y * 0.99;
    points.push(Vec3::new(top.x, to.y + 0.05, top.z) - face * 0.3);
    points.push(top - face * 0.3);
    points
}

/// A cord as a square tube along its points.
fn tube(points: &[Vec3], half: f32) -> Mesh {
    let mut positions: Vec<[f32; 3]> = vec![];
    let mut normals: Vec<[f32; 3]> = vec![];
    let mut indices: Vec<u32> = vec![];
    let n = points.len();
    for (k, &p) in points.iter().enumerate() {
        let ahead = points[(k + 1).min(n - 1)] - points[k.saturating_sub(1)];
        let ahead = ahead.normalize_or(Vec3::X);
        let mut side = ahead.cross(Vec3::Y).normalize_or_zero();
        if side == Vec3::ZERO {
            side = Vec3::X;
        }
        let up = side.cross(ahead).normalize_or(Vec3::Y);
        for (a, b) in [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)] {
            let offset = side * (a * half) + up * (b * half);
            positions.push((p + offset).to_array());
            normals.push(offset.normalize_or(Vec3::Y).to_array());
        }
        if k + 1 < n {
            let base = (k * 4) as u32;
            for c in 0..4u32 {
                let d = (c + 1) % 4;
                indices.extend([base + c, base + 4 + c, base + d, base + d, base + 4 + c, base + 4 + d]);
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The cords out now and what stands on the block at the end of each.
fn runs(
    mut commands: Commands,
    feed: Res<Feed>,
    kit: Res<Kit>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: ResMut<Drawn>,
) {
    let scene = &feed.view.cord_scene.runs;
    if drawn.seen.as_ref() == Some(scene) {
        return;
    }
    drawn.seen = Some(scene.clone());
    for e in drawn.runs.drain(..) {
        commands.entity(e).despawn();
    }
    for run in scene {
        if !crate::interior::home_door(&feed.data, run.reel) || !crate::interior::home_door(&feed.data, run.bench) {
            continue;
        }
        let points = lay(&feed, run);
        let cord = commands
            .spawn((
                Mesh3d(meshes.add(tube(&points, 0.06))),
                MeshMaterial3d(kit.cord.clone()),
                Transform::default(),
                bevy::light::NotShadowCaster,
            ))
            .id();
        drawn.runs.push(cord);
        // The plug, at whichever end of the cord is nearest the wall.
        let plug = commands
            .spawn((
                Mesh3d(kit.cube.clone()),
                MeshMaterial3d(kit.dark.clone()),
                Transform::from_translation(points[0]).with_scale(Vec3::new(0.12, 0.1, 0.12)),
            ))
            .id();
        drawn.runs.push(plug);
        let (bench, face) = bench_at(&feed, run.bench);
        let turn = Quat::from_rotation_y(face.x.atan2(face.z));
        let root = commands
            .spawn((Transform::from_translation(bench).with_rotation(turn), Visibility::Inherited))
            .id();
        drawn.runs.push(root);
        let mut queue: Vec<(Handle<Mesh>, Handle<StandardMaterial>, Transform)> = vec![];
        let mut part = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| {
            queue.push((mesh.clone(), mat.clone(), t));
        };
        // The block of sockets on the bench top.
        part(
            &kit.cube,
            &kit.dark,
            Transform::from_translation(Vec3::new(0.8, 0.99, -0.22)).with_scale(Vec3::new(0.3, 0.06, 0.1)),
        );
        let on = run.live;
        if run.heater || run.left {
            // A bar heater on the ground beside the worker's feet.
            part(
                &kit.cube,
                &kit.steel,
                Transform::from_translation(Vec3::new(0.55, 0.26, -1.25)).with_scale(Vec3::new(0.62, 0.42, 0.2)),
            );
            let bar = if on && run.heater { &kit.hot_bar } else { &kit.cold_bar };
            for y in [0.17, 0.3] {
                part(
                    &kit.cube,
                    bar,
                    Transform::from_translation(Vec3::new(0.55, y, -1.14)).with_scale(Vec3::new(0.5, 0.045, 0.03)),
                );
            }
            if on && run.heater {
                commands.spawn((
                    ChildOf(root),
                    PointLight {
                        color: Color::srgb(1., 0.42, 0.12),
                        intensity: 26_000.,
                        range: 5.5,
                        shadows_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(Vec3::new(0.55, 0.35, -0.95)),
                ));
            }
        }
        if run.lamp {
            // A clamp lamp on a stalk at the back of the bench.
            part(
                &kit.cube,
                &kit.steel,
                Transform::from_translation(Vec3::new(-0.2, 1.3, 0.27)).with_scale(Vec3::new(0.035, 0.7, 0.035)),
            );
            part(
                &kit.ball,
                if on { &kit.hot_bar } else { &kit.tin },
                Transform::from_translation(Vec3::new(-0.2, 1.62, 0.18)).with_scale(Vec3::new(0.2, 0.14, 0.2)),
            );
            if on {
                commands.spawn((
                    ChildOf(root),
                    PointLight {
                        color: Color::srgb(1., 0.86, 0.62),
                        intensity: 38_000.,
                        range: 7.,
                        shadows_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(Vec3::new(-0.2, 1.55, -0.05)),
                ));
            }
        }
        if run.kettle.is_some() {
            part(
                &kit.drum,
                &kit.tin,
                Transform::from_translation(Vec3::new(0.45, 1.07, 0.02)).with_scale(Vec3::new(0.2, 0.19, 0.2)),
            );
            part(
                &kit.cube,
                &kit.dark,
                Transform::from_translation(Vec3::new(0.45, 1.2, 0.02)).with_scale(Vec3::new(0.04, 0.05, 0.18)),
            );
            if on {
                for k in 0..4 {
                    commands.spawn((
                        ChildOf(root),
                        Steam(k as f32 * 0.25),
                        Mesh3d(kit.ball.clone()),
                        MeshMaterial3d(kit.steam.clone()),
                        Transform::from_translation(Vec3::new(0.45, 1.25, 0.02)).with_scale(Vec3::splat(0.1)),
                        bevy::light::NotShadowCaster,
                    ));
                }
            }
        }
        for (mesh, mat, t) in queue {
            commands.spawn((ChildOf(root), Mesh3d(mesh), MeshMaterial3d(mat), t));
        }
    }
}

fn steam(time: Res<Time>, mut puffs: Query<(&Steam, &mut Transform)>) {
    let now = time.elapsed_secs();
    for (Steam(phase), mut t) in &mut puffs {
        let u = (now * 0.55 + phase).fract();
        t.translation.y = 1.25 + u * 0.9;
        t.translation.x = 0.45 + 0.08 * (now * 1.7 + phase * 9.).sin() * u;
        t.scale = Vec3::splat(0.08 + 0.22 * u) * (1. - u * 0.5);
    }
}

/// Levers follow their breakers with a snap and a little bounce, and a box
/// that has just gone flashes.
fn levers(
    time: Res<Time>,
    feed: Res<Feed>,
    mut drawn: ResMut<Drawn>,
    mut levers: Query<(&mut Lever, &mut Transform)>,
    mut arcs: Query<(&mut Arc, &mut PointLight)>,
) {
    let dt = time.delta_secs().min(0.05);
    let mut went = vec![];
    for h in &feed.view.cord_scene.homes {
        let off = h.tripped.is_some();
        if drawn.off.insert(h.home, off) == Some(false) && off {
            went.push(h.home);
        }
    }
    if let Some((_, age)) = &mut drawn.thrown {
        *age += dt;
        if *age > 1.2 {
            drawn.thrown = None;
        }
    }
    for (mut lever, mut t) in &mut levers {
        let target = if drawn.off.get(&lever.home).copied().unwrap_or(false) { 0. } else { 1. };
        // A stiff spring, underdamped: it slams over and rings once.
        let pull = (target - lever.at) * 900. - lever.v * 22.;
        lever.v += pull * dt;
        lever.at += lever.v * dt;
        t.rotation = Quat::from_rotation_x((1. - lever.at) * 2.2);
    }
    for (mut arc, mut light) in &mut arcs {
        if went.contains(&arc.home) {
            arc.left = 0.22;
        }
        arc.left = (arc.left - dt).max(0.);
        light.intensity = if arc.left > 0. { 420_000. * (arc.left / 0.22) } else { 0. };
    }
}

/// The pointer on a breaker box: say what a click does, and do it.
pub fn hand(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    view: Res<crate::View>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    camera: Query<(&Camera, &GlobalTransform), With<crate::scene::MainCam>>,
    mut drawn: ResMut<Drawn>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let scene = &feed.view.cord_scene;
    let Ok((cam, transform)) = camera.single() else {
        return Ok(());
    };
    let eye = transform.translation();
    let area = ctx.available_rect();
    let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(area);
    let tag = |at: Vec3, text: String, tint: egui::Color32| {
        let Ok(p) = cam.world_to_viewport(transform, at) else { return };
        let p = egui::pos2(p.x, p.y);
        if !area.contains(p) {
            return;
        }
        let galley = painter.layout(text, egui::FontId::proportional(13.), tint, 360.);
        let rect = egui::Rect::from_center_size(
            p - egui::vec2(0., galley.size().y / 2. + 6.),
            galley.size() + egui::vec2(14., 8.),
        );
        painter.rect_filled(rect, 6., crate::theme::NIGHT.gamma_multiply(0.86));
        painter.galley(rect.min + egui::vec2(7., 4.), galley, tint);
    };
    // A dark house says why.
    if !view.atlas {
        for h in &scene.homes {
            let Some(trip) = &h.tripped else { continue };
            let (at, _) = box_at(&feed, h.home);
            if at.distance(eye) > 260. {
                continue;
            }
            let place = &feed.data.rooms[h.home].name;
            let text = match (h.resetting, trip.loads.is_empty() || trip.culprit.is_none() && trip.bench.is_none()) {
                (Some(who), _) => format!(
                    "{place} · breaker off · {} is at the box",
                    first(&feed.data.people[who].name)
                ),
                (None, true) => format!("{place} · breaker off"),
                (None, false) => format!("{place} · breaker tripped · {}", trip.words()),
            };
            tag(at + Vec3::Y * 2.6, text, crate::theme::PARCHMENT);
        }
    }
    // The box under the pointer.
    let pointer = windows.iter().next().and_then(Window::cursor_position);
    let ray = pointer
        .filter(|_| !ctx.is_pointer_over_area() && !view.rover.active)
        .and_then(|p| cam.viewport_to_world(transform, p).ok());
    drawn.hover = ray.and_then(|ray| {
        scene
            .homes
            .iter()
            .filter(|h| crate::interior::home_door(&feed.data, h.home))
            .filter_map(|h| {
                let (at, _) = box_at(&feed, h.home);
                let along = (at - ray.origin).dot(*ray.direction);
                if !(0. ..FAR).contains(&along) {
                    return None;
                }
                let miss = (ray.origin + *ray.direction * along).distance(at);
                // Easier to hit from far off, where the box is a few pixels.
                (miss < REACH + along * 0.012).then_some((h.home, miss))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(home, _)| home)
    });
    if let Some(home) = drawn.hover {
        let (at, _) = box_at(&feed, home);
        let off = scene.homes.iter().any(|h| h.home == home && h.tripped.is_some());
        let place = &feed.data.rooms[home].name;
        let text = if off {
            format!("{place} breaker · click to throw it back on")
        } else {
            format!("{place} breaker · click to throw it off")
        };
        tag(at + Vec3::Y * 0.9, text, crate::theme::LAMP);
        if mouse.just_pressed(MouseButton::Left) {
            let _ = feed.input.try_send(crate::bridge::Cmd::ThrowBreaker(home));
            drawn.thrown = Some((home, 0.));
        }
    }
    Ok(())
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// The bot through a cord at any speed worth the name drags it out.
fn snag(time: Res<Time>, feed: Res<Feed>, view: Res<crate::View>, mut drawn: ResMut<Drawn>) {
    let Some(at) = view.rover.standing_at() else {
        drawn.bot = None;
        return;
    };
    let Some(before) = drawn.bot.replace(at) else {
        return;
    };
    let dt = time.delta_secs().max(1e-3);
    let step = at - before;
    if step.length() / dt < SNAG_SPEED || step.length() > 6. {
        return;
    }
    for run in feed.view.cord_scene.runs.iter().filter(|r| r.plugged) {
        let points = lay(&feed, run);
        // Leave the ends alone: the bot nosing at the bench is not a snag.
        let crossed = points.windows(2).skip(2).take(points.len().saturating_sub(5)).any(|w| {
            crosses(before.xz(), at.xz(), w[0].xz(), w[1].xz())
        });
        if crossed {
            let _ = feed.input.try_send(crate::bridge::Cmd::RoverSnagCord(run.reel));
        }
    }
}

/// Whether segment a-b crosses segment c-d on the ground.
fn crosses(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    let (d1, d2) = (side(c, d, a), side(c, d, b));
    let (d3, d4) = (side(a, b, c), side(a, b, d));
    d1 * d2 < 0. && d3 * d4 < 0.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_track_across_a_cord_is_a_crossing_and_one_beside_it_is_not() {
        let (c, d) = (Vec2::new(0., 0.), Vec2::new(10., 0.));
        assert!(crosses(Vec2::new(5., -1.), Vec2::new(5., 1.), c, d));
        assert!(!crosses(Vec2::new(5., 1.), Vec2::new(6., 2.), c, d));
        assert!(!crosses(Vec2::new(12., -1.), Vec2::new(12., 1.), c, d));
    }

    #[test]
    fn a_cord_is_a_closed_tube_with_four_faces_a_span() {
        let mesh = tube(&[Vec3::ZERO, Vec3::X, Vec3::new(2., 0., 1.)], 0.03);
        assert_eq!(mesh.count_vertices(), 12);
        assert_eq!(mesh.indices().map(|i| i.len()), Some(48));
    }
}
