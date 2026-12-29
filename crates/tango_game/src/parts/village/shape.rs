// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The carpentry: walls, roofs, windows and trim as meshes, gathered up by
//! paint so that a whole house is a handful of them.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;
use tango_core::people::rooms::{self, Pane};
use tango_core::world::Obstacle;

/// Flat faces with their boards measured out in metres.
#[derive(Default)]
pub(super) struct Shape {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl Shape {
    /// A flat face, its corners anticlockwise seen from outside. The sheet
    /// runs `tile.x` metres along `u` and `tile.y` along `v` before it repeats.
    pub(super) fn face(&mut self, pts: &[Vec3], u: Vec3, v: Vec3, tile: Vec2) {
        let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalize_or_zero();
        let base = self.pos.len() as u32;
        for p in pts {
            self.pos.push(p.to_array());
            self.nor.push(n.to_array());
            self.uv.push([p.dot(u) / tile.x, p.dot(v) / tile.y]);
        }
        for k in 1..pts.len() as u32 - 1 {
            self.idx.extend([base, base + k, base + k + 1]);
        }
    }

    /// A flat face whose sheet has been measured already, for one that bends.
    pub(super) fn sheet(&mut self, pts: &[(Vec3, Vec2)]) {
        let n = (pts[1].0 - pts[0].0).cross(pts[2].0 - pts[0].0).normalize_or_zero();
        let base = self.pos.len() as u32;
        for (p, uv) in pts {
            self.pos.push(p.to_array());
            self.nor.push(n.to_array());
            self.uv.push(uv.to_array());
        }
        for k in 1..pts.len() as u32 - 1 {
            self.idx.extend([base, base + k, base + k + 1]);
        }
    }

    pub(super) fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Four walls from `y0` up to `y1`, with a gable `rise` high on each z end.
pub(super) fn shell(hx: f32, hz: f32, y0: f32, y1: f32, rise: f32, tile: Vec2) -> Mesh {
    let mut s = Shape::default();
    let p = Vec3::new;
    s.face(&[p(-hx, y0, hz), p(hx, y0, hz), p(hx, y1, hz), p(-hx, y1, hz)], Vec3::X, Vec3::NEG_Y, tile);
    s.face(&[p(hx, y0, -hz), p(-hx, y0, -hz), p(-hx, y1, -hz), p(hx, y1, -hz)], Vec3::NEG_X, Vec3::NEG_Y, tile);
    s.face(&[p(hx, y0, hz), p(hx, y0, -hz), p(hx, y1, -hz), p(hx, y1, hz)], Vec3::NEG_Z, Vec3::NEG_Y, tile);
    s.face(&[p(-hx, y0, -hz), p(-hx, y0, hz), p(-hx, y1, hz), p(-hx, y1, -hz)], Vec3::Z, Vec3::NEG_Y, tile);
    if rise > 0.0 {
        s.face(&[p(-hx, y1, hz), p(hx, y1, hz), p(0.0, y1 + rise, hz)], Vec3::X, Vec3::NEG_Y, tile);
        s.face(&[p(hx, y1, -hz), p(-hx, y1, -hz), p(0.0, y1 + rise, -hz)], Vec3::NEG_X, Vec3::NEG_Y, tile);
    }
    s.mesh()
}

/// Walls with the windows of a house cut out of them, on the sides asked
/// for. The house's floor is at `floor`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pierced(ob: &Obstacle, sides: &[Vec3], hx: f32, hz: f32, y0: f32, y1: f32, floor: f32, tile: Vec2) -> Mesh {
    let mut s = Shape::default();
    let panes = rooms::panes(ob);
    for &out in sides {
        // Along the wall, left to right seen from outside.
        let u = Vec3::Y.cross(out);
        let (wide, deep) = if out.x == 0.0 { (hx, hz) } else { (hz, hx) };
        let holes: Vec<Rect> = panes.iter().filter(|p| p.out == out).map(|p| Rect::from_center_size(Vec2::new(p.along * (u.x + u.z), floor + p.y), p.size)).collect();
        let cuts = |ends: [f32; 2], more: Vec<f32>| {
            let mut all: Vec<f32> = ends.into_iter().chain(more).collect();
            all.sort_by(f32::total_cmp);
            all
        };
        let xs = cuts([-wide, wide], holes.iter().flat_map(|r| [r.min.x, r.max.x]).collect());
        let ys = cuts([y0, y1], holes.iter().flat_map(|r| [r.min.y, r.max.y]).collect());
        for x in xs.windows(2) {
            for y in ys.windows(2) {
                let mid = Vec2::new(x[0] + x[1], y[0] + y[1]) * 0.5;
                if x[1] - x[0] < 1e-4 || y[1] - y[0] < 1e-4 || holes.iter().any(|r| r.contains(mid)) {
                    continue;
                }
                let at = |x: f32, y: f32| out * deep + u * x + Vec3::Y * y;
                s.face(&[at(x[0], y[0]), at(x[1], y[0]), at(x[1], y[1]), at(x[0], y[1])], u, Vec3::NEG_Y, tile);
            }
        }
    }
    s.mesh()
}

/// The frame, bars and sill of a window somebody lives behind. The glass
/// is let in separately, as it can be seen through.
pub(super) fn casement(bag: &mut Bag, trim: &Handle<StandardMaterial>, pane: &Pane, half: Vec3, floor: f32) {
    let c = pane.centre(half) + Vec3::Y * floor - pane.out * 0.05;
    let side = if pane.out.x == 0.0 { Vec3::X } else { Vec3::Z };
    let (w, t) = (pane.size.x, pane.size.y);
    let mut put = |long: f32, tall: f32, deep: f32, at: Vec3| bag.block(trim, side * long + Vec3::Y * tall + pane.out.abs() * deep, c + at);
    for s in [-1.0, 1.0] {
        put(0.1, t + 0.2, 0.2, side * s * (w * 0.5 + 0.05));
        put(w, 0.1, 0.2, Vec3::Y * s * (t * 0.5 + 0.05));
    }
    put(w + 0.34, 0.05, 0.2, pane.out * 0.1 - Vec3::Y * (t * 0.5 + 0.1));
    put(0.035, t, 0.05, Vec3::ZERO);
    put(w, 0.035, 0.05, Vec3::Y * t * 0.14);
}

/// Two slopes of sheet from a ridge at `ridge` down past the walls to `a`
/// either side, `b` to each end.
pub(super) fn roof(a: f32, b: f32, ridge: f32, slope: f32) -> Mesh {
    let mut s = Shape::default();
    let p = Vec3::new;
    let eave = ridge - slope * a;
    let tile = Vec2::new(1.28, 2.56);
    s.face(&[p(a, eave, b), p(a, eave, -b), p(0.0, ridge, -b), p(0.0, ridge, b)], Vec3::Z, Vec3::new(1.0, -slope, 0.0).normalize(), tile);
    s.face(&[p(-a, eave, -b), p(-a, eave, b), p(0.0, ridge, b), p(0.0, ridge, -b)], Vec3::Z, Vec3::new(-1.0, -slope, 0.0).normalize(), tile);
    s.mesh()
}

/// A small open boat, bow at -z.
pub(super) fn hull(h: Vec3) -> Mesh {
    let frames: [[f32; 4]; 7] = [
        [-h.z, 0.03, 0.34, 0.16],
        [-h.z * 0.72, h.x * 0.5, 0.5, 0.07],
        [-h.z * 0.38, h.x * 0.84, 0.56, 0.01],
        [0.0, h.x, 0.58, 0.0],
        [h.z * 0.36, h.x * 0.98, 0.57, 0.0],
        [h.z * 0.7, h.x * 0.88, 0.52, 0.02],
        [h.z * 0.97, h.x * 0.76, 0.46, 0.04],
    ];
    let ring = |f: [f32; 4]| {
        let [z, beam, depth, sheer] = f;
        let depth = depth * h.y / 0.42;
        [Vec3::new(-beam, sheer, z), Vec3::new(-beam * 0.74, sheer - depth * 0.62, z), Vec3::new(0.0, sheer - depth, z), Vec3::new(beam * 0.74, sheer - depth * 0.62, z), Vec3::new(beam, sheer, z)]
    };
    let mut s = Shape::default();
    for w in frames.windows(2) {
        let (a, b) = (ring(w[0]), ring(w[1]));
        for k in 0..4 {
            s.face(&[a[k], a[k + 1], b[k + 1], b[k]], Vec3::Z, Vec3::Y, Vec2::ONE);
        }
    }
    let last = ring(frames[6]);
    s.face(&[last[0], last[1], last[2], last[3], last[4]], Vec3::X, Vec3::Y, Vec2::ONE);
    s.mesh()
}

/// Parts gathered by paint, so a whole house is a handful of meshes.
#[derive(Default)]
pub(crate) struct Bag(Vec<(Handle<StandardMaterial>, Mesh)>);

impl Bag {
    pub(crate) fn add(&mut self, paint: &Handle<StandardMaterial>, mesh: Mesh, at: Transform) {
        let mesh = mesh.transformed_by(at);
        match self.0.iter_mut().find(|(h, _)| h == paint) {
            Some((_, all)) => all.merge(&mesh).expect("parts of one building share a layout"),
            None => self.0.push((paint.clone(), mesh)),
        }
    }

    pub(crate) fn block(&mut self, paint: &Handle<StandardMaterial>, size: Vec3, at: Vec3) {
        self.add(paint, Mesh::from(Cuboid::new(size.x, size.y, size.z)), Transform::from_translation(at));
    }

    pub(crate) fn turned(&mut self, paint: &Handle<StandardMaterial>, size: Vec3, at: Transform) {
        self.add(paint, Mesh::from(Cuboid::new(size.x, size.y, size.z)), at);
    }

    pub(crate) fn round(&mut self, paint: &Handle<StandardMaterial>, radius: f32, long: f32, at: Transform) {
        self.add(paint, Cylinder::new(radius, long).mesh().resolution(10).build(), at);
    }

    pub(crate) fn into_parts(self) -> Vec<(Handle<StandardMaterial>, Mesh)> {
        self.0
    }

    pub(crate) fn spawn(self, commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity) {
        for (paint, mesh) in self.0 {
            commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), Transform::IDENTITY, ChildOf(root)));
        }
    }
}

/// Which wall a window is let into.
#[derive(Clone, Copy)]
pub(super) enum Wall {
    Front(f32),
    Side(f32),
}

/// A window `w` by `t`: white frame and sill, glass, glazing bars, or
/// boards nailed across it.
#[allow(clippy::too_many_arguments)]
pub(super) fn window(bag: &mut Bag, trim: &Handle<StandardMaterial>, glass: &Handle<StandardMaterial>, boards: Option<&Handle<StandardMaterial>>, wall: Wall, along: f32, y: f32, w: f32, t: f32) {
    // Laid out as if in the front wall, then turned to its own.
    let turn = match wall {
        Wall::Front(z) => Transform::from_xyz(along, y, z),
        Wall::Side(x) => Transform::from_xyz(x, y, along).with_rotation(Quat::from_rotation_y(FRAC_PI_2 * x.signum())),
    };
    let mut put = |paint: &Handle<StandardMaterial>, size: Vec3, at: Vec3| bag.turned(paint, size, turn * Transform::from_translation(at));
    put(trim, Vec3::new(w + 0.2, t + 0.2, 0.06), Vec3::ZERO);
    put(trim, Vec3::new(w + 0.34, 0.05, 0.16), Vec3::new(0.0, -t * 0.5 - 0.1, 0.05));
    put(glass, Vec3::new(w, t, 0.08), Vec3::ZERO);
    match boards {
        Some(grey) => {
            for (k, dy) in [-0.3, 0.0, 0.3].into_iter().enumerate() {
                put(grey, Vec3::new(w + 0.3, t * 0.26, 0.03), Vec3::new(0.02 * k as f32 - 0.02, dy * t, 0.06));
            }
        }
        None => {
            put(trim, Vec3::new(0.04, t, 0.1), Vec3::ZERO);
            put(trim, Vec3::new(w, 0.04, 0.1), Vec3::new(0.0, t * 0.12, 0.0));
        }
    }
}

/// Bargeboards up both rakes of each gable and a fascia along each eave.
pub(super) fn edging(bag: &mut Bag, trim: &Handle<StandardMaterial>, a: f32, b: f32, ridge: f32, slope: f32) {
    let long = a * (1.0 + slope * slope).sqrt();
    for end in [-1.0, 1.0] {
        for side in [-1.0f32, 1.0] {
            let at = Transform::from_xyz(side * a * 0.5, ridge - slope * a * 0.5 - 0.06, end * b).with_rotation(Quat::from_rotation_z(-side * slope.atan()));
            bag.turned(trim, Vec3::new(long, 0.15, 0.05), at);
        }
    }
    for side in [-1.0, 1.0] {
        bag.block(trim, Vec3::new(0.05, 0.13, b * 2.0), Vec3::new(side * a, ridge - slope * a - 0.04, 0.0));
    }
}

