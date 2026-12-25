//! Local +Y points out of the mouth, +Z up through the dorsal fin.
//! The tail hinges independently at the last body ring.
use super::*;
use bevy::{asset::RenderAssetUsages, mesh::{Indices, PrimitiveTopology}};

#[derive(Resource)]
pub(crate) struct Catches(Vec<(Kind, Handle<Mesh>, Handle<Mesh>)>);

impl Catches {
    pub(super) fn new(meshes: &mut Assets<Mesh>) -> Self {
        use Kind::*;
        Self([Char, Cod, Flounder, Greenling, Rockfish, Sculpin].into_iter().map(|kind| {
            let (body, tail) = model(kind);
            (kind, meshes.add(body), meshes.add(tail))
        }).collect())
    }

    pub(super) fn mesh(&self, kind: Kind, tail: bool) -> &Handle<Mesh> {
        let (_, body, fin) = self.0.iter().find(|m| m.0 == kind).unwrap();
        if tail { fin } else { body }
    }
}

#[derive(Default)]
struct Surface {
    points: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Surface {
    fn vertex(&mut self, p: Vec3, color: u32) {
        self.points.push(p);
        self.colors.push(raw(color).to_linear().to_f32_array());
    }

    fn fin(&mut self, root: Vec3, tip: Vec3, end: Vec3, color: u32, edge: u32) {
        let i = self.points.len() as u32;
        self.vertex(root, color);
        self.vertex(tip, edge);
        self.vertex(end, color);
        self.indices.extend([i, i + 1, i + 2]);
    }

    fn finish(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
            .with_computed_smooth_normals()
    }
}

const RING: u32 = 16;
pub(super) const HINGE: f32 = 0.81;

fn model(kind: Kind) -> (Mesh, Mesh) {
    // Half-width, half-depth, back, lateral band, belly and fin tips.
    let (w, d, back, band, belly, edge) = match kind {
        Kind::Char => (0.075, 0.112, 0x15444b, 0x91bdbc, 0xff995e, 0xff653d),
        Kind::Cod => (0.105, 0.147, 0x54462c, 0xc4b678, 0xfff1c9, 0x655338),
        Kind::Flounder => (0.226, 0.056, 0x69563f, 0xc59458, 0xffefd4, 0x332f27),
        Kind::Greenling => (0.086, 0.125, 0x234540, 0x84a770, 0xffda96, 0xe08e36),
        Kind::Rockfish => (0.102, 0.178, 0x202734, 0x627480, 0xc6ced4, 0x232635),
        Kind::Sculpin => (0.153, 0.139, 0x552c23, 0xcb7040, 0xffce88, 0x943321),
    };
    let mut body = Surface::default();
    let flat = kind == Kind::Flounder;
    for (ring, (along, radius)) in [(0., 0.11), (0.10, 0.65), (0.22, 0.97), (0.34, 1.), (0.46, 0.97),
        (0.56, 0.84), (0.66, 0.58), (0.75, 0.33), (HINGE, 0.22)].into_iter().enumerate() {
        for j in 0..RING {
            let (x, z) = (j as f32 * std:: f32::consts::TAU / RING as f32).sin_cos();
            let color = if z < -0.3 {
                belly
            } else if z > 0.65 || (z > 0.2 && ring % 2 == 0 && kind != Kind::Char) {
                back
            } else {
                band
            };
            let girth = if kind == Kind::Sculpin && ring > 2 { radius * 0.68 } else { radius };
            body.vertex(Vec3::new(x * w * girth, -along, z * d * radius), color);
            if ring > 0 {
                let a = (ring as u32 - 1) * RING + j;
                let b = (ring as u32 - 1) * RING + (j + 1) % RING;
                body.indices.extend([a, a + RING, b, b, a + RING, b + RING]);
            }
        }
    }
    for sign in [-1., 1.] {
        let side = Vec3::X * sign;
        let eye = if flat { side * w * 0.34 + Vec3::Z * d * 0.91 } else { side * w * 0.83 + Vec3::Z * d * 0.32 };
        let across = if flat { side } else { Vec3::Z };
        let normal = if flat { Vec3::Z } else { side };
        for (radius, offset, color) in [(0.038, 0., 0xffcd62), (0.024, 0.003, 0x101a1e)] {
            let center = eye - Vec3::Y * 0.15 + normal * offset;
            let rim = |i: f32| center + radius * (Vec3::Y * i.cos() + across * i.sin());
            for i in 0..10 {
                let angle = std:: f32::consts::TAU / 10.;
                body.fin(center, rim(i as f32 * angle), rim((i + 1) as f32 * angle), color, color);
            }
        }
        body.fin(side * w * 0.92 - Vec3::Y * 0.24, side * (w + 0.101) - Vec3::Y * 0.48 - Vec3::Z * 0.06,
            side * w * 0.84 - Vec3::Y * 0.39, band, edge);
    }
    if !flat {
        let count = match kind { Kind::Cod => 3, Kind::Rockfish | Kind::Sculpin => 6, _ => 1 };
        for i in 0..count {
            let y = -0.26 - i as f32 * 0.42 / count as f32;
            body.fin(
                Vec3::new(0., y, d * 0.54),
                Vec3::new(0., y - 0.11, d * (1.7 + y * 0.7)),
                Vec3::new(0., y - 0.42 / count as f32, d * 0.36),
                back, edge,
            );
        }
    }
    let mut tail = Surface::default();
    let axis = if flat { Vec3::X } else { Vec3::Z };
    for sign in [-1., 1.] {
        tail.fin(Vec3::Y * 0.035, axis * sign * 0.139 - Vec3::Y * 0.19,
            -Vec3::Y * if kind == Kind::Char {0.105} else {0.161}, band, edge);
    }
    (body.finish(), tail.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn six_catches_have_colored_bodies_and_hinged_tails() {
        let mut meshes = Assets::<Mesh>::default();
        let catches = Catches::new(&mut meshes);
        assert_eq!(meshes.len(), 12);
        for (kind, _, _) in &catches.0 {
            for tail in [false, true] {
                let mesh = meshes.get(catches.mesh(*kind, tail)).unwrap();
                assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_COLOR));
                let Some(VertexAttributeValues::Float32x3(normals)) =
                    mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
                assert!(normals.iter().all(|&n| Vec3::from(n).is_normalized()));
            }
        }
    }
}
