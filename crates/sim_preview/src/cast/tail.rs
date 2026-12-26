//! A flexible brush, bob or rudder. The rest curve and skin share a
//! parameter so changing the silhouette also moves the bind skeleton.
use super::*;
use bevy::mesh::{
    Indices, PrimitiveTopology, VertexAttributeValues,
    skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
};
use std::f32::consts::TAU;

const BONES: usize = 5;
const RINGS: usize = 20;
const SIDES: usize = 16;

#[derive(Clone, Copy)]
struct Shape {
    // Cubic controls from the pelvis in (back, up) metres.
    curve: [[f32; 2]; 3],
    radius: [f32; 4],
    tip: usize,
}

fn shape(key: &str) -> Option<Shape> {
    Some(match key {
        "wolf" => Shape {
            curve: [[0.32, -0.05], [0.43, -0.86], [1.02, -0.68]],
            radius: [0.085, 0.19, 0.25, 0.],
            tip: 15,
        },
        "fox" => Shape {
            curve: [[0.32, -0.36], [0.91, -0.36], [1.12, 0.21]],
            radius: [0.064, 0.17, 0.39, 0.],
            tip: 14,
        },
        "lynx" => Shape {
            curve: [[0.11, 0.02], [0.30, -0.06], [0.32, -0.06]],
            radius: [0.062, 0.09, 0.15, 0.],
            tip: 13,
        },
        "wolf-b" => Shape {
            curve: [[0.2, 0.05], [0.42, 0.22], [0.5, 0.56]],
            radius: [0.07, 0.075, 0.05, 0.],
            tip: 16,
        },
        "wolf-c" => Shape {
            curve: [[0.3, 0.1], [0.62, 0.62], [0.22, 0.8]],
            radius: [0.08, 0.17, 0.2, 0.],
            tip: 15,
        },
        "fox-b" => Shape {
            curve: [[0.35, -0.2], [1.0, -0.5], [1.25, 0.0]],
            radius: [0.06, 0.16, 0.34, 0.],
            tip: 14,
        },
        "fox-c" => Shape {
            curve: [[0.34, -0.14], [0.98, 0.08], [0.82, 0.72]],
            radius: [0.077, 0.19, 0.32, 0.],
            tip: 12,
        },
        "lynx-b" => Shape {
            curve: [[0.3, -0.1], [0.6, -0.7], [0.95, -0.2]],
            radius: [0.045, 0.05, 0.045, 0.],
            tip: 17,
        },
        "lynx-c" => Shape {
            curve: [[0.3, 0.1], [0.8, 0.3], [0.9, 0.9]],
            radius: [0.08, 0.2, 0.26, 0.],
            tip: 14,
        },
        "otter" => Shape {
            curve: [[0.21, -0.12], [0.43, -0.64], [0.99, -0.56]],
            radius: [0.116, 0.11, 0.058, 0.],
            tip: RINGS,
        },
        _ => return None,
    })
}

impl Shape {
    fn section(self, t: f32) -> (Vec3, Vec3, f32) {
        let [a, b, c] = self.curve.map(|[back, up]| Vec3::new(0., up, -back));
        let [r, s, u, v] = self.radius;
        // A plume or a rudder leaves the body as thick as a limb: part of
        // the figure's outline, not something tied on behind. A whip, a bob
        // and a cat's thin tail stay as slight as they are.
        let r = if self.tip == RINGS { r.max(0.136) } else if s >= 0.15 { r.max(0.112) } else { r };
        let h = 1. - t;
        let center = 3. * h * h * t * a + 3. * h * t * t * b + t * t * t * c;
        let tangent = h * h * a + 2. * h * t * (b - a) + t * t * (c - b);
        let up = Vec3::X.cross(tangent).normalize();
        (center, up, h * h * h * r + 3. * h * h * t * s + 3. * h * t * t * u + t * t * t * v)
    }

    fn joints(self) -> [Vec3; BONES] {
        std::array::from_fn(|i| self.section(i as f32 / BONES as f32).0)
    }

    fn skin(self) -> Vec<Mesh> {
        let mut positions = Vec::new();
        let mut weights = Vec::new();
        let mut joints = Vec::new();
        let mut faces = vec![];
        let mut end = vec![];
        let mut tones = Vec::new();
        // A rudder is broader than it is deep; a brush is round.
        let (wide, deep) = if self.tip == RINGS { (1.22, 0.84) } else { (1., 1.) };
        for i in 0..=RINGS {
            let t = i as f32 / RINGS as f32;
            let (center, up, radius) = self.section(t);
            // Blend across each bend, holding the root firmly in the coat.
            let bone = (t * BONES as f32 - 0.5).clamp(0., (BONES - 1) as f32);
            let j = bone as u16;
            let w = bone.fract();
            for k in 0..SIDES {
                let (sin, cos) = (TAU * k as f32 / SIDES as f32).sin_cos();
                // A rudder is not a tube: a rounded ridge along the top, the
                // widest part low on the sides and a broad, nearly flat
                // underside.
                let (across, rise) = if self.tip == RINGS {
                    if sin > 0. { (cos * (1. - 0.3 * sin * sin), sin) } else { (cos, 0.42 * sin) }
                } else {
                    (cos, sin)
                };
                positions.push((center + radius * (wide * across * Vec3::X + deep * rise * up)).to_array());
                joints.push([j, (j + 1).min(BONES as u16 - 1), 0, 0]);
                weights.push([1. - w, w, 0., 0.]);
                // Painted like the body it grows from: darker along the
                // top where the weather falls, and in the coat's shadow at
                // the root.
                let root = 1. - 0.3 * (1. - (t / 0.12).min(1.));
                tones.push(root * (1. - 0.14 * sin.max(0.) - 0.05 * (1. - t)));
                if i < RINGS {
                    let a = (i * SIDES + k) as u16;
                    let b = (i * SIDES + (k + 1) % SIDES) as u16;
                    let n = SIDES as u16;
                    // The dyed tip begins in points, as fur does, and not
                    // at a ruled line round the brush.
                    // Half of each panel of the ring where the colour turns
                    // is one and half the other: a row of teeth.
                    let first = if i > self.tip { &mut end } else { &mut faces };
                    first.extend([a, a + n, b]);
                    if i + 1 < RINGS {
                        let second = if i >= self.tip { &mut end } else { &mut faces };
                        second.extend([b, a + n, b + n]);
                    }
                }
            }
        }
        // Calculate the normals before separating the differently dyed tip.
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(joints))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights)
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_COLOR,
                tones.into_iter().map(|t| [t, t, t, 1.]).collect::<Vec<_>>(),
            )
            .with_inserted_indices(Indices::U16(faces.iter().chain(&end).copied().collect()));
        mesh.compute_area_weighted_normals();
        if self.tip == RINGS {
            return vec![mesh];
        }
        let tip = mesh.clone().with_inserted_indices(Indices::U16(end));
        mesh.insert_indices(Indices::U16(faces));
        vec![mesh, tip]
    }
}

#[derive(Resource, Default)]
struct Skins(std::collections::HashMap<&'static str, Skin>);

#[derive(Clone)]
struct Skin {
    meshes: Vec<Handle<Mesh>>,
    bind: Handle<SkinnedMeshInverseBindposes>,
}

impl Skin {
    fn build(world: &mut World, shape: Shape) -> Self {
        let mut assets = world.resource_mut::<Assets<Mesh>>();
        let meshes = shape.skin().into_iter().map(|mesh| assets.add(mesh)).collect();
        let inverse = shape.joints().map(|p| Mat4::from_translation(-p));
        let bind = world.resource_mut::<Assets<SkinnedMeshInverseBindposes>>()
            .add(SkinnedMeshInverseBindposes::from(inverse.to_vec()));
        Self { meshes, bind }
    }
}

#[derive(Component)]
pub(crate) struct Tail(pub [Entity; BONES]);

pub(super) fn spawn(
    commands: &mut Commands,
    root: Entity,
    id: usize,
    key: &'static str,
    pivot: Vec3,
    paints: Vec<Handle<StandardMaterial>>,
) {
    let shape = shape(key).unwrap();
    // Share geometry across residents. Only the joint transforms and
    // the material handles belong to an individual.
    commands.queue(move |world: &mut World| {
        world.init_resource::<Skins>();
        let skin = world.resource_scope(|world, mut skins: Mut<Skins>| {
            skins.0.entry(key).or_insert_with(|| Skin::build(world, shape)).clone()
        });
        // Start inside the coat so the attachment stays covered on turns.
        let pivot = pivot + Vec3::Z * 0.04;
        let hip = world.spawn((
            ChildOf(root),
            Sway { id, home: pivot, amp: [0.; 2] },
            Transform::from_translation(pivot),
            Visibility::Inherited,
        )).id();
        let mut parent = hip;
        let mut previous = Vec3::ZERO;
        let bones = shape.joints().map(|center| {
            parent = world.spawn((
                ChildOf(parent),
                Transform::from_translation(center - previous),
            )).id();
            previous = center;
            parent
        });
        world.entity_mut(hip).insert(Tail(bones));
        for (mesh, paint) in skin.meshes.into_iter().zip(paints) {
            world.spawn((
                ChildOf(hip),
                Mesh3d(mesh),
                MeshMaterial3d(paint),
                SkinnedMesh {
                    inverse_bindposes: skin.bind.clone(),
                    joints: bones.to_vec(),
                },
            ));
        }
    });
}

pub(super) fn flexible(key: &str) -> bool {
    shape(key).is_some()
}

/// The wave reaches the end of the brush after the hips have turned.
/// In a seat the weight comes off the floor. In bed it folds across the side.
pub(crate) fn bend(
    now: f32,
    phase: f32,
    stride: Option<crate::gait::Frame>,
    seat: f32,
    sleeping: bool,
) -> [Quat; BONES] {
    let side = if phase.cos() < 0. { -1. } else { 1. };
    let (cycle, swing, lift) = match stride {
        Some(step) if step.running => (TAU * step.phase, 0.125, 0.32),
        Some(step) => (TAU * step.phase, 0.09, 0.12),
        None => (now * 1.52 + phase, 0.052, 0.),
    };
    std::array::from_fn(|i| {
        let t = i as f32;
        if sleeping {
            return Quat::from_rotation_y(side * [1.49, 0.38, 0.35, 0.23, 0.10][i]);
        }
        let yaw = swing * (cycle - t * 0.58).sin()
            + side * seat * [0.56, 0.26, 0.18, 0.12, 0.06][i];
        let pitch = 0.019 * (cycle * 2. - t * 0.62).sin()
            + (lift + seat * 0.62) * [0.68, 0.29, 0.15, -0.06, -0.06][i];
        Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tails_stay_above_the_floor_through_a_stride_and_a_sit() {
        for design in DESIGNS.iter().filter(|d| flexible(d.key)) {
            let shape = shape(design.key).unwrap();
            let piece = design.parts.iter().find(|p| p.role == Role::Tail).unwrap();
            let skins = shape.skin();
            assert_eq!(skins.len(), piece.paint.len());
            // Both colours use the same vertex buffer with different indices.
            let mesh = &skins[0];
            let Some(VertexAttributeValues::Float32x3(points)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            let Some(VertexAttributeValues::Uint16x4(bones)) =
                mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX) else { panic!() };
            let Some(VertexAttributeValues::Float32x4(weights)) =
                mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT) else { panic!() };
            for frame in 0..32 {
                let phase = frame as f32 / 32.;
                let walk = crate::gait::Frame { phase, hip: piece.pivot[1], running: false, lean: 0., gain: 1., deep: 0. };
                for (stride, seat) in [
                    (None, 0.),
                    (Some(walk), 0.),
                    (Some(crate::gait::Frame { running: true, ..walk }), 0.),
                    (None, phase),
                    (None, 1.),
                ] {
                    let rotations = bend(phase * TAU / 1.52, 0., stride, seat, false);
                    let hip = piece.pivot[1] * (1. - seat) + crate::furniture::CHAIR_CUSHION * seat;
                    let mut transform = Mat4::from_translation(Vec3::Y * hip);
                    let centers = shape.joints();
                    let matrices: [Mat4; BONES] = std::array::from_fn(|i| {
                        transform *= Mat4::from_translation(centers[i])
                            * Mat4::from_quat(rotations[i])
                            * Mat4::from_translation(-centers[i]);
                        transform
                    });
                    for (i, point) in points.iter().enumerate() {
                        let mut p = Vec3::ZERO;
                        for j in 0..2 {
                            p += matrices[bones[i][j] as usize].transform_point3((*point).into())
                                * weights[i][j];
                        }
                        assert!(p.y > 0., "{} {phase} {seat} {p:?}", design.key);
                    }
                }
            }
        }
    }
}
