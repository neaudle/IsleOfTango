// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sorrel's sheep as you see them: a few round masses of wool on four dark
//! legs, a dark face that goes down to the grass and comes up to look at
//! whatever is coming, and a smudge of her red on every rump. Posed each
//! frame from what the game says each one is doing.

use crate::scene::srgb;
use crate::rest::{Settle, in_detail, unseen};
use bevy::prelude::*;
use tango_core::flock::Doing;

#[derive(Component)]
pub struct Woolly {
    which: usize,
    /// Head: how far down (0 up .. 1 in the grass), and turned to one side.
    head: Vec2,
    /// 0 standing .. 1 folded up on the ground.
    down: f32,
    clock: f32,
}

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    Body,
    Neck,
    Leg(usize),
    Tail,
}

const HIP: [Vec3; 4] = [Vec3::new(-0.15, 0.4, -0.27), Vec3::new(0.15, 0.4, -0.27), Vec3::new(-0.15, 0.4, 0.3), Vec3::new(0.15, 0.4, 0.3)];
const NECK: Vec3 = Vec3::new(0.0, 0.6, -0.4);

fn paint(materials: &mut Assets<StandardMaterial>, hex: u32, rough: f32, metal: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic: metal, ..default() })
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync.in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(flock) = &play.game.flock else {
        return;
    };
    let cream = paint(&mut materials, 0xe9e2cf, 1.0, 0.0);
    let milk = paint(&mut materials, 0xf3efe4, 1.0, 0.0);
    let peat = paint(&mut materials, 0x4d4037, 1.0, 0.0);
    let dark = paint(&mut materials, 0x25201d, 0.8, 0.0);
    let raddle = paint(&mut materials, 0xa63a2c, 0.95, 0.0);
    let brass = paint(&mut materials, 0xc9a23a, 0.4, 0.8);
    let eye = paint(&mut materials, 0xd9b45a, 0.3, 0.0);
    let ball = meshes.add(Sphere::new(1.0));
    let shank = meshes.add(Capsule3d::new(0.034, 0.3));
    let muzzle = meshes.add(Capsule3d::new(0.075, 0.13));
    for (which, s) in flock.sheep.iter().enumerate() {
        let wool = if s.bold { &peat } else if s.size < 0.7 { &milk } else { &cream };
        let root = commands
            .spawn((Woolly { which, head: Vec2::ZERO, down: 0.0, clock: which as f32 * 2.3 }, Transform::from_translation(s.pos).with_scale(Vec3::splat(s.size)), Visibility::Visible))
            .id();
        let bone = |commands: &mut Commands, part: Part, at: Vec3| {
            let id = commands.spawn((part, Transform::from_translation(at), Visibility::Inherited)).id();
            commands.entity(root).add_child(id);
            id
        };
        let lump = |commands: &mut Commands, on: Entity, mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, at: Transform| {
            let id = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), at)).id();
            commands.entity(on).add_child(id);
        };
        let blob = |x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32| Transform::from_xyz(x, y, z).with_scale(Vec3::new(sx, sy, sz));
        // The fleece: a barrel, a hump over the shoulders, a rump.
        let body = bone(&mut commands, Part::Body, Vec3::ZERO);
        lump(&mut commands, body, &ball, wool, blob(0.0, 0.55, 0.0, 0.3, 0.27, 0.46));
        lump(&mut commands, body, &ball, wool, blob(0.0, 0.63, -0.26, 0.24, 0.22, 0.22));
        lump(&mut commands, body, &ball, wool, blob(0.0, 0.6, 0.27, 0.27, 0.24, 0.24));
        // Sorrel's mark.
        lump(&mut commands, body, &ball, &raddle, blob(0.07, 0.8, 0.3, 0.11, 0.045, 0.12));
        let tail = bone(&mut commands, Part::Tail, Vec3::new(0.0, 0.62, 0.49));
        commands.entity(tail).insert(ChildOf(body));
        lump(&mut commands, tail, &ball, wool, blob(0.0, -0.07, 0.02, 0.055, 0.1, 0.055));
        // Neck and head hang off the shoulders.
        let neck = bone(&mut commands, Part::Neck, NECK);
        commands.entity(neck).insert(ChildOf(body));
        lump(&mut commands, neck, &ball, wool, blob(0.0, 0.08, -0.1, 0.13, 0.15, 0.17));
        lump(&mut commands, neck, &muzzle, &dark, Transform::from_xyz(0.0, 0.1, -0.3).with_rotation(Quat::from_rotation_x(-1.15)));
        lump(&mut commands, neck, &ball, wool, blob(0.0, 0.2, -0.2, 0.1, 0.075, 0.1));
        for side in [-1.0, 1.0] {
            lump(&mut commands, neck, &ball, &dark, Transform::from_xyz(side * 0.125, 0.15, -0.2).with_rotation(Quat::from_rotation_z(side * -0.5)).with_scale(Vec3::new(0.085, 0.022, 0.04)));
            lump(&mut commands, neck, &ball, &eye, blob(side * 0.068, 0.14, -0.3, 0.016, 0.02, 0.02));
        }
        if s.bold {
            lump(&mut commands, neck, &ball, &brass, blob(0.0, -0.09, -0.16, 0.045, 0.055, 0.045));
            lump(&mut commands, neck, &ball, &raddle, blob(0.0, -0.01, -0.13, 0.135, 0.03, 0.15));
        }
        for (i, hip) in HIP.iter().enumerate() {
            let leg = bone(&mut commands, Part::Leg(i), *hip);
            commands.entity(leg).insert(ChildOf(body));
            lump(&mut commands, leg, &shank, &dark, Transform::from_xyz(0.0, -0.2, 0.0));
        }
    }
}

pub fn sync(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut roots: Query<(&mut Woolly, &mut Transform, &Children)>,
    mut parts: Query<(&Part, &mut Transform, Option<&Children>), Without<Woolly>>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Woolly>, Without<Part>)>,
) {
    let everybody = play.cam == crate::CamMode::Cinema || play.shot.is_some();
    let Some(flock) = &play.game.flock else {
        return;
    };
    let frozen = play.paused || play.waiting;
    let dt = if frozen { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    for (mut w, mut root, children) in &mut roots {
        let Some(s) = flock.sheep.get(w.which) else {
            continue;
        };
        w.clock += dt;
        let t = w.clock;
        // Stand square to the slope, mostly.
        let n = play.game.world.normal(s.pos.x, s.pos.z);
        let lean = Quat::from_rotation_arc(Vec3::Y, Vec3::Y.lerp(n, 0.75).normalize());
        let scale = root.scale;
        let near = everybody || in_detail(cam.0, cam.1, s.pos, s.size);
        let to = Transform { translation: s.pos, rotation: lean * Quat::from_rotation_y(-s.heading), scale };
        root.settle_within(to, if near { 0.0 } else { unseen(cam.0, cam.1, s.pos) });
        // A flock on the far hill is seen to move, not to chew.
        if !near {
            continue;
        }
        let lying = s.doing == Doing::Lying;
        let ease = |rate: f32| if frozen { 1.0 } else { 1.0 - (-rate * dt).exp() };
        w.down += ((lying as u8 as f32) - w.down) * ease(2.5);
        // Head: down to graze with a nibble in it, level to walk, up to look.
        let (pitch, yaw) = match s.doing {
            Doing::Grazing => (0.92 + 0.05 * (t * 5.0).sin(), 0.25 * (t * 0.4 + w.which as f32).sin()),
            Doing::Lying => (0.1, 0.0),
            Doing::Standing | Doing::Following => (-0.25, 0.0),
            Doing::Walking => (0.12, 0.0),
            Doing::Running => (-0.1, 0.0),
        };
        let yaw = match s.gaze.filter(|_| !matches!(s.doing, Doing::Grazing | Doing::Running)) {
            Some(at) => {
                let d = Quat::from_rotation_y(s.heading) * (at - s.pos);
                d.x.atan2(-d.z).clamp(-1.3, 1.3)
            }
            None => yaw,
        };
        let k = ease(if s.doing == Doing::Grazing { 3.0 } else { 7.0 });
        w.head = w.head.lerp(Vec2::new(pitch, yaw), k);
        // Legs go with the ground covered; a run has a bound in it.
        let pace = (s.speed / 1.2).min(1.0);
        let running = ((s.speed - 1.6) / 1.5).clamp(0.0, 1.0);
        let phase = s.stride / s.size * 5.2;
        let bound = running * 0.05 * (phase * 2.0).sin().abs();
        let (head, down) = (w.head, w.down);
        let pose = |part: &Part, tf: &mut Transform| match *part {
            Part::Body => {
                tf.translation = Vec3::new(0.0, bound - 0.3 * down, 0.0);
                tf.rotation = Quat::from_rotation_x(running * 0.06 * (phase * 2.0).sin());
            }
            Part::Neck => {
                tf.rotation = Quat::from_rotation_y(-head.y) * Quat::from_rotation_x(-head.x * 1.25 + 0.25 * down);
            }
            Part::Leg(i) => {
                // Diagonal pairs at a walk, front and back pairs at a run.
                let turn = match (running > 0.5, i) {
                    (true, 0 | 1) => 0.0,
                    (true, _) => 2.2,
                    (false, 0 | 3) => 0.0,
                    (false, _) => std::f32::consts::PI,
                };
                let swing = (0.45 + 0.35 * running) * pace * (phase + turn).sin();
                tf.rotation = Quat::from_rotation_x(swing);
                tf.scale = Vec3::new(1.0, 1.0 - 0.95 * down, 1.0);
            }
            Part::Tail => {
                let wag = if s.size < 0.7 && s.speed > 0.3 || s.doing == Doing::Following { 0.6 * (t * 16.0).sin() } else { 0.08 * (t * 1.3).sin() };
                tf.rotation = Quat::from_rotation_z(wag);
            }
        };
        // The body, and what hangs off it.
        let mut below: Vec<Entity> = Vec::new();
        for child in children.iter() {
            if let Ok((part, mut at, kids)) = parts.get_mut(child) {
                let mut tf = *at;
                pose(part, &mut tf);
                at.settle(tf);
                if let Some(kids) = kids {
                    below.extend(kids.iter());
                }
            }
        }
        for child in below {
            if let Ok((part, mut at, _)) = parts.get_mut(child) {
                let mut tf = *at;
                pose(part, &mut tf);
                at.settle(tf);
            }
        }
    }
}
