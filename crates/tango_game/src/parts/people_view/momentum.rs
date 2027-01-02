// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a body cannot do at once. `pose` says where every part of somebody
//! ought to be this instant; this remembers where they were and how they
//! were going, so that they lean into a start and sit back against a stop,
//! a hand sent somewhere new gets there fast and a little too far, and the
//! tail and ears arrive after the rest of them.
//!
//! None of it is the island's business: the same person is in the same
//! place with or without it.

use super::fur::Fur;
use super::gait::{Gait, Plant};
use super::loose::Loose;
use super::stand::Poise;
use super::tail::Says;
use super::{Bone, TAIL, turned};
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::people::{Bearing, Build, Resident};

/// Further than this between two pictures and they did not walk there, m.
const ELSEWHERE: f32 = 1.5;
/// Longest step any of it is worked out in, s.
const STEP: f32 = 1.0 / 120.0;

/// How a hand goes to a new place in the air, and to something it is to
/// take hold of: how quick, rad/s, and how soon it stops ringing, where 1
/// is without going past at all.
pub const FLOURISH: (f32, f32) = (17.0, 0.5);
pub const GRASP: (f32, f32) = (24.0, 1.0);

#[derive(Clone, Copy, Default)]
struct Spring {
    at: Vec3,
    going: Vec3,
}

impl Spring {
    fn pull(&mut self, to: Vec3, (quick, damp): (f32, f32), dt: f32) {
        let steps = (dt / STEP).ceil().max(1.0);
        let h = dt / steps;
        for _ in 0..steps as u32 {
            self.going += ((to - self.at) * quick * quick - self.going * 2.0 * damp * quick) * h;
            self.at += self.going * h;
        }
    }
}

/// Follows something exactly while it moves, and takes up the difference
/// when it jumps: a wave that starts from the hip starts at the hip.
#[derive(Clone, Copy, Default)]
pub struct Slide {
    known: bool,
    last: Vec3,
    going: Vec3,
    left: Spring,
}

impl Slide {
    /// Anything over `most` more than it was going to move is a jump.
    pub fn to(&mut self, want: Vec3, most: f32, manner: (f32, f32), dt: f32) -> Vec3 {
        if !self.known {
            *self = Slide { known: true, last: want, ..default() };
        }
        if dt > 0.0 {
            if want.distance(self.last + self.going * dt) > most {
                self.left.at += self.last - want;
                self.left.going += self.going;
                self.going = Vec3::ZERO;
            } else {
                self.going = (want - self.last) / dt;
            }
            self.last = want;
            self.left.pull(Vec3::ZERO, manner, dt);
        }
        want + self.left.at
    }
}

/// The part of the tail or the tip of an ear that has to catch up.
#[derive(Clone, Copy, Default)]
struct Trailing {
    /// Where it is and where it was meant to be, from the feet, unturned.
    at: Vec3,
    going: Vec3,
    meant: Vec3,
}

#[derive(Default)]
pub struct Momentum {
    known: bool,
    pos: Vec3,
    stride: f32,
    /// Their speed and heading a moment ago.
    speed: f32,
    heading: f32,
    /// How far through a stride they are, in turns.
    pub phase: f32,
    /// Where the tail is in its own slower stride cycle, in turns.
    pub tail_phase: f32,
    /// 0 walking .. 1 flat out.
    pub run: f32,
    /// How fast they are turning, rad/s to the right.
    pub turning: f32,
    tilt: Spring,
    /// How far the ground under them rises for each metre east and south.
    slope: Vec2,
    pub hands: [Slide; 2],
    pub hips: Slide,
    pub feet: [Plant; 2],
    pub facing: f32,
    /// How far the back is bent and the head is on one side.
    pub bend: Slide,
    /// How they stand about.
    pub poise: Poise,
    /// What their tail is doing about how they feel.
    pub says: Says,
    tail: Option<[Trailing; TAIL + 1]>,
    ear: Option<Trailing>,
    /// How far the ears are blown back and over to the right.
    pub ears: Vec2,
    /// Where the air round them is going, m/s.
    pub wind: Vec3,
    pub loose: Loose,
    pub fur: Fur,
}

impl Momentum {
    /// Out of sight: whatever they were in the middle of is over.
    pub fn forget(&mut self) {
        if self.known {
            *self = default();
        }
    }

    /// Thrown about, only what trails is worked out here.
    pub fn let_go(&mut self) {
        self.feet = default();
        (self.hands, self.hips, self.bend, self.tilt) = default();
    }

    /// Leaning over to the right, and forwards, radians.
    pub fn lean(&self) -> Vec2 {
        self.tilt.at.xy()
    }

    /// How the ground rises to the right of somebody facing this way, and behind them.
    pub fn slope(&self, heading: f32) -> Vec2 {
        Vec2::from_angle(-heading).rotate(self.slope)
    }

    /// Bring this up to where they have got to now, on ground that rises like this.
    pub fn follow(&mut self, p: &Resident, now: &Bearing, slope: Vec2, dt: f32) {
        let (h, gait) = (p.build.height, Gait::of(p));
        let run = ((p.speed / (0.66 * h) - 1.6) / 1.2).clamp(0.0, 1.0);
        if !self.known || self.pos.distance(now.pos) > ELSEWHERE {
            let phase = now.stride / gait.cycle(h, run);
            *self = Momentum { known: true, pos: now.pos, stride: now.stride, speed: p.speed, heading: now.heading, phase, tail_phase: phase, run, slope, ..default() };
        }
        let by = now.pos - self.pos;
        self.facing = now.heading;
        for foot in &mut self.feet {
            foot.travel(by.xz());
        }
        self.pos = now.pos;
        for t in self.tail.iter_mut().flatten().chain(&mut self.ear) {
            t.at -= by;
            t.meant -= by;
        }
        // Hurried along by the clock, they are not running through a gale.
        let dragged = by.clamp_length_max(8.0 * dt);
        self.loose.left_behind(dragged);
        self.fur.left_behind(dragged);
        let gone = now.stride - self.stride;
        self.stride = now.stride;
        if dt <= 0.0 {
            return;
        }
        // Off a kerb or a step they feel for it.
        self.slope += (slope.clamp_length_max(0.5) - self.slope) * (1.0 - (-14.0 * dt).exp());
        self.run += (run - self.run) * (1.0 - (-10.0 * dt).exp());
        // Somebody turning on the spot has to pick their feet up to do it.
        let shuffle = 0.3 * self.shuffle(p.speed) * self.turning.abs() * dt;
        let stride = gone.clamp(-0.5, 0.5) / gait.cycle(h, self.run) + shuffle;
        self.phase = (self.phase + stride).rem_euclid(1.0);
        self.tail_phase = (self.tail_phase + stride * self.tail_tempo(p)).rem_euclid(1.0);

        // How hard they are speeding up and turning, from how far behind a
        // slow follower of each has been left.
        let catch = 1.0 - (-9.0 * dt).exp();
        let faster = (p.speed - self.speed) * 9.0;
        self.speed += (p.speed - self.speed) * catch;
        let round = (now.heading - self.heading + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
        self.turning = round * 9.0;
        self.heading += round * catch;
        let over = (0.11 * p.speed * self.turning).clamp(-0.38, 0.38);
        let on = (0.085 * faster).clamp(-0.36, 0.42);
        self.tilt.pull(Vec3::new(over, on, 0.0), (11.0, 0.42), dt);
    }

    /// At a walk the tail takes several steps to sweep back and forth.
    pub fn tail_tempo(&self, p: &Resident) -> f32 {
        let walking = (p.speed / 0.5).clamp(0.0, 1.0) * (1.0 - self.run);
        let rate = if p.young { 1.0 / 3.0 } else { 0.5 };
        1.0 + (rate - 1.0) * walking
    }

    /// How much of a shuffle they are in, 0 .. 1.
    pub fn shuffle(&self, speed: f32) -> f32 {
        ((self.turning.abs() - 0.6) / 1.2).clamp(0.0, 1.0) * (1.0 - speed / 0.5).clamp(0.0, 1.0)
    }

    /// Let the tail of a finished pose swing after the hips it is on.
    /// `along` is the way it was sculpted, `seg` how long each part of it
    /// is, `heavy` how slow it is for its length, `slack` how far it may swing
    /// from the pose in radians, and `clearance` how far each joint must
    /// stay above the slope at their feet.
    pub fn trail(&mut self, bones: &mut [Transform; TAIL], turn: Quat, along: Vec3, seg: f32, heavy: f32, slack: f32, clearance: impl Fn(usize, Vec2) -> f32, dt: f32) {
        // The joint can move round a sphere about its parent. Where the ground
        // cuts that sphere, slide out along the circle instead of losing length.
        let plane = Vec3::new(-self.slope.x, 1.0, -self.slope.y);
        let normal = plane.normalize();
        let place = |from: Vec3, dir: Vec3, clearance: f32| {
            let end = from + dir * seg;
            if plane.dot(end) >= clearance {
                return end;
            }
            let rise = ((clearance - plane.dot(from)) * normal.y).min(seg);
            let across = dir.reject_from_normalized(normal).normalize_or((turn * Vec3::Z).reject_from_normalized(normal).normalize());
            from + normal * rise + across * (seg * seg - rise * rise).max(0.0).sqrt()
        };
        // Constrain the pose too, including the first frame after coming into view.
        let mut meant = [Vec3::ZERO; TAIL + 1];
        let mut floor = [0.0; TAIL + 1];
        meant[0] = turn * bones[0].translation;
        for (i, bone) in bones.iter().enumerate() {
            let dir = turn * (bone.rotation * along);
            floor[i + 1] = clearance(i + 1, (meant[i] + dir * seg).xz());
            meant[i + 1] = place(meant[i], dir, floor[i + 1]);
        }
        let new = self.tail.is_none();
        let tail = self.tail.get_or_insert_with(|| meant.map(|at| Trailing { at, going: Vec3::ZERO, meant: at }));
        if dt > 0.0 && !new {
            // A long tail swings slowly.
            let weight = (0.6 / (seg * TAIL as f32).max(0.05)).sqrt().clamp(0.75, 1.7) / heavy;
            let steps = (dt / STEP).ceil();
            let h = dt / steps;
            let was = tail.map(|t| t.meant);
            for n in 1..=steps as u32 {
                let k = n as f32 / steps;
                tail[0].at = was[0].lerp(meant[0], k);
                for i in 1..=TAIL {
                    let to = was[i].lerp(meant[i], k);
                    let root = was[i - 1].lerp(meant[i - 1], k);
                    let quick = weight * (20.0 - 11.5 * i as f32 / TAIL as f32);
                    let before = tail[i].at;
                    // Half of what slows it is the air, which is not going their way.
                    let drift = (meant[i] - was[i]) / dt * 0.5;
                    let going = tail[i].going + ((to - before) * quick * quick - (tail[i].going - drift) * 0.56 * quick) * h;
                    let from = tail[i - 1].at;
                    // As long as ever, and never folded right back through them.
                    let way = (to - root).normalize_or(Vec3::Y);
                    let lies = bent((before + going * h - from).normalize_or(way), way, slack);
                    let at = place(from, lies, floor[i]);
                    tail[i].at = at;
                    tail[i].going = ((at - before) / h).clamp_length_max(12.0);
                }
            }
        }
        let back = turn.inverse();
        for i in 0..=TAIL {
            tail[i].meant = meant[i];
        }
        for (i, bone) in bones.iter_mut().enumerate() {
            let (a, b) = (back * tail[i].at, back * tail[i + 1].at);
            *bone = Transform::from_translation(a).with_rotation(turned(along, b - a));
        }
    }

    /// Let hair, scarves and hems hang from a finished pose.
    pub fn hang(&mut self, b: &Build, turn: Quat, dt: f32, out: &mut Vec<(Bone, Transform)>) {
        let slope = self.slope;
        self.loose.hang(b, turn, self.wind, |at| slope.dot(at.xz()), dt, out);
    }

    /// Let the ears of a head at `head` be blown about by where it goes.
    pub fn flop(&mut self, head: &Transform, turn: Quat, h: f32, long: bool, dt: f32) {
        let crown = turn * (head.translation + head.rotation * Vec3::Y * 0.12 * h);
        let ear = self.ear.get_or_insert(Trailing { at: crown, going: Vec3::ZERO, meant: crown });
        if dt > 0.0 {
            let drift = (crown - ear.meant) / dt * 0.6;
            let quick = if long { 17.0 } else { 26.0 };
            let steps = (dt / STEP).ceil();
            let s = dt / steps;
            for n in 1..=steps as u32 {
                let to = ear.meant.lerp(crown, n as f32 / steps);
                ear.going += ((to - ear.at) * quick * quick - (ear.going - drift) * 0.56 * quick) * s;
                ear.at += ear.going * s;
            }
            ear.meant = crown;
        }
        let off = (turn * head.rotation).inverse() * (ear.at - crown) / (0.11 * h);
        // Coming down hard they are left in the air, then slap down.
        self.ears = Vec2::new((off.z - 0.5 * off.y).clamp(-0.45, 0.9), off.x.clamp(-0.6, 0.6));
    }
}

/// `lies`, but no more than `most` radians off `way`.
fn bent(lies: Vec3, way: Vec3, most: f32) -> Vec3 {
    let off = lies.angle_between(way);
    if off <= most { lies } else { (Quat::from_axis_angle(way.cross(lies).normalize_or(way.any_orthonormal_vector()), most) * way).normalize() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn the_tail_takes_longer_to_sweep_at_a_walk_and_speeds_up_without_resetting() {
        let game = crate::test_island::new_game();
        for (name, walking_rate) in [("Odde", 0.5), ("Pia", 1.0 / 3.0)] {
            let mut p = game.people.iter().find(|p| p.name == name).unwrap().clone();
            let running = 2.1 * p.build.height;
            p.speed = 0.0;
            let mut m = Momentum::default();
            m.follow(&p, &p.now(0.0), Vec2::ZERO, DT);
            let mut step = |speed| {
                p.speed = speed;
                p.stride += speed * DT;
                p.pos += p.forward() * speed * DT;
                let (old_stride, old_tail) = (m.phase, m.tail_phase);
                m.follow(&p, &p.now(0.0), Vec2::ZERO, DT);
                let stride = (m.phase - old_stride).rem_euclid(1.0);
                let tail = (m.tail_phase - old_tail).rem_euclid(1.0);
                (stride, tail, m.tail_tempo(&p))
            };
            for _ in 0..120 {
                let (stride, tail, tempo) = step(0.7);
                assert!((tempo - walking_rate).abs() < 1e-6);
                assert!((tail - stride * walking_rate).abs() < 1e-6);
            }
            for _ in 0..120 {
                let (stride, tail, tempo) = step(running);
                assert!((tail - stride * tempo).abs() < 1e-6);
            }
            let (_, _, tempo) = step(running);
            assert!((tempo - 1.0).abs() < 1e-6);
            let (_, tail, tempo) = step(0.0);
            assert_eq!((tail, tempo), (0.0, 1.0));
        }
    }

    #[test]
    fn a_hand_sent_somewhere_new_sets_off_from_where_it_was_goes_past_and_stops_there() {
        let mut hand = Slide::default();
        let (low, high) = (Vec3::ZERO, Vec3::Y * 0.5);
        hand.to(low, 0.05, FLOURISH, DT);
        let mut was = low;
        let (mut top, mut arrived) = (0.0f32, None);
        for n in 0..60 {
            let at = hand.to(high, 0.05, FLOURISH, DT);
            assert!(at.distance(was) < 0.14, "it jumped {} m", at.distance(was));
            top = top.max(at.y);
            if at.y > 0.45 {
                arrived.get_or_insert(n);
            }
            was = at;
        }
        assert!((0.52..0.62).contains(&top), "{top}");
        assert!(arrived.is_some_and(|n| n < 11), "{arrived:?}");
        assert!(was.distance(high) < 0.005);
        // Something being held is never overshot, and a steady movement is followed to the letter.
        let mut hold = Slide::default();
        hold.to(low, 0.05, GRASP, DT);
        assert!((0..60).all(|_| hold.to(high, 0.05, GRASP, DT).y < 0.501));
        let mut wave = Slide::default();
        for n in 0..90 {
            let to = Vec3::X * 0.1 * (n as f32 * DT * 10.0).sin();
            assert!(wave.to(to, 0.05, FLOURISH, DT).distance(to) < 1e-5);
        }
    }

    #[test]
    fn the_ground_is_the_same_ground_whichever_way_they_face() {
        // Rising to the east.
        let m = Momentum { slope: Vec2::new(0.3, 0.0), ..default() };
        // Facing north it is up to the right; east, up ahead; west, up behind.
        for (heading, up) in [(0.0, Vec2::X), (TAU / 4.0, Vec2::NEG_Y), (-TAU / 4.0, Vec2::Y)] {
            assert!(m.slope(heading).distance(up * 0.3) < 1e-5, "{heading}: {}", m.slope(heading));
        }
    }

    /// A straight tail out behind somebody at the origin of `turn`.
    fn straight() -> [Transform; TAIL] {
        std::array::from_fn(|i| Transform::from_xyz(0.0, 0.6, 0.1 + 0.1 * i as f32))
    }

    #[test]
    fn a_low_tail_keeps_its_reach_on_a_bank_even_on_the_first_frame() {
        let slope = Vec2::new(0.12, 0.32);
        let mut m = Momentum { slope, ..default() };
        for frame in 0..120 {
            let turn = Quat::from_rotation_y(frame as f32 * 0.012);
            let mut bones = straight();
            for bone in &mut bones {
                bone.translation.y = 0.16;
                bone.rotation = Quat::from_rotation_x(0.62);
            }
            // The far end reaches a raised shoulder beyond the uniform slope.
            let bank = |_: usize, at: Vec2| if at.length() > 0.45 { 0.07 } else { 0.04 };
            m.trail(&mut bones, turn, Vec3::Z, 0.1, 1.0, 0.95, bank, 1.0 / 60.0);
            for (i, bone) in bones.iter().enumerate() {
                let end = bone.translation + bone.rotation * Vec3::Z * 0.1;
                if i + 1 < TAIL {
                    assert!(end.distance(bones[i + 1].translation) < 0.0001);
                }
                let world = turn * end;
                let height = world.y - slope.dot(world.xz());
                assert!(height >= 0.0399);
                if i + 1 == TAIL {
                    assert!(height >= 0.0699);
                }
            }
        }
    }

    #[test]
    fn a_tail_swings_after_a_turn_keeps_its_length_and_comes_to_rest_at_any_frame_rate() {
        for dt in [1.0 / 144.0, 1.0 / 60.0, 0.1] {
            let mut m = Momentum::default();
            m.trail(&mut straight(), Quat::IDENTITY, Vec3::Z, 0.1, 1.0, 0.95, |_, _| 0.02, dt);
            let turn = Quat::from_rotation_y(1.0);
            let mut late = 0.0f32;
            let mut bones = straight();
            for _ in 0..(4.0 / dt) as usize {
                bones = straight();
                m.trail(&mut bones, turn, Vec3::Z, 0.1, 1.0, 0.95, |_, _| 0.02, dt);
                late = late.max(bones[TAIL - 1].translation.distance(straight()[TAIL - 1].translation));
                for pair in bones.windows(2) {
                    assert!((pair[0].translation.distance(pair[1].translation) - 0.1).abs() < 0.002);
                }
                assert!(bones.iter().all(|b| b.is_finite()));
            }
            assert!(late > 0.1, "it went round with them: {late} at {dt}");
            let off = bones[TAIL - 1].translation.distance(straight()[TAIL - 1].translation);
            assert!(off < 0.005, "still {off} out at {dt}");
        }
    }
}
