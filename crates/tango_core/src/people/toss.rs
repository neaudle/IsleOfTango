// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Throwing a rover, for somebody it has run down (see `enough`): further
//! each time, and everybody has a way of doing it. Before letting go they look where it would come down: never in
//! the sea, a wall or a neighbour. Where nothing suits they throw it less
//! far, or put it down after all. A heavy build goes less far too.

use super::*;
use crate::rover::{GRAVITY, RoverSpec};

/// The way somebody throws a thing the size of a cooler.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Toss {
    /// Swung up off the knees in both arms, like a bale onto a cart.
    Bale,
    /// Round and round at arm's length, and let go.
    Spin,
    /// Up over the head and away, end over end.
    Overhead,
    /// Low past the hip, to run along the ground on its own wheels.
    Bowl,
    /// Back over the shoulder, without looking.
    Shoulder,
}

const HABITS: &[(&str, Toss)] = &[
    ("Bram", Toss::Bale),
    ("Gorm", Toss::Overhead),
    // Pots go over the side with a swing.
    ("Jory", Toss::Spin),
    ("Solveig", Toss::Overhead),
    ("Maro", Toss::Overhead),
    ("Hedda", Toss::Shoulder),
    ("Hesper", Toss::Bowl),
    // As a fleece goes onto the pile behind them.
    ("Tamsin", Toss::Shoulder),
    ("Sorrel", Toss::Spin),
];

pub fn habit(name: &str) -> Toss {
    let any = [Toss::Bale, Toss::Spin, Toss::Overhead, Toss::Bowl, Toss::Shoulder];
    let mark = name.bytes().fold(0usize, |n, b| n * 31 % 1009 + b as usize);
    HABITS.iter().find(|h| h.0 == name).map_or(any[mark % any.len()], |h| h.1)
}

/// The slowest and fastest anybody means to let go of a stock rover, m/s.
const SLOW: f32 = 8.0;
const FAST: f32 = 27.0;
/// Turns before letting go of a spin, and seconds they take.
const TURNS: f32 = 2.0;
const WHIRL: f32 = 1.9;
/// Seconds of watching it go, and brushing off their hands.
pub const WATCH: f32 = 3.4;

/// A throw they have settled on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Throw {
    pub toss: Toss,
    /// The way it goes, and how fast.
    pub way: Vec2,
    pub speed: f32,
}

/// One moment of a swing: where the rover is, in heights off their feet.
#[derive(Clone, Copy)]
struct Key {
    t: f32,
    x: f32,
    up: f32,
    ahead: f32,
    /// Leaning back over them, radians.
    pitch: f32,
    crouch: f32,
}

const fn key(t: f32, x: f32, up: f32, ahead: f32, pitch: f32, crouch: f32) -> Key {
    Key { t, x, up, ahead, pitch, crouch }
}

const BALE: [Key; 3] = [key(0.0, 0.0, 0.47, 0.27, 0.0, 0.0), key(0.7, 0.0, 0.26, 0.27, 0.25, 0.75), key(0.95, 0.0, 0.8, 0.42, -0.3, 0.0)];
const SPIN: [Key; 2] = [key(0.0, 0.0, 0.47, 0.3, 0.0, 0.1), key(WHIRL, 0.0, 0.5, 0.42, 0.0, 0.05)];
const OVERHEAD: [Key; 6] = [
    key(0.0, 0.0, 0.47, 0.27, 0.0, 0.0),
    key(0.35, 0.0, 0.4, 0.29, 0.0, 0.35),
    key(0.8, 0.0, 1.05, 0.28, 0.1, 0.0),
    key(1.1, 0.0, 1.2, 0.02, 0.3, 0.0),
    // Held there a moment, for anybody who was wondering.
    key(1.6, 0.0, 1.17, -0.06, 0.4, 0.2),
    key(1.82, 0.0, 1.1, 0.34, -0.4, 0.0),
];
const BOWL: [Key; 3] = [key(0.0, 0.0, 0.47, 0.27, 0.0, 0.0), key(0.65, 0.24, 0.2, -0.16, 0.0, 0.8), key(0.95, 0.24, 0.14, 0.42, 0.0, 0.7)];
const SHOULDER: [Key; 3] = [key(0.0, 0.0, 0.47, 0.27, 0.0, 0.0), key(0.5, 0.0, 0.28, 0.29, 0.0, 0.6), key(0.78, 0.13, 1.1, 0.1, 1.2, 0.0)];

impl Throw {
    fn keys(&self) -> &'static [Key] {
        match self.toss {
            Toss::Bale => &BALE,
            Toss::Spin => &SPIN,
            Toss::Overhead => &OVERHEAD,
            Toss::Bowl => &BOWL,
            Toss::Shoulder => &SHOULDER,
        }
    }

    fn last(&self) -> Key {
        self.keys()[self.keys().len() - 1]
    }

    /// Which way they face as the swing starts. A spin lets go square to
    /// their arms.
    pub(super) fn facing(&self) -> f32 {
        let round = match self.toss {
            Toss::Shoulder => std::f32::consts::PI,
            Toss::Spin => -std::f32::consts::FRAC_PI_2,
            _ => 0.0,
        };
        wrap(heading_to(self.way) + round)
    }

    fn launch(&self) -> Vec3 {
        let rise: f32 = match self.toss {
            Toss::Bale => 0.8,
            Toss::Spin => 0.55,
            Toss::Overhead => 0.68,
            Toss::Bowl => 0.06,
            Toss::Shoulder => 1.0,
        };
        Vec3::new(self.way.x * rise.cos(), rise.sin(), self.way.y * rise.cos()) * self.speed
    }

    /// How far it may run on after it lands, having come `flown`, m.
    fn run(&self, flown: f32) -> f32 {
        if self.toss == Toss::Bowl { self.speed * self.speed / 8.0 } else { 3.0 + 0.3 * flown }
    }

    /// How far round they have spun.
    fn turned(&self, t: f32) -> f32 {
        if self.toss == Toss::Spin { std::f32::consts::TAU * TURNS * (t / WHIRL).clamp(0.0, 1.0).powi(2) } else { 0.0 }
    }

    /// Where the rover is in the swing, how it lies, and how far down they are.
    fn swing(&self, p: &Resident, t: f32) -> (Vec3, Quat, f32) {
        let keys = self.keys();
        let n = keys.iter().rposition(|k| k.t <= t).unwrap_or(0).min(keys.len() - 2);
        let (a, b) = (keys[n], keys[n + 1]);
        let k = ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0);
        // Everything goes into the last of it.
        let k = if n + 2 == keys.len() { k * k } else { k * k * (3.0 - 2.0 * k) };
        let mix = |a: f32, b: f32| a + (b - a) * k;
        let h = p.build.height;
        let facing = self.facing() + self.turned(t);
        let (ahead, right) = (dir(facing), dir(facing).perp());
        let at = p.at() + right * (mix(a.x, b.x) * h) + ahead * (mix(a.ahead, b.ahead) * h);
        let at = Vec3::new(at.x, p.pos.y + mix(a.up, b.up) * h, at.y);
        // A bowl brings its nose round to the way it is going, to roll.
        let round = if self.toss == Toss::Bowl { 1.0 - (t / 0.65).min(1.0) } else { 1.0 };
        let across = p.hold.side * std::f32::consts::FRAC_PI_2 * round;
        let lean = Quat::from_axis_angle(Vec3::new(right.x, 0.0, right.y), mix(a.pitch, b.pitch));
        (at, lean * Quat::from_rotation_y(-(facing + across)), mix(a.crouch, b.crouch))
    }

    /// Take the rover through the swing. True once it has left their hands,
    /// and how far down they are.
    pub(super) fn step(&self, p: &mut Resident, rover: &mut Rover, t: f32, dt: f32) -> (bool, f32) {
        let next = t + dt;
        if next >= self.last().t {
            rover.vel = self.launch();
            let right = Vec3::new(-self.way.y, 0.0, self.way.x);
            rover.ang = match self.toss {
                Toss::Bale => right * -1.1,
                Toss::Spin => Vec3::NEG_Y * 9.0,
                Toss::Overhead => right * -5.5,
                Toss::Bowl => Vec3::ZERO,
                Toss::Shoulder => right * -3.5,
            };
            p.heading = self.facing();
            p.speed = 0.0;
            return (true, self.last().crouch);
        }
        let (from, was, _) = self.swing(p, t);
        let (to, rot, crouch) = self.swing(p, next);
        // Arms that fling a thing this far are not to be argued with: it
        // goes where the hands go.
        rover.vel = (to - from) / dt + (from - rover.pos) * 25.0;
        rover.ang = turn_between(was, rot) / dt + turn_between(rover.rot, was) * 25.0;
        rover.push += Vec3::Y * (GRAVITY * rover.spec.mass);
        if self.toss == Toss::Spin {
            // Little steps round on the spot.
            p.stride += 0.16 * (self.turned(next) - self.turned(t));
            p.heading = wrap(self.facing() + self.turned(next));
            p.speed = 0.5;
        }
        (false, crouch)
    }

    /// Whether it comes down, and stops, somewhere it can be got back from.
    fn lands(&self, p: &Resident, world: &World, mass: f32, crowd: &[Vec2]) -> bool {
        const DT: f32 = 0.05;
        // Clear of everything solid, or right beside it and on the way out.
        let clear = |at: Vec3, going: Vec3| {
            world.obstacles_near(at.x, at.z).all(|ob| {
                let q = ob.to_local(at);
                let gap = q.abs() - ob.half;
                let axis = gap.max_position();
                let out = going.dot(ob.dir_to_world(Vec3::AXES[axis] * q[axis].signum()));
                gap[axis] > 0.6 || (gap[axis] > 0.0 && out > 0.3 * going.length())
            })
        };
        let mut at = p.pos + Vec3::Y * (p.build.height * self.last().up);
        let mut vel = self.launch();
        let mut left = 6.0;
        while at.y > world.height(at.x, at.z) + 0.2 {
            left -= DT;
            if left < 0.0 || !clear(at, vel) {
                return false;
            }
            vel.y -= GRAVITY * DT;
            vel -= vel * (vel.length() * 0.12 / mass * DT);
            at += vel * DT;
        }
        let ground = world.height(at.x, at.z);
        if ground < p.pos.y - 8.0 {
            return false;
        }
        let run = self.run(at.xz().distance(p.at()));
        let mut last = ground;
        (0..=(run / 1.5).ceil() as usize).all(|k| {
            let q = at.xz() + self.way * (1.5 * k as f32);
            let y = world.height(q.x, q.y);
            let level = (last - y).abs() < 1.1;
            last = y;
            level && world.dry(q.x, q.y) && clear(Vec3::new(q.x, y + 0.3, q.y), Vec3::new(self.way.x, 0.0, self.way.y)) && crowd.iter().all(|c| c.distance(q) > 2.5 || c.distance(p.at()) < 0.1)
        })
    }
}

/// The rotation that takes one to the other, as an axis times an angle.
fn turn_between(from: Quat, to: Quat) -> Vec3 {
    let off = to * from.inverse();
    (if off.w < 0.0 { -off } else { off }).to_scaled_axis()
}

/// Settle on a throw worth `anger`: as far as that deserves, or as near to
/// it as there is room for, and the way they are facing for choice.
pub(super) fn aim(p: &Resident, world: &World, rover: &Rover, crowd: &[Vec2], anger: f32) -> Option<Throw> {
    let toss = habit(p.name);
    let mass = rover.spec.mass;
    let light = (RoverSpec::STOCK_KG / mass).sqrt().min(1.0) * p.build.bulk.sqrt();
    let full = (4.0 + 6.5 * anger).clamp(SLOW, FAST) * light;
    let ahead = |t: &Throw| t.way.dot(dir(p.heading));
    [1.0, 0.85, 0.7, 0.55, 0.4].into_iter().find_map(|share| {
        (0..24)
            .map(|k| Throw { toss, way: dir(p.heading + k as f32 * std::f32::consts::TAU / 24.0), speed: full * share })
            .filter(|t| t.lands(p, world, mass, crowd))
            .max_by(|a, b| ahead(a).total_cmp(&ahead(b)))
    })
}

/// Having thrown it, they watch it go and brush off their hands before they
/// get on with anything else.
pub(super) fn see_off(p: &mut Resident, rover: &Rover, t: f32, dt: f32) {
    p.speed = 0.0;
    p.target = None;
    let casual = p.hold.throw.is_some_and(|t| t.toss == Toss::Shoulder);
    p.gaze = (!casual || t > 1.8).then_some(rover.pos);
    if !casual && t > 0.35 {
        p.turn(heading_to(rover.pos.xz() - p.at()), dt);
    }
    p.doing = if t > WATCH { Doing::Walking } else { Doing::SeeingOff(t + dt) };
}

/// Seconds a neighbour laughs about it, once it has had time to come down.
const LAUGH: f32 = 3.2;
const FALLS: f32 = 1.4;

/// Everybody who saw that has an opinion of it.
pub(super) fn applaud(people: &mut [Resident], who: usize) {
    let at = people[who].at();
    for (i, p) in people.iter_mut().enumerate() {
        if i != who && p.outdoors() && p.at().distance(at) < 32.0 {
            // Not all of them at the same instant.
            p.amused = LAUGH + FALLS + 0.25 * (i % 5) as f32;
        }
    }
}

impl Resident {
    pub(super) fn laughing_at_it(&self) -> bool {
        self.amused > 0.0 && self.amused < LAUGH && self.cross == 0.0 && !enough::roused(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_of_throwing_it_belongs_to_somebody() {
        let (people, _) = crate::island::people(&World::new(42));
        for toss in [Toss::Bale, Toss::Spin, Toss::Overhead, Toss::Bowl, Toss::Shoulder] {
            assert!(people.iter().any(|p| !p.young && habit(p.name) == toss), "{toss:?}");
        }
        for (name, _) in HABITS {
            assert!(people.iter().any(|p| p.name == *name), "{name}");
        }
    }
}
