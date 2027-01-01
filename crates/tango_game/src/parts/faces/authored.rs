// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A single mesh in local units, with material slots for the sitter's colours.
//! Read once before fitting, mirroring and weighting the part like any other Skin.
use super::sculpt::{Rgb, Skin};
use bevy::prelude::*;
use std::sync::OnceLock;

pub(crate) struct Part {
    shape: Skin,
    slots: Vec<(String, usize)>,
}

impl Part {
    fn read(bytes: &[u8]) -> Option<Self> {
        let file = gltf::Gltf::from_slice(bytes).ok()?;
        let data = file.blob.as_deref()?;
        let mut meshes = file.meshes();
        let mesh = meshes.next()?;
        if meshes.next().is_some() { return None; }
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
            shape.add(Skin { points, normals, faces, colours: Vec::new() });
            slots.push((p.material().name()?.to_owned(), shape.points.len()));
        }
        (!slots.is_empty()).then_some(Self { shape, slots })
    }

    pub(crate) fn tint(&self, colour: impl Fn(&str, Vec3) -> Rgb) -> Skin {
        let mut skin = self.shape.copy();
        for (name, end) in &self.slots {
            skin.colours.extend(skin.points[skin.colours.len()..*end].iter().map(|p| colour(name, *p)));
        }
        skin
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

pub(super) fn canine(fur: Rgb, pale: Rgb, pink: Rgb) -> Skin {
    static EAR: OnceLock<Part> = OnceLock::new();
    let ear = EAR.get_or_init(|| load(crate::models::model!("canine-ear.glb")));
    ear.tint(|slot, _| match slot {
        "Tip" => fur * 0.35,
        "Down" => pale,
        "Bowl" => pink,
        _ => fur,
    })
}

#[test]
fn exported_ear_has_a_fixed_root_and_a_mobile_tip() {
    let part = Part::read(crate::models::model!("canine-ear.glb").bytes).unwrap();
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
