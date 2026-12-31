// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trailer: a second set of driven wheels with a bed on top, for the
//! rover to put on behind. It is another `Rover` chassis with a spec of its
//! own, so it has the same springs, tyres, motor, brakes and bed as any, and
//! nothing here drives, holds up or loads anything. What is here is the
//! coupling between the two, and what goes down the cable that comes with it:
//! the pedal, the handbrake, and which way its front pair should point.
//!
//! With it on there are eight wheels pushing, so the pair climbs and pulls
//! better than the rover alone, even with nothing in the bed. What it costs is
//! length, and a weight behind that has ideas of its own on a slippery bend.
//!
//! The coupling turns freely as far as there is room to. It gives a little in
//! roll and then stiffens, so either of the two can hold the other up, or
//! heave it back onto its wheels. The bar slides: out for the road, and in
//! when they stand still in line, until the bed is in Chompy's reach.

use crate::cargo::{Item, press, rover_contact, rover_points, rover_solids};
use crate::people::undercarriage;
use crate::rover::{Controls, Rover, RoverSpec, WheelSpec};
use crate::world::World;
use glam::{Mat3, Quat, Vec2, Vec3, Vec3Swizzles};

/// How far behind the rover's body the ball is, and how high on it, m.
pub const BALL: Vec2 = Vec2::new(0.08, -0.115);
/// How high the cup is on the trailer, and how far out in front of its nose
/// with the bar in and with it out, m. In, most of the bar is under the bed.
pub const CUP: f32 = -0.14;
pub const IN: f32 = -0.05;
pub const OUT: f32 = 0.32;
/// How fast the bar goes in and out, m/s, after standing for so long, s.
const DRAWS: f32 = 0.35;
const PAYS_OUT: f32 = 1.0;
/// How fast the cup and the ball are brought together, m/s, and how much play
/// there is between them, m. Out on the island a place is only known to a
/// quarter of a millimetre, and drawing them closer than that strains at the
/// tyres for ever without moving anything.
const CLOSES: f32 = 1.2;
const PLAY: f32 = 0.001;
const SETTLES: f32 = 0.45;
/// Straighter than this there is room for the bar to go in, radians.
const IN_LINE: f32 = 0.12;

/// The ball this near the cup drops into it, going no faster than this over
/// the ground, and they come together from this far off if it is asked for.
const CATCHES: f32 = 0.17;
const GENTLY: f32 = 6.0;
pub const REACH: f32 = 0.55;
/// Once let go of, the ball has to have been this far off to be caught again.
const CLEAR: f32 = 0.45;
/// It comes off the ball at a pull of this much, kept up for a moment, N and s.
const JUMPS: f32 = 3200.0;
const MOMENT: f32 = 0.03;

/// How far the pair can fold at the coupling with the bar out, sideways and
/// over a crest, and how far one leans before the other feels it, radians.
const FOLDS: f32 = 0.82;
const CRESTS: f32 = 0.75;
const LEANS: f32 = 0.2;
/// How far it is folded to back round a bend with the wheel hard over,
/// radians, and how closely the front wheels mind that, per metre.
const BACKS: f32 = 0.6;
const MINDS: f32 = 2.5;
/// Folded this much further than the bend being steered would have it, it stops
/// pushing, and beyond that it drags with up to so much of its brakes until the
/// rover has pulled it straight. Pushing all the while, it would shove the
/// rover's tail round and keep the two of them going in a circle, radians.
const STRAY: f32 = 0.09;
/// and how much further than that it may be at a crawl.
const CRAWLS: f32 = 0.3;
const DRAGS: f32 = 0.5;
/// And its front pair turns in after the rover by this much more for every radian of it.
const COMES_IN: f32 = 1.2;
/// The most it can hold any of that with, and what it rubs with so that the
/// tail does not wag, N m.
const STOPS: f32 = 160.0;
const HOLDS_UP: f32 = 65.0;
const RUBS: f32 = 5.0;

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Trailer {
    pub body: Rover,
    /// On the rover's ball, and on its cable.
    pub hitched: bool,
    /// Somebody has had it out. Until then what is in it has not been brought
    /// to anybody, wherever it happens to stand.
    pub taken: bool,
    /// How far out the bar is.
    pub bar: f32,
    /// The ball may be caught: it has been away since it was let go of.
    ready: bool,
    /// How hard it has been pulling lately, N.
    strain: f32,
    /// How long they have stood still in line, s.
    still: f32,
}

/// Four fat driven tyres close together under a deep bed. The front pair steers.
pub fn spec() -> RoverSpec {
    let wheel = |x: f32, z: f32| WheelSpec { attach: Vec3::new(x, 0.0, z), steers: z < 0.0 };
    RoverSpec {
        mass: 22.0,
        balance: Vec3::new(0.0, -0.06, 0.0),
        body_half: Vec3::new(0.225, 0.085, 0.36),
        // Far enough apart for a full load not to sit it down on its tail.
        wheels: [wheel(-0.3, -0.2), wheel(0.3, -0.2), wheel(-0.3, 0.24), wheel(0.3, 0.24)],
        wheel_radius: 0.15,
        tyre_half: 0.07,
        spring: 2700.0,
        bump: 98.0,
        rebound: 155.0,
        sway_bar: 700.0,
        pull: 230.0,
        power: 1100.0,
        top: 15.0,
        top_reverse: 5.0,
        front_share: 0.5,
        vectors: 0.0,
        loose: 1.5,
        lock: 0.5,
        bed_front: 0.0,
        rails: 0.15,
        ..RoverSpec::runabout()
    }
}

/// Where the rover's ball is, in the world.
pub fn ball(rover: &Rover) -> Vec3 {
    let (o, h) = rover.spec.hull();
    rover.pos + rover.rot * (o + Vec3::new(0.0, BALL.y, h.z + BALL.x))
}

/// How much speed a push at `r` from the balance point of something gives it there.
fn yields(it: &Rover, r: Vec3) -> Mat3 {
    let across = Mat3::from_cols(Vec3::new(0.0, r.z, -r.y), Vec3::new(-r.z, 0.0, r.x), Vec3::new(r.y, -r.x, 0.0));
    let turned = Mat3::from_cols(it.turned_by(across.x_axis), it.turned_by(across.y_axis), it.turned_by(across.z_axis));
    Mat3::from_diagonal(Vec3::splat(1.0 / it.spec.mass)) - across * turned
}

/// Change how fast one turns next to the other about `axis` by this much, and
/// by no more than a twist of `most` could in a step.
fn turn(a: &mut Rover, b: &mut Rover, axis: Vec3, by: f32, most: f32, dt: f32) {
    let gives = axis.dot(a.turned_by(axis)) + axis.dot(b.turned_by(axis));
    let twist = axis * (by / gives).clamp(-most * dt, most * dt);
    a.spin_up(twist);
    b.spin_up(-twist);
}

/// Something it may only go so far with: pushed back once it is past there,
/// and otherwise left alone.
fn stop(a: &mut Rover, b: &mut Rover, axis: Vec3, (at, room): (f32, f32), most: f32, dt: f32) {
    let over = at - at.clamp(-room, room);
    let by = -(over * 8.0).clamp(-3.0, 3.0) - (a.ang - b.ang).dot(axis);
    if by * over < 0.0 {
        turn(a, b, axis, by * 0.4, most, dt);
    }
}

impl Trailer {
    /// Standing by itself, its bar pointing along `heading`.
    pub fn parked(world: &World, at: Vec2, heading: f32) -> Trailer {
        let body = Rover::parked(spec(), world, at, heading);
        Trailer { body, hitched: false, taken: false, bar: OUT, ready: true, strain: 0.0, still: 0.0 }
    }

    /// Standing behind the rover and on its ball.
    pub fn behind(world: &World, rover: &Rover) -> Trailer {
        let back = OUT + spec().body_half.z;
        let at = (ball(rover) + rover.rot * Vec3::Z * back).xz();
        Trailer { hitched: true, taken: true, ..Trailer::parked(world, at, rover.heading()) }
    }

    /// Where the bar ends.
    pub fn cup(&self) -> Vec3 {
        self.body.pos + self.body.rot * Vec3::new(0.0, CUP, -self.body.spec.body_half.z - self.bar)
    }

    /// Whether something with its middle here is on it, or on what is.
    pub fn holds(&self, p: Vec3) -> bool {
        self.body.spec.over_lid(self.body.rot.inverse() * (p - self.body.pos))
    }

    /// How far something over the bed is from being up clear of its sides, m.
    pub(crate) fn boxes_in(&self, it: &Item) -> f32 {
        let (spec, back) = (&self.body.spec, self.body.rot.inverse());
        let at = back * (it.pos - self.body.pos);
        let low = at.y - (Mat3::from_quat(back * it.rot).abs() * it.half).y;
        let top = spec.body_offset.y + spec.body_half.y + spec.rails + 0.015;
        if spec.over_lid(at) { (top - low).max(0.0) } else { 0.0 }
    }

    /// The rover's nose from the trailer's: how far round to the right it
    /// points, and how far up.
    pub fn folded(&self, rover: &Rover) -> (f32, f32) {
        let f = self.body.rot.inverse() * rover.forward();
        (f.x.atan2(-f.z), f.y.clamp(-1.0, 1.0).asin())
    }

    /// On to the ball, if it is near enough. Lying on its side it will do as
    /// well: the coupling heaves it up again.
    pub fn hitch(&mut self, rover: &Rover) -> bool {
        let ball = ball(rover);
        let near = self.cup().distance(ball) < REACH && rover.point_vel(ball).distance(self.body.vel) < GENTLY;
        // Nose to nose the bar would have to go through the rover.
        if !self.hitched && near && self.body.forward().dot(rover.forward()) > 0.3 && !rover.tipped() {
            (self.hitched, self.taken, self.strain, self.still) = (true, true, 0.0, 0.0);
            self.body.stir();
        }
        self.hitched
    }

    pub fn let_go(&mut self) {
        if self.hitched {
            (self.hitched, self.ready) = (false, false);
            self.body.stir();
        }
    }

    /// From its back wheels to the ball, m.
    fn long(&self) -> f32 {
        self.bar + self.body.spec.body_half.z + self.body.spec.wheels[2].attach.z
    }

    /// What comes down the cable. Its front pair points the way the ball goes.
    fn told(&self, rover: &Rover, input: &Controls) -> Controls {
        if !self.hitched {
            // Left standing, its brake is on. Drawn in on the winch it rolls,
            // and its front pair points the way it is wanted.
            if !self.body.hauled {
                return Controls { handbrake: true, ..Default::default() };
            }
            let to = self.body.rot.inverse() * (rover.pos - self.body.pos);
            return Controls { steer: (to.x.atan2(to.z.abs()) / self.body.spec.lock).clamp(-1.0, 1.0), ..Default::default() };
        }
        let v = self.body.rot.inverse() * rover.point_vel(ball(rover));
        let stray = self.stray(rover, input);
        // The ball is a good way further from the back wheels than they are.
        let angle = if v.z.abs() < 0.15 { 0.0 } else { (-v.x / v.z * self.body.spec.wheelbase() / self.long()).atan() };
        Controls {
            throttle: if rover.tipped() { 0.0 } else { self.pushes(rover, input.throttle, stray) },
            steer: ((angle + stray * COMES_IN) / self.body.spec.lock).clamp(-1.0, 1.0),
            // While the bar draws it in its wheels are let roll.
            handbrake: input.handbrake && !self.body.hauled,
        }
    }

    /// How much further it is folded than the driver's wheel asks for, going
    /// forwards.
    fn stray(&self, rover: &Rover, input: &Controls) -> f32 {
        if rover.speed() < 0.5 || input.throttle < 0.0 {
            return 0.0;
        }
        let (fold, side) = (self.folded(rover).0, self.folded(rover).0.signum());
        let bend = ((rover.steer * side).max(0.0).tan() / rover.spec.wheelbase() * self.long()).atan();
        side * (fold.abs() - bend).max(0.0)
    }

    /// How much of the pedal it takes up. Behind on a bend it pushes for all it is
    /// worth, and once it has swung out past that it trails.
    fn pushes(&self, rover: &Rover, pedal: f32, stray: f32) -> f32 {
        // At a crawl it has nothing to swing with, and a rover light on its front
        // wheels gets nowhere, and no straighter, without it.
        let crawl = ((3.0 - rover.speed()) / 1.5).clamp(0.0, 1.0);
        let least = -DRAGS * (1.0 - crawl);
        pedal * (1.5 - stray.abs() / (STRAY + CRAWLS * crawl)).clamp(least, 1.0)
    }

    /// What the rover does with the driver's hands on it. Going back, the wheel
    /// says how far to fold, and the front wheels see to that. To bring the
    /// tail round they have to go the other way first, as anybody who has
    /// backed a trailer knows, and here nobody has to know it.
    fn steers(&self, rover: &Rover, input: &Controls) -> Controls {
        let speed = rover.speed();
        if !self.hitched || speed > 0.3 || (speed > -0.1 && input.throttle >= 0.0) {
            return *input;
        }
        let fold = self.folded(rover).0;
        let wants = input.steer.clamp(-1.0, 1.0) * BACKS;
        let bend = fold.tan() / self.long() + (fold - wants) * MINDS;
        Controls { steer: ((bend * rover.spec.wheelbase()).atan() / rover.spec.lock).clamp(-1.0, 1.0), ..*input }
    }

    /// Before either of them moves: the bar, the ball, and one shoving the
    /// other about if they are not joined.
    fn ready(&mut self, rover: &mut Rover, input: &Controls, dt: f32) {
        let gap = self.cup().distance(ball(rover));
        self.ready |= gap > CLEAR;
        if self.ready && gap < CATCHES {
            self.hitch(rover);
        }
        // Once in, it takes more than Chompy throwing its weight about.
        let (slow, flat) = if self.bar < OUT { (0.6, 0.95) } else { (0.15, 0.985) };
        let level = self.body.up().y > flat && !rover.swimming();
        let stands = self.hitched && input.throttle == 0.0 && rover.speed().abs() < slow && level;
        self.still = if stands && (self.bar < OUT || self.folded(rover).0.abs() < IN_LINE) { self.still + dt } else { 0.0 };
        let to = if self.still > SETTLES { IN } else { OUT };
        if self.bar != to {
            let left = to - self.bar;
            let by = left.clamp(-DRAWS * dt, PAYS_OUT * dt);
            self.bar = if by == left { to } else { self.bar + by };
            // Its wheels are let roll for it.
            self.body.hauled = self.hitched;
            self.body.stir();
        }
        self.body.hauled |= self.hitched && rover.hauled;
        if !self.hitched && !(self.body.at_rest() && rover.at_rest()) && self.body.pos.distance(rover.pos) < 1.2 {
            self.bump(rover);
        }
    }

    /// Both of them for one step. Each gathers what speed it would by itself,
    /// they are made to agree at the coupling, and then they move.
    pub(crate) fn step(&mut self, world: &World, rover: &mut Rover, input: &Controls, wet: f32, dt: f32) {
        self.ready(rover, input, dt);
        if self.hitched {
            rover.rests_with(&mut self.body);
        }
        let (told, steered) = (self.told(rover, input), self.steers(rover, input));
        let moves = [rover.gather(world, &steered, dt, wet), self.body.gather(world, &told, dt, wet)];
        if self.hitched && (moves[0] || moves[1]) {
            self.couple(rover, dt);
        }
        for (it, moves) in [rover, &mut self.body].into_iter().zip(moves) {
            if moves {
                it.drift(dt);
            }
        }
    }

    fn couple(&mut self, rover: &mut Rover, dt: f32) {
        let (cup, ball) = (self.cup(), ball(rover));
        let (yaw, pitch) = self.folded(rover);
        let it = &mut self.body;
        let up = it.up();
        let ahead = rover.forward();
        // How far the rover leans, next to the trailer.
        let straight = Quat::from_rotation_arc(it.forward(), ahead) * up;
        let lean = straight.cross(rover.up()).dot(ahead).atan2(straight.dot(rover.up()));
        stop(rover, it, ahead, (lean, LEANS), HOLDS_UP, dt);
        let off = cup - ball;
        // One taken hold of where it lies is turned over first. Pulled on to
        // the ball as it is, it would have the rover over with it.
        if it.tipped() && !rover.tipped() && off.length() > PLAY * 20.0 {
            if off.length() > REACH + 0.3 {
                self.let_go();
            }
            return;
        }
        let slip = it.point_vel(cup) - rover.point_vel(ball);
        // Brought together quickly, but never flung.
        let past = (off.length() - PLAY).max(0.0);
        let closes = (off * (0.15 / dt) * (past / (past + PLAY))).clamp_length_max(CLOSES);
        let give = yields(it, cup - it.centre_of_mass()) + yields(rover, ball - rover.centre_of_mass());
        let jolt = give.inverse() * -(slip + closes);
        self.strain += (jolt.length() / dt - self.strain) * (dt / MOMENT);
        if !jolt.is_finite() || self.strain > JUMPS {
            return self.let_go();
        }
        it.jolt(cup, jolt);
        rover.jolt(ball, -jolt);

        // With the bar in there is next to no room to fold.
        let room = 0.2 + (FOLDS - 0.2) * ((self.bar - IN) / (OUT - IN)).clamp(0.0, 1.0);
        let up = it.up();
        let ahead = rover.forward();
        let right = ahead.cross(up).normalize_or(it.rot * Vec3::X);
        stop(rover, it, -up, (yaw, room), STOPS, dt);
        stop(rover, it, right, (pitch, CRESTS), STOPS, dt);
        let rate = (rover.ang - it.ang).dot(up);
        turn(rover, it, up, -rate, RUBS, dt);
    }

    /// Against the rover, standing in its way.
    fn bump(&mut self, rover: &mut Rover) {
        let it = &mut self.body;
        let mut met: Vec<(Vec3, Vec3, f32)> = Vec::new();
        for solid in [rover_solids(it)[0], undercarriage(it)] {
            let points = rover_points(rover).into_iter().enumerate();
            met.extend(points.filter_map(|(at, p)| rover_contact(rover, at, p, &solid)).map(|(p, n, depth)| (p, -n, depth)));
        }
        for solid in [rover_solids(rover)[0], undercarriage(rover)] {
            let points = rover_points(it).into_iter().enumerate();
            met.extend(points.filter_map(|(at, p)| rover_contact(it, at, p, &solid)));
        }
        let share = 1.0 / (met.len().max(1) as f32).sqrt();
        for (p, n, depth) in met {
            let rel = it.point_vel(p) - rover.point_vel(p);
            let f = press(16_000.0 * share, 130.0 * share, 0.4, depth.min(0.05), n, rel, 2500.0, None);
            it.shove(p, f);
            rover.shove(p, -f);
        }
    }
}
