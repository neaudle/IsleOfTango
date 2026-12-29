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
mod shape;

use crate::faces::sculpt::Skin;
use crate::people_view::{Bone, FORE, META, SHIN, TAIL, THIGH, UPPER, reach};
use bevy::camera::primitives::Aabb;
use bevy::mesh::VertexAttributeValues;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use tango_core::people::{Build, Cut, Extra, Kind};

/// From the wrist to the middle of the palm, as a share of height.
pub const PALM: f32 = 0.035;

const PELVIS: Vec3 = Vec3::new(0.0, 5.0, 0.0);
const SPINE: Vec3 = Vec3::new(0.0, 5.3, 0.0);
const NAPE: Vec3 = Vec3::new(0.0, 8.7, -0.08);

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
            along_tail: Vec3::new(0.0, -0.35, 0.94).normalize(),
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
            _ => Vec3::ZERO,
        }
    }
}

/// How thick the tail is `f` of the way down it, in tenths.
pub fn tail_radius(b: &Build, f: f32) -> f32 {
    let k = b.bulk;
    match b.kind {
        // Heavy where it leaves the hips and drawn out to a point.
        Kind::Dragon => k * (0.8 * (1.0 - f).max(0.0).powf(0.85) + 0.07),
        // Narrow, then a great brush, then a point.
        Kind::Canine => k * (0.3 + 0.5 * (std::f32::consts::PI * f.powf(0.85)).sin().max(0.0) - 0.2 * f * f),
        Kind::Bear => k * 0.42,
        Kind::Hare => k * (0.36 - 0.14 * f + 0.34 * (-((f - 0.86) / 0.14).powi(2)).exp()),
    }
}

/// The bones that bend a body, in the order its mesh counts them.
fn joints() -> Vec<Bone> {
    let mut all = vec![Bone::Pelvis, Bone::Torso, Bone::Nape];
    for s in [-1, 1] {
        all.extend([Bone::Thigh(s), Bone::Shin(s), Bone::Meta(s), Bone::Foot(s), Bone::Upper(s), Bone::Fore(s), Bone::Hand(s), Bone::Fingers(s)]);
    }
    all.extend((0..TAIL).map(Bone::Tail));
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
    skin.add(dress::clothes(&form).without(|p| form.frame(p) < -0.05));
    let follows = skin.points.iter().map(|p| form.follows(*p)).collect();
    Body { skin, follows }
}

/// What they go into the water in: the bath house's own, the same for all.
pub fn for_the_bath(b: &Build) -> Build {
    Build { cut: Cut::Vest, top: 0x2f4a7c, legs: 0x27406d, trim: 0xf2ead8, extra: Extra::None, ..*b }
}

/// Somebody's body in one set of clothes: what they have on every day, or
/// what they wear in the bath.
#[derive(Component)]
pub struct Outfit {
    pub who: usize,
    pub bath: bool,
}

pub fn change(play: Res<crate::Play>, mut outfits: Query<(&Outfit, &mut Visibility)>) {
    for (outfit, mut seen) in &mut outfits {
        let on = play.game.people.get(outfit.who).is_some_and(|p| p.bathing()) == outfit.bath;
        seen.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Hang a sculpted body on a figure, making the bones as it goes. Whoever
/// takes baths has a second one dressed for it, moved by the same bones.
/// Returns what each of `skins` is drawn by.
pub fn build(commands: &mut Commands, binds: &mut Assets<SkinnedMeshInverseBindposes>, plain: &Handle<StandardMaterial>, root: Entity, who: usize, b: &Build, skins: &[Handle<Mesh>]) -> Vec<Entity> {
    let (rest, unit) = (Rest::new(b), b.height * 0.1);
    let bones = joints();
    let binding: Vec<Mat4> = bones.iter().map(|bone| Mat4::from_translation(-rest.pivot(*bone) * unit)).collect();
    let joints: Vec<Entity> = bones.iter().map(|bone| commands.spawn((*bone, Transform::from_translation(rest.pivot(*bone) * unit), Visibility::Inherited)).id()).collect();
    commands.entity(root).add_children(&joints);
    // Room for whatever they get up to: arms in the air, tail out behind.
    let (middle, half) = (Vec3::new(0.0, 0.55, 0.1) * b.height, Vec3::new(0.7, 0.75, 0.9) * b.height);
    let skinned = SkinnedMesh { inverse_bindposes: binds.add(SkinnedMeshInverseBindposes::from(binding)), joints };
    let mut drawn = Vec::new();
    for (skin, bath) in skins.iter().zip([false, true]) {
        let id = commands.spawn((Mesh3d(skin.clone()), MeshMaterial3d(plain.clone()), skinned.clone(), Aabb { center: middle.into(), half_extents: half.into() }, Transform::IDENTITY)).id();
        if skins.len() > 1 {
            commands.entity(id).insert(Outfit { who, bath });
        }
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
        let game = tango_core::game::Game::new(42);
        let bones = joints();
        let both: Vec<_> = game.people.iter().flat_map(|p| [(p, 1.0, 90_000), (p, crate::people_view::figures::ROUGH, 20_000)]).collect();
        let bodies = crate::people_view::figures::all_at_once(&both, |(p, grain, _)| sculpt(&p.build, p.young, *grain));
        for ((p, _, most), body) in both.into_iter().zip(bodies) {
            let points = &body.skin.points;
            assert!(points.len() < most, "{} takes {} points", p.name, points.len());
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
