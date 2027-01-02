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
    /// How far it has gone up for want of room to stand back, 0 to 1.
    perch: f32,
    /// The way it looks, and how fast that is coming round, radians and rad/s.
    pub yaw: f32,
    turning: f32,
    /// How fast the rover is turning, with the little corrections left out, rad/s.
    bend: f32,
    pub focus: Vec3,
    /// How fast the road is climbing, with the bumps left out, m/s.
    climb: f32,
    /// The nose last frame, radians.
    nose: f32,
    /// How far up it has gone to see over the ground, m.
    lift: f32,
    /// How much further back it is for what is in tow, m.
    tow: f32,
}

/// The lowest the camera goes round to, radians.
const LEVEL: f32 = -0.25;
/// How far up it stands with the road level, radians.
const PITCH: f32 = 0.3;
/// How far beyond the rover it looks, m, and between which tilts (radians) that goes to nothing.
const PAST: f32 = 0.9;
const DOWN: (f32, f32) = (0.6, 1.0);
/// Even coming out of a spin, limit the pan to this many rad/s.
const MAX_PAN: f32 = 1.125;
/// It goes by the nose below the first of these speeds and by the way the
/// rover is going above the second, m/s.
const COURSE: (f32, f32) = (1.0, 3.5);
/// As the nose sweeps this fast (rad/s) it is spinning, and the view stays put.
const SPINS: (f32, f32) = (1.5, 3.2);
/// The length of the trailer and its bar, and the room somebody sat on it needs, m.
const TOWING: (f32, f32) = (1.2, 1.5);
/// How far behind its origin a rover with one frame ends: anything longer is stood back from, m.
const STOCK_TAIL: f32 = 0.36;
/// The furthest a bump or a drop leaves it above or below the rover, m.
const TRAILS: f32 = 0.9;
/// How far ahead it looks for walls, s.
const SOON: f32 = 0.35;
/// However near a wall has it stand, it is this far over the rover, m.
const OVER: f32 = 0.75;
/// Nearer than the first of these, m, the rover would be out of the bottom of the
/// picture. It goes up by the second to look down on it.
const PERCH: (f32, f32) = (1.3, 1.2);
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
            distance: 2.2,
            extension: 1.0,
            perch: 0.0,
            yaw: 0.0,
            turning: 0.0,
            bend: 0.0,
            focus: Vec3::ZERO,
            climb: 0.0,
            nose: 0.0,
            lift: 0.0,
            tow: 0.0,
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
        (self.focus, self.yaw, self.nose) = (at + Vec3::Y * 0.28, heading, heading);
        (self.turning, self.bend, self.climb, self.lift) = (0.0, 0.0, 0.0, 0.0);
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
        // Turned round on the platform, the rover goes by the view and not the view by the rover.
        if game.on_the_fling() && matches!(game.arm.chompy.task, crate::chompy::Task::Tug(_)) {
            (self.nose, self.turning, self.bend) = (bearing(facing * Vec3::NEG_Z), 0.0, 0.0);
            return self.keep_up(at, game.rover.vel, dt);
        }
        self.trail(at, facing, game.rover.vel, dt);
    }

    fn trail(&mut self, at: Vec3, facing: Quat, vel: Vec3, dt: f32) {
        let nose = bearing(facing * Vec3::NEG_Z);
        if self.focus.distance(at) > 5.0 {
            // Set down somewhere else: be behind it already.
            self.settle(at, nose);
        }
        if self.held {
            // Follow the rover's position, but leave the entire pan to the player.
            // Track the nose so the turn during the glance isn't a spin on release.
            (self.nose, self.turning, self.bend) = (nose, 0.0, 0.0);
            return self.keep_up(at, vel, dt);
        }
        if self.orbit.x != 0.0 && vel.length() > 0.8 {
            // Start the usual damped pan from the direction actually on screen.
            self.yaw = wrap(self.yaw + self.orbit.x);
            self.orbit.x = 0.0;
        }
        let round = if dt > 0.0 { wrap(nose - self.nose) / dt } else { 0.0 };
        self.nose = nose;
        // How far its nose can be believed: not at all once it spins or tumbles.
        let sure = smooth((0.55, 0.85), (facing * Vec3::Y).y) * (1.0 - smooth(SPINS, round.abs()));
        // Backing up, it still looks over the bonnet. Going sideways is neither
        // the one nor the other, and it looks along the nose.
        let mut slide = wrap(bearing(vel) - nose);
        if slide.abs() > PI / 2.0 {
            slide = wrap(slide + PI);
        }
        let want = nose + slide * slide.cos() * smooth(COURSE, vel.xz().length());
        // In short steps, so a slow frame does not make it swing wider.
        let steps = (dt * 60.0).ceil().max(1.0);
        for _ in 0..steps as usize {
            let dt = dt / steps;
            // Round with the rover once it keeps turning and no longer than it
            // does, and closing on what is left.
            self.bend += (round * sure - self.bend) * (1.0 - (-3.0 * dt).exp());
            let with = if self.bend * round > 0.0 { self.bend.abs().min(round.abs()).copysign(round) } else { 0.0 };
            let pan = (2.0 * wrap(want - self.yaw) + with).clamp(-MAX_PAN, MAX_PAN) * sure;
            self.turning += (pan - self.turning) * (1.0 - (-8.0 * dt).exp());
            self.yaw = wrap(self.yaw + self.turning * dt);
        }
        self.keep_up(at, vel, dt);
    }

    fn keep_up(&mut self, at: Vec3, vel: Vec3, dt: f32) {
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        self.climb += (vel.y - self.climb) * ease(2.0);
        // On a steady hill it would be this far behind, so it aims that far on.
        let (rise, sight) = (6.0, at.y + 0.28);
        let y = self.focus.y + (sight + self.climb / rise - self.focus.y) * ease(rise);
        // Along the ground it is never behind at all. However fast the rover
        // falls, it stays in the picture.
        self.focus = Vec3::new(at.x, y.clamp(sight - TRAILS, sight + TRAILS), at.z);
    }

    /// Where it stands this frame, and what it looks at.
    pub fn view(&mut self, game: &Game, dt: f32) -> (Vec3, Vec3) {
        let world = &game.world;
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        // Back far enough to have what is in tow in front of it too.
        let hitched = game.trailer.as_ref().is_some_and(|t| t.hitched);
        let sat = game.people.iter().any(|p| p.doing == Doing::Riding && p.lift().is_some());
        let tow = (game.rover.spec.tail() - STOCK_TAIL) + if hitched { TOWING.0 } else { 0.0 } + if sat { TOWING.1 } else { 0.0 };
        self.tow += (tow - self.tow) * ease(1.6);

        let away = |yaw: f32| Vec3::new(-yaw.sin(), 0.0, yaw.cos());
        let yaw = self.yaw + self.orbit.x;
        let pitch = (PITCH + self.orbit.y).clamp(0.05, 1.45);
        let (pivot, back) = (self.focus, away(yaw));
        let (run, slope) = ((self.distance + self.tow) * pitch.cos(), pitch.tan());
        // No further than whatever it is about to run into.
        let ahead = game.rover.vel * SOON;
        let ahead = ahead * room(world, (pivot, ahead.normalize_or_zero()), 0.0, ahead.length().max(0.01));
        let soon = (pivot + ahead, away(yaw + self.turning * SOON));
        let reach = self.reach(world, (pivot, back), soon, slope, run, dt);
        // Slowly: brushing past a corner it only slides in and out. Turned well
        // down it is near by choice, and has lost no room.
        self.perch += (smooth((0.0, 1.0), PERCH.0.min(run) - reach) - self.perch) * ease(1.5);
        let mut eye = pivot + back * reach + Vec3::Y * ((reach * slope).max(OVER.min(run * slope)) + PERCH.1 * self.perch);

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
        let lift = self.lift.max(least);
        eye.y += lift;
        // The way it would look at a point a little past the rover with room to stand
        // back, so a wall brings it nearer and does not tip the horizon.
        // Turned well down it is the rover itself, and what is on the rack.
        let past = PAST * (1.0 - smooth(DOWN, pitch));
        let look = eye - back * (run + past) + Vec3::Y * (0.1 - run * slope - lift);
        (eye, look.lerp(pivot - back * 0.5, self.perch))
    }

    /// Stand back from here this way, as far as there is room for. `soon` is
    /// where that will be from in a moment, so that it has begun to come in
    /// by the time there is a wall in the way. A corner that gets there first
    /// is gone past in a blink, which is easier on the eyes than a jump.
    fn reach(&mut self, world: &World, now: (Vec3, Vec3), soon: (Vec3, Vec3), slope: f32, run: f32, dt: f32) -> f32 {
        let limit = room(world, now, slope, run).min(room(world, soon, slope, run));
        let rate = if limit < self.extension { 9.0 } else { 2.5 };
        self.extension += (limit - self.extension) * (1.0 - (-rate * dt).exp());
        self.extension * run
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
    let low = |o: &&Obstacle| matches!(o.look, Look::Porch | Look::Bench | Look::Tank | Look::Woodpile | Look::Workbench | Look::Furniture | Look::Willow | Look::Salmonberry | Look::Rock) && !walls_off(o);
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
        assert!((0.5..0.8).contains(&(c.yaw + c.orbit.x)));
    }

    #[test]
    fn manual_pan_owns_the_bend_until_release() {
        for fps in [24, 60, 144] {
            let dt = 1.0 / fps as f32;
            let mut c = settled();
            let mut at = FROM;
            let mut angle = PI - 0.7;
            c.settle(at, angle);
            let mut step = |c: &mut Chase, angle: f32| {
                let vel = facing(angle) * Vec3::NEG_Z * 6.0;
                at += vel * dt;
                c.trail(at, facing(angle), vel, dt);
                assert_eq!(c.focus.xz(), at.xz());
            };
            for _ in 0..fps {
                angle += 0.6 * dt;
                step(&mut c, angle);
            }
            assert!(c.turning > 0.4);
            for pixels in [-1.0, 0.0, 0.5, 0.0] {
                for _ in 0..fps / 4 {
                    let before = c.yaw + c.orbit.x;
                    c.adjust(true, Vec2::new(pixels, 0.0), 0.0);
                    angle += 0.6 * dt;
                    step(&mut c, angle);
                    assert!(wrap(c.yaw + c.orbit.x - before - pixels * 0.005).abs() < 1e-5);
                }
            }
            c.adjust(false, Vec2::ZERO, 0.0);
            for frame in 0..3 * fps {
                let before = c.yaw + c.orbit.x;
                step(&mut c, angle);
                let speed = wrap(c.yaw + c.orbit.x - before).abs() / dt;
                assert!(speed <= MAX_PAN + 1e-4);
                if frame == 0 {
                    assert!(speed < 0.3);
                }
            }
            assert!(wrap(c.yaw + c.orbit.x - angle).abs() < 0.01);
        }
    }

    #[test]
    fn rotated_wall_between_rover_and_lens_then_clear_road() {
        let mut w = World::bench(Surface::Grass, 0.0, 0.0);
        let p = Vec3::new(1000.0, 50.6, 1000.0);
        w.add_obstacle(Obstacle {
            building: None,
            look: Look::House, centre: p + Vec3::Z * 2.0,
            half: Vec3::new(3.0, 2.0, 1.0), yaw: 0.3, tint: 0,
        });
        let mut c = Chase::default();
        let mut look = |back: Vec3, frames: usize| {
            (0..frames).map(|_| c.reach(&w, (p, back), (p, back), 0.3, 9.0, DT)).last().unwrap()
        };
        let first = look(Vec3::Z, 1);
        assert!((first - look(Vec3::Z, 1)).abs() < 1.5, "it comes in, and does not jump");
        assert!(look(Vec3::Z, 240) < 0.95);
        assert!(look(-Vec3::Z, 1) < 2.0, "it takes its time going back");
        assert!((look(-Vec3::Z, 240) - 9.0).abs() < 0.05);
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

    /// Round and round on the spot with its foot down: the view lets it get on with it.
    #[test]
    fn a_tight_circle_is_not_followed() {
        let mut c = settled();
        for n in 0..720 {
            let a = 3.0 * n as f32 * DT;
            c.trail(FROM + Vec3::new(1.0 - a.cos(), 0.0, -a.sin()), facing(a), facing(a) * Vec3::NEG_Z * 3.0, DT);
            assert!(c.yaw.abs() < 0.1, "going round with it, {} rad", c.yaw);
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

    /// End over end down a hill, bouncing: the view does not swing round with
    /// the nose, keeps it in the picture, and is behind it again afterwards.
    #[test]
    fn a_tumble_does_not_shake_the_view() {
        let mut c = settled();
        let (mut swung, mut last) = (0.0, FROM);
        for n in 0..180 {
            let t = n as f32 * DT;
            let over = Quat::from_rotation_x(-7.0 * t) * Quat::from_rotation_z(2.0 * t);
            let at = FROM + Vec3::NEG_Z * 4.0 * t + Vec3::Y * (0.5 * (t * 9.0).sin().abs() - t);
            let was = c.yaw;
            c.trail(at, over, Vec3::new(0.0, -1.0, -4.0), DT);
            swung += wrap(c.yaw - was).abs();
            last = at;
            assert!(c.focus.distance(at) < 1.6, "still in the picture");
        }
        assert!(swung < 0.25, "swung {swung} rad");
        let mut quickest: f32 = 0.0;
        for _ in 0..300 {
            let was = c.yaw;
            c.trail(last, facing(1.2), Vec3::ZERO, DT);
            quickest = quickest.max(wrap(c.yaw - was).abs() / DT);
        }
        assert!(wrap(c.yaw - 1.2).abs() < 0.05 && quickest < 1.6, "round again gently: {quickest}");
    }
}
