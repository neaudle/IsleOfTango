// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Everything that goes over the ground leaves its mark on it (`marks.rs`):
//! both rovers' wheels, everybody's feet and the flock's.

use super::Game;
use crate::marks::{Maker, Marks, Pass};
use crate::rover::{Rover, STEP};
use crate::world::{Surface, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;

/// How far a wheel goes between strokes, m.
const EVERY: f32 = 0.07;
/// How far behind the middle of a wheel its mark is finished, m.
const BEHIND: f32 = 0.09;
/// Slower than this it is standing, m/s.
const STANDS: f32 = 0.03;
/// Further than this between two looks is not travel: it was carried, m.
const CARRIED: f32 = 0.6;
/// What a wheel of an empty cooler carries, N.
const EMPTY: f32 = 64.0;

/// Where each thing that marks the ground last did.
pub struct Tracks {
    pub(super) marks: Arc<Marks>,
    /// Six wheels of the player's rover, six of the depot's. Those a rover has not got stay empty.
    rolling: [Option<Vec2>; 12],
    /// The fixed pair of a wagon's wheels.
    wagon: [Option<Vec2>; 2],
    /// How much digging each wheel has done that does not show yet.
    digging: [f32; 12],
    /// Last print, and whether it was the right foot.
    feet: Vec<(Vec2, bool)>,
    hooves: Vec<(Vec2, bool)>,
}

impl Tracks {
    pub(super) fn new(world: &World) -> Tracks {
        Tracks { marks: world.marks.clone(), rolling: [None; 12], wagon: [None; 2], digging: [0.0; 12], feet: Vec::new(), hooves: Vec::new() }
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

fn wheels(marks: &Marks, rover: &Rover, last: &mut [Option<Vec2>], digging: &mut [f32], wet: f32, pass: Pass) {
    let up = rover.up();
    for (i, (last, digging)) in last.iter_mut().zip(digging).enumerate() {
        let Some(w) = rover.wheels.get(i) else {
            *last = None;
            continue;
        };
        let at = (rover.hub(i) - up * rover.spec.wheel_radius).xz();
        let Some((gain, most)) = rolled(w.surface, wet).filter(|_| w.grounded) else {
            *last = None;
            continue;
        };
        // Soft tyres spread the weight: wider and shallower.
        let soft = 1.0 - (rover.tyres.pressure() / 90.0).clamp(0.0, 1.0);
        let half = rover.spec.tyre_half() * (1.0 + 0.45 * soft);
        let belt = if rover.spec.belted() { 0.5 } else { 1.0 };
        let weight = (w.load / EMPTY).clamp(0.3, 2.5) * (1.0 - 0.6 * soft) / rover.spec.tyre_scale * belt;
        // A wheel that spins or slides digs, however little it gets anywhere.
        if w.slip > 0.4 {
            *digging += w.slip.min(5.0) * 0.16 * weight * STEP;
            if *digging > 0.03 {
                let way = rover.forward().xz().normalize_or(Vec2::Y);
                marks.dab(at, way, Vec2::new(half, 0.09), std::mem::take(digging), 1.0);
            }
        }
        // The mark is what a wheel leaves behind it. It has to push through
        // the soft top itself; only what follows in its track is spared that.
        // Standing still it leaves nothing, whichever way it last trembled.
        let way = rover.point_vel(rover.hub(i)).xz();
        if way.length() < STANDS && (w.spin * rover.spec.wheel_radius).abs() < STANDS {
            continue;
        }
        let at = at - way.normalize_or_zero() * BEHIND;
        match *last {
            Some(from) if from.distance(at) < EVERY => {}
            Some(from) if from.distance(at) < CARRIED => {
                marks.stroke(from, at, half, (gain * weight).min(0.8), most);
                marks.sign(at, Pass { way: heading(at - from), ..pass });
                *last = Some(at);
            }
            _ => *last = Some(at),
        }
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
    /// Switch sessions on the same island. The renderer and its workers
    /// keep their original terrain and marks handles across the switch.
    pub fn connect_terrain(&mut self, previous: &Game) {
        assert_eq!(self.world.seed, previous.world.seed);
        previous.world.marks.load(self.clock, &self.world.marks.save());
        self.world = previous.world.clone();
        self.tracks = Tracks::new(&self.world);
    }

    pub(super) fn leave_tracks(&mut self) {
        let world = self.world.clone();
        let marks = &world.marks;
        let pass = |who| Pass { who, t: self.clock, way: 0.0 };
        let (wet, bot_wet) = (self.sky.wet, self.bot_sky.wet);
        let tracks = &mut self.tracks;
        let (mine, bots) = tracks.rolling.split_at_mut(6);
        let (my_digging, bots_digging) = tracks.digging.split_at_mut(6);
        wheels(marks, &self.rover, mine, my_digging, wet, pass(Maker::Rover));
        if let Some(bot) = &self.bot {
            wheels(marks, &bot.rover, bots, bots_digging, bot_wet, pass(Maker::Bot));
        }
        match self.hitch.gear.iter().find(|g| self.hitch.item() == Some(g.item)) {
            Some(gear) => {
                let it = &self.items[gear.item];
                for (k, last) in tracks.wagon.iter_mut().enumerate() {
                    let at = (it.pos + it.rot * crate::wagon::HUBS[2 + k]).xz();
                    let give = gear.give[2 + k];
                    match *last {
                        Some(from) if from.distance(at) < EVERY => {}
                        Some(from) if from.distance(at) < CARRIED => {
                            let ground = world.ground(at.x, at.y);
                            if ground.water.is_none()
                                && give > 0.0
                                && let Some((gain, most)) = rolled(ground.surface, wet)
                            {
                                marks.stroke(from, at, crate::wagon::TYRE, (gain * (give / 0.012).clamp(0.4, 2.5)).min(0.8), most);
                                marks.sign(at, Pass { way: heading(at - from), ..pass(Maker::Wagon) });
                            }
                            *last = Some(at);
                        }
                        _ => *last = Some(at),
                    }
                }
            }
            None => tracks.wagon = [None; 2],
        }
        tracks.feet.resize_with(self.people.len(), Default::default);
        for (i, (p, last)) in self.people.iter().zip(&mut tracks.feet).enumerate().filter(|(_, (p, _))| p.outdoors()) {
            let h = p.build.height;
            let gait = Gait { step: h * 0.38, apart: h * 0.055, print: Vec2::new(0.036, 0.075) * h, heavy: 1.0 };
            if let Some(way) = walk(&world, last, p.pos, gait, wet) {
                marks.sign(p.at(), Pass { way: heading(way), ..pass(Maker::Person(i)) });
            }
        }
        if let Some(flock) = &self.flock {
            tracks.hooves.resize_with(flock.sheep.len(), Default::default);
            for (s, last) in flock.sheep.iter().zip(&mut tracks.hooves) {
                let gait = Gait { step: 0.34 * s.size, apart: 0.1 * s.size, print: Vec2::new(0.045, 0.06), heavy: 0.6 };
                if let Some(way) = walk(&world, last, s.pos, gait, wet) {
                    marks.sign(s.at(), Pass { way: heading(way), ..pass(Maker::Sheep) });
                }
            }
        }
    }

    /// Time and weather go over the ground after everybody else has.
    pub(super) fn mend_ground(&self) {
        self.world.marks.tend(&self.world, self.clock, |at| self.sky_at(at).wet);
    }
}
