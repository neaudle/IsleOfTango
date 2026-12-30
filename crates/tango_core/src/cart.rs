// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cart: an open box on two wheels, to go behind the rover. It is a body
//! of its own with weight and wheels, and whatever lies in it is as loose as
//! ever. What it weighs, how it swings on a bend and where it shoves on the way
//! down a hill come from that, and nothing here says what it is for.
//!
//! The rover carries a ball at its tail, and the cart has a cup at the end of
//! its bar. Back the one gently up to the other and they are joined. Let go of,
//! the cart puts its legs down, one at each end, and its brakes on. On the ball
//! the rover's handbrake works them.
//!
//! What lies in it is in `cargo/bed.rs`, and who gets in its way in
//! `people/cart.rs`.

use crate::cargo::{Solid, press, rover_contact, rover_points, rover_solids};
use crate::rover::{GRAVITY, Rover};
use crate::touch::{Tread, outside};
use crate::world::{Obstacle, Surface, World};
use glam::{Mat3, Quat, Vec2, Vec3, Vec3Swizzles};

/// Half the size of the box, outside: across, up and along, m. The way it
/// goes is -z, as for the rover.
pub const HALF: Vec3 = Vec3::new(0.285, 0.125, 0.43);
/// How thick its boards are, and how high the low one at the tail is, m. That
/// one keeps a second layer from sliding out on a hill, and no third.
pub const BOARD: f32 = 0.018;
pub const TAIL: f32 = 0.165;
/// How far down the solid part of the floor goes: thicker than it looks, so
/// that nothing dropped goes through it in one step.
const FLOOR: f32 = 0.08;
pub const RADIUS: f32 = 0.17;
/// Half the width of a tyre, and where the right wheel is: a little behind the
/// middle, so that it leans on its bar, and on the rover's back wheels.
pub const TYRE: f32 = 0.035;
pub const AXLE: Vec3 = Vec3::new(0.335, -0.135, 0.08);
/// The cup at the end of the bar, and the feet of its two legs: one under the
/// bar, and one at the tail, or a load would tip it up on a slope.
pub const CUP: Vec3 = Vec3::new(0.0, -0.12, -0.75);
pub const FEET: [Vec3; 2] = [Vec3::new(0.0, -0.3, -0.6), Vec3::new(0.0, -0.29, 0.4)];
/// How far behind the rover's body the ball is, and how high on it, m.
pub const BALL: Vec2 = Vec2::new(0.08, -0.02);

const MASS: f32 = 14.0;
/// Its tyres give, and that is all the springing it has, N/m and N s/m.
const TYRES: f32 = 20_000.0;
const TYRES_D: f32 = 330.0;
/// How far a tread bends before it slides, and over what way it forgets, m.
const BENDS: f32 = 0.025;
const RELAX: f32 = 0.1;
/// The box on the ground or against a wall.
const HARD: f32 = 16_000.0;
const HARD_D: f32 = 130.0;

/// The ball this near the cup drops into it, going no faster than this over
/// the ground, and they come together from this far off if it is asked for.
const CATCHES: f32 = 0.16;
const GENTLY: f32 = 6.0;
pub const REACH: f32 = 0.55;
/// Once let go of, the ball has to have been this far off to be caught again.
const CLEAR: f32 = 0.45;
/// It jumps off the ball at a pull of this much, N.
const JUMPS: f32 = 2600.0;
/// How far one may lean against the other before the coupling binds, radians,
/// and the most it twists with then, N m.
const BINDS: f32 = 0.75;
const WRENCH: f32 = 70.0;

/// Slower than this for so long it is standing.
const STILL: f32 = 0.012;
const SETTLED: f32 = 0.8;

#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Wheel {
    /// Turned so far, and turning at, radians and rad/s.
    pub angle: f32,
    pub spin: f32,
    /// What it bears, N, and how far its tyre is squashed, m.
    pub load: f32,
    pub squash: f32,
    /// What it stands on, if it stands on anything.
    pub on: Option<Surface>,
    bend: Vec2,
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Cart {
    /// The middle of the box.
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang: Vec3,
    pub wheels: [Wheel; 2],
    /// On the rover's ball.
    pub hitched: bool,
    /// Somebody has had it out. Until then what is in it has not been brought
    /// to anybody, wherever it happens to stand.
    pub taken: bool,
    /// Its brakes are on: always when it stands by itself, and on the ball
    /// while the rover's own lever is up.
    pub braked: bool,
    /// 0 with its legs down .. 1 with them folded away, for whoever draws it.
    pub folded: f32,
    /// The ball may be caught: it has been away since it was let go of.
    ready: bool,
    legs: [Vec3; 2],
    force: Vec3,
    torque: Vec3,
    /// What it pulls on the ball with, N.
    pull: Vec3,
    quiet: f32,
    asleep: bool,
    /// Seconds spent under water.
    sunk: f32,
}

/// Where the rover's ball is, in the world.
pub fn ball(rover: &Rover) -> Vec3 {
    let (o, h) = rover.spec.hull();
    rover.pos + rover.rot * (o + Vec3::new(0.0, BALL.y, h.z + BALL.x))
}

/// How much speed a push at `r` from the middle of something gives it there.
fn yields(mass: f32, inverse: Mat3, r: Vec3) -> Mat3 {
    let across = Mat3::from_cols(Vec3::new(0.0, r.z, -r.y), Vec3::new(-r.z, 0.0, r.x), Vec3::new(r.y, -r.x, 0.0));
    Mat3::from_diagonal(Vec3::splat(1.0 / mass)) - across * inverse * across
}

impl Cart {
    /// Stood on its wheels and its leg, its bar pointing along `heading`.
    pub fn parked(world: &World, at: Vec2, heading: f32) -> Cart {
        let n = world.normal(at.x, at.y);
        let rot = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(-heading);
        let pos = Vec3::new(at.x, world.footing(at.x, at.y).0, at.y) + n * (RADIUS - AXLE.y);
        Cart {
            pos,
            rot,
            vel: Vec3::ZERO,
            ang: Vec3::ZERO,
            wheels: Default::default(),
            hitched: false,
            taken: false,
            braked: true,
            folded: 0.0,
            ready: true,
            legs: [Vec3::ZERO; 2],
            force: Vec3::ZERO,
            torque: Vec3::ZERO,
            pull: Vec3::ZERO,
            quiet: 0.0,
            asleep: false,
            sunk: 0.0,
        }
    }

    /// Stood behind the rover and on its ball.
    pub fn behind(world: &World, rover: &Rover) -> Cart {
        let at = (ball(rover) + rover.rot * Vec3::Z * -CUP.z).xz();
        Cart { hitched: true, taken: true, braked: false, folded: 1.0, ..Cart::parked(world, at, rover.heading()) }
    }

    pub fn forward(&self) -> Vec3 {
        self.rot * Vec3::NEG_Z
    }
    pub fn point(&self, local: Vec3) -> Vec3 {
        self.pos + self.rot * local
    }
    pub fn point_vel(&self, p: Vec3) -> Vec3 {
        self.vel + self.ang.cross(p - self.pos)
    }
    /// Where the bar ends.
    pub fn cup(&self) -> Vec3 {
        self.point(CUP)
    }
    pub fn hub(&self, i: usize) -> Vec3 {
        self.point(AXLE * Vec3::new(if i == 0 { -1.0 } else { 1.0 }, 1.0, 1.0))
    }
    /// The middle of its floor.
    pub fn floor(&self) -> Vec3 {
        self.point(Vec3::Y * (BOARD - HALF.y))
    }
    /// Whether it has come to rest, and is being left as it is.
    pub fn at_rest(&self) -> bool {
        self.asleep
    }
    /// On its side or its back.
    pub fn over(&self) -> bool {
        (self.rot * Vec3::Y).y < 0.35
    }

    /// Whether something with its middle here is in it, or on what is.
    pub fn holds(&self, p: Vec3) -> bool {
        let q = self.rot.inverse() * (p - self.pos);
        q.x.abs() < HALF.x + 0.03 && (-HALF.y..HALF.y + 0.45).contains(&q.y) && (-HALF.z - 0.05..HALF.z + 0.3).contains(&q.z)
    }

    /// Something pushes on it at `p`.
    pub fn shove(&mut self, p: Vec3, force: Vec3) {
        self.force += force;
        self.torque += (p - self.pos).cross(force);
    }

    pub(crate) fn wake(&mut self) {
        (self.asleep, self.quiet) = (false, 0.0);
    }

    fn inertia(&self) -> Vec3 {
        // The weight is in the boards and the wheels, out at the edges.
        let (w, h, l) = (0.62, 0.3, 1.05);
        MASS / 12.0 * Vec3::new(h * h + l * l, w * w + l * l, w * w + h * h) * 1.3
    }

    fn inverse_inertia(&self) -> Mat3 {
        let m = Mat3::from_quat(self.rot);
        m * Mat3::from_diagonal(self.inertia().recip()) * m.transpose()
    }

    /// What a loose thing can lie on or lean against: the floor, the two
    /// sides, the front and the low board at the tail.
    pub(crate) fn solids(&self) -> [Solid; 5] {
        let solid = |c: Vec3, half: Vec3, rail| Solid { centre: self.point(c), rot: self.rot, half, rail };
        let t = BOARD * 0.5;
        let floor = BOARD - HALF.y;
        let tail = (TAIL + BOARD) * 0.5;
        [
            solid(Vec3::Y * (floor - FLOOR * 0.5), Vec3::new(HALF.x, FLOOR * 0.5, HALF.z), None),
            solid(Vec3::X * (t - HALF.x), Vec3::new(t, HALF.y, HALF.z), Some(0)),
            solid(Vec3::X * (HALF.x - t), Vec3::new(t, HALF.y, HALF.z), Some(0)),
            solid(Vec3::Z * (t - HALF.z), Vec3::new(HALF.x, HALF.y, t), Some(2)),
            solid(Vec3::new(0.0, tail - HALF.y, HALF.z - t), Vec3::new(HALF.x, tail, t), Some(2)),
        ]
    }

    /// The points of it that can knock into something: round the rim, round
    /// the floor, and the end of the bar.
    pub(crate) fn points(&self) -> [Vec3; 21] {
        let mut all = [CUP; 21];
        let inset = BOARD * 0.5;
        let low = TAIL + BOARD - HALF.y;
        for (k, z) in [-1.0, -0.33, 0.33, 1.0].into_iter().enumerate() {
            for (j, x) in [-1.0, 1.0].into_iter().enumerate() {
                all[k * 2 + j] = Vec3::new(x * (HALF.x - inset), HALF.y, z * (HALF.z - inset));
                all[8 + k * 2 + j] = Vec3::new(x, -1.0, z) * HALF;
            }
        }
        for (k, x) in [-0.4, 0.4].into_iter().enumerate() {
            all[16 + k * 2] = Vec3::new(x * HALF.x, HALF.y, inset - HALF.z);
            all[17 + k * 2] = Vec3::new(x * HALF.x, low, HALF.z - inset);
        }
        all
    }

    /// On to the ball, if it is near enough.
    pub fn hitch(&mut self, rover: &Rover) -> bool {
        let ball = ball(rover);
        let near = self.cup().distance(ball) < REACH && rover.point_vel(ball).distance(self.vel) < GENTLY;
        // Nose to nose the bar would have to go through the rover.
        if !self.hitched && near && self.forward().dot(rover.forward()) > -0.2 && !rover.tipped() {
            (self.hitched, self.taken) = (true, true);
            self.wake();
        }
        self.hitched
    }

    pub fn let_go(&mut self) {
        if self.hitched {
            (self.hitched, self.ready, self.pull, self.legs) = (false, false, Vec3::ZERO, [Vec3::ZERO; 2]);
            for w in &mut self.wheels {
                w.bend = Vec2::ZERO;
            }
            self.wake();
        }
    }

    /// Everything but what lies in it, for one step. What it does to the rover
    /// is handed to the rover, so this comes before the rover moves. `lever` is
    /// the rover's handbrake, which works the cart's brakes as well.
    pub fn step(&mut self, world: &World, rover: &mut Rover, lever: bool, wet: f32, dt: f32) {
        let fold = if self.hitched { 1.0 } else { 0.0 };
        self.folded += (fold - self.folded).clamp(-3.5 * dt, 3.5 * dt);
        let gap = self.cup().distance(ball(rover));
        self.ready |= gap > CLEAR;
        if self.ready && gap < CATCHES {
            self.hitch(rover);
        }
        let braked = lever || !self.hitched;
        if braked != self.braked {
            self.braked = braked;
            self.wake();
        }
        if self.rests(rover, dt) {
            return;
        }
        self.force += Vec3::NEG_Y * MASS * GRAVITY;
        let near: Vec<_> = world.solids_near(self.pos.x, self.pos.z).filter(|ob| ob.to_local(self.pos).abs().cmple(ob.half * 1.1 + Vec3::splat(1.0)).all()).collect();
        for i in 0..2 {
            self.roll(i, world, &near, wet, dt);
        }
        self.scrape(world, &near, dt);
        if self.pos.distance(rover.pos) < 1.9 {
            self.bump(rover);
        }
        if self.hitched {
            self.haul(rover, dt);
        }
        self.integrate(dt);
        let deep = world.water_level(self.pos.x, self.pos.z) > self.pos.y + 0.3;
        self.sunk = if deep && !self.hitched { self.sunk + dt } else { 0.0 };
    }

    /// Gone under for good, or somewhere there is no telling.
    pub(crate) fn lost(&self) -> bool {
        self.sunk > 8.0 || !(self.pos.is_finite() && self.vel.is_finite() && self.rot.is_finite())
    }

    /// Whether it can be left as it is for this step.
    fn rests(&mut self, rover: &mut Rover, dt: f32) -> bool {
        let moving = self.vel.length_squared().max(self.ang.length_squared()) > STILL * STILL;
        // One on the ball is only as still as what it hangs on.
        let disturbed = if self.hitched { !rover.at_rest() } else { rover.vel.length() > 0.02 && self.pos.distance(rover.pos) < 2.2 };
        if self.asleep && disturbed {
            self.wake();
        }
        // What it leans on the ball with has to have been the same for a while
        // before the rover drops off, so on the ball it does not wait again.
        self.quiet = if moving { 0.0 } else { self.quiet + dt };
        self.asleep |= self.quiet > SETTLED && !disturbed;
        if self.asleep {
            (self.vel, self.ang, self.force, self.torque) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
            if self.hitched {
                rover.shove(ball(rover), self.pull);
            }
        }
        self.asleep
    }

    /// One wheel: its tyre, the ground and what stands there.
    fn roll(&mut self, i: usize, world: &World, near: &[&Obstacle], wet: f32, dt: f32) {
        let mut w = self.wheels[i];
        let hub = self.hub(i);
        let tread = Tread { radius: RADIUS, half: TYRE, axle: self.rot * Vec3::X };
        // How far in, which way out, and what of.
        let (hard, surface, _) = world.footing(hub.x, hub.z);
        let n = world.normal(hub.x, hub.z);
        let mut met: Vec<(f32, Vec3, Surface)> = vec![(tread.reach(n) - (hub.y - hard) * n.y, n, surface)];
        met.extend(near.iter().map(|ob| {
            let (gap, n) = tread.gap(ob, hub);
            (-gap, n, Surface::Deck)
        }));
        (w.load, w.squash, w.on) = (0.0, 0.0, None);
        let mut up = Vec3::Y;
        for (depth, n, surface) in met {
            if depth <= 0.0 {
                continue;
            }
            let p = hub - n * (tread.reach(n) - depth);
            let load = (TYRES * depth.min(0.06) - TYRES_D * self.point_vel(p).dot(n)).clamp(0.0, 4000.0);
            self.shove(p, n * load);
            if w.on.is_none() || load > w.load {
                (w.load, w.squash, w.on, up) = (load, depth, Some(surface), n);
            }
        }
        if let Some(surface) = w.on {
            let along = (self.forward() - up * self.forward().dot(up)).normalize_or_zero();
            let across = along.cross(up);
            let p = hub - up * RADIUS;
            let v = self.point_vel(p);
            let v = Vec2::new(v.dot(along), v.dot(across));
            let (slick, heavy) = surface.wet();
            let limit = w.load * surface.grip() * (1.0 - slick * wet);
            // With its brakes on a tread does not forget.
            let (held, forgets) = if self.braked { (1.0, 0.0) } else { (0.0, v.x.abs() * dt / RELAX) };
            w.bend = ((w.bend + v * Vec2::new(held, 1.0) * dt) / (1.0 + forgets) * Vec2::new(held, 1.0)).clamp_length_max(BENDS);
            let damp = 0.7 * (limit / BENDS * MASS * 0.5).sqrt().min(400.0);
            let eased = Vec2::new(held, if self.braked { 1.0 } else { 1.0 / (1.0 + v.x.abs() / 0.8) });
            let mut f = (-w.bend * (limit / BENDS) - v * eased * damp).clamp_length_max(limit);
            // Soft ground has to be pushed aside.
            f.x -= w.load * surface.rolling() * (1.0 + heavy * wet) * 0.8 * (v.x / 0.25).clamp(-1.0, 1.0);
            self.shove(p, along * f.x + across * f.y);
            w.spin = if self.braked { 0.0 } else { v.x / RADIUS };
        } else {
            w.bend = Vec2::ZERO;
            w.spin *= 1.0 - 0.4 * dt;
        }
        w.angle = (w.angle + w.spin * dt) % std::f32::consts::TAU;
        self.wheels[i] = w;
    }

    /// The box, the bar and the leg on the ground, in the water and against
    /// whatever stands about.
    fn scrape(&mut self, world: &World, near: &[&Obstacle], dt: f32) {
        for local in self.points() {
            let p = self.point(local);
            let v = self.point_vel(p);
            let ground = world.ground(p.x, p.z);
            let depth = ground.hard - p.y;
            if depth > 0.0 {
                let f = press(HARD, HARD_D, ground.surface.grip() * 0.8, depth, world.normal(p.x, p.z), v, 3000.0, None);
                self.shove(p, f);
            }
            if let Some(level) = ground.water.filter(|_| local.y == -HALF.y) {
                // Wood floats, but does not carry much besides itself.
                let under = ((level - p.y) / 0.2).clamp(0.0, 1.0);
                self.shove(p, Vec3::Y * (MASS * GRAVITY * 1.5 / 8.0 * under) - (v - world.current(p.x, p.z)) * (5.0 * under));
            }
            for ob in near {
                let (gap, n) = outside(ob, p);
                if gap < 0.0 {
                    self.shove(p, press(HARD, HARD_D, 0.4, -gap, n, v, 3000.0, None));
                }
            }
        }
        // A post goes in between one of those points and the next.
        for ob in near.iter().filter(|ob| ob.half.x.max(ob.half.z) < HALF.x && ob.half.y > 2.0 * ob.half.x) {
            let level = self.pos.y.clamp(ob.centre.y - ob.half.y, ob.centre.y + ob.half.y);
            let q = self.rot.inverse() * (Vec3::new(ob.centre.x, level, ob.centre.z) - self.pos);
            let room = HALF + Vec3::new(ob.half.x, 0.0, ob.half.x) - q.abs();
            if room.min_element() > 0.0 {
                let (n, depth) = if room.x < room.z { (Vec3::X * -q.x.signum(), room.x) } else { (Vec3::Z * -q.z.signum(), room.z) };
                let p = self.point(q.clamp(-HALF, HALF));
                self.shove(p, press(HARD, HARD_D, 0.4, depth, self.rot * n, self.point_vel(p), 3000.0, None));
            }
        }
        if !self.hitched {
            for (k, foot) in FEET.into_iter().enumerate() {
                let p = self.point(foot);
                let depth = world.footing(p.x, p.z).0 - p.y;
                let mut leg = self.legs[k];
                if depth > 0.0 {
                    let f = press(HARD, HARD_D, 0.8, depth, world.normal(p.x, p.z), self.point_vel(p), 2000.0, Some((&mut leg, 9000.0, dt)));
                    self.shove(p, f);
                } else {
                    leg = Vec3::ZERO;
                }
                self.legs[k] = leg;
            }
        }
    }

    /// Against the rover itself: folded up on a tight turn, or standing in its way.
    fn bump(&mut self, rover: &mut Rover) {
        let mut met: Vec<(Vec3, Vec3, f32)> = Vec::new();
        for solid in self.solids() {
            for (at, local) in rover_points(rover).into_iter().enumerate() {
                met.extend(rover_contact(rover, at, local, &solid).map(|(p, n, depth)| (p, -n, depth)));
            }
        }
        let body = rover_solids(rover)[0];
        for local in self.points().into_iter().filter(|p| *p != CUP) {
            let p = self.point(local);
            met.extend(body.hit(p, 0.0, self.pos).map(|(n, depth)| (p, n, depth)));
        }
        let share = 1.0 / (met.len().max(1) as f32).sqrt();
        for (p, n, depth) in met {
            let rel = self.point_vel(p) - rover.point_vel(p);
            let f = press(HARD * share, HARD_D * share, 0.4, depth, n, rel, 2500.0, None);
            self.shove(p, f);
            rover.shove(p, -f);
        }
    }

    /// Cup on ball. The two are brought to go the same way there, whatever each
    /// of them weighs and however it lies.
    fn haul(&mut self, rover: &mut Rover, dt: f32) {
        let (cup, ball) = (self.cup(), ball(rover));
        let inverse = self.inverse_inertia();
        let frame = Mat3::from_quat(rover.rot);
        let theirs = frame * Mat3::from_diagonal(rover.spec.inertia().recip()) * frame.transpose();
        let r = cup - self.pos;
        let give = yields(MASS, inverse, r) + yields(rover.spec.mass, theirs, ball - rover.centre_of_mass());
        // What the load, the hill and the ground are about to do to it as well.
        let coming = (self.force / MASS + (inverse * self.torque).cross(r)) * dt;
        let slip = self.point_vel(cup) + coming - rover.point_vel(ball);
        let off = (cup - ball).clamp_length_max(0.05);
        let f = give.inverse() * (-(slip * 0.4 + off * (0.045 / dt)) / dt);
        // The clap of the two coming together does not throw it off again.
        let fresh = self.folded < 1.0;
        if !f.is_finite() || (f.length() > JUMPS && !fresh) {
            return self.let_go();
        }
        let f = f.clamp_length_max(JUMPS);
        self.shove(cup, f);
        rover.shove(ball, -f);
        self.pull = -f;
        // The coupling only leans so far. One that goes over takes the other
        // with it, or is held up by it.
        let (lean, up) = (self.rot * Vec3::Y, rover.up());
        let over = lean.angle_between(up) - BINDS;
        if over > 0.0 {
            let axis = lean.cross(up).normalize_or(self.rot * Vec3::Z);
            let turning = (self.ang - rover.ang).dot(axis);
            let twist = axis * (over * 260.0 - turning * 6.0).clamp(0.0, WRENCH);
            self.torque += twist;
            rover.twist -= twist;
        }
    }

    fn integrate(&mut self, dt: f32) {
        self.force -= self.vel * self.vel.length() * 0.1;
        self.vel += self.force / MASS * dt;
        self.ang += self.inverse_inertia() * self.torque * dt;
        self.ang = (self.ang * (1.0 - 0.35 * dt)).clamp_length_max(25.0);
        self.pos += self.vel * dt;
        let spin = self.ang.length();
        if spin > 1e-6 {
            self.rot = (Quat::from_axis_angle(self.ang / spin, spin * dt) * self.rot).normalize();
        }
        (self.force, self.torque) = (Vec3::ZERO, Vec3::ZERO);
    }
}
