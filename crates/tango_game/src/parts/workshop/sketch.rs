// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A plain picture of the workshop with no graphics card: the same triangles through the same
//! lens, with the same glass over them. Make the folder `target/sketch` and
//! `cargo test -p tango_game workshop::` leaves one there for each step that asks for it.

use super::{To, glass, show};
use crate::Play;
use crate::rover_view::fittings;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

struct Canvas {
    wide: usize,
    tall: usize,
    dots: Vec<[f32; 3]>,
    depth: Vec<f32>,
}

impl Canvas {
    /// In the camera's frame.
    fn triangle(&mut self, tan: Vec2, near: f32, tri: [Vec3; 3], colour: [f32; 3], through: bool) {
        if tri.iter().any(|p| -p.z < near) { return; }
        let normal = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
        if normal.dot(tri[0]) > 0. { return; }
        let shade = if through { 1. } else { 0.35 + 0.65 * normal.dot(Vec3::new(-0.4, 0.75, 0.5).normalize()).max(0.) };
        let size = Vec2::new(self.wide as f32, self.tall as f32);
        let [a, b, c] = tri.map(|p| ((p.truncate() / -p.z / tan * Vec2::new(1., -1.) + 1.) * 0.5 * size).extend(1. / -p.z));
        let (u, v) = ((b - a).truncate(), (c - a).truncate());
        let det = u.perp_dot(v);
        if det.abs() < 1e-6 { return; }
        let lo = a.min(b).min(c).max(Vec3::ZERO).as_uvec3();
        let hi = a.max(b).max(c).min(size.extend(0.) - Vec3::new(1., 1., 0.));
        for y in lo.y as usize..=hi.y.max(0.) as usize {
            for x in lo.x as usize..=hi.x.max(0.) as usize {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                let (i, j) = (q.perp_dot(v) / det, u.perp_dot(q) / det);
                if i < 0. || j < 0. || i + j > 1. { continue; }
                let z = if through { 1e6 } else { a.z + i * (b.z - a.z) + j * (c.z - a.z) };
                let k = y * self.wide + x;
                if z > self.depth[k] {
                    self.depth[k] = z;
                    self.dots[k] = colour.map(|c| c * shade);
                }
            }
        }
    }

    fn mesh(&mut self, tan: Vec2, near: f32, mesh: &Mesh, at: Transform, tint: Option<[f32; 3]>, through: bool) {
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let colours = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) { Some(VertexAttributeValues::Float32x4(c)) => Some(c), _ => None };
        for (n, tri) in points.chunks_exact(3).enumerate() {
            let colour = tint.or(colours.map(|c| [c[n * 3][0], c[n * 3][1], c[n * 3][2]])).unwrap_or([0.5; 3]);
            self.triangle(tan, near, [tri[0], tri[1], tri[2]].map(|p| at.transform_point(p.into())), colour, through);
        }
    }
}

/// Draw it as it is now.
pub fn sketch(play: &Play, name: &str) {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/sketch");
    if !folder.is_dir() { return; }
    let w = play.workshop.as_ref().unwrap();
    let lens = w.lens();
    let (wide, tall) = (lens.glass.x as usize, lens.glass.y as usize);
    let mut to = Canvas { wide, tall, dots: vec![[0.10, 0.13, 0.13]; wide * tall], depth: vec![0.; wide * tall] };
    let (_, fov, near) = lens.camera();
    let tan = (fov * 0.5).tan() * Vec2::new(lens.glass.x / lens.glass.y, 1.);
    let eye = lens.local(Transform::IDENTITY);
    to.mesh(tan, near, &w.view.whole(), eye, None, false);
    let (grips, warn) = w.lit(&play.game);
    if let Some(glow) = w.view.outline(&grips) {
        // The same surface a hair nearer.
        let near_by = Transform { translation: eye.translation * 0.998, ..eye };
        to.mesh(tan, near, &glow, near_by, Some(if warn { [0.9, 0.3, 0.2] } else { [0.9, 0.55, 0.15] }), false);
    }
    let (middle, size) = lens.board();
    let soup = |mesh: Mesh| mesh.with_duplicated_vertices();
    to.mesh(tan, 0.01, &soup(Cuboid::new(size.x, size.y, 0.012).into()), Transform::from_translation(middle), Some([0.02, 0.035, 0.035]), false);
    to.mesh(tan, 0.01, &soup(Cuboid::new(size.x, size.y * 0.045, 0.036).into()), Transform::from_translation(middle + Vec3::new(0., size.y * 0.5, 0.006)), Some([0.4, 0.2, 0.07]), false);
    for (_, show::Of(kind, faint), at) in show::wanted(w) {
        to.mesh(tan, near, &fittings::lying(kind, kind.build().0).unwrap(), at, faint.then_some([0.045, 0.06, 0.06]), false);
    }
    if let Some(hand) = &w.hand {
        let bulb = soup(Sphere::new(0.016).mesh().ico(2).unwrap());
        for (spot, at) in &hand.targets {
            let here = hand.to == Some(*spot);
            let size = if matches!(spot, To::Rack(_)) { 0.5 } else { 1. } * if here { 1.5 } else { 1. };
            to.mesh(tan, near, &bulb, lens.local(*at).with_scale(Vec3::splat(size)), Some(if here { [1., 0.55, 0.1] } else { [0.13, 0.65, 0.7] }), true);
        }
    }
    let sheet = glass::sheet(play);
    let dot = lens.dot() as usize;
    let picture = image::RgbaImage::from_fn(wide as u32, tall as u32, |x, y| {
        let under = to.dots[y as usize * wide + x as usize].map(|c| c.clamp(0., 1.).powf(1. / 2.2) * 255.);
        let over = sheet.dots[y as usize / dot * sheet.wide + x as usize / dot];
        let a = over[3] as f32 / 255.;
        let mix = |k: usize| (under[k] * (1. - a) + over[k] as f32 * a) as u8;
        image::Rgba([mix(0), mix(1), mix(2), 255])
    });
    picture.save(folder.join(format!("{name}.png"))).unwrap();
}
