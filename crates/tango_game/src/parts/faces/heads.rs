// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bare heads, one file for each kind and one for its children. Each has
//! five meshes: `Skull`, `Jaw` (its origin is what it turns about), `Fang`
//! for whoever shows one, and the `Eye` and `Mouth` the ink is drawn on. What
//! is painted on them says where the markings go; whoever wears the head
//! brings the colours.

use super::authored::Part;
use super::sculpt::{Rgb, hex};
use bevy::prelude::*;
use std::sync::OnceLock;
use tango_core::people::{Build, Kind, Marking};

pub struct Head {
    pub skull: Part,
    pub jaw: Part,
    pub fang: Part,
    /// The one on the +x side.
    pub eye: Part,
    pub mouth: Part,
    pub hinge: Vec3,
}

impl Head {
    fn read(bytes: &[u8]) -> Option<Head> {
        let mut parts = Part::read_all(bytes)?;
        let mut take = |name: &str| {
            let n = parts.iter().position(|(own, ..)| own == name)?;
            let (_, at, part) = parts.swap_remove(n);
            Some((at, part))
        };
        let (hinge, jaw) = take("Jaw")?;
        let head = Head { skull: take("Skull")?.1, jaw, fang: take("Fang")?.1, eye: take("Eye")?.1, mouth: take("Mouth")?.1, hinge };
        (head.eye.is_mapped() && head.mouth.is_mapped()).then_some(head)
    }

    /// The middle of the upper lip, at the very front.
    pub fn lip(&self) -> Vec3 {
        self.mouth.mapped().min_by(|a, b| a.1.length_squared().total_cmp(&b.1.length_squared())).map_or(Vec3::NEG_Z, |(p, _)| p)
    }
}

pub fn of(kind: Kind, young: bool) -> &'static Head {
    use crate::models::model;
    static HEADS: [OnceLock<Head>; 10] = [const { OnceLock::new() }; 10];
    let (n, grown, child) = match kind {
        Kind::Dragon => (0, model!("head-dragon.glb"), model!("head-dragon-young.glb")),
        Kind::Canine => (1, model!("head-canine.glb"), model!("head-canine-young.glb")),
        Kind::Bear => (2, model!("head-bear.glb"), model!("head-bear-young.glb")),
        Kind::Hare => (3, model!("head-hare.glb"), model!("head-hare-young.glb")),
        Kind::Fish => (4, model!("head-fish.glb"), model!("head-fish-young.glb")),
    };
    HEADS[n * 2 + young as usize].get_or_init(|| {
        let model = if young { child } else { grown };
        if let Some((_, bytes)) = model.preview() {
            if let Some(head) = Head::read(&bytes) {
                return head;
            }
            warn!("Invalid {} preview, using shipped head", model.name);
        }
        Head::read(model.bytes).expect(model.name)
    })
}

/// The colour of a point in `slot`, painted red, green and blue in each of
/// three layers: pale, mask and blaze; stripes, spots and blush; gills.
pub fn coat(b: &Build, slot: &str, [coat, pattern, skin]: [Vec3; 3]) -> Rgb {
    let (fur, pale, mark) = (hex(b.fur), hex(b.pale), hex(b.face.mark));
    match slot {
        "Mouth" => hex(0x4a1822),
        "Tooth" => hex(0xf3ecd8),
        "Tongue" => hex(0xd8707c),
        "Nose" if b.kind == Kind::Hare => hex(0x9a5f5c),
        "Nose" => hex(0x1e1917),
        "Nostril" if b.kind == Kind::Canine => hex(0x090608),
        "Nostril" => fur * 0.12,
        "Horn" => pale * Vec3::new(0.78, 0.7, 0.58) * (0.5 + 0.5 * coat.x),
        _ => {
            let marked = match b.face.marking {
                Marking::Plain => 0.0,
                Marking::Mask => coat.y,
                Marking::Blaze => coat.z,
                Marking::Stripes => pattern.x,
                Marking::Spots => pattern.y,
            };
            let colour = fur.lerp(mark, marked).lerp(pale, coat.x);
            colour.lerp(colour * Vec3::new(1.15, 0.72, 0.68), pattern.z).lerp(mark * 0.8, skin.x)
        }
    }
}

#[test]
fn every_head_shuts_its_mouth_and_has_eyes_that_lie_on_it() {
    for kind in [Kind::Dragon, Kind::Canine, Kind::Bear, Kind::Hare, Kind::Fish] {
        for young in [false, true] {
            let head = of(kind, young);
            let skull: Vec<Vec3> = head.skull.points().collect();
            let off = |p: Vec3| skull.iter().map(|q| q.distance(p)).fold(f32::MAX, f32::min);
            let (eye, _) = head.eye.mapped().min_by(|a, b| a.1.length().total_cmp(&b.1.length())).unwrap();
            assert!(eye.x > 0.3 && off(eye) < 0.12, "{kind:?} {young}: eye at {eye}");
            // No button noses, and the jaw stays under the muzzle.
            let front = skull.iter().map(|p| p.z).fold(f32::MAX, f32::min);
            assert!(eye.z - front > if young { 0.3 } else { 0.4 }, "{kind:?} {young}: {front}");
            assert!(head.jaw.points().all(|p| (p + head.hinge).z > front), "{kind:?} {young}");
            assert!((head.lip().x).abs() < 0.05 && head.lip().z < eye.z, "{kind:?} {young}");
        }
    }
}
