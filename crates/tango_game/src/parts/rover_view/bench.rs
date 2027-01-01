// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover up on the workshop's lift, in its own frame: the triangles that are
//! drawn, kept by what a hand would get hold of. `parts/workshop` picks from them,
//! lights them up and asks where a mount is.

use super::{body, body::Piece, casting::Casting, crane, fittings, ItemKind, Slot};
use bevy::prelude::*;
use tango_core::{arm::Arm, rover::{RoverSpec, build::Build}};

/// What a hand can take hold of.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Grip {
    Part(Slot),
    /// A spare lying on the rack, by its number among the game's things.
    Load(usize),
    Chompy,
}

struct Solid {
    /// Nothing for the frame, which stays but is in the way all the same.
    grip: Option<Grip>,
    shape: Casting,
    lo: Vec3,
    hi: Vec3,
}

pub(crate) struct View {
    pub parts: Vec<(Slot, ItemKind)>,
    pub spec: RoverSpec,
    pub arm: Arm,
    solids: Vec<Solid>,
}

impl View {
    /// `load` is what lies on the rack, as it lies there.
    pub fn new(build: &Build, hat: Option<ItemKind>, mut arm: Arm, load: impl Iterator<Item = (usize, ItemKind, Transform)>) -> Self {
        let mut parts = build.parts.clone();
        parts.extend(hat.map(|hat| (Slot::Hat, hat)));
        let spec = build.spec();
        let at = |slot| parts.iter().find(|(s, _)| *s == slot).map(|(_, k)| *k);
        let mut solids = Vec::new();
        let mut add = |grip, shape: Casting, pose: Transform| {
            let shape = shape.moved(pose.to_matrix());
            let (lo, hi) = shape.points.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))));
            solids.push(Solid { grip, shape, lo, hi });
        };
        add(None, body::bare(&spec), Transform::IDENTITY);
        add(None, fittings::stays(&spec), Transform::IDENTITY);
        // Folded away over the nose, clear of the work.
        (arm.swing, arm.wrist, arm.gaze, arm.bow) = (0., 0., 0., [0.; 2]);
        (arm.len, arm.elev) = (arm.spec.min_len, 0.65);
        arm.spec.base.x = build.socket.x();
        crane::assemble(Transform::from_translation(arm.spec.base), &arm.spec, |parent, shape, joint| {
            let pose = parent * joint.as_ref().map_or(Transform::IDENTITY, |j| j.pose(&arm));
            add(Some(Grip::Chompy), shape, pose);
            if matches!(joint, Some(crane::Joint::Jaw(side)) if side > 0.) && let Some(hat) = hat {
                add(Some(Grip::Chompy), fittings::worn(hat), pose);
            }
            pose
        });
        for (shape, piece) in body::fitted_gear(&spec, at) {
            let slot = match piece {
                Piece::Wheel(i) => Some(Slot::Wheel(i as u8)),
                Piece::Twin(i) => Some(Slot::Twin(i as u8)),
                _ => None,
            };
            // A bare hub is part of the frame.
            add(slot.filter(|s| at(*s).is_some()).map(Grip::Part), shape, piece.service(&spec));
        }
        for &(slot, kind) in &build.parts {
            let (place, turn) = spec.place(slot, kind);
            let pose = Transform::from_translation(place).with_rotation(turn);
            let grip = Some(Grip::Part(slot));
            match slot {
                Slot::Wheel(_) | Slot::Twin(_) | Slot::Hat => {}
                Slot::Bed | Slot::Frame => add(grip, fittings::deck(kind, Some(&spec)), pose),
                Slot::Motor => {
                    add(grip, fittings::serviced(kind, &spec), Transform::IDENTITY);
                    if kind == ItemKind::Clockwork {
                        add(grip, fittings::key(), Piece::Key.service(&spec));
                    }
                }
                _ => add(grip, fittings::attachment(kind).expect("bolt-on part"), pose),
            }
        }
        for (i, kind, pose) in load {
            if let Some(shape) = fittings::loose(kind, kind.build().0) {
                add(Some(Grip::Load(i)), shape, pose);
            }
        }
        Self { parts, spec, arm, solids }
    }

    /// What is foremost along this line, if it comes away.
    pub fn pick(&self, from: Vec3, dir: Vec3) -> Option<Grip> {
        let mut nearest = f32::MAX;
        let mut found = None;
        for solid in &self.solids {
            let (near, far) = ((solid.lo - from) / dir, (solid.hi - from) / dir);
            if near.min(far).max_element() > near.max(far).min_element() {
                continue;
            }
            for tri in solid.shape.points.chunks_exact(3) {
                let [a, b, c] = [tri[0], tri[1], tri[2]].map(Vec3::from);
                let (u, v, w) = (b - a, c - a, from - a);
                let p = dir.cross(v);
                let det = u.dot(p);
                if det.abs() < 1e-9 {
                    continue;
                }
                let q = w.cross(u);
                let (i, j, t) = (w.dot(p) / det, dir.dot(q) / det, v.dot(q) / det);
                if i >= 0. && j >= 0. && i + j <= 1. && t > 0. && t < nearest {
                    (nearest, found) = (t, solid.grip);
                }
            }
        }
        found
    }

    /// The middle of it.
    pub fn middle(&self, grip: Grip) -> Option<Vec3> {
        let of = self.solids.iter().filter(|s| s.grip == Some(grip));
        let (lo, hi) = of.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), s| (lo.min(s.lo), hi.max(s.hi)));
        (lo.x <= hi.x).then_some((lo + hi) * 0.5)
    }

    /// Everything that can be got hold of.
    pub fn grips(&self) -> Vec<Grip> {
        let mut all: Vec<Grip> = Vec::new();
        for grip in self.solids.iter().filter_map(|s| s.grip) {
            if !all.contains(&grip) {
                all.push(grip);
            }
        }
        all
    }

    /// The same surfaces again, to be lit up.
    pub fn outline(&self, grips: &[Grip]) -> Option<Mesh> {
        let mut c = Casting::default();
        for s in self.solids.iter().filter(|s| s.grip.is_some_and(|g| grips.contains(&g))) {
            c.join(s.shape.clone());
        }
        c.colors.fill([1.; 4]);
        (!c.points.is_empty()).then(|| c.mesh())
    }

    #[cfg(test)]
    pub fn whole(&self) -> Mesh {
        let mut c = Casting::default();
        self.solids.iter().for_each(|s| c.join(s.shape.clone()));
        c.mesh()
    }

    /// How one of these sits when it is fitted there, ready for the loose part's own mesh.
    pub fn mount(&self, slot: Slot, kind: ItemKind) -> Transform {
        let (mut at, turn) = self.spec.place(slot, kind);
        match slot {
            Slot::Motor if kind == ItemKind::StockMotor && self.spec.has_bed() => at = fittings::service_point(&self.spec),
            // A wheel stands out by its own width, and not by that of whatever is there.
            Slot::Wheel(_) => at.x = at.x.signum() * (0.215 + kind.build().0.y),
            _ => {}
        }
        Transform::from_translation(at).with_rotation(turn)
    }
}
