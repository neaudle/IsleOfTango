// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ears are not boards. `animate` turns one where its owner wants it, and
//! from halfway up the rest of it follows late, goes past and comes back,
//! as slowly as it is long. Some people have one that never stood up.

use super::sculpt::{Skin, ease};
use crate::people_view::{Bob, Puppet};
use crate::rest::Settle;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use tango_core::people::{Build, Kind};

/// What bends a pair of ears. Sits on the figure they belong to.
#[derive(Component)]
pub struct Tips {
    ears: [Entity; 2],
    joints: [Entity; 2],
    /// How far up an ear bends, m before the head is drawn large.
    half: f32,
    /// How far forward each lies when nothing moves it, radians.
    fold: [f32; 2],
    quick: f32,
    bobs: [Option<Bob>; 2],
}

/// How far up it bends, in skulls, and how much of each point goes with the end.
pub fn bending(ear: &Skin) -> (f32, Vec<f32>) {
    let long = ear.points.iter().fold(0.0f32, |most, p| most.max(p.y));
    (0.46 * long, ear.points.iter().map(|p| ease(0.3, 0.64, p.y / long)).collect())
}

pub fn jointed(mesh: Mesh, bend: &[f32]) -> Mesh {
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[0, 1, 0, 0]; bend.len()]))
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, bend.iter().map(|w| [1.0 - w, *w, 0.0, 0.0]).collect::<Vec<_>>())
}

/// How far over each one hangs: a few canines and hares have one that flops.
fn folds(b: &Build, young: bool) -> [f32; 2] {
    let own = b.fur ^ b.face.iris.rotate_left(7) ^ b.hair;
    let one = match b.kind {
        Kind::Hare => own % 5 < 2,
        Kind::Canine => own % 7 < if young { 3 } else { 1 },
        _ => false,
    };
    let mut folds = [if b.kind == Kind::Hare { 0.12 } else { 0.0 }; 2];
    if one {
        folds[(own >> 9) as usize % 2] = if b.kind == Kind::Hare { 1.5 } else { 1.9 };
    }
    folds
}

pub fn hinge(commands: &mut Commands, binds: &mut Assets<SkinnedMeshInverseBindposes>, root: Entity, ears: [Entity; 2], half: f32, b: &Build, young: bool) {
    let at = Vec3::Y * half;
    let bind = binds.add(SkinnedMeshInverseBindposes::from(vec![Mat4::IDENTITY, Mat4::from_translation(-at)]));
    let joints = ears.map(|ear| {
        let joint = commands.spawn((Transform::from_translation(at), Visibility::Inherited, ChildOf(ear))).id();
        commands.entity(ear).insert(SkinnedMesh { inverse_bindposes: bind.clone(), joints: vec![ear, joint] });
        joint
    });
    let quick = match b.kind {
        Kind::Hare => 11.0,
        Kind::Dragon => 15.0,
        Kind::Canine => 17.0,
        Kind::Bear | Kind::Fish => 24.0,
    };
    commands.entity(root).insert(Tips { ears, joints, half, fold: folds(b, young), quick, bobs: [None; 2] });
}

pub fn flop(play: Res<crate::Play>, time: Res<Time>, mut figures: Query<(&Puppet, &mut Tips)>, at: Query<&GlobalTransform>, mut turns: Query<&mut Transform>) {
    if play.paused || play.waiting {
        return;
    }
    let dt = play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1);
    for (puppet, mut tips) in &mut figures {
        if !puppet.near {
            tips.bobs = [None; 2];
            continue;
        }
        let tips = &mut *tips;
        for n in 0..2 {
            // Where they were a frame ago, which is as good.
            let Ok(ear) = at.get(tips.ears[n]) else { continue };
            let (scale, turn, _) = ear.to_scale_rotation_translation();
            let long = 1.1 * tips.half * scale.y;
            let to = ear.transform_point(Vec3::Y * 2.1 * tips.half);
            let off = match &mut tips.bobs[n] {
                Some(bob) if bob.off(to).length() < 4.0 * long && dt > 0.0 => {
                    bob.step(to, tips.quick, 0.3, puppet.momentum.wind, dt);
                    turn.inverse() * bob.off(to) / long
                }
                bob => {
                    *bob = Some(Bob::still(to));
                    Vec3::ZERO
                }
            };
            // Pressed down on from above, the end of it folds forward.
            let back = (1.3 * off.z + 0.6 * off.y.min(0.0)).atan().clamp(-0.9, 1.0);
            let side = (1.3 * off.x).atan().clamp(-0.6, 0.6);
            if let Ok(mut joint) = turns.get_mut(tips.joints[n]) {
                let to = joint.with_rotation(Quat::from_rotation_z(-side) * Quat::from_rotation_x(back - tips.fold[n]));
                joint.settle(to);
            }
        }
    }
}
