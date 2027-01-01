// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The little salvage crane. Dimensions on the castings are in millimetres.
//! One vertex-painted mesh per moving piece, including the folded cargo version.
use super::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use std::f32::consts::TAU;
use tango_core::arm::{Arm, ArmSpec};

const GOLD: u32 = 0xe8a139;
const EDGE: u32 = 0xffce74;
pub(super) const RED: u32 = 0xeb5428;
pub(super) const IRON: u32 = 0x38434a;
const BOOT: u32 = 0x20282b;
pub(super) const ALLOY: u32 = 0x97a7a5;
pub(super) const BARE: u32 = 0xe1dcc0;
const GLASS: u32 = 0x9fd8d2;
const STAGES: usize = 6;

#[derive(Component)]
pub(crate) enum Joint {
    Slew,
    Boom,
    /// Which one, and how far along the drawn-in boom its middle is, m.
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
            Self::Sleeve(i, middle) => {
                // Each tube lies along the bend where it has got to.
                let out = middle + (a.len - a.spec.min_len) * i as f32 / STAGES as f32;
                let aside = |z: f32| Vec2::from(a.bow) * tango_core::chompy::bowed(z / a.len);
                let slope = (aside(out + 0.05) - aside(out - 0.05)) / 0.1;
                let turn = Quat::from_rotation_arc(Vec3::NEG_Z, Vec3::new(slope.x, slope.y, -1.0).normalize());
                Transform::from_translation(aside(out).extend(-out) + turn * Vec3::Z * middle).with_rotation(turn)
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

#[derive(Default)]
pub(super) struct Casting {
    pub(super) points: Vec<[f32; 3]>,
    pub(super) colors: Vec<[f32; 4]>,
}

impl Casting {
    // Extrude a convex profile with flat facets. Local Z is the shaft axis.
    pub(super) fn prism(&mut self, rgb: u32, center: [f32; 3], rotation: Quat, depth: f32, profile: &[[f32; 2]]) {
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

    pub(super) fn case(&mut self, rgb: u32, center: [f32; 3], size: [f32; 3], bevel: f32) {
        let [w, h, d] = size;
        let (x, y) = (w * 0.5, h * 0.5);
        let (a, b) = (x - bevel, y - bevel);
        self.prism(rgb, center, Quat::IDENTITY, d, &[[-a, -y], [a, -y], [x, -b], [x, b], [a, y], [-a, y], [-x, b], [-x, -b]]);
    }

    pub(super) fn boss(&mut self, rgb: u32, center: [f32; 3], axis: Vec3, radius: f32, depth: f32) {
        let ring: [_; 16] = std::array::from_fn(|i| {
            let (s, c) = (TAU * i as f32 / 16.0).sin_cos();
            [radius * c, radius * s]
        });
        self.prism(rgb, center, Quat::from_rotation_arc(Vec3::Z, axis), depth, &ring);
    }

    /// A jaw's side view, the inner face on x = 0 and x outwards, cut from
    /// plate this thick. `side` mirrors it for the lower jaw.
    fn plate(&mut self, rgb: u32, side: f32, z: f32, depth: f32, outline: &[[f32; 2]]) {
        let mut outline: Vec<_> = outline.iter().map(|[x, y]| [x * side, *y]).collect();
        if side < 0.0 {
            outline.reverse();
        }
        self.prism(rgb, [0.0, 0.0, z], Quat::IDENTITY, depth, &outline);
    }

    /// Something turned on a lathe: how far out and how high, from the bottom
    /// up, round Y.
    pub(super) fn round(rgb: u32, profile: &[(f32, f32)]) -> Casting {
        let mut c = Casting::default();
        let color = srgb(rgb).to_linear().to_f32_array();
        const ROUND: usize = 20;
        let at = |(r, y): (f32, f32), k: usize| {
            let (s, c) = (TAU * k as f32 / ROUND as f32).sin_cos();
            [r * c * 0.001, y * 0.001, r * s * 0.001]
        };
        for (low, high) in profile.iter().zip(&profile[1..]) {
            for k in 0..ROUND {
                // On the axis there is nothing to one of the two halves.
                if low.0 > 0.0 {
                    c.points.extend([at(*low, k), at(*high, k), at(*low, k + 1)]);
                    c.colors.extend([color; 3]);
                }
                if high.0 > 0.0 {
                    c.points.extend([at(*high, k), at(*high, k + 1), at(*low, k + 1)]);
                    c.colors.extend([color; 3]);
                }
            }
        }
        c
    }

    /// One made in Blender, each face in the plain colour of its material.
    pub(super) fn read(model: crate::models::Model) -> Casting {
        if let Some((_, bytes)) = model.preview() {
            if let Some(casting) = Self::parse(&bytes) {
                return casting;
            }
            warn!("Invalid {} preview, using shipped mesh", model.name);
        }
        Self::parse(model.bytes).expect(model.name)
    }

    fn parse(bytes: &[u8]) -> Option<Casting> {
        let file = gltf::Gltf::from_slice(bytes).ok()?;
        let data = file.blob.as_deref()?;
        let mut c = Casting::default();
        for node in file.nodes() {
            let Some(mesh) = node.mesh() else { continue };
            let at = Mat4::from_cols_array_2d(&node.transform().matrix());
            for p in mesh.primitives().filter(|p| p.mode() == gltf::mesh::Mode::Triangles) {
                let reader = p.reader(|b| (b.index() == 0).then_some(data));
                let points: Vec<[f32; 3]> = reader.read_positions()?.map(|p| at.transform_point3(p.into()).to_array()).collect();
                let color = p.material().pbr_metallic_roughness().base_color_factor();
                for i in reader.read_indices()?.into_u32() {
                    c.points.push(*points.get(i as usize)?);
                    c.colors.push(color);
                }
            }
        }
        (!c.points.is_empty()).then_some(c)
    }

    /// Fix another casting to this one, turned and moved.
    pub(super) fn set(&mut self, other: Casting, turn: Quat, at: Vec3) {
        self.points.extend(other.points.into_iter().map(|p| (turn * Vec3::from(p) + at * 0.001).to_array()));
        self.colors.extend(other.colors);
    }

    pub(super) fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.compute_flat_normals();
        mesh
    }
}

pub(crate) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, foot: Entity, spec: Option<&ArmSpec>) {
    let finish = materials.add(StandardMaterial { perceptual_roughness: 0.57, metallic: 0.18, ..default() });
    assemble(foot, spec, |parent, casting, joint, folded| {
        let mut part = commands.spawn((Mesh3d(meshes.add(casting.mesh())), MeshMaterial3d(finish.clone()), folded));
        if spec.is_some() && let Some(joint) = joint {
            part.insert(joint);
        }
        let id = part.id();
        commands.entity(parent).add_child(id);
        id
    });
}

pub(super) fn assemble<T: Copy>(foot: T, spec: Option<&ArmSpec>, mut mount: impl FnMut(T, Casting, Option<Joint>, Transform) -> T) {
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
    // Each sleeve travels 135 mm at full throw. Collars stay exposed even
    // when nested, and the tubes still overlap when fully extended.
    let reach = spec.map_or(0.19, |a| a.min_len);
    for i in 1..=STAGES {
        let mut tube = Casting::default();
        let w = 46.0 - 5.0 * i as f32;
        let end = reach * 1000.0 - 47.0 + 7.0 * i as f32;
        // The fourth is the one that gives, in ribbed rubber.
        let ribbed = i == 4;
        tube.case(if ribbed { BOOT } else if i % 2 == 0 { ALLOY } else { 0x697e82 }, [0.0, 0.0, 72.0 - end], [w, w, 144.0], w * 0.16);
        for k in (0..9).filter(|_| ribbed) {
            tube.case(IRON, [0.0, 0.0, 16.0 + 14.0 * k as f32 - end], [w + 3.0, w + 3.0, 6.0], w * 0.3);
        }
        tube.case(BOOT, [0.0, 0.0, 3.0 - end], [w + 5.0, w + 5.0, 6.0], w * 0.18);
        tube.case(if i == STAGES { RED } else { BARE }, [0.0, 0.0, 1.0 - end], [w + 6.0, w + 6.0, 2.0], w * 0.18);
        mount(boom, tube, Some(Joint::Sleeve(i, (end - 72.0) * 0.001)), Transform::IDENTITY);
    }

    let mut palm = Casting::default();
    palm.boss(IRON, [0.0; 3], Vec3::X, 17.0, 36.0);
    palm.boss(BARE, [0.0; 3], Vec3::X, 10.0, 40.0);
    palm.boss(BOOT, [0.0, -18.0, 0.0], Vec3::Y, 20.0, 10.0);
    // Chompy's head: the back of the skull stays put, and the jaws run in
    // and out of it on two slides.
    let rail = spec.map_or(-30.0, |a| 70.0 - a.drop * 1000.0);
    palm.case(IRON, [0.0, rail, 0.0], [44.0, 26.0, 40.0], 7.0);
    palm.case(BOOT, [-16.0, rail + 10.0, 0.0], [18.0, 14.0, 30.0], 4.0);
    palm.case(ALLOY, [0.0, rail - 9.0, 0.0], [38.0, 6.0, 44.0], 2.0);
    let wrist = mount(boom, palm, Some(Joint::Wrist), Transform::from_xyz(0.0, 0.0, -reach).with_rotation(Quat::from_rotation_x(38_f32.to_radians())));
    for s in [-1.0, 1.0] {
        // A metre long, to be drawn at whatever length it is run out to.
        let mut slide = Casting::default();
        for z in [-13.0, 13.0] {
            slide.case(ALLOY, [0.0, 0.0, z], [1000.0, 8.0, 7.0], 2.0);
        }
        mount(wrist, slide, Some(Joint::Rail(s)), Transform::from_xyz(s * 0.0125, -0.03, 0.0).with_scale(Vec3::new(0.037, 1.0, 1.0)));

        let mut jaw = Casting::default();
        let point = |x: f32, y, z| [s * x, y, z];
        if s > 0.0 {
            // Above, a short deep wedge with a lens either side of the brow.
            jaw.plate(GOLD, s, 0.0, 44.0, &[[5.0, -4.0], [15.0, -2.0], [42.0, 52.0], [40.0, 74.0], [27.0, 86.0], [5.0, 86.0]]);
            jaw.plate(GOLD, s, 0.0, 26.0, &[[5.0, -30.0], [9.0, -31.0], [17.0, 0.0], [5.0, 4.0]]);
            jaw.plate(EDGE, s, 0.0, 14.0, &[[14.0, -8.0], [18.0, -8.0], [46.0, 50.0], [44.0, 74.0], [38.0, 74.0]]);
            for z in [-1.0, 1.0] {
                jaw.boss(IRON, point(25.0, 46.0, z * 23.0), Vec3::Z, 12.0, 6.0);
                jaw.boss(BARE, point(25.0, 46.0, z * 26.0), Vec3::Z, 9.5, 3.0);
                jaw.boss(BOOT, point(25.0, 44.0, z * 28.0), Vec3::Z, 6.5, 2.0);
                jaw.boss(GLASS, point(27.5, 47.0, z * 29.5), Vec3::Z, 2.2, 1.5);
            }
        } else {
            // Below, a longer slim one that turns up at the tip.
            jaw.plate(IRON, s, 0.0, 38.0, &[[5.0, -10.0], [15.0, -14.0], [24.0, 30.0], [22.0, 84.0], [5.0, 84.0]]);
            jaw.plate(GOLD, s, 0.0, 30.0, &[[4.0, -44.0], [11.0, -42.0], [19.0, -8.0], [5.0, -4.0]]);
            jaw.boss(BARE, point(14.0, 62.0, 0.0), Vec3::Z, 7.0, 42.0);
            jaw.boss(IRON, point(14.0, 62.0, 0.0), Vec3::Z, 3.5, 44.0);
        }
        // Replaceable pads, toothed so they bite.
        jaw.case(BOOT, point(3.0, 16.0, 0.0), [6.0, 72.0, 30.0], 2.0);
        for y in [-14.0, 2.0, 18.0, 34.0] {
            jaw.case(RED, point(3.5, y, 0.0), [7.0, 5.0, 33.0], 1.5);
        }
        mount(wrist, jaw, Some(Joint::Jaw(s)), Transform::from_xyz(s * 0.012, -0.10, 0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::{rover::{Rover, RoverSpec}, world::{Surface, World as Island}};

    #[test]
    fn moving_pads_track_the_simulated_grip_and_sleeves_overlap() {
        let island = Island::bench(Surface::Asphalt, 0.0, 0.0);
        let rover = Rover::parked(RoverSpec::runabout(), &island, Vec2::splat(1000.0), 0.0);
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
                let travel = -Joint::Sleeve(i, 0.1).pose(&arm).translation.z;
                assert!(travel >= previous && travel - previous + 0.007 < 0.144);
                previous = travel;
            }
            assert!((previous + arm.spec.min_len - len).abs() < 1e-6);
        }
    }
}
