// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::{Puppet, bodies};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use tango_core::people::{Build, Resident};

pub const GRAIN: f32 = 1.5;

/// What there is to know about somebody to sculpt them.
#[derive(Clone, Copy)]
pub struct Sitter {
    pub build: Build,
    pub young: bool,
    /// Which paint they have all over them (`tango_core::paint`).
    pub paint: Option<u8>,
}

impl Sitter {
    pub fn new(p: &Resident) -> Sitter {
        Sitter { build: p.build, young: p.young, paint: None }
    }

    /// The skull, the jaw and the body.
    pub fn sculpt(&self) -> Vec<Mesh> {
        let (b, unit) = (&self.build, self.build.height * 0.1);
        let mut all = Vec::from(crate::faces::sculpt_head(b, self.young, GRAIN));
        all.push(bodies::sculpt(b, self.young, GRAIN).mesh(unit));
        if let Some(hue) = self.paint {
            all.iter_mut().enumerate().for_each(|(n, mesh)| splash(mesh, hue, n as u32 * 77 + unit.to_bits(), unit));
        }
        all
    }
}

/// Paint over some of a figure, in splashes and flecks. `unit` is a tenth of how tall they are.
fn splash(mesh: &mut Mesh, hue: u8, seed: u32, unit: f32) {
    use tango_core::noise::{noise, smoothstep};
    let Some(points) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).map(<[_]>::to_vec) else { return };
    let tint = crate::rover_view::coat::linear(hue);
    let Some(bevy::mesh::VertexAttributeValues::Float32x4(colours)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) else { return };
    for (p, c) in points.into_iter().zip(colours) {
        let p = Vec3::from(p) / unit + 60.0;
        // Two slices through one solid lot of lumps.
        let at = |k: f32, seed: u32| (noise(p.x * k, p.y * k, seed) + noise(p.z * k, p.y * k + 9.0, seed ^ 5)) * 0.5;
        let on = smoothstep(0.15, 0.19, at(1.1, seed)).max(smoothstep(0.4, 0.44, at(4.5, seed ^ 9)));
        *c = Vec4::from(*c).lerp(tint, on * 0.94).to_array();
    }
}

/// Do `work` for each of `all`, on every core there is.
pub fn all_at_once<T: Sync, R: Send>(all: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let hands = std::thread::available_parallelism().map_or(4, |n| n.get()).min(all.len());
    let mut done: Vec<(usize, R)> = std::thread::scope(|s| {
        let turn = || {
            let mut mine = Vec::new();
            while let Some((i, one)) = Some(next.fetch_add(1, Relaxed)).and_then(|i| Some((i, all.get(i)?))) {
                mine.push((i, work(one)));
            }
            mine
        };
        let at_work: Vec<_> = (0..hands).map(|_| s.spawn(turn)).collect();
        at_work.into_iter().flat_map(|w| w.join().expect("everybody to be sculpted")).collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

#[derive(Component)]
pub struct Figure {
    sitter: Sitter,
    /// What is drawn, in the order `Sitter::sculpt` makes them.
    parts: Vec<Entity>,
    again: Option<Task<Vec<Mesh>>>,
}

impl Figure {
    pub fn new(sitter: Sitter, parts: Vec<Entity>) -> Figure {
        Figure { sitter, parts, again: None }
    }
}

/// Change skins only when somebody is splashed or washed.
pub fn tend(play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut figures: Query<(&Puppet, &mut Figure)>, mut drawn: Query<&mut Mesh3d>) {
    for (puppet, mut figure) in &mut figures {
        let figure = figure.bypass_change_detection();
        let paint = play.game.paint.worn.get(&puppet.who).map(|d| d.hue);
        if figure.sitter.paint != paint {
            figure.sitter.paint = paint;
            let sitter = figure.sitter;
            figure.again = Some(AsyncComputeTaskPool::get().spawn(async move { sitter.sculpt() }));
        }
        if let Some(made) = figure.again.as_mut().and_then(check_ready) {
            figure.again = None;
            for (part, skin) in figure.parts.iter().zip(made) {
                if let Ok(mut mesh) = drawn.get_mut(*part) {
                    mesh.0 = meshes.add(skin);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_is_done_once_and_in_order() {
        let all: Vec<usize> = (0..200).collect();
        assert_eq!(all_at_once(&all, |n| n * 2), all.iter().map(|n| n * 2).collect::<Vec<_>>());
        assert!(all_at_once(&[], |n: &usize| *n).is_empty());
    }
}
