// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Simmer (`tango_core::island::simmer`): the flume, the ring of stones and
//! the hot water in them, as far as it gets. Its steam goes up with the rest of
//! it in `river`. Boards that have been laid in the flume are loose things and
//! draw themselves.

use crate::village::{Bag, Kit, NightLight};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::math::Affine2;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use std::f32::consts::TAU;
use tango_core::island::simmer::{BATH, DEEP, EYE, Flume, INSIDE, PITCH, SIDE};

use tango_core::world::{Look, World};

const TIMBER: [u32; 4] = [0x8d8472, 0x7f7767, 0x99907d, 0x72695a];
const LEGS: u32 = 0x645a4c;
/// Grey stone, and what the water has left on the stones it comes out between.
const STONE: [u32; 4] = [0x8f8d86, 0x7d7c77, 0xa09c92, 0x88837a];
const CRUST: [u32; 3] = [0xa8895f, 0xb5a98f, 0x9a7650];
const BED: u32 = 0x56635a;

/// Half as wide as the floor it runs down, m, and how deep it runs.
const HALF: f32 = 0.145;
const RUNS: f32 = 0.045;
/// How fast it goes, m/s. What it does when there is no floor left is fall.
const SPEED: f32 = 1.3;
/// The floor of the bath over the yard, m. The yard is not as level as that.
const FLOOR: f32 = 0.055;
/// Nobody can see it move from further off than this, m.
const FAR: f32 = 160.0;

/// The water, what it last looked like, and how long it has been running.
#[derive(Resource, Default)]
struct Course {
    drawn: Option<(f32, f32)>,
    stream: Handle<Mesh>,
    paints: [Handle<StandardMaterial>; 2],
    clock: f32,
}

#[derive(Component)]
struct Pool;

#[derive(Component)]
struct Puddle;

pub fn plugin(app: &mut App) {
    app.init_resource::<Course>().add_systems(Startup, setup.after(crate::scene::setup)).add_systems(Update, flow.in_set(crate::Stage::Surroundings));
}

/// How high the water in the bath stands over the yard, m.
fn top(fill: f32) -> f32 {
    FLOOR + (DEEP - FLOOR) * fill
}

/// Where the water leaves the flume, if it has got to a hole or to the end of it.
fn lets_go(flume: &Flume, run: f32) -> bool {
    run >= flume.long - 0.02 || flume.holes().iter().any(|h| (h - run).abs() < 0.02)
}

/// Where it comes down, on the ground or in the bath.
pub(crate) fn lands(world: &World, flume: &Flume, run: f32, fill: f32) -> Option<Vec3> {
    if !lets_go(flume, run) {
        return None;
    }
    let lip = flume.at(run, 0.0, 0.0);
    let floor = if run >= flume.long - 0.02 { world.height(BATH.x, BATH.y) + top(fill) } else { world.height(lip.x, lip.z) };
    let t = ((lip.y - floor).max(0.0) / 4.9).sqrt();
    let way = flume.way().with_y(0.0).normalize();
    Some(lip.with_y(floor) + way * SPEED * t)
}

/// The top of it from the spring to where it stops, and over the edge if there is one.
fn course(world: &World, flume: &Flume, run: f32, fill: f32) -> Vec<Vec3> {
    let steps = (run / 0.4).ceil().max(1.0);
    let mut path: Vec<Vec3> = (0..=steps as i32).map(|k| flume.at(run * k as f32 / steps, 0.0, RUNS)).collect();
    if let Some(foot) = lands(world, flume, run, fill) {
        let lip = flume.at(run, 0.0, RUNS);
        path.extend((1..=8).map(|k| {
            let u = k as f32 / 8.0;
            lip.lerp(foot, u).with_y(lip.y + (foot.y - lip.y) * u * u)
        }));
    }
    path
}

fn ribbon(path: &[Vec3], origin: Vec3, side: Vec3) -> Mesh {
    let (mut at, mut up, mut uv, mut order) = (vec![], vec![], vec![], vec![]);
    let mut long = 0.0;
    for (i, &p) in path.iter().enumerate() {
        let before = path[i.saturating_sub(1)];
        long += p.distance(before);
        let way = (path[(i + 1).min(path.len() - 1)] - before).normalize_or_zero();
        let n = way.cross(side).normalize_or(Vec3::Y);
        let n = if n.y < 0.0 { -n } else { n };
        for (s, u) in [(-1.0, 0.0), (1.0, 1.0)] {
            at.push((p - origin + side * s * HALF).to_array());
            up.push(n.to_array());
            uv.push([u * 0.5, long]);
        }
        if i > 0 {
            let k = i as u32 * 2;
            order.extend([k - 2, k - 1, k, k - 1, k + 1, k]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(order))
}

/// Light on moving water, that fits its own edges: longer one way than the other.
fn glints() -> Image {
    const ACROSS: usize = 128;
    let data = (0..ACROSS * ACROSS)
        .flat_map(|n| {
            let (x, y) = ((n % ACROSS) as f32 / ACROSS as f32 * TAU, (n / ACROSS) as f32 / ACROSS as f32 * TAU);
            let bend = 0.7 * (x * 2.0 + y).sin() + 0.5 * (y * 2.0 - x).sin();
            let v = (x * 5.0 + bend * 1.6).sin() * (y * 2.0 + bend + (x * 3.0).sin()).sin();
            let bright = v.abs().powf(2.5);
            let (c, a) = (190.0 + 65.0 * bright, 150.0 + 105.0 * bright);
            [c as u8, (c + 8.0).min(255.0) as u8, (c + 6.0).min(255.0) as u8, a as u8]
        })
        .collect();
    crate::grain::picture(data, ACROSS, TextureFormat::Rgba8UnormSrgb, bevy::image::ImageAddressMode::Repeat)
}

/// A stone that has been rolled about: a box with all its corners worn off, and
/// `rough` of the way to one that has not been rolled far.
fn boulder(half: Vec3, rough: f32) -> Mesh {
    worn(half, rough, 0.55, [14, 10])
}

/// The same, as `round` as an egg at 1 and squarer below that, with so many corners round and
/// along it. It lies along its z.
pub fn worn(half: Vec3, rough: f32, round: f32, [about, along]: [u32; 2]) -> Mesh {
    let mut mesh = Sphere::new(1.0).mesh().uv(about, along);
    if let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for p in at {
            let q = Vec3::from(*p);
            // Every size has dents of its own.
            let n = q * 2.6 + half * 41.0;
            let dent = (n.x + n.y * 1.3).sin() * (n.z * 1.2 - n.y).sin() + 0.5 * (n.z * 2.3 + n.x * 1.9).sin();
            *p = (q.abs().powf(round) * q.signum() * half * (1.0 + 0.22 * rough * dent)).to_array();
        }
    }
    mesh.compute_smooth_normals();
    mesh
}

fn setup(
    mut commands: Commands,
    play: Res<crate::Play>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut water: ResMut<Course>,
    mut kit: ResMut<Kit>,
) {
    let world = &play.game.world;
    let Some(flume) = Flume::of(world) else { return };
    let lens = kit.lens(&mut materials);
    let mut paint = |hex: u32| kit.flat(&mut materials, hex);
    let timber = TIMBER.map(&mut paint);
    let stone = STONE.map(&mut paint);
    let crust = CRUST.map(&mut paint);
    let [legs, bed, iron] = [LEGS, BED, 0x3b3d3f].map(paint);
    let floor = world.height(BATH.x, BATH.y);
    let origin = BATH.extend(floor).xzy();
    let r = |k: i32, salt: u32| world.scatter(k, 3, 1800 + salt);

    let mut bag = Bag::default();
    let lie = flume.lie();
    let along = |z: f32, side: f32, up: f32| Transform::from_translation(flume.at(z, side, up) - origin).with_rotation(lie);
    for k in 0..flume.boards() as i32 {
        let mid = flume.board(k as usize);
        let gone = Flume::gone(k as usize);
        let of = |salt: u32| &timber[(r(k, salt) * 3.99) as usize];
        if !gone {
            bag.turned(of(1), Vec3::new(SIDE * 2.0, 0.035, PITCH - 0.012), along(mid, 0.0, -0.018));
        }
        for side in [-1.0, 1.0] {
            // The sides have lasted better than the floor. Where that went, most
            // of the board above it has gone with it.
            let (top, low) = if gone { (0.04, -0.13) } else { (0.125, -0.1) };
            let lie = along(mid, side * (SIDE + 0.012), (top + low) * 0.5) * Transform::from_rotation(Quat::from_rotation_x(0.006 * (r(k, 4) - 0.5)));
            bag.turned(of(2 + side as u32 % 2), Vec3::new(0.028, top - low, PITCH - 0.006), lie);
            // What the floor lies on.
            bag.turned(&legs, Vec3::new(0.04, 0.04, PITCH), along(mid, side * (SIDE - 0.03), -0.095));
        }
        // A strap across the top holds the sides together.
        if !gone && k % 2 == 0 {
            bag.turned(of(6), Vec3::new(SIDE * 2.0 + 0.1, 0.024, 0.06), along(mid - PITCH * 0.36, 0.0, 0.137));
        }
    }
    for ob in world.obstacles.iter().filter(|o| o.look == Look::Flume && o.tint == 2) {
        let yaw = Quat::from_rotation_y(ob.yaw);
        for side in [-1.0, 1.0] {
            let splay = Quat::from_rotation_z(side * 0.1);
            let at = ob.centre - origin + yaw * Vec3::X * side * (ob.half.x + 0.02);
            bag.turned(&legs, Vec3::new(0.06, ob.half.y * 2.0, 0.06), Transform::from_translation(at).with_rotation(yaw * splay));
        }
        bag.turned(&legs, Vec3::new(ob.half.x * 2.0 + 0.16, 0.05, 0.05), Transform::from_translation(ob.centre - origin + Vec3::Y * (ob.half.y - 0.03)).with_rotation(yaw));
    }

    // One long stone to sit on, and smaller ones to hold it up.
    for (k, ob) in world.obstacles.iter().filter(|o| o.look == Look::Kerb).enumerate() {
        let k = k as i32;
        let lie = Transform::from_translation(ob.centre - origin).with_rotation(Quat::from_rotation_y(ob.yaw));
        let top = ob.half.y;
        let of = |salt: u32| &stone[(r(k, salt) * 3.99) as usize];
        bag.add(of(10), boulder(Vec3::new(ob.half.x + 0.03, 0.095, ob.half.z + 0.035), 0.12), lie * Transform::from_xyz(0.0, top - 0.095, 0.0).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.06 * (r(k, 11) - 0.5), 0.0, 0.03 * (r(k, 12) - 0.5))));
        for n in 0..3 {
            let x = (n as f32 - 1.0) * ob.half.x * 0.68 + 0.06 * (r(k, 13 + n) - 0.5);
            let tall = 0.15 + 0.03 * r(k, 16 + n);
            bag.add(of(19 + n), boulder(Vec3::new(ob.half.x * 0.36, tall, ob.half.z * (0.92 + 0.12 * r(k, 22 + n))), 0.35), lie * Transform::from_xyz(x, top - 0.31, 0.0));
        }
    }
    bag.round(&bed, INSIDE + 0.1, 0.1, Transform::from_xyz(0.0, FLOOR - 0.05, 0.0));
    for k in 0..26 {
        let at = Vec2::from_angle(r(k, 30) * TAU) * (INSIDE - 0.12) * r(k, 31).sqrt();
        let half = 0.05 + 0.07 * r(k, 32);
        bag.add(&stone[(r(k, 33) * 3.99) as usize], boulder(Vec3::new(half, 0.022, half * 0.8), 0.6), Transform::from_xyz(at.x, FLOOR + 0.01, at.y).with_rotation(Quat::from_rotation_y(r(k, 34) * TAU)));
    }
    // Where it comes out: stones it has painted, round the head of the flume.
    let up = (EYE - BATH).normalize();
    for k in 0..24 {
        // A back row of big ones, and what has come off them lying about.
        let big = k < 7;
        let round = if big { (k as f32 / 6.0 - 0.5) * 3.2 } else { (r(k, 45) - 0.5) * 4.6 };
        let off = if big { 0.52 + 0.12 * r(k, 40) } else { 0.35 + 0.75 * r(k, 40) };
        let at = EYE + Vec2::from_angle(round).rotate(up) * off;
        let size = if big { 0.24 + 0.16 * r(k, 41) } else { 0.05 + 0.1 * r(k, 41) * r(k, 46) };
        let half = Vec3::new(size, size * (0.6 + 0.35 * r(k, 42)), size * (0.7 + 0.3 * r(k, 43)));
        // The nearer the water, the more of what is in it has stayed on them.
        let of = if off < 0.58 || k % 5 == 0 { &crust[k as usize % 3] } else { &stone[k as usize % 4] };
        let ground = world.height(at.x, at.y) - floor;
        let turn = Quat::from_euler(EulerRot::YXZ, r(k, 44) * TAU, 0.5 * (r(k, 47) - 0.5), 0.5 * (r(k, 48) - 0.5));
        bag.add(of, boulder(half, 1.0), Transform::from_translation((at - BATH).extend(ground + half.y * 0.25).xzy()).with_rotation(turn));
    }
    // A lantern on a crook beside the spout, where nobody sits.
    let post = Vec2::from_angle(0.27).rotate(up);
    let (foot, over) = ((post * 1.5).extend(0.0).xzy(), post * -0.42);
    let turn = Quat::from_rotation_y(over.x.atan2(over.y));
    bag.round(&iron, 0.018, 1.9, Transform::from_translation(foot + Vec3::Y * 0.95));
    bag.turned(&iron, Vec3::new(0.024, 0.024, 0.44), Transform::from_translation(foot + over.extend(0.0).xzy() * 0.5 + Vec3::Y * 1.89).with_rotation(turn));
    let hung = foot + over.extend(0.0).xzy() + Vec3::Y * 1.66;
    bag.round(&iron, 0.006, 0.14, Transform::from_translation(hung + Vec3::Y * 0.16));
    bag.round(&iron, 0.075, 0.025, Transform::from_translation(hung + Vec3::Y * 0.09));
    bag.round(&lens, 0.05, 0.15, Transform::from_translation(hung));
    bag.round(&iron, 0.065, 0.02, Transform::from_translation(hung - Vec3::Y * 0.085));
    let root = commands.spawn((Transform::from_translation(origin), Visibility::Visible)).id();
    bag.spawn(&mut commands, &mut meshes, root);
    commands.spawn((NightLight(60_000.0), PointLight { color: Color::srgb(1.0, 0.74, 0.44), intensity: 0.0, range: 9.0, shadows_enabled: false, ..default() }, Transform::from_translation(hung - Vec3::Y * 0.2), ChildOf(root)));

    let glints = images.add(glints());
    let wet = |hex: u32, alpha: f32| StandardMaterial {
        base_color: crate::scene::srgb(hex).with_alpha(alpha),
        base_color_texture: Some(glints.clone()),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.12,
        reflectance: 0.45,
        cull_mode: None,
        double_sided: true,
        ..default()
    };
    water.paints = [materials.add(wet(0xb9e3df, 0.8)), materials.add(wet(0x7cc9bf, 0.86))];
    water.stream = meshes.add(ribbon(&course(world, &flume, 0.5, 0.0), origin, Vec3::X));
    commands.spawn((Mesh3d(water.stream.clone()), MeshMaterial3d(water.paints[0].clone()), Transform::from_translation(origin), bevy::camera::visibility::NoFrustumCulling, NotShadowCaster));
    let pool = meshes.add(Circle::new(1.0).mesh().resolution(40).build().rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)));
    commands.spawn((Pool, Mesh3d(pool.clone()), MeshMaterial3d(water.paints[1].clone()), Transform::from_translation(origin).with_scale(Vec3::new(INSIDE + 0.09, 1.0, INSIDE + 0.09)), Visibility::Hidden, NotShadowCaster));
    // Wet ground has no edge to it.
    let soft = images.add(crate::hearth_view::wisp());
    let mud = materials.add(StandardMaterial { base_color: crate::scene::srgb(0x1d1810).with_alpha(0.85), base_color_texture: Some(soft), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.6, reflectance: 0.2, ..default() });
    commands.spawn((Puddle, Mesh3d(pool), MeshMaterial3d(mud), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster));

}

type Still<'w, 's, T, N> = Option<Single<'w, 's, (&'static mut Transform, &'static mut Visibility), (With<T>, Without<N>)>>;

fn flow(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut water: ResMut<Course>,
    eye: Single<&Transform, (With<crate::MainCam>, Without<Pool>, Without<Puddle>)>,
    pool: Still<Pool, Puddle>,
    puddle: Still<Puddle, Pool>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let game = &play.game;
    let Some(flume) = game.simmer.flume else { return };
    let (world, now) = (&game.world, (game.simmer.run, game.simmer.fill));
    let floor = world.height(BATH.x, BATH.y);
    if water.drawn.is_none_or(|was| (was.0 - now.0).abs() > 0.004 || (was.1 - now.1).abs() > 0.004) {
        water.drawn = Some(now);
        let origin = BATH.extend(floor).xzy();
        let side = flume.lie() * Vec3::X;
        let _ = meshes.insert(&water.stream, ribbon(&course(world, &flume, now.0, now.1), origin, side));
        if let Some(mut pool) = pool {
            pool.0.translation.y = floor + top(now.1);
            pool.1.set_if_neq(if now.1 > 0.01 { Visibility::Visible } else { Visibility::Hidden });
        }
        if let Some(mut puddle) = puddle {
            let spilt = lands(world, &flume, now.0, now.1).filter(|_| now.0 < flume.long - 0.02);
            puddle.1.set_if_neq(if spilt.is_some() { Visibility::Visible } else { Visibility::Hidden });
            if let Some(at) = spilt {
                // Longer the way it runs off.
                let n = Vec3::new(world.height(at.x - 0.3, at.z) - world.height(at.x + 0.3, at.z), 0.6, world.height(at.x, at.z - 0.3) - world.height(at.x, at.z + 0.3)).normalize();
                let off = n.with_y(0.0).normalize_or(Vec3::X);
                let turn = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(off.x.atan2(off.z));
                *puddle.0 = Transform::from_translation(at + off * 0.4 + n * 0.03 - Vec3::Y * 0.3 * (off.dot(n) / n.y)).with_rotation(turn).with_scale(Vec3::new(0.75, 1.0, 1.3));
            }
        }
    }
    if eye.translation.xz().distance(BATH) > FAR {
        return;
    }
    if !(play.paused || play.waiting) {
        water.clock += play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1);
    }
    let t = water.clock;
    if let Some(m) = materials.get_mut(&water.paints[0]) {
        m.uv_transform = Affine2::from_translation(Vec2::new(0.02 * (t * 3.0).sin(), -(t * SPEED).fract()));
    }
    if let Some(m) = materials.get_mut(&water.paints[1]) {
        m.uv_transform = Affine2::from_scale_angle_translation(Vec2::splat(1.4), 0.6, Vec2::new((t * 0.03).fract(), 0.04 * (t * 0.7).sin()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_goes_down_the_flume_and_falls_where_there_is_no_floor() {
        let world = World::new(42);
        let flume = Flume::of(&world).unwrap();
        let [first, second, ..] = flume.holes();
        let ends = |run: f32| *course(&world, &flume, run, 0.0).last().unwrap();
        let (hole, bath) = (ends(first), ends(flume.long));
        assert!((hole.y - world.height(hole.x, hole.z)).abs() < 0.15, "{hole}");
        assert!(bath.xz().distance(BATH) < INSIDE && bath.y < flume.at(flume.long, 0.0, 0.0).y - 0.2, "{bath}");
        // On its way to the next it is still in the flume.
        assert!(lands(&world, &flume, (first + second) * 0.5, 0.0).is_none());
        for run in [first, flume.long] {
            assert!(course(&world, &flume, run, 0.0).windows(2).all(|p| p[1].y < p[0].y), "uphill");
        }
    }
}
