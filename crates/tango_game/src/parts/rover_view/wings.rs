// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{coat, crane::Casting};
use crate::{models::model, rest::Settle};
use bevy::prelude::*;
use tango_core::{cargo::ItemKind, rover::{RoverSpec, parts::Slot, wings::{PANELS, STEP}}};

#[derive(Component)]
pub(super) struct Feather(Slot, usize);

fn panel(i: usize) -> Casting {
    Casting::read(if i == PANELS - 1 { model!("gull-tip.glb") } else { model!("gull-wing.glb") })
}

fn height(i: usize) -> f32 {
    (i as f32 - (PANELS - 1) as f32 * 0.5) * 0.022
}

pub(super) fn folded() -> Casting {
    let mut c = Casting::default();
    for i in 0..PANELS {
        c.set(panel(i), Quat::IDENTITY, Vec3::Y * height(i) * 1000.);
    }
    c
}

impl Feather {
    fn pose(&self, spec: &RoverSpec, spread: f32) -> Transform {
        let (root, _) = spec.place(self.0, ItemKind::GullWing);
        Transform::from_translation(root + Vec3::new(root.x.signum() * STEP * self.1 as f32 * spread, height(self.1), 0.))
    }
}

pub(super) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, coats: &mut Assets<coat::Coated>, root: Entity, spec: &RoverSpec) {
    if !spec.bolted.contains(&Some(ItemKind::GullWing)) { return; }
    let blades = [0, PANELS - 1].map(|i| meshes.add(panel(i).mesh()));
    for (slot, _) in spec.bolts().filter(|(_, k)| *k == ItemKind::GullWing) {
        for i in 0..PANELS {
            let feather = Feather(slot, i);
            let mesh = blades[usize::from(i == PANELS - 1)].clone();
            commands.spawn((feather.pose(spec, 0.), feather, Mesh3d(mesh), coat::finish(coats, 0.55, 0.12), ChildOf(root)));
        }
    }
}

pub(super) fn sync(play: Res<crate::Play>, mut parts: Query<(&Feather, &mut Transform)>) {
    let rover = &play.game.rover;
    for (feather, mut at) in &mut parts {
        let pose = match &play.workshop {
            Some(bench) => feather.pose(&bench.view(&play.game).spec, 0.),
            None => feather.pose(&rover.spec, rover.spread),
        };
        at.settle(pose);
    }
}
