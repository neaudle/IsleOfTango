// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The spring legs (`tango_core/src/rover/legs.rs`), from four Blender models. Squashed, the
//! rod comes up out of the cap with its red end showing: that is the gauge.

use super::coat;
use super::crane::Casting;
use crate::models::{Model, model};
use crate::rest::Settle;
use bevy::prelude::*;
use tango_core::cargo::ItemKind;
use tango_core::rover::parts::Slot;
use tango_core::rover::{RoverSpec, legs::Leg};

/// Where the spring starts under its collar and how long it is at rest, m.
const COLLAR: f32 = -0.085;
const COIL: f32 = 0.233;
/// How far up the foot is drawn when it is tight, m.
const SQUASH: f32 = 0.1;

#[derive(Component, Clone, Copy)]
enum Piece {
    Barrel,
    Coil,
    Slide,
    Foot,
}

const PIECES: [Piece; 4] = [Piece::Barrel, Piece::Coil, Piece::Slide, Piece::Foot];

/// One of those, on the leg that is bolted on there.
#[derive(Component)]
pub(super) struct Part(Slot, Piece);

impl Piece {
    fn model(self) -> Model {
        match self {
            Self::Barrel => model!("spring-leg.glb"),
            Self::Coil => model!("spring-leg-coil.glb"),
            Self::Slide => model!("spring-leg-slide.glb"),
            Self::Foot => model!("spring-leg-foot.glb"),
        }
    }

    /// Along the leg, with its foot this much further out than it lies.
    fn pose(self, out: f32) -> Transform {
        match self {
            Self::Barrel => Transform::IDENTITY,
            Self::Coil => Transform::from_xyz(0.0, 0.0, COLLAR).with_scale(Vec3::new(1.0, 1.0, (COIL + out) / COIL)),
            Self::Slide => Transform::from_xyz(0.0, 0.0, out.max(0.0) * 0.5),
            Self::Foot => Transform::from_xyz(0.0, 0.0, out),
        }
    }
}

/// How far out a foot is drawn. The last of the squash comes hardest.
fn out(leg: Leg) -> f32 {
    leg.out - SQUASH * (1.0 - (1.0 - leg.tight).powi(2))
}

/// One as it lies, foot to +Z.
pub(super) fn lying() -> Casting {
    let mut c = Casting::default();
    for piece in PIECES {
        let at = piece.pose(0.0);
        let mut part = Casting::read(piece.model());
        part.points.iter_mut().for_each(|p| *p = at.transform_point(Vec3::from(*p)).to_array());
        c.set(part, Quat::IDENTITY, Vec3::ZERO);
    }
    c
}

fn hung(spec: &RoverSpec, slot: Slot, piece: Piece, out: f32) -> Transform {
    let (at, turn) = spec.place(slot, ItemKind::SpringLeg);
    Transform::from_translation(at).with_rotation(turn) * piece.pose(out)
}

pub(super) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, coats: &mut Assets<coat::Coated>, root: Entity, spec: &RoverSpec) {
    let slots: Vec<Slot> = spec.bolts().filter(|(_, kind)| *kind == ItemKind::SpringLeg).map(|(slot, _)| slot).collect();
    if slots.is_empty() {
        return;
    }
    for piece in PIECES {
        let mesh = meshes.add(Casting::read(piece.model()).mesh());
        for &slot in &slots {
            commands.spawn((Part(slot, piece), Mesh3d(mesh.clone()), coat::finish(coats, 0.5, 0.15), hung(spec, slot, piece, 0.0), ChildOf(root)));
        }
    }
}

pub(super) fn sync(play: Res<crate::Play>, mut parts: Query<(&Part, &mut Transform)>) {
    for (Part(slot, piece), mut at) in &mut parts {
        let pose = match &play.workshop {
            Some(bench) => hung(&bench.view(&play.game).spec, *slot, *piece, 0.0),
            None => hung(&play.game.rover.spec, *slot, *piece, out(play.game.rover.leg(*slot))),
        };
        at.settle(pose);
    }
}

#[test]
fn the_pieces_stay_inside_one_another_all_the_way_out() {
    use tango_core::rover::legs::STROKE;
    let ends = |piece: Piece, out: f32| {
        let at = piece.pose(out);
        let z = Casting::read(piece.model()).points.into_iter().map(|p| at.transform_point(Vec3::from(p)).z);
        z.fold((f32::MAX, f32::MIN), |(a, b), z| (a.min(z), b.max(z)))
    };
    for out in [-SQUASH, 0.0, STROKE] {
        let [barrel, coil, slide, foot] = PIECES.map(|piece| ends(piece, out));
        assert!(barrel.1 > slide.0 && slide.1 > foot.0, "{out}: the rod comes apart");
        assert!((foot.1 - 0.2 - out).abs() < 0.002, "{out}: the sole is at {}", foot.1);
        assert!(coil.0 > COLLAR - 0.002 && (foot.1 - coil.1 - 0.05).abs() < 0.006, "{out}: the spring ends at {}", coil.1);
    }
}
