// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The drays: big flat platform trucks that belong to nobody in particular.
//! Whoever has a long way to go takes one, drives it there and leaves it by the
//! road for the next. Who gets in, where they sit and when they get down is in
//! `people/drays.rs`; here is the machine, and what its driver does with it.
//!
//! A dray is another `Rover` with a spec of its own, on the same springs and
//! tyres, and it is driven with the same pedal and wheel as the player's. The
//! driver ([`Trip::drive`]) sees the road ahead and what is on it, and nothing
//! else: everything is stopped for, or gone round, for what it is and not for
//! whose it is.

use crate::rover::{Controls, GRAVITY, Rover, RoverSpec, STEP, WheelSpec};
use crate::world::{Obstacle, Surface, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// Half of its width over the tyres, m, and how far its nose is from the middle.
pub const WIDE: f32 = 0.66;
pub const NOSE: f32 = 1.45;
/// Steps from one look at the road to the next.
const LOOKS: u32 = 8;
const GLANCE: f32 = LOOKS as f32 * STEP;
/// How hard it is braked and how hard it is leant into a bend, m/s²: there are
/// people sat round the edge with their legs over the side.
const SLOWS: f32 = 1.5;
const LEANS: f32 = 2.0;
/// The room left between its nose and whatever it has stopped for, m.
const GAP: f32 = 2.4;
/// How far off they take notice of what is coming towards them, m.
const MEETS: f32 = 60.0;
/// Seconds behind something that is not moving before they go round it, and
/// before they give up on this road altogether.
const PATIENCE: f32 = 2.5;
const GIVES_UP: f32 = 45.0;
/// How far each way it goes in turning round, m.
const SHUNT: f32 = 2.3;
/// How often they will go to and fro before they give that up, too.
const MOST_TURNS: u32 = 18;
/// The room it takes to do that in, from the middle, m, and how far they go on
/// to find some.
const ROUND: f32 = 2.4;
const GOES_ON: f32 = 150.0;
/// The steepest and the wettest road it is taken along: rise over run, and m of water.
const STEEP: f32 = 0.42;
const DEEP: f32 = 0.12;
/// A passenger put down this near is as good as there, m, and it has to spare
/// them this much of a walk.
const DROPS: f32 = 30.0;
const SPARES: f32 = 60.0;

/// A flat bed on four fat wheels, with a bench at the front of it.
pub fn spec() -> RoverSpec {
    let wheel = |x: f32, z: f32| WheelSpec { attach: Vec3::new(x, 0.0, z), steers: z < 0.0 };
    RoverSpec {
        mass: 380.0,
        balance: Vec3::new(0.0, -0.14, 0.0),
        body_half: Vec3::new(0.62, 0.25, NOSE),
        // High enough for the wheels to come up under it.
        body_offset: Vec3::new(0.0, 0.01, 0.0),
        wheels: [wheel(-0.52, -0.95), wheel(0.52, -0.95), wheel(-0.52, 0.95), wheel(0.52, 0.95)],
        wheel_radius: 0.34,
        tyre_half: 0.11,
        strut: 0.32,
        travel: 0.26,
        spring: 26_000.0,
        bump: 1150.0,
        rebound: 1850.0,
        sway_bar: 9000.0,
        pull: 4600.0,
        power: 15_000.0,
        top: 11.0,
        top_reverse: 3.5,
        front_share: 0.5,
        vectors: 0.0,
        brakes: 5200.0,
        loose: 1.15,
        lock: 0.68,
        bed_front: 0.8,
        rails: 0.035,
        ..RoverSpec::runabout()
    }
}

/// Something on the road, or beside it: where, and how far out it reaches, m.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Thing {
    pub at: Vec2,
    pub round: f32,
    pub vel: Vec2,
}

/// What there is to be seen from the seat.
pub(crate) struct Sight<'a> {
    pub world: &'a World,
    /// Everything about that is not aboard.
    pub things: &'a [Thing],
    pub wet: f32,
    pub dark: bool,
    /// Somebody is getting on.
    pub hold: bool,
    /// Where somebody is waving from the side of the road.
    pub hail: Option<Vec2>,
    /// How far along the way whoever is aboard gets down.
    pub drops: &'a [usize],
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Dray {
    pub body: Rover,
    /// Where it lives, when nobody has left it anywhere else, and which way it faces.
    pub stand: (Vec2, f32),
    /// Where it is being taken, from when somebody has gone to get in.
    pub trip: Option<Trip>,
    /// Seconds since anybody had it out.
    pub(crate) idle: f32,
    /// Where its wheels last marked the ground (`tracks.rs`).
    pub(crate) rolling: [Option<Vec2>; 4],
    pub(crate) digging: [f32; 4],
    /// Steps to the next look at the road, and what was decided at the last.
    looks: u32,
    pedal: f32,
    wheel: f32,
}

/// Turning round in the road: which way it is going just now, from where, and
/// how long it has got nowhere.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Shunt {
    ahead: bool,
    from: Vec2,
    stood: f32,
    turns: u32,
}

/// One journey.
#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Trip {
    pub driver: usize,
    /// Where the driver is going, and the road there as far as it can be driven.
    pub to: Vec2,
    way: Vec<Vec2>,
    /// The stretch of it they are on.
    next: usize,
    /// The corner they are going on to only to turn round there.
    about: Option<usize>,
    /// Which side of the middle they are keeping to, to the right, m.
    aside: f32,
    /// Where they mean to leave it, to the right of the end of the road.
    verge: f32,
    /// Seconds behind something, and seconds of getting nowhere at all.
    behind: f32,
    held: f32,
    shunt: Option<Shunt>,
    /// How many times they have had to do that.
    shunts: u32,
    /// Who is waving from the side of the road, and for how long they have been waited for.
    pub(crate) hail: Option<(usize, f32)>,
    /// Who waved before that and never came.
    pub(crate) gone_by: Option<usize>,
    /// As far as it goes. Everybody off.
    pub done: bool,
}

/// Something stands here that it would run into, or a rail or a heap is in the way.
fn blocked(world: &World, at: Vec2, room: f32) -> bool {
    let y = world.height(at.x, at.y);
    let near = |ob: &Obstacle| {
        let q = ob.to_local(Vec3::new(at.x, ob.centre.y, at.y)).abs();
        let gap = Vec2::new(q.x - ob.half.x, q.z - ob.half.z).max(Vec2::ZERO).length();
        gap < room && ob.centre.y + ob.half.y > y + 0.22 && ob.centre.y - ob.half.y < y + 1.9
    };
    world.obstacles_near(at.x, at.y).any(near) || world.railing(at, room) || world.heaps.iter().any(|h| h.holds(at, 0.0))
}

/// Whether it can be taken over this spot, coming from one at some height.
fn drives(world: &World, at: Vec2, from: Option<(Vec2, f32)>) -> bool {
    let g = world.ground(at.x, at.y);
    let level = from.is_none_or(|(was, y)| (g.height - y).abs() < STEEP * was.distance(at).max(0.5));
    level && g.water.is_none_or(|w| w - g.hard < DEEP) && !blocked(world, at, 0.72)
}

/// Whether it could be left this far to the right of a spot on a road that runs
/// `along`: level enough to stand on, and nothing to go down or over on the way
/// off, or to run into.
fn roomy(world: &World, on: Vec2, along: Vec2, off: f32) -> bool {
    let side = along.perp() * off.signum();
    let height = |k: f32, out: f32| {
        let at = on + along * k + side * out;
        world.height(at.x, at.y)
    };
    let steps = (off.abs() / 0.4).ceil() as i32 + 2;
    let level = |k: f32| (0..steps).all(|s| (height(k, s as f32 * 0.4) - height(k, (s + 1) as f32 * 0.4)).abs() < 0.055);
    let open = |k: f32| {
        let at = on + along * k + along.perp() * off;
        world.dry(at.x, at.y) && !blocked(world, at, 0.95)
    };
    [-3.0, -2.0, -1.0, 0.0, 1.0].into_iter().all(level) && [-3.0, -1.5, 0.0, 1.0].into_iter().all(open)
}

/// Whether there is room to turn round here.
fn wide(world: &World, at: Vec2, things: &[Thing]) -> bool {
    let y = world.height(at.x, at.y);
    let open = (0..8).all(|k| {
        let q = at + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * ROUND;
        (world.height(q.x, q.y) - y).abs() < 0.62 && drives(world, q, None)
    });
    open && things.iter().all(|t| t.at.distance(at) > ROUND + t.round + 0.3)
}

/// The nearest room there is by the side of a road to where one ought to
/// stand, and which way it faces there.
fn stand_near(world: &World, near: Vec2) -> (Vec2, f32) {
    let points = world.roads.iter().filter(|r| r.takes_wheels()).flat_map(|r| r.pts.windows(2).map(|w| (w[0].xz(), (w[1] - w[0]).xz().normalize_or(Vec2::NEG_Y), r.half_width)));
    let mut points: Vec<_> = points.filter(|p| p.0.distance(near) < 60.0).collect();
    points.sort_by(|a, b| a.0.distance(near).total_cmp(&b.0.distance(near)));
    let spot = |&(on, along, half): &(Vec2, Vec2, f32), outs: &[f32], paved: f32| {
        outs.iter().flat_map(|out| [half + out, -half - out]).find_map(|off| {
            let at = on + along.perp() * off;
            // On the right of whichever way it faces, and clear of every other road.
            let way = along * off.signum();
            (roomy(world, on, along, off) && world.ground(at.x, at.y).paved <= paved).then(|| (at, way.x.atan2(-way.y)))
        })
    };
    // Off the road for choice, or else in close to the edge of it.
    let off = points.iter().find_map(|p| spot(p, &[1.0, 1.5, 0.7], 0.5));
    off.or_else(|| points.iter().find_map(|p| spot(p, &[0.2, -0.2, -0.6, -1.0], 1.0))).unwrap_or((near, 0.0))
}

/// Take the corners off where one road joins another.
fn rounded(way: &mut [Vec2]) {
    for _ in 0..2 {
        let was = way.to_vec();
        for k in 1..way.len().saturating_sub(1) {
            way[k] = was[k] * 0.5 + (was[k - 1] + was[k + 1]) * 0.25;
        }
    }
}

/// How far along from `a` to `b` this is abreast of, 0..1.
fn abreast(here: Vec2, a: Vec2, b: Vec2) -> f32 {
    ((here - a).dot(b - a) / a.distance_squared(b).max(0.01)).clamp(0.0, 1.0)
}

/// Fast enough to be able to stop in this many metres, m/s.
fn easy(room: f32) -> f32 {
    (2.0 * SLOWS * room.max(0.0)).sqrt()
}

/// Foot on the brake until it stands, and then off everything.
fn stand(speed: f32) -> f32 {
    if speed.abs() > 0.35 { -speed.signum() * 0.5 } else { 0.0 }
}

impl Trip {
    /// The road from here to as near there as it goes. `None` if there is
    /// nothing in it.
    pub(crate) fn plan(world: &World, driver: usize, from: Vec2, to: Vec2) -> Option<Trip> {
        let mut way = world.drive(from, to);
        way.pop();
        // No going back to a corner that is already behind.
        while way.len() > 2 && way[1].distance(from) < way[0].distance(way[1]) {
            way.remove(0);
        }
        rounded(&mut way);
        // A bridge may be out, or the tide in over the sands.
        let (mut last, mut good) = (None, 0);
        for (k, pair) in way.windows(2).enumerate() {
            let steps = (pair[0].distance(pair[1]) / 1.4).ceil().max(1.0);
            let open = (0..steps as usize).all(|s| {
                let at = pair[0].lerp(pair[1], s as f32 / steps);
                let was = last.replace((at, world.height(at.x, at.y)));
                drives(world, at, was)
            });
            if !open {
                break;
            }
            good = k + 1;
        }
        way.truncate(good + 1);
        // Nor on past the nearest it comes.
        let near = (0..way.len()).min_by(|&a, &b| way[a].distance(to).total_cmp(&way[b].distance(to)))?;
        way.truncate(near + 1);
        if way.len() < 3 {
            return None;
        }
        way.insert(0, from);
        let mut trip = Trip { driver, to, way, next: 0, about: None, aside: 0.0, verge: 0.0, behind: 0.0, held: 0.0, shunt: None, shunts: 0, hail: None, gone_by: None, done: false };
        trip.verge = trip.beside_the_end(world);
        Some(trip)
    }

    /// Before they set off: if it faces the wrong way and there is no room to
    /// turn round here, they go on to where there is. False if there is none.
    pub(crate) fn set_off(&mut self, world: &World, body: &Rover, things: &[Thing]) -> bool {
        let here = body.pos.xz();
        let fwd = body.forward().xz().normalize_or(Vec2::NEG_Y);
        if fwd.angle_to(self.ahead(here, 3.0).0 - here).abs() < 1.15 || wide(world, here, things) {
            return true;
        }
        let gap = |p: &Vec3| p.xz().distance(here);
        let near = world.roads.iter().filter(|r| r.takes_wheels()).filter_map(|r| Some((r, (0..r.pts.len()).min_by(|&a, &b| gap(&r.pts[a]).total_cmp(&gap(&r.pts[b])))?)));
        let Some((road, k)) = near.min_by(|a, b| gap(&a.0.pts[a.1]).total_cmp(&gap(&b.0.pts[b.1]))) else { return false };
        // The way it faces, as far as it takes.
        let pts = |k: usize| road.pts[k].xz();
        let up = k + 1 < road.pts.len() && (pts(k + 1) - pts(k)).dot(fwd) > 0.0 || k > 0 && (pts(k) - pts(k - 1)).dot(fwd) > 0.0;
        let on: Vec<Vec2> = if up { (k..road.pts.len()).map(pts).collect() } else { (0..=k).rev().map(pts).collect() };
        let (mut long, mut out) = (0.0, vec![here]);
        for at in on.into_iter().filter(|p| (*p - here).dot(fwd) > 2.0 || p.distance(here) > 6.0) {
            let was = out[out.len() - 1];
            long += was.distance(at);
            if long > GOES_ON || !drives(world, at, None) || things.iter().any(|t| t.at.distance(at) < WIDE + t.round + 0.2) {
                return false;
            }
            out.push(at);
            if wide(world, at, things) {
                // And back past where they were.
                self.about = Some(out.len() - 1);
                let back: Vec<Vec2> = out[1..out.len() - 1].iter().rev().copied().collect();
                out.extend(back);
                out.extend(&self.way[1..]);
                (self.way, self.next) = (out, 0);
                return true;
            }
        }
        false
    }

    /// How far off to the right there is room to leave it, out of everybody's way.
    fn beside_the_end(&self, world: &World) -> f32 {
        let (end, along) = self.end();
        [3.4, 3.0, 2.6, 2.2, 1.8, 1.4, 1.0, 0.6].into_iter().find(|off| roomy(world, end, along, *off)).unwrap_or(0.0)
    }

    fn end(&self) -> (Vec2, Vec2) {
        let n = self.way.len();
        (self.way[n - 1], (self.way[n - 1] - self.way[n - 2]).normalize_or(Vec2::NEG_Y))
    }

    /// How long the road is, m, and where it ends.
    pub fn long(&self) -> f32 {
        self.way.windows(2).map(|w| w[0].distance(w[1])).sum()
    }
    pub fn ends(&self) -> Vec2 {
        self.end().0
    }

    /// How it is going, for tools: which stretch of how many, how far to one
    /// side, how long behind something and held up, whether it is turning
    /// round, and who is waving.
    pub fn how(&self) -> (usize, usize, f32, f32, f32, bool, Option<usize>) {
        (self.next, self.way.len(), self.aside, self.behind, self.held, self.shunt.is_some(), self.hail.map(|h| h.0))
    }

    /// Whether somebody going from here to there is spared a good deal of
    /// walking by it, and where along the way they would get down.
    pub(crate) fn helps(&self, from: Vec2, to: Vec2) -> Option<usize> {
        let gap = |k: usize| self.way[k].distance(to);
        let nearest = (self.next + 1..self.way.len()).min_by(|&a, &b| gap(a).total_cmp(&gap(b)))?;
        // Going on past it to come back is no use to anybody.
        let near = DROPS.min(gap(nearest) + 6.0);
        let off = (self.next + 1..nearest).find(|&k| gap(k) < near).unwrap_or(nearest);
        (gap(off) + SPARES < from.distance(to)).then_some(off)
    }

    /// Whether it is about to come right by somebody.
    pub(crate) fn passes(&self, here: Vec2, at: Vec2) -> bool {
        (0..45).any(|k| self.ahead(here, k as f32 * 0.8).0.distance(at) < 7.0)
    }

    /// Whether it has come as far as this corner of its way.
    pub(crate) fn reached(&self, here: Vec2, corner: usize) -> bool {
        self.done || self.to_corner(here, corner) < 2.5
    }

    /// The point this many metres on from abreast of `here`, and which way the
    /// road goes there.
    fn ahead(&self, here: Vec2, m: f32) -> (Vec2, Vec2) {
        let (a, b) = (self.way[self.next], self.way[self.next + 1]);
        let mut left = m + abreast(here, a, b) * a.distance(b);
        for w in self.way[self.next..].windows(2) {
            let long = w[0].distance(w[1]);
            if left <= long {
                let along = (w[1] - w[0]).normalize_or(Vec2::NEG_Y);
                return (w[0] + along * left, along);
            }
            left -= long;
        }
        let (end, along) = self.end();
        (end + along * left, along)
    }

    /// How far it is by road to one of its corners, m.
    fn to_corner(&self, here: Vec2, k: usize) -> f32 {
        let k = k.min(self.way.len() - 1);
        if k <= self.next {
            return 0.0;
        }
        let (a, b) = (self.way[self.next], self.way[self.next + 1]);
        a.distance(b) * (1.0 - abreast(here, a, b)) + self.way[self.next + 1..=k].windows(2).map(|w| w[0].distance(w[1])).sum::<f32>()
    }

    /// Which stretch of the way they have got to.
    fn keep_up(&mut self, here: Vec2) {
        let gap = |k: usize| {
            let (a, b) = (self.way[k], self.way[k + 1]);
            here.distance(a.lerp(b, abreast(here, a, b)))
        };
        // One of the next few may be nearer: a bend cut, or something gone round.
        let last = (self.next + 3).min(self.about.map_or(self.way.len() - 2, |k| k - 1));
        self.next = (self.next..=last).rev().min_by(|&a, &b| gap(a).total_cmp(&gap(b))).unwrap_or(self.next);
    }

    /// The same as `ahead`, off to one side as they are now, or coming in to stop.
    fn line(&self, here: Vec2, m: f32, aside: f32) -> Vec2 {
        let (at, along) = self.ahead(here, m);
        let left = self.to_corner(here, self.way.len() - 1) - m;
        let k = (1.0 - (left - 2.0) / 12.0).clamp(0.0, 1.0);
        at + along.perp() * (aside + (self.verge - aside) * k * k * (3.0 - 2.0 * k))
    }

    /// How far on there is nothing in the way, this far to one side, m, and what is.
    fn free(&self, here: Vec2, aside: f32, far: f32, s: &Sight) -> (f32, Option<Thing>) {
        let (mut d, mut was) = (1.2, None);
        while d < far {
            let at = self.line(here, d, aside);
            if let Some(t) = s.things.iter().find(|t| t.at.distance(at) < WIDE + t.round + 0.12) {
                return (d - NOSE, Some(*t));
            }
            if aside != 0.0 && !drives(s.world, at, was.replace((at, s.world.height(at.x, at.y)))) {
                return (d - NOSE, None);
            }
            d += 0.7;
        }
        (far, None)
    }

    /// How fast this stretch of road is good for, with what bends there are in
    /// the next `sees` metres, m/s.
    fn pace(&self, here: Vec2, sees: f32, s: &Sight) -> f32 {
        let good = match s.world.ground(here.x, here.y).surface {
            Surface::Asphalt | Surface::Deck => 8.5,
            Surface::Gravel => 7.0,
            Surface::Dirt => 4.6,
            _ => 3.4,
        };
        let mut want: f32 = good * (1.0 - 0.2 * s.wet) * if s.dark { 0.85 } else { 1.0 };
        for k in 0..(sees / 2.0) as usize {
            let d = k as f32 * 2.0;
            let bend = self.ahead(here, d).1.angle_to(self.ahead(here, d + 6.0).1).abs() / 6.0;
            let bears = (LEANS / bend.max(0.004)).sqrt();
            want = want.min(bears.hypot(easy(d - 1.0)));
        }
        want
    }

    /// Pedal and wheel, for the next little while.
    fn drive(&mut self, body: &Rover, s: &Sight) -> (f32, f32) {
        let here = body.pos.xz();
        let speed = body.speed();
        self.keep_up(here);
        let end = self.to_corner(here, self.way.len() - 1);
        self.done |= end < 0.8 && speed.abs() < 1.0;
        if self.done || s.hold {
            return (stand(speed), 0.0);
        }

        // Where to: a little way on along the road, further the faster it goes.
        let local = |at: Vec2| body.rot.inverse() * Vec3::new(at.x - here.x, 0.0, at.y - here.y);
        let look = 2.6 + 0.55 * speed.abs();
        let about = self.about.map(|k| self.to_corner(here, k));
        if about.is_some_and(|left| left < 0.8 || left < 3.0 && speed.abs() < 0.3) {
            // Here will do.
            self.next = self.about.take().unwrap_or(0);
            return (stand(speed), 0.0);
        }
        let to = match about.filter(|left| *left < look) {
            // Straight on to there, and not back before it.
            Some(left) => {
                let (at, along) = self.ahead(here, (left - 0.05).max(0.0));
                local(at + along * (look - left))
            }
            None => local(self.line(here, look, self.aside)),
        };
        let off = to.x.atan2(-to.z);
        if self.shunt.is_some() || off.abs() > 1.15 {
            // It is behind them. They stop first, and do not swing round over the hill.
            return if speed.abs() < 2.0 { self.turn_round(body, off, s) } else { (stand(speed), 0.0) };
        }
        let bend = (2.0 * body.spec.wheelbase() * off.sin() / to.xz().length().max(1.0)).atan();
        let wheel = (bend / body.full_lock()).clamp(-1.0, 1.0);

        let sees = speed * speed / (2.0 * SLOWS) + 7.0;
        let mut want = self.pace(here, sees, s);
        // Slowly past anybody on foot, whichever side they are on.
        let close = |t: &Thing| {
            let q = local(t.at);
            t.round < 0.4 && q.x.abs() < 2.4 && (-6.0 - 0.6 * speed..NOSE).contains(&q.z)
        };
        if s.things.iter().any(close) {
            want = want.min(4.2);
        }
        // To let somebody down, to pick somebody up, or for good.
        let down = s.drops.iter().filter(|&&k| k > self.next).map(|&k| self.to_corner(here, k)).fold(end, f32::min);
        let up = s.hail.map(|at| {
            let gap = |k: &usize| self.ahead(here, *k as f32 * 0.8).0.distance(at);
            (0..40).min_by(|a, b| gap(a).total_cmp(&gap(b))).unwrap_or(0) as f32 * 0.8
        });
        let stop = up.map_or(down, |up| up.min(down)).min(about.map_or(f32::MAX, |left| left + 0.6));
        want = want.min(if stop > 0.6 { easy(stop - 0.4).max(0.6) } else { 0.0 });

        // What is on the road.
        // Whatever is coming the other way needs room to stop in as well.
        let on = body.forward().xz();
        let theirs = |t: &Thing| (-t.vel.dot(on)).max(0.0).powi(2) / (2.0 * SLOWS);
        let coming = s.things.iter().filter(|t| t.at.distance(here) < MEETS).map(theirs).fold(0.0, f32::max);
        let (room, what) = self.free(here, self.aside, (sees + coming).min(MEETS), s);
        if let Some(what) = what {
            want = want.min(easy(room - GAP - theirs(&what)));
            self.mind(here, what, room, end, speed, s);
        } else {
            self.behind = 0.0;
            // Back to the middle once that is past.
            let beside = || s.things.iter().any(|t| t.at.distance(here) < 3.2 + t.round);
            if self.aside != 0.0 && !beside() && self.free(here, 0.0, 12.0, s).1.is_none() {
                self.aside = 0.0;
            }
        }
        if self.aside != 0.0 {
            want = want.min(3.6);
        }
        // Up against something that cannot be seen from the seat, they back off it.
        let stood = speed.abs() < 0.2 && (want > 0.3 || what.is_some());
        self.held = if stood { self.held + GLANCE } else { (self.held - 4.0 * GLANCE).max(0.0) };
        if self.held > 3.0 && what.is_none() {
            self.shunt = Some(Shunt { ahead: false, from: here, stood: 0.0, turns: 0 });
            // And try it a bit further over.
            let clear = |a: f32| self.free(here, a, 14.0, s).0;
            self.aside = if self.aside > 0.0 || clear(1.2) < clear(-1.2) { -1.2 } else { 1.2 };
        }
        self.done |= self.held > GIVES_UP;
        if want < 0.25 {
            return (stand(speed), wheel);
        }
        // What the hill asks for, and then how far out the speed is.
        (((want - speed) * 0.7 + climb(body).max(0.0)).clamp(-1.0, 1.0), wheel)
    }

    /// Something is in the way, with this much room before it.
    fn mind(&mut self, here: Vec2, what: Thing, room: f32, end: f32, speed: f32, s: &Sight) {
        // Coming the other way, the pair of them keep over to the right.
        let meets = what.vel.dot(self.ahead(here, 0.0).1) < -0.8 && what.round > 0.5;
        if meets && self.aside < 0.9 && self.free(here, 1.1, 9.0, s).0 > 8.0 {
            self.aside = 1.1;
        }
        // Stood behind it, or crawling along after it.
        if room > GAP + 2.0 || speed.abs() > 2.2 || meets {
            return;
        }
        self.behind += GLANCE;
        if end < 14.0 && speed.abs() < 0.5 && self.behind > 1.0 && what.round > 0.4 {
            // Near enough. It can stand here behind the other one.
            self.done = true;
        } else if self.behind > PATIENCE {
            self.behind = 0.0;
            let clear = |a: f32| self.free(here, a, 14.0, s).0;
            let ways = [0.0, 1.2, -1.2, 1.9, -1.9, 2.6, -2.6].map(|a: f32| (a, clear(a) - a.abs()));
            let best = ways.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).filter(|b| b.1 > room + 2.0);
            self.aside = best.map_or(self.aside, |b| b.0);
        }
    }

    /// Forwards on one lock and back on the other, until it faces the right way.
    fn turn_round(&mut self, body: &Rover, off: f32, s: &Sight) -> (f32, f32) {
        let here = body.pos.xz();
        let fwd = body.forward().xz().normalize_or(Vec2::NEG_Y);
        let road = body.pos.y - body.spec.ride_height();
        let open = |ahead: bool| {
            let at = here + fwd * if ahead { NOSE + 0.4 } else { -NOSE - 0.4 };
            // Nor with one side of it down a bank.
            let across = |at: Vec2| {
                let [l, r] = [-0.6, 0.6].map(|x| at + fwd.perp() * x).map(|q| s.world.height(q.x, q.y));
                (l - r).abs() < 0.36
            };
            let level = (s.world.height(at.x, at.y) - road).abs() < 0.8 && across(at) && across(here.lerp(at, 0.6));
            level && drives(s.world, at, None) && s.things.iter().all(|t| t.at.distance(at) > WIDE + t.round + 0.2)
        };
        let mut t = self.shunt.unwrap_or(Shunt { ahead: open(true), from: here, stood: 0.0, turns: 0 });
        t.stood = if body.speed().abs() < 0.12 { t.stood + GLANCE } else { 0.0 };
        self.done |= t.turns > MOST_TURNS || self.shunts > MOST_TURNS;
        // Backing off something, there is nothing in it until they have.
        let off_it = t.ahead || t.turns > 0 || t.from.distance(here) > 1.6;
        if off_it && off.abs() < if t.turns > 0 { 0.5 } else { 0.2 } || self.done {
            (self.shunt, self.held) = (None, 0.0);
            self.shunts += 1;
            return (stand(body.speed()), 0.0);
        }
        if t.from.distance(here) > SHUNT || t.stood > 1.6 || t.stood > 0.3 && !open(t.ahead) {
            t = Shunt { ahead: !t.ahead, from: here, stood: 0.0, turns: t.turns + 1 };
        }
        self.shunt = Some(t);
        let way = if t.ahead { 1.0 } else { -1.0 };
        let want = if open(t.ahead) { 1.3 * way } else { 0.0 };
        (((want - body.speed()) * 0.8 + climb(body)).clamp(-0.8, 0.8), off.signum() * way)
    }
}

/// How much of the pedal it takes to stand still on this hill.
fn climb(body: &Rover) -> f32 {
    body.forward().y * body.spec.mass * GRAVITY / body.spec.pull
}

impl Dray {
    pub fn parked(world: &World, at: Vec2, heading: f32) -> Dray {
        Dray {
            body: Rover::parked(spec(), world, at, heading),
            stand: (at, heading),
            trip: None,
            idle: 0.0,
            rolling: [None; 4],
            digging: [0.0; 4],
            looks: 0,
            pedal: 0.0,
            wheel: 0.0,
        }
    }

    /// One for each place on the island that has one.
    pub(crate) fn all(world: &World) -> Vec<Dray> {
        crate::island::STANDS.iter().map(|&near| {
            let (at, heading) = stand_near(world, near);
            Dray::parked(world, at, heading)
        }).collect()
    }

    /// Stopped, and on its wheels on dry land: somebody could get on or off.
    pub fn stands(&self) -> bool {
        // It rocks on its springs a little when it is leant on.
        self.body.vel.length() < 0.7 && self.body.vel.xz().length() < 0.4 && self.body.up().y > 0.82 && !self.body.swimming()
    }

    /// And there for the taking.
    pub fn free(&self) -> bool {
        self.trip.is_none() && self.stands() && self.body.grounded_wheels() == 4
    }

    /// The road it covers, for others to keep off.
    pub(crate) fn covers(&self) -> [Thing; 3] {
        [-0.95, 0.0, 0.95].map(|z| Thing { at: (self.body.pos + self.body.rot * Vec3::Z * z).xz(), round: WIDE, vel: self.body.vel.xz() })
    }

    /// Whether its lamps burn: somebody has it out, and it is dark.
    pub fn lamps(&self, sun: f32) -> bool {
        self.trip.is_some() && self.body.dusk(sun)
    }

    /// Whether it is time to look at the road again.
    pub(crate) fn due(&mut self) -> bool {
        let due = self.looks == 0;
        self.looks = if due { LOOKS - 1 } else { self.looks - 1 };
        due
    }

    /// Look at it. `seated` is whether there is anybody at the wheel yet.
    pub(crate) fn look(&mut self, s: &Sight, seated: bool) {
        (self.pedal, self.wheel) = match &mut self.trip {
            Some(t) if seated => t.drive(&self.body, s),
            _ => (stand(self.body.speed()), 0.0),
        };
    }

    /// What the driver's hands and feet are at. Left standing, the brake is on.
    pub(crate) fn controls(&self) -> Controls {
        Controls { throttle: self.pedal, steer: self.wheel, handbrake: self.pedal == 0.0 && self.body.speed().abs() < 0.5 }
    }
}
