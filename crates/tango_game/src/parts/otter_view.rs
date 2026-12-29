// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The otters as you see them, and the kelp they lie in: a dark wet body
//! low in the water, a pale round head at one end of it and two feet
//! sticking up at the other. What each is doing comes from the game; how
//! it goes from one thing to the next is worked out here.

use crate::rest::{Settle, in_detail, unseen};
use crate::scene::srgb;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use tango_core::otters::Doing;

#[derive(Component)]
pub struct Floating {
    which: usize,
    clock: f32,
    /// 0 flat on its back .. 1 upright, head and shoulders out.
    up: f32,
    /// 0 on top .. 1 well under.
    under: f32,
    /// How far round it has rolled.
    roll: f32,
    was: Doing,
    /// Seconds since it last went through the surface.
    ring: f32,
}

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    /// Everything that rolls over together.
    All,
    Torso,
    Head,
    Paw(f32),
    Foot(f32),
    Urchin,
    Pup,
}

/// The ring left on the water where one went through it.
#[derive(Component)]
pub struct Ring(usize);

#[derive(Component)]
pub struct Weed(f32, Vec3);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (pose, sway, rings.after(pose)).in_set(crate::Stage::Show));
}

/// One mat of bull kelp: long blades lying on the water all more or less
/// the way the tide left them, crossing over each other.
fn mat(radius: f32, salt: u32) -> Mesh {
    let mut seed = salt.wrapping_mul(7919).wrapping_add(17);
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.0
    };
    let (mut at, mut normals, mut colours, mut index) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let blades = (radius * radius * 24.0) as u32;
    let set = random() * 0.8 - 0.4;
    for blade in 0..blades {
        let out = radius * random().sqrt();
        let round = random() * std::f32::consts::TAU;
        let mut p = Vec2::new(out * round.cos(), out * round.sin() * 0.72);
        let mut way = set + (random() - 0.5) * 1.5;
        let bend = (random() - 0.5) * 0.7;
        let wide = 0.035 + 0.055 * random();
        let step = 0.16 + 0.12 * random();
        let y = 0.008 + 0.028 * (blade as f32 / blades as f32);
        let tone = 0.55 + 0.6 * random();
        let hue = random();
        let colour = [(0.062 + 0.035 * hue) * tone, (0.036 + 0.014 * hue) * tone, 0.007 * tone, 1.0];
        let from = at.len() as u32;
        const JOINTS: u32 = 6;
        for k in 0..=JOINTS {
            let f = k as f32 / JOINTS as f32;
            let along = Vec2::new(way.cos(), way.sin());
            let half = wide * (1.0 - (2.0 * f - 0.85).abs().powi(3)).max(0.12);
            let across = Vec2::new(-along.y, along.x) * half;
            // A ruffle, so the light catches one edge and then the other.
            let lift = 0.012 * (k as f32 * 2.1 + blade as f32).sin();
            for (side, rise) in [(-1.0, -lift), (1.0, lift)] {
                let e = p + across * side;
                at.push([e.x, y + rise, e.y]);
                normals.push(Vec3::new(-across.x * lift * 160.0, 1.0, -across.y * lift * 160.0).normalize().to_array());
                colours.push(colour);
            }
            p += along * step;
            way += bend * 0.4;
        }
        for k in 0..JOINTS {
            let a = from + k * 2;
            index.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(index))
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(raft) = &play.game.otters else { return };
    let mut paint = |hex: u32, rough: f32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, ..default() });
    // Wet fur has a shine on it; the head stays dry.
    let (coat, belly, pale, cream) = (paint(0x2c1d15, 0.34), paint(0x463023, 0.42), paint(0xcdb591, 0.85), paint(0xefe2c8, 0.85));
    let (dark, fluff, shell, bulb) = (paint(0x1c1512, 0.3), paint(0xb08a5c, 1.0), paint(0x6a3560, 0.6), paint(0x5c3f16, 0.3));
    let foam = materials.add(StandardMaterial { base_color: srgb(0xeaf4f7).with_alpha(0.6), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.6, ..default() });
    let weed = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.6, reflectance: 0.12, double_sided: true, cull_mode: None, ..default() });
    let ball = meshes.add(Sphere::new(1.0));
    let hoop = meshes.add(Torus::new(0.93, 1.0));
    let whisker = meshes.add(Cuboid::new(0.075, 0.0022, 0.0022));

    for (n, (at, radius)) in raft.cove.kelp.iter().enumerate() {
        let place = Vec3::new(at.x, raft.cove.level, at.y);
        let id = commands.spawn((Weed(n as f32, place), Mesh3d(meshes.add(mat(*radius, n as u32 + 1))), MeshMaterial3d(weed.clone()), Transform::from_translation(place), Visibility::Visible)).id();
        // The floats at the head of each stalk, just breaking the surface.
        for k in 0..(radius * 5.0) as u32 {
            let (a, r) = (k as f32 * 2.4 + n as f32, radius * (0.25 + 0.65 * ((k * 37 % 11) as f32 / 11.0)));
            let tf = Transform::from_xyz(r * a.cos(), 0.02, 0.72 * r * a.sin()).with_scale(Vec3::new(0.045, 0.036, 0.045));
            let float = commands.spawn((Mesh3d(ball.clone()), MeshMaterial3d(bulb.clone()), tf)).id();
            commands.entity(id).add_child(float);
        }
    }

    for (which, o) in raft.all.iter().enumerate() {
        let root = commands
            .spawn((Floating { which, clock: which as f32 * 1.7, up: 0.0, under: 0.0, roll: 0.0, was: o.doing, ring: 9.0 }, Transform::from_translation(raft.at(which)).with_scale(Vec3::splat(o.size)), Visibility::Visible))
            .id();
        commands.spawn((Ring(which), Mesh3d(hoop.clone()), MeshMaterial3d(foam.clone()), Transform::from_scale(Vec3::ZERO), Visibility::Hidden));
        let bone = |commands: &mut Commands, on: Entity, part: Part| {
            let id = commands.spawn((part, Transform::IDENTITY, Visibility::Inherited)).id();
            commands.entity(on).add_child(id);
            id
        };
        let lump = |commands: &mut Commands, on: Entity, material: &Handle<StandardMaterial>, at: [f32; 3], size: [f32; 3], tip: f32| {
            let tf = Transform::from_translation(at.into()).with_scale(size.into()).with_rotation(Quat::from_rotation_x(tip));
            let id = commands.spawn((Mesh3d(ball.clone()), MeshMaterial3d(material.clone()), tf)).id();
            commands.entity(on).add_child(id);
        };
        let c = &mut commands;
        let all = bone(c, root, Part::All);
        // On its back, head to -Z: the chest is what shows.
        let torso = bone(c, all, Part::Torso);
        lump(c, torso, &coat, [0.0, -0.02, 0.02], [0.175, 0.15, 0.47], 0.0);
        lump(c, torso, &belly, [0.0, 0.035, -0.03], [0.14, 0.12, 0.38], 0.0);
        lump(c, torso, &coat, [0.0, 0.0, -0.36], [0.125, 0.12, 0.16], 0.0);
        lump(c, torso, &coat, [0.0, -0.03, 0.56], [0.055, 0.03, 0.2], 0.1);
        for side in [-1.0, 1.0] {
            let foot = bone(c, torso, Part::Foot(side));
            lump(c, foot, &dark, [0.0, 0.07, 0.03], [0.062, 0.1, 0.02], 0.5);
            let paw = bone(c, all, Part::Paw(side));
            lump(c, paw, &coat, [side * 0.035, -0.03, 0.02], [0.04, 0.05, 0.075], 0.4);
            lump(c, paw, &dark, [0.0, 0.02, -0.035], [0.034, 0.03, 0.042], 0.0);
        }
        // The face looks along -Z of its own bone.
        let head = bone(c, all, Part::Head);
        lump(c, head, &pale, [0.0, 0.0, 0.0], [0.13, 0.118, 0.125], 0.0);
        lump(c, head, &belly, [0.0, 0.035, 0.05], [0.118, 0.095, 0.095], 0.0);
        lump(c, head, &dark, [0.0, 0.004, -0.158], [0.032, 0.023, 0.018], 0.0);
        for side in [-1.0, 1.0] {
            lump(c, head, &cream, [side * 0.036, -0.03, -0.115], [0.05, 0.042, 0.042], 0.0);
            lump(c, head, &dark, [side * 0.062, 0.035, -0.1], [0.0185, 0.021, 0.0165], 0.0);
            lump(c, head, &cream, [side * 0.066, 0.043, -0.1135], [0.005, 0.005, 0.005], 0.0);
            lump(c, head, &belly, [side * 0.112, 0.045, 0.012], [0.026, 0.028, 0.016], 0.0);
            for k in 0..3 {
                let droop = -0.35 + 0.22 * k as f32;
                let tf = Transform::from_xyz(side * 0.105, -0.045 + 0.014 * k as f32, -0.125).with_rotation(Quat::from_rotation_z(side * droop) * Quat::from_rotation_y(side * 0.35));
                let id = c.spawn((Mesh3d(whisker.clone()), MeshMaterial3d(cream.clone()), tf)).id();
                c.entity(head).add_child(id);
            }
        }
        let urchin = bone(c, all, Part::Urchin);
        lump(c, urchin, &shell, [0.0; 3], [0.045, 0.036, 0.045], 0.0);
        for k in 0..14 {
            let (a, b) = (k as f32 * 2.4, 1.0 - 2.0 * (k as f32 + 0.5) / 14.0);
            let out = Vec3::new(a.cos() * (1.0 - b * b).sqrt(), b, a.sin() * (1.0 - b * b).sqrt());
            let tf = Transform::from_translation(out * 0.05).with_rotation(Quat::from_rotation_arc(Vec3::Y, out)).with_scale(Vec3::new(0.005, 0.026, 0.005));
            let id = c.spawn((Mesh3d(ball.clone()), MeshMaterial3d(shell.clone()), tf)).id();
            c.entity(urchin).add_child(id);
        }
        if o.pup {
            let pup = bone(c, all, Part::Pup);
            lump(c, pup, &fluff, [0.0, 0.0, 0.0], [0.09, 0.075, 0.17], 0.0);
            lump(c, pup, &fluff, [0.0, 0.05, -0.17], [0.072, 0.066, 0.068], 0.0);
            lump(c, pup, &cream, [0.0, 0.045, -0.228], [0.036, 0.028, 0.024], 0.0);
            lump(c, pup, &dark, [0.0, 0.058, -0.25], [0.014, 0.011, 0.009], 0.0);
            for side in [-1.0, 1.0] {
                lump(c, pup, &dark, [side * 0.036, 0.075, -0.223], [0.01, 0.012, 0.01], 0.0);
            }
        }
    }
}

fn pose(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut roots: Query<(&mut Floating, &mut Transform, &Children)>,
    mut parts: Query<(&Part, &mut Transform, Option<&Children>), Without<Floating>>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Floating>, Without<Part>)>,
) {
    let Some(raft) = &play.game.otters else { return };
    let frozen = play.paused || play.waiting;
    let dt = if frozen { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    for (mut f, mut root, children) in &mut roots {
        let Some(o) = raft.all.get(f.which) else { continue };
        let at = raft.at(f.which);
        let near = in_detail(cam.0, cam.1, at, 1.2 * o.size);
        f.clock += dt;
        let t = f.clock;
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        if (f.was == Doing::Diving) != (o.doing == Doing::Diving) {
            f.ring = 0.0;
        }
        f.was = o.doing;
        f.ring += dt;
        f.up += ((o.doing == Doing::Watching) as u8 as f32 - f.up) * ease(4.0);
        f.under += ((o.doing == Doing::Diving) as u8 as f32 - f.under) * ease(if o.doing == Doing::Diving { 2.6 } else { 5.0 });
        // Round and round, and then on round to the right way up.
        if o.doing == Doing::Rolling {
            f.roll += 5.2 * dt * if o.pup { 0.0 } else { 1.0 };
        } else {
            let left = (-f.roll).rem_euclid(std::f32::consts::TAU);
            f.roll += left * ease(5.0);
        }
        let bob = 0.018 * (t * 1.3).sin() - 0.75 * f.under;
        // Down it goes nose first, and comes up nose first too.
        let tip = Quat::from_rotation_x(if o.doing == Doing::Diving { -1.1 } else { 0.8 } * f.under * (1.0 - f.under).max(0.0) * 3.0);
        let to = Transform { translation: at + Vec3::Y * bob, rotation: Quat::from_rotation_y(-o.heading) * tip, scale: Vec3::splat(if f.under > 0.93 { 0.0 } else { o.size }) };
        root.settle_within(to, if near { 0.0 } else { unseen(cam.0, cam.1, at) });
        if !near {
            continue;
        }
        let (up, roll) = (f.up, f.roll);
        let eating = o.doing == Doing::Eating;
        let chew = if eating { (t * 7.0).sin() } else { 0.0 };
        // Lying back it looks down its own chest; upright it looks at you.
        let lying = Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_x(0.55 + if eating { -0.25 + 0.06 * chew } else { 0.05 * (t * 0.6).sin() }) * Quat::from_rotation_y(0.35 * (t * 0.37 + f.which as f32).sin());
        let facing = Quat::from_rotation_z(0.16 * (t * 0.9).sin());
        let put = |part: Part, tf: &mut Transform| match part {
            Part::All => tf.rotation = Quat::from_rotation_z(roll),
            Part::Torso => {
                tf.translation = Vec3::new(0.0, -0.25 * up, 0.02 * up);
                tf.rotation = Quat::from_rotation_x(1.45 * up);
            }
            Part::Head => {
                tf.translation = Vec3::new(0.0, 0.075, -0.5).lerp(Vec3::new(0.0, 0.27 + 0.02 * (t * 1.7).sin(), -0.03), up);
                tf.rotation = lying.slerp(facing, up);
            }
            Part::Paw(side) => {
                let rest = Vec3::new(side * 0.062, 0.155, -0.23);
                let mouth = Vec3::new(side * 0.045, 0.2, -0.335 + 0.02 * chew);
                // Upright, they hang in front like somebody waiting to be asked.
                let hung = Vec3::new(side * 0.055, 0.06, -0.15);
                tf.translation = if eating { mouth } else { rest }.lerp(hung, up);
                tf.rotation = Quat::from_rotation_x(-0.9 * up);
            }
            Part::Foot(side) => {
                tf.translation = Vec3::new(side * 0.085, 0.03, 0.42);
                let kick = if o.doing == Doing::Swimming { 0.5 * (t * 9.0 + side * 1.5).sin() } else { 0.08 * (t * 0.8 + side).sin() };
                tf.rotation = Quat::from_rotation_x(kick) * Quat::from_rotation_z(side * -0.25);
            }
            Part::Urchin => {
                tf.translation = Vec3::new(0.0, 0.215, -0.345 + 0.02 * chew);
                tf.rotation = Quat::from_rotation_y(t * 0.8);
                tf.scale = Vec3::splat(eating as u8 as f32);
            }
            Part::Pup => {
                tf.translation = Vec3::new(0.0, 0.2, 0.06);
                tf.rotation = Quat::from_rotation_y(0.12 * (t * 0.5).sin()) * Quat::from_rotation_x(0.06 * (t * 0.9).sin());
            }
        };
        let mut below: Vec<Entity> = children.iter().collect();
        while let Some(id) = below.pop() {
            let Ok((part, mut now, kids)) = parts.get_mut(id) else { continue };
            let mut tf = *now;
            put(*part, &mut tf);
            now.settle(tf);
            below.extend(kids.into_iter().flat_map(|k| k.iter()));
        }
    }
}

/// A ring opens where one of them went through the surface.
fn rings(play: Res<crate::Play>, otters: Query<&Floating>, mut rings: Query<(&Ring, &mut Transform, &mut Visibility)>) {
    let Some(raft) = &play.game.otters else { return };
    for (ring, mut tf, mut shown) in &mut rings {
        let Some(f) = otters.iter().find(|f| f.which == ring.0) else { continue };
        let open = f.ring < 1.6;
        let want = if open { Visibility::Visible } else { Visibility::Hidden };
        if *shown != want {
            *shown = want;
        }
        if open {
            let wide = 0.2 + 0.75 * f.ring;
            // Thinner as it goes, until there is nothing of it.
            *tf = Transform::from_translation(raft.at(ring.0) + Vec3::Y * 0.012).with_scale(Vec3::new(wide, 0.35 * (1.0 - f.ring / 1.6), wide));
        }
    }
}

/// The weed breathes with the swell.
fn sway(play: Res<crate::Play>, mut weed: Query<(&Weed, &mut Transform)>, cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Weed>)>) {
    let t = (play.game.clock / tango_core::game::TIME_RATE % 6000.0) as f32;
    for (w, mut tf) in &mut weed {
        let slack = if in_detail(cam.0, cam.1, w.1, 3.0) { 0.0 } else { 0.2 };
        let (x, z) = ((t * 0.45 + w.0).sin() * 0.09, (t * 0.6 + w.0 * 1.7).sin() * 0.12);
        let mat = Vec3::new(w.1.x, play.game.world.tide(), w.1.z);
        let to = Transform::from_translation(mat + Vec3::new(x, 0.006 * (t * 1.1 + w.0).sin(), z)).with_rotation(Quat::from_rotation_y(0.03 * (t * 0.3 + w.0).sin()));
        tf.settle_within(to, slack);
    }
}
