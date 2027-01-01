// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy, as made in Blender (`chompy.glb`), one object to a joint.
use super::casting::Casting;
use crate::models::model;
use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::LazyLock;
use tango_core::arm::{Arm, ArmSpec};

const STAGES: usize = 6;

#[derive(Component)]
pub(crate) enum Joint {
    Slew,
    Boom,
    /// Which one, and how far along the drawn-in boom its front edge is, m.
    Sleeve(usize, f32),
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
            Self::Boom => Transform::from_rotation(Quat::from_rotation_x(a.elev)),
            Self::Sleeve(i, end) => {
                // Each tube lies along the bend where it has got to, about its middle.
                const HALF: f32 = 0.072;
                let out = end - HALF + (a.len - a.spec.min_len) * i as f32 / STAGES as f32;
                let aside = |z: f32| Vec2::from(a.bow) * tango_core::chompy::bowed(z / a.len);
                let slope = (aside(out + 0.05) - aside(out - 0.05)) / 0.1;
                let turn = Quat::from_rotation_arc(Vec3::NEG_Z, Vec3::new(slope.x, slope.y, -1.0).normalize());
                Transform::from_translation(aside(out).extend(-out) + turn * Vec3::NEG_Z * HALF).with_rotation(turn)
            }
            Self::Wrist => {
                let hanging = Quat::from_rotation_x(-a.elev) * Quat::from_rotation_y(-a.wrist);
                let boom = Quat::from_rotation_y(-a.swing) * Quat::from_rotation_x(a.elev);
                let turn = if a.gaze < 0.002 { hanging } else { hanging.slerp(boom.inverse() * gazing(a.regard), a.gaze) };
                Transform::from_xyz(0.0, 0.0, -a.len).with_rotation(turn)
            }
            Self::Jaw(side) => Transform::from_xyz(side * a.gap * 0.5, -a.spec.drop, 0.0)
                .with_rotation(Quat::from_rotation_z(side * a.gaze * (0.08 + a.gap * 1.6).min(0.45))),
            Self::Rail(side) => Transform::from_xyz(side * a.gap * 0.25, 0.07 - a.spec.drop, 0.0)
                .with_scale(Vec3::new(a.gap * 0.5 + 0.012, 1.0, 1.0)),
        }
    }
}

pub(super) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, foot: Entity, spec: &ArmSpec) {
    let finish = materials.add(StandardMaterial { perceptual_roughness: 0.57, metallic: 0.18, ..default() });
    assemble(foot, spec, |parent, casting, joint| {
        // `sync` poses every joint before the first frame is drawn.
        let mut part = commands.spawn((Mesh3d(meshes.add(casting.mesh())), MeshMaterial3d(finish.clone()), Transform::IDENTITY, ChildOf(parent)));
        if let Some(joint) = joint {
            part.insert(joint);
        }
        part.id()
    });
}

/// Hang each piece from the one that carries it.
pub(super) fn assemble<T: Copy>(foot: T, spec: &ArmSpec, mut mount: impl FnMut(T, Casting, Option<Joint>) -> T) {
    static PIECES: LazyLock<HashMap<String, Casting>> = LazyLock::new(|| Casting::pieces(model!("chompy.glb")));
    let piece = |name: &str| {
        PIECES.get(name).cloned().unwrap_or_else(|| {
            warn!("chompy.glb has no {name}");
            Casting::default()
        })
    };
    mount(foot, piece("Base"), None);
    let slew = mount(foot, piece("Yoke"), Some(Joint::Slew));
    let boom = mount(slew, piece("Boom"), Some(Joint::Boom));
    // Collars stay exposed even when nested, and the tubes still overlap when
    // fully extended.
    for i in 1..=STAGES {
        mount(boom, piece(&format!("Sleeve{i}")), Some(Joint::Sleeve(i, spec.min_len - 0.047 + 0.007 * i as f32)));
    }
    let wrist = mount(boom, piece("Skull"), Some(Joint::Wrist));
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
            let wrist = Transform::from_translation(arm.spec.base)
                * Joint::Slew.pose(&arm) * Joint::Boom.pose(&arm) * Joint::Wrist.pose(&arm);
            for side in [-1.0, 1.0] {
                let pad = wrist * Joint::Jaw(side).pose(&arm);
                let expected = arm.grip(&rover) + arm.claw_rot(&rover) * Vec3::X * side * gap * 0.5;
                assert!((rover.pos + rover.rot * pad.translation).distance(expected) < 0.0002);
            }
            let mut previous = 0.0;
            for i in 1..=STAGES {
                let travel = -Joint::Sleeve(i, 0.1).pose(&arm).translation.z - 0.1;
                assert!(travel >= previous - 1e-6 && travel - previous + 0.007 < 0.144);
                previous = travel;
            }
            assert!((previous + arm.spec.min_len - len).abs() < 1e-6);
        }
    }

    #[test]
    fn the_model_has_every_piece_and_bites_where_the_simulation_does() {
        let (arm, _) = arm();
        let mut jaws = 0;
        assemble((), &arm.spec, |(), piece, joint| {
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
