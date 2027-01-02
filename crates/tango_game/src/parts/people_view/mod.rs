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
mod bowl;
mod figures;
mod fur;
mod gait;
mod glee;
mod load;
mod loose;
mod momentum;
mod stand;
mod tail;

use crate::rest::{Settle, in_detail, unseen};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bodies::{PALM, Rest, SPINE, tail_clear};
use figures::{Figure, Sitter};
use gait::{Gait, vault};
use load::{Heft, Load};
pub use loose::Bob;
use momentum::{FLOURISH, GRASP, Momentum};
use tail::Says;
use std::f32::consts::{PI, TAU};
use tango_core::cargo::ItemKind;
use tango_core::people::ask::Beat;
use tango_core::people::balance::{Body, META, SHIN, THIGH};
use tango_core::people::lift::{FLATBED_SOLE, flatbed_knee};
use tango_core::people::{Act, Doing, Kind, Resident};

const UPPER: f32 = 0.17;
const FORE: f32 = 0.17;
const TAIL: usize = 6;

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
    /// One end of a scarf, and how far down it.
    Scarf(usize, usize),
    /// The front, the back and the sides of a skirt.
    Hem(usize),
    /// The same of the long fur round the neck.
    Ruff(usize),
    /// In the right hand while there is something to nail up (see `load`).
    Hammer,
    /// In the left hand and the right while there is something to eat, and what is in the first (see `bowl`).
    Bowl,
    Broth,
    Spoon,
    Spoonful,
}

/// How big the head is drawn for the body: a child's is most of them.
fn head_scale(young: bool) -> f32 {
    if young { 1.5 } else { 1.22 }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Made>()
        .add_systems(Startup, arrive)
        .add_systems(Update, (arrive, sync).chain().in_set(crate::Stage::Show))
        .add_systems(Update, (figures::tend, load::hammers, bowl::lay).in_set(crate::Stage::Surroundings));
}

/// How many people there are figures of, and what those have in common.
#[derive(Resource, Default)]
struct Made {
    people: usize,
    plain: Handle<StandardMaterial>,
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
    let plain = made.plain.clone();
    // Sculpting takes a moment, so everybody is done at once.
    let sitters: Vec<Sitter> = people[first..].iter().map(Sitter::new).collect();
    let shapes = figures::all_at_once(&sitters, |s| (s.sculpt(), crate::faces::sheets(&s.build, s.young)));
    for ((who, p), (sitter, (skins, sheets))) in people.iter().enumerate().skip(first).zip(sitters.into_iter().zip(shapes)) {
        let b = p.build;
        let root = commands.spawn((Puppet { who, head: Vec2::ZERO, want: Vec2::ZERO, clock: who as f32 * 1.7, near: false, loose: false, left: 0.0, momentum: default() }, Transform::from_translation(p.pos), Visibility::Visible)).id();
        let skins: Vec<Handle<Mesh>> = skins.into_iter().map(|skin| meshes.add(skin)).collect();
        let bodies = bodies::build(&mut commands, &mut binds, &plain, root, &b, &skins[2..]);

        // Everything on the head is made in `faces`.
        let head = commands.spawn((Bone::Head, Transform::IDENTITY, Visibility::Inherited, ChildOf(root))).id();
        let skull = crate::faces::build(&mut commands, &mut meshes, &plain, &mut inks, &mut binds, root, head, &b, p.young, [skins[0].clone(), skins[1].clone()], sheets);
        commands.entity(root).insert(Figure::new(sitter, skull.into_iter().chain(bodies).collect()));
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
    /// Sideways bend about the palm normal.
    flick: f32,
}

impl Grip {
    fn new(palm: Vec3, curl: f32) -> Grip {
        Grip { palm, curl, flat: None, flick: 0.0 }
    }

    fn flat(palm: Vec3, fingers: Vec3) -> Grip {
        Grip { flat: Some(fingers), ..Grip::new(palm, 0.08) }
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

/// The joints of one leg `kneel` of the way down from these: knees on the
/// ground in front of the hips, shins along it and the feet left behind sole up.
fn knelt([hip, knee, hock, toe]: [Vec3; 4], sf: f32, h: f32, slope: Vec2, kneel: f32) -> [Vec3; 4] {
    let on = |at: Vec3, up: f32| at.with_y(up * h + slope.dot(at.xz()));
    let ahead = ((THIGH * h).powi(2) - (hip.y - 0.045 * h).powi(2)).max(0.0).sqrt();
    let to_knee = on(hip + Vec3::new(sf * 0.02 * h, 0.0, -ahead), 0.045);
    let to_hock = on(to_knee + Vec3::Z * SHIN * h, 0.05);
    let to_toe = on(to_hock + Vec3::Z * META * h, 0.035);
    // Every bone is as long as ever on the way there.
    let part = |from: Vec3, a: Vec3, b: Vec3, long: f32| from + a.lerp(b, kneel).normalize_or(b) * long * h;
    let under = part(hip, knee - hip, to_knee - hip, THIGH);
    let behind = part(under, hock - knee, to_hock - to_knee, SHIN);
    [hip, under, behind, part(behind, toe - hock, to_toe - to_hock, META)]
}

/// Sweep from the elbow, lingering at each end. The wrist trails the
/// reversal and the fingers relax as the last small wave comes to rest.
fn wave(p: &Resident) -> (Vec3, Grip) {
    let (beat, strength, swing) = p.wave_motion();
    let angle = 0.52 * swing - 0.12;
    let elbow = Vec3::new(0.155, 0.04 + 0.025 * strength, -0.05);
    let hand = elbow + Vec3::new(angle.sin(), angle.cos(), -0.18) * (FORE + PALM);
    let mut grip = Grip::new(Vec3::new(0.18 * swing, -0.12, -1.0), 0.24 - 0.32 * strength);
    grip.flick = 0.28 * (beat + 0.55).sin() * strength;
    (hand, grip)
}

/// Put one arm out from its shoulder towards where the hand is wanted.
#[allow(clippy::too_many_arguments)]
fn arm(rest: &Rest, h: f32, torso: Quat, shoulder: Vec3, want: Vec3, pole: Vec3, grip: Grip, s: i8, out: &mut Vec<(Bone, Transform)>) {
    let sf = s as f32;
    let fingers = grip.flat.map(Vec3::normalize);
    let (elbow, along, wrist) = match fingers {
        Some(way) => {
            let (elbow, wrist) = reach(shoulder, want - way * PALM * h, UPPER * h, FORE * h, pole);
            (elbow, (wrist - elbow).normalize_or(Vec3::NEG_Y), wrist)
        }
        None => {
            let (elbow, hand) = reach(shoulder, want, UPPER * h, (FORE + PALM) * h, pole);
            let along = (hand - elbow).normalize_or(Vec3::NEG_Y);
            (elbow, along, hand - along * PALM * h)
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
    if grip.flick != 0.0 {
        turn *= Quat::from_axis_angle(palm, grip.flick);
    }
    let ahead = turn * down;
    let wrap = turn * down.cross(palm).normalize();
    out.push((Bone::Upper(s), Transform::from_translation(shoulder).with_rotation(upper)));
    out.push((Bone::Fore(s), Transform::from_translation(elbow).with_rotation(Quat::from_axis_angle(along, roll * 0.5) * fore)));
    out.push((Bone::Hand(s), Transform::from_translation(wrist).with_rotation(turn)));
    out.push((Bone::Fingers(s), Transform::from_translation(wrist + ahead * rest.knuckle.distance(rest.wrist) * 0.1 * h).with_rotation(Quat::from_axis_angle(wrap, grip.curl) * turn)));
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
fn thrown(p: &Resident, body: &Body, t: f32, head: Vec2, says: &Says, out: &mut Vec<(Bone, Transform)>) {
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
    // Keep the pelvis aligned with the seat while the torso leans into the brace.
    let seated = p.lift().and_then(|ride| ride.flatbed_pose()).unwrap_or(0.0);
    let right = front.cross(up).normalize_or(Vec3::X);
    let seat = frame(right.cross(front), front);
    let hips = if upright { Quat::IDENTITY.slerp(torso, 0.35) } else { torso.slerp(seat, seated) };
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
        // Sat on the deck, the sole goes flat and the knee comes up round the basket.
        let shank = shank.lerp(seat * FLATBED_SOLE.normalize(), seated).normalize_or(easy);
        let toe = feet[n] + Vec3::Y * 0.012 * h * (1.0 - stood) * (1.0 - seated);
        let apart = if p.perched() { -0.12 } else { 0.3 };
        let bend = (front + Vec3::Y * (1.3 * (1.0 - stood)) + hips * Vec3::X * sf * apart).normalize_or(Vec3::Y);
        let bend = bend.lerp(seat * flatbed_knee(sf), seated).normalize_or(Vec3::Y);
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
        // Sat on the back of something, it comes up over the side rail and hangs there.
        let away = if p.lift().is_some() {
            let sway = (t * 1.7 - f * 2.4).sin() * 0.12;
            let over_side = hips * Vec3::new(1.0, 0.75 - 1.5 * f + sway * f, 0.55 - 0.9 * f + sway);
            let behind = seat * Vec3::new(sway, 0.28 - f * 0.38, 1.0);
            over_side.lerp(behind, seated)
        } else if p.perched() && b.kind == Kind::Fish {
            // Carry the deep belly over the seat before letting the fan settle.
            let sway = (t * 1.1 - f * 2.2).sin() * 0.18 * f;
            let dip = -0.38 + 0.76 * crate::faces::sculpt::ease(0.16, 0.68, f);
            Quat::from_rotation_y(sway) * Quat::from_rotation_x(dip) * Vec3::Z
        } else if p.perched() {
            // Clear the rim, drop the heavy middle, then sweep the tip out
            // along the ground. Only the root follows the lean of the spine.
            let side = if p.door.x.fract() < 0.5 { 1.0 } else { -1.0 };
            let sway = (t * 1.1 - f * 2.2).sin() * 0.16 * f;
            let curl = side * p.crouch * (b.tail * 2.0).min(1.0) * crate::faces::sculpt::ease(0.12, 0.9, f);
            let dip = 1.08 * (f * PI * 1.14).sin() - 0.08;
            hips.slerp(Quat::IDENTITY, (3.0 * f).min(1.0)) * Quat::from_rotation_y(curl + sway) * Quat::from_rotation_x(dip) * Vec3::Z
        } else if p.doing == Doing::Swinging {
            // Over the back of the seat, and left behind whichever way they are going.
            let sway = (t * 1.3 - f * 2.2).sin() * 0.1 * f;
            hips * Vec3::new(sway, 0.1 - 1.5 * f, 1.0 - 0.3 * f) - pace * (0.16 * f)
        } else if p.doing == Doing::Boating {
            // Off the back of the seat and along the floor.
            let sway = (t * 1.1 - f * 2.2).sin() * 0.2 * f;
            hips * Vec3::new(sway, -0.9 + 0.8 * f, 0.7)
        } else {
            away
        };
        // Sat down, there is still room to say something with the end of it.
        let away = if upright { away } else { away + hips * Vec3::X * (0.7 * f * says.yaw(f)) + Vec3::Y * says.thump(f) };
        let next = at + away.normalize_or(Vec3::Z) * (b.tail * h / TAIL as f32);
        out.push((Bone::Tail(i), Transform::from_translation(at).with_rotation(turned(rest.along_tail, next - at))));
        at = next;
    }

    let neck = chest + torso * Vec3::new(0.0, 0.05 * h, -0.008 * h);
    let level = head_frame(p, body);
    let mut head = head;
    if p.perched() {
        head.y += nod(p).pitch;
    }
    let skull = neck + level * Vec3::new(0.0, 0.085 * h, -0.02 * h);
    out.push((Bone::Nape, Transform::from_translation(neck).with_rotation(torso.slerp(level, 0.5) * Quat::from_rotation_y(-head.x * 0.5) * Quat::from_rotation_x(head.y * 0.4))));
    // Sat there a moment, they shake their head clear.
    let shake = match p.doing {
        Doing::Sprawled(t) if (1.2..2.0).contains(&t) => ((t - 1.2) * TAU * 3.0).sin() * 0.28,
        _ => 0.0,
    };
    let look = level * Quat::from_rotation_y(-head.x - shake) * Quat::from_rotation_x(head.y);
    out.push((Bone::Head, Transform::from_translation(skull).with_rotation(look).with_scale(Vec3::splat(head_scale(p.young)))));

    let sup = p.supping();
    let mouth = skull + look * (crate::faces::lips(b, p.young) * head_scale(p.young));
    for (n, s) in [-1i8, 1].into_iter().enumerate() {
        let sf = s as f32;
        let shoulder = chest + torso * Vec3::new(sf * 0.11 * h * k, -0.025 * h, 0.0);
        // The core has no idea how long anybody's nose is.
        let want = match sup {
            Some(sup) => bowl::to_mouth(&sup, s, h, mouth, local(body.hands()[n])),
            None => local(body.hands()[n]),
        };
        // Fingers spread in the air, flat on whatever stops them.
        let planted = p.perched() && p.crouch > 0.95 && sup.is_none()
            && (want.y - (pelvis.y - 0.085 * h)).abs() < 0.035;
        let low = planted || !upright && want.y < 0.07 * h;
        let ahead = torso * Vec3::new(sf * 0.5, 0.0, -1.0);
        let umbrella = (s < 0 && p.perched()).then(|| p.holds_brolly(&p.now(0.0))).flatten().filter(|held| !held.tucked);
        let (want, grip) = if let Some(held) = umbrella {
            (local(held.hand), Grip::new(Vec3::new(1.0, 0.0, -0.4), 1.25))
        } else if low {
            (want + Vec3::Y * 0.02 * h, Grip::flat(Vec3::NEG_Y, Vec3::new(ahead.x, 0.0, ahead.z).normalize_or(Vec3::NEG_Z)))
        } else if p.doing == Doing::Swinging && want.y > pelvis.y + 0.2 * h {
            // Round a rope.
            (want, Grip::new(torso * Vec3::new(-sf, 0.0, -0.5), 1.25))
        } else if p.doing == Doing::Boating && !(s > 0 && p.wave > 0.0) {
            // Over the handle from above, and round it.
            (want, Grip::new(torso * Vec3::new(0.0, -1.0, -0.4), 1.2))
        } else if sup.is_some() {
            // A bowl sits on the fingers, and a spoon in a fist.
            (want, if s < 0 { Grip::new(Vec3::new(0.25, 1.0, 0.0), 0.6) } else { Grip::new(Vec3::new(-1.0, 0.25, 0.0), 1.25) })
        } else {
            (want, Grip::new(torso * Vec3::NEG_Z, if p.carrying.is_some() { 0.3 } else { 0.0 }))
        };
        let mut pole = torso * Vec3::new(sf * 0.6, -0.3, 0.7);
        let mut grip = grip;
        if let Some(ride) = p.lift()
            && let Some(on) = ride.flatbed_pose()
        {
            let inward = torso * Vec3::new(-sf, 0.0, -0.45);
            grip.palm = grip.palm.lerp(inward, on);
            grip.curl += (1.25 - grip.curl) * on;
            if let Some((hand, open)) = ride.flatbed_gesture(body.front, body.pelvis())
                && hand == n
            {
                grip.curl *= 1.0 - open;
                let palm = if ride.stop_hand() > 0.0 { torso * Vec3::NEG_Z } else { Vec3::NEG_Y };
                grip.palm = grip.palm.lerp(palm, open);
                pole = pole.lerp(torso * Vec3::new(sf, -0.25, -0.25), open);
            }
        }
        if p.perched() && s > 0 && sup.is_none() && p.wave > 0.0 {
            let lift = p.seated_wave() * p.crouch;
            let (_, open) = wave(p);
            grip.palm = grip.palm.lerp(open.palm, lift);
            grip.curl += (open.curl - grip.curl) * lift;
            grip.flick = open.flick * lift;
            pole = pole.lerp(Vec3::new(1.0, -0.3, -0.25), lift);
        }
        arm(&rest, h, torso, shoulder, want, pole, grip, s, out);
    }
    if let Some(sup) = sup {
        bowl::held(&sup, &rest, h, mouth, out);
    }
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

/// Young hares run with their arms straight out behind them, like their ears.
/// It is faster.
fn arms_back(p: &Resident) -> bool {
    p.young && p.build.kind == Kind::Hare
}

#[derive(Default)]
pub(crate) struct Nod {
    pitch: f32,
    pub shut: f32,
}

/// Let them find the rover first. Lift the chin, dip hard and hold,
/// then give a smaller answer with eyes already back on the driver.
pub(crate) fn nod(p: &Resident) -> Nod {
    if p.nod <= 0.0 {
        return Nod::default();
    }
    let t = 1.4 - p.nod;
    let rise = |a: f32, b: f32| {
        let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let lift = rise(0.02, 0.18) - rise(0.20, 0.32);
    let dip = rise(0.20, 0.34) - rise(0.43, 0.65);
    let rebound = rise(0.48, 0.66) - rise(0.66, 0.78);
    let echo = rise(0.68, 0.81) - rise(0.85, 1.12);
    // Keep clear of a load, and keep a passing greeting small.
    let full = matches!(p.doing, Doing::Answering(_)) || p.perched() && p.supping().is_none();
    Nod {
        pitch: (0.11 * lift - 0.40 * dip + 0.06 * rebound - 0.22 * echo) * if full { 1.0 } else { 0.68 },
        shut: if full { rise(0.21, 0.29) - rise(0.36, 0.50) } else { 0.0 },
    }
}

#[derive(Default)]
pub(crate) struct Laugh {
    lean: f32,
    pitch: f32,
    clutch: f32,
    pub jaw: f32,
}

/// Catch a breath, tip back, then fold over in diminishing bursts. Use
/// conversation time so the jaw and shoulders agree even when joining mid-laugh.
pub(crate) fn laugh(p: &Resident) -> Option<Laugh> {
    // At something somebody told them, or at something they saw for themselves.
    let told = p.talk.and_then(|talk| Some((talk.laugh()?, if talk.mine { 0.68 } else { 1.0 })));
    let (u, size) = told.or_else(|| Some((p.laughs()?, 1.0)))?;
    let rise = |a: f32, b: f32| {
        let x = ((u - a) / (b - a)).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let back = rise(0.0, 0.09) - rise(0.16, 0.29);
    let clutch = rise(0.12, 0.31) - rise(0.72, 1.0);
    let burst = |a: f32| rise(a, a + 0.06) - rise(a + 0.07, a + 0.18);
    let shakes = burst(0.24) + 0.76 * burst(0.44) + 0.5 * burst(0.69);
    Some(Laugh {
        lean: size * (0.23 * clutch + 0.17 * shakes - 0.17 * back),
        pitch: size * (0.36 * back - 0.14 * clutch - 0.21 * shakes),
        clutch,
        jaw: 0.1 + size * (0.38 * back + 0.35 * shakes),
    })
}

/// How far into each part of a yawn somebody is, 0 to 1.
#[derive(Default)]
pub(crate) struct Yawn {
    pub gape: f32,
    pub smack: f32,
    /// Arms, back and tail drawn out.
    reach: f32,
    /// Everything let go of again.
    slump: f32,
    shiver: f32,
}

/// Slowly up into it, held there shaking, and dropped all at once. Then the
/// mouth has to be tried to see that it still works.
pub(crate) fn yawn(p: &Resident) -> Option<Yawn> {
    let t = p.yawning()?;
    let rise = |a: f32, b: f32| {
        let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let smack = |a: f32| rise(a, a + 0.07) - rise(a + 0.09, a + 0.17);
    Some(Yawn {
        gape: rise(0.1, 0.85) - rise(1.72, 1.86),
        smack: smack(2.12) + 0.8 * smack(2.38),
        reach: rise(0.2, 0.95) - rise(1.78, 2.0),
        slump: rise(1.78, 1.98) - rise(2.3, 2.95),
        shiver: (rise(1.0, 1.2) - rise(1.6, 1.75)) * (t * 52.0).sin(),
    })
}

/// Where the last one went.
enum Picked {
    Kept,
    Eaten,
}

/// How far into the bush the picking hand is, 0 to 1, and where it goes with what it finds.
fn picking(p: &Resident, t: f32) -> (f32, Picked) {
    let beat = (t + p.pos.x * 1.7) / if p.young { 1.5 } else { 1.9 };
    let u = beat.fract();
    let into = if u < 0.55 { (u / 0.12).min(1.0) } else { 1.0 - ((u - 0.55) / 0.12).min(1.0) };
    // Grown-ups try one now and then. For a child it is one for the basket, one for them.
    let every = if p.young { 2 } else { 7 };
    (into * into * (3.0 - 2.0 * into), if beat as i64 % every == 0 { Picked::Eaten } else { Picked::Kept })
}

/// Where every bone is, in the figure's own space: feet at the origin,
/// facing -z.
fn pose(p: &Resident, t: f32, head: Vec2, load: Option<Load>, gait: &mut Momentum, dt: f32, floor: impl Fn(Vec2) -> Option<(f32, bool)>, out: &mut Vec<(Bone, Transform)>) {
    let tail_tempo = gait.tail_tempo(p);
    gait.says.follow(p, tail_tempo, dt);
    if let Some(body) = p.body.or_else(|| p.sat(t)) {
        gait.let_go();
        return thrown(p, &body, t, head, &gait.says, out);
    }
    let b = &p.build;
    let (h, k) = (b.height, b.bulk);
    let rest = Rest::new(b);
    let now = p.now(0.0);
    let own = Gait::of(p);
    let ph = gait.phase * TAU;
    let boot = if let Doing::Kicking(at) = p.doing { Some(Boot::at(at)) } else { None };
    // Off the other foot, which stays where it was put.
    let walk = (p.speed / 0.5).clamp(0.0, 1.0) * (1.0 - boot.map_or(0.0, |b| b.on));
    let glee = glee::turn(p);
    let act_out = glee.as_ref().map(|g| g.stance);
    let hop = if let (Doing::Cheering(at), None) = (p.doing, &glee) { hop((at - p.slow_to_believe()).max(0.0), h) * (1.0 - walk) } else { 0.0 };
    let up = hop.max(0.0) * 0.17 * h;
    let heft = Heft::new(p, load.as_ref(), now.crouch);
    let c = heft.legs;
    // Stopped for a word, the work waits.
    let busy = p.talk.is_none_or(|t| t.passing());
    let act = p.act().filter(|_| busy);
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
    let braced = hop != 0.0 || act_out.is_some() || boot.is_some() || matches!(p.doing, Doing::Pushing(_) | Doing::Puffing(_));
    let at_ease = if braced { 0.0 } else { (1.0 - walk) * (1.0 - c) * (1.0 - shuffle) };
    let slouch = (4.0 * (t * 0.42).sin()).tanh() * at_ease;
    gait.poise.step(p, (at_ease > 0.8).then_some((t * 0.42).sin()), dt);
    let standing_onto = slouch * (1.0 + 0.35 * gait.poise.hip());
    let stride_sway = 0.45 * own.sway * walk * (1.0 - 0.5 * run);
    let onto = standing_onto - under.cos() * stride_sway;
    // Having a word with somebody, on their feet or off them.
    let chat = p.talk.filter(|t| !t.passing());
    // Yawned at, their hands drop.
    let telling = chat.is_some_and(|t| t.speaking()) && !p.miffed();
    let laugh = laugh(p).unwrap_or_default();
    // By themselves all of them goes into it. In company, or with their hands
    // full, it is only the head, and a paw over it if there is one.
    let yawn = yawn(p).unwrap_or_default();
    let polite = chat.is_some() || p.carrying.is_some() || p.brolly.is_some() || p.rod.is_some() || act == Some(Act::Pick);
    let big_yawn = if polite { 0.25 } else { 1.0 };
    let drawn = yawn.reach * big_yawn;

    // Vaulting over a stiff leg at a walk; at a run, down into it and off again.
    let bob = walk * ((vault(under - 0.13) - 1.0) * 0.012 * own.bounce * (1.0 - run) - (2.0 * under).cos() * 0.038 * run) - 0.02 * run - 0.012 * slouch.abs();
    // Stood up, there is only a little bend left in their knees, and none to
    // spare over the leg they are on.
    let tall = if braced { 0.0 } else { (1.0 - c) * (0.036 + (0.008 - 0.006 * own.sway) * walk) * (1.0 - run) };
    let pelvis = Vec3::new(
        (0.032 * onto + 0.2 * tilt.x) * h,
        h * (0.5 + tall - 0.21 * c + bob - 0.1 * tilt.length() - 0.1 * gait.slope(0.0).length() - 0.035 * heft.gather) + up + 0.085 * h * hop.min(0.0) - act_out.map_or(0.0, |g| g.drop * h),
        // Pulling up, their feet get there before the rest of them.
        (0.05 * c - 0.2 * tilt.y.min(0.0)) * h,
    );
    let heave = if matches!(p.doing, Doing::Puffing(_)) { 0.06 * (t * 7.0).sin() } else { 0.0 };
    let lean = 0.03 + own.stoop * (1.0 - run) + gait.poise.lean() + heave + 0.9 * heft.back + 0.1 * heft.gather - heft.away + (0.03 + 0.06 * run) * walk + (if arms_back(p) { 0.5 } else { 0.24 }) * run + tilt.y - 0.22 * hop.min(0.0) + if act == Some(Act::Pick) { 0.4 } else { 0.0 } + laugh.lean - 0.24 * drawn + 0.2 * yawn.slump * big_yawn + 0.012 * yawn.shiver - boot.map_or(0.0, |b| 0.22 * b.out.max(0.0)) + act_out.map_or(0.0, |g| g.lean + 0.012 * g.shake * (t * 58.0).sin());
    // Shoulders against the hips, and round first into a turn.
    let stride_twist = (0.1 * own.arms + (0.22 - 0.1 * own.arms) * run) * walk;
    let turn_twist = boot.map_or(0.0, |b| 0.3 * b.out) - (0.07 * gait.turning).clamp(-0.3, 0.3) + act_out.map_or(0.0, |g| g.twist);
    let twist = stride_twist * ph.cos() + turn_twist;
    // A shrug: shoulders up, palms out, head on one side. It rises and settles.
    let shrug = (p.shrug / 0.35).min((1.9 - p.shrug) / 0.25).clamp(0.0, 1.0);
    let cock = 0.24 * shrug + 0.07 * slouch;
    let pelvis = gait.hips.to(pelvis, 0.035 * h, FLOURISH, dt);
    let bend = gait.bend.to(Vec3::new(lean, cock, 0.0), 0.12, (15.0, 0.55), dt);
    let (lean, cock) = (bend.x, bend.y);
    let torso = Quat::from_rotation_y(twist) * Quat::from_rotation_z(-1.2 * tilt.x - 0.07 * onto + heft.aside) * Quat::from_rotation_x(-lean);
    let hips = Quat::from_rotation_z(0.11 * onto - 0.7 * tilt.x) * Quat::from_rotation_y(-0.65 * twist * walk + gait.says.hips(b) * (1.0 - walk)) * Quat::from_rotation_x(-lean * 0.35);
    // Drawn out on the way up and squashed on the way down.
    let stretch = 1.0 + 0.07 * hop + 0.045 * drawn - 0.03 * yawn.slump * big_yawn;
    // Each foot is on the ground where it is, not where they are.
    let slope = gait.slope(gait.facing);
    let sole = Quat::from_rotation_z(slope.x.atan()) * Quat::from_rotation_x(-slope.y.atan());
    struct Step {
        side: i8,
        socket: Vec3,
        toe: Vec3,
        shank: Vec3,
        foot: Quat,
        splay: f32,
    }
    let mut lower = 0.0_f32;
    let steps = [-1i8, 1].map(|s| {
        let sf = s as f32;
        let u = (ph / TAU + if s < 0 { 0.0 } else { 0.5 }).rem_euclid(1.0);
        // As far as the ground goes by while it is down, so that it never slips.
        let step = 0.5 * duty * own.cycle(h, run);
        let v = ((u - duty) / (1.0 - duty)).max(0.0);
        let along = if u < duty { -step + 2.0 * step * u / duty } else { step * gait::swing(v, duty) };
        let lift = (v * PI).sin() * walk.max(shuffle) * (own.lift + (1.0 - own.lift) * run);
        // Heels up behind at a run.
        let heel = (v * 1.6 * PI).sin().max(0.0) * run * walk;
        // Braced to push: one foot planted well back, until the thing moves and they step after it.
        let brace = if matches!(p.doing, Doing::Pushing(_) | Doing::Boating | Doing::Swinging) { sf * 0.11 * h * (1.0 - walk) } else { 0.0 };
        // The leg with nothing on it goes out a little in front, picked up on the way.
        let idle = (-sf * slouch).clamp(0.0, 1.0);
        let narrow = 1.0 - 0.45 * run;
        let stroll = walk * (1.0 - run);
        let (clear, fold) = gait::recovery(v, own.lift);
        let toe = Vec3::new(
            sf * (0.085 * k * narrow + 0.013 * lift * stroll + 0.02 * idle + act_out.map_or(0.0, |g| g.wide)) * h,
            (clear * stroll + 0.09 * lift * (1.0 - walk + walk * run) + 0.05 * run * lift + 0.09 * heel + 0.025 * (idle * PI).sin()) * h,
            (-0.03 - sf * 0.025 * (1.0 - walk) - 0.05 * idle + 0.05 * hop.max(0.0)) * h + along * walk + brace,
        );
        let boot = boot.filter(|_| s > 0);
        let toe = toe + Vec3::Y * up + boot.map_or(Vec3::ZERO, |b| Vec3::new(-0.03 * b.on, b.lift, -0.3 * b.out) * h);
        let hold = if braced { 0.0 } else { walk.max(shuffle) };
        let (pad, yaw) = gait.feet[usize::from(s > 0)].place(toe.xz(), gait.facing, v, hold, h);
        let plane = slope.dot(pad);
        // A stair or a road edge can put the two paws on different levels.
        let (ground, level) = if hold > 0.0 {
            floor(Vec2::from_angle(gait.facing).rotate(pad)).unwrap_or((plane, false))
        } else {
            (plane, false)
        };
        // Clear the edges on the way through instead of tracing each riser.
        let airborne = (v * PI).sin();
        let contact = hold * (1.0 - airborne * airborne);
        let sole = if level { sole.slerp(Quat::IDENTITY, contact) } else { sole };
        let rise = plane + contact * (ground - plane).clamp(-0.12 * h, 0.12 * h);
        let toe = Vec3::new(pad.x, toe.y + rise, pad.y);
        let toe = act_out.map_or(toe, |g| toe.lerp(pelvis + Vec3::new(sf * 0.1 * k, -0.24, -0.17) * h, g.tuck));
        // Left behind, a foot rolls up onto its toes: the leg would not reach otherwise.
        let roll = 0.55 * (along / h).max(0.0) * walk;
        let shank = Vec3::new(0.0, 0.125 + 0.03 * lift - 0.1 * heel, 0.08 - 0.03 * c + 0.1 * heel - roll).normalize() * META * h;
        let socket = hips * Vec3::new(sf * 0.075 * h * k, 0.0, 0.0);
        // Let the supporting leg set the height of the hips, especially
        // stepping down. Leave a little bend even at full extension.
        let span = pelvis + socket - toe - shank;
        let reach = ((THIGH + SHIN) * 0.993 * h).powi(2);
        let drop = span.y - (reach - span.xz().length_squared()).max(0.0).sqrt();
        lower = lower.max(drop.min(0.10 * h) * stroll);
        let pitch = fold * stroll - 0.5 * lift * (1.0 - stroll) - 0.8 * heel - 0.7 * hop.max(0.0) + boot.map_or(0.0, |b| 0.7 * b.out);
        let foot = sole * Quat::from_rotation_y(yaw - sf * own.toes * (1.0 - run)) * Quat::from_rotation_x(pitch);
        // A paw spreads under them the moment it takes the weight, and closes
        // up again in the air.
        let taken = if u < duty { (u / 0.09).min((duty - u) / 0.14).min(1.0) } else { -(v * PI).sin() };
        let splay = (0.12 + 0.08 * run) * taken * walk + 0.05 * sf * onto * (1.0 - walk) - 0.14 * hop;
        Step { side: s, socket, toe, shank, foot, splay }
    });
    let pelvis = pelvis - Vec3::Y * lower;
    let spine = pelvis + Vec3::Y * 0.03 * h;
    let chest = spine + torso * Vec3::Y * 0.29 * h * stretch;
    out.push((Bone::Pelvis, Transform::from_translation(pelvis).with_rotation(hips)));
    out.push((Bone::Torso, Transform::from_translation(spine).with_rotation(torso).with_scale(Vec3::new(1.0, stretch, 1.0))));

    for Step { side: s, socket, toe, shank, foot, splay } in steps {
        let sf = s as f32;
        let hip = pelvis + socket;
        let (knee, hock) = reach(hip, toe + shank, THIGH * h, SHIN * h, Vec3::new(sf * 0.25, 0.0, -1.0));
        let toe = hock - shank;
        if let Some(kneel) = act_out.map(|g| g.kneel).filter(|k| *k > 0.0) {
            let joints = knelt([hip, knee, hock, toe], sf, h, slope, kneel);
            leg(&rest, s, joints, sole * Quat::from_rotation_x(-2.75 * kneel), out);
            continue;
        }
        leg(&rest, s, [hip, knee, hock, toe], foot, out);
        if let Some((_, foot)) = out.last_mut() {
            foot.scale = Vec3::new(1.0 + splay, 1.0 - 0.8 * splay, 1.0 + 0.4 * splay);
        }
    }

    // The tail hangs off the hips, swings against the stride, and comes up
    // to balance the body when it leans right over. A fish carries theirs
    // high and sculls with it.
    let (root, curl, scull) = match b.kind {
        Kind::Fish => (-0.55, 1.5, 0.4),
        // Too heavy to hold up: it sinks, and the end is carried clear.
        Kind::Dragon => (-0.72, 1.3, 0.24),
        _ => (-0.8, 1.15, 0.24),
    };
    // On the move, or in the middle of something, it has a job to do.
    let tail_ph = gait.tail_phase * TAU;
    let tail_under = tail_ph - duty * PI;
    let tail_twist = stride_twist * tail_ph.cos() + turn_twist;
    let tail_onto = standing_onto - tail_under.cos() * stride_sway;
    let free = (1.0 - 0.5 * walk) * (1.0 - 0.6 * c) * if act_out.is_some() { 0.0 } else { 1.0 };
    let mut at = pelvis + Vec3::new(0.0, -0.01 * h, 0.062 * h * k);
    for i in 0..TAIL {
        let f = i as f32 / TAIL as f32;
        let lift = 0.55 * c + drawn * (0.35 + 0.5 * f + 0.05 * yawn.shiver) + 0.1 * walk + 0.04 * (t * 0.6 + f).sin() + act_out.map_or(0.0, |g| g.tail) + gait.says.pitch(f) * free;
        let yaw = (tail_ph - i as f32 * 0.7).sin() * scull * (own.tail + (1.0 - own.tail) * run) * walk + (t * 0.7 - i as f32 * 0.55).sin() * 0.09 * (0.3 + f) - tail_twist - 0.12 * tail_onto + gait.says.yaw(f) * free;
        let along = if b.kind == Kind::Canine {
            // Swing across the body even where the brush points straight up.
            // A step picks up the base first. The crest travels out into the flag.
            let beat = 0.14 * walk * (2.0 * tail_under - 1.45 * f).cos();
            // Leave room for the shoulders when the torso rocks back.
            let lean = ((chest.z - spine.z) / (0.29 * h)).max(0.0);
            let pitch = gait.says.brush_pitch(b, f, run, lift) + beat - lean * f * (1.0 - run);
            let swing = yaw.clamp(-1.1, 1.1);
            Vec3::new(swing.sin(), pitch.sin() * swing.cos(), pitch.cos() * swing.cos())
        } else {
            let pitch = root + curl * f + lift;
            Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos())
        };
        let next = at + along * (b.tail * h / TAIL as f32);
        out.push((Bone::Tail(i), Transform::from_translation(at).with_rotation(turned(rest.along_tail, next - at))));
        at = next;
    }

    // Lost in it, they are not looking at anything.
    let head = act_out.map_or(head, |g| head.lerp(Vec2::new(0.0, g.chin), g.lost));
    let hang = Quat::IDENTITY.slerp(torso, act_out.map_or(0.0, |g| g.hang));
    let neck = chest + torso * Vec3::new(0.0, 0.05 * h, -0.008 * h);
    // Running, or looking down, the chin goes out over the chest and not into it.
    let pitch = head.y + nod(p).pitch - if act == Some(Act::Pick) { 0.3 } else { 0.0 };
    let crane = 0.1 * (-pitch).clamp(0.0, 1.0) * (1.0 - 0.6 * c) + 0.025 * run;
    let skull = neck + hang * Vec3::new(0.0, 0.085 + 0.2 * crane, -0.02 - 0.03 * c) * h + Quat::from_rotation_y(-head.x) * Vec3::NEG_Z * crane * h;
    // The neck goes some of the way round with the head.
    out.push((Bone::Nape, Transform::from_translation(neck).with_rotation(Quat::from_rotation_y(-head.x * 0.5) * Quat::from_rotation_x(pitch * 0.4))));
    let big = head_scale(p.young);
    let face = Transform::from_translation(skull + Vec3::Y * 0.012 * h * shrug)
        .with_rotation(Quat::from_rotation_y(-head.x) * Quat::from_rotation_x(pitch + laugh.pitch + (0.2 + 0.2 * big_yawn) * yawn.reach - 0.26 * yawn.slump + 0.015 * yawn.shiver) * Quat::from_rotation_z(cock - 0.5 * tilt.x))
        .with_scale(Vec3::splat(big));
    out.push((Bone::Head, face));

    // The left hand is spoken for if there is an umbrella in it, and both
    // of them are when the wind wants it.
    let brolly = p.holds_brolly(&now).filter(|held| !held.tucked);
    let wrestling = matches!(p.doing, Doing::Wrestling(_));
    // The right one has the rod, and the left helps when it is free.
    let rod = p.holds_rod(&now).filter(|hold| !hold.slung);
    // Pointing and waving are for whichever has nothing in it.
    let one_handed = load.is_some_and(|load| load.one_handed(h));
    // And then for the one on that side, or it goes across them where nobody sees it.
    let pointing = match p.points() {
        None => 0,
        Some(_) if one_handed => -1,
        Some(at) if p.beat().is_some() && brolly.is_none() && (to_local * (at - now.pos)).x < 0.0 => -1,
        Some(_) => 1,
    };

    for (n, s) in [-1i8, 1].into_iter().enumerate() {
        let sf = s as f32;
        let shoulder = chest + torso * Vec3::new(sf * 0.11 * h * k, (-0.025 + 0.03 * shrug) * h, 0.0);
        // Swung against the legs, and thrown forward by a stop.
        let fore = sf * ph.cos() * walk;
        // The arm comes round a little after the leg it goes with, further
        // forwards than back, and bends as it comes.
        let late = sf * (ph - 0.3).cos() * walk * own.arms;
        let ahead = late.max(0.0);
        // A pendulum rises at both ends. The elbow softens out front.
        let arc = 0.026 * late * late;
        // Swing around the flared hem instead of through it.
        let hem = if bodies::skirted(b) { 0.063 * k * (1.0 - 0.55 * ahead) } else { 0.0 };
        let easy = Vec3::new(sf * (0.055 + hem + own.wide - 0.026 * ahead), -0.338 + arc + 0.037 * ahead, 0.015 - 0.12 * late - 0.05 * ahead + 0.3 * tilt.y.min(0.0)) * h;
        let pump = if arms_back(p) {
            Vec3::new(sf * (0.07 + 0.01 * (t * 19.0 + sf).sin()), -0.06 + 0.015 * (t * 23.0 + sf).sin(), 0.31) * h
        } else {
            Vec3::new(sf * (0.05 - 0.05 * fore.max(0.0)), -0.19 + 0.1 * fore, -0.07 - 0.17 * fore) * h
        };
        let hang = shoulder + easy.lerp(pump, run);
        let mut pole = Vec3::new(sf * (0.95 - 0.48 * walk), -0.6, 0.6 + 0.48 * walk);
        // At ease: palm to the thigh, fingers half curled.
        let inwards = Vec3::X * -sf;
        let mut grip = Grip::new(inwards, if arms_back(p) { 0.5 - 0.5 * run } else { 0.85 + 0.35 * run });
        let mut manner = FLOURISH;
        let mut tool = None;
        let want = if let (Some(held), true) = (brolly, s < 0 || wrestling) {
            pole = Vec3::new(sf * 0.7, -0.9, 0.2);
            grip = Grip::new(Vec3::new(inwards.x, 0.0, -0.4), 1.25);
            local(held.hand) + to_local * (held.rot * Vec3::Y) * if s > 0 { 0.1 } else { 0.0 }
        } else if let Some(g) = act_out {
            let to = g.hands[n] + Vec3::new(0.004, 0.007, 0.0) * g.shake * (t * 58.0 + sf).sin();
            pole = Vec3::new(sf, -0.45, 0.45);
            // An open hand in the air is shown to everybody, a fist is not.
            grip = Grip::new(if to.y > 0.1 && g.curl < 0.5 * glee::FIST { Vec3::NEG_Z } else { inwards }, g.curl);
            if g.floor > 0.5 {
                // Straight down from the shoulders, whichever way the back lies.
                let under = Vec3::new(shoulder.x + sf * 0.03 * h, 0.0, shoulder.z - 0.03 * h);
                pole = Vec3::new(sf, 0.2, 0.7);
                grip = Grip::flat(Vec3::NEG_Y, Vec3::new(-sf * 0.25, 0.0, -1.0));
                under + Vec3::Y * ((0.355 + to.y) * h + slope.dot(under.xz()))
            } else {
                shoulder + torso * (to * Vec3::new(sf, 1.0, 1.0)) * h
            }
        } else if let (Some(hold), true) = (rod, s > 0 || p.wave <= 0.0 && !telling) {
            pole = Vec3::new(sf * 0.8, -0.8, 0.3);
            grip = Grip::new(Vec3::new(inwards.x, 0.2, -0.3), 1.2);
            manner = GRASP;
            local(hold.hands[if s > 0 { 0 } else { 1 }]) + Vec3::X * sf * 0.015
        } else if matches!(p.doing, Doing::Chasing) {
            // Both arms out for it, and not getting there.
            pole = Vec3::new(sf * 0.8, -0.5, 0.3);
            grip = Grip::new(Vec3::new(inwards.x * 0.5, -0.5, -0.4), 0.05);
            shoulder + Vec3::new(sf * (0.05 + 0.03 * (t * 11.0 + sf).sin()), -0.02 + 0.05 * (t * 13.0 + sf * 1.4).sin(), -0.29) * h
        } else if matches!(p.doing, Doing::Puffing(_)) && shrug == 0.0 {
            // Paws on their knees.
            pole = Vec3::new(sf, -0.2, 0.4);
            grip = Grip::flat(Vec3::NEG_Y, Vec3::new(-sf * 0.25, -0.25, -1.0));
            Vec3::new(sf * 0.1 * h * k, 0.27 * h, -0.13 * h)
        } else if let (Some(load), Some(so_far), Some(nail)) = (load, p.nailing(), p.reach) {
            pole = Vec3::new(sf, -0.4, 0.4);
            manner = GRASP;
            let (at, how, hammer) = load.nailing(s, h, shoulder, local(nail), so_far);
            grip = how;
            tool = hammer.map(|t| Transform { translation: t.translation - at, scale: Vec3::splat(h), ..t });
            at
        } else if let Some((at, how)) = load.filter(|_| s != pointing).and_then(|load| load.hand(sf, h)) {
            pole = Vec3::new(sf * 0.9, -0.5, 0.6);
            grip = how;
            manner = GRASP;
            at
        } else if let (Some(at), Some(Act::Paint), true) = (p.reach, p.act(), s > 0) {
            grip.curl = 1.1;
            manner = GRASP;
            local(at)
        } else if let Some(at) = p.reach.filter(|_| p.act() != Some(Act::Paint)) {
            grip.curl = 0.35;
            manner = GRASP;
            local(at) + Vec3::new(sf * 0.1, 0.02, 0.0)
        } else if p.wave > 0.0 && (s > 0) != (rod.is_some() || one_handed) {
            // With whichever is free.
            let (sweep, open) = wave(p);
            let side = Vec3::new(sf, 1.0, 1.0);
            pole = Vec3::new(sf, -0.3, -0.25);
            grip = Grip { palm: open.palm * side, flick: open.flick * sf, ..open };
            shoulder + sweep * side * h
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
        } else if shrug > 0.0 {
            pole = Vec3::new(sf * 0.2, -1.0, 0.6);
            grip = Grip::new(inwards.lerp(Vec3::Y, shrug), 0.5 - 0.4 * shrug);
            hang.lerp(shoulder + Vec3::new(sf * 0.2 * h, -0.05 * h, -0.12 * h), shrug)
        } else if let Some(Beat::Shape(so_far)) = p.beat() {
            // About so big: up together in front of them, and then out to the size of it.
            let k = ((so_far - 0.12) / 0.3).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            let jog = (so_far * 26.0).sin() * k;
            pole = Vec3::new(sf, -0.7, 0.3);
            if p.plea.is_some_and(|plea| plea.what == ItemKind::Ball) {
                // Round, and patted between two paws.
                grip = Grip::new(Vec3::new(inwards.x, 0.35 * sf * jog, 0.2), 0.45);
                chest + torso * Vec3::new(sf * (0.05 + 0.075 * k), -0.03 + 0.025 * jog * sf, -0.24) * h
            } else {
                // As long as their arms will go, and a chop at either end.
                grip = Grip::new(inwards, 0.05);
                chest + torso * Vec3::new(sf * (0.04 + 0.32 * k), 0.022 * jog, -0.24 + 0.05 * k) * h
            }
        } else if let (Some(at), true) = (p.points(), s == pointing) {
            // Over there, it was.
            let mut way = (to_local * (at - now.pos)).with_y(0.0).normalize_or(Vec3::NEG_Z);
            way.z = way.z.min(0.25);
            pole = Vec3::new(sf * 0.6, -0.9, 0.3);
            grip = Grip::new(Vec3::NEG_Y, 0.15);
            // At arm's length and well up, for whoever has to make it out from a rover.
            if p.beat().is_some() {
                shoulder + (way.normalize() + Vec3::Y * 0.4).normalize() * 0.335 * h
            } else {
                shoulder + (way * 0.27 + Vec3::Y * 0.03) * h
            }
        } else if yawn.reach > 0.0 && !polite {
            // One paw goes all the way up and the other is lost behind the
            // head, both by way of the outside.
            let k = yawn.reach;
            let high = if s > 0 { Vec3::new(0.1, 0.31, -0.01) } else { Vec3::new(-0.13, 0.17, 0.07) };
            pole = pole.lerp(Vec3::new(sf, if s > 0 { 0.1 } else { 0.6 }, 0.2), k);
            grip = Grip::new(inwards.lerp(Vec3::NEG_Z, k), 0.85 - 0.95 * k);
            let shake = Vec3::new(0.004, 0.006, 0.0) * yawn.shiver;
            hang.lerp(shoulder + (high + shake) * h, k) + Vec3::new(sf * 0.15, 0.0, -0.03) * h * (4.0 * k * (1.0 - k))
        } else if yawn.gape > 0.0 && s > 0 && act != Some(Act::Pick) {
            // A paw over it, as if that hid anything.
            let k = yawn.gape;
            pole = pole.lerp(Vec3::new(0.7, -0.9, 0.1), k);
            grip = Grip::new(inwards.lerp(Vec3::Z, k), 0.85 - 0.6 * k);
            // The wrist stays under the chin: it is the fingers that do the hiding.
            hang.lerp(skull + face.rotation * Vec3::new(0.045, -0.115, -0.13) * big * h, k) + Vec3::new(0.06, 0.0, -0.08) * h * (4.0 * k * (1.0 - k))
        } else if act == Some(Act::Pick) && laugh.clutch == 0.0 {
            // One paw holds the leaf aside and the other goes in after them.
            pole = Vec3::new(sf * 0.9, -0.7, 0.3);
            manner = GRASP;
            let (into, home) = picking(p, t);
            let high = 0.05 * (t * 0.31 + p.pos.x * 3.0).sin();
            if s < 0 {
                grip = Grip::new(Vec3::new(0.6, 0.1, -0.6), 0.3);
                shoulder + Vec3::new(-0.05, -0.16 + high, -0.23 - 0.02 * into) * h
            } else {
                grip = Grip::new(inwards.lerp(Vec3::NEG_Y, 0.5), 0.35 + 0.8 * (1.0 - into));
                let bush = shoulder + Vec3::new(-0.02, -0.2 - high, -0.32) * h;
                let back = match home {
                    Picked::Eaten => skull + face.rotation * Vec3::new(0.012, -0.035, -0.15) * big * h,
                    Picked::Kept => shoulder + Vec3::new(0.06, -0.27, -0.13) * h,
                };
                back.lerp(bush, into)
            }
        } else if laugh.clutch > 0.0 && s > 0 {
            // Bring a free paw across the belly as the shoulders come over.
            let reach = laugh.clutch;
            pole = pole.lerp(Vec3::new(sf, -0.8, 0.2), reach);
            grip = Grip::new(inwards.lerp(Vec3::Z, reach).normalize(), 0.5 - 0.15 * reach);
            let belly = chest + torso * Vec3::new(0.018, -0.13, -0.13 * k) * h;
            // Sweep around the sweater instead of cutting through the waist.
            let arc = 4.0 * reach * (1.0 - reach);
            hang.lerp(belly, reach) + Vec3::new(0.055, 0.0, -0.085) * h * arc
        } else if telling {
            // Both hands help tell it: up from the sides, palms open, never quite together.
            let beat = t * 2.6 + sf * 0.9 + p.pos.x;
            let big = 0.5 + 0.5 * (t * 0.7 + p.pos.z).sin();
            pole = Vec3::new(sf * 0.8, -0.7, 0.4);
            grip = Grip::new(Vec3::new(inwards.x * 0.5, 0.8, -0.3), 0.25 + 0.2 * beat.cos());
            let lift = if s > 0 { 1.0 } else { big };
            hang.lerp(chest + torso * Vec3::new(sf * (0.13 + 0.05 * beat.sin()) * h, (-0.13 + 0.045 * (beat * 1.3).sin()) * h, (-0.17 - 0.03 * beat.cos()) * h), lift)
        } else if let Some(held) = gait.poise.hand(b, sf, one_handed || brolly.is_some() || rod.is_some() || pointing != 0) {
            // Their own way of standing about.
            let k = held.on.clamp(0.0, 1.0);
            pole = pole.lerp(held.pole, k);
            grip = Grip { palm: grip.palm.lerp(held.grip.palm, k), curl: grip.curl.lerp(held.grip.curl, k), flat: held.grip.flat.map(|way| Vec3::NEG_Y.lerp(way, k)), flick: 0.0 };
            hang.lerp(spine + torso * (held.at - SPINE) * 0.1 * h, held.on) + torso * held.round * 0.1 * h * (4.0 * k * (1.0 - k))
        } else {
            hang
        };
        // From wherever it was before this came up.
        let want = shoulder + gait.hands[n].to(want - shoulder, 0.045 * h, manner, dt);
        if s > 0 && p.nailing().is_some() {
            let gone = Transform::from_scale(Vec3::ZERO);
            out.push((Bone::Hammer, tool.map_or(gone, |t: Transform| t.with_translation(want + t.translation))));
        }
        arm(&rest, h, torso, shoulder, want, pole, grip, s, out);
    }

    // Off the ground, and over, all of them at once.
    if let Some(g) = glee.filter(|g| g.up > 0.0) {
        let middle = Vec3::Y * 0.52 * h;
        let over = Quat::from_rotation_x(g.over);
        for (_, at) in out.iter_mut() {
            at.translation = over * (at.translation - middle) + middle + Vec3::Y * g.up;
            at.rotation = over * at.rotation;
        }
    }
}

/// The tail, the ears and all that hangs loose go where the finished pose
/// has thrown them.
fn settle_ends(p: &Resident, gait: &mut Momentum, turn: Quat, dt: f32, bank: impl Fn(Vec2) -> f32, out: &mut Vec<(Bone, Transform)>) {
    let b = &p.build;
    let mut tail = [Transform::IDENTITY; TAIL];
    for (bone, at) in out.iter() {
        match bone {
            Bone::Tail(i) => tail[*i] = *at,
            Bone::Head => gait.flop(at, turn, b.height, b.kind == Kind::Hare, dt),
            _ => {}
        }
    }
    let clearance = |i: usize, at: Vec2| tail_clear(b, i as f32 / TAIL as f32) + bank(at);
    let heavy = if matches!(b.kind, Kind::Dragon | Kind::Fish) { 1.18 } else { 1.0 };
    // A brush pulled taut at speed has less room to fold at each joint.
    let slack = if b.kind == Kind::Canine { 0.95 - 0.64 * gait.run } else { 0.95 };
    gait.trail(&mut tail, turn, Rest::new(b).along_tail, b.tail * b.height / TAIL as f32, heavy, slack, clearance, dt);
    gait.fur.bristle(crate::faces::bristling(p), dt);
    for (bone, at) in out.iter_mut() {
        if let Bone::Tail(i) = bone {
            *at = tail[*i].with_scale(gait.fur.brush(b));
        }
    }
    gait.fur.lie(b, turn, gait.wind, dt, out);
    gait.hang(b, turn, dt, out);
}

#[allow(clippy::too_many_arguments)]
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
        // There may be figures left from a game with more people in it.
        let Some(p) = play.game.people.get(puppet.who) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        // Indoors they can still be seen, in a house with a room to see into.
        let shown = p.outdoors() || p.house.is_some_and(|h| play.game.world.obstacles.get(h).is_some_and(|ob| tango_core::homes::kind(ob).is_some()));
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
        let rest = Vec2::new(0.0, -0.45 * now.crouch);
        let sup = p.supping();
        let want = match p.gaze {
            // Nobody finds their own mouth looking at the neighbours.
            _ if let Some(s) = sup.filter(|s| s.spoon.max(s.tip).max(s.over) > 0.02) => Vec2::new(0.0, 0.3 * s.tip - 0.12 * s.spoon - 0.3 * s.over),
            None if sup.is_some() => Vec2::new(0.0, -0.32),
            // From however their neck has ended up.
            Some(at) if let Some(body) = &p.body.or_else(|| p.sat(0.0)) => {
                let d = head_frame(p, body).inverse() * (to_local * (at - body.head()));
                Vec2::new(d.x.atan2(-d.z).clamp(-1.1, 1.1), d.y.atan2(d.xz().length()).clamp(-0.8, 0.5))
            }
            Some(at) => {
                let d = to_local * (at - (now.pos + Vec3::Y * p.build.height * (0.92 - 0.2 * now.crouch)));
                Vec2::new(d.x.atan2(-d.z).clamp(-1.3, 1.3), d.y.atan2(d.xz().length()).clamp(-1.0, 0.5))
            }
            // With hot water up to the ankles the chin comes up, and stays there.
            None if p.perched() => Vec2::new(0.0, 0.16),
            None => rest,
        };

        let ease = if frozen { 1.0 } else { 1.0 - (-9.0 * dt).exp() };
        puppet.want = want;
        puppet.head = puppet.head.lerp(want, ease);
        // What they have, or are down there taking hold of.
        let after = p.carrying.or_else(|| p.after().filter(|_| matches!(p.doing, Doing::Lifting(_))));
        let load = after.and_then(|i| play.game.items.get(i)).map(|it| Load::new(it, now.pos, to_local, p.carrying.is_some()));
        scratch.clear();
        let puppet = &mut *puppet;
        // Out of doors the ground they stand on is rarely level.
        let ground = |x: f32, z: f32| play.game.world.height(now.pos.x + x, now.pos.z + z);
        let feet = in_detail(cam.0, cam.1, p.pos, 0.3 * p.build.height);
        let slope = if feet && (ground(0.0, 0.0) - now.pos.y).abs() < 0.03 {
            const R: f32 = 0.22;
            Vec2::new(ground(R, 0.0) - ground(-R, 0.0), ground(0.0, R) - ground(0.0, -R)) / (2.0 * R)
        } else {
            Vec2::ZERO
        };
        // Watched at several times the pace, it all swings at that pace too.
        let lived = dt * play.rate.clamp(1, 4) as f32;
        let gait = &mut puppet.momentum;
        gait.follow(p, &now, slope, lived);
        // The same wind that takes their umbrellas.
        let (weather, clock) = (&play.game.weather, play.game.clock);
        let blows = weather.wind(clock) * (0.5 + 0.8 * weather.gust(clock, now.pos.xz()));
        gait.wind = Vec3::new(blows.x, 0.0, blows.y);
        let floor = |at: Vec2| feet.then(|| {
            let board = play.game.world.plots.tread_height(now.pos.xz() + at);
            (board.unwrap_or_else(|| ground(at.x, at.y)) - now.pos.y, board.is_some())
        });
        pose(p, puppet.clock, puppet.head, load, gait, lived, floor, &mut scratch);
        // A long tail can reach another surface entirely, e.g. the lip of a
        // road behind a bench. Correct the plane under the feet in close views.
        let plane = gait.slope(0.0);
        let bank = |at: Vec2| {
            if feet && at.length_squared() > 0.25 {
                (ground(at.x, at.y) - now.pos.y - plane.dot(at)).max(0.0)
            } else {
                0.0
            }
        };
        settle_ends(p, gait, Quat::from_rotation_y(-now.heading), lived, bank, &mut scratch);
        let loose = p.body.is_some() || p.sat(0.0).is_some();
        if puppet.loose != loose {
            puppet.loose = loose;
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
                if share < 1.0 {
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

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_brush_streams_out_in_a_run_and_curls_back_up_at_a_stop() {
        let game = crate::test_island::new_game();
        for dog in game.people.iter().filter(|p| p.build.kind == Kind::Canine) {
            let mut p = dog.clone();
            (p.doing, p.heading, p.crouch, p.talk) = (Doing::Walking, 0.0, 0.0, None);
            let b = p.build;
            let rest = Rest::new(&b);
            let mut gait = Momentum::default();
            let mut out = Vec::new();
            let mut step = |speed: f32| {
                p.speed = speed;
                p.stride += speed * DT;
                p.pos += p.forward() * speed * DT;
                gait.follow(&p, &p.now(0.0), Vec2::ZERO, DT);
                out.clear();
                pose(&p, 0.0, Vec2::ZERO, None, &mut gait, DT, |_| None, &mut out);
                settle_ends(&p, &mut gait, Quat::IDENTITY, DT, |_| 0.0, &mut out);
                let joint = |i| out.iter().find(|(bone, _)| *bone == Bone::Tail(i)).unwrap().1;
                let last = joint(TAIL - 1);
                let length = b.height * b.tail;
                (last.translation - joint(0).translation) / length + last.rotation * rest.along_tail / TAIL as f32
            };
            let run = 2.1 * b.height;
            for _ in 0..90 {
                step(run);
            }
            let flying = (0..60).map(|_| step(run)).sum::<Vec3>() / 60.0;
            let last = step(run);
            let braking = step(0.0);
            for _ in 0..120 {
                step(0.0);
            }
            let held = step(0.0);
            assert!(flying.z > 0.8 && held.y > flying.y + 0.24 && held.z > 0.4, "{}: {flying:?} to {held:?}", p.name);
            assert!(braking.distance(last) < 0.2, "the tip should follow the stop");
        }
    }

    #[test]
    fn a_bench_side_hello_lifts_the_hand_and_dips_the_head_without_moving_the_feet() {
        use tango_core::{gesture::Gesture, people::heading_to, rover::Controls, weather::Sky};
        let mut game = crate::test_island::new_game();
        game.clock = (3.0 * 24.0 + 14.0) * 3600.0;
        game.force_sky(Some(Sky::FAIR));
        game.gather();
        game.look_up();
        let bench = game.sitting.near(Vec2::new(2185.0, 3284.0)).unwrap();
        let i = game.people.iter().position(|p| p.name == "Odde").unwrap();
        assert!(game.go_and_sit(bench, i));
        let front = game.people[i].drawn.unwrap().at;
        let away = (front - game.sitting.places[bench].at).normalize();
        game.people[i].stand_at(&game.world, front);
        game.place_rover(front + away * 5.0, heading_to(-away));
        let mut gait = Momentum::default();
        let mut out = Vec::new();
        let mut sample = |p: &Resident| {
            out.clear();
            pose(p, 0.0, Vec2::ZERO, None, &mut gait, DT, |_| None, &mut out);
            [Bone::Pelvis, Bone::Foot(1), Bone::Hand(1), Bone::Head].map(|b| out.iter().find(|(bone, _)| *bone == b).unwrap().1)
        };
        for _ in 0..420 {
            game.tick(&Controls::default(), DT);
        }
        let rest = sample(&game.people[i]);
        for gesture in [Gesture::Wiggle, Gesture::Nod] {
            let mut peak = 0.0_f32;
            for frame in 0..210 {
                game.tick(&gesture.hands(frame as f32 * DT).unwrap_or_default(), DT);
                let p = &game.people[i];
                assert_eq!(p.act(), Some(Act::Bench));
                let now = sample(p);
                for k in 0..2 {
                    assert!(now[k].translation.distance(rest[k].translation) < 0.01);
                }
                peak = peak.max(if gesture == Gesture::Wiggle {
                    now[2].translation.y - now[3].translation.y
                } else {
                    now[3].rotation.angle_between(rest[3].rotation)
                });
            }
            assert!(peak > if gesture == Gesture::Wiggle { 0.01 } else { 0.30 }, "{gesture:?} reached {peak}");
        }
    }

    #[test]
    fn a_reply_to_the_rover_opens_its_eyes_for_the_smaller_second_dip() {
        let game = crate::test_island::new_game();
        let mut p = game.people[tango_core::island::MARO].clone();
        p.doing = Doing::Answering(0.0);
        let mut sample = |t: f32| {
            p.nod = 1.4 - t;
            nod(&p)
        };
        let (first, second) = (sample(0.35), sample(0.83));
        assert!(first.pitch < second.pitch && second.pitch < 0.0);
        assert!(first.shut > 0.9 && second.shut == 0.0);
        assert!(sample(0.65).pitch > 0.0);
        assert_eq!(sample(1.4).pitch, 0.0);
        p.doing = Doing::Carrying;
        p.nod = 1.4 - 0.35;
        assert!(nod(&p).pitch > first.pitch && nod(&p).shut == 0.0);
    }

    #[test]
    fn a_planted_paw_stays_on_its_step_as_the_walker_turns() {
        let game = crate::test_island::new_game();
        let mut p = game.people[0].clone();
        let h = p.build.height;
        (p.doing, p.heading, p.speed, p.crouch) = (Doing::Walking, 0.0, 0.66 * h, 0.0);
        (p.talk, p.gaze, p.stride, p.pos) = (None, None, 0.0, Vec3::ZERO);
        let (mut gait, mut out) = (Momentum::default(), Vec::new());
        let mut first = None;
        // One foot on a lower tread. Follow it from touchdown to mid stance.
        for frame in 0..19 {
            let now = p.now(0.0);
            gait.follow(&p, &now, Vec2::ZERO, DT);
            out.clear();
            let floor = |at: Vec2| Some((if p.pos.x + at.x < 0.0 { -0.055 * h } else { 0.0 }, true));
            pose(&p, frame as f32 * DT, Vec2::ZERO, None, &mut gait, DT, floor, &mut out);
            let paw = out.iter().find(|(b, _)| *b == Bone::Foot(-1)).unwrap().1;
            let turn = Quat::from_rotation_y(-now.heading);
            let pad = now.pos + turn * paw.translation;
            let tip = pad + turn * paw.rotation * Vec3::NEG_Z * 0.1 * h;
            let (from, end) = *first.get_or_insert((pad, tip));
            assert!((pad.y + 0.055 * h).abs() < 0.001);
            assert!(pad.distance(from) < 0.001 && tip.distance(end) < 0.001);
            p.heading += 0.55 * DT;
            p.pos += p.forward() * p.speed * DT;
            p.stride += p.speed * DT;
        }
    }

    #[test]
    fn a_foot_that_is_down_stays_where_it_was_put_and_only_a_run_leaves_the_ground() {
        let game = crate::test_island::new_game();
        // Everybody has a walk of their own. Up a hill.
        for p in &game.people {
            let h = p.build.height;
            for (pace, flies) in [(1.0, false), (3.2, true)] {
                let mut p = p.clone();
                (p.doing, p.heading, p.speed, p.crouch) = (Doing::Walking, 0.7, pace * 0.66 * h, 0.0);
                (p.talk, p.gaze) = (None, None);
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
                    pose(&p, n as f32 * DT, Vec2::ZERO, None, &mut gait, DT, |_| None, &mut out);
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
                // Hips carried too high for the stride would lift the back foot early.
                assert!(held > if flies { 60 } else { 230 }, "{} is hardly ever on the ground: {held}", p.name);
                assert!((air > 20) == flies, "{} at {pace}: {air} frames in the air", p.name);
            }
        }
    }
}
