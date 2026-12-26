//! Smooth animal bodies lofted through a row of rings, painted per vertex.
//!
//! A body runs along +Z. Each ring is an ellipse that can be flattened
//! underneath, so a seal's belly lies on the sand and a wing has a flat
//! underside. Colour is chosen per vertex by a closure, which is how a coat
//! gets a pale belly, a dark back and spots without any texture.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

#[derive(Clone, Copy)]
pub(super) struct Ring {
    /// Centre of the ring.
    pub at: Vec3,
    /// Half width (x) and half height (y).
    pub half: Vec2,
    /// How much of the lower half is pressed away, 0 (round) to 1 (flat).
    pub flat: f32,
}

/// A ring on the spine at `z`, resting with its underside at `floor`.
pub(super) fn ring(z: f32, floor: f32, w: f32, h: f32, flat: f32) -> Ring {
    Ring {
        at: Vec3::new(0., floor + h * (1. - flat), z),
        half: Vec2::new(w, h),
        flat,
    }
}

/// Where a vertex sits on its body, for whoever paints or weighs it.
#[derive(Clone, Copy)]
pub(super) struct Spot {
    pub at: Vec3,
    /// 0 at the first ring, 1 at the last.
    pub along: f32,
    /// -1 under the belly, 1 on the back.
    pub up: f32,
    /// -1 on the left flank, 1 on the right.
    pub side: f32,
}

#[derive(Default)]
pub(super) struct Lofted {
    pub positions: Vec<Vec3>,
    pub colors: Vec<[f32; 4]>,
    pub spots: Vec<Spot>,
    pub indices: Vec<u32>,
}

fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// An sRGB triple as a linear vertex colour.
pub(super) fn tone([r, g, b]: [f32; 3]) -> [f32; 4] {
    [linear(r), linear(g), linear(b), 1.]
}

pub(super) fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0., 1.);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

pub(super) fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Repeatable noise in 0..1 from a point, for spots and mottling.
pub(super) fn speckle(p: Vec3, seed: f32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let f = f * f * (Vec3::splat(3.) - 2. * f);
    let hash = |c: Vec3| {
        ((c.x * 127.1 + c.y * 311.7 + c.z * 74.7 + seed * 53.3).sin() * 43758.547).fract().abs()
    };
    let mut sum = 0.;
    for (dx, wx) in [(0., 1. - f.x), (1., f.x)] {
        for (dy, wy) in [(0., 1. - f.y), (1., f.y)] {
            for (dz, wz) in [(0., 1. - f.z), (1., f.z)] {
                sum += hash(cell + Vec3::new(dx, dy, dz)) * wx * wy * wz;
            }
        }
    }
    sum
}

impl Lofted {
    /// Skin `rings` with `segments` vertices round each, closed at both ends.
    pub fn new(rings: &[Ring], segments: usize, paint: impl Fn(Spot) -> [f32; 3]) -> Self {
        let mut out = Self::default();
        let last = (rings.len() - 1) as f32;
        let push = |out: &mut Self, spot: Spot| {
            out.positions.push(spot.at);
            out.colors.push(tone(paint(spot)));
            out.spots.push(spot);
        };
        for (i, ring) in rings.iter().enumerate() {
            for j in 0..segments {
                let angle = j as f32 / segments as f32 * std::f32::consts::TAU;
                let (sin, cos) = angle.sin_cos();
                let press = if sin < 0. { 1. - ring.flat } else { 1. };
                let at = ring.at + Vec3::new(ring.half.x * cos, ring.half.y * sin * press, 0.);
                push(
                    &mut out,
                    Spot {
                        at,
                        along: i as f32 / last,
                        up: sin,
                        side: cos,
                    },
                );
            }
        }
        let n = segments as u32;
        for i in 0..rings.len() as u32 - 1 {
            for j in 0..n {
                let (a, b) = (i * n + j, i * n + (j + 1) % n);
                let (c, d) = (a + n, b + n);
                out.indices.extend([a, b, c, b, d, c]);
            }
        }
        // Close both ends on the ring's own centre.
        for (ring, along, flip) in [(0, 0., false), (rings.len() - 1, 1., true)] {
            let centre = out.positions.len() as u32;
            push(
                &mut out,
                Spot {
                    at: rings[ring].at,
                    along,
                    up: 0.,
                    side: 0.,
                },
            );
            let base = ring as u32 * n;
            for j in 0..n {
                let (a, b) = (base + j, base + (j + 1) % n);
                out.indices.extend(if flip { [centre, a, b] } else { [centre, b, a] });
            }
        }
        out
    }

    fn normals(&self) -> Vec<Vec3> {
        let mut normals = vec![Vec3::ZERO; self.positions.len()];
        for tri in self.indices.chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| i as usize);
            let face = (self.positions[b] - self.positions[a])
                .cross(self.positions[c] - self.positions[a]);
            for i in [a, b, c] {
                normals[i] += face;
            }
        }
        normals.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect()
    }

    pub fn mesh(&self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals())
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors.clone())
            .with_inserted_indices(Indices::U32(self.indices.clone()))
    }

    /// The same mesh hung on joints: each vertex names up to four and how
    /// much it follows each.
    pub fn skinned(&self, weigh: impl Fn(Spot) -> [(u16, f32); 4]) -> Mesh {
        let (mut joints, mut weights) = (Vec::new(), Vec::new());
        for spot in &self.spots {
            let w = weigh(*spot);
            let total: f32 = w.iter().map(|(_, w)| w).sum();
            joints.push(w.map(|(j, _)| j));
            weights.push(w.map(|(_, w)| w / total));
        }
        self.mesh()
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_JOINT_INDEX,
                VertexAttributeValues::Uint16x4(joints),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lofted_body_is_closed_and_faces_outward() {
        let rings = [
            ring(-0.5, 0., 0.05, 0.05, 0.3),
            ring(0., 0., 0.3, 0.25, 0.3),
            ring(0.5, 0., 0.05, 0.05, 0.3),
        ];
        let body = Lofted::new(&rings, 12, |_| [1.; 3]);
        // Every edge is shared by exactly two triangles.
        let mut edges = std::collections::HashMap::new();
        for tri in body.indices.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        assert!(edges.values().all(|&n| n == 2));
        // Normals point away from the spine.
        let centre = Vec3::new(0., 0.17, 0.);
        let normals = body.normals();
        let outward = body
            .positions
            .iter()
            .zip(&normals)
            .filter(|(p, n)| (**p - centre).dot(**n) > 0.)
            .count();
        assert!(outward * 10 >= body.positions.len() * 9, "{outward} of {}", body.positions.len());
        // Nothing sinks below the floor it rests on.
        assert!(body.positions.iter().all(|p| p.y > -1e-4));
    }
}
