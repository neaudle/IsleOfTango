// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The islanders from the neck down: one body each, sculpted in a resting
//! stance and bent by the bones `people_view` moves, with paws, a tail that
//! belongs to it and clothes cut to fit. `shape` is the animal, `dress` is
//! what they put on it, and `Rest` is the stance they are sculpted in.
//!
//! Lengths are in tenths of a figure's height. -z is the front.

mod dress;
pub mod ruff;
mod shape;

use crate::faces::sculpt::{Skin, ease};
use crate::people_view::{Bone, FORE, META, SHIN, TAIL, THIGH, UPPER, loose, reach};
pub use dress::{Girth, skirted};
use bevy::camera::primitives::Aabb;
use bevy::mesh::VertexAttributeValues;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use tango_core::people::{Build, Kind};

/// From the wrist to the middle of the palm, as a share of height.
pub const PALM: f32 = 0.035;

pub const PELVIS: Vec3 = Vec3::new(0.0, 5.0, 0.0);
pub const SPINE: Vec3 = Vec3::new(0.0, 5.3, 0.0);
pub const NAPE: Vec3 = Vec3::new(0.0, 8.7, -0.08);

/// Where every joint is while the body is being sculpted: stood up with the
/// arms held out from the sides and the tail straight. The right-hand side.
#[derive(Clone, Copy, Debug)]
pub struct Rest {
    pub hip: Vec3,
    pub knee: Vec3,
    pub hock: Vec3,
    pub toe: Vec3,
    pub shoulder: Vec3,
    pub elbow: Vec3,
    pub wrist: Vec3,
    pub knuckle: Vec3,
    /// Down the arm, and out of the palm.
    pub arm: Vec3,
    pub palm: Vec3,
    pub tail: Vec3,
    pub along_tail: Vec3,
    /// How long the tail is.
    pub trail: f32,
}

impl Rest {
    pub fn new(b: &Build) -> Rest {
        let k = b.bulk;
        let hip = Vec3::new(0.75 * k, 5.0, 0.0);
        let toe = Vec3::new(0.85 * k, 0.0, -0.3);
        let hock = toe + Vec3::new(0.0, 0.125, 0.08).normalize() * META * 10.0;
        let (knee, _) = reach(hip, hock, THIGH * 10.0, SHIN * 10.0, Vec3::new(0.25, 0.0, -1.0));
        let arm = Vec3::new(0.64, -0.77, 0.0).normalize();
        let shoulder = Vec3::new(1.1 * k, 7.95, 0.0);
        let elbow = shoulder + arm * UPPER * 10.0;
        let wrist = elbow + arm * FORE * 10.0;
        Rest {
            hip,
            knee,
            hock,
            toe,
            shoulder,
            elbow,
            wrist,
            knuckle: wrist + arm * 0.6,
            arm,
            palm: Vec3::new(arm.y, -arm.x, 0.0),
            tail: Vec3::new(0.0, 4.9, 0.62 * k),
            // A fish's is held up, or its fan would be sculpted into the floor.
            along_tail: Vec3::new(0.0, if b.kind == Kind::Fish { -0.08 } else { -0.35 }, 0.94).normalize(),
            trail: b.tail * 10.0,
        }
    }

    /// Where a bone turns.
    fn pivot(&self, bone: Bone) -> Vec3 {
        let side = |s: i8, at: Vec3| at * Vec3::new(s as f32, 1.0, 1.0);
        match bone {
            Bone::Pelvis => PELVIS,
            Bone::Torso => SPINE,
            Bone::Nape => NAPE,
            Bone::Thigh(s) => side(s, self.hip),
            Bone::Shin(s) => side(s, self.knee),
            Bone::Meta(s) => side(s, self.hock),
            Bone::Foot(s) => side(s, self.toe),
            Bone::Upper(s) => side(s, self.shoulder),
            Bone::Fore(s) => side(s, self.elbow),
            Bone::Hand(s) => side(s, self.wrist),
            Bone::Fingers(s) => side(s, self.knuckle),
            Bone::Tail(i) => self.tail + self.along_tail * self.trail * i as f32 / TAIL as f32,
            Bone::Scarf(..) | Bone::Hem(_) => loose::pivot(bone),
            Bone::Ruff(_) => ruff::PIVOT,
            Bone::Head | Bone::Hammer | Bone::Bowl | Bone::Broth | Bone::Spoon | Bone::Spoonful => Vec3::ZERO,
        }
    }
}

/// How thick the tail is `f` of the way down it, in tenths.
pub fn tail_radius(b: &Build, f: f32) -> f32 {
    let k = b.bulk;
    match b.kind {
        // As heavy as a thigh, still so halfway down, and then drawn out to a
        // point. Where it leaves the clothes it is no thicker than their cut.
        Kind::Dragon => k * (0.86 * (1.0 - f.max(0.0).powf(1.6)).max(0.0).powf(1.15) + 0.06) * (0.88 + 0.12 * crate::faces::sculpt::ease(0.04, 0.24, f)),
        // Narrow, then a great brush, then a point.
        Kind::Canine => k * (0.3 + 0.64 * (std::f32::consts::PI * f).sin().max(0.0) - 0.16 * f * f),
        Kind::Bear => k * 0.42,
        Kind::Hare => k * (0.36 - 0.14 * f + 0.34 * (-((f - 0.86) / 0.14).powi(2)).exp()),
        // Nearly as heavy as the hips, down to a narrow wrist for the fan. It
        // leaves the clothes no thicker than they are cut for.
        Kind::Fish => k * (0.8 + 0.28 * crate::faces::sculpt::ease(0.0, 0.28, f) - 0.47 * crate::faces::sculpt::ease(0.28, 0.95, f)),
    }
}

/// How far a fish's tail fan reaches above and below it, in tenths.
const FAN: f32 = 2.05;

/// How far the middle of the tail has to stay off the ground, `f` of the way
/// down it, m: a fish's rests on the edge of its fan.
pub fn tail_clear(b: &Build, f: f32) -> f32 {
    // The long hairs below the brush sweep past the narrow end of the core.
    let fringe = match b.kind {
        Kind::Canine => 1.4 * ease(0.22, 0.55, f) * (1.0 - 0.32 * ease(0.82, 1.0, f)),
        Kind::Fish => FAN * ease(0.45, 1.0, f),
        _ => 0.0,
    };
    tail_radius(b, f).max(fringe * b.bulk) * 0.1 * b.height + 0.02
}

/// The bones that bend a body, in the order its mesh counts them.
fn joints(b: &Build) -> Vec<Bone> {
    let mut all = vec![Bone::Pelvis, Bone::Torso, Bone::Nape];
    for s in [-1, 1] {
        all.extend([Bone::Thigh(s), Bone::Shin(s), Bone::Meta(s), Bone::Foot(s), Bone::Upper(s), Bone::Fore(s), Bone::Hand(s), Bone::Fingers(s)]);
    }
    all.extend((0..TAIL).map(Bone::Tail));
    all.extend(loose::bones(b));
    if ruff::has(b) {
        all.extend((0..4).map(Bone::Ruff));
    }
    all
}

/// The four bones a point goes with, and how much with each.
type Follows = ([u16; 4], [f32; 4]);

/// A sculpted body and what each point of it follows.
pub struct Body {
    skin: Skin,
    follows: Vec<Follows>,
}

impl Body {
    /// Drawn with a tenth of a height as `unit` metres.
    pub fn mesh(self, unit: f32) -> Mesh {
        let (index, weight): (Vec<_>, Vec<_>) = self.follows.into_iter().unzip();
        self.skin
            .mesh(unit)
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(index))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weight)
    }
}

/// `grain` is how many times bigger than the finest the strokes are.
pub fn sculpt(b: &Build, young: bool, grain: f32) -> Body {
    let form = shape::Form::new(b, young, grain);
    let mut skin = form.fur();
    // Nor are the insides of the clothes.
    let bare = skin.points.len();
    skin.add(dress::clothes(&form).without(|p| form.frame(p) < -0.05));
    let mut follows: Vec<Follows> = skin.points.iter().map(|p| form.follows(*p)).collect();
    let bones = joints(b);
    let first = |of: Bone| bones.iter().position(|bone| *bone == of);
    if let Some(first) = first(Bone::Hem(0)) {
        for (p, follows) in skin.points.iter().zip(&mut follows).skip(bare) {
            // Trousers are not going anywhere.
            loose::let_go(*p, ease(0.03, 0.14, dress::trousers(&form, *p)), first, follows);
        }
    }
    if let Some(first) = first(Bone::Scarf(0, 0)) {
        let (ends, theirs) = loose::scarf_ends(b, grain, first);
        skin.add(ends);
        follows.extend(theirs);
    }
    if let Some(first) = first(Bone::Ruff(0)) {
        let (fur, theirs) = ruff::sculpt(&form, first);
        skin.add(fur);
        follows.extend(theirs);
    }
    Body { skin, follows }
}

/// Hang a sculpted body on a figure, making the bones as it goes.
/// Returns what each of `skins` is drawn by.
pub fn build(commands: &mut Commands, binds: &mut Assets<SkinnedMeshInverseBindposes>, plain: &Handle<StandardMaterial>, root: Entity, b: &Build, skins: &[Handle<Mesh>]) -> Vec<Entity> {
    let (rest, unit) = (Rest::new(b), b.height * 0.1);
    let bones = joints(b);
    let binding: Vec<Mat4> = bones.iter().map(|bone| Mat4::from_translation(-rest.pivot(*bone) * unit)).collect();
    let joints: Vec<Entity> = bones.iter().map(|bone| commands.spawn((*bone, Transform::from_translation(rest.pivot(*bone) * unit), Visibility::Inherited)).id()).collect();
    commands.entity(root).add_children(&joints);
    // Room for whatever they get up to: arms in the air, tail out behind.
    let (middle, half) = (Vec3::new(0.0, 0.55, 0.1) * b.height, Vec3::new(0.7, 0.75, 0.9) * b.height);
    let skinned = SkinnedMesh { inverse_bindposes: binds.add(SkinnedMeshInverseBindposes::from(binding)), joints };
    let mut drawn = Vec::new();
    for skin in skins {
        let id = commands.spawn((Mesh3d(skin.clone()), MeshMaterial3d(plain.clone()), skinned.clone(), Aabb { center: middle.into(), half_extents: half.into() }, Transform::IDENTITY)).id();
        commands.entity(root).add_child(id);
        drawn.push(id);
    }
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_is_whole_stands_on_the_ground_and_moves_with_their_own_bones() {
        let game = crate::test_island::new_game();
        let bodies = crate::people_view::figures::all_at_once(&game.people, |p| sculpt(&p.build, p.young, crate::people_view::figures::GRAIN));
        for (p, body) in game.people.iter().zip(bodies) {
            let (points, bones) = (&body.skin.points, joints(&p.build));
            assert_eq!(points.len(), body.follows.len(), "{}", p.name);
            assert!(points.len() < 90_000, "{} takes {} points", p.name, points.len());
            assert!(points.iter().chain(&body.skin.normals).chain(&body.skin.colours).all(|v| v.is_finite()), "{}", p.name);
            let low = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            assert!((-0.1..0.12).contains(&low), "{} stands at {low}", p.name);
            for (at, (index, weight)) in points.iter().zip(&body.follows) {
                assert!((weight.iter().sum::<f32>() - 1.0).abs() < 1e-3, "{}: {weight:?} at {at}", p.name);
                for (i, w) in index.iter().zip(weight) {
                    // Nothing on one side is pulled about by the other.
                    if let Bone::Thigh(s) | Bone::Shin(s) | Bone::Hand(s) | Bone::Upper(s) = bones[*i as usize] {
                        assert!(*w < 0.05 || at.x * s as f32 > 0.0, "{}: {at} follows {:?}", p.name, bones[*i as usize]);
                    }
                }
            }
        }
    }
}
