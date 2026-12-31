// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How finely each islander is sculpted. Everybody has a rough figure, made
//! before the game opens and kept. It is the same sculpture in bigger
//! strokes, on the same bones, so nobody changes shape or stride. A fine one
//! takes most of a second and several megabytes, so it is only made, off the
//! main thread, for whoever is close enough for the lens to show it.
//! Somebody who has been splashed with paint is sculpted again with it on.

use super::{Puppet, bodies};
use crate::focus::{Focus, Spot};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use tango_core::people::{Build, Resident};

/// How many times bigger the strokes of a rough figure are.
pub const ROUGH: f32 = 2.5;

/// Somebody this many times their own height off, through a lens a radian
/// tall, is far enough for the rough figure: they are then some 75 pixels
/// tall in a 900 pixel picture. What is lost is the pattern on a jumper and
/// the buttons on a coat.
const SHOWS: f32 = 12.0;
/// The fine one is asked for before it is needed, and stays on a little
/// longer, so that somebody pacing about at the edge does not flicker.
const AHEAD: f32 = 18.0;
const BEHIND: f32 = 23.0;
/// Fine figures kept for when their owners are next met.
const KEPT: usize = 24;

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
    pub fn sculpt(&self, grain: f32) -> Vec<Mesh> {
        let (b, unit) = (&self.build, self.build.height * 0.1);
        let mut all = Vec::from(crate::faces::sculpt_head(b, self.young, grain));
        all.push(bodies::sculpt(b, self.young, grain).mesh(unit));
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
    rough: Vec<Handle<Mesh>>,
    fine: Option<Vec<Handle<Mesh>>>,
    work: Option<Task<Vec<Mesh>>>,
    /// The rough one again, with paint on or washed.
    again: Option<Task<Vec<Mesh>>>,
    /// The fine one there is does not have the right paint on.
    stale: bool,
    /// The fine one is on.
    close: bool,
    /// When it was last wanted, s.
    met: f32,
}

impl Figure {
    pub fn new(sitter: Sitter, parts: Vec<Entity>, rough: Vec<Handle<Mesh>>) -> Figure {
        Figure { sitter, parts, rough, fine: None, work: None, again: None, stale: false, close: false, met: 0.0 }
    }
}

/// How far off somebody looks, in their own heights through a lens a radian tall.
fn away(from: Spot, p: &Resident) -> f32 {
    from.eye.distance(p.pos) * from.fov / p.build.height
}

/// Give those close to the camera, or to where it is about to be, their
/// fine figures, and take them off those left behind.
pub fn tend(play: Res<crate::Play>, time: Res<Time<Real>>, mut focus: ResMut<Focus>, mut meshes: ResMut<Assets<Mesh>>, mut figures: Query<(Entity, &Puppet, &mut Figure)>, mut drawn: Query<&mut Mesh3d>) {
    let (now, coming) = (focus.now(), focus.coming());
    let pool = AsyncComputeTaskPool::get();
    // Handing over a few megabytes costs the frame it is done in.
    let mut room = if focus.waiting() { 6 } else { 1 };
    let mut busy = 0;
    let (mut missing, mut spare) = (Vec::new(), Vec::new());
    for (id, puppet, mut figure) in &mut figures {
        let figure = figure.bypass_change_detection();
        let paint = play.game.paint.worn.get(&puppet.who).map(|d| d.hue);
        if figure.sitter.paint != paint {
            figure.sitter.paint = paint;
            let sitter = figure.sitter;
            figure.again = Some(pool.spawn(async move { sitter.sculpt(ROUGH) }));
            (figure.work, figure.stale) = (None, true);
        }
        let mut changed = false;
        if let Some(made) = figure.again.as_mut().and_then(check_ready) {
            figure.rough = made.into_iter().map(|m| meshes.add(m)).collect();
            figure.again = None;
            changed = true;
        }
        if let Some(work) = &mut figure.work {
            match (room > 0).then(|| check_ready(work)).flatten() {
                Some(made) => {
                    room -= 1;
                    figure.fine = Some(made.into_iter().map(|m| meshes.add(m)).collect());
                    (figure.work, figure.stale) = (None, false);
                    changed = true;
                }
                None => busy += 1,
            }
        }
        let off = play.game.people.get(puppet.who).filter(|p| p.outdoors()).map_or(f32::MAX, |p| away(now, p).min(away(coming, p)));
        let close = off < if figure.close { BEHIND } else { AHEAD };
        if close {
            figure.met = time.elapsed_secs();
            if figure.fine.is_none() || figure.stale {
                if off < SHOWS && figure.fine.is_none() {
                    focus.owe();
                }
                if figure.work.is_none() {
                    missing.push((off, id));
                }
            }
        } else if figure.fine.is_some() {
            spare.push((figure.met, id));
        }
        let on = close && figure.fine.is_some();
        if figure.close != on || changed {
            figure.close = on;
            let skins = figure.fine.as_ref().filter(|_| on).unwrap_or(&figure.rough);
            for (part, skin) in figure.parts.iter().zip(skins) {
                if let Ok(mut mesh) = drawn.get_mut(*part) {
                    mesh.0 = skin.clone();
                }
            }
        }
    }
    // Only as many as there are hands for, so that the nearest is always next.
    missing.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, id) in missing.into_iter().take(pool.thread_num().max(1).saturating_sub(busy)) {
        if let Ok((_, _, mut figure)) = figures.get_mut(id) {
            let sitter = figure.sitter;
            figure.work = Some(pool.spawn(async move { sitter.sculpt(1.0) }));
        }
    }
    spare.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, id) in spare.into_iter().skip(KEPT) {
        if let Ok((_, _, mut figure)) = figures.get_mut(id) {
            figure.fine = None;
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

    #[test]
    fn a_rough_figure_has_the_parts_and_the_size_of_the_fine_one_for_a_fraction_of_the_points() {
        let game = tango_core::game::Game::new(42);
        let sitters: Vec<Sitter> = game.people.iter().map(Sitter::new).collect();
        // One of each sort of animal and a child.
        let mut some: Vec<Sitter> = Vec::new();
        for s in &sitters {
            if !some.iter().any(|t| t.build.kind == s.build.kind && t.young == s.young) {
                some.push(*s);
            }
        }
        let bounds = |mesh: &Mesh| {
            let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).unwrap().iter().map(|p| Vec3::from(*p));
            points.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)))
        };
        let pairs = all_at_once(&some, |s| (s.sculpt(1.0), s.sculpt(ROUGH)));
        for (s, (fine, rough)) in some.iter().zip(pairs) {
            assert_eq!((fine.len(), rough.len()), (3, 3));
            let count = |all: &[Mesh]| all.iter().map(Mesh::count_vertices).sum::<usize>();
            assert!(count(&rough) * 3 < count(&fine), "{} points against {}", count(&rough), count(&fine));
            for (a, b) in fine.iter().zip(&rough) {
                let ((alo, ahi), (blo, bhi)) = (bounds(a), bounds(b));
                let off = (alo - blo).abs().max((ahi - bhi).abs()).max_element() / s.build.height;
                assert!(off < 0.02, "a part ends {off} of a height from where it should");
            }
        }
    }
}
