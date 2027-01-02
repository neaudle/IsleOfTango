// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy, as made in Blender (`chompy.glb`), one object to a joint.
use super::casting::Casting;
use crate::models::model;
use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::LazyLock;
use tango_core::arm::Arm;

const STAGES: usize = 3;
const HEAD: f32 = 1.1;

#[derive(Component)]
pub(crate) enum Joint {
    Slew,
    UpperArm,
    Elbow,
    Forearm,
    Sleeve(usize),
    Wrist,
    /// The upper jaw is on the right, 1, and the lower on the left, -1.
    Jaw(f32),
    /// The slide a jaw runs out on.
    Rail(f32),
}

/// The head turned to look along `dir`, in the rover's frame: its mouth
/// opens down its own -Y, and its upper jaw is on its +X.
fn gazing(dir: Vec3) -> Quat {
    let up = (Vec3::Y - dir * dir.y).normalize_or(Vec3::NEG_Z);
    Quat::from_mat3(&Mat3::from_cols(up, -dir, up.cross(-dir)))
}

impl Joint {
    pub(super) fn pose(&self, a: &Arm) -> Transform {
        match *self {
            Self::Slew => Transform::from_rotation(Quat::from_rotation_y(-a.swing)),
            Self::UpperArm | Self::Elbow | Self::Forearm => {
                let elbow = a.elbow(a.len, a.bow);
                let pitch = Quat::from_rotation_x(a.elev);
                let axis = if matches!(self, Self::UpperArm) { elbow } else { Vec3::NEG_Z * a.len - elbow };
                let origin = if matches!(self, Self::UpperArm) { Vec3::ZERO } else { elbow };
                Transform::from_translation(pitch * origin)
                    .with_rotation(pitch * Quat::from_rotation_arc(Vec3::NEG_Z, axis.normalize()))
            }
            Self::Sleeve(i) => {
                // The two links have the same length. Space the collars evenly
                // between the end of each housing and the next pivot.
                let length = a.elbow(a.len, a.bow).length();
                let out = 0.14 + (length - 0.14) * i as f32 / STAGES as f32;
                Transform::from_translation(Vec3::NEG_Z * out)
            }
            Self::Wrist => {
                let hanging = Quat::from_rotation_y(-a.wrist);
                let gaze = Quat::from_rotation_y(a.swing) * gazing(a.regard);
                let turn = if a.gaze < 0.002 { hanging } else { hanging.slerp(gaze, a.gaze) };
                let tip = Quat::from_rotation_x(a.elev) * Vec3::NEG_Z * a.len;
                Transform::from_translation(tip).with_rotation(turn).with_scale(Vec3::splat(HEAD))
            }
            // Scale the head, including anything worn on the brow, about
            // the contact points. The simulated gap and drop stay in metres.
            Self::Jaw(side) => Transform::from_xyz(side * a.gap * 0.5 / HEAD, -a.spec.drop / HEAD, 0.0)
                .with_rotation(Quat::from_rotation_z(side * a.gaze * (0.08 + a.gap * 1.6).min(0.45))),
            Self::Rail(side) => Transform::from_xyz(side * a.gap * 0.25 / HEAD, 0.07 - a.spec.drop / HEAD, 0.0)
                .with_scale(Vec3::new(a.gap * 0.5 / HEAD + 0.012, 1.0, 1.0)),
        }
    }
}

pub(super) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, foot: Entity) {
    let finish = materials.add(StandardMaterial { perceptual_roughness: 0.57, metallic: 0.18, ..default() });
    assemble(foot, |parent, casting, joint| {
        // `sync` poses every joint before the first frame is drawn.
        let mut part = commands.spawn((Mesh3d(meshes.add(casting.mesh())), MeshMaterial3d(finish.clone()), Transform::IDENTITY, ChildOf(parent)));
        if let Some(joint) = joint {
            part.insert(joint);
        }
        part.id()
    });
}

/// Hang each piece from the one that carries it.
pub(super) fn assemble<T: Copy>(foot: T, mut mount: impl FnMut(T, Casting, Option<Joint>) -> T) {
    static PIECES: LazyLock<HashMap<String, Casting>> = LazyLock::new(|| Casting::pieces(model!("chompy.glb")));
    let piece = |name: &str| {
        PIECES.get(name).cloned().unwrap_or_else(|| {
            warn!("chompy.glb has no {name}");
            Casting::default()
        })
    };
    mount(foot, piece("Base"), None);
    let slew = mount(foot, piece("Yoke"), Some(Joint::Slew));
    let upper = mount(slew, piece("Boom"), Some(Joint::UpperArm));
    mount(slew, piece("Elbow"), Some(Joint::Elbow));
    let fore = mount(slew, piece("Forearm"), Some(Joint::Forearm));
    for i in 1..=STAGES {
        mount(upper, piece(&format!("Sleeve{i}")), Some(Joint::Sleeve(i)));
        mount(fore, piece(&format!("Sleeve{}", STAGES + i)), Some(Joint::Sleeve(i)));
    }
    let wrist = mount(slew, piece("Skull"), Some(Joint::Wrist));
    for (side, jaw) in [(1.0, "UpperJaw"), (-1.0, "LowerJaw")] {
        mount(wrist, piece("Rail"), Some(Joint::Rail(side)));
        mount(wrist, piece(jaw), Some(Joint::Jaw(side)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::{rover::{Rover, RoverSpec}, world::{Surface, World as Island}};

    fn arm() -> (Arm, Rover) {
        let island = Island::bench(Surface::Asphalt, 0.0, 0.0);
        let rover = Rover::parked(RoverSpec::runabout(), &island, Vec2::splat(1000.0), 0.0);
        (Arm::stock(&rover), rover)
    }

    #[test]
    fn moving_pads_track_the_simulated_grip_and_sleeves_overlap() {
        let (mut arm, rover) = arm();
        arm.swing = 1.2;
        arm.wrist = -0.7;
        for (len, elev, gap) in [(arm.spec.min_len, 0.55, arm.spec.jaw), (0.5, -0.3, 0.08), (arm.spec.max_len, 0.8, 0.0)] {
            (arm.len, arm.elev, arm.gap) = (len, elev, gap);
            arm.bow = if len == 0.5 { [0.14, 0.0] } else { [0.0, 0.0] };
            let wrist = Transform::from_translation(arm.spec.base)
                * Joint::Slew.pose(&arm) * Joint::Wrist.pose(&arm);
            for side in [-1.0, 1.0] {
                let pad = wrist * Joint::Jaw(side).pose(&arm);
                let expected = arm.grip(&rover) + arm.claw_rot(&rover) * Vec3::X * side * gap * 0.5;
                assert!((rover.pos + rover.rot * pad.translation).distance(expected) < 0.0002);
            }
            let mut previous = 0.14;
            for i in 1..=STAGES {
                let out = -Joint::Sleeve(i).pose(&arm).translation.z;
                assert!((0.007..0.144).contains(&(out - previous)));
                previous = out;
            }
            let end = Vec3::NEG_Z * previous;
            let elbow = Joint::Elbow.pose(&arm).translation;
            let fold = (Quat::from_rotation_x(-elev) * elbow).y;
            if len == arm.spec.min_len {
                assert!(fold > 0.15);
            } else if len == arm.spec.max_len {
                assert!((0.0..0.05).contains(&fold));
            }
            assert!(Joint::UpperArm.pose(&arm).transform_point(end).distance(elbow) < 1e-6);
            assert!(Joint::Forearm.pose(&arm).transform_point(end).distance(Joint::Wrist.pose(&arm).translation) < 1e-6);
            let centre = Transform::from_translation(arm.spec.base) * Joint::Slew.pose(&arm);
            let simulated = arm.along((arm.swing, elev, len), arm.bow, 0.5);
            assert!(centre.transform_point(elbow).distance(simulated) < 1e-6);
        }
    }

    #[test]
    fn the_model_has_every_piece_and_bites_where_the_simulation_does() {
        let mut jaws = 0;
        assemble((), |(), piece, joint| {
            assert!(!piece.points.is_empty(), "a piece is missing from chompy.glb");
            assert!(piece.colors.iter().any(|c| *c != piece.colors[0]) || matches!(joint, Some(Joint::Rail(_))), "a piece lost its colours");
            if let Some(Joint::Jaw(side)) = joint {
                jaws += 1;
                // The teeth meet where the pads close, and no part of one jaw is in the other.
                let inner = piece.points.iter().map(|p| p[0] * side).fold(f32::MAX, f32::min);
                assert!(inner.abs() < 0.0015, "the bite is {inner} out");
            }
        });
        assert_eq!(jaws, 2);
    }
}
