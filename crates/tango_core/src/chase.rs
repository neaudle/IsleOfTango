// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the outside driving view stands. It has to be comfortable to look
//! through for hours, so it goes by where the rover is going and not by where
//! its nose is: the rover slides, spins and bounces in the picture, and the
//! picture stays quiet. The `view` example measures how quiet.

use crate::game::Game;
use crate::homes::Home;
use crate::people::Doing;
use crate::rover::Rover;
use crate::world::{Look, Obstacle, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::{PI, TAU};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Chase {
    /// The player has a hand on the view.
    pub held: bool,
    /// How far they have turned it from behind the rover, and up, radians.
    pub orbit: Vec2,
    pub distance: f32,
    extension: f32,
    /// How far it has gone up for want of room to stand back.
    perch: f32,
    /// The way it looks, and how fast that is coming round, radians and rad/s.
    pub yaw: f32,
    turning: f32,
    /// Sustained turn of the rover on a bend, rad/s.
    bend_rate: f32,
    pub focus: Vec3,
    /// How fast the road is climbing, with the bumps left out, m/s.
    climb: f32,
    /// How far its heading can be believed. Falls as it tips or spins, and
    /// comes back slowly once that is over.
    steady: f32,
    /// The nose last frame, and how far round it has gone lately, radians.
    nose: f32,
    wound: f32,
    /// How far up it has gone to see over the ground, m.
    lift: f32,
    /// How much further back it is for the trailer, m.
    tow: f32,
    /// How much of the view somebody sat on the trailer takes up: 1 for a
    /// grown-up two metres tall, 0 with nobody there.
    rider: f32,
}

/// The lowest the camera goes round to, radians.
const LEVEL: f32 = -0.25;
/// How far down it looks with the road level, radians.
const PITCH: f32 = 0.3;
/// Follow gently within this angle (rad) so minor steering corrections
/// don't swing the view from side to side.
const CORRECTION: f32 = 0.07;
/// Even coming out of a spin, limit the pan to this many rad/s.
const MAX_PAN: f32 = 1.125;
/// Of the angle between the nose and where it is going, how much it looks into.
const INTO: f32 = 0.3;
/// It goes by the nose below the first of these speeds and by the way the
/// rover is going above the second, m/s.
const COURSE: (f32, f32) = (1.0, 3.5);
/// As the nose sweeps this fast (rad/s), stop trusting it in either direction.
const SPINS: (f32, f32) = (1.5, 3.5);
/// Further round than the first, radians, and it is spinning and not taking a
/// bend. By the second the view has stopped going round with it.
const WOUND: (f32, f32) = (3.4, 4.6);
/// How long a turn counts towards that, s.
const FORGETS: f32 = 2.5;
/// The length of the trailer and its bar, near enough, m.
const TOWING: f32 = 1.2;
/// The furthest a bump or a drop leaves it above or below the rover, m.
const TRAILS: f32 = 0.9;
/// To see past a passenger: this much further back, to one side and up, m,
/// m and radians, and this far round, radians.
const PAST: (f32, f32, f32, f32) = (1.5, 0.6, 0.08, 0.2);
/// How far ahead it looks for walls, s.
const SOON: f32 = 0.35;
/// How far over the ground it likes to be, and the least, m.
const CLEAR: (f32, f32) = (0.4, 0.12);

pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

fn smooth(range: (f32, f32), x: f32) -> f32 {
    let t = ((x - range.0) / (range.1 - range.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bearing(v: Vec3) -> f32 {
    v.x.atan2(-v.z)
}

impl Default for Chase {
    fn default() -> Self {
        Self {
            held: false,
            orbit: Vec2::ZERO,
            distance: 2.5,
            extension: 1.0,
            perch: 0.0,
            yaw: 0.0,
            turning: 0.0,
            bend_rate: 0.0,
            focus: Vec3::ZERO,
            climb: 0.0,
            steady: 1.0,
            nose: 0.0,
            wound: 0.0,
            lift: 0.0,
            tow: 0.0,
            rider: 0.0,
        }
    }
}

impl Chase {
    /// Settled behind a rover that has just been set down.
    pub fn behind(rover: &Rover) -> Self {
        let mut c = Self::default();
        c.settle(rover.pos, rover.heading());
        c
    }

    fn settle(&mut self, at: Vec3, heading: f32) {
        self.bend_rate = 0.0;
        (self.focus, self.yaw, self.nose) = (at + Vec3::Y * 0.28, heading, heading);
        (self.turning, self.climb, self.steady, self.wound, self.lift) = (0.0, 0.0, 1.0, 0.0, 0.0);
    }

    pub fn adjust(&mut self, held: bool, motion: Vec2, scroll: f32) {
        self.held = held;
        if held {
            self.orbit.x = wrap(self.orbit.x + motion.x * 0.005);
            self.orbit.y = (self.orbit.y + motion.y * 0.004).clamp(LEVEL, 1.1);
        }
        self.distance = (self.distance * (-scroll * 0.1).exp()).clamp(1.2, 14.0);
    }

    /// Keep behind the rover as drawn, whichever view is showing.
    pub fn follow(&mut self, game: &Game, dt: f32) {
        let (at, facing) = game.shown_rover();
        self.trail(at, facing, game.rover.vel, dt);
    }

    fn trail(&mut self, at: Vec3, facing: Quat, vel: Vec3, dt: f32) {
        if self.focus.distance(at) > 5.0 {
            // Set down somewhere else: be behind it already.
            self.settle(at, bearing(facing * Vec3::NEG_Z));
        }
        if vel.length() > 0.8 && !self.held {
            self.orbit.x *= (-0.7 * dt).exp();
        }
        // In short steps, so a slow frame does not make it swing wider.
        let steps = (dt * 60.0).ceil().max(1.0);
        let nose = bearing(facing * Vec3::NEG_Z);
        let round = if dt > 0.0 { wrap(nose - self.nose) / dt } else { 0.0 };
        self.nose = nose;
        for _ in 0..steps as usize {
            self.come_round(facing, vel, round, dt / steps);
        }
        self.keep_up(at, vel, dt);
    }

    /// `round` is how fast the nose is going round, rad/s.
    fn come_round(&mut self, facing: Quat, vel: Vec3, round: f32, dt: f32) {
        let (nose, up) = (self.nose, facing * Vec3::Y);
        let turned = if up.y > 0.6 { round * dt } else { 0.0 };
        self.wound = (self.wound + turned) * (-dt / FORGETS).exp();
        // One that is tumbling throws its nose right round several times a
        // second, and one that is spinning goes on doing it.
        let level = ((up.y - 0.45) / 0.3).clamp(0.0, 1.0) * (1.0 - smooth(WOUND, self.wound.abs()));
        // Off at once, and back only when it has stayed on its wheels.
        let rate = if level < self.steady { 14.0 } else { 1.6 };
        self.steady += (level - self.steady) * (1.0 - (-rate * dt).exp());

        // Backing up, it still looks over the bonnet.
        let mut course = bearing(vel);
        let fast = smooth(COURSE, vel.xz().length());
        let sure = level * (1.0 - smooth(SPINS, round.abs()));
        if wrap(nose - course).abs() > PI / 2.0 {
            course += PI;
        }
        let sliding = wrap(course - nose);
        let want = nose + sliding * (1.0 - INTO) * fast;
        // Limit the requested pan before easing into it. A quick reversal
        // should brake the view as soon as the road comes back into frame.
        let error = wrap(want - self.yaw);
        let bend = error - error.clamp(-CORRECTION, CORRECTION);
        // Let a sustained turn take up the slack in the view. Average
        // signed rates so little corrections cancel each other out. A
        // skid or tumble shouldn't prime the next turn.
        let grip = 1.0 - smooth((0.12, 0.4), sliding.abs());
        // Leave the gentler response for backing and tight manoeuvres.
        let cruising = smooth((3.5, 7.0), vel.dot(facing * Vec3::NEG_Z));
        let rate = round.clamp(-MAX_PAN, MAX_PAN) * cruising * grip * sure * self.landed();
        self.bend_rate += (rate - self.bend_rate) * (1.0 - (-2.5 * dt).exp());
        // Once the bend is established, match part of its angular speed
        // directly. Use the current rate so we stop leading as soon as the
        // driver straightens up, even while the average is still high.
        let following = smooth((0.15, 0.48), self.bend_rate.abs()) * cruising * grip;
        let gentle = 2.0 * error + 3.0 * fast * bend;
        let tracking = 3.0 * error + 0.72 * rate;
        let pan = (gentle + following * (tracking - gentle).clamp(-0.5, 0.5)).clamp(-MAX_PAN, MAX_PAN);
        self.turning += (pan * self.landed() * sure - self.turning) * (1.0 - (-11.0 * dt).exp());
        self.yaw = wrap(self.yaw + self.turning * dt);
    }

    /// A moment the right way up on the way over is not a landing.
    fn landed(&self) -> f32 {
        (2.0 * self.steady - 1.0).max(0.0)
    }

    fn keep_up(&mut self, at: Vec3, vel: Vec3, dt: f32) {
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        let landed = self.landed();
        self.climb += (vel.y * landed - self.climb) * ease(2.0);
        let rise = 3.0 + 3.0 * landed;
        // On a steady hill it would be this far behind, so it aims that far on.
        let sight = at.y + 0.28;
        let y = self.focus.y + (sight + self.climb / rise - self.focus.y) * ease(rise);
        // Along the ground it is never behind at all. However fast the rover
        // falls, it stays in the picture.
        self.focus = Vec3::new(at.x, y.clamp(sight - TRAILS, sight + TRAILS), at.z);
    }

    /// Where it stands this frame, and what it looks at.
    pub fn view(&mut self, game: &Game, dt: f32) -> (Vec3, Vec3) {
        let world = &game.world;
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        // Over the shoulder of whoever is sat up behind it.
        let tall = game.people.iter().filter(|p| p.doing == Doing::Riding && p.lift().is_some()).map(|p| p.build.height).fold(0.0, f32::max);
        self.rider += ((tall / 2.0).min(1.1) - self.rider) * ease(1.6);
        // Back far enough to have what is in tow in front of it too.
        let tow = if game.trailer.as_ref().is_some_and(|t| t.hitched) { TOWING } else { 0.0 };
        self.tow += (tow - self.tow) * ease(2.0);

        let (further, aside, up, round) = PAST;
        // Looked at from anywhere but behind, they are not in the way.
        let hides = self.rider * self.orbit.x.cos().max(0.0);
        let yaw = self.yaw + self.orbit.x - round * hides;
        let pitch = (PITCH + up * hides + self.orbit.y).clamp(0.05, 1.45);
        let back = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
        let dist = self.distance + self.tow + further * self.rider;
        let pivot = self.focus + Vec3::new(yaw.cos(), 0.0, yaw.sin()) * (aside * hides);
        let next = yaw + self.turning * SOON;
        // No further than whatever it is about to run into.
        let ahead = game.rover.vel * SOON;
        let ahead = ahead * room(world, (pivot, ahead.normalize_or_zero()), 0.0, ahead.length().max(0.01));
        let soon = (pivot + ahead, Vec3::new(-next.sin(), 0.0, next.cos()));
        let mut eye = self.eye(world, (pivot, back), soon, pitch, dist, dt);

        // Over the ground, and over any brow between it and the rover.
        let ground = |p: Vec3| world.height(p.x, p.z).max(world.water_level(p.x, p.z));
        let over = |ground: &dyn Fn(Vec3) -> f32, room: f32| {
            [1.0, 0.7, 0.4].into_iter().fold(0.0_f32, |most, f| {
                let p = pivot.lerp(eye, f);
                most.max((ground(p) + room * f - p.y) / f)
            })
        };
        let (want, least) = (over(&|p| ground(p).max(top(world, p)), CLEAR.0), over(&ground, CLEAR.1));
        self.lift += (want - self.lift) * ease(if want > self.lift { 7.0 } else { 1.5 });
        eye.y += self.lift.max(least);
        // Look a little past the rover so the way ahead is in frame, unless
        // it has had to go up over it.
        let room = ((eye.xz().distance(pivot.xz()) - 0.8) / 1.4).clamp(0.0, 1.0).max(1.0 - self.perch * self.perch);
        (eye, pivot + (-back * 0.9 + Vec3::Y * 0.1) * room)
    }

    /// Stand back from here this way, as far as there is room for. `soon` is
    /// where that will be from in a moment, so that it has begun to come in
    /// by the time there is a wall in the way. A corner that gets there first
    /// is gone past in a blink, which is easier on the eyes than a jump.
    fn eye(&mut self, world: &World, now: (Vec3, Vec3), soon: (Vec3, Vec3), pitch: f32, distance: f32, dt: f32) -> Vec3 {
        let run = distance * pitch.cos();
        let limit = room(world, now, pitch.tan(), run).min(room(world, soon, pitch.tan(), run));
        let rate = if limit < self.extension { 9.0 } else { 2.5 };
        self.extension += (limit - self.extension) * (1.0 - (-rate * dt).exp());
        // Kept in tight quarters it goes up to look over the rover. Only slowly:
        // brushing past a corner it slides in and out along its own line, and
        // the horizon stays where it is.
        let reach = (self.extension * run).max(0.25);
        let tight = smooth((0.0, 2.1), 2.1 - reach) * ((1.0 - self.extension) * 4.0).min(1.0);
        let rate = if tight > self.perch { 1.0 } else { 2.0 };
        self.perch += (tight - self.perch) * (1.0 - (-rate * dt).exp());
        let rise = reach * pitch.tan() + 1.7 * self.perch;
        now.0 + now.1 * reach + Vec3::Y * rise
    }
}

/// Whether it is something to stand on this side of. Thin things and foliage
/// only cross the picture, and low ones are looked over (`top`).
fn walls_off(o: &Obstacle) -> bool {
    match o.look {
        Look::House | Look::Depot | Look::Wall | Look::Vault | Look::Leanto | Look::Lighthouse => true,
        Look::Rock => o.half.y > 1.2,
        _ => false,
    }
}

/// The top of anything low that stands here, m.
fn top(world: &World, p: Vec3) -> f32 {
    let low = |o: &&Obstacle| matches!(o.look, Look::Porch | Look::Bench | Look::Tank | Look::Woodpile | Look::Workbench | Look::Willow | Look::Salmonberry | Look::Rock) && !walls_off(o);
    world.solids_near(p.x, p.z).filter(low).fold(f32::MIN, |most, o| {
        let q = o.to_local(p).abs();
        if q.x < o.half.x + 0.16 && q.z < o.half.z + 0.16 { most.max(o.centre.y + o.half.y) } else { most }
    })
}

/// How much of this run there is before a wall. Walked out from the subject, so
/// even one entirely between it and the chosen viewpoint counts.
fn room(world: &World, (at, back): (Vec3, Vec3), slope: f32, run: f32) -> f32 {
    let blocked = |step: f32| {
        let p = at + (back + Vec3::Y * slope) * step;
        world.solids_near(p.x, p.z).filter(|o| walls_off(o)).any(|o| {
            let q = o.to_local(p);
            // A little room for the near plane, and for the eaves. None by the
            // rover, or one leant on a wall has it now in the way and now not.
            let (margin, roof) = match o.look {
                Look::House => (0.48, Home::of(world, o).over(Vec2::new(o.half.x, o.half.z), Vec2::new(q.x, q.z))),
                _ => (0.16, 0.0),
            };
            let margin = (0.3 * step).min(margin);
            if o.look == Look::Vault && q.y < -o.half.y - 0.12 {
                return false;
            }
            q.x.abs() < o.half.x + margin && q.z.abs() < o.half.z + margin && q.y < o.half.y + roof + 0.12
        })
    };
    let mut clear = 0.0_f32;
    while clear < run {
        let step = (clear + 0.12).min(run);
        if blocked(step) {
            // Resolve the last interval to avoid visible steps when
            // reversing slowly toward a wall.
            let mut end = step;
            for _ in 0..5 {
                let mid = (clear + end) * 0.5;
                if blocked(mid) {
                    end = mid;
                } else {
                    clear = mid;
                }
            }
            break;
        }
        clear = step;
    }
    clear / run
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Surface;
    use std::f32::consts::FRAC_PI_2;

    const DT: f32 = 1.0 / 60.0;
    const FROM: Vec3 = Vec3::new(1000.0, 50.0, 1000.0);

    fn facing(heading: f32) -> Quat {
        Quat::from_rotation_y(-heading)
    }

    fn settled() -> Chase {
        let mut c = Chase::default();
        c.settle(FROM, 0.0);
        c
    }

    #[test]
    fn full_turn_then_side_view_stays_until_release() {
        let mut c = settled();
        c.adjust(true, Vec2::new(1571.0, 0.0), 0.0);
        c.trail(FROM, facing(0.0), -Vec3::Z * 5.0, 3.0);
        assert!((c.orbit.x - FRAC_PI_2).abs() < 0.01);
        c.held = false;
        c.trail(FROM, facing(0.0), -Vec3::Z * 5.0, 1.0);
        assert!((0.7..0.8).contains(&c.orbit.x));
    }

    #[test]
    fn rotated_wall_between_rover_and_lens_then_clear_road() {
        let mut w = World::bench(Surface::Grass, 0.0, 0.0);
        let p = Vec3::new(1000.0, 50.6, 1000.0);
        w.add_obstacle(Obstacle {
            look: Look::House, centre: p + Vec3::Z * 2.0,
            half: Vec3::new(3.0, 2.0, 1.0), yaw: 0.3, tint: 0,
        });
        let mut c = Chase::default();
        let mut look = |back: Vec3, frames: usize| {
            (0..frames).map(|_| c.eye(&w, (p, back), (p, back), 0.3, 9.0, DT)).last().unwrap()
        };
        let first = look(Vec3::Z, 1);
        assert!(first.distance(look(Vec3::Z, 1)) < 1.5, "it comes in, and does not jump");
        let eye = look(Vec3::Z, 240);
        assert!(eye.z < p.z + 0.95 && eye.y > p.y + 1.0);
        assert!((look(-Vec3::Z, 1).xz()).distance(p.xz()) < 2.0, "it takes its time going back");
        assert!((look(-Vec3::Z, 240).distance(p) - 9.0).abs() < 0.05);
    }

    /// Sliding along a straight line, nose going round and round: the rover
    /// turns in the picture and the picture stays where it was.
    #[test]
    fn a_spin_does_not_take_the_view_round() {
        let mut c = settled();
        let vel = -Vec3::Z * 8.0;
        let mut widest: f32 = 0.0;
        for n in 0..180 {
            let t = n as f32 * DT;
            c.trail(FROM + vel * t, facing(5.0 * t), vel, DT);
            widest = widest.max(c.yaw.abs());
        }
        assert!(widest < 0.05, "swung {widest} rad");
    }

    /// Round and round on the spot with its foot down. It is taken for a bend
    /// at first, and then the view stops and lets it get on with it.
    #[test]
    fn a_tight_circle_is_not_followed_for_ever() {
        let mut c = settled();
        let mut late = 0.0;
        for n in 0..720 {
            let a = 3.0 * n as f32 * DT;
            let was = c.yaw;
            c.trail(FROM + Vec3::new(1.0 - a.cos(), 0.0, -a.sin()), facing(a), facing(a) * Vec3::NEG_Z * 3.0, DT);
            late += if n > 360 { wrap(c.yaw - was).abs() } else { 0.0 };
        }
        assert!(late < 0.1, "still going round, {late} rad");
    }

    #[test]
    fn quick_steering_corrections_barely_move_the_view() {
        let mut c = settled();
        let mut at = FROM;
        for n in 0..120 {
            let angle = 0.06 * (TAU * n as f32 * DT / 0.8).sin();
            let vel = facing(angle) * Vec3::NEG_Z * 8.0;
            at += vel * DT;
            c.trail(at, facing(angle), vel, DT);
            assert!(c.yaw.abs() < 0.03, "swung {} rad", c.yaw);
        }
    }

    #[test]
    fn it_looks_where_a_bend_and_a_reverse_are_going() {
        let mut c = settled();
        let mut at = FROM;
        for n in 0..90 {
            let a = 1.0 * n as f32 * DT;
            let vel = facing(a) * Vec3::NEG_Z * 7.0;
            at += vel * DT;
            c.trail(at, facing(a), vel, DT);
            assert!(wrap(a - c.yaw).abs() < 0.27, "trailing the bend by {} radians", wrap(a - c.yaw));
        }
        let (yaw, back) = (c.yaw, facing(1.5) * Vec3::Z * 4.0);
        for _ in 0..180 {
            at += back * DT;
            c.trail(at, facing(1.5), back, DT);
        }
        assert!(wrap(c.yaw - yaw).abs() < 0.5 && wrap(c.yaw - 1.5).abs() < 0.03, "over the bonnet, backing up");
    }

    #[test]
    fn sustained_bends_stay_in_view_across_frame_rates() {
        for fps in [24, 60, 144] {
            let dt = 1.0 / fps as f32;
            let mut c = settled();
            let mut at = FROM;
            // Cross the heading wrap, straighten up and turn back.
            let mut angle = PI - 0.5;
            c.settle(at, angle);
            for rate in [0.6, 0.0, -0.6] {
                for n in 0..2 * fps {
                    angle += rate * dt;
                    let vel = facing(angle) * Vec3::NEG_Z * 8.0;
                    at += vel * dt;
                    c.trail(at, facing(angle), vel, dt);
                    let lag = wrap(angle - c.yaw);
                    if n >= fps {
                        let limit = if rate == 0.0 { 0.02 } else { 4.0_f32.to_radians() };
                        assert!(lag.abs() < limit, "{fps} fps, {rate} rad/s, trailing by {lag}");
                    }
                }
            }
        }
    }

    /// Getting away, flat out and stopping dead: the rover stays put in the picture.
    #[test]
    fn it_is_never_left_behind_along_the_ground() {
        let mut c = settled();
        let (mut at, mut speed) = (FROM, 0.0_f32);
        for n in 0..360 {
            speed = if n < 240 { (speed + 8.0 * DT).min(14.0) } else { (speed - 14.0 * DT).max(0.0) };
            at.z -= speed * DT;
            c.trail(at, facing(0.0), Vec3::NEG_Z * speed, DT);
            assert!(c.focus.xz().distance(at.xz()) < 1e-3);
        }
    }

    /// Washboard: the rover shakes and the eye does not. A long hill: it keeps up.
    #[test]
    fn bumps_are_left_to_the_rover_and_hills_are_not() {
        let mut c = settled();
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for n in 0..300 {
            let t = n as f32 * DT;
            let vel = Vec3::new(0.0, 0.05 * 20.0 * (20.0 * t).cos(), -8.0);
            c.trail(FROM + Vec3::new(0.0, 0.05 * (20.0 * t).sin(), -8.0 * t), facing(0.0), vel, DT);
            if n > 60 {
                (low, high) = (low.min(c.focus.y), high.max(c.focus.y));
            }
        }
        assert!(high - low < 0.04, "{} m of the 0.1 got through", high - low);
        let mut c = settled();
        let vel = Vec3::new(0.0, 2.0, -8.0);
        for n in 0..240 {
            c.trail(FROM + vel * (n as f32 * DT), facing(0.0), vel, DT);
        }
        let short = FROM.y + 2.0 * 239.0 * DT + 0.28 - c.focus.y;
        assert!(short.abs() < 0.05, "{short} m behind the hill");
    }

    /// End over end down a hill, bouncing: the view neither swings round with
    /// the nose nor jumps with every knock, and is behind it again afterwards.
    #[test]
    fn a_tumble_does_not_shake_the_view() {
        let mut c = settled();
        let (mut swung, mut last) = (0.0, c.focus);
        let mut jolt: f32 = 0.0;
        for n in 0..180 {
            let t = n as f32 * DT;
            let over = Quat::from_rotation_x(-7.0 * t) * Quat::from_rotation_z(2.0 * t);
            let at = FROM + Vec3::NEG_Z * 4.0 * t + Vec3::Y * (0.5 * (t * 9.0).sin().abs() - t);
            let was = c.yaw;
            c.trail(at, over, Vec3::new(0.0, -1.0, -4.0), DT);
            swung += wrap(c.yaw - was).abs();
            if n > 30 {
                jolt = jolt.max((c.focus.y - last.y).abs() / DT);
            }
            last = c.focus;
            assert!(c.focus.distance(at) < 1.6, "still in the picture");
        }
        assert!(swung < 0.25, "swung {swung} rad");
        assert!(jolt < 2.6, "{jolt} m/s up and down");
        // Off the edge of something high, still going over.
        let from = last;
        for n in 0..180 {
            let t = n as f32 * DT;
            let was = c.yaw;
            c.trail(from - Vec3::Y * 4.9 * t * t, Quat::from_rotation_x(-7.0 * t), Vec3::Y * -9.8 * t, DT);
            assert!(wrap(c.yaw - was).abs() < 0.02, "swung round on the way down");
            last = c.focus;
        }
        assert!(from.y - last.y > 40.0, "left behind at {last}");
        let mut quickest: f32 = 0.0;
        for _ in 0..300 {
            let was = c.yaw;
            c.trail(last, facing(1.2), Vec3::ZERO, DT);
            quickest = quickest.max(wrap(c.yaw - was).abs() / DT);
        }
        assert!(wrap(c.yaw - 1.2).abs() < 0.05 && quickest < 1.6, "round again gently: {quickest}");
    }
}
