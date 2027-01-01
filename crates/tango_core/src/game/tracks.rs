// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Everything that goes over the ground leaves its mark on it (`marks.rs`):
//! the rover's wheels, the trailer's and everybody's feet.

use super::{Game, STEP};
use crate::marks::{Maker, Marks, Pass};
use crate::rover::{Rover, RoverSpec};
use crate::world::{Surface, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// How far a wheel goes between strokes, m.
const EVERY: f32 = 0.07;
/// How far behind the middle of a wheel its mark is finished, m.
const BEHIND: f32 = 0.09;
/// Slower than this it is standing, m/s.
const STANDS: f32 = 0.03;
/// Further than this between two looks is not travel: it was carried, m.
const CARRIED: f32 = 0.6;

/// Where each thing that marks the ground last did.
#[derive(serde::Serialize, serde::Deserialize)]
#[derive(Clone)]
pub struct Tracks {
    /// The rover's wheels, and the trailer's.
    rolling: [[Option<Vec2>; 4]; 2],
    /// How much digging each wheel has done that does not show yet.
    digging: [[f32; 4]; 2],
    /// Extra hubs on a linked frame. Omit on four wheels so existing
    /// islands can still resume in motion.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    extra: Vec<(Option<Vec2>, f32)>,
    /// Last print, and whether it was the right foot.
    feet: Vec<(Vec2, bool)>,
}

impl Tracks {
    pub(super) fn new() -> Tracks {
        Tracks { rolling: Default::default(), digging: Default::default(), extra: Vec::new(), feet: Vec::new() }
    }
}

/// How much one wheel going over once marks a surface, by how wet it is,
/// and the most that rolling alone ever does to it.
fn rolled(on: Surface, wet: f32) -> Option<(f32, f32)> {
    let (dry, soaked, most) = match on {
        Surface::Grass => (0.075, 0.13, 0.8),
        Surface::Mud => (0.32, 0.4, 0.85),
        Surface::Sand => (0.4, 0.3, 0.65),
        Surface::Snow => (0.4, 0.4, 0.7),
        Surface::Dirt => (0.12, 0.3, 0.65),
        Surface::Gravel => (0.05, 0.08, 0.4),
        _ => return None,
    };
    Some((dry + (soaked - dry) * wet, most))
}

/// The same for one footfall.
fn trodden(on: Surface, wet: f32) -> Option<(f32, f32)> {
    let (dry, soaked, most) = match on {
        Surface::Grass => (0.13, 0.2, 0.7),
        Surface::Mud => (0.5, 0.6, 0.7),
        Surface::Sand => (0.5, 0.4, 0.6),
        Surface::Snow => (0.55, 0.55, 0.7),
        Surface::Dirt => (0.1, 0.35, 0.5),
        Surface::Gravel => (0.04, 0.06, 0.3),
        _ => return None,
    };
    Some((dry + (soaked - dry) * wet, most))
}

fn heading(d: Vec2) -> f32 {
    d.x.atan2(-d.y)
}

fn wheels<'a>(marks: &Marks, rover: &Rover, hubs: impl Iterator<Item = (&'a mut Option<Vec2>, &'a mut f32)>, wet: f32, pass: Pass, dt: f32) {
    for (i, (last, digging)) in hubs.enumerate() {
        let (Some(w), Some(tyre)) = (rover.wheels.get(i), rover.spec.wheels.get(i).and_then(|w| w.tyre)) else {
            *last = None;
            continue;
        };
        let at = rover.foot(i).xz();
        let Some((gain, most)) = rolled(w.surface, wet).filter(|_| w.grounded) else {
            *last = None;
            continue;
        };
        let half = tyre.half;
        // A loose layer packs under pressure. On firmer paths the
        // wheel scuffs the surface in proportion to the load alone.
        let pressure = if w.surface.packs() {
            tyre.pressure(w.load)
        } else {
            (w.load / RoverSpec::STOCK_LOAD).clamp(0.3, 2.5)
        };
        // A wheel that spins or slides digs, however little it gets anywhere.
        if w.slip > 0.4 {
            *digging += w.slip.min(5.0) * 0.16 * pressure * dt;
            if *digging > 0.03 {
                let way = rover.forward().xz().normalize_or(Vec2::Y);
                marks.dab(at, way, Vec2::new(half, 0.09), std::mem::take(digging), 1.0);
            }
        }
        // The mark is what a wheel leaves behind it. It has to push through
        // the soft top itself; only what follows in its track is spared that.
        // Standing still it leaves nothing, whichever way it last trembled.
        let way = rover.point_vel(rover.hub(i)).xz();
        if way.length() < STANDS && (w.spin * tyre.radius).abs() < STANDS {
            continue;
        }
        rut(marks, last, at - way.normalize_or_zero() * BEHIND, half, (gain * pressure).min(0.8), most, pass);
    }
}

/// One wheel's mark, carried on to `at` from where it had got to.
fn rut(marks: &Marks, last: &mut Option<Vec2>, at: Vec2, half: f32, gain: f32, most: f32, pass: Pass) {
    match *last {
        Some(from) if from.distance(at) < EVERY => {}
        Some(from) if from.distance(at) < CARRIED => {
            marks.stroke(from, at, half, gain, most);
            marks.sign(at, Pass { way: heading(at - from), ..pass });
            *last = Some(at);
        }
        _ => *last = Some(at),
    }
}

/// What walks, and how: length of a step, how far each foot falls from the
/// middle, half the size of a print, and how heavy on its feet it is.
struct Gait {
    step: f32,
    apart: f32,
    print: Vec2,
    heavy: f32,
}

/// Sets one foot down after the other. Returns the way it is going when
/// that left a print.
fn walk(world: &World, last: &mut (Vec2, bool), pos: Vec3, gait: Gait, wet: f32) -> Option<Vec2> {
    let at = pos.xz();
    let gone = last.0.distance(at);
    if gone < gait.step {
        return None;
    }
    let (from, right) = *last;
    *last = (at, !right);
    if gone > gait.step + CARRIED {
        return None;
    }
    let way = (at - from) / gone;
    let foot = at + Vec2::new(-way.y, way.x) * if right { gait.apart } else { -gait.apart };
    let ground = world.ground(foot.x, foot.y);
    if ground.water.is_some() {
        return None;
    }
    let (gain, most) = trodden(ground.surface, wet)?;
    world.marks.dab(foot, way, gait.print, gain * gait.heavy, most);
    Some(way)
}

impl Game {
    pub(super) fn leave_tracks(&mut self) {
        let world = self.world.clone();
        let marks = &world.marks;
        let pass = |who| Pass { who, t: self.clock, way: 0.0 };
        let wet = self.sky.wet;
        let tracks = &mut self.tracks;
        for (k, it) in std::iter::once(&self.rover).chain(self.trailer.as_ref().map(|t| &t.body)).enumerate() {
            let hubs = tracks.rolling[k].iter_mut().zip(&mut tracks.digging[k]);
            let extra = if k == 0 {
                tracks.extra.resize(it.wheels.len().saturating_sub(hubs.len()), (None, 0.0));
                tracks.extra.as_mut_slice()
            } else {
                &mut []
            };
            wheels(marks, it, hubs.chain(extra.iter_mut().map(|(last, digging)| (last, digging))), wet, pass(Maker::Rover), STEP);
        }
        tracks.feet.resize_with(self.people.len(), Default::default);
        for (i, (p, last)) in self.people.iter().zip(&mut tracks.feet).enumerate().filter(|(_, (p, _))| p.outdoors()) {
            let h = p.build.height;
            let gait = Gait { step: h * 0.38, apart: h * 0.055, print: Vec2::new(0.036, 0.075) * h, heavy: 1.0 };
            if let Some(way) = walk(&world, last, p.pos, gait, wet) {
                marks.sign(p.at(), Pass { way: heading(way), ..pass(Maker::Person(i)) });
            }
        }
    }

    /// Time and weather go over the ground after everybody else has.
    pub(super) fn mend_ground(&self) {
        self.world.marks.tend(&self.world, self.clock, |at| self.sky_at(at).wet);
    }
}
