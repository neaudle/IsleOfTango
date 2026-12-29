// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tove's skiff, once it is fit for the water again.
//!
//! It needs two things and neither is asked for here: paint on the hull
//! and a paddle to put it through the water with. When her painting is
//! finished and dry and her paddle is back from wherever it got to, she
//! takes the boat off the green and down to the beach west of the jetty.
//! From then on she is out in it twice a day when the weather lets her,
//! once round the bay with the paddle that was found for her.
//!
//! The boat keeps to a line laid out over deep water and goes at the pace
//! of her stroke. It is not something to run into: by the time a rover is
//! near it, the rover has drowned.

use crate::game::events::PeopleEvent::Launched;
use crate::game::{Event, Game};
use crate::island;
use crate::people::{Act, Doing, heading_to};
use crate::noise::smoothstep;
use crate::rover::STEP;
use crate::tide::RANGE;
use crate::world::{Look, World};
use glam::{Mat3, Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// Half the hull: across, keel to gunwale, bow to transom. The same boat
/// that stands on the green.
pub const HALF: Vec3 = Vec3::new(0.74, 0.52, 2.2);
/// Island seconds for new paint to dry before she will put it in salt water.
pub const DRY: f64 = 3.0 * 3600.0;
/// She will not start getting a boat down to the beach before or after these.
const LAUNCH_HOURS: (f32, f32) = (7.0 * 60.0, 18.0 * 60.0);
/// When she will push off, if she is standing by the boat: two outings a day.
pub const OUTINGS: [(f32, f32); 2] = [(8.25 * 60.0, 11.0 * 60.0), (14.25 * 60.0, 16.75 * 60.0)];
/// Her cruising pace, m per real second, and how long one stroke takes.
const PACE: f32 = 1.5;
const STROKE: f32 = 1.7;
/// Real seconds to step aboard or back onto the sand, and how fast she goes
/// down over the wet of it to wherever the sea has left the boat, m/s.
const STEP_OVER: f32 = 1.5;
const DOWN: f32 = 1.2;
/// Where she sits, in the boat's own frame: the after thwart, feet on the boards.
const SEAT: Vec3 = Vec3::new(0.0, 0.06, 0.77);
/// A rover this close is a reason to do it when nobody is looking, m.
const UNSEEN: f32 = 30.0;

/// The water the boat uses: where it lies when nobody is in it, and the
/// way round the bay.
#[derive(Clone, Debug)]
pub struct Waters {
    /// Where the boat lies in the shallows, and which way its bow points.
    pub berth: Vec2,
    pub berth_heading: f32,
    /// Dry sand beside it, to step aboard from.
    pub stand: Vec2,
    /// A place on the jetty road to watch the bay from.
    pub watch: Vec2,
    /// Once round the bay and back to the berth, a point every metre or so.
    pub route: Vec<Vec2>,
    /// How much further down the beach it lies as the sea goes out, m: at
    /// high water, and at each tenth of the fall below it.
    ebb: Vec<f32>,
}

/// How deep she wants it to float the boat with herself in it.
const AFLOAT: f32 = 0.65;
/// How far from the beach the line round the bay stops shifting with the tide, m.
const OFFING: f32 = 45.0;

impl Waters {
    /// The beach west of the jetty's root, if this is the island that has one.
    pub fn find(world: &World) -> Option<Waters> {
        let jetty = world.roads.iter().find(|r| r.name == "Jetty")?;
        // Walk down the beach until the sea at high water is deep enough to float her.
        let x = 2598.0;
        let down = |deep: f32| (0..500).map(|k| Vec2::new(x, 2530.0 + k as f32 * 0.1)).find(|p| world.high_water(p.x, p.y) - world.land_height(p.x, p.y) >= deep);
        let (shore, berth) = (down(0.0)?, down(AFLOAT)?);
        let ebb = (0..=10).map(|k| down(AFLOAT + RANGE * k as f32 / 10.0).map(|p| p.y - berth.y)).collect::<Option<Vec<f32>>>()?;
        // Out past the moored boats, a wide turn in the middle of the bay
        // and back in along the beach.
        let through = [
            berth,
            berth + Vec2::new(-14.0, 3.5),
            Vec2::new(2556.0, 2574.0),
            Vec2::new(2508.0, 2606.0),
            Vec2::new(2476.0, 2652.0),
            Vec2::new(2500.0, 2696.0),
            Vec2::new(2556.0, 2700.0),
            Vec2::new(2596.0, 2660.0),
            Vec2::new(2610.0, 2606.0),
            Vec2::new(2615.0, 2570.0),
            berth + Vec2::new(14.0, 3.5),
        ];
        let n = through.len();
        let mut route = Vec::new();
        for k in 0..n {
            let (a, b, c, d) = (through[(k + n - 1) % n], through[k], through[(k + 1) % n], through[(k + 2) % n]);
            let steps = (b.distance(c) / 1.0).ceil().max(1.0) as usize;
            for s in 0..steps {
                let t = s as f32 / steps as f32;
                // Catmull-Rom: through every point, with no corner at any of them.
                route.push(0.5 * ((2.0 * b) + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
            }
        }
        route.push(berth);
        let end = jetty.pts[jetty.pts.len() - 1].xz();
        let along = (end - jetty.pts[jetty.pts.len() - 6].xz()).normalize_or_zero();
        // The west edge of the road, where the bank drops to the beach.
        let watch = end - along * 29.0 + Vec2::new(-along.y, along.x) * (jetty.half_width - 0.5);
        let berth_heading = heading_to(route[1] - route[0]);
        // She steps in at the stern, which lies nearest the jetty.
        let fwd = Vec2::new(berth_heading.sin(), -berth_heading.cos());
        let stand = Vec2::new((berth - fwd * SEAT.z).x, shore.y - 0.3);
        Some(Waters { berth, berth_heading, stand, watch, route, ebb })
    }

    /// How far down the beach from its berth it lies when the sea stands at `level`.
    pub fn ebb(&self, level: f32) -> Vec2 {
        let f = (-level / RANGE * 10.0).clamp(0.0, 9.999);
        Vec2::Y * (self.ebb[f as usize] + (self.ebb[f as usize + 1] - self.ebb[f as usize]) * f.fract())
    }

    /// The line with the sea at `level`: by the beach it keeps to the depth
    /// the boat wants, and out in the bay it is the same whatever the tide.
    pub fn afloat(&self, along: f32, level: f32) -> (Vec2, f32) {
        let (at, heading) = self.at(along);
        let in_shore = 1.0 - smoothstep(0.0, OFFING, along.min(self.length() - along));
        (at + self.ebb(level) * in_shore, heading)
    }

    pub fn length(&self) -> f32 {
        (self.route.len() - 1) as f32
    }

    /// Where the line is `along` metres from the berth, and which way it runs there.
    pub fn at(&self, along: f32) -> (Vec2, f32) {
        let n = self.route.len() - 1;
        let f = along.clamp(0.0, n as f32 - 0.001);
        let (k, t) = (f as usize, f.fract());
        let (a, b) = (self.route[k], self.route[k + 1]);
        // Look a little way ahead and behind, so the bow swings steadily.
        let ahead = self.route[(k + 3).min(n)] - self.route[k.saturating_sub(2)];
        (a.lerp(b, t), heading_to(ahead))
    }
}

/// What the boat is doing this instant. A save keeps only whether she is
/// out in it and how far round.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Leg {
    #[default]
    Lying,
    /// Stepping aboard: how far over, 0..1. Below 0 she is still on her way
    /// down the beach to it.
    Boarding(f32),
    UnderWay,
    /// Back at the berth and stepping out. Past 1 she is walking up the beach.
    Landing(f32),
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub launched: Option<f64>,
    pub along: f32,
    pub crewed: bool,
    pub outing: Option<(u32, u8)>,
    pub homeward: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Skiff {
    pub waters: Option<Waters>,
    /// The island time it went into the water, once it has.
    pub launched: Option<f64>,
    /// Metres round the bay from the berth.
    pub along: f32,
    /// She is in it.
    pub crewed: bool,
    /// The last outing she pushed off on: day, and which of the day's two.
    outing: Option<(u32, u8)>,
    /// The weather turned before she was half way: she is coming back the way she went.
    homeward: bool,
    leg: Leg,
    /// The middle of the hull at the waterline.
    pub pos: Vec3,
    /// Radians clockwise from north, like everything else that goes anywhere.
    pub heading: f32,
    /// Leaning to the side the paddle is on, radians.
    pub roll: f32,
    /// Through the water, m per real second.
    pub speed: f32,
    /// How far through the stroke the paddle is, 0..1: in the water for the first 0.6.
    pub stroke: f32,
    /// Where her two hands hold the paddle: the top of the shaft, then just above the blade.
    pub grips: Option<[Vec3; 2]>,
    /// Seconds she has left the paddle across her knees to wave.
    pub resting: f32,
    waved: Option<(u32, u8)>,
    /// How long everything has been ready with the rover parked in the way of it, island seconds.
    held_up: f64,
    /// Whose days have been set for the boat being afloat, or not.
    days: Option<bool>,
    clock: f32,
}

impl Skiff {
    pub fn new(world: &World) -> Skiff {
        let waters = if world.places.is_empty() { None } else { Waters::find(world) };
        let mut skiff = Skiff { waters, ..Default::default() };
        skiff.lie();
        skiff
    }

    pub fn save(&self) -> Saved {
        Saved { launched: self.launched, along: self.along, crewed: self.crewed, outing: self.outing, homeward: self.homeward }
    }

    pub fn restore(&mut self, saved: Saved) {
        if self.waters.is_none() {
            return;
        }
        self.launched = saved.launched;
        self.outing = saved.outing;
        self.crewed = saved.crewed && saved.launched.is_some() && saved.along.is_finite();
        self.along = if self.crewed { saved.along.max(0.0) } else { 0.0 };
        self.homeward = self.crewed && saved.homeward;
        self.leg = if self.crewed { Leg::UnderWay } else { Leg::Lying };
        self.lie();
    }

    pub fn afloat(&self) -> bool {
        self.launched.is_some()
    }

    /// Put the hull where the line has it, at rest.
    fn lie(&mut self) {
        let Some(w) = &self.waters else {
            return;
        };
        let (at, heading) = if self.crewed { w.at(self.along) } else { (w.berth, w.berth_heading) };
        self.pos = Vec3::new(at.x, 0.0, at.y);
        self.heading = heading;
    }

    pub fn rot(&self) -> Quat {
        Quat::from_rotation_y(-self.heading) * Quat::from_rotation_z(self.roll)
    }

    /// A point in the boat's own frame (x to starboard, z towards the
    /// transom, y up from the waterline), out in the world.
    pub fn to_world(&self, local: Vec3) -> Vec3 {
        self.pos + self.rot() * local
    }

    /// Where the paddle is, in the boat's frame: the top of its shaft and the tip of its blade.
    fn paddle(&self) -> (Vec3, Vec3) {
        let reach = |u: f32| SEAT.z - 0.8 + 1.0 * u;
        let (out, up, z) = if self.stroke < 0.6 {
            // In at the catch, deep through the middle, out by her hip.
            let u = self.stroke / 0.6;
            (0.9, 0.12 - 0.42 * (u * PI).sin().max(0.0).sqrt(), reach(u))
        } else {
            // Carried forward just clear of the water.
            let v = (self.stroke - 0.6) / 0.4;
            let ease = v * v * (3.0 - 2.0 * v);
            (0.9 + 0.1 * (v * PI).sin(), 0.12 + 0.1 * (v * PI).sin(), reach(1.0 - ease))
        };
        let tip = Vec3::new(out, up, z);
        let top = Vec3::new(0.3, 0.74, SEAT.z - 0.38 + 0.25 * (z - SEAT.z));
        let length = 2.0 * crate::cargo::ItemKind::Paddle.build().0.z;
        (tip + (top - tip).normalize_or(Vec3::Y) * length, tip)
    }
}

impl Game {
    /// Has everything the skiff was waiting on come? The island time from
    /// which she would put it in the water.
    pub fn skiff_ready(&self) -> Option<f64> {
        let done = |e: usize| self.errands.get(e).filter(|e| e.stage == crate::people::Stage::Done).and_then(|e| e.finished);
        Some((done(island::PAINT_ERRAND)? + DRY).max(done(island::PADDLE_ERRAND)?))
    }

    /// The skiff's day: into the water when it is fit to go, and out
    /// round the bay when Tove is standing by it at the right hour.
    pub(crate) fn step_skiff(&mut self) {
        if self.skiff.waters.is_none() || self.people.len() <= island::TOVE {
            return;
        }
        let minute = self.minute_of_day();
        let day = self.day();
        let rover_at = self.rover.pos.xz();
        if self.skiff.launched.is_none()
            && self.skiff_ready().is_some_and(|at| self.clock >= at)
        {
            // Getting a boat down to the beach is a morning's quiet work:
            // it is done while the rover is somewhere else, unless the
            // rover simply will not leave.
            let berth = self.skiff.waters.as_ref().map_or(Vec2::ZERO, |w| w.berth);
            let watched = rover_at.distance(island::SKIFF) < UNSEEN || rover_at.distance(berth) < UNSEEN;
            self.skiff.held_up = if watched { self.skiff.held_up + (STEP as f64) * crate::game::TIME_RATE } else { 0.0 };
            let tove = &self.people[island::TOVE];
            let free = matches!(tove.doing, Doing::At(_) | Doing::Walking | Doing::Indoors) && !tove.sheltering;
            if (LAUNCH_HOURS.0..LAUNCH_HOURS.1).contains(&minute) && free && (!watched || self.skiff.held_up > 2.0 * 3600.0) {
                self.skiff.launched = Some(self.clock);
                self.events.push(Event::People(Launched(island::TOVE)));
            }
        }
        let afloat = self.skiff.afloat();
        self.world.set_skiff_away(afloat);
        if self.skiff.days != Some(afloat) {
            self.skiff.days = Some(afloat);
            self.people[island::TOVE].day = island::tove_day(&self.world, afloat);
            self.people[island::MARO].day = island::maro_day(&self.world, afloat);
            self.people[island::TOVE].role = if afloat { "takes her skiff round the bay" } else { "is doing up her skiff on the green" };
        }
        if !afloat {
            return;
        }
        let paddle = island::tagged(&self.items, island::PADDLE_TAG).filter(|&i| self.arm.held.is_none_or(|held| held.item != i));
        let skiff = &mut self.skiff;
        let w = skiff.waters.as_ref().expect("checked above");
        let tove = &mut self.people[island::TOVE];
        skiff.clock += STEP;
        // Back from a save with her out on the water: she is still in the boat.
        if skiff.crewed && tove.doing != Doing::Rowing {
            tove.board();
        }
        let window = OUTINGS.iter().position(|(from, to)| (*from..*to).contains(&minute)).map(|k| (day, k as u8));
        let stand = Vec3::new(w.stand.x, self.world.height(w.stand.x, w.stand.y), w.stand.y);
        // At low water the boat lies further down, and so does the edge she
        // steps in from.
        let sea = self.world.tide();
        let ebb = w.ebb(sea);
        let edge = w.stand + ebb;
        let edge = Vec3::new(edge.x, self.world.height(edge.x, edge.y), edge.y);
        let walk = ebb.length() / (DOWN * STEP_OVER);
        let mut target_speed = 0.0;
        match skiff.leg {
            Leg::Lying => {
                skiff.along = 0.0;
                skiff.crewed = false;
                let by_boat = tove.doing == Doing::At(Act::Stand) && tove.at().distance(w.stand) < 0.8;
                if by_boat && !tove.sheltering && window.is_some() && window != skiff.outing && paddle.is_some() {
                    skiff.outing = window;
                    skiff.homeward = false;
                    skiff.crewed = true;
                    skiff.leg = Leg::Boarding(-walk);
                    tove.board();
                }
            }
            Leg::Boarding(t) => {
                let t = t + STEP / STEP_OVER;
                skiff.leg = if t >= 1.0 { Leg::UnderWay } else { Leg::Boarding(t) };
            }
            Leg::UnderWay => {
                // Rain coming on before she is half way round: back the way she came.
                if tove.sheltering && !skiff.homeward && skiff.along < 0.5 * w.length() {
                    skiff.homeward = true;
                }
                let left = if skiff.homeward { skiff.along } else { w.length() - skiff.along };
                target_speed = PACE * (left / 4.0).clamp(0.12, 1.0);
                if left < 0.15 {
                    skiff.along = 0.0;
                    skiff.homeward = false;
                    skiff.leg = Leg::Landing(0.0);
                }
            }
            Leg::Landing(t) => {
                let t = t + STEP / STEP_OVER;
                if t >= 1.0 + walk {
                    skiff.leg = Leg::Lying;
                    skiff.crewed = false;
                    tove.land(stand, heading_to(w.berth - w.stand));
                } else {
                    skiff.leg = Leg::Landing(t);
                }
            }
        }
        // A wave for a rover that has come down to the shore to look, once an outing.
        let near = tove.pos.xz().distance(rover_at);
        if skiff.leg == Leg::UnderWay && near < 60.0 && skiff.waved != skiff.outing && !self.rover.flooded {
            skiff.waved = skiff.outing;
            skiff.resting = 2.6;
            tove.wave = 2.4;
        }
        skiff.resting = (skiff.resting - STEP).max(0.0);
        // The stroke drives the boat: it surges while the blade is in the water.
        let paddling = skiff.leg == Leg::UnderWay && skiff.resting == 0.0;
        if paddling {
            skiff.stroke = (skiff.stroke + STEP / STROKE).fract();
        } else if skiff.stroke < 0.75 || skiff.stroke > 0.8 {
            // Lift the blade clear and hold it there.
            skiff.stroke = (skiff.stroke + STEP / STROKE).fract();
        }
        let power = if paddling && skiff.stroke < 0.6 { (skiff.stroke / 0.6 * PI).sin() } else { 0.0 };
        let want = if paddling { target_speed * (0.8 + 0.4 * power) } else { 0.0 };
        skiff.speed += ((want - skiff.speed) * 1.6 * STEP).clamp(-0.8 * STEP, 0.8 * STEP);
        skiff.along = (skiff.along + if skiff.homeward { -skiff.speed } else { skiff.speed } * STEP).clamp(0.0, w.length());
        let (at, line) = if skiff.leg == Leg::UnderWay { w.afloat(skiff.along, sea) } else { (w.berth + ebb, w.berth_heading) };
        let heading = if skiff.homeward { line + PI } else { line };
        let off = (heading - skiff.heading + PI).rem_euclid(TAU) - PI;
        skiff.heading += off.clamp(-0.5 * STEP, 0.5 * STEP);
        skiff.roll += ((0.035 * power + 0.012 * (skiff.clock * 1.1).sin()) - skiff.roll) * 4.0 * STEP;
        skiff.pos = Vec3::new(at.x, sea +0.012 * (skiff.clock * 1.7).sin(), at.y);
        // She goes where the boat goes, and the paddle where her hands are.
        let seat = skiff.to_world(SEAT);
        let aboard = match skiff.leg {
            Leg::Lying => None,
            Leg::Boarding(t) => Some(t),
            Leg::UnderWay => Some(1.0),
            Leg::Landing(t) => Some(1.0 - t),
        };
        skiff.grips = None;
        if let Some(t) = aboard.filter(|t| *t < 0.0) {
            // On foot between the dry sand and the edge of the water.
            let at = edge.xz().lerp(stand.xz(), (-t / walk.max(1e-3)).min(1.0));
            let going = at - tove.pos.xz();
            if going.length() > 1e-4 {
                tove.heading = heading_to(going);
            }
            tove.stride += going.length().min(0.05);
            tove.pos = Vec3::new(at.x, self.world.height(at.x, at.y), at.y);
            tove.crouch = 0.0;
            tove.speed = DOWN;
        } else if let Some(t) = aboard {
            let ease = t * t * (3.0 - 2.0 * t);
            // Up and over the gunwale, not through it.
            tove.pos = edge.lerp(seat, ease) + Vec3::Y * 0.35 * (t * PI).sin();
            tove.heading = skiff.heading;
            tove.crouch = ease;
            tove.speed = 0.0;
            tove.gaze = (near < 60.0).then(|| self.rover.pos + Vec3::Y * 0.2);
            if t >= 1.0 {
                let (top, tip) = skiff.paddle();
                let (top, tip) = (skiff.to_world(top), skiff.to_world(tip));
                skiff.grips = Some([top, top.lerp(tip, 0.52)]);
            }
        }
        if let Some(i) = paddle {
            let it = &mut self.items[i];
            let (pos, rot) = match skiff.grips {
                Some([top, low]) => {
                    let z = (low - top).normalize_or(Vec3::NEG_Y);
                    // The flat of the blade faces the way the boat is going.
                    let fore = skiff.rot() * Vec3::NEG_Z;
                    let y = (fore - z * fore.dot(z)).normalize_or(Vec3::X);
                    (top + z * it.half.z, Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)))
                }
                // Lying along the bottom boards.
                None => (skiff.to_world(Vec3::new(0.16, 0.07, 0.1)), skiff.rot()),
            };
            it.pos = pos;
            it.rot = rot;
            it.vel = Vec3::ZERO;
            it.ang = Vec3::ZERO;
            it.carried = true;
        }
    }

    /// Where the skiff is for anybody looking at it: on its trestles, or
    /// wherever it floats.
    pub fn skiff_at(&self) -> Option<Vec3> {
        if self.skiff.afloat() {
            return Some(self.skiff.pos + Vec3::Y * 0.2);
        }
        self.world.obstacles.iter().find(|o| o.look == Look::Skiff).map(|o| o.centre)
    }

    /// How long until the paint is dry enough, in island hours, if that is all it is waiting on.
    pub fn skiff_drying(&self) -> Option<f32> {
        let ready = self.skiff_ready()?;
        (!self.skiff.afloat() && ready > self.clock).then(|| ((ready - self.clock) / 3600.0) as f32)
    }
}

/// Which of today's outings is still to come at this minute, for anybody
/// wondering when to look for her: the hour it starts.
pub fn next_outing(minute: f32) -> f32 {
    OUTINGS.iter().map(|(from, _)| *from).find(|from| *from > minute).unwrap_or(OUTINGS[0].0)
}
