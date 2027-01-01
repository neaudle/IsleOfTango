// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One editable mesh per cut. Paint follows the vertices through Blender
//! exports, including when a lock is subdivided or the indices are reordered.
use super::{Follows, authored, hat, sculpt::{Rgb, Skin, ease}};
use bevy::prelude::*;
use std::sync::OnceLock;
use tango_core::{noise::rand01, people::{Build, Hair, Kind}};

fn cut(style: Hair) -> &'static authored::Part {
    use crate::models::model;
    static CUTS: [OnceLock<authored::Part>; 5] = [const { OnceLock::new() }; 5];
    let (index, model) = match style {
        Hair::Bare => (0, model!("hair-bare.glb")),
        Hair::Sweep => (1, model!("hair-sweep.glb")),
        Hair::Long => (2, model!("hair-long.glb")),
        Hair::Shag => (3, model!("hair-shag.glb")),
        Hair::Crest => (4, model!("hair-crest.glb")),
    };
    CUTS[index].get_or_init(|| authored::load(model))
}

pub(super) fn fit(b: &Build, young: bool, deep: Rgb, hair: Rgb, bright: Rgb) -> (Skin, Vec<Follows>) {
    let part = cut(b.face.hair);
    let own = ((b.fur ^ b.face.iris ^ b.hair) & 0xffff) as i32;
    let flip = rand01(own, 0, 90) < 0.5;
    let length = if young { 0.78 } else { 0.87 + 0.26 * rand01(own, 0, 89) };
    let mut skin = part.painted(|_, [dye, ..]| {
        let body = (deep * 0.72).lerp(hair, dye.x).lerp(bright, 0.28 * dye.z);
        body.lerp((bright * 1.24 + 0.035).min(Vec3::ONE), dye.y)
    });
    if flip {
        skin = skin.mirrored();
    }
    let hat = hat(b);
    let round_ears = b.kind == Kind::Bear && hat.is_none();
    let mut weights = Vec::with_capacity(skin.points.len());
    for ((p, normal), [dye, swing, _]) in skin.points.iter_mut().zip(&mut skin.normals).zip(part.layers()) {
        // Tuck the temples under a bear’s short ears.
        if round_ears {
            let tuck = ease(0.4, 0.95, p.x.abs()) * ease(0.25, 0.85, p.y);
            p.x *= 1.0 - 0.19 * tuck;
            p.y -= 0.16 * tuck;
        }
        // Shorten the ends without moving the parting or covering the eyes.
        if p.y < 0.0 {
            p.y *= length;
            normal.y /= length;
            *normal = normal.normalize_or(Vec3::Y);
        }
        let out = hat.map_or(1.0, |(_, _, edge, fall)| 1.0 - ease(-0.55, -0.1, p.y - (edge - fall * p.z)));
        let free = swing.y * out * ease(0.1, 1.0, dye.z);
        let tip = free * ease(0.45, 1.0, dye.z);
        let root = free - tip;
        if swing.x > 0.5 {
            weights.push(([0, 1, 4, 0], [1.0 - free, root, tip, 0.0]));
        } else {
            let right = if flip { 1.0 - swing.z } else { swing.z };
            let (near, far) = if right > 0.5 { (3, 2) } else { (2, 3) };
            let share = right.max(1.0 - right);
            weights.push(([0, near, near + 3, far], [1.0 - free, root * share, tip, root * (1.0 - share)]));
        }
    }
    (skin, weights)
}

#[test]
fn every_cut_keeps_its_roots_and_painted_motion() {
    let game = crate::test_island::new_game();
    for style in [Hair::Bare, Hair::Sweep, Hair::Long, Hair::Shag, Hair::Crest] {
        let mut b = game.people[0].build;
        b.face.hair = style;
        b.extra = tango_core::people::Extra::None;
        let (skin, weights) = fit(&b, false, Vec3::ZERO, Vec3::X, Vec3::ONE);
        assert_eq!(skin.points.len(), weights.len());
        assert!(weights.iter().any(|(_, w)| w[0] == 1.0));
        assert!(weights.iter().all(|(j, w)| j.iter().all(|i| *i < 7) && (w.iter().sum::<f32>() - 1.0).abs() < 1e-5));
        if style != Hair::Bare {
            assert!(weights.iter().any(|(_, w)| w[2] > 0.3), "{style:?}");
        }
    }
}
