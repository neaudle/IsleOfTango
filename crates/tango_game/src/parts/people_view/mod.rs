// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The islanders you can see. Each has a body sculpted from their `Build`
//! (see `bodies`), and is posed every frame from what they are doing:
//! feet that plant where the body has walked to, hands that go to the thing
//! being lifted, a head that follows what they are watching and a tail that
//! swings against the stride and lifts to balance a deep crouch. `momentum`
//! has the last word: it is what makes that pose somebody with weight.

mod bodies;
mod figures;
mod momentum;

use crate::scene::srgb;
use crate::rest::{Settle, in_detail, unseen};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bodies::{PALM, Rest, tail_radius};
use figures::{Figure, ROUGH, Sitter};
use momentum::{FLOURISH, GRASP, Momentum, cycle};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tango_core::people::balance::Body;
use tango_core::people::rooms::Place;
use tango_core::people::{Act, Doing, Kind, PERCH, Resident, SEAT};

const THIGH: f32 = 0.22;
const SHIN: f32 = 0.21;
const META: f32 = 0.15;
const UPPER: f32 = 0.17;
const FORE: f32 = 0.17;
const TAIL: usize = 6;
/// From the middle of a mug to the hand that has it.
const HANDLE: Vec3 = Vec3::new(0.07, -0.01, 0.02);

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
    pub momentum: Momentum,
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
    /// A child's tongue, for sticking out at a camera.
    Tongue,
    /// For indoors: what is drunk from and read.
    Mug,
    Book,
}

/// What people carry is painted from one pot of each colour between them.
#[derive(Default)]
struct Paints(HashMap<u32, Handle<StandardMaterial>>);

fn paint(materials: &mut Assets<StandardMaterial>, paints: &mut Paints, hex: u32) -> Handle<StandardMaterial> {
    let new = || materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 0.92, ..default() });
    paints.0.entry(hex).or_insert_with(new).clone()
}

struct Maker<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    root: Entity,
}

impl Maker<'_, '_, '_> {
    fn bone(&mut self, bone: Bone) -> Entity {
        self.hung(bone, Visibility::Inherited)
    }
    /// Something they use now and then: put away until they do.
    fn tool(&mut self, bone: Bone) -> Entity {
        self.hung(bone, Visibility::Hidden)
    }
    fn hung(&mut self, bone: Bone, seen: Visibility) -> Entity {
        let id = self.commands.spawn((bone, Transform::IDENTITY, seen)).id();
        self.commands.entity(self.root).add_child(id);
        id
    }
    fn shape(&mut self, parent: Entity, mesh: impl Into<Mesh>, material: &Handle<StandardMaterial>, at: Transform) {
        let id = self.commands.spawn((Mesh3d(self.meshes.add(mesh.into())), MeshMaterial3d(material.clone()), at)).id();
        self.commands.entity(parent).add_child(id);
    }
}

/// How big the head is drawn for the body: a child's is most of them.
fn head_scale(young: bool) -> f32 {
    if young { 1.5 } else { 1.22 }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Made>()
        .add_systems(Startup, arrive)
        .add_systems(Update, (arrive, sync).chain().in_set(crate::Stage::Show))
        .add_systems(Update, figures::tend.in_set(crate::Stage::Surroundings));
}

/// How many people there are figures of, and what those have in common.
#[derive(Resource, Default)]
struct Made {
    people: usize,
    plain: Handle<StandardMaterial>,
    paints: Paints,
}

/// Make whoever lives here and has no figure yet: everybody as the game
/// opens, and nobody after that unless more people turn up.
#[allow(clippy::too_many_arguments)]
fn arrive(mut commands: Commands, play: Res<crate::Play>, mut made: ResMut<Made>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut inks: ResMut<Assets<crate::faces::Inked>>, mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>) {
    let people = &play.game.people;
    if people.len() <= made.people {
        return;
    }
    let made = &mut *made;
    if made.people == 0 {
        // Bodies and heads carry their colours in the shape itself.
        made.plain = materials.add(StandardMaterial { perceptual_roughness: 0.9, reflectance: 0.25, ..default() });
    }
    let first = std::mem::replace(&mut made.people, people.len());
    let (plain, paints) = (made.plain.clone(), &mut made.paints);
    // Sculpting takes a moment even in rough, so everybody is done at once.
    let sitters: Vec<Sitter> = people[first..].iter().map(Sitter::new).collect();
    let shapes = figures::all_at_once(&sitters, |s| (s.sculpt(ROUGH), crate::faces::sheets(&s.build, s.young)));
    for ((who, p), (sitter, (skins, sheets))) in people.iter().enumerate().skip(first).zip(sitters.into_iter().zip(shapes)) {
        let b = p.build;
        let h = b.height;
        let root = commands.spawn((Puppet { who, head: Vec2::ZERO, want: Vec2::ZERO, clock: who as f32 * 1.7, near: false, loose: false, left: 0.0, momentum: default() }, Transform::from_translation(p.pos), Visibility::Visible)).id();
        let rough: Vec<Handle<Mesh>> = skins.into_iter().map(|skin| meshes.add(skin)).collect();
        let mut m = Maker { commands: &mut commands, meshes: &mut meshes, root };
        let at = Transform::from_xyz;

        let bodies = bodies::build(m.commands, &mut binds, &plain, root, &b, &rough[2..]);

        // Everything on the head is made in `faces`.
        let head = m.bone(Bone::Head);
        let skull = crate::faces::build(m.commands, m.meshes, &plain, &mut inks, root, head, &b, p.young, [rough[0].clone(), rough[1].clone()], sheets);
        m.commands.entity(root).insert(Figure::new(sitter, skull.into_iter().chain(bodies).collect(), rough));

        if p.house.is_some() {
            let glaze = paint(&mut materials, paints, [0x2f6fa8, 0xdba628, 0xa63b30, 0x3b8a5a, 0xe9e4d6][who % 5]);
            let (page, cover) = (paint(&mut materials, paints, 0xefe8d4), paint(&mut materials, paints, [0x7b2d35, 0x35505f, 0x3b7a5a][who % 3]));
            let mug = m.tool(Bone::Mug);
            m.shape(mug, Cylinder::new(0.056, 0.15), &glaze, Transform::IDENTITY);
            m.shape(mug, Torus::new(0.026, 0.046), &glaze, at(0.066, 0.0, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
            // Open, with its pages to whoever has it.
            let book = m.tool(Bone::Book);
            for s in [-1.0, 1.0] {
                let leaf = at(s * 0.062, 0.0, 0.015).with_rotation(Quat::from_rotation_y(-s * 0.3));
                m.shape(book, Cuboid::new(0.12, 0.17, 0.018), &page, leaf);
                m.shape(book, Cuboid::new(0.13, 0.185, 0.008), &cover, leaf * at(0.0, 0.0, -0.012));
            }
        }
        if p.young {
            let pink = paint(&mut materials, paints, 0xe8788a);
            let tongue = m.tool(Bone::Tongue);
            m.shape(tongue, Capsule3d::new(0.016 * h, 0.035 * h), &pink, Transform::from_scale(Vec3::new(1.0, 1.0, 0.5)));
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
    out.extend([Bone::Tongue, Bone::Mug, Bone::Book].map(|tool| (tool, gone)));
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

/// Over the moon: 0 to -1 down into the knees, 0 to 1 off the ground.
fn hop(at: f32, h: f32) -> f32 {
    let f = (at / (0.44 + 0.11 * h)).fract();
    if f < 0.42 {
        -(f / 0.42 * PI).sin()
    } else {
        let up = (f - 0.42) / 0.58;
        4.0 * up * (1.0 - up)
    }
}

/// Where a foot off the ground is between toe-off and landing, from 1
/// furthest back to -1 furthest forward. It leaves and lands going back
/// with the ground, so it trails on behind first and then reaches out past
/// where it will come down.
fn swing(v: f32) -> f32 {
    let (v2, v3) = (v * v, v * v * v);
    (4.0 * v3 - 6.0 * v2 + 1.0) + 1.3 * (2.0 * v3 - 3.0 * v2 + v)
}

/// Young hares run with their arms straight out behind them, like their ears.
/// It is faster.
fn arms_back(p: &Resident) -> bool {
    p.young && p.build.kind == Kind::Hare
}

/// Where every bone is, in the figure's own space: feet at the origin,
/// facing -z.
fn pose(p: &Resident, t: f32, head: Vec2, carried: Option<(Vec3, f32)>, gait: &mut Momentum, dt: f32, out: &mut Vec<(Bone, Transform)>) {
    if let Some(body) = &p.body {
        gait.let_go();
        return thrown(p, body, t, head, out);
    }
    let b = &p.build;
    let (h, k) = (b.height, b.bulk);
    let rest = Rest::new(b);
    let now = p.now(0.0);
    let ph = gait.phase * TAU;
    let boot = if let Doing::Kicking(at) = p.doing { Some(Boot::at(at)) } else { None };
    // Off the other foot, which stays where it was put.
    let walk = (p.speed / 0.5).clamp(0.0, 1.0) * (1.0 - boot.map_or(0.0, |b| b.on));
    let hop = if let Doing::Cheering(at) = p.doing { hop(at, h) * (1.0 - walk) } else { 0.0 };
    let up = hop.max(0.0) * 0.17 * h;
    let c = now.crouch;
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
    let run = gait.run;
    let shuffle = gait.shuffle(p.speed);
    let tilt = gait.lean();
    let to_local = Quat::from_rotation_y(now.heading);
    let local = |world: Vec3| to_local * (world - now.pos);
    // How long each foot is down, and where in the stride the left one is
    // right under them.
    let duty = 0.6 - 0.25 * run;
    let under = ph - duty * PI;
    // Nobody stands square for long: the weight goes over onto one leg, stays
    // there, and goes back to the other. Walking, it does so every step.
    let braced = hop != 0.0 || boot.is_some() || matches!(p.doing, Doing::Pushing(_) | Doing::Puffing(_));
    let at_ease = if braced { 0.0 } else { (1.0 - walk) * (1.0 - c) * (1.0 - now.seat) * (1.0 - shuffle) };
    let slouch = (4.0 * (t * 0.42).sin()).tanh() * at_ease;
    let onto = slouch - under.cos() * 0.45 * walk * (1.0 - 0.5 * run);
    // Having a word with somebody, on their feet or off them.
    let chat = p.talk.filter(|t| !t.passing);
    let telling = chat.is_some_and(|t| t.speaking());
    let laughing = chat.is_some_and(|t| t.laughing());

    // Vaulting over a stiff leg at a walk; at a run, down into it and off again.
    let bob = (2.0 * under).cos() * walk * (0.012 * (1.0 - run) - 0.038 * run) - 0.02 * run - 0.012 * slouch.abs();
    let pelvis = Vec3::new(
        (0.032 * onto + 0.2 * tilt.x) * h,
        h * (0.5 - 0.21 * c - 0.05 * down * c + bob - 0.1 * tilt.length() - 0.1 * gait.slope(0.0).length()) + up + 0.085 * h * hop.min(0.0),
        // Pulling up, their feet get there before the rest of them.
        (0.05 * c - 0.2 * tilt.y.min(0.0)) * h,
    );
    // On a bench: back over the seat and down onto it, leaning out over
    // the feet on the way, as anybody has to who is not to fall.
    let seat = now.seat * now.seat * (3.0 - 2.0 * now.seat);
    let halfway = (now.seat * PI).sin();
    // Chairs and tables are for grown-ups. Whoever's arms are too short for
    // it pulls the mug to the edge, sits right forward and leans over.
    let supper = matches!(p.act(), Some(Act::Eat));
    let short = if supper { (0.69 - 0.95 * (UPPER + FORE + PALM) * h).max(0.0) } else { 0.0 };
    let (nearer, forward) = (short.min(0.06), (short - 0.06).clamp(0.0, 0.15));
    let stretching = (short - 0.21).max(0.0) / (0.29 * h) * seat;
    let pelvis = pelvis.lerp(Vec3::new(0.0, SEAT + 0.05 * h, PERCH - 0.02 * h - forward), seat);
    // Getting their breath back, all of them heaves.
    let heave = if matches!(p.doing, Doing::Puffing(_)) { 0.06 * (t * 7.0).sin() } else { 0.0 };
    let lean = 0.05 + heave + 0.9 * c + 0.07 * walk + 0.5 * down * c - if pulling { 0.35 } else { 0.0 } + (if arms_back(p) { 0.5 } else { 0.24 }) * run + tilt.y - 0.22 * hop.min(0.0) + 0.55 * halfway + 0.06 * seat + stretching + if laughing { 0.12 + 0.05 * (t * 17.0).sin() } else { 0.0 } - boot.map_or(0.0, |b| 0.22 * b.out.max(0.0));
    // Shoulders against the hips, and round first into a turn.
    let twist = (0.1 + 0.12 * run) * walk * ph.cos() + boot.map_or(0.0, |b| 0.3 * b.out) - (0.07 * gait.turning).clamp(-0.3, 0.3);
    // A shrug: shoulders up, palms out, head on one side. It rises and settles.
    let shrug = (p.shrug / 0.35).min((1.9 - p.shrug) / 0.25).clamp(0.0, 1.0);
    let cock = 0.24 * shrug + if pulling { 0.34 * (t * 5.0).sin() } else { 0.0 } + 0.07 * slouch;
    let pelvis = gait.hips.to(pelvis, 0.035 * h, FLOURISH, dt);
    let bend = gait.bend.to(Vec3::new(lean, cock, 0.0), 0.12, (15.0, 0.55), dt);
    let (lean, cock) = (bend.x, bend.y);
    let torso = Quat::from_rotation_y(twist) * Quat::from_rotation_z(-1.2 * tilt.x - 0.07 * onto) * Quat::from_rotation_x(-lean);
    let hips = Quat::from_rotation_z(0.11 * onto - 0.7 * tilt.x) * Quat::from_rotation_y(-0.6 * twist * run) * Quat::from_rotation_x(-lean * 0.35);
    // Drawn out on the way up and squashed on the way down.
    let stretch = 1.0 + 0.07 * hop;
    let spine = pelvis + Vec3::Y * 0.03 * h;
    let chest = spine + torso * Vec3::Y * 0.29 * h * stretch;
    out.push((Bone::Pelvis, Transform::from_translation(pelvis).with_rotation(hips)));
    out.push((Bone::Torso, Transform::from_translation(spine).with_rotation(torso).with_scale(Vec3::new(1.0, stretch, 1.0))));

    // Each foot is on the ground where it is, not where they are.
    let slope = gait.slope(now.heading);
    let sole = Quat::from_rotation_z(slope.x.atan()) * Quat::from_rotation_x(-slope.y.atan());
    for s in [-1i8, 1] {
        let sf = s as f32;
        let u = (ph / TAU + if s < 0 { 0.0 } else { 0.5 }).rem_euclid(1.0);
        // As far as the ground goes by while it is down, so that it never slips.
        let step = 0.5 * duty * cycle(h, run);
        let v = ((u - duty) / (1.0 - duty)).max(0.0);
        let along = if u < duty { -step + 2.0 * step * u / duty } else { step * swing(v) };
        let lift = (v * PI).sin() * walk.max(shuffle);
        // Heels up behind at a run.
        let heel = (v * 1.6 * PI).sin().max(0.0) * run * walk;
        // Braced to push: one foot planted well back, until the thing moves and they step after it.
        let brace = if matches!(p.doing, Doing::Pushing(_)) { sf * 0.11 * h * (1.0 - walk) } else { 0.0 };
        // The leg with nothing on it goes out a little in front, picked up on the way.
        let idle = (-sf * slouch).clamp(0.0, 1.0);
        let narrow = 1.0 - 0.45 * run;
        let toe = Vec3::new(
            sf * ((0.085 + 0.015 * seat) * k * narrow + 0.02 * idle) * h,
            (0.09 * lift + 0.05 * run * lift + 0.09 * heel + 0.025 * (idle * PI).sin()) * h,
            (-0.03 - sf * 0.025 * (1.0 - walk) - 0.05 * idle + 0.05 * hop.max(0.0)) * h + along * walk + brace,
        );
        let boot = boot.filter(|_| s > 0);
        let toe = toe + Vec3::Y * up + boot.map_or(Vec3::ZERO, |b| Vec3::new(-0.03 * b.on, b.lift, -0.3 * b.out) * h);
        let toe = toe + Vec3::Y * slope.dot(toe.xz());
        // Left behind, a foot rolls up onto its toes: the leg would not reach otherwise.
        let roll = 0.55 * (along / h).max(0.0) * walk;
        let shank = Vec3::new(0.0, 0.125 + 0.03 * lift - 0.1 * heel, 0.08 - 0.03 * c + 0.1 * heel - roll).normalize() * META * h;
        let hip = pelvis + hips * Vec3::new(sf * 0.075 * h * k, 0.0, 0.0);
        let (knee, hock) = reach(hip, toe + shank, THIGH * h, SHIN * h, Vec3::new(sf * 0.25, 0.0, -1.0));
        let toe = hock - shank;
        leg(&rest, s, [hip, knee, hock, toe], sole * Quat::from_rotation_x(-0.5 * lift - 0.8 * heel - 0.7 * hop.max(0.0) + boot.map_or(0.0, |b| 0.7 * b.out)), out);
    }

    // The tail hangs off the hips, swings against the stride, and comes up
    // to balance the body when it leans right over.
    let mut at = pelvis + Vec3::new(0.0, -0.01 * h, 0.062 * h * k);
    // Sat with a wall close behind, it goes round to the side nobody is on.
    let tuck = match p.room.as_ref().map(|r| r.place) {
        Some(Place::Table(1 | 2) | Place::Settee(1)) => -1.45 * seat,
        Some(Place::Table(_) | Place::Settee(_)) => 1.45 * seat,
        _ => 0.0,
    };
    for i in 0..TAIL {
        let f = i as f32 / TAIL as f32;
        let pitch =-0.8 + 1.15 * f + 0.55 * c + (0.75 - 1.5 * f) * seat + 0.1 * walk + 0.04 * (t * 0.6 + f).sin();
        // And wags when there is a rover to look at.
        let wag = if peer.is_some() { (t * 8.0 - i as f32 * 0.5).sin() * 0.3 * (0.3 + f) } else { 0.0 };
        let yaw = (ph - i as f32 * 0.7).sin() * 0.24 * walk + (t * 0.7 - i as f32 * 0.55).sin() * 0.09 * (0.3 + f) - twist - 0.12 * onto + wag + tuck * (0.45 + 0.35 * i as f32).min(1.0);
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
    // A nod: two dips of the muzzle.
    let nod = if p.nod > 0.0 { -0.32 * ((1.4 - p.nod) * TAU / 0.6).sin().max(0.0) * (p.nod / 0.3).min(1.0) } else { 0.0 };
    let big = head_scale(p.young);
    let face = Transform::from_translation(skull + Vec3::Y * 0.012 * h * shrug)
        .with_rotation(Quat::from_rotation_y(-head.x) * Quat::from_rotation_x(head.y + nod) * Quat::from_rotation_z(cock - 0.5 * tilt.x))
        .with_scale(Vec3::splat(big));
    out.push((Bone::Head, face));
    if p.young {
        // Out from under the nose and hanging down, while a face is being pulled.
        let tip = face.transform_point(crate::faces::tongue_root(b, true));
        let hang = face.rotation * Quat::from_rotation_x(0.5);
        out.push((Bone::Tongue, if pulling { Transform::from_translation(tip).with_rotation(hang).with_scale(Vec3::splat(big)) } else { Transform::from_scale(Vec3::ZERO) }));
    }

    // At the table: a mug stood on it, and every so often a mouthful.
    let top = tango_core::people::rooms::TABLE.y;
    let stood = Vec3::new(0.09 * h, top + 0.07, nearer - 0.17);
    let sip = {
        let at = (t * 0.12 + p.build.height * 7.0).rem_euclid(1.0);
        let up = ((at - 0.55) / 0.12).min((0.95 - at) / 0.12).clamp(0.0, 1.0);
        up * up * (3.0 - 2.0 * up)
    };
    let sip = if matches!(act, Some(Act::Eat)) && !laughing { sip } else { 0.0 };
    let mug = stood.lerp(skull + Vec3::new(0.0, -0.045 * h, -0.17 * h), sip);
    let book = chest + Vec3::new(0.0, -0.07 * h, -0.23 * h);

    // The left hand is spoken for if there is an umbrella in it, and both
    // of them are when the wind wants it.
    let brolly = p.holds_brolly(&now).filter(|held| !held.tucked);
    let wrestling = matches!(p.doing, Doing::Wrestling(_));

    let mut hands = [Vec3::ZERO; 2];
    for (n, s) in [-1i8, 1].into_iter().enumerate() {
        let sf = s as f32;
        let shoulder = chest + torso * Vec3::new(sf * 0.11 * h * k, (-0.025 + 0.03 * shrug) * h, 0.0);
        // Swung against the legs, and thrown forward by a stop.
        let fore = sf * ph.cos() * walk;
        let easy = Vec3::new(sf * 0.035, -0.325, -0.02 - 0.1 * fore + 0.3 * tilt.y.min(0.0)) * h;
        let pump = if arms_back(p) {
            Vec3::new(sf * (0.07 + 0.01 * (t * 19.0 + sf).sin()), -0.06 + 0.015 * (t * 23.0 + sf).sin(), 0.31) * h
        } else {
            Vec3::new(sf * (0.05 - 0.05 * fore.max(0.0)), -0.19 + 0.1 * fore, -0.07 - 0.17 * fore) * h
        };
        let hang = shoulder + easy.lerp(pump, run);
        let mut pole = Vec3::new(sf * 0.6, -0.6, 0.7);
        // At ease: palm to the thigh, fingers half curled.
        let inwards = Vec3::X * -sf;
        let mut grip = Grip::new(inwards, if arms_back(p) { 0.5 - 0.5 * run } else { 0.5 + 0.7 * run });
        let mut manner = FLOURISH;
        let want = if let (Some(held), true) = (brolly, s < 0 || wrestling) {
            pole = Vec3::new(sf * 0.7, -0.9, 0.2);
            grip = Grip::new(Vec3::new(inwards.x, 0.0, -0.4), 1.25);
            local(held.hand) + to_local * (held.rot * Vec3::Y) * if s > 0 { 0.1 } else { 0.0 }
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
            manner = GRASP;
            at + Vec3::new(sf * (half + 0.02), 0.0, 0.0)
        } else if let Some(at) = p.reach {
            grip.curl = 0.35;
            manner = GRASP;
            local(at) + Vec3::new(sf * 0.1, 0.02, 0.0)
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
        } else if matches!(p.doing, Doing::Cheering(_)) {
            // Fists down with the knees, and flung up with the jump.
            let high = (0.45 + 0.9 * hop + 0.3 * walk).clamp(0.0, 1.0);
            pole = Vec3::new(sf, -0.2 - 0.5 * (1.0 - high), 0.2);
            grip = Grip::new(Vec3::NEG_Z, 1.1 * (1.0 - high));
            shoulder + Vec3::new(sf * 0.08, -0.07, -0.16).lerp(Vec3::new(sf * 0.14, 0.28 + 0.02 * (t * 15.0 + sf * 1.3).sin(), -0.02), high) * h
        } else if fleeing {
            // Both arms in the air, all the way.
            pole = Vec3::new(sf, -0.2, 0.2);
            grip = Grip::new(Vec3::NEG_Z, 0.0);
            shoulder + Vec3::new(sf * 0.13 * h, (0.27 + 0.04 * (t * 15.0 + sf * 1.3).sin()) * h, -0.03 * h)
        } else if shrug > 0.0 {
            pole = Vec3::new(sf * 0.2, -1.0, 0.6);
            grip = Grip::new(inwards.lerp(Vec3::Y, shrug), 0.5 - 0.4 * shrug);
            hang.lerp(shoulder + Vec3::new(sf * 0.2 * h, -0.05 * h, -0.12 * h), shrug)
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
                hang.lerp(mug + HANDLE, seat)
            } else {
                grip = Grip::flat(Vec3::NEG_Y, Vec3::new(0.35, 0.0, -1.0));
                hang.lerp(Vec3::new(-0.1 * h, top + 0.025, nearer - 0.14), seat)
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
                // Spread to the warmth.
                Some(Act::Warm) => Grip::flat(Vec3::new(0.0, -0.75, -0.6), Vec3::new(0.0, 0.6, -0.75)),
                Some(Act::Play) => Grip::new(Vec3::new(inwards.x, -0.8, 0.0), 0.5),
                _ => grip,
            };
            match act {
                Some(Act::Warm) => Vec3::new(sf * (0.075 + 0.02 * (t * 0.8).sin()) * h, (0.52 + 0.015 * (t * 1.1 + sf).sin()) * h, -0.25 * h),
                // One paw steadies the boat, the other sails it.
                Some(Act::Play) if s > 0 => Vec3::new((0.03 + 0.1 * (t * 1.3).sin()) * h, 0.08 * h, (-0.3 + 0.05 * (t * 2.1).sin()) * h),
                Some(Act::Play) => Vec3::new(-0.13 * h, 0.05 * h, -0.24 * h),
                _ => hang,
            }
        };
        // From wherever it was before this came up.
        let want = shoulder + gait.hands[n].to(want - shoulder, 0.045 * h, manner, dt);
        hands[n] = arm(&rest, h, torso, shoulder, want, pole, grip, s, out);
    }

    let gone = Transform::from_scale(Vec3::ZERO);
    // The mug keeps its place on the table while they talk, and off the table
    // it is wherever the hand has got to with it.
    let mug = mug.lerp(hands[1] - HANDLE, (sip * 8.0).min(1.0) * seat);
    out.push((Bone::Mug, if supper { Transform::from_translation(mug).with_rotation(Quat::from_rotation_x(0.5 * sip * (act.is_some() as u8 as f32))) } else { gone }));
    out.push((Bone::Book, if act == Some(Act::Read) && seat > 0.6 { Transform::from_translation(book).with_rotation(Quat::from_rotation_x(-0.55)) } else { gone }));
}

/// The tail and the ears go where the finished pose has thrown them.
fn settle_ends(p: &Resident, gait: &mut Momentum, turn: Quat, dt: f32, out: &mut [(Bone, Transform)]) {
    let b = &p.build;
    let mut tail = [Transform::IDENTITY; TAIL];
    for (bone, at) in out.iter() {
        match bone {
            Bone::Tail(i) => tail[*i] = *at,
            Bone::Head => gait.flop(at, turn, b.height, b.kind == Kind::Hare, dt),
            _ => {}
        }
    }
    let thick = |i: usize| tail_radius(b, i as f32 / TAIL as f32) * 0.1 * b.height + 0.02;
    gait.trail(&mut tail, turn, Rest::new(b).along_tail, b.tail * b.height / TAIL as f32, thick, dt);
    for (bone, at) in out.iter_mut() {
        if let Bone::Tail(i) = bone {
            *at = tail[*i];
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn sync(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut roots: Query<(&mut Puppet, &mut Transform, &mut Visibility, &Children)>,
    mut bones: Query<(&Bone, &mut Transform, &mut Visibility), Without<Puppet>>,
    mut scratch: Local<Vec<(Bone, Transform)>>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Puppet>, Without<Bone>)>,
) {
    // The set can cut to anybody, and a posed picture can be of anybody.
    let everybody = play.cam == crate::CamMode::Cinema || play.shot.is_some();
    let frozen = play.paused || play.waiting;
    let dt = if frozen { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    for (mut puppet, mut root, mut seen, children) in &mut roots {
        // There may be figures left from a game with more people in it.
        let Some(p) = play.game.people.get(puppet.who) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        // At home they are only there to be seen from as near as the room is.
        let shown = p.in_sight() && p.room.as_ref().is_none_or(|room| {
            // On the loft ladder the feet clear the hatch before the head does.
            let house = &play.game.world.obstacles[room.house];
            let ceiling = house.centre.y + house.half.y;
            p.pos.distance(cam.0.translation) < crate::rooms_view::FAR && p.pos.y + p.build.height <= ceiling
        });
        seen.set_if_neq(if shown { Visibility::Visible } else { Visibility::Hidden });
        if !shown {
            puppet.momentum.forget();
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
        let to = Transform { translation: now.pos, rotation: Quat::from_rotation_y(-now.heading), scale };
        root.settle_within(to, if near { 0.0 } else { unseen(cam.0, cam.1, p.pos) });
        // Too far off for a nod or a stride to show: they keep their place
        // on the island and hold the pose they were last seen in.
        if !near {
            puppet.momentum.forget();
            continue;
        }
        let to_local = Quat::from_rotation_y(now.heading);
        // The head turns to what they are watching, as far as a neck goes;
        // otherwise it follows the work down.
        let rest = Vec2::new(0.0, -0.45 * now.crouch - match p.act() {
            Some(Act::Warm) => 0.25,
            Some(Act::Read) => 0.42,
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
        let ease = if frozen { 1.0 } else { 1.0 - (-9.0 * dt).exp() };
        puppet.want = want;
        puppet.head = puppet.head.lerp(want, ease);
        let carried = p.carrying.and_then(|i| play.game.items.get(i)).map(|it| (to_local * (it.pos - now.pos), it.half.x));
        scratch.clear();
        let puppet = &mut *puppet;
        // Out of doors the ground they stand on is rarely level.
        let ground = |x: f32, z: f32| play.game.world.height(now.pos.x + x, now.pos.z + z);
        let feet = in_detail(cam.0, cam.1, p.pos, 0.3 * p.build.height);
        let slope = if feet && p.seat == 0.0 && (ground(0.0, 0.0) - now.pos.y).abs() < 0.03 {
            const R: f32 = 0.22;
            Vec2::new(ground(R, 0.0) - ground(-R, 0.0), ground(0.0, R) - ground(0.0, -R)) / (2.0 * R)
        } else {
            Vec2::ZERO
        };
        // Watched at several times the pace, it all swings at that pace too.
        let lived = dt * play.rate.clamp(1, 4) as f32;
        let gait = &mut puppet.momentum;
        gait.follow(p, &now, slope, lived);
        pose(p, puppet.clock, puppet.head, carried, gait, lived, &mut scratch);
        settle_ends(p, gait, Quat::from_rotation_y(-now.heading), lived, &mut scratch);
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
            if let Ok((bone, mut t, mut seen)) = bones.get_mut(child)
                && let Some((_, to)) = scratch.iter().find(|(b, _)| b == bone)
            {
                let mut to = *to;
                if share < 1.0 && t.scale.x > 0.0 && to.scale.x > 0.0 {
                    to = Transform { translation: t.translation.lerp(to.translation, share), rotation: t.rotation.slerp(to.rotation, share), ..to };
                }
                t.settle(to);
                // What is put away is not sent to be drawn at no size at all.
                seen.set_if_neq(if to.scale.x > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_foot_that_is_down_stays_where_it_was_put_and_only_a_run_leaves_the_ground() {
        let game = tango_core::game::Game::new(42);
        // One of each sort of animal and a child, up a hill.
        for kind in [Kind::Dragon, Kind::Canine, Kind::Bear, Kind::Hare] {
            for young in [false, true] {
                let Some(p) = game.people.iter().find(|p| p.build.kind == kind && p.young == young) else { continue };
                let h = p.build.height;
                for (pace, flies) in [(1.0, false), (3.2, true)] {
                    let mut p = p.clone();
                    (p.doing, p.heading, p.speed, p.seat, p.crouch) = (Doing::Walking, 0.7, pace * 0.66 * h, 0.0, 0.0);
                    (p.talk, p.gaze, p.room) = (None, None, None);
                    let slope = Vec2::new(0.1, -0.05);
                    let (mut gait, mut out) = (Momentum::default(), Vec::new());
                    let mut last: [Option<Vec3>; 2] = [None; 2];
                    let (mut held, mut air) = (0, 0);
                    for n in 0..360 {
                        let by = p.forward() * p.speed * DT;
                        p.pos += by + Vec3::Y * slope.dot(by.xz());
                        p.stride += p.speed * DT;
                        out.clear();
                        let now = p.now(0.0);
                        gait.follow(&p, &now, slope, DT);
                        pose(&p, n as f32 * DT, Vec2::ZERO, None, &mut gait, DT, &mut out);
                        assert!(out.iter().all(|(_, t)| t.is_finite()), "{}", p.name);
                        // Settled into it.
                        if n < 120 {
                            continue;
                        }
                        let mut down = 0;
                        for (side, s) in [-1i8, 1].into_iter().enumerate() {
                            let foot = out.iter().find(|(b, _)| *b == Bone::Foot(s)).unwrap().1.translation;
                            let foot = Quat::from_rotation_y(-now.heading) * foot;
                            let clear = foot.y - slope.dot(foot.xz());
                            assert!(clear > -0.01 * h, "{}'s foot is {clear} into the ground", p.name);
                            let at = (clear < 0.001 * h).then_some(foot + p.pos);
                            if let (Some(was), Some(at)) = (last[side], at) {
                                let slip = at.distance(was) / (p.speed * DT);
                                assert!(slip < 0.1, "{} slips {slip} of a pace of {pace}, {} of a height behind and {} up, {} through the stride", p.name, (Quat::from_rotation_y(now.heading) * foot).z / h, clear / h, (gait.phase + side as f32 * 0.5).fract());
                                held += 1;
                            }
                            down += at.is_some() as u32;
                            last[side] = at;
                        }
                        air += (down == 0) as u32;
                    }
                    assert!(held > 60, "{} is hardly ever on the ground: {held}", p.name);
                    assert!((air > 20) == flies, "{} at {pace}: {air} frames in the air", p.name);
                }
            }
        }
    }

    #[test]
    fn at_the_table_everybody_can_reach_their_mug_and_has_hold_of_it_all_the_way_up() {
        let game = tango_core::game::Game::new(42);
        for p in &game.people {
            let mut p = p.clone();
            (p.doing, p.speed, p.seat, p.crouch, p.talk, p.gaze) = (Doing::At(Act::Eat), 0.0, 1.0, 0.0, None, None);
            let (mut gait, mut out) = (Momentum::default(), Vec::new());
            for n in 0..600 {
                out.clear();
                gait.follow(&p, &p.now(0.0), Vec2::ZERO, DT);
                pose(&p, n as f32 * DT, Vec2::ZERO, None, &mut gait, DT, &mut out);
                let find = |bone| out.iter().find(|(b, _)| *b == bone).unwrap().1.translation;
                let off = find(Bone::Mug).distance(find(Bone::Hand(1)));
                assert!(n < 30 || off < PALM * p.build.height + HANDLE.length() + 0.03, "{}, {} m tall, is {off} m from their mug at {n}", p.name, p.build.height);
            }
        }
    }
}
