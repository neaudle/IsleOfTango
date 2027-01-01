// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Triangles in plain colours, for anything on the rover: read from Blender,
//! or put together here in millimetres where the shape depends on the spec.
//! The workshop picks parts by the same triangles (`bench`).

use crate::models::Model;
use crate::scene::srgb;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::TAU;

/// Three of each to a triangle, in metres.
#[derive(Clone, Default)]
pub(super) struct Casting {
    pub(super) points: Vec<[f32; 3]>,
    pub(super) normals: Vec<[f32; 3]>,
    pub(super) colors: Vec<[f32; 4]>,
}

impl Casting {
    /// One flat facet.
    fn facet(&mut self, corners: [Vec3; 3], color: [f32; 4]) {
        let [a, b, c] = corners;
        self.points.extend(corners.map(|p| p.to_array()));
        self.normals.extend([(b - a).cross(c - a).normalize_or_zero().to_array(); 3]);
        self.colors.extend([color; 3]);
    }

    // Extrude a convex profile with flat facets. Local Z is the shaft axis.
    pub(super) fn prism(&mut self, rgb: u32, center: [f32; 3], rotation: Quat, depth: f32, profile: &[[f32; 2]]) {
        let color = srgb(rgb).to_linear().to_f32_array();
        let vertex = |i: usize, side: f32| {
            let [x, y] = profile[i];
            (Vec3::from(center) + rotation * Vec3::new(x, y, depth * side * 0.5)) * 0.001
        };
        for i in 0..profile.len() {
            let j = (i + 1) % profile.len();
            self.facet([vertex(i, -1.0), vertex(j, -1.0), vertex(j, 1.0)], color);
            self.facet([vertex(i, -1.0), vertex(j, 1.0), vertex(i, 1.0)], color);
            if i > 0 && j != 0 {
                self.facet([vertex(0, 1.0), vertex(i, 1.0), vertex(j, 1.0)], color);
                self.facet([vertex(0, -1.0), vertex(j, -1.0), vertex(i, -1.0)], color);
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

    /// Something turned on a lathe: how far out and how high, from the bottom
    /// up, round Y.
    pub(super) fn round(rgb: u32, profile: &[(f32, f32)]) -> Casting {
        let mut c = Casting::default();
        let color = srgb(rgb).to_linear().to_f32_array();
        const ROUND: usize = 20;
        let at = |(r, y): (f32, f32), k: usize| {
            let (s, c) = (TAU * k as f32 / ROUND as f32).sin_cos();
            Vec3::new(r * c, y, r * s) * 0.001
        };
        for (low, high) in profile.iter().zip(&profile[1..]) {
            for k in 0..ROUND {
                // On the axis there is nothing to one of the two halves.
                if low.0 > 0.0 {
                    c.facet([at(*low, k), at(*high, k), at(*low, k + 1)], color);
                }
                if high.0 > 0.0 {
                    c.facet([at(*high, k), at(*high, k + 1), at(*low, k + 1)], color);
                }
            }
        }
        c
    }

    /// Everything in a Blender export, each face in the plain colour of its material.
    pub(super) fn read(model: Model) -> Casting {
        let whole = |pieces: Vec<(String, Mat4, Casting)>| {
            let mut c = Casting::default();
            for (_, at, piece) in pieces {
                c.join(piece.moved(at));
            }
            c
        };
        whole(Self::open(model))
    }

    /// The objects in an export, each about its own origin. Where they stand in
    /// the Blender scene is only to look at: the game puts them where they go.
    pub(super) fn pieces(model: Model) -> HashMap<String, Casting> {
        Self::open(model).into_iter().map(|(name, _, piece)| (name, piece)).collect()
    }

    fn open(model: Model) -> Vec<(String, Mat4, Casting)> {
        if let Some((_, bytes)) = model.preview() {
            if let Some(pieces) = Self::parse(&bytes) {
                return pieces;
            }
            warn!("Invalid {} preview, using shipped mesh", model.name);
        }
        Self::parse(model.bytes).expect(model.name)
    }

    fn parse(bytes: &[u8]) -> Option<Vec<(String, Mat4, Casting)>> {
        let file = gltf::Gltf::from_slice(bytes).ok()?;
        let data = file.blob.as_deref()?;
        let mut pieces = Vec::new();
        for node in file.nodes() {
            let Some(mesh) = node.mesh() else { continue };
            let mut c = Casting::default();
            for p in mesh.primitives().filter(|p| p.mode() == gltf::mesh::Mode::Triangles) {
                let reader = p.reader(|b| (b.index() == 0).then_some(data));
                let points: Vec<Vec3> = reader.read_positions()?.map(Vec3::from).collect();
                let normals: Option<Vec<[f32; 3]>> = reader.read_normals().map(Iterator::collect);
                let color = p.material().pbr_metallic_roughness().base_color_factor();
                let order: Vec<usize> = reader.read_indices()?.into_u32().map(|i| i as usize).collect();
                for &[i, j, k] in order.as_chunks().0 {
                    c.facet([*points.get(i)?, *points.get(j)?, *points.get(k)?], color);
                    if let Some(normals) = &normals {
                        let last = c.normals.len() - 3;
                        c.normals[last..].copy_from_slice(&[*normals.get(i)?, *normals.get(j)?, *normals.get(k)?]);
                    }
                }
            }
            if !c.points.is_empty() {
                pieces.push((node.name().unwrap_or_default().to_owned(), Mat4::from_cols_array_2d(&node.transform().matrix()), c));
            }
        }
        (!pieces.is_empty()).then_some(pieces)
    }

    /// Turned, moved and stretched, in metres.
    pub(super) fn moved(mut self, at: Mat4) -> Casting {
        let lean = Mat3::from_mat4(at).inverse().transpose();
        for p in &mut self.points {
            *p = at.transform_point3(Vec3::from(*p)).to_array();
        }
        for n in &mut self.normals {
            *n = (lean * Vec3::from(*n)).normalize_or_zero().to_array();
        }
        self
    }

    pub(super) fn join(&mut self, other: Casting) {
        self.points.extend(other.points);
        self.normals.extend(other.normals);
        self.colors.extend(other.colors);
    }

    /// Fix another casting to this one, turned and moved, in millimetres.
    pub(super) fn set(&mut self, other: Casting, turn: Quat, at: Vec3) {
        self.join(other.moved(Mat4::from_rotation_translation(turn, at * 0.001)));
    }

    pub(super) fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }
}
