// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Meshes in local units, with material slots for the sitter's colours.
//! Read once before fitting, mirroring and weighting the part like any other Skin.
use super::sculpt::{Rgb, Skin};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::sync::OnceLock;

pub(crate) struct Part {
    shape: Skin,
    slots: Vec<(String, usize)>,
    /// What is painted on each point, as red, green and blue in up to three layers.
    paint: Vec<[Vec3; 3]>,
    uvs: Vec<Vec2>,
}

impl Part {
    fn read(bytes: &[u8]) -> Option<Self> {
        let mut all = Part::read_all(bytes)?;
        let (.., part) = all.pop()?;
        all.is_empty().then_some(part)
    }

    /// Every mesh in a file, with its name and where its origin is.
    pub(super) fn read_all(bytes: &[u8]) -> Option<Vec<(String, Vec3, Self)>> {
        let file = gltf::Gltf::from_slice(bytes).ok()?;
        let data = file.blob.as_deref()?;
        let named = file.nodes().filter_map(|node| Some((node.name()?.to_owned(), Vec3::from(node.transform().decomposed().0), node.mesh()?)));
        named.map(|(name, at, mesh)| Some((name, at, Part::mesh(&mesh, data)?))).collect()
    }

    fn mesh(mesh: &gltf::Mesh, data: &[u8]) -> Option<Self> {
        let (mut paint, mut uvs) = (Vec::new(), Vec::new());
        let mut shape = Skin::default();
        let mut slots = Vec::new();
        for p in mesh.primitives() {
            if p.mode() != gltf::mesh::Mode::Triangles { return None; }
            let reader = p.reader(|b| (b.index() == 0).then_some(data));
            let points: Vec<_> = reader.read_positions()?.map(Vec3::from).collect();
            let normals: Vec<_> = reader.read_normals()?.map(Vec3::from).collect();
            let faces: Vec<_> = reader.read_indices()?.into_u32().collect();
            if points.len() != normals.len() || faces.is_empty() || faces.iter().any(|&i| i as usize >= points.len()) {
                return None;
            }
            let mut layers = vec![[Vec3::ZERO; 3]; points.len()];
            for n in 0..3 {
                if let Some(colours) = reader.read_colors(n) {
                    layers.iter_mut().zip(colours.into_rgb_f32()).for_each(|(l, c)| l[n as usize] = Vec3::from(c));
                }
            }
            paint.extend(layers);
            uvs.extend(reader.read_tex_coords(0).into_iter().flat_map(|t| t.into_f32()).map(Vec2::from));
            shape.add(Skin { points, normals, faces, colours: Vec::new() });
            slots.push((p.material().name()?.to_owned(), shape.points.len()));
        }
        (!slots.is_empty()).then_some(Self { shape, slots, paint, uvs })
    }

    pub(crate) fn tint(&self, colour: impl Fn(&str, Vec3) -> Rgb) -> Skin {
        let mut skin = self.shape.copy();
        for (name, end) in &self.slots {
            skin.colours.extend(skin.points[skin.colours.len()..*end].iter().map(|p| colour(name, *p)));
        }
        skin
    }

    pub(super) fn layers(&self) -> &[[Vec3; 3]] { &self.paint }

    /// Coloured by slot and by what is painted there.
    pub(crate) fn painted(&self, colour: impl Fn(&str, [Vec3; 3]) -> Rgb) -> Skin {
        let mut skin = self.shape.copy();
        for (name, end) in &self.slots {
            skin.colours.extend(self.paint[skin.colours.len()..*end].iter().map(|l| colour(name, *l)));
        }
        skin
    }

    pub(super) fn is_mapped(&self) -> bool {
        self.uvs.len() == self.shape.points.len()
    }

    pub(super) fn mapped(&self) -> impl Iterator<Item = (Vec3, Vec2)> {
        self.shape.points.iter().copied().zip(self.uvs.iter().copied())
    }

    #[cfg(test)]
    pub(super) fn points(&self) -> impl Iterator<Item = Vec3> {
        self.shape.points.iter().copied()
    }

    /// A surface for ink, on this side of the face or the other.
    pub(super) fn sheet(&self, other: bool, scale: f32) -> Mesh {
        let skin = self.shape.copy();
        let skin = if other { skin.mirrored() } else { skin };
        Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, skin.points.iter().map(|p| (*p * scale).to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, skin.normals.iter().map(|n| n.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs.iter().map(|uv| uv.to_array()).collect::<Vec<_>>())
            .with_inserted_indices(Indices::U32(skin.faces))
    }
}

pub(crate) fn load(model: crate::models::Model) -> Part {
    if let Some((_, bytes)) = model.preview() {
        if let Some(part) = Part::read(&bytes) {
            return part;
        }
        warn!("Invalid {} preview, using shipped mesh", model.name);
    }
    Part::read(model.bytes).expect(model.name)
}

#[derive(Clone, Copy)]
pub(super) enum Ear {
    Canine,
    Dragon,
    Bear,
    Hare,
}

impl Ear {
    fn model(self) -> crate::models::Model {
        use crate::models::model;
        match self {
            Self::Canine => model!("canine-ear.glb"),
            Self::Dragon => model!("dragon-ear.glb"),
            Self::Bear => model!("bear-ear.glb"),
            Self::Hare => model!("hare-ear.glb"),
        }
    }

    pub(super) fn skin(self, fur: Rgb, pale: Rgb, pink: Rgb, tip: Rgb) -> Skin {
        static EARS: [OnceLock<Part>; 4] = [const { OnceLock::new() }; 4];
        let ear = EARS[self as usize].get_or_init(|| load(self.model()));
        ear.tint(|slot, _| match slot {
            "Tip" => tip,
            "Down" => pale,
            "Bowl" => pink,
            "Hollow" => pink * Vec3::new(0.56, 0.38, 0.42),
            "Rim" => fur.lerp(pale, 0.56),
            _ => fur,
        })
    }
}

#[test]
fn exported_ears_have_a_fixed_root_and_a_mobile_tip() {
    for ear in [Ear::Canine, Ear::Dragon, Ear::Bear, Ear::Hare] {
        let model = ear.model();
        let part = Part::read(model.bytes).expect(model.name);
        let skin = part.tint(|name, _| match name {
            "Tip" => Vec3::X,
            "Down" => Vec3::Y,
            "Bowl" => Vec3::Z,
            _ => Vec3::ZERO,
        });
        let (_, weights) = super::ears::bending(&skin);
        assert_eq!(weights.len(), skin.colours.len());
        for colour in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::ZERO] {
            assert!(skin.colours.contains(&colour));
        }
        assert!(weights.iter().zip(&skin.colours).any(|(&w, &c)| w == 0.0 && c == Vec3::ZERO));
        assert!(weights.iter().zip(&skin.colours).any(|(&w, &c)| w == 1.0 && c == Vec3::X));
        assert!(weights.iter().any(|&w| w > 0.0 && w < 1.0));
    }
}

/// The two tail shapes carry through to the fins on the cheeks.
pub(crate) fn paddle_tail(b: &tango_core::people::Build) -> bool {
    b.tail < 0.7
}

pub(super) fn fin(b: &tango_core::people::Build, crest: bool) -> Skin {
    use super::sculpt::hex;
    use crate::models::model;
    static PADDLE: OnceLock<Part> = OnceLock::new();
    static SWIFT: OnceLock<Part> = OnceLock::new();
    static CREST: OnceLock<Part> = OnceLock::new();
    let part = if crest {
        CREST.get_or_init(|| load(model!("fish-crest.glb")))
    } else if paddle_tail(b) {
        PADDLE.get_or_init(|| load(model!("paddle-fin.glb")))
    } else {
        SWIFT.get_or_init(|| load(model!("swift-fin.glb")))
    };
    let (base, pale, dark, mark) = (hex(b.fur), hex(b.pale), hex(b.paws), hex(b.face.mark));
    part.tint(|slot, _| match slot {
        "Web" => base.lerp(pale, 0.22),
        "Ray" => base.lerp(dark, 0.67),
        "Edge" => dark * 0.72,
        "Flash" => mark.lerp(pale, 0.24),
        "Pearl" => pale.lerp(Vec3::ONE, 0.56),
        _ => base,
    })
}
