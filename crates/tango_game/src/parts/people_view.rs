// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The islanders you can see. Each is a jointed figure built from their
//! `Build`, and posed every frame from what the game says they are doing:
//! feet that plant where the body has walked to, hands that go to the thing
//! being lifted, a head that follows what they are watching and a tail that
//! swings against the stride and lifts to balance a deep crouch.

use crate::scene::srgb;
use crate::rest::{Settle, in_detail, unseen};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tango_core::people::{Act, Build, Doing, Extra, Kind, Resident};

const THIGH: f32 = 0.22;
const SHIN: f32 = 0.21;
const META: f32 = 0.15;
const UPPER: f32 = 0.17;
const FORE: f32 = 0.17;
const TAIL: usize = 6;

/// Radius around the moving head to keep clear of notices, in metres.
#[derive(Component)]
pub struct FaceRadius(pub f32);

#[derive(Component)]
pub struct Puppet {
    who: usize,
    /// Where the head has turned to: yaw, pitch.
    head: Vec2,
    clock: f32,
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Bone {
    Pelvis,
    Torso,
    Head,
    Thigh(i8),
    Shin(i8),
    Meta(i8),
    Foot(i8),
    Upper(i8),
    Fore(i8),
    Hand(i8),
    Tail(usize),
    Rod,
    Line,
    Float,
    Block,
    Brush,
    Hammer,
    /// The crank pack anybody keeps by the door for a flat battery.
    Pack,
    Crank,
    /// A child's tongue, for sticking out at a camera.
    Tongue,
}

fn paint(materials: &mut Assets<StandardMaterial>, hex: u32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 0.92, ..default() })
}

struct Maker<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    root: Entity,
}

impl Maker<'_, '_, '_> {
    fn bone(&mut self, bone: Bone) -> Entity {
        let id = self.commands.spawn((bone, Transform::IDENTITY, Visibility::Inherited)).id();
        self.commands.entity(self.root).add_child(id);
        id
    }
    fn shape(&mut self, parent: Entity, mesh: impl Into<Mesh>, material: &Handle<StandardMaterial>, at: Transform) {
        let id = self.commands.spawn((Mesh3d(self.meshes.add(mesh.into())), MeshMaterial3d(material.clone()), at)).id();
        self.commands.entity(parent).add_child(id);
    }
    /// A limb bone: one capsule along its own up axis.
    fn limb(&mut self, bone: Bone, radius: f32, length: f32, material: &Handle<StandardMaterial>) -> Entity {
        let id = self.bone(bone);
        self.shape(id, Capsule3d::new(radius, length), material, Transform::IDENTITY);
        id
    }
}

/// How big the head is drawn for the body: a child's is most of them.
fn head_scale(young: bool) -> f32 {
    if young { 1.5 } else { 1.22 }
}

/// Nose to brow, before the head is scaled. A child's has not grown out yet.
fn snout(b: &Build, young: bool) -> f32 {
    let long = match b.kind {
        Kind::Dragon => 0.15,
        Kind::Canine => 0.12,
        Kind::Bear => 0.085,
        Kind::Hare => 0.105,
    };
    b.height * long * if young { 0.72 } else { 1.0 }
}

fn tail_radius(b: &Build, i: usize) -> f32 {
    let base = b.height
        * b.bulk
        * match b.kind {
            Kind::Dragon => 0.07,
            Kind::Canine => 0.062,
            Kind::Bear => 0.05,
            Kind::Hare => 0.036,
        };
    let f = i as f32 / TAIL as f32;
    // A brush stays full to the end; the others taper away.
    base * if b.kind == Kind::Canine { 1.0 - 0.45 * f * f } else { 1.0 - 0.8 * f }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync.in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for (who, p) in play.game.people.iter().enumerate() {
        let b = p.build;
        let (h, k) = (b.height, b.bulk);
        let fur = paint(&mut materials, b.fur);
        let pale = paint(&mut materials, b.pale);
        let paws = paint(&mut materials, b.paws);
        let hair = paint(&mut materials, b.hair);
        let top = paint(&mut materials, b.top);
        let legs = paint(&mut materials, b.legs);
        let dark = materials.add(StandardMaterial { base_color: srgb(0x16130f), perceptual_roughness: 0.3, ..default() });
        let root = commands.spawn((Puppet { who, head: Vec2::ZERO, clock: who as f32 * 1.7 }, Transform::from_translation(p.pos), Visibility::Visible)).id();
        let mut m = Maker { commands: &mut commands, meshes: &mut meshes, root };
        let at = Transform::from_xyz;

        // Hips and haunches, and the hem of whatever they have on over them.
        let pelvis = m.bone(Bone::Pelvis);
        m.shape(pelvis, Sphere::new(0.098 * h * k), &legs, Transform::from_scale(Vec3::new(1.08, 0.82, 1.0)));
        m.shape(pelvis, ConicalFrustum { radius_top: 0.092 * h * k, radius_bottom: 0.118 * h * k, height: 0.13 * h }, &top, at(0.0, 0.035 * h, 0.0));

        // Chest: slimmer than the hips, in a jumper or a jacket.
        let torso = m.bone(Bone::Torso);
        m.shape(torso, Capsule3d::new(0.086 * h * k, 0.17 * h), &top, Transform::IDENTITY);
        m.shape(torso, Sphere::new(0.05 * h), &fur, at(0.0, 0.17 * h, -0.005 * h).with_scale(Vec3::new(1.0, 1.3, 1.0)));
        m.shape(torso, Sphere::new(0.05 * h * k), &pale, at(0.0, 0.11 * h, -0.05 * h * k).with_scale(Vec3::new(1.1, 0.8, 0.6)));
        match b.extra {
            Extra::Apron(hex) => {
                let cloth = paint(&mut materials, hex);
                m.shape(torso, Cuboid::new(0.13 * h * k, 0.2 * h, 0.01), &cloth, at(0.0, -0.02 * h, -0.09 * h * k));
                m.shape(pelvis, Cuboid::new(0.16 * h * k, 0.17 * h, 0.01), &cloth, at(0.0, 0.0, -0.118 * h * k));
            }
            Extra::Scarf(hex) => {
                let cloth = paint(&mut materials, hex);
                m.shape(torso, Cylinder::new(0.066 * h, 0.045 * h), &cloth, at(0.0, 0.155 * h, -0.004 * h));
                m.shape(torso, Cuboid::new(0.04 * h, 0.16 * h, 0.012), &cloth, at(0.03 * h, 0.07 * h, -0.092 * h * k).with_rotation(Quat::from_rotation_z(0.12)));
            }
            _ => {}
        }

        // Head: a long snout on a small rounded chin, eyes under heavy lids.
        let head = m.bone(Bone::Head);
        m.commands.entity(head).insert(FaceRadius(0.17 * h));
        let snout = snout(&b, p.young);
        let forward = Quat::from_rotation_x(-FRAC_PI_2);
        m.shape(head, Sphere::new(0.078 * h), &fur, Transform::from_scale(Vec3::new(1.0, 0.94, 1.1)));
        m.shape(
            head,
            ConicalFrustum { radius_top: 0.024 * h, radius_bottom: 0.05 * h, height: snout },
            &fur,
            at(0.0, -0.012 * h, -0.05 * h - snout * 0.5).with_rotation(forward * Quat::from_rotation_x(-0.1)).with_scale(Vec3::new(1.0, 1.0, 0.8)),
        );
        m.shape(
            head,
            ConicalFrustum { radius_top: 0.017 * h, radius_bottom: 0.04 * h, height: snout * 0.9 },
            &pale,
            at(0.0, -0.04 * h, -0.045 * h - snout * 0.45).with_rotation(forward).with_scale(Vec3::new(1.0, 1.0, 0.6)),
        );
        m.shape(head, Sphere::new(0.017 * h), &dark, at(0.0, 0.004 * h, -0.052 * h - snout));
        let white = paint(&mut materials, 0xf4f1e6);
        for s in [-1.0, 1.0] {
            // A big pale eye with a dark pupil, set a little to the side.
            m.shape(head, Sphere::new(0.024 * h), &white, at(s * 0.045 * h, 0.022 * h, -0.058 * h).with_scale(Vec3::new(0.8, 1.0, 0.6)));
            m.shape(head, Sphere::new(0.015 * h), &dark, at(s * 0.046 * h, 0.019 * h, -0.07 * h).with_scale(Vec3::new(0.8, 1.0, 0.5)));
            // The lid comes down over the eye; the outer corner droops with it.
            m.shape(
                head,
                Cuboid::new(0.05 * h, 0.03 * h, 0.034 * h),
                &fur,
                at(s * 0.047 * h, (0.058 - 0.026 * b.lids) * h, -0.062 * h).with_rotation(Quat::from_rotation_z(-s * (0.1 + 0.3 * b.lids))),
            );
            let ear = |tilt_out: f32, tilt_back: f32| Quat::from_rotation_z(-s * tilt_out) * Quat::from_rotation_x(tilt_back);
            match b.kind {
                Kind::Canine => {
                    m.shape(head, Cone::new(0.036 * h, 0.12 * h), &fur, at(s * 0.052 * h, 0.105 * h, 0.012 * h).with_rotation(ear(0.3, 0.1)));
                    m.shape(head, Cone::new(0.02 * h, 0.085 * h), &pale, at(s * 0.052 * h, 0.098 * h, 0.002 * h).with_rotation(ear(0.3, 0.1)));
                    m.shape(head, Sphere::new(0.034 * h), &pale, at(s * 0.058 * h, -0.03 * h, -0.02 * h).with_scale(Vec3::new(0.8, 0.9, 1.1)));
                }
                Kind::Dragon => {
                    m.shape(head, Cone::new(0.03 * h, 0.17 * h), &fur, at(s * 0.085 * h, 0.07 * h, 0.07 * h).with_rotation(ear(0.75, 1.0)).with_scale(Vec3::new(1.0, 1.0, 0.45)));
                    m.shape(head, Cone::new(0.014 * h, 0.13 * h), &pale, at(s * 0.035 * h, 0.105 * h, 0.065 * h).with_rotation(ear(0.15, 0.95)));
                }
                Kind::Bear => {
                    m.shape(head, Sphere::new(0.03 * h), &fur, at(s * 0.06 * h, 0.066 * h, 0.01 * h).with_scale(Vec3::new(1.0, 1.0, 0.6)));
                }
                Kind::Hare => {
                    m.shape(head, Cone::new(0.03 * h, 0.3 * h), &fur, at(s * 0.045 * h, 0.2 * h, 0.07 * h).with_rotation(ear(0.14, 0.4)).with_scale(Vec3::new(1.0, 1.0, 0.5)));
                    m.shape(head, Cone::new(0.017 * h, 0.24 * h), &pale, at(s * 0.045 * h, 0.19 * h, 0.058 * h).with_rotation(ear(0.14, 0.4)).with_scale(Vec3::new(1.0, 1.0, 0.5)));
                }
            }
        }
        if b.kind != Kind::Bear {
            // A fringe swept to one side, and more down the back of the neck.
            for (x, y, z, roll) in [(0.03, 0.082, -0.03, 1.0), (-0.012, 0.09, -0.022, 1.25), (0.055, 0.066, -0.008, 0.75)] {
                m.shape(head, Capsule3d::new(0.021 * h, 0.05 * h), &hair, at(x * h, y * h, z * h).with_rotation(Quat::from_rotation_z(roll)));
            }
            m.shape(head, Capsule3d::new(0.035 * h, 0.07 * h), &hair, at(0.0, 0.0, 0.066 * h).with_rotation(Quat::from_rotation_x(0.25)));
        }
        match b.extra {
            Extra::Cap(hex) => {
                let cloth = paint(&mut materials, hex);
                m.shape(head, Sphere::new(0.08 * h), &cloth, at(0.0, 0.042 * h, 0.006 * h).with_scale(Vec3::new(1.0, 0.56, 1.08)));
                m.shape(head, Cuboid::new(0.1 * h, 0.008 * h, 0.055 * h), &cloth, at(0.0, 0.066 * h, -0.092 * h).with_rotation(Quat::from_rotation_x(0.2)));
            }
            Extra::Beanie(hex) => {
                let cloth = paint(&mut materials, hex);
                m.shape(head, Sphere::new(0.083 * h), &cloth, at(0.0, 0.028 * h, 0.006 * h).with_scale(Vec3::new(1.0, 0.8, 1.08)));
                m.shape(head, Sphere::new(0.02 * h), &pale, at(0.0, 0.098 * h, 0.01 * h));
            }
            _ => {}
        }

        // Legs: a heavy thigh, a shin running back to a raised hock, and a
        // long foot coming forward again to the toes.
        for s in [-1i8, 1] {
            m.limb(Bone::Thigh(s), 0.052 * h * k, THIGH * h * 0.8, &legs);
            m.limb(Bone::Shin(s), 0.036 * h * k, SHIN * h, &fur);
            m.limb(Bone::Meta(s), 0.025 * h * k, META * h, &paws);
            let foot = m.bone(Bone::Foot(s));
            m.shape(foot, Capsule3d::new(0.03 * h * k, 0.05 * h), &paws, at(0.0, 0.022 * h, -0.03 * h).with_rotation(forward).with_scale(Vec3::new(1.25, 1.0, 0.75)));
            m.limb(Bone::Upper(s), 0.035 * h * k, UPPER * h, &top);
            m.limb(Bone::Fore(s), 0.029 * h * k, FORE * h, &fur);
            let hand = m.bone(Bone::Hand(s));
            m.shape(hand, Sphere::new(0.036 * h), &paws, Transform::from_scale(Vec3::new(0.85, 1.1, 1.0)));
        }
        // Tail.
        let segments = if b.tail < 0.15 { 1 } else { TAIL };
        for i in 0..segments {
            let brush = b.kind == Kind::Canine && i + 2 >= TAIL;
            m.limb(Bone::Tail(i), tail_radius(&b, i).max(0.012), b.tail * h / segments as f32, if brush { &pale } else { &fur });
        }
        // Anybody may have a wall to mend one day.
        {
            let (ash, iron) = (paint(&mut materials, 0xb89a6a), paint(&mut materials, 0x2a2c2e));
            let hammer = m.bone(Bone::Hammer);
            m.shape(hammer, Cuboid::new(0.028, 0.26, 0.028), &ash, at(0.0, 0.07, 0.0));
            m.shape(hammer, Cuboid::new(0.05, 0.05, 0.12), &iron, at(0.0, 0.2, -0.015));
            // And a crank pack for a flat battery: a yellow tin box with a
            // webbing strap, and a cranked handle on its right-hand end.
            let (tin, web) = (paint(&mut materials, 0xd9a52b), paint(&mut materials, 0x3a3d36));
            let pack = m.bone(Bone::Pack);
            m.shape(pack, Cuboid::new(0.2, 0.13, 0.1), &tin, Transform::IDENTITY);
            m.shape(pack, Cuboid::new(0.045, 0.14, 0.105), &web, at(-0.045, 0.0, 0.0));
            m.shape(pack, Cuboid::new(0.12, 0.02, 0.03), &web, at(0.0, 0.085, 0.0));
            let crank = m.bone(Bone::Crank);
            m.shape(crank, Cuboid::new(0.02, 0.1, 0.022), &iron, at(0.0, 0.04, 0.0));
            m.shape(crank, Cuboid::new(0.07, 0.028, 0.028), &ash, at(0.035, 0.08, 0.0));
        }
        if p.young {
            let pink = paint(&mut materials, 0xe8788a);
            let tongue = m.bone(Bone::Tongue);
            m.shape(tongue, Capsule3d::new(0.016 * h, 0.035 * h), &pink, Transform::from_scale(Vec3::new(1.0, 1.0, 0.5)));
        }
        // What they work with. Each shows only while it is in use.
        if p.day.iter().any(|(_, plan)| matches!(plan, tango_core::people::Plan::Round { spots, .. } if spots.iter().any(|s| s.act == Act::Fish))) {
            let cane = paint(&mut materials, 0xc9a86a);
            let line = paint(&mut materials, 0xe8e6da);
            let red = paint(&mut materials, 0xd23a2a);
            m.limb(Bone::Rod, 0.009, 3.2, &cane);
            let string = m.bone(Bone::Line);
            m.shape(string, Cylinder::new(0.004, 1.0), &line, Transform::IDENTITY);
            let float = m.bone(Bone::Float);
            m.shape(float, Sphere::new(0.05), &red, Transform::IDENTITY);
        }
        if p.day.iter().any(|(_, plan)| matches!(plan, tango_core::people::Plan::Round { spots, .. } if spots.iter().any(|s| s.act == Act::Sand))) {
            let cork = paint(&mut materials, 0x9a7b55);
            let block = m.bone(Bone::Block);
            m.shape(block, Cuboid::new(0.12, 0.05, 0.07), &cork, Transform::IDENTITY);
            let brush = m.bone(Bone::Brush);
            let red = paint(&mut materials, crate::scene::SKIFF_RED);
            m.shape(brush, Cuboid::new(0.03, 0.16, 0.02), &cork, at(0.0, 0.0, 0.0));
            m.shape(brush, Cuboid::new(0.09, 0.07, 0.025), &red, at(0.0, 0.11, 0.0));
        }
    }
}

/// Two bones from `a` towards `target`, bending towards `pole`. Returns the
/// joint and where the end actually got to.
fn reach(a: Vec3, target: Vec3, l1: f32, l2: f32, pole: Vec3) -> (Vec3, Vec3) {
    let mut d = target - a;
    let mut len = d.length().max(1e-4);
    let most = (l1 + l2) * 0.998;
    if len > most {
        d *= most / len;
        len = most;
    }
    let along = d / len;
    let cos = ((l1 * l1 + len * len - l2 * l2) / (2.0 * l1 * len)).clamp(-1.0, 1.0);
    let side = (pole - along * pole.dot(along)).normalize_or_zero();
    (a + along * (l1 * cos) + side * (l1 * (1.0 - cos * cos).sqrt()), a + d)
}

fn seg(a: Vec3, b: Vec3) -> Transform {
    Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y)))
}

/// Where every bone is, in the figure's own space: feet at the origin,
/// facing -z.
fn pose(p: &Resident, t: f32, head: Vec2, carried: Option<(Vec3, f32)>, grips: Option<[Vec3; 2]>, sea: f32, out: &mut Vec<(Bone, Transform)>) {
    let b = &p.build;
    let (h, k) = (b.height, b.bulk);
    let cycle = 0.78 * h;
    let ph = p.stride / cycle * TAU;
    let walk = (p.speed / 0.5).clamp(0.0, 1.0);
    // Sat on a thwart with a paddle is not a crouch: the seat takes the weight.
    let rowing = p.doing == Doing::Rowing;
    let (c, sit) = if rowing { (0.0, p.crouch) } else { (p.crouch, 0.0) };
    let act = if let Doing::At(act) = p.doing { Some(act) } else { None };
    let startled = matches!(p.doing, Doing::Startled(_));
    // A child at a rover's lens is down on all fours, then up on their
    // haunches with a thumb in each ear and their tongue out, and down again.
    let peer = p.peering();
    let pulling = peer.is_some_and(|at| at > 1.4 && (at - 1.4).rem_euclid(3.4) < 2.1);
    let down = if peer.is_some() && !pulling { 1.0 } else { 0.0 };
    let fleeing = matches!(p.doing, Doing::Scattering(_));
    // Running, the whole body goes into it.
    let run = ((p.speed / (0.66 * h) - 1.6) / 1.2).clamp(0.0, 1.0);
    let to_local = Quat::from_rotation_y(p.heading);
    let local = |world: Vec3| to_local * (world - p.pos);
    let sway = (t * 0.9).sin() * (1.0 - walk);

    let pelvis = Vec3::new(0.012 * h * sway * (1.0 - sit), h * (0.5 - 0.21 * c - 0.35 * sit - 0.05 * down * c) + 0.012 * h * walk * (2.0 * ph).cos(), 0.05 * h * c);
    let at_hull = matches!(act, Some(Act::Sand | Act::Paint));
    // The back goes into each stroke.
    let pull = if grips.is_some() { 0.1 * (t * std::f32::consts::TAU / 1.7).sin() } else { 0.0 };
    let lean = 0.05 + 0.9 * c + 0.2 * sit + pull + 0.07 * walk + if at_hull { 0.1 } else { 0.0 } - if startled { 0.22 } else { 0.0 } + 0.5 * down * c - if pulling { 0.35 } else { 0.0 } + 0.2 * run;
    let twist = 0.1 * walk * ph.sin();
    let torso = Quat::from_rotation_y(twist) * Quat::from_rotation_x(-lean);
    let spine = pelvis + Vec3::Y * 0.03 * h;
    let chest = spine + torso * Vec3::Y * 0.29 * h;
    out.push((Bone::Pelvis, Transform::from_translation(pelvis).with_rotation(Quat::from_rotation_x(-lean * 0.35))));
    out.push((Bone::Torso, Transform::from_translation(spine + torso * Vec3::Y * 0.14 * h).with_rotation(torso)));

    for s in [-1i8, 1] {
        let sf = s as f32;
        let u = (ph / TAU + if s < 0 { 0.0 } else { 0.5 }).rem_euclid(1.0);
        let step = 0.3 * cycle;
        let (along, lift) = if u < 0.6 {
            (-step + 2.0 * step * u / 0.6, 0.0)
        } else {
            let v = (u - 0.6) / 0.4;
            (step - 2.0 * step * v, (v * PI).sin())
        };
        // Braced to push: one foot planted well back, until the thing moves and they step after it.
        let brace = if matches!(p.doing, Doing::Pushing(_)) { sf * 0.11 * h * (1.0 - walk) } else { 0.0 };
        let toe = Vec3::new(sf * 0.085 * h * k, 0.09 * h * lift * walk, (-0.03 - sf * 0.025 * (1.0 - walk) - 0.2 * sit) * h + along * walk + brace);
        let shank = Vec3::new(0.0, 0.125 + 0.03 * lift * walk, 0.08 - 0.03 * c).normalize() * META * h;
        let hip = pelvis + Vec3::new(sf * 0.075 * h * k, 0.0, 0.0);
        // Sat down, the knees come up in front, not out through the planking.
        let (knee, hock) = reach(hip, toe + shank, THIGH * h, SHIN * h, Vec3::new(sf * 0.25, 0.0, -1.0).lerp(Vec3::new(sf * 0.1, 1.0, -0.2), sit));
        let toe = hock - shank;
        out.push((Bone::Thigh(s), seg(hip, knee)));
        out.push((Bone::Shin(s), seg(knee, hock)));
        out.push((Bone::Meta(s), seg(hock, toe)));
        out.push((Bone::Foot(s), Transform::from_translation(toe).with_rotation(Quat::from_rotation_x(-0.5 * lift * walk))));
    }

    // The tail hangs off the hips, swings against the stride, and comes up
    // to balance the body when it leans right over.
    let segments = if b.tail < 0.15 { 1 } else { TAIL };
    let mut at = pelvis + Vec3::new(0.0, -0.01 * h, 0.07 * h * k);
    for i in 0..segments {
        let f = i as f32 / segments as f32;
        let pitch = -0.8 + 1.15 * f + 0.55 * c + 1.0 * sit + 0.1 * walk + 0.04 * (t * 0.6 + f).sin();
        // And wags when there is a rover to look at.
        let wag = if peer.is_some() { (t * 8.0 - i as f32 * 0.5).sin() * 0.3 * (0.3 + f) } else { 0.0 };
        let yaw = (ph - i as f32 * 0.7).sin() * 0.24 * walk + (t * 0.7 - i as f32 * 0.55).sin() * 0.09 * (0.3 + f) - twist + wag;
        let along = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
        let mut next = at + along * (b.tail * h / segments as f32);
        next.y = next.y.max(tail_radius(b, i + 1) + 0.02);
        out.push((Bone::Tail(i), seg(at, next)));
        at = next;
    }

    let neck = chest + torso * Vec3::new(0.0, 0.05 * h, -0.008 * h);
    let skull = neck + Vec3::new(0.0, 0.085 * h, -0.02 * h - 0.03 * h * c);
    // A shrug: shoulders up, palms out, head on one side. It rises and settles.
    let shrug = (p.shrug / 0.35).min((1.9 - p.shrug) / 0.25).clamp(0.0, 1.0);
    let tilt = if act == Some(Act::Listen) { 0.28 } else { 0.0 } + 0.24 * shrug + if pulling { 0.34 * (t * 5.0).sin() } else { 0.0 };
    // A nod: two dips of the muzzle.
    let nod = if p.nod > 0.0 { -0.32 * ((1.4 - p.nod) * TAU / 0.6).sin().max(0.0) * (p.nod / 0.3).min(1.0) } else { 0.0 };
    let big = head_scale(p.young);
    let face = Transform::from_translation(skull + Vec3::Y * 0.012 * h * shrug)
        .with_rotation(Quat::from_rotation_y(-head.x) * Quat::from_rotation_x(head.y + nod) * Quat::from_rotation_z(tilt))
        .with_scale(Vec3::splat(big));
    out.push((Bone::Head, face));
    if p.young {
        // Out from under the nose and hanging down, while a face is being pulled.
        let long = snout(b, true);
        let tip = face.transform_point(Vec3::new(0.0, -0.062 * h, -0.045 * h - long * 0.86));
        let hang = face.rotation * Quat::from_rotation_x(0.5);
        out.push((Bone::Tongue, if pulling { Transform::from_translation(tip).with_rotation(hang).with_scale(Vec3::splat(big)) } else { Transform::from_scale(Vec3::ZERO) }));
    }
    let pointing = p.arm_out();
    // Winding a crank pack: where it is held against the rover, and how far round the handle is.
    let pack = match (p.doing, p.reach) {
        (Doing::Charging(_), Some(at)) => Some(local(at) + Vec3::new(0.0, 0.03, 0.07)),
        _ => None,
    };
    let wind = if let Doing::Charging(spent) = p.doing { -spent * 9.0 } else { 0.0 };

    let mut hands = [Vec3::ZERO; 2];
    for (n, s) in [-1i8, 1].into_iter().enumerate() {
        let sf = s as f32;
        let shoulder = chest + torso * Vec3::new(sf * 0.11 * h * k, (-0.025 + 0.03 * shrug) * h, 0.0);
        let hang = shoulder + Vec3::new(sf * 0.035 * h, -0.325 * h, (-0.02 - sf * ph.cos() * 0.1 * walk) * h);
        let mut pole = Vec3::new(sf * 0.6, -0.6, 0.7);
        let want = if let (Some(grips), false) = (grips, s > 0 && p.wave > 0.0) {
            // Left hand over the top of the shaft, right hand low by the blade.
            local(grips[if s < 0 { 0 } else { 1 }])
        } else if let Some((at, half)) = carried {
            at + Vec3::new(sf * (half + 0.02), 0.0, 0.0)
        } else if let Some(pack) = pack {
            // One hand holds the pack to the flank, the other goes round with the crank.
            if s < 0 { pack + Vec3::new(-0.07, 0.07, 0.0) } else { pack + Vec3::new(0.14, 0.0, 0.0) + Quat::from_rotation_x(wind) * Vec3::Y * 0.08 }
        } else if let Some(at) = p.reach {
            local(at) + Vec3::new(sf * 0.1, 0.02, 0.0)
        } else if p.wave > 0.0 && s > 0 {
            pole = Vec3::new(1.0, -0.3, 0.2);
            shoulder + Vec3::new((0.11 + 0.07 * (t * 10.0).sin()) * h, 0.2 * h, -0.05 * h)
        } else if pulling {
            // A thumb in each ear and the fingers going.
            pole = Vec3::new(sf, -0.4, 0.3);
            skull + Vec3::new(sf * 0.15 * h, (0.03 + 0.025 * (t * 11.0 + sf).sin()) * h, 0.0)
        } else if peer.is_some() {
            // Both hands flat on the ground, either side of the nose.
            pole = Vec3::new(sf * 0.8, 0.3, 0.6);
            Vec3::new(sf * 0.13 * h, 0.035 * h, shoulder.z - 0.06 * h)
        } else if fleeing {
            // Both arms in the air, all the way.
            pole = Vec3::new(sf, -0.2, 0.2);
            shoulder + Vec3::new(sf * 0.13 * h, (0.27 + 0.04 * (t * 15.0 + sf * 1.3).sin()) * h, -0.03 * h)
        } else if startled {
            shoulder + Vec3::new(sf * 0.07 * h, -0.06 * h, -0.13 * h)
        } else if let (Some(at), true) = (p.point, pointing > 0.0 && s > 0) {
            // The whole arm out straight at it, a little above level so it reads from behind.
            let to = local(at) - shoulder;
            let level = Vec3::new(to.x, (to.y / to.xz().length().max(1.0)).clamp(-0.3, 0.5) * to.xz().length() + 0.08 * to.xz().length(), to.z).normalize_or(Vec3::NEG_Z);
            pole = Vec3::new(0.3, -1.0, 0.0);
            hang.lerp(shoulder + level * (UPPER + FORE) * h, pointing)
        } else if shrug > 0.0 {
            pole = Vec3::new(sf * 0.2, -1.0, 0.6);
            hang.lerp(shoulder + Vec3::new(sf * 0.2 * h, -0.05 * h, -0.12 * h), shrug)
        } else {
            match act {
                Some(Act::Sand | Act::Paint) if s > 0 => Vec3::new((0.02 + 0.14 * (t * 3.4).sin()) * h, (0.36 + 0.04 * (t * 1.3).sin()) * h, -0.33 * h),
                Some(Act::Sand | Act::Paint) => Vec3::new(-0.1 * h, 0.42 * h, -0.3 * h),
                Some(Act::Sort) => Vec3::new(sf * 0.07 * h, (0.2 + sf * 0.05 * (t * 2.2).sin()) * h, -0.27 * h),
                Some(Act::Tinker) => Vec3::new(sf * 0.06 * h, (0.14 + 0.02 * (t * 4.0 + sf).sin()) * h, -0.24 * h),
                Some(Act::Fish) => Vec3::new(sf * 0.03 * h, (0.47 + sf * 0.03) * h + 0.01 * h * (t * 0.5).sin(), (-0.135 - sf * 0.035) * h),
                Some(Act::Listen) if s > 0 => skull + Vec3::new(0.1 * h, 0.0, -0.01 * h),
                // One hand flat on the board, the other bringing the hammer down on it.
                Some(Act::Mend) if s > 0 => {
                    let swing = ((t * 5.5).sin() * 0.5 + 0.5).powi(3);
                    Vec3::new(0.07 * h, (0.2 + 0.2 * swing) * h, (-0.3 + 0.1 * swing) * h)
                }
                Some(Act::Mend) => Vec3::new(-0.09 * h, 0.2 * h, -0.34 * h),
                _ => hang,
            }
        };
        let (elbow, hand) = reach(shoulder, want, UPPER * h, FORE * h, pole);
        out.push((Bone::Upper(s), seg(shoulder, elbow)));
        out.push((Bone::Fore(s), seg(elbow, hand)));
        out.push((Bone::Hand(s), Transform::from_translation(hand)));
        hands[n] = hand;
    }

    // Tools sit in the right hand, or go away.
    let gone = Transform::from_scale(Vec3::ZERO);
    let fishing = act == Some(Act::Fish);
    let tip = hands[1] + Vec3::new(0.0, 0.42, -1.0).normalize() * 3.0;
    let butt = hands[1] - Vec3::new(0.0, 0.42, -1.0).normalize() * 0.2;
    let float = Vec3::new(0.3 * (t * 0.3).sin(), sea - p.pos.y + 0.03 * (t * 1.7).sin(), -17.0);
    out.push((Bone::Rod, if fishing { seg(butt, tip) } else { gone }));
    out.push((Bone::Line, if fishing { seg(tip, float).with_scale(Vec3::new(1.0, tip.distance(float), 1.0)) } else { gone }));
    out.push((Bone::Float, if fishing { Transform::from_translation(float) } else { gone }));
    let in_hand = Transform::from_translation(hands[1] + Vec3::new(0.0, 0.0, -0.04)).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    out.push((Bone::Block, if act == Some(Act::Sand) { in_hand } else { gone }));
    out.push((Bone::Brush, if act == Some(Act::Paint) { in_hand } else { gone }));
    // The hammer lies back along the forearm at the top of the swing and comes down head first.
    let swing = ((t * 5.5).sin() * 0.5 + 0.5).powi(3);
    let hammer = Transform::from_translation(hands[1]).with_rotation(Quat::from_rotation_x(-FRAC_PI_2 + 1.1 * swing));
    out.push((Bone::Hammer, if act == Some(Act::Mend) { hammer } else { gone }));
    // The pack swings from the right hand on the way over, then sits against the rover.
    let (held, handle) = match (pack, p.doing) {
        (Some(at), _) => (Transform::from_translation(at), Transform::from_translation(at + Vec3::X * 0.11).with_rotation(Quat::from_rotation_x(wind))),
        (None, Doing::ToCharge) => {
            let at = hands[1] + Vec3::new(0.0, -0.1, 0.0);
            let side = Quat::from_rotation_y(FRAC_PI_2);
            (Transform::from_translation(at).with_rotation(side), Transform::from_translation(at + Vec3::NEG_Z * 0.11).with_rotation(side))
        }
        _ => (gone, gone),
    };
    out.push((Bone::Pack, held));
    out.push((Bone::Crank, handle));
}

pub fn sync(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut roots: Query<(&mut Puppet, &mut Transform, &mut Visibility, &Children)>,
    mut bones: Query<(&Bone, &mut Transform), Without<Puppet>>,
    mut scratch: Local<Vec<(Bone, Transform)>>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Puppet>, Without<Bone>)>,
) {
    // The set can cut to anybody, and a posed picture can be of anybody.
    let everybody = play.cam == crate::CamMode::Tv || play.shot.is_some();
    let frozen = play.paused || play.waiting;
    let dt = if frozen { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    for (mut puppet, mut root, mut seen, children) in &mut roots {
        let Some(p) = play.game.people.get(puppet.who) else {
            continue;
        };
        seen.set_if_neq(if p.outdoors() { Visibility::Visible } else { Visibility::Hidden });
        if !p.outdoors() {
            continue;
        }
        puppet.clock += dt;
        let scale = root.scale;
        let near = everybody || in_detail(cam.0, cam.1, p.pos, p.build.height);
        let to = Transform { translation: play.game.shown(p.pos, Vec3::ZERO), rotation: Quat::from_rotation_y(-p.heading), scale };
        root.settle_within(to, if near { 0.0 } else { unseen(cam.0, cam.1, p.pos) });
        // Too far off for a nod or a stride to show: they keep their place
        // on the island and hold the pose they were last seen in.
        if !near {
            continue;
        }
        let to_local = Quat::from_rotation_y(p.heading);
        // The head turns to what they are watching, as far as a neck goes;
        // otherwise it follows the work down.
        let rest = Vec2::new(0.0, -0.45 * p.crouch - if matches!(p.doing, Doing::At(Act::Sand | Act::Paint | Act::Sort)) { 0.25 } else { 0.0 });
        let want = match p.gaze {
            // Nose to the glass: the head is already down where the lens is.
            Some(_) if p.peering().is_some() => Vec2::new(0.0, -0.32),
            Some(at) => {
                let d = to_local * (at - (p.pos + Vec3::Y * p.build.height * (0.92 - 0.2 * p.crouch)));
                Vec2::new(d.x.atan2(-d.z).clamp(-1.3, 1.3), d.y.atan2(d.xz().length()).clamp(-1.0, 0.5))
            }
            None => rest,
        };
        let ease = if frozen { 1.0 } else { 1.0 - (-6.0 * dt).exp() };
        puppet.head = puppet.head.lerp(want, ease);
        let carried = p.carrying.and_then(|i| play.game.items.get(i)).map(|it| (to_local * (it.pos - p.pos), it.half.x));
        scratch.clear();
        let grips = if p.doing == Doing::Rowing { play.game.skiff.grips } else { None };
        pose(p, puppet.clock, puppet.head, carried, grips, play.game.world.water_level(p.pos.x, p.pos.z + 17.0).max(0.0), &mut scratch);
        for child in children.iter() {
            if let Ok((bone, mut t)) = bones.get_mut(child)
                && let Some((_, to)) = scratch.iter().find(|(b, _)| b == bone)
            {
                t.settle(*to);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sat_in_the_skiff_her_feet_stay_on_the_bottom_boards() {
        let game = tango_core::game::Game::new(42);
        let mut p = game.people[tango_core::island::TOVE].clone();
        p.doing = Doing::Rowing;
        p.crouch = 1.0;
        p.speed = 0.0;
        let mut out = Vec::new();
        pose(&p, 3.0, Vec2::ZERO, None, None, 0.0, &mut out);
        let mut feet = 0;
        for (bone, t) in &out {
            let at = t.translation;
            match bone {
                // Level with where she sits, between the planks, and out in front of her.
                Bone::Foot(_) => {
                    feet += 1;
                    assert!(at.y.abs() < 0.03 && at.x.abs() < 0.3 && at.z < -0.2, "a foot at {at}");
                }
                // Nothing of a leg goes down through the bottom of the boat.
                Bone::Thigh(_) | Bone::Shin(_) | Bone::Meta(_) => assert!(at.y > 0.05, "{bone:?} at {at}"),
                _ => {}
            }
        }
        assert_eq!(feet, 2);
    }
}
