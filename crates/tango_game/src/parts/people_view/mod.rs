// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The islanders you can see. Each has a body sculpted from their `Build`
//! (see `bodies`), and is posed every frame from what they are doing:
//! feet that plant where the body has walked to, hands that go to the thing
//! being lifted, a head that follows what they are watching and a tail that
//! swings against the stride and lifts to balance a deep crouch.

mod bodies;

use crate::scene::srgb;
use crate::rest::{Settle, in_detail, unseen};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bodies::{PALM, Rest, tail_radius};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tango_core::people::balance::Body;
use tango_core::people::Tale;
use tango_core::people::pantry::LINE;
use tango_core::people::rooms::Place;
use tango_core::people::taproom::COUNTER;
use tango_core::people::{sledge::{self, SEATED}, Act, Doing, PERCH, Resident, SEAT};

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
    pub who: usize,
    /// Where the head has turned to: yaw, pitch.
    pub head: Vec2,
    /// Where it is on its way to. The eyes get there first.
    pub want: Vec2,
    pub clock: f32,
    /// Near enough for the camera to make out a face.
    pub near: bool,
    /// Off balance when last seen, and how much of the pose they were in
    /// before is left, 1 .. 0: one runs into the other.
    loose: bool,
    left: f32,
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Bone {
    Pelvis,
    Torso,
    Head,
    /// The neck, between the two.
    Nape,
    Thigh(i8),
    Shin(i8),
    Meta(i8),
    Foot(i8),
    Upper(i8),
    Fore(i8),
    Hand(i8),
    /// All of them but the thumb, from the knuckles.
    Fingers(i8),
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
    /// For indoors: what is drunk from, read, and stirred with.
    Mug,
    Book,
    Spoon,
    /// Of pie, and not theirs.
    Slice,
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

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (sync, bodies::change).in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut inks: ResMut<Assets<crate::faces::Inked>>, mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>) {
    // Bodies and heads carry their colours in the shape itself.
    let plain = materials.add(StandardMaterial { perceptual_roughness: 0.9, reflectance: 0.25, ..default() });
    // Sculpting takes a moment, so everybody is done at once.
    let people = &play.game.people;
    let bathes = |p: &Resident| p.day.iter().any(|(_, plan)| matches!(plan, tango_core::people::Plan::Round { spots, .. } if spots.iter().any(|s| s.act == Act::Soak)));
    let bodies: Vec<(bodies::Body, Option<bodies::Body>)> = std::thread::scope(|s| {
        let at_work: Vec<_> = people.iter().map(|p| s.spawn(move || (bodies::sculpt(&p.build, p.young), bathes(p).then(|| bodies::sculpt(&bodies::for_the_bath(&p.build), p.young))))).collect();
        at_work.into_iter().map(|w| w.join().expect("a body to be sculpted")).collect()
    });
    for ((who, p), (body, bath)) in people.iter().enumerate().zip(bodies) {
        let b = p.build;
        let h = b.height;
        let root = commands.spawn((Puppet { who, head: Vec2::ZERO, want: Vec2::ZERO, clock: who as f32 * 1.7, near: false, loose: false, left: 0.0 }, Transform::from_translation(p.pos), Visibility::Visible)).id();
        let mut m = Maker { commands: &mut commands, meshes: &mut meshes, root };
        let at = Transform::from_xyz;

        bodies::build(m.commands, m.meshes, &mut binds, &plain, root, who, &b, body, bath);

        // Everything on the head is made in `faces`.
        let head = m.bone(Bone::Head);
        m.commands.entity(head).insert(FaceRadius(0.17 * h));
        crate::faces::build(m.commands, m.meshes, &plain, &mut inks, root, head, &b, p.young);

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
        if p.house.is_some() {
            let glaze = paint(&mut materials, [0x2f6fa8, 0xdba628, 0xa63b30, 0x3b8a5a, 0xe9e4d6][who % 5]);
            let (page, cover, wood) = (paint(&mut materials, 0xefe8d4), paint(&mut materials, [0x7b2d35, 0x35505f, 0x3b7a5a][who % 3]), paint(&mut materials, 0xb08a5c));
            let mug = m.bone(Bone::Mug);
            m.shape(mug, Cylinder::new(0.042, 0.095), &glaze, Transform::IDENTITY);
            m.shape(mug, Torus::new(0.018, 0.034), &glaze, at(0.05, 0.0, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
            // Open, with its pages to whoever has it.
            let book = m.bone(Bone::Book);
            for s in [-1.0, 1.0] {
                let leaf = at(s * 0.062, 0.0, 0.015).with_rotation(Quat::from_rotation_y(-s * 0.3));
                m.shape(book, Cuboid::new(0.12, 0.17, 0.018), &page, leaf);
                m.shape(book, Cuboid::new(0.13, 0.185, 0.008), &cover, leaf * at(0.0, 0.0, -0.012));
            }
            let spoon = m.bone(Bone::Spoon);
            m.shape(spoon, Capsule3d::new(0.012, 0.36), &wood, Transform::IDENTITY);
            // Point first, crust in the paw.
            let (crust, plum) = (paint(&mut materials, crate::rooms_view::CRUST), paint(&mut materials, crate::rooms_view::PLUM));
            let slice = m.bone(Bone::Slice);
            for (paint, r, y, thick) in [(&plum, 0.15, 0.0, 0.03), (&crust, 0.155, 0.022, 0.014), (&crust, 0.155, -0.02, 0.01)] {
                m.shape(slice, crate::rooms_view::wedge(r, thick), paint, at(0.0, y, 0.07));
            }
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

/// Which way a limb lies, with its knees and knuckles kept level.
fn lie(along: Vec3) -> Quat {
    let y = along.normalize_or(Vec3::Y);
    let x = (Vec3::X - y * y.x).normalize_or(Vec3::Z);
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

/// How far a limb has turned from the way it was sculpted.
fn turned(from: Vec3, to: Vec3) -> Quat {
    lie(to) * lie(from).inverse()
}

/// How a hand is held: which way the palm faces, and how far the fingers
/// are curled, from 0 spread flat to about 1.4 shut on something.
#[derive(Clone, Copy)]
struct Grip {
    palm: Vec3,
    curl: f32,
    /// Bent at the wrist to lie flat on something, with the fingers this way.
    flat: Option<Vec3>,
}

impl Grip {
    fn new(palm: Vec3, curl: f32) -> Grip {
        Grip { palm, curl, flat: None }
    }

    fn flat(palm: Vec3, fingers: Vec3) -> Grip {
        Grip { palm, curl: 0.08, flat: Some(fingers) }
    }
}

fn seg(a: Vec3, b: Vec3) -> Transform {
    Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y)))
}

/// Put one leg where its joints are: hip, knee, hock and toe.
fn leg(rest: &Rest, s: i8, [hip, knee, hock, toe]: [Vec3; 4], foot: Quat, out: &mut Vec<(Bone, Transform)>) {
    let mirror = |v: Vec3| v * Vec3::new(s as f32, 1.0, 1.0);
    let bone = |from: Vec3, to: Vec3, a: Vec3, b: Vec3| Transform::from_translation(a).with_rotation(turned(mirror(to - from), b - a));
    out.push((Bone::Thigh(s), bone(rest.hip, rest.knee, hip, knee)));
    out.push((Bone::Shin(s), bone(rest.knee, rest.hock, knee, hock)));
    out.push((Bone::Meta(s), bone(rest.hock, rest.toe, hock, toe)));
    out.push((Bone::Foot(s), Transform::from_translation(toe).with_rotation(foot)));
}

/// Put one arm out from its shoulder towards where the hand is wanted.
/// Returns where the hand got to.
#[allow(clippy::too_many_arguments)]
fn arm(rest: &Rest, h: f32, torso: Quat, shoulder: Vec3, want: Vec3, pole: Vec3, grip: Grip, s: i8, out: &mut Vec<(Bone, Transform)>) -> Vec3 {
    let sf = s as f32;
    let fingers = grip.flat.map(Vec3::normalize);
    let (elbow, along, wrist, hand) = match fingers {
        Some(way) => {
            let (elbow, wrist) = reach(shoulder, want - way * PALM * h, UPPER * h, FORE * h, pole);
            (elbow, (wrist - elbow).normalize_or(Vec3::NEG_Y), wrist, wrist + way * PALM * h)
        }
        None => {
            let (elbow, hand) = reach(shoulder, want, UPPER * h, (FORE + PALM) * h, pole);
            let along = (hand - elbow).normalize_or(Vec3::NEG_Y);
            (elbow, along, hand - along * PALM * h, hand)
        }
    };
    // Each part swings from the last by the shortest way round, then the
    // forearm rolls to bring the palm about.
    let (down, palm) = (rest.arm * Vec3::new(sf, 1.0, 1.0), rest.palm * Vec3::new(sf, 1.0, 1.0));
    let upper = torso * Quat::from_rotation_arc(down, torso.inverse() * (elbow - shoulder).normalize_or(Vec3::NEG_Y));
    let fore = Quat::from_rotation_arc(upper * down, along) * upper;
    let (is, to) = (fore * palm, grip.palm.reject_from_normalized(along));
    let roll = if to.length() < 0.2 { 0.0 } else { is.cross(to).dot(along).atan2(is.dot(to)) };
    let mut turn = Quat::from_axis_angle(along, roll) * fore;
    if let Some(way) = fingers {
        let basis = |a: Vec3, n: Vec3| Quat::from_mat3(&Mat3::from_cols(a, n, a.cross(n)));
        turn = basis(way, grip.palm.reject_from_normalized(way).normalize_or(Vec3::Y)) * basis(down, palm).inverse();
    }
    let ahead = turn * down;
    let wrap = turn * down.cross(palm).normalize();
    out.push((Bone::Upper(s), Transform::from_translation(shoulder).with_rotation(upper)));
    out.push((Bone::Fore(s), Transform::from_translation(elbow).with_rotation(Quat::from_axis_angle(along, roll * 0.5) * fore)));
    out.push((Bone::Hand(s), Transform::from_translation(wrist).with_rotation(turn)));
    out.push((Bone::Fingers(s), Transform::from_translation(wrist + ahead * rest.knuckle.distance(rest.wrist) * 0.1 * h).with_rotation(Quat::from_axis_angle(wrap, grip.curl) * turn)));
    hand
}

/// Which way somebody is lying, sitting or leaning: up their back, and out of their chest.
fn frame(up: Vec3, front: Vec3) -> Quat {
    let y = up.normalize_or(Vec3::Y);
    let z = -(front - y * front.dot(y)).normalize_or(y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
}

/// How the head sits before it looks at anything, in the figure's own
/// space: partway back to level from however the rest of them has ended up.
fn head_frame(p: &Resident, body: &Body) -> Quat {
    let to_local = Quat::from_rotation_y(p.heading);
    let neck = (body.head() - body.chest()).normalize_or(Vec3::Y) + (body.chest() - body.pelvis()).normalize_or(Vec3::Y);
    let torso = frame(to_local * neck, to_local * body.front);
    torso.slerp(Quat::IDENTITY, if torso.angle_between(Quat::IDENTITY) < 1.9 { 0.55 } else { 0.2 })
}

/// The pose of somebody who is not in charge of themselves: `body` says
/// where hips, chest, hands and feet have been thrown, and the rest of
/// them is hung on that.
fn thrown(p: &Resident, body: &Body, t: f32, head: Vec2, out: &mut Vec<(Bone, Transform)>) {
    let b = &p.build;
    let (h, k) = (b.height, b.bulk);
    let rest = Rest::new(b);
    let to_local = Quat::from_rotation_y(p.heading);
    let local = |world: Vec3| to_local * (world - p.pos);
    let upright = matches!(p.doing, Doing::Reeling(_));
    let pelvis = local(body.pelvis());
    let up = (local(body.chest()) - pelvis).normalize_or(Vec3::Y);
    let front = to_local * body.front;
    let torso = frame(up, front);
    let spine = pelvis + up * 0.03 * h;
    let chest = spine + up * 0.29 * h;
    let feet = body.feet().map(local);
    // On their feet the hips stay over them; down, they go with the back.
    let hips = if upright { Quat::IDENTITY.slerp(torso, 0.35) } else { torso };
    out.push((Bone::Pelvis, Transform::from_translation(pelvis).with_rotation(hips)));
    out.push((Bone::Torso, Transform::from_translation(spine).with_rotation(torso)));

    for (n, s) in [-1i8, 1].into_iter().enumerate() {
        let sf = s as f32;
        let hip = pelvis + hips * Vec3::new(sf * 0.075 * h * k, 0.0, 0.0);
        // Stood on it, a foot is flat. Thrown out in front, it is on its heel with the toes up.
        let along = (hip - feet[n]).normalize_or(Vec3::Y);
        let stood = ((along.y - 0.45) / 0.35).clamp(0.0, 1.0);
        let easy = Vec3::new(0.0, 0.125, 0.08).normalize();
        let shank = (along + Vec3::Y * 0.55).normalize_or(Vec3::Y).lerp(easy, stood).normalize_or(easy);
        let toe = feet[n] + Vec3::Y * 0.012 * h * (1.0 - stood);
        let bend = (front + Vec3::Y * (1.3 * (1.0 - stood)) + hips * Vec3::X * sf * 0.3).normalize_or(Vec3::Y);
        let (knee, hock) = reach(hip, toe + shank * META * h, THIGH * h, SHIN * h, bend);
        leg(&rest, s, [hip, knee, hock, hock - shank * META * h], Quat::from_rotation_arc(easy, shank), out);
    }

    // The tail goes out against the fall, drags behind the rest of them,
    // and lies along the ground once it gets there.
    let pace = to_local * body.pace();
    let lean = Vec3::new(up.x, 0.0, up.z);
    let mut at = pelvis + hips * Vec3::new(0.0, -0.01 * h, 0.062 * h * k);
    for i in 0..TAIL {
        let f = i as f32 / TAIL as f32;
        let lash = if upright { (t * 9.0 - f * 3.0).sin() * 0.35 * f } else { (t * 0.9 - f * 2.0).sin() * 0.06 * f };
        let away = hips * Vec3::new(lash, -0.5 + f, 1.0) - lean * (0.9 * f) - pace * (0.12 * f) - Vec3::Y * if upright { 0.0 } else { 0.5 };
        let mut next = at + away.normalize_or(Vec3::Z) * (b.tail * h / TAIL as f32);
        next.y = next.y.max(tail_radius(b, (i + 1) as f32 / TAIL as f32) * 0.1 * h + 0.02);
        out.push((Bone::Tail(i), Transform::from_translation(at).with_rotation(turned(rest.along_tail, next - at))));
        at = next;
    }

    let neck = chest + torso * Vec3::new(0.0, 0.05 * h, -0.008 * h);
    let level = head_frame(p, body);
    let skull = neck + level * Vec3::new(0.0, 0.085 * h, -0.02 * h);
    out.push((Bone::Nape, Transform::from_translation(neck).with_rotation(torso.slerp(level, 0.5) * Quat::from_rotation_y(-head.x * 0.5) * Quat::from_rotation_x(head.y * 0.4))));
    // Sat there a moment, they shake their head clear.
    let shake = match p.doing {
        Doing::Sprawled(t) if (1.2..2.0).contains(&t) => ((t - 1.2) * TAU * 3.0).sin() * 0.28,
        _ => 0.0,
    };
    let look = level * Quat::from_rotation_y(-head.x - shake) * Quat::from_rotation_x(head.y);
    out.push((Bone::Head, Transform::from_translation(skull).with_rotation(look).with_scale(Vec3::splat(head_scale(p.young)))));

    for (n, s) in [-1i8, 1].into_iter().enumerate() {
        let sf = s as f32;
        let shoulder = chest + torso * Vec3::new(sf * 0.11 * h * k, -0.025 * h, 0.0);
        let want = local(body.hands()[n]);
        // Fingers spread in the air, flat on whatever stops them.
        let low = !upright && want.y < 0.07 * h;
        let ahead = torso * Vec3::new(sf * 0.5, 0.0, -1.0);
        let (want, grip) = if low {
            (want + Vec3::Y * 0.02 * h, Grip::flat(Vec3::NEG_Y, Vec3::new(ahead.x, 0.0, ahead.z).normalize_or(Vec3::NEG_Z)))
        } else {
            (want, Grip::new(torso * Vec3::NEG_Z, if p.carrying.is_some() { 0.3 } else { 0.0 }))
        };
        arm(&rest, h, torso, shoulder, want, torso * Vec3::new(sf * 0.6, -0.3, 0.7), grip, s, out);
    }
    // Whatever tool they were using is not what they are thinking about.
    let gone = Transform::from_scale(Vec3::ZERO);
    out.extend([Bone::Rod, Bone::Line, Bone::Float, Bone::Block, Bone::Brush, Bone::Hammer, Bone::Pack, Bone::Crank, Bone::Tongue, Bone::Mug, Bone::Book, Bone::Spoon, Bone::Slice].map(|tool| (tool, gone)));
}

/// A swing of the right foot at a ball.
#[derive(Clone, Copy)]
struct Boot {
    /// How far into it they are, 0 to 1 and back.
    on: f32,
    /// Drawn back is -1, and right out in front 1.
    out: f32,
    /// Off the ground, in heights.
    lift: f32,
}

impl Boot {
    /// Back, through the ball at `STRIKE`, up after it and down again.
    fn at(t: f32) -> Boot {
        use tango_core::people::kickabout::{STRIKE, SWING};
        let on = (t / 0.06).min((SWING - t) / 0.12).clamp(0.0, 1.0);
        let through = STRIKE * 0.45;
        let ease = |k: f32| k * k * (3.0 - 2.0 * k);
        let out = -1.0 + 2.0 * ease(((t - through) / (STRIKE * 1.5 - through)).clamp(0.0, 1.0));
        Boot { on, out: out * on, lift: on * (0.03 + if out < 0.0 { 0.07 * out * out } else { 0.12 * out * out }) }
    }
}

/// Where every bone is, in the figure's own space: feet at the origin,
/// facing -z.
fn pose(p: &Resident, t: f32, head: Vec2, carried: Option<(Vec3, f32)>, grips: Option<[Vec3; 2]>, sea: f32, out: &mut Vec<(Bone, Transform)>) {
    if let Some(body) = &p.body {
        return thrown(p, body, t, head, out);
    }
    let b = &p.build;
    let (h, k) = (b.height, b.bulk);
    let rest = Rest::new(b);
    let cycle = 0.78 * h;
    let now = p.now(0.0);
    let ph = now.stride / cycle * TAU;
    let boot = if let Doing::Kicking(at) = p.doing { Some(Boot::at(at)) } else { None };
    // Off the other foot, which stays where it was put.
    let walk = (p.speed / 0.5).clamp(0.0, 1.0) * (1.0 - boot.map_or(0.0, |b| b.on));
    // Over the moon: a dip, and off the ground with both feet.
    let hop = if let Doing::Cheering(at) = p.doing { (at * 9.0).sin() * (at / 0.15).min(1.0) * (1.0 - walk) } else { 0.0 };
    let up = hop.max(0.0) * 0.13 * h;
    // Sat on a thwart with a paddle is not a crouch: the seat takes the weight.
    let rowing = p.doing == Doing::Rowing;
    // Nor is sat flat on the deck of a sled, legs out in front.
    let sled = p.ride().map(|r| (r, if let Doing::Sledding(at) = p.doing { (at / SEATED).min(1.0) } else { 0.0 }));
    let flat = sled.map_or(0.0, |(_, on)| on * on * (3.0 - 2.0 * on));
    let (c, sit) = if rowing { (0.0, now.crouch) } else if sled.is_some() { (0.0, flat) } else { (now.crouch, 0.0) };
    // Hands to the boards when it swings, and up in the air when it flies.
    let whee = sled.map_or(0.0, |(r, _)| ((r.pace - 1.6) / 0.8).clamp(0.0, 1.0) * (1.0 - r.slip * 4.0).clamp(0.0, 1.0));
    let thrown = sled.map_or(Vec2::ZERO, |(r, _)| r.sway.clamp_length_max(0.8));
    // Stopped for a word, the work waits.
    let busy = p.talk.is_none_or(|t| t.passing);
    let act = p.act().filter(|_| busy);
    // A child at a rover's lens is down on all fours, then up on their
    // haunches with a thumb in each ear and their tongue out, and down again.
    let peer = p.peering();
    let pulling = peer.is_some_and(|at| at > 1.4 && (at - 1.4).rem_euclid(3.4) < 2.1);
    let down = if peer.is_some() && !pulling { 1.0 } else { 0.0 };
    let fleeing = matches!(p.doing, Doing::Scattering(_));
    // Running, the whole body goes into it.
    let run = ((p.speed / (0.66 * h) - 1.6) / 1.2).clamp(0.0, 1.0);
    let to_local = Quat::from_rotation_y(now.heading);
    let local = |world: Vec3| to_local * (world - now.pos);
    let sway = (t * 0.9).sin() * (1.0 - walk);
    // Having a word with somebody, on their feet or off them.
    let chat = p.talk.filter(|t| !t.passing);
    // Or up in front of a whole room of them.
    let tale = p.tale().filter(|t| p.telling() && !t.laughing() && t.beat() != Tale::ANSWER);
    let telling = tale.is_some() || chat.is_some_and(|t| t.speaking()) || matches!(p.doing, Doing::Asking(at) if at > 0.0 && at < LINE);
    let laughing = p.merry() || chat.is_some_and(|t| t.laughing());

    let pelvis = Vec3::new(0.012 * h * sway * (1.0 - sit), h * (0.5 - 0.21 * c - 0.35 * sit - 0.05 * flat - 0.05 * down * c) + 0.012 * h * walk * (2.0 * ph).cos() + if act == Some(Act::Dance) { 0.03 * h * (t * 7.0).sin().abs() } else { 0.0 } + up + 0.05 * h * hop.min(0.0), 0.05 * h * c);
    // On a bench: back over the seat and down onto it, leaning out over
    // the feet on the way, as anybody has to who is not to fall.
    let seat = now.seat * now.seat * (3.0 - 2.0 * now.seat);
    let halfway = (now.seat * PI).sin();
    let pelvis = pelvis.lerp(Vec3::new(0.0, SEAT + 0.05 * h, PERCH - 0.02 * h), seat);
    let at_hull = matches!(act, Some(Act::Sand | Act::Paint));
    // The back goes into each stroke.
    let pull = if grips.is_some() { 0.1 * (t * std::f32::consts::TAU / 1.7).sin() } else { 0.0 };
    // Getting their breath back, all of them heaves.
    let heave = if matches!(p.doing, Doing::Puffing(_)) { 0.06 * (t * 7.0).sin() } else { 0.0 };
    let lean = 0.05 + heave + 0.9 * c + 0.2 * sit + pull + 0.07 * walk + if at_hull { 0.1 } else { 0.0 } + 0.5 * down * c - if pulling { 0.35 } else { 0.0 } + 0.2 * run + 0.55 * halfway + 0.06 * seat - if matches!(p.doing, Doing::Hauling(_) | Doing::Dumping(_)) { 0.16 * (1.0 - c) } else { 0.0 } + if laughing { 0.12 + 0.05 * (t * 17.0).sin() } else { 0.0 } - boot.map_or(0.0, |b| 0.22 * b.out.max(0.0));
    let twist = 0.1 * walk * ph.sin() + boot.map_or(0.0, |b| 0.3 * b.out);
    // Sat in a sled they are flung about from the hips up.
    let torso = Quat::from_rotation_z(-0.9 * thrown.x) * Quat::from_rotation_y(twist) * Quat::from_rotation_x(-lean + 0.25 * flat + 0.6 * thrown.y);
    let spine = pelvis + Vec3::Y * 0.03 * h;
    let chest = spine + torso * Vec3::Y * 0.29 * h;
    out.push((Bone::Pelvis, Transform::from_translation(pelvis).with_rotation(Quat::from_rotation_x(-lean * 0.35))));
    out.push((Bone::Torso, Transform::from_translation(spine).with_rotation(torso)));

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
        let brace = if matches!(p.doing, Doing::Pushing(_) | Doing::Bracing(_)) { sf * 0.11 * h * (1.0 - walk) } else { 0.0 };
        let toe = Vec3::new(sf * (0.085 + 0.015 * seat) * h * k, 0.09 * h * lift * walk, (-0.03 - sf * 0.025 * (1.0 - walk) - 0.2 * sit - 0.14 * flat) * h + along * walk + brace);
        let boot = boot.filter(|_| s > 0);
        let toe = toe + Vec3::Y * up + boot.map_or(Vec3::ZERO, |b| Vec3::new(-0.03 * b.on, b.lift, -0.3 * b.out) * h);
        let shank = Vec3::new(0.0, 0.125 + 0.03 * lift * walk, 0.08 - 0.03 * c).normalize() * META * h;
        let hip = pelvis + Vec3::new(sf * 0.075 * h * k, 0.0, 0.0);
        // Sat down, the knees come up in front, not out through the planking.
        let (knee, hock) = reach(hip, toe + shank, THIGH * h, SHIN * h, Vec3::new(sf * 0.25, 0.0, -1.0).lerp(Vec3::new(sf * 0.1, 1.0, -0.2), sit));
        let toe = hock - shank;
        leg(&rest, s, [hip, knee, hock, toe], Quat::from_rotation_x(-0.5 * lift * walk + boot.map_or(0.0, |b| 0.7 * b.out)), out);
    }

    // The tail hangs off the hips, swings against the stride, and comes up
    // to balance the body when it leans right over.
    let mut at = pelvis + Vec3::new(0.0, -0.01 * h, 0.062 * h * k);
    // Sat with a wall close behind, it goes round to the side nobody is on.
    let tuck = match p.room.as_ref().map(|r| r.place) {
        // The pub's tables stand the other way about.
        Some(Place::Table(n)) if p.out_for_the_evening() => if matches!(n % 4, 0 | 3) { -1.45 * seat } else { 1.45 * seat },
        Some(Place::Table(1 | 2) | Place::Settee(1)) => -1.45 * seat,
        Some(Place::Table(_) | Place::Settee(_)) => 1.45 * seat,
        // Along the bench, and not out through the side of the truck.
        _ if p.in_truck() => 1.45 * seat,
        _ => 0.0,
    };
    for i in 0..TAIL {
        let f = i as f32 / TAIL as f32;
        let pitch =-0.8 + 1.15 * f + 0.55 * c + 1.0 * sit + (0.75 - 1.5 * f) * seat + 0.1 * walk + 0.04 * (t * 0.6 + f).sin();
        // And wags when there is a rover to look at.
        let wag = if peer.is_some() { (t * 8.0 - i as f32 * 0.5).sin() * 0.3 * (0.3 + f) } else { 0.0 };
        let yaw = (ph - i as f32 * 0.7).sin() * 0.24 * walk + (t * 0.7 - i as f32 * 0.55).sin() * 0.09 * (0.3 + f) - twist + wag + tuck * (0.45 + 0.35 * i as f32).min(1.0);
        let along = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
        let mut next = at + along * (b.tail * h / TAIL as f32);
        next.y = next.y.max(tail_radius(b, (i + 1) as f32 / TAIL as f32) * 0.1 * h + 0.02);
        out.push((Bone::Tail(i), Transform::from_translation(at).with_rotation(turned(rest.along_tail, next - at))));
        at = next;
    }

    let neck = chest + torso * Vec3::new(0.0, 0.05 * h, -0.008 * h);
    let skull = neck + Vec3::new(0.0, 0.085 * h, -0.02 * h - 0.03 * h * c);
    // The neck goes some of the way round with the head.
    out.push((Bone::Nape, Transform::from_translation(neck).with_rotation(Quat::from_rotation_y(-head.x * 0.5) * Quat::from_rotation_x(head.y * 0.4))));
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
        let tip = face.transform_point(crate::faces::tongue_root(b, true));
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

    // At the table: a mug stood on it, and every so often a mouthful.
    let top = tango_core::people::rooms::TABLE.y;
    let stood = Vec3::new(0.09 * h, top + 0.055, -0.17);
    let sip = {
        let at = (t * 0.12 + p.build.height * 7.0).rem_euclid(1.0);
        let up = ((at - 0.55) / 0.12).min((0.95 - at) / 0.12).clamp(0.0, 1.0);
        up * up * (3.0 - 2.0 * up)
    };
    // On their feet it stays in the hand, talking or not.
    let standing = p.act() == Some(Act::Drink);
    let stood = if standing { chest + Vec3::new(0.1 * h, -0.12 * h, -0.19 * h) } else { stood };
    let sip = if matches!(act, Some(Act::Eat | Act::Drink)) && !laughing { sip } else { 0.0 };
    let mug = stood.lerp(skull + Vec3::new(0.0, -0.045 * h, -0.17 * h), sip);
    // A slice, held up under the chin and every few seconds a bite. Being
    // caught stops it halfway.
    let nibbling = p.act() == Some(Act::Nibble);
    let bite = if p.fright().is_some() { 0.45 - 0.4 * p.hushing() } else { (((t * 0.33).rem_euclid(1.0) - 0.45) / 0.1).min((0.92 - (t * 0.33).rem_euclid(1.0)) / 0.12).clamp(0.0, 1.0) };
    let slice = (chest + Vec3::new(0.07 * h, -0.06 * h, -0.2 * h)).lerp(skull + Vec3::new(0.02 * h, -0.05 * h, -0.2 * h), bite);
    let hush = p.hushing();
    let book = chest + Vec3::new(0.0, -0.07 * h, -0.23 * h);
    // The pan on the hob, and the spoon going round in it.
    let stir = Vec3::new(0.1 + 0.05 * (t * 3.1).sin(), 1.06, -0.7 + 0.05 * (t * 3.1).cos());

    // The left hand is spoken for if there is an umbrella in it, and both
    // of them are when the wind wants it.
    let brolly = p.holds_brolly(&now).filter(|held| !held.tucked);
    let wrestling = matches!(p.doing, Doing::Wrestling(_));

    let mut hands = [Vec3::ZERO; 2];
    for (n, s) in [-1i8, 1].into_iter().enumerate() {
        let sf = s as f32;
        let shoulder = chest + torso * Vec3::new(sf * 0.11 * h * k, (-0.025 + 0.03 * shrug) * h, 0.0);
        let hang = shoulder + Vec3::new(sf * 0.035 * h, -0.325 * h, (-0.02 - sf * ph.cos() * 0.1 * walk) * h);
        let mut pole = Vec3::new(sf * 0.6, -0.6, 0.7);
        // At ease: palm to the thigh, fingers half curled.
        let inwards = Vec3::X * -sf;
        let mut grip = Grip::new(inwards, 0.5);
        let want = if let (Some(grips), false) = (grips, s > 0 && p.wave > 0.0) {
            // Left hand over the top of the shaft, right hand low by the blade.
            grip = Grip::new(Vec3::new(inwards.x, 0.0, -0.6), 1.3);
            local(grips[if s < 0 { 0 } else { 1 }])
        } else if let (Some(held), true) = (brolly, s < 0 || wrestling) {
            pole = Vec3::new(sf * 0.7, -0.9, 0.2);
            grip = Grip::new(Vec3::new(inwards.x, 0.0, -0.4), 1.25);
            local(held.hand) + to_local * (held.rot * Vec3::Y) * if s > 0 { 0.1 } else { 0.0 }
        } else if p.holding_rover() {
            // Under either end of it, with the elbows in.
            pole = Vec3::new(sf * 0.35, -0.8, 0.5);
            grip = Grip::new(Vec3::new(inwards.x, 0.5, 0.0), 0.45);
            local(p.hold.hands[n])
        } else if let Doing::SeeingOff(at) = p.doing {
            // Arms still out after it, then a hand up against the light, and
            // then the two of them brushed off against each other.
            let ease = |from: f32, to: f32| ((at - from) / (to - from)).clamp(0.0, 1.0);
            let (shade, dust, done) = (ease(0.4, 0.8), ease(1.8, 2.1), ease(3.0, 3.4));
            let out = shoulder + Vec3::new(sf * 0.05, 0.1, -0.27) * h;
            let brow = if s > 0 { skull + Vec3::new(0.05, 0.045, -0.12) * h } else { hang };
            let clap = chest + Vec3::new(sf * 0.02, -0.06 + sf * 0.028 * (t * 15.0).sin(), -0.2) * h;
            pole = Vec3::new(sf * 0.8, -0.7, 0.3);
            grip = if dust > 0.5 { Grip::flat(Vec3::X * -sf, Vec3::new(0.0, 0.5, -1.0)) } else if shade > 0.5 && s > 0 { Grip::flat(Vec3::NEG_Y, Vec3::new(-1.0, 0.0, -0.3)) } else { Grip::new(inwards, 0.1) };
            out.lerp(brow, shade).lerp(clap, dust).lerp(hang, done)
        } else if matches!(p.doing, Doing::Bracing(_)) {
            // Both palms out flat to meet it.
            grip = Grip::flat(Vec3::NEG_Z, Vec3::new(sf * 0.15, 1.0, 0.0));
            local(p.hold.hands[n])
        } else if matches!(p.doing, Doing::Chasing) {
            // Both arms out for it, and not getting there.
            pole = Vec3::new(sf * 0.8, -0.5, 0.3);
            grip = Grip::new(Vec3::new(inwards.x * 0.5, -0.5, -0.4), 0.05);
            shoulder + Vec3::new(sf * (0.05 + 0.03 * (t * 11.0 + sf).sin()), -0.02 + 0.05 * (t * 13.0 + sf * 1.4).sin(), -0.29) * h
        } else if matches!(p.doing, Doing::Puffing(_)) && carried.is_none() && shrug == 0.0 {
            // Paws on their knees.
            pole = Vec3::new(sf, -0.2, 0.4);
            grip = Grip::flat(Vec3::NEG_Y, Vec3::new(-sf * 0.25, -0.25, -1.0));
            Vec3::new(sf * 0.1 * h * k, 0.27 * h, -0.13 * h)
        } else if let (Some((at, half)), false) = (carried, s > 0 && p.wave > 0.0 && p.basket.is_some()) {
            grip.curl = 0.25;
            at + Vec3::new(sf * (half + 0.02), 0.0, 0.0)
        } else if let Some(pack) = pack {
            // One hand holds the pack to the flank, the other goes round with the crank.
            grip.curl = 1.1;
            if s < 0 { pack + Vec3::new(-0.07, 0.07, 0.0) } else { pack + Vec3::new(0.14, 0.0, 0.0) + Quat::from_rotation_x(wind) * Vec3::Y * 0.08 }
        } else if let Some(at) = p.reach {
            grip.curl = 0.35;
            local(at) + Vec3::new(sf * 0.1, 0.02, 0.0)
        } else if sled.is_some() && !(s > 0 && (p.wave > 0.0 || pointing > 0.0)) {
            // Holding on by the side boards, or not holding on at all.
            let board = Vec3::new(sf * 0.2, 0.1, -0.16);
            let up = shoulder + torso * Vec3::new(sf * 0.12 * h, (0.27 + 0.03 * (t * 13.0 + sf * 1.3).sin()) * h, -0.04 * h);
            pole = Vec3::new(sf, -0.3, 0.4);
            grip = Grip::new(Vec3::new(inwards.x, 0.0, -whee), 1.2 * (1.0 - whee));
            hang.lerp(board, flat).lerp(up, whee)
        } else if p.wave > 0.0 && s > 0 {
            pole = Vec3::new(1.0, -0.3, 0.2);
            grip = Grip::new(Vec3::NEG_Z, -0.1);
            shoulder + Vec3::new((0.11 + 0.07 * (t * 10.0).sin()) * h, 0.2 * h, -0.05 * h)
        } else if pulling {
            // A thumb in each ear and the fingers going.
            pole = Vec3::new(sf, -0.4, 0.3);
            grip = Grip::new(Vec3::NEG_Z, 0.25 * (t * 13.0).sin());
            skull + Vec3::new(sf * 0.15 * h, (0.03 + 0.025 * (t * 11.0 + sf).sin()) * h, 0.0)
        } else if peer.is_some() {
            // Both hands flat on the ground, either side of the nose.
            pole = Vec3::new(sf * 0.8, 0.3, 0.6);
            grip = Grip::flat(Vec3::NEG_Y, Vec3::new(sf * 0.2, 0.0, -1.0));
            Vec3::new(sf * 0.13 * h, 0.035 * h, shoulder.z - 0.06 * h)
        } else if let Some(b) = boot {
            // Out to the side to balance it, each going the other way from its leg.
            pole = Vec3::new(sf, -0.5, 0.5);
            grip = Grip::new(inwards, 0.6);
            hang.lerp(shoulder + torso * Vec3::new(sf * 0.17, -0.17, 0.17 * sf * b.out) * h, b.on)
        } else if fleeing || matches!(p.doing, Doing::Cheering(_)) {
            // Both arms in the air, all the way.
            pole = Vec3::new(sf, -0.2, 0.2);
            grip = Grip::new(Vec3::NEG_Z, 0.0);
            shoulder + Vec3::new(sf * 0.13 * h, (0.27 + 0.04 * (t * 15.0 + sf * 1.3).sin()) * h, -0.03 * h)
        } else if let (Some(at), true) = (p.pointing_at(), pointing > 0.0 && s > 0) {
            // The whole arm out straight at it, a little above level so it reads from behind.
            let to = local(at) - shoulder;
            let level = Vec3::new(to.x, (to.y / to.xz().length().max(1.0)).clamp(-0.3, 0.5) * to.xz().length() + 0.08 * to.xz().length(), to.z).normalize_or(Vec3::NEG_Z);
            pole = Vec3::new(0.3, -1.0, 0.0);
            grip.curl = 0.5 * (1.0 - pointing);
            hang.lerp(shoulder + level * (UPPER + FORE) * h, pointing)
        } else if shrug > 0.0 {
            pole = Vec3::new(sf * 0.2, -1.0, 0.6);
            grip = Grip::new(inwards.lerp(Vec3::Y, shrug), 0.5 - 0.4 * shrug);
            hang.lerp(shoulder + Vec3::new(sf * 0.2 * h, -0.05 * h, -0.12 * h), shrug)
        } else if hush > 0.0 && s < 0 {
            // A finger to the muzzle.
            pole = Vec3::new(-0.7, -0.8, 0.1);
            grip = Grip::new(Vec3::new(0.5, 0.0, 0.8), 0.9);
            hang.lerp(skull + Vec3::new(-0.01 * h, -0.1 * h, -0.19 * h), hush)
        } else if nibbling {
            pole = Vec3::new(sf * 0.6, -1.0, 0.1);
            grip = Grip::new(inwards.lerp(Vec3::Y, 0.4), 0.9);
            // The other one under it, for the crumbs.
            if s > 0 { slice + Vec3::new(0.02, -0.02, 0.02) } else { chest + Vec3::new(0.0, -0.11 * h, -0.19 * h) }
        } else if standing && s > 0 {
            pole = Vec3::new(0.8, -0.9, 0.2);
            grip = Grip::new(inwards, 0.9);
            mug + Vec3::new(0.045, 0.0, 0.01)
        } else if telling {
            // Both hands help tell it: up from the sides, palms open, never quite together.
            let beat = t * 2.6 + sf * 0.9 + p.pos.x;
            let big = 0.5 + 0.5 * (t * 0.7 + p.pos.z).sin();
            pole = Vec3::new(sf * 0.8, -0.7, 0.4);
            grip = Grip::new(Vec3::new(inwards.x * 0.5, 0.8, -0.3), 0.25 + 0.2 * beat.cos());
            let lift = if s > 0 { 1.0 } else { big };
            hang.lerp(chest + torso * Vec3::new(sf * (0.13 + 0.05 * beat.sin()) * h, (-0.13 + 0.045 * (beat * 1.3).sin()) * h, (-0.17 - 0.03 * beat.cos()) * h), lift)
        } else if act == Some(Act::Eat) {
            if s > 0 {
                pole = Vec3::new(0.8, -0.7, 0.2);
                grip = Grip::new(inwards, 0.9);
                hang.lerp(mug + Vec3::new(0.045, 0.0, 0.01), seat)
            } else {
                grip = Grip::flat(Vec3::NEG_Y, Vec3::new(0.35, 0.0, -1.0));
                hang.lerp(Vec3::new(-0.1 * h, top + 0.025, -0.14), seat)
            }
        } else if act == Some(Act::Read) {
            pole = Vec3::new(sf * 0.6, -1.0, 0.1);
            grip = Grip::new(inwards, 0.8);
            hang.lerp(book + Vec3::new(sf * 0.115, -0.03, 0.01), seat)
        } else if seat > 0.0 {
            // Paws on their knees.
            grip = Grip::flat(Vec3::NEG_Y, Vec3::new(-sf * 0.25, -0.25, -1.0));
            hang.lerp(Vec3::new(sf * 0.085 * h * k, SEAT + 0.13 * h, PERCH - 0.2 * h), seat)
        } else if chat.is_some() {
            hang
        } else {
            grip = match act {
                // Pinching a peg, or spread to the warmth.
                Some(Act::Hang) => Grip::new(Vec3::NEG_Z, 0.9),
                Some(Act::Warm) => Grip::flat(Vec3::new(0.0, -0.75, -0.6), Vec3::new(0.0, 0.6, -0.75)),
                // Round a tool, or flat on whatever is being steadied.
                Some(Act::Sand | Act::Paint) if s > 0 => Grip { curl: 0.5, ..Grip::flat(Vec3::NEG_Z, Vec3::new(-0.35, 1.0, 0.0)) },
                Some(Act::Sand | Act::Paint) => Grip::flat(Vec3::NEG_Z, Vec3::new(-0.4, 1.0, 0.0)),
                Some(Act::Mend) if s < 0 => Grip::flat(Vec3::NEG_Z, Vec3::new(-0.3, 1.0, 0.0)),
                Some(Act::Fish | Act::Mend) => Grip::new(inwards, 1.35),
                Some(Act::Sort | Act::Tinker) => Grip::new(Vec3::new(inwards.x, -0.6, 0.0), 0.7),
                Some(Act::Listen) if s > 0 => Grip::new(Vec3::NEG_Z, 0.2),
                Some(Act::Cook) => Grip::new(inwards, 1.2),
                Some(Act::Dance) => Grip::new(Vec3::new(inwards.x * 0.4, if s > 0 { -1.0 } else { 1.0 }, 0.0), 0.6),
                Some(Act::Play) => Grip::new(Vec3::new(inwards.x, -0.8, 0.0), 0.5),
                Some(Act::Serve) => Grip::flat(Vec3::NEG_Y, Vec3::new(-sf * 0.2, 0.0, -1.0)),
                _ => grip,
            };
            match act {
                Some(Act::Sand | Act::Paint) if s > 0 => Vec3::new((0.02 + 0.14 * (t * 3.4).sin()) * h, (0.36 + 0.04 * (t * 1.3).sin()) * h, -0.33 * h),
                Some(Act::Sand | Act::Paint) => Vec3::new(-0.1 * h, 0.42 * h, -0.3 * h),
                Some(Act::Sort) => Vec3::new(sf * 0.07 * h, (0.2 + sf * 0.05 * (t * 2.2).sin()) * h, -0.27 * h),
                Some(Act::Tinker) => Vec3::new(sf * 0.06 * h, (0.14 + 0.02 * (t * 4.0 + sf).sin()) * h, -0.24 * h),
                // Along the line from one peg to the next, and down for the one after.
                Some(Act::Hang) => {
                    let peg = (t * 0.55).rem_euclid(1.0);
                    let dip = ((peg - 0.72) / 0.14).clamp(0.0, 1.0) * ((1.0 - peg) / 0.14).clamp(0.0, 1.0);
                    Vec3::new((sf * 0.09 + 0.05 * (t * 0.9).sin()) * h, (0.83 + 0.012 * (t * 7.0 + sf).sin() - 0.3 * dip) * h, -0.21 * h)
                }
                Some(Act::Warm) => Vec3::new(sf * (0.075 + 0.02 * (t * 0.8).sin()) * h, (0.52 + 0.015 * (t * 1.1 + sf).sin()) * h, -0.25 * h),
                Some(Act::Fish) => Vec3::new(sf * 0.03 * h, (0.47 + sf * 0.03) * h + 0.01 * h * (t * 0.5).sin(), (-0.135 - sf * 0.035) * h),
                Some(Act::Listen) if s > 0 => skull + Vec3::new(0.1 * h, 0.0, -0.01 * h),
                // One hand flat on the board, the other bringing the hammer down on it.
                Some(Act::Mend) if s > 0 => {
                    let swing = ((t * 5.5).sin() * 0.5 + 0.5).powi(3);
                    Vec3::new(0.07 * h, (0.2 + 0.2 * swing) * h, (-0.3 + 0.1 * swing) * h)
                }
                Some(Act::Mend) => Vec3::new(-0.09 * h, 0.2 * h, -0.34 * h),
                Some(Act::Cook) if s > 0 => Vec3::new(stir.x + 0.03, stir.y + 0.2, stir.z * 0.72),
                Some(Act::Cook) => Vec3::new(-0.14 * h, 0.97, -0.4),
                // Hand in hand with whoever is opposite.
                Some(Act::Dance) => Vec3::new(sf * 0.17, 0.98 + 0.02 * (t * 7.0).sin(), 0.03 - tango_core::people::rooms::REEL),
                // One paw steadies the boat, the other sails it.
                Some(Act::Play) if s > 0 => Vec3::new((0.03 + 0.1 * (t * 1.3).sin()) * h, 0.08 * h, (-0.3 + 0.05 * (t * 2.1).sin()) * h),
                Some(Act::Play) => Vec3::new(-0.13 * h, 0.05 * h, -0.24 * h),
                // One going round on the top of the bar, the other leant on it.
                Some(Act::Serve) if s > 0 => Vec3::new(0.2 + 0.13 * (t * 2.4).sin(), COUNTER.y + 0.03, -0.62 + 0.06 * (t * 2.4).cos()),
                Some(Act::Serve) => Vec3::new(-0.24, COUNTER.y + 0.03, -0.58),
                _ => hang,
            }
        };
        hands[n] = arm(&rest, h, torso, shoulder, want, pole, grip, s, out);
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
    // The mug keeps its place on the table while they talk.
    let supper = matches!(p.act(), Some(Act::Eat | Act::Drink));
    out.push((Bone::Mug, if supper { Transform::from_translation(mug).with_rotation(Quat::from_rotation_x(0.5 * sip * (act.is_some() as u8 as f32))) } else { gone }));
    out.push((Bone::Book, if act == Some(Act::Read) && seat > 0.6 { Transform::from_translation(book).with_rotation(Quat::from_rotation_x(-0.55)) } else { gone }));
    out.push((Bone::Slice, if nibbling { Transform::from_translation(slice).with_rotation(Quat::from_rotation_y(PI) * Quat::from_rotation_x(0.2)) } else { gone }));
    out.push((Bone::Spoon, if act == Some(Act::Cook) { seg(stir, hands[1] + (hands[1] - stir) * 0.15) } else { gone }));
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
    let everybody = play.cam == crate::CamMode::Cinema || play.shot.is_some();
    let frozen = play.paused || play.waiting;
    let dt = if frozen { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    for (mut puppet, mut root, mut seen, children) in &mut roots {
        let Some(p) = play.game.people.get(puppet.who) else {
            continue;
        };
        // At home they are only there to be seen from as near as the room is.
        let shown = p.in_sight() && (p.room.is_none() || p.pos.distance(cam.0.translation) < crate::rooms_view::FAR);
        seen.set_if_neq(if shown { Visibility::Visible } else { Visibility::Hidden });
        if !shown {
            continue;
        }
        puppet.clock += dt;
        let scale = root.scale;
        let near = everybody || in_detail(cam.0, cam.1, p.pos, p.build.height);
        if puppet.near != near {
            puppet.near = near;
        }
        // They may not have had their turn for a few steps: carry them on.
        let now = play.game.shown_person(p);
        let mut to = Transform { translation: now.pos, rotation: Quat::from_rotation_y(-now.heading), scale };
        // Sat in a sled they tip and turn with it, as it is drawn.
        if let (Some(ride), Doing::Sledding(at)) = (p.ride(), p.doing)
            && let Some(sled) = play.game.items.get(ride.sled)
        {
            let (pos, rot) = play.game.shown_pose(sled.pos, sled.rot, sled.vel, sled.ang);
            let on = (at / SEATED).min(1.0).powi(3);
            to.translation = to.translation.lerp(pos + rot * sledge::seat(sled), on);
            to.rotation = to.rotation.slerp(rot, on);
        }
        // Sat in the truck, wherever the truck is drawn.
        if let (Some(truck), Doing::Aboard, Some(&(at, face))) = (&play.game.truck, p.doing, p.lift.and_then(|l| tango_core::truck::SEATS.get(l.seat?))) {
            let (pos, rot) = play.game.shown_pose(truck.pos, truck.rot, truck.vel, truck.ang);
            to.translation = pos + rot * at;
            to.rotation = rot * Quat::from_rotation_y(-face);
        }
        root.settle_within(to, if near { 0.0 } else { unseen(cam.0, cam.1, p.pos) });
        // Too far off for a nod or a stride to show: they keep their place
        // on the island and hold the pose they were last seen in.
        if !near {
            continue;
        }
        let to_local = Quat::from_rotation_y(now.heading);
        // The head turns to what they are watching, as far as a neck goes;
        // otherwise it follows the work down.
        let rest = Vec2::new(0.0, -0.45 * now.crouch - match p.act() {
            Some(Act::Sand | Act::Paint | Act::Sort | Act::Warm) => 0.25,
            Some(Act::Cook | Act::Read) => 0.42,
            Some(Act::Eat) => 0.1,
            _ => 0.0,
        });
        let want = match p.gaze {
            // Nose to the glass: the head is already down where the lens is.
            Some(_) if p.peering().is_some() => Vec2::new(0.0, -0.32),
            // From however their neck has ended up.
            Some(at) if let Some(body) = &p.body => {
                let d = head_frame(p, body).inverse() * (to_local * (at - body.head()));
                Vec2::new(d.x.atan2(-d.z).clamp(-1.1, 1.1), d.y.atan2(d.xz().length()).clamp(-0.8, 0.5))
            }
            Some(at) => {
                let d = to_local * (at - (now.pos + Vec3::Y * p.build.height * (0.92 - 0.2 * now.crouch - 0.26 * now.seat)));
                Vec2::new(d.x.atan2(-d.z).clamp(-1.3, 1.3), d.y.atan2(d.xz().length()).clamp(-1.0, 0.5))
            }
            None => rest,
        };
        let ease = if frozen { 1.0 } else { 1.0 - (-6.0 * dt).exp() };
        puppet.want = want;
        puppet.head = puppet.head.lerp(want, ease);
        let carried = p.carrying.and_then(|i| play.game.items.get(i)).map(|it| (to_local * (it.pos - now.pos), it.half.x));
        scratch.clear();
        let grips = if p.doing == Doing::Rowing { play.game.skiff.grips } else { None };
        pose(p, puppet.clock, puppet.head, carried, grips, play.game.world.water_level(p.pos.x, p.pos.z + 17.0).max(0.0), &mut scratch);
        if puppet.loose != p.body.is_some() {
            puppet.loose = p.body.is_some();
            puppet.left = 1.0;
        }
        // Knocked, it is quick. Getting up, there is no hurry.
        let mut share = 1.0;
        if puppet.left > 0.0 && !frozen {
            let done = dt / if puppet.loose { 0.1 } else { 0.28 };
            share = (done / puppet.left).min(1.0);
            puppet.left = (puppet.left - done).max(0.0);
        }
        for child in children.iter() {
            if let Ok((bone, mut t)) = bones.get_mut(child)
                && let Some((_, to)) = scratch.iter().find(|(b, _)| b == bone)
            {
                let mut to = *to;
                if share < 1.0 && t.scale.x > 0.0 && to.scale.x > 0.0 {
                    to = Transform { translation: t.translation.lerp(to.translation, share), rotation: t.rotation.slerp(to.rotation, share), ..to };
                }
                t.settle(to);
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
