// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The little salvage crane. Dimensions on the castings are in millimetres.
//! One vertex-painted mesh per moving piece, including the folded cargo version.
use super::*;
use bevy::mesh::PrimitiveTopology;
use std::f32::consts::TAU;
use tango_core::arm::{Arm, ArmSpec};

const GOLD: u32 = 0xe8a139;
const EDGE: u32 = 0xffce74;
const RED: u32 = 0xeb5428;
const IRON: u32 = 0x38434a;
const BOOT: u32 = 0x20282b;
const ALLOY: u32 = 0x97a7a5;
const BARE: u32 = 0xe1dcc0;
const STAGES: usize = 5;

#[derive(Component)]
pub(crate) enum Joint {
    Slew,
    Boom,
    Sleeve(usize),
    Wrist,
    Jaw(f32),
}

impl Joint {
    pub(super) fn pose(&self, a: &Arm) -> Transform {
        match *self {
            Self::Slew => Transform::from_rotation(Quat::from_rotation_y(-a.swing)),
            Self::Boom => Transform::from_rotation(Quat::from_rotation_x(a.elev)),
            Self::Sleeve(i) => Transform::from_xyz(0.0, 0.0, -(a.len - a.spec.min_len) * i as f32 / STAGES as f32),
            Self::Wrist => Transform::from_xyz(0.0, 0.0, -a.len)
                .with_rotation(Quat::from_rotation_x(-a.elev) * Quat::from_rotation_y(-a.wrist)),
            Self::Jaw(side) => Transform::from_xyz(side * a.gap * 0.5, -a.spec.drop, 0.0),
        }
    }
}

#[derive(Default)]
struct Casting {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Casting {
    // Extrude a convex profile with flat facets. Local Z is the shaft axis.
    fn prism(&mut self, rgb: u32, center: [f32; 3], rotation: Quat, depth: f32, profile: &[[f32; 2]]) {
        let color = srgb(rgb).to_linear().to_f32_array();
        let vertex = |i: usize, side: f32| {
            let [x, y] = profile[i];
            ((Vec3::from(center) + rotation * Vec3::new(x, y, depth * side * 0.5)) * 0.001).to_array()
        };
        let mut face = |triangle: [[f32; 3]; 3]| {
            self.points.extend_from_slice(&triangle);
            self.colors.extend([color; 3]);
        };
        for i in 0..profile.len() {
            let j = (i + 1) % profile.len();
            face([vertex(i, -1.0), vertex(j, -1.0), vertex(j, 1.0)]);
            face([vertex(i, -1.0), vertex(j, 1.0), vertex(i, 1.0)]);
            if i > 0 && j != 0 {
                face([vertex(0, 1.0), vertex(i, 1.0), vertex(j, 1.0)]);
                face([vertex(0, -1.0), vertex(j, -1.0), vertex(i, -1.0)]);
            }
        }
    }

    fn case(&mut self, rgb: u32, center: [f32; 3], size: [f32; 3], bevel: f32) {
        let [w, h, d] = size;
        let (x, y) = (w * 0.5, h * 0.5);
        let (a, b) = (x - bevel, y - bevel);
        self.prism(rgb, center, Quat::IDENTITY, d, &[[-a, -y], [a, -y], [x, -b], [x, b], [a, y], [-a, y], [-x, b], [-x, -b]]);
    }

    fn boss(&mut self, rgb: u32, center: [f32; 3], axis: Vec3, radius: f32, depth: f32) {
        let ring: [_; 16] = std::array::from_fn(|i| {
            let (s, c) = (TAU * i as f32 / 16.0).sin_cos();
            [radius * c, radius * s]
        });
        self.prism(rgb, center, Quat::from_rotation_arc(Vec3::Z, axis), depth, &ring);
    }

    fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.compute_flat_normals();
        mesh
    }
}

pub(crate) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, foot: Entity, spec: Option<&ArmSpec>) {
    let finish = materials.add(StandardMaterial { perceptual_roughness: 0.57, metallic: 0.18, ..default() });
    let mut mount = |parent, casting: Casting, joint: Option<Joint>, folded| {
        let mut part = commands.spawn((Mesh3d(meshes.add(casting.mesh())), MeshMaterial3d(finish.clone()), folded));
        if spec.is_some() && let Some(joint) = joint {
            part.insert(joint);
        }
        let id = part.id();
        commands.entity(parent).add_child(id);
        id
    };
    let mut base = Casting::default();
    base.case(IRON, [0.0, -83.0, 0.0], [108.0, 14.0, 108.0], 5.0);
    base.boss(BOOT, [0.0, -70.0, 0.0], Vec3::Y, 46.0, 12.0);
    base.boss(ALLOY, [0.0, -61.0, 0.0], Vec3::Y, 44.0, 6.0);
    for x in [-43.0, 43.0] {
        for z in [-43.0, 43.0] {
            base.boss(BARE, [x, -73.0, z], Vec3::Y, 5.0, 6.0);
        }
    }
    mount(foot, base, None, Transform::IDENTITY);

    let mut yoke = Casting::default();
    yoke.boss(IRON, [0.0, -51.0, 0.0], Vec3::Y, 48.0, 14.0);
    yoke.boss(GOLD, [0.0, -41.0, 0.0], Vec3::Y, 46.0, 6.0);
    for s in [-1.0, 1.0] {
        yoke.case(IRON, [s * 31.0, -19.0, 0.0], [12.0, 45.0, 46.0], 3.0);
        yoke.boss(GOLD, [s * 32.0, 0.0, 0.0], Vec3::X, 24.0, 15.0);
        yoke.boss(BOOT, [s * 41.0, 0.0, 0.0], Vec3::X, 16.0, 4.0);
        yoke.boss(BARE, [s * 44.0, 0.0, 0.0], Vec3::X, 11.0, 4.0);
        yoke.case(IRON, [s * 46.0, 0.0, 0.0], [2.0, 3.0, 14.0], 0.5);
    }
    let slew = mount(foot, yoke, Some(Joint::Slew), Transform::IDENTITY);
    let mut housing = Casting::default();
    housing.boss(IRON, [0.0; 3], Vec3::X, 24.0, 51.0);
    housing.case(GOLD, [0.0, 0.0, -66.0], [48.0, 50.0, 142.0], 10.0);
    housing.case(EDGE, [0.0, 23.0, -67.0], [26.0, 5.0, 114.0], 2.0);
    housing.case(IRON, [0.0, 0.0, -134.0], [50.0, 52.0, 14.0], 9.0);
    housing.case(BARE, [0.0, 0.0, -142.0], [46.0, 48.0, 3.0], 8.0);
    // Inset maker plate and paired faded bands around the service end.
    for s in [-1.0, 1.0] {
        housing.case(IRON, [s * 24.0, 0.0, -53.0], [2.0, 18.0, 42.0], 0.8);
        for z in [-42.0, -51.0, -60.0] {
            housing.case(EDGE, [s * 25.0, 0.0, z], [2.0, 10.0, 4.0], 0.5);
        }
    }
    for z in [-99.0, -114.0] {
        housing.case(BARE, [0.0, 0.0, z], [49.0, 51.0, 8.0], 10.0);
    }
    let boom = mount(slew, housing, Some(Joint::Boom), Transform::IDENTITY);
    // Each sleeve travels 122 mm at full throw. Collars stay exposed even
    // when nested, and the tubes still overlap when fully extended.
    let reach = spec.map_or(0.19, |a| a.min_len);
    for i in 1..=STAGES {
        let mut tube = Casting::default();
        let w = 46.0 - 6.0 * i as f32;
        let end = reach * 1000.0 - 47.0 + 7.0 * i as f32;
        tube.case(if i % 2 == 0 { ALLOY } else { 0x697e82 }, [0.0, 0.0, 72.0 - end], [w, w, 144.0], w * 0.16);
        tube.case(BOOT, [0.0, 0.0, 3.0 - end], [w + 5.0, w + 5.0, 6.0], w * 0.18);
        tube.case(if i == STAGES { RED } else { BARE }, [0.0, 0.0, 1.0 - end], [w + 6.0, w + 6.0, 2.0], w * 0.18);
        mount(boom, tube, Some(Joint::Sleeve(i)), Transform::IDENTITY);
    }

    let mut palm = Casting::default();
    palm.boss(IRON, [0.0; 3], Vec3::X, 17.0, 36.0);
    palm.boss(BARE, [0.0; 3], Vec3::X, 10.0, 40.0);
    palm.boss(BOOT, [0.0, -18.0, 0.0], Vec3::Y, 20.0, 10.0);
    let width = spec.map_or(124.0, |a| a.jaw * 1000.0 + 42.0);
    let rail = spec.map_or(-30.0, |a| 70.0 - a.drop * 1000.0);
    palm.case(IRON, [0.0, rail, 0.0], [width, 18.0, 28.0], 5.0);
    palm.case(GOLD, [0.0, rail, 0.0], [76.0, 30.0, 39.0], 8.0);
    palm.case(EDGE, [0.0, rail + 13.0, 0.0], [56.0, 5.0, 33.0], 2.0);
    for s in [-1.0, 1.0] {
        palm.case(RED, [s * (width * 0.5 - 5.0), rail, 0.0], [10.0, 23.0, 31.0], 4.0);
        palm.case(BOOT, [0.0, rail, s * 20.0], [45.0, 10.0, 2.0], 3.0);
        palm.case(BARE, [0.0, rail, s * 21.0], [5.0, 9.0, 2.0], 1.0);
    }
    let wrist = mount(boom, palm, Some(Joint::Wrist), Transform::from_xyz(0.0, 0.0, -reach).with_rotation(Quat::from_rotation_x(38_f32.to_radians())));
    for s in [-1.0, 1.0] {
        let mut finger = Casting::default();
        // Crooked forged shanks leave daylight above the replaceable pads.
        let point = |x: f32, y| [s * x, y, 0.0];
        finger.case(GOLD, point(13.0, 64.0), [24.0, 28.0, 42.0], 5.0);
        finger.boss(IRON, point(13.0, 60.0), Vec3::Z, 8.0, 45.0);
        finger.boss(BARE, point(13.0, 60.0), Vec3::Z, 4.0, 47.0);
        finger.case(IRON, point(17.0, 34.0), [13.0, 40.0, 24.0], 4.0);
        finger.case(ALLOY, point(13.0, 0.0), [14.0, 56.0, 28.0], 5.0);
        finger.case(BOOT, point(4.0, -2.0), [8.0, 56.0, 34.0], 3.0);
        finger.case(RED, point(16.0, -11.0), [17.0, 25.0, 32.0], 4.0);
        finger.case(EDGE, point(16.0, 1.0), [18.0, 7.0, 33.0], 2.0);
        mount(wrist, finger, Some(Joint::Jaw(s)), Transform::from_xyz(s * 0.025, -0.10, 0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::{rover::Rover, world::{Surface, World as Island}};

    #[test]
    fn moving_pads_track_the_simulated_grip_and_sleeves_overlap() {
        let island = Island::bench(Surface::Asphalt, 0.0, 0.0);
        let rover = Rover::parked(RoverSpec::cooler(), &island, Vec2::splat(1000.0), 0.0);
        let mut arm = Arm::stock(&rover);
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
                let travel = -Joint::Sleeve(i).pose(&arm).translation.z;
                assert!(travel >= previous && travel - previous + 0.007 < 0.144);
                previous = travel;
            }
            assert!((previous + arm.spec.min_len - len).abs() < 1e-6);
        }
    }
}
