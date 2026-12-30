// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Rubber flexes at the road while the hub and tread roll through the patch.

use crate::rest::Settle;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::sync::Arc;

const STEPS: usize = 14;
const LUGS: usize = 14;
/// Pressure in the tyres, kPa.
const PRESSURE: f32 = 90.0;

// A millimetre per step. Leave rubber between the ground and the rim
// even at full bump. At rest each corner carries roughly 64 N.
fn squash(load: f32) -> usize {
    ((load * 5.0 / PRESSURE).round() as usize).min(STEPS)
}

/// How far this tyre is squashed at the road, in metres.
pub fn sag(rover: &tango_core::rover::Rover, index: usize) -> f32 {
    squash(rover.wheels[index].load) as f32 * 0.001
}

#[derive(Component)]
struct Wheel {
    index: usize,
    radius: f32,
    shapes: Arc<[Handle<Mesh>]>,
}

#[derive(Component)]
enum Rolling {
    Carrier,
    Hub,
    Lug(f32),
}

pub struct Tyres {
    radius: f32,
    shapes: Arc<[Handle<Mesh>]>,
    lug: Handle<Mesh>,
}

impl Tyres {
    /// `half` is half the width of the tyre. Knobbly ones have blocks to
    /// bite with where the others have bars.
    pub fn new(meshes: &mut Assets<Mesh>, radius: f32, half: f32, knobbly: bool) -> Self {
        Self {
            radius,
            shapes: (0..=STEPS).map(|i| meshes.add(casing(radius, half, i as f32 * 0.001))).collect(),
            lug: meshes.add(if knobbly { knobs(half) } else { Cuboid::new(half * 1.8, 0.012, 0.027).into() }),
        }
    }

    /// Returns the carrier, which steers and rides the suspension, and the
    /// rotating hub inside it for the metalwork that rolls.
    pub fn install(&self, commands: &mut Commands, root: Entity, index: usize, paint: &Handle<StandardMaterial>) -> (Entity, Entity) {
        let wheel = commands.spawn((
            Wheel { index, radius: self.radius, shapes: self.shapes.clone() },
            Mesh3d(self.shapes[0].clone()), MeshMaterial3d(paint.clone()), ChildOf(root),
        )).id();
        for i in 0..LUGS {
            commands.spawn((
                Rolling::Lug(std::f32::consts::TAU * i as f32 / LUGS as f32),
                Mesh3d(self.lug.clone()), MeshMaterial3d(paint.clone()), ChildOf(wheel),
            ));
        }
        let mut mount = |part: Rolling| commands.spawn((part, Transform::IDENTITY, Visibility::Inherited, ChildOf(wheel))).id();
        (mount(Rolling::Carrier), mount(Rolling::Hub))
    }
}

/// A row of blocks across the tread, the outer pair hooked over the shoulder.
fn knobs(half: f32) -> Mesh {
    let block = |x: f32, z: f32| Mesh::from(Cuboid::new(half * 0.42, 0.024, 0.026)).transformed_by(Transform::from_xyz(half * x, 0.001, z));
    let mut all = block(-0.8, 0.0);
    for (x, z) in [(-0.27, 0.014), (0.27, 0.0), (0.8, 0.014)] {
        all.merge(&block(x, z)).expect("they are all alike");
    }
    all
}

// Revolve a rounded shoulder and a recessed bead around the axle. Spread
// the lower sidewall out as the crown flattens, keeping the bead on the rim.
pub fn casing(r: f32, half: f32, sag: f32) -> Mesh {
    let profile = [
        (-0.032, 0.47), (-0.036, 0.54), (-0.036, 0.59), (-0.041, 0.74),
        (-0.040, 0.86), (-0.033, 0.94), (0.033, 0.94), (0.040, 0.86),
        (0.041, 0.74), (0.036, 0.59), (0.036, 0.54), (0.032, 0.47),
    ];
    let mut points = Vec::new();
    let mut indices = Vec::new();
    const N: u32 = 40;
    let stride = profile.len() as u32;
    for i in 0..N {
        let (z, y) = (std::f32::consts::TAU * i as f32 / N as f32).sin_cos();
        let contact = ((-y - 0.65) / 0.35).clamp(0.0, 1.0);
        for (j, (x, radius)) in profile.into_iter().enumerate() {
            let flex = contact * sag * ((radius - 0.59_f32) / 0.15).clamp(0.0, 1.0);
            let width = x * half / 0.041 * (1.0 + flex * 22.0);
            let height = (y * radius * r).max(-radius * r + flex);
            points.push([width, height, z * radius * r]);
            if j > 0 {
                let a = i * stride + j as u32 - 1;
                let b = (a + stride) % (N * stride);
                indices.extend([a, b, a+1, b, b+1, a+1]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_indices(Indices::U32(indices))
        .with_computed_smooth_normals()
}

pub fn tread(angle: f32, r: f32, sag: f32) -> Transform {
    let (z, y) = angle.sin_cos();
    let height = y * (r - 0.006);
    let floor = -r + sag + 0.006;
    let flat = ((floor - height + 0.003) / 0.006).clamp(0.0, 1.0);
    let tilt = (z * (1.0 - flat)).atan2(y);
    Transform::from_xyz(0.0, height.max(floor), z * (r - 0.006))
        .with_rotation(Quat::from_rotation_x(tilt))
        .with_scale(Vec3::new(1.0 + flat * sag * 18.0, 1.0, 1.0))
}

fn sync(
    play: Res<crate::Play>,
    mut wheels: Query<(&Wheel, &Children, &mut Transform, &mut Mesh3d)>,
    mut rolling: Query<(&Rolling, &mut Transform), Without<Wheel>>,
) {
    let rover = &play.game.rover;
    for (wheel, children, mut at, mut mesh) in &mut wheels {
        let spec = &rover.spec;
        let Some(w) = rover.wheels.get(wheel.index) else { continue };
        // Mesh and lugs share the original wheel's local coordinates.
        // Convert the contact deflection back to those units before scaling.
        let radial = spec.wheel_radius / wheel.radius;
        let step = ((sag(rover, wheel.index) * 1000.0 / radial).round() as usize).min(STEPS);
        let sag = step as f32 * 0.001;
        if mesh.0 != wheel.shapes[step] {
            mesh.0 = wheel.shapes[step].clone();
        }
        // Compression measures from the contact point at nominal radius.
        let hub = crate::chassis_view::hub(rover, wheel.index);
        // Knocked out of true it leans, and wobbles as it goes round.
        let lean = w.bent * (1.0 + 0.7 * w.angle.cos());
        at.settle(Transform::from_translation(hub).with_rotation(Quat::from_rotation_y(-w.steer - 0.5 * w.bent * w.angle.sin()) * Quat::from_rotation_z(lean)).with_scale(Vec3::new(1.0, radial, radial)));
        let mut parts = rolling.iter_many_mut(children);
        while let Some((part, mut t)) = parts.fetch_next() {
            t.settle(match part {
                // Keep the steering arm aligned with its tie rod as the rim changes.
                Rolling::Carrier => Transform::from_scale(Vec3::new(1.0, radial.recip(), radial.recip())),
                Rolling::Hub => Transform::from_rotation(Quat::from_rotation_x(-w.angle)),
                Rolling::Lug(a) => tread(a - w.angle, wheel.radius, sag),
            });
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, sync.in_set(crate::Stage::Show));
}
