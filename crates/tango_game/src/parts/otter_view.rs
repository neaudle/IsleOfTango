// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The otters as you see them, and the kelp they lie in: a long body low in
//! the water with the wet standing in its fur, a pale round head at one end
//! of it and two webbed feet sticking up at the other. What each is doing
//! comes from the game; how it goes from one thing to the next is worked out
//! here.

use crate::faces::sculpt::{Rgb, Skin, ball, carve, ease, hex, join, lock, taper, tuft};
use crate::rest::{Settle, in_detail, unseen};
use crate::scene::srgb;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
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
    /// Its eyes: 0 open .. 1 shut.
    shut: f32,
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
    /// Both at once: they shut when it dozes.
    Eyes,
    /// From the shoulder to the paw.
    Arm(f32),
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

/// One mat of bull kelp: floats just breaking the surface, and from each a
/// head of long straps combed out the way the tide is going.
fn mat(radius: f32, salt: u32) -> Skin {
    let mut seed = salt.wrapping_mul(7919).wrapping_add(17);
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.0
    };
    let mut skin = Skin::default();
    let (dark, gold, bulb) = (hex(0x2b2711), hex(0x5e4f1e), hex(0x4d3b1a));
    let plants = (radius * radius * 2.4) as u32;
    let set = 0.25 + (random() - 0.5) * 0.3;
    const JOINTS: u32 = 16;
    for plant in 0..plants {
        let (out, round) = (radius * random().sqrt(), random() * TAU);
        let root = Vec2::new(out * round.cos() - 0.7, out * round.sin() * 0.72);
        let way = set + (random() - 0.5) * 0.5;
        let r = 0.045 + 0.015 * random();
        // The float, and the start of the stalk going down from it.
        let at = Vec3::new(root.x, -0.012, root.y);
        let neck = at + Vec3::new(-way.cos() * 0.16, -0.05, -way.sin() * 0.16);
        let float = |p: Vec3| join(ball(p, at, Vec3::splat(r)), taper(p, at, neck, r * 0.6, 0.012, 1.0), 0.04);
        skin.add(carve(float, |p, _| bulb.lerp(gold, ease(-0.02, 0.04, p.y)), at - 0.2, at + Vec3::new(0.2, 0.1, 0.2), 0.02));
        let straps = 9 + (random() * 4.0) as u32;
        for strap in 0..straps {
            let mut p = root;
            // They leave in a tuft and the tide lays them all one way.
            let fan = (strap as f32 + random()) / straps as f32 * 2.0 - 1.0;
            let (long, wide) = (1.1 + 1.0 * random(), 0.028 + 0.022 * random());
            let (wave, slip) = (2.0 + 2.5 * random(), random() * TAU);
            let y = 0.004 + 0.012 * random() + 0.010 * plant as f32 / plants as f32;
            let tone = dark.lerp(gold, random()) * (0.6 + 0.6 * random());
            let from = skin.points.len() as u32;
            for k in 0..=JOINTS {
                let f = k as f32 / JOINTS as f32;
                let turn = way + fan * 1.5 * (-4.0 * f).exp() + 0.32 * (f * wave * 2.0 + slip).sin();
                let along = Vec2::new(turn.cos(), turn.sin());
                let half = wide * (f * 7.0).clamp(0.25, 1.0) * (1.0 - f.powi(4)).max(0.05);
                let across = Vec2::new(-along.y, along.x);
                // Ruffled at the edges, and under the water for some of its way.
                let lift = 0.010 * (f * long * 14.0 + slip).sin();
                let sink = 0.022 * ((f * 5.0 + slip * 2.0).sin() - 0.2).max(0.0);
                for (side, rise) in [(-1.0f32, -lift), (0.0, 0.004), (1.0, lift)] {
                    let e = p + across * half * side;
                    skin.points.push(Vec3::new(e.x, y + rise - sink, e.y));
                    skin.normals.push(Vec3::new(-across.x * lift * 45.0 - along.x * lift * 12.0, 1.0, -across.y * lift * 45.0 - along.y * lift * 12.0).normalize());
                    skin.colours.push(tone * if side == 0.0 { 0.72 } else { 1.12 });
                }
                p += along * (long / JOINTS as f32);
            }
            for k in 0..JOINTS {
                for side in 0..2 {
                    let a = from + k * 3 + side;
                    skin.faces.extend([a, a + 1, a + 3, a + 1, a + 4, a + 3]);
                }
            }
        }
    }
    skin
}

/// Where the neck, an arm and a foot leave the body: it lies on its back,
/// head to -z, and its chest is what shows.
const NAPE: Vec3 = Vec3::new(0.0, 0.055, -0.475);
const SHOULDER: Vec3 = Vec3::new(0.095, 0.055, -0.315);
const ANKLE: Vec3 = Vec3::new(0.085, 0.03, 0.44);
/// From the shoulder to the middle of the paw.
const REACH: f32 = 0.17;
const EYE: Vec3 = Vec3::new(0.056, 0.026, -0.099);

/// Wet fur: brown at the tips, near black where the locks part.
fn wet(p: Vec3, brown: Rgb, dark: Rgb) -> Rgb {
    let (out, own) = tuft(p, Vec3::new(0.026, 0.026, 0.085));
    brown.lerp(dark, 0.8 * ease(0.35, 1.0, out)) * (0.88 + 0.24 * own)
}

fn torso() -> Skin {
    let v = Vec3::new;
    let bare = move |p: Vec3| {
        let trunk = join(taper(p, v(0.0, -0.015, -0.33), v(0.0, -0.025, 0.0), 0.110, 0.150, 1.0), taper(p, v(0.0, -0.025, 0.0), v(0.0, -0.030, 0.30), 0.150, 0.125, 1.0), 0.12);
        let hips = taper(p, v(0.0, -0.03, 0.30), v(0.0, -0.025, 0.50), 0.122, 0.055, 0.85);
        let tail = taper(p, v(0.0, -0.025, 0.46), v(0.0, 0.0, 0.86), 0.052, 0.026, 0.55);
        let neck = taper(p, v(0.0, 0.0, -0.33), NAPE + v(0.0, 0.0, -0.01), 0.112, 0.092, 1.0);
        let thigh = taper(v(p.x.abs(), p.y, p.z), v(0.07, -0.01, 0.32), ANKLE - v(0.0, 0.012, 0.0), 0.07, 0.026, 1.0);
        join(join(join(join(trunk, hips, 0.10), tail, 0.06), neck, 0.08), thigh, 0.05)
    };
    let shape = move |p: Vec3| {
        let d = bare(p);
        if d.abs() > 0.05 { d } else { d - 0.007 * (1.0 - tuft(p, v(0.026, 0.026, 0.085)).0) }
    };
    let (back, chest, straw) = (hex(0x3b2619), hex(0x5c4433), hex(0xb79a72));
    let colour = move |p: Vec3, n: Vec3| {
        let belly = ease(0.1, 0.8, n.y) * ease(0.35, 0.0, p.z);
        // The pale of the head comes down over the throat.
        let throat = ease(-0.30, -0.44, p.z + 0.05 * tuft(p, Vec3::splat(0.05)).1);
        wet(p, back.lerp(chest, belly).lerp(straw, throat), hex(0x150d09).lerp(hex(0x6d5238), throat))
    };
    carve(shape, colour, v(-0.21, -0.23, -0.62), v(0.21, 0.19, 0.93), 0.013)
}

/// It looks along its own -z.
fn head() -> Skin {
    let v = Vec3::new;
    let shape = move |p: Vec3| {
        let q = v(p.x.abs(), p.y, p.z);
        let crown = ball(q, v(0.0, 0.006, 0.0), v(0.118, 0.103, 0.114));
        let cheek = ball(q, v(0.056, -0.030, -0.042), v(0.064, 0.058, 0.064));
        let puff = ball(q, v(0.033, -0.027, -0.112), v(0.044, 0.035, 0.036));
        let chin = ball(q, v(0.0, -0.060, -0.092), v(0.036, 0.022, 0.034));
        let bridge = taper(q, v(0.0, 0.035, -0.075), v(0.0, 0.004, -0.128), 0.040, 0.026, 1.0);
        let ear = ball(q, v(0.108, 0.036, 0.022), v(0.020, 0.024, 0.013));
        let d = join(join(join(join(join(crown, cheek, 0.05), bridge, 0.04), chin, 0.02), puff, 0.018), ear, 0.014);
        // Dry fur stands out a little all over.
        if d.abs() > 0.03 { d } else { d - 0.003 * (1.0 - tuft(p, Vec3::splat(0.018)).0) * ease(-0.10, -0.03, p.z) }
    };
    let (cream, straw, brown) = (hex(0xeadbbd), hex(0xc9ac80), hex(0x7d5c3f));
    let colour = move |p: Vec3, _: Vec3| {
        let q = v(p.x.abs(), p.y, p.z);
        let (out, own) = tuft(p, v(0.016, 0.016, 0.030));
        let mut fur = straw.lerp(cream, ease(0.03, -0.05, p.y)).lerp(brown, ease(0.0, 0.10, p.z + 0.4 * p.y));
        fur = fur.lerp(cream, ease(-0.085, -0.11, p.z));
        fur *= (1.0 - 0.28 * ease(0.5, 1.0, out)) * (0.9 + 0.2 * own);
        // Darker round the eye and inside the ear.
        fur = fur.lerp(hex(0x3a281c), 0.75 * ease(0.034, 0.018, q.distance(EYE)));
        fur = fur.lerp(hex(0x4a3324), ease(0.018, 0.010, q.distance(v(0.110, 0.034, 0.008))));
        // The seam under the nose, and the mouth either side of it.
        let smile = -0.052 + 5.4 * (q.x - 0.030).powi(2);
        let seam = ease(0.005, 0.0015, q.x).min(ease(-0.052, -0.046, p.y));
        let line = seam.max(ease(0.006, 0.002, (p.y - smile).abs()) * ease(0.062, 0.050, q.x));
        fur = fur.lerp(hex(0x2a1b14), 0.85 * line * ease(-0.105, -0.115, p.z));
        // Where the whiskers grow.
        let dots = tuft(p, Vec3::splat(0.0115)).0;
        fur.lerp(hex(0x5c4331), 0.6 * ease(0.45, 0.2, dots) * ease(0.030, 0.018, (q.x - 0.045).hypot(p.y + 0.028)) * ease(-0.12, -0.13, p.z))
    };
    let mut skin = carve(shape, colour, v(-0.15, -0.13, -0.17), v(0.15, 0.13, 0.14), 0.0068);
    let nose = move |p: Vec3| join(ball(p, v(0.0, 0.004, -0.143), v(0.029, 0.017, 0.015)), ball(p, v(0.0, -0.008, -0.146), v(0.014, 0.014, 0.010)), 0.012);
    skin.add(carve(nose, |_, _| hex(0x1d1513), v(-0.04, -0.03, -0.17), v(0.04, 0.03, -0.12), 0.005));
    let mut whiskers = Skin::default();
    for k in 0..9 {
        let (row, col) = ((k / 3) as f32, (k % 3) as f32);
        let root = v(0.042 + 0.010 * col, -0.040 + 0.012 * row, -0.138 + 0.009 * col);
        let tip = root + v(0.085 - 0.008 * col, -0.050 + 0.026 * row, -0.030 + 0.034 * col);
        whiskers.add(lock(root, root.lerp(tip, 0.5) + v(0.0, 0.014, -0.006), tip, 0.0013, 1.0, Vec3::Z, hex(0xf4ecda), hex(0xf4ecda)));
    }
    skin.add(whiskers.copy().mirrored());
    skin.add(whiskers);
    skin
}

/// Level with their own middle, so that squashing them shuts them.
fn eyes() -> Skin {
    let at = Vec3::new(EYE.x, 0.0, EYE.z);
    let mut one = carve(|p| ball(p, at, Vec3::new(0.0165, 0.0175, 0.0150)), |_, _| hex(0x120b08), at - 0.022, at + 0.022, 0.0042);
    one.add(one.copy().mirrored());
    one
}

/// Along -z from the shoulder.
fn arm() -> Skin {
    let v = Vec3::new;
    let shape = move |p: Vec3| {
        let limb = taper(p, Vec3::ZERO, v(0.0, 0.0, -REACH * 0.82), 0.050, 0.031, 1.0);
        let paw = ball(p, v(0.0, 0.002, -REACH), v(0.033, 0.024, 0.036));
        let toes = [-0.018f32, 0.0, 0.018].iter().fold(f32::MAX, |d, x| d.min(ball(p, v(*x, 0.0, -REACH - 0.030), v(0.011, 0.013, 0.016))));
        join(join(limb, paw, 0.03), toes, 0.008)
    };
    let colour = |p: Vec3, _: Vec3| wet(p, hex(0x4c3424), hex(0x1b110b)).lerp(hex(0x1e1512), ease(-0.125, -0.150, p.z));
    carve(shape, colour, v(-0.07, -0.07, -0.24), v(0.07, 0.07, 0.07), 0.0085)
}

/// Standing up from the ankle, toes spread.
fn foot() -> Skin {
    let v = Vec3::new;
    let toes = move |p: Vec3| {
        (0..5).fold(f32::MAX, |d, k| {
            let (a, long) = ((k as f32 - 2.0) * 0.27, 0.150 + 0.008 * k as f32);
            d.min(taper(p, v(0.0, 0.02, 0.0), v(a.sin() * long, a.cos() * long, -0.018), 0.018, 0.0125, 1.0))
        })
    };
    let shape = move |p: Vec3| {
        // The web stops short of the tips.
        let web = ((p - v(0.0, 0.01, 0.0)).length() - 0.150).max((p.z + p.y * 0.10).abs() - 0.009).max(p.x.abs() - 0.62 * p.y - 0.01);
        join(toes(p), web, 0.012)
    };
    let colour = move |p: Vec3, _: Vec3| hex(0x2c1f19).lerp(hex(0x5d483b), 0.7 * ease(0.0, 0.006, toes(p))) * (0.85 + 0.3 * tuft(p, Vec3::splat(0.02)).1);
    carve(shape, colour, v(-0.13, -0.03, -0.05), v(0.13, 0.20, 0.04), 0.0075)
}

/// All fluff, and it floats like a cork.
fn pup() -> Skin {
    let v = Vec3::new;
    let shape = move |p: Vec3| {
        let q = v(p.x.abs(), p.y, p.z);
        let body = taper(p, v(0.0, 0.0, -0.08), v(0.0, -0.008, 0.10), 0.066, 0.056, 0.9);
        let head = ball(q, v(0.0, 0.050, -0.165), v(0.068, 0.062, 0.064));
        let snout = ball(q, v(0.013, 0.036, -0.222), v(0.021, 0.017, 0.018));
        let limbs = join(taper(q, v(0.04, 0.0, -0.10), v(0.085, -0.035, -0.15), 0.024, 0.016, 1.0), taper(q, v(0.035, -0.01, 0.11), v(0.060, -0.030, 0.185), 0.026, 0.017, 0.7), 0.01);
        let tail = taper(p, v(0.0, -0.01, 0.12), v(0.0, -0.025, 0.24), 0.026, 0.012, 0.7);
        let d = join(join(join(join(body, head, 0.04), limbs, 0.03), tail, 0.03), snout, 0.014);
        if d.abs() > 0.05 { d } else { d - 0.013 * (1.0 - tuft(p, Vec3::splat(0.027)).0) * ease(-0.215, -0.17, p.z) }
    };
    let colour = move |p: Vec3, _: Vec3| {
        let (out, own) = tuft(p, Vec3::splat(0.027));
        let fur = hex(0xc6a069).lerp(hex(0x7c5a34), 0.8 * ease(0.45, 1.0, out)) * (0.85 + 0.3 * own);
        fur.lerp(hex(0xe6d3ae), ease(-0.185, -0.215, p.z))
    };
    let mut skin = carve(shape, colour, v(-0.12, -0.09, -0.27), v(0.12, 0.14, 0.27), 0.0085);
    let black = |at: Vec3, r: Vec3| carve(move |p| ball(p, at, r), |_, _| hex(0x130d0a), at - r * 1.5, at + r * 1.5, 0.004);
    skin.add(black(v(0.0, 0.046, -0.240), v(0.013, 0.009, 0.008)));
    for side in [-1.0, 1.0] {
        skin.add(black(v(side * 0.033, 0.066, -0.220), v(0.0095, 0.0105, 0.009)));
    }
    skin
}

fn urchin() -> Skin {
    let mut skin = carve(|p| ball(p, Vec3::ZERO, Vec3::new(0.034, 0.026, 0.034)), |_, _| hex(0x4a2145), Vec3::splat(-0.045), Vec3::splat(0.045), 0.008);
    for k in 0..46 {
        let (a, b) = (k as f32 * 2.4, 1.0 - 2.0 * (k as f32 + 0.5) / 46.0);
        let out = Vec3::new(a.cos() * (1.0 - b * b).sqrt(), b, a.sin() * (1.0 - b * b).sqrt());
        let tip = out * (0.058 + 0.010 * (k as f32 * 1.7).sin());
        skin.add(lock(out * 0.022, out * 0.04, tip, 0.0036, 1.0, Vec3::new(0.3, 0.5, 0.8).normalize(), hex(0x4a2145), hex(0x9a6a95)));
    }
    skin
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(raft) = &play.game.otters else { return };
    // Wet fur has a shine on it; the head stays dry.
    let mut paint = |rough: f32, shine: f32| materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: rough, reflectance: shine, ..default() });
    let (soaked, dry, glass) = (paint(0.56, 0.35), paint(0.9, 0.2), paint(0.08, 0.5));
    let foam = materials.add(StandardMaterial { base_color: srgb(0xeaf4f7).with_alpha(0.6), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.6, ..default() });
    let weed = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.78, reflectance: 0.12, double_sided: true, cull_mode: None, ..default() });
    let hoop = meshes.add(Torus::new(0.93, 1.0));
    let [torso, head, eyes, arm, foot, pup, urchin] = [torso(), head(), eyes(), arm(), foot(), pup(), urchin()].map(|skin| meshes.add(skin.mesh(1.0)));

    for (n, (at, radius)) in raft.cove.kelp.iter().enumerate() {
        let place = Vec3::new(at.x, raft.cove.level, at.y);
        commands.spawn((Weed(n as f32, place), Mesh3d(meshes.add(mat(*radius, n as u32 + 1).mesh(1.0))), MeshMaterial3d(weed.clone()), Transform::from_translation(place), Visibility::Visible));
    }

    for (which, o) in raft.all.iter().enumerate() {
        let floating = Floating { which, clock: which as f32 * 1.7, up: 0.0, under: 0.0, roll: 0.0, shut: 0.0, was: o.doing, ring: 9.0 };
        let root = commands.spawn((floating, Transform::from_translation(raft.at(which)).with_scale(Vec3::splat(o.size)), Visibility::Visible)).id();
        commands.spawn((Ring(which), Mesh3d(hoop.clone()), MeshMaterial3d(foam.clone()), Transform::from_scale(Vec3::ZERO), Visibility::Hidden));
        let all = commands.spawn((Part::All, Transform::IDENTITY, Visibility::Inherited, ChildOf(root))).id();
        let mut bone = |on: Entity, part: Part, mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>| {
            commands.spawn((part, Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::IDENTITY, ChildOf(on))).id()
        };
        let body = bone(all, Part::Torso, &torso, &soaked);
        for side in [-1.0, 1.0] {
            bone(body, Part::Foot(side), &foot, &soaked);
            bone(body, Part::Arm(side), &arm, &soaked);
        }
        bone(body, Part::Urchin, &urchin, &dry);
        if o.pup {
            bone(body, Part::Pup, &pup, &dry);
        }
        let face = bone(all, Part::Head, &head, &dry);
        bone(face, Part::Eyes, &eyes, &glass);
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
        // It dozes most of the time it is resting, and blinks when it is not.
        let doze = o.doing == Doing::Resting && (t * 0.21 + f.which as f32 * 2.0).sin() > -0.55 || (t + f.which as f32 * 0.9).rem_euclid(4.7) < 0.14;
        f.shut += (doze as u8 as f32 - f.shut) * ease(14.0);
        // Round and round, and then on round to the right way up.
        if o.doing == Doing::Rolling {
            f.roll += 5.2 * dt * if o.pup { 0.0 } else { 1.0 };
        } else {
            let left = (-f.roll).rem_euclid(TAU);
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
        let (up, roll, shut) = (f.up, f.roll, f.shut);
        let eating = o.doing == Doing::Eating;
        let chew = if eating { (t * 7.0).sin() } else { 0.0 };
        // Lying back it looks down its own chest; upright it looks at you.
        let lying = Quat::from_rotation_y(PI) * Quat::from_rotation_x(0.55 + if eating { -0.25 + 0.06 * chew } else { 0.05 * (t * 0.6).sin() }) * Quat::from_rotation_y(0.35 * (t * 0.37 + f.which as f32).sin());
        let facing = Quat::from_rotation_z(0.16 * (t * 0.9).sin());
        // To stand it has to come about as well as up, or its back is to you.
        let stood = Quat::IDENTITY.slerp(Quat::from_rotation_y(PI) * Quat::from_rotation_x(1.45), up);
        let low = Vec3::new(0.0, -0.17 * up, 0.0);
        let put = |part: Part, tf: &mut Transform| match part {
            Part::All => tf.rotation = Quat::from_rotation_z(roll),
            Part::Torso => (tf.translation, tf.rotation) = (low, stood),
            Part::Head => {
                tf.translation = low + stood * NAPE + Vec3::Y * (0.02 + 0.025 * up + 0.01 * up * (t * 1.7).sin());
                tf.rotation = lying.slerp(facing, up);
            }
            Part::Eyes => {
                tf.translation = Vec3::Y * EYE.y;
                tf.scale = Vec3::new(1.0, 1.0 - 0.86 * shut, 1.0);
            }
            Part::Arm(side) => {
                let mirror = Vec3::new(side, 1.0, 1.0);
                let rest = Vec3::new(0.030, 0.138 + 0.004 * (t * 1.1).sin(), -0.190);
                let mouth = Vec3::new(0.040, 0.180, -0.330 + 0.02 * chew);
                // Upright, they hang in front like somebody waiting to be asked.
                let hung = Vec3::new(0.045, 0.190, -0.215);
                let along = (if eating { mouth } else { rest }.lerp(hung, up) - SHOULDER) * mirror;
                tf.translation = SHOULDER * mirror;
                tf.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, along.normalize());
                tf.scale = Vec3::new(1.0, 1.0, (along.length() / REACH).clamp(0.7, 1.3));
            }
            Part::Foot(side) => {
                tf.translation = ANKLE * Vec3::new(side, 1.0, 1.0);
                let kick = if o.doing == Doing::Swimming { 0.5 * (t * 9.0 + side * 1.5).sin() } else { 0.08 * (t * 0.8 + side).sin() };
                tf.rotation = Quat::from_rotation_x(0.35 + kick) * Quat::from_rotation_z(side * -0.25);
            }
            Part::Urchin => {
                tf.translation = Vec3::new(0.0, 0.205, -0.350 + 0.02 * chew);
                tf.rotation = Quat::from_rotation_y(t * 0.8);
                tf.scale = Vec3::splat(eating as u8 as f32);
            }
            Part::Pup => {
                tf.translation = Vec3::new(0.0, 0.180, 0.06);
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
