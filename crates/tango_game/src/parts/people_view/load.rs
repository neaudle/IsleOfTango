// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hands on what somebody is picking up, carrying or putting down, and what
//! the rest of them does about it. The island says where the thing is and how
//! they have hold of it (`tango_core::people::Hold`). This finds what there is
//! to hold on to there: the hoop, the bottom edge, the underside or the sides.
//! Whoever nails a thing up has a hammer for as long as that takes.

use super::{Bone, Grip, Puppet};
use bevy::prelude::*;
use tango_core::cargo::Item;
use tango_core::people::{BLOWS, Doing, GROUP, HOOP, Hold, READY, Resident};

/// How much of a blow is spent on the way up, and on the way down.
const UP: f32 = 0.6;
const HIT: f32 = 0.12;

/// From the fist to the head of the hammer, and from the middle of the head to
/// the face of it, in heights.
const REACH: f32 = 0.14;
const FACE: f32 = 0.026;

/// A thing they have hold of, or are about to, in the figure's own space.
#[derive(Clone, Copy)]
pub struct Load {
    at: Vec3,
    rot: Quat,
    half: Vec3,
    hold: Hold,
    /// They have it. Until then it is only being reached for.
    theirs: bool,
}

impl Load {
    /// Seen by somebody at `pos`, with `to_local` into their own space.
    pub fn new(it: &Item, pos: Vec3, to_local: Quat, theirs: bool) -> Load {
        Load { at: to_local * (it.pos - pos), rot: to_local * it.rot, half: it.half, hold: it.hold(), theirs }
    }

    /// Hanging from one hand, or under one arm.
    pub fn one_handed(&self, h: f32) -> bool {
        match self.hold {
            Hold::Swung => true,
            Hold::Tucked => self.theirs && (self.rot * Vec3::Z).z.abs() > 0.75 && self.at.x > 0.1 * h,
            Hold::Hugged => false,
        }
    }

    /// How far it reaches to the side, up and to the front from its middle.
    fn reaches(&self) -> Vec3 {
        let m = Mat3::from_quat(self.rot);
        m.x_axis.abs() * self.half.x + m.y_axis.abs() * self.half.y + m.z_axis.abs() * self.half.z
    }

    /// Where the hand on side `sf` goes and how it takes hold, if that one is needed.
    pub fn hand(&self, sf: f32, h: f32) -> Option<(Vec3, Grip)> {
        let inwards = Vec3::X * -sf;
        if self.one_handed(h) {
            let at = match self.hold {
                Hold::Swung => self.at + self.rot * Vec3::Y * HOOP,
                // Fingers round the bottom edge, and the board against the arm.
                _ => self.at + Vec3::new(0.012 * h, 0.012 * h - self.reaches().y, 0.0),
            };
            return (sf > 0.0).then_some((at, Grip::new(inwards, 1.25)));
        }
        let out = self.reaches();
        let (at, grip) = if out.x < 0.1 * h {
            // Either side of it, fingers going on underneath.
            (Vec3::new(sf * (out.x + 0.008 * h), -0.35 * out.y, 0.2 * out.z), Grip::new((inwards + Vec3::Y * 0.5).normalize(), 0.45))
        } else {
            // Too wide for that: from below, short of the ends of it.
            (Vec3::new(sf * (0.15 * h).min(0.6 * out.x),-out.y - 0.01 * h, 0.35 * out.z), Grip::new((Vec3::Y + inwards * 0.3).normalize(), 0.55))
        };
        let at = self.at + at;
        Some((at.with_y(at.y.max(0.02 * h)), grip))
    }

    /// The same while they nail it up, `t` seconds in with `left` to go and the
    /// next nail at `nail`. The right has a hammer, and that comes third. The left
    /// keeps the board, or the wall over it, from going anywhere.
    pub fn nailing(&self, s: i8, h: f32, shoulder: Vec3, nail: Vec3, (t, left): (f32, f32)) -> (Vec3, Grip, Option<Transform>) {
        let face = self.rot * Vec3::Y;
        let out = if face.dot(shoulder - self.at) < 0.0 { -face } else { face };
        let inwards = Vec3::X * -(s as f32);
        if s < 0 {
            // Straight out to it, and then as near the board as that arm goes,
            // well over to the left, out of the way of their own nose.
            let deep = (shoulder - self.at).dot(out) - self.half.y - 0.012 * h;
            let foot = shoulder - out * deep;
            let far = ((0.35 * h).powi(2) - deep * deep).max(0.0).sqrt();
            let near = (self.at - Vec3::X * 0.2 * h - foot).reject_from_normalized(out);
            // Fingers to the side: there may be a sill over it.
            let fingers = Vec3::new(-1.0, -0.35, -0.3).reject_from_normalized(out);
            return (foot + near.clamp_length_max(far), Grip::flat(-out, fingers), None);
        }
        // Out of a back pocket, and into it again.
        let pocket = shoulder + Vec3::new(0.07, -0.31, 0.06) * h;
        if t < 0.6 * READY || left < 0.25 {
            let seen = t > 0.4 * READY && left > 0.1;
            let hung = Transform::from_translation(pocket).with_rotation(Quat::from_rotation_x(-0.5));
            return (pocket, Grip::new(inwards, 1.35), seen.then_some(hung));
        }
        // On the nail the handle lies along the board, back towards the shoulder.
        let handle = (nail - shoulder).reject_from_normalized(out).normalize_or(Vec3::NEG_Y);
        let back = blow(t - READY);
        let fist = nail + (out * (FACE + 0.035 * back) - handle * (REACH - 0.05 * back)) * h;
        // The wrist does most of it.
        let turn = Quat::from_axis_angle(handle.cross(out).normalize(), 1.25 * back);
        let (up, strikes) = (turn * handle, turn * -out);
        let rot = Quat::from_mat3(&Mat3::from_cols(up.cross(strikes), up, strikes));
        let palm = (fist - shoulder).cross(up).normalize_or(inwards);
        let palm = if palm.dot(inwards) < 0.0 { -palm } else { palm };
        (fist, Grip::new(palm, 1.35), Some(Transform::from_translation(fist).with_rotation(rot)))
    }
}

/// How far back the hammer is `t` seconds after the first was drawn back, 0 on
/// the head of a nail. It goes back slowly and arrives all at once.
fn blow(t: f32) -> f32 {
    // Still on its way up to the first one.
    if t < 0.0 {
        return 0.0;
    }
    let u = (t * BLOWS).fract();
    if looks(t) {
        return 0.35 * (u * std::f32::consts::PI).sin();
    }
    if u < UP {
        let k = u / UP;
        k * k * (3.0 - 2.0 * k)
    } else {
        (1.0 - ((u - UP) / HIT).powi(2)).max(0.0)
    }
}

/// Having a look at how it is going.
fn looks(t: f32) -> bool {
    (t * BLOWS) as i32 % GROUP == GROUP - 1
}

/// How long ago the last blow landed, as a jolt that dies away, 1 to 0.
fn jolt(t: f32) -> f32 {
    let u = (t * BLOWS).fract();
    if t < 0.0 || looks(t) || u < UP + HIT { 0.0 } else { (-(u - UP - HIT) * 14.0).exp() }
}

/// What a load does to the rest of them.
#[derive(Clone, Copy, Default)]
pub struct Heft {
    /// Down on to their heels before it comes up, 0 to 1.
    pub gather: f32,
    /// How far the hips are bent and how far the back is: the legs do the
    /// lifting, and the back comes up after them.
    pub legs: f32,
    pub back: f32,
    /// Leaning away from what is in front of them, and from what is at their side.
    pub away: f32,
    pub aside: f32,
}

impl Heft {
    pub fn new(p: &Resident, load: Option<&Load>, crouch: f32) -> Heft {
        let mut heft = Heft { legs: crouch, back: crouch, ..default() };
        let Some(load) = load else { return heft };
        if let Doing::Lifting(t) = p.doing {
            // Hands on it, down a little further, and up.
            let k = ((t - 0.3) / 0.32).clamp(0.0, 1.0);
            heft.gather = k * k * (3.0 - 2.0 * k);
        }
        if p.doing == Doing::Carrying {
            heft.legs = crouch * (0.35 + 0.65 * crouch);
            heft.back = crouch * (1.6 - 0.6 * crouch);
        }
        if let Some((t, _)) = p.nailing() {
            heft.back += 0.05 * (jolt(t - READY) - blow(t - READY));
        } else if load.theirs {
            let stood = 1.0 - crouch;
            if load.one_handed(p.build.height) {
                heft.aside = 0.055 * stood;
            } else {
                heft.away = 0.07 * stood;
            }
        }
        heft
    }
}

/// A hammer held at the origin with the head up and facing +z, in heights.
fn hammer() -> Mesh {
    let tint = |mesh: Mesh, hex: u32| {
        let colour = crate::faces::sculpt::hex(hex).extend(1.0).to_array();
        let n = mesh.count_vertices();
        mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![colour; n])
    };
    let mut all = tint(Mesh::from(Cylinder::new(0.0065, 0.19)).translated_by(Vec3::Y * 0.055), 0xb07a45);
    // The head, the face of it, and the peen drawn down behind.
    let head = [(Vec3::new(0.018, 0.02, 0.026), 0.0), (Vec3::new(0.024, 0.025, 0.013), 0.0195), (Vec3::new(0.017, 0.008, 0.024), -0.022)];
    for (size, along) in head {
        all.merge(&tint(Mesh::from(Cuboid::from_size(size)).translated_by(Vec3::new(0.0, REACH, along)), 0x4a4e55)).expect("the same attributes in every part");
    }
    all
}

type Shared = (Handle<Mesh>, Handle<StandardMaterial>);

/// Give whoever is nailing something up a hammer, and take it off them after.
pub fn hammers(mut commands: Commands, play: Res<crate::Play>, mut shared: Local<Option<Shared>>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, figures: Query<(Entity, &Puppet)>, bones: Query<(Entity, &Bone, &ChildOf)>) {
    let mut have: Vec<(Entity, Entity)> = Vec::new();
    // Nobody has had one yet: no need to look.
    if shared.is_some() {
        have.extend(bones.iter().filter(|(_, bone, _)| **bone == Bone::Hammer).map(|(id, _, of)| (id, of.0)));
    }
    for (root, puppet) in &figures {
        if play.game.people.get(puppet.who).is_none_or(|p| p.nailing().is_none()) {
            continue;
        }
        if let Some(k) = have.iter().position(|(_, of)| *of == root) {
            have.swap_remove(k);
            continue;
        }
        let (mesh, steel) = shared.get_or_insert_with(|| (meshes.add(hammer()), materials.add(StandardMaterial { perceptual_roughness: 0.6, ..default() })));
        // Nowhere to be seen until `pose` puts it in their hand.
        commands.spawn((Bone::Hammer, Mesh3d(mesh.clone()), MeshMaterial3d(steel.clone()), Transform::from_scale(Vec3::ZERO), Visibility::Inherited, ChildOf(root)));
    }
    for (id, _) in have {
        commands.entity(id).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::cargo::ItemKind;

    fn seen(kind: ItemKind, at: Vec3, rot: Quat) -> Load {
        Load::new(&Item::at(kind, at, rot), Vec3::ZERO, Quat::IDENTITY, true)
    }

    #[test]
    fn a_hand_goes_to_what_there_is_to_hold() {
        let h = 2.0;
        // A basket by the hoop, wherever it has swung to, and the other hand is free.
        let tipped = seen(ItemKind::Basket, Vec3::new(0.4, 0.7, 0.0), Quat::from_rotation_x(0.3));
        let (at, _) = tipped.hand(1.0, h).unwrap();
        assert!((at.distance(Vec3::new(0.4, 0.7, 0.0)) - HOOP).abs() < 1e-4 && at.z > 0.05);
        assert!(tipped.hand(-1.0, h).is_none());
        // A board under one arm by its bottom edge. Across them, from below with both.
        let under = seen(ItemKind::Plank, Vec3::new(0.35, 1.0, 0.0), Quat::from_rotation_z(-1.57));
        assert!((under.hand(1.0, h).unwrap().0.y - 0.88).abs() < 0.02 && under.hand(-1.0, h).is_none());
        let across = seen(ItemKind::Plank, Vec3::new(0.0, 1.0, -0.4), Quat::from_rotation_y(1.57));
        let (l, r) = (across.hand(-1.0, h).unwrap().0, across.hand(1.0, h).unwrap().0);
        assert!(l.y < 0.99 && r.x - l.x > 0.4 && (l.x + r.x).abs() < 1e-5);
        // So is a fish, and not by its two ends.
        let fish = seen(ItemKind::Fish, Vec3::new(0.0, 1.0, -0.4), Quat::from_rotation_y(-1.57) * Quat::from_rotation_z(1.05));
        let tail = fish.reaches().x;
        assert!(tail > 0.1 * h && fish.hand(1.0, h).unwrap().0.x < 0.7 * tail);
        // Anything narrow is held at the sides.
        let small = seen(ItemKind::Duck, Vec3::new(0.0, 1.0, -0.4), Quat::IDENTITY);
        assert!(small.hand(1.0, h).unwrap().0.x < 0.12);
    }

    #[test]
    fn the_hammer_comes_down_on_the_nail_far_faster_than_it_went_up() {
        const DT: f32 = 1.0 / 240.0;
        let speeds: Vec<f32> = (0..(1.2 / DT) as usize).map(|n| (blow((n + 1) as f32 * DT) - blow(n as f32 * DT)) / DT).collect();
        let (back, hit) = (speeds.iter().copied().fold(0.0, f32::max), -speeds.iter().copied().fold(0.0, f32::min));
        assert!(hit > 3.0 * back, "{hit} against {back}");
        // A board on a wall in front of them, face out.
        let (h, nail) = (2.0, Vec3::new(0.4, 0.4, -0.88));
        let wall = seen(ItemKind::Plank, Vec3::new(0.0, 0.4, -0.9), Quat::from_mat3(&Mat3::from_cols(Vec3::Y, Vec3::Z, Vec3::X)));
        let shoulder = Vec3::new(0.2, 1.0, -0.3);
        let lands = READY + (UP + HIT + 0.01) / BLOWS;
        let (fist, _, hammer) = wall.nailing(1, h, shoulder, nail, (lands, 2.0));
        let struck = hammer.unwrap().transform_point(Vec3::new(0.0, REACH, FACE) * h);
        assert!(struck.distance(nail) < 0.01, "it lands {} m off", struck.distance(nail));
        assert!(fist.distance(shoulder) < 0.375 * h, "and is held {} m from the shoulder", fist.distance(shoulder));
    }
}
