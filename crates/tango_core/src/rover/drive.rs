// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Driving: what the pedal, the wheel and the lever ask for, and how much of
//! it the ground will give.
//!
//! Every tyre has one budget: its load times how well the ground holds. The
//! motor, the brakes and the bend all spend from it. Ask for more and it
//! slides, and there is a little less of it until it stops. All of the
//! handling comes from that and from where the weight is. What makes it eager
//! is a differential (`shift`) that sends more of the pull to the wheel on the
//! outside of the bend. It has only the tyres to do it with, so it can do no
//! more than they hold, and in the air it does nothing.

use super::body::{Bump, Forces};
use super::{Controls, GRAVITY, Rover, Skid, Tyre};
use crate::weather::Sky;
use crate::world::{Look, Obstacle, Surface, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// Pressure relative to stock at which the tyre cuts through to the bed.
const BOTTOMS: f32 = 1.4;

/// How quickly pedal and rack follow the driver's hands: full travels a
/// second, and rad/s.
const PEDAL: f32 = 12.0;
const RACK: f32 = 7.0;
/// The angle off straight ahead at which a tyre holds all it can, radians.
/// Paving bites early. Loose ground lets it hang out further before it does.
fn bites(surface: Surface) -> f32 {
    match surface {
        Surface::Asphalt | Surface::Deck | Surface::Rock => 0.13,
        s if s.packs() => 0.24,
        _ => 0.19,
    }
}
/// Rolling distance over which a tread forgets a bend, m.
const RELAX: f32 = 0.12;
/// Target deceleration on level ground and descents with the pedal up, m/s².
const COASTS: f32 = 1.5;
/// In crab gear the pedal asks for walking pace at full travel, m/s.
/// Lifting off applies the service brakes for close work, m/s².
const WALK: f32 = 1.4;
const CRAWL_BRAKE: f32 = 6.0;
/// Slower than this with nobody on the pedal, the motor holds it, m/s.
const PARKS: f32 = 0.4;
/// Rolling the other way slower than this, the pedal is the motor and not the
/// brakes: a rover sliding back down a bank digs for it, m/s.
const TURNS: f32 = 1.2;
/// Brakes stop short of locking a wheel by this much.
const BRAKES: f32 = 0.92;
/// The most of a tyre's hold the differential will spend.
const SHIFTS: f32 = 0.7;
/// Digging, it locks, and both wheels pull alike: from the back pair spinning
/// this much faster than the ground goes by, to this much, m/s.
const LOCKS: (f32, f32) = (2.5, 6.5);
/// How much of a tyre's hold the lever leaves for keeping the tail in line.
const HANGS_ON: f32 = 0.35;
/// How fast it is asked to come round with the wheel hard over and the lever
/// up, rad/s, whatever the ground would bear: that is what the lever is for.
const SWINGS: f32 = 3.0;
/// What a wheel weighs to spin up, kg at the tread. The lower, the sooner a
/// heavy foot shows.
const TREAD_KG: f32 = 3.0;
/// The steepest edge a wheel will be lifted over: how much of the way it
/// pushes has to be up along the strut.
const CLIMBABLE: f32 = 0.15;
/// How fast a strut lets itself down with a new wheel on it, m/s.
const LETS_DOWN: f32 = 0.18;
/// The stop a strut comes up against, N/m and N s/m.
const STOP: f32 = 60_000.0;
const STOP_D: f32 = 300.0;
/// What the wheels push with as paddles, N, and how much better they do for
/// each float that has the hull up out of their way.
const PADDLES: f32 = 55.0;
const CLEARS: f32 = 3.4;

/// How much of its hold a surface loses once a tyre is sliding on it. Paving
/// lets go; loose ground never quite stops pushing back.
fn lets_go(surface: Surface) -> f32 {
    match surface {
        Surface::Asphalt | Surface::Deck | Surface::Rock => 0.16,
        Surface::Sand | Surface::Mud => 0.05,
        _ => 0.1,
    }
}

/// Where one wheel stands this step.
#[derive(Clone, Copy)]
struct Footing {
    at: Vec3,
    normal: Vec3,
    surface: Surface,
    /// Standing on some thing, and not the ground.
    on_thing: bool,
    /// What wheels have made of this ground before: how much of its hold and
    /// of its drag it has next to the same ground untouched.
    trod: (f32, f32),
    /// Thickness of the loose layer still to be packed down, m.
    loose: f32,
    /// The top of the loose layer there.
    top: f32,
    /// How far the strut is pushed up, and how much further it would have to be.
    comp: f32,
    beyond: f32,
}

fn towards(from: f32, to: f32, most: f32) -> f32 {
    from + (to - from).clamp(-most, most)
}

impl Rover {
    /// Advance one physics step of `dt` seconds on ground this wet, 0..1.
    pub fn step(&mut self, world: &World, input: &Controls, dt: f32, wet: f32) {
        self.step_in_weather(world, input, dt, Sky { wet, wind: Vec2::ZERO, ..Sky::FAIR });
    }

    pub(crate) fn step_in_weather(&mut self, world: &World, input: &Controls, dt: f32, sky: Sky) {
        if self.gather(world, input, dt, sky) {
            self.drift(dt);
        }
    }

    /// The first half of a step: how fast it is going by the end of it, but
    /// not yet anywhere else. What it is coupled to has its say in between.
    /// False if it is at rest, and is to be left there.
    pub(crate) fn gather(&mut self, world: &World, input: &Controls, dt: f32, sky: Sky) -> bool {
        let wet = sky.wet;
        self.throttle = towards(self.throttle, input.throttle.clamp(-1.0, 1.0), PEDAL * dt);
        self.turn_rack(input, dt);
        self.burn(world, input, wet, dt);
        self.spring(world, input, dt);
        self.glide(world, input, dt, sky.wind);
        if self.rests(world, input, dt) {
            return false;
        }
        let mut sum = Forces { force: std::mem::take(&mut self.push), torque: std::mem::take(&mut self.twist) };
        let mut bump = Bump::default();
        // What stands close enough for any part of it to touch.
        let reach = (self.spec.reach() + 0.5).max(1.0);
        let near: Vec<_> = world
            .solids_near(self.pos.x, self.pos.z)
            .filter(|ob| ob.to_local(self.pos).abs().cmple(ob.half * 1.1 + Vec3::splat(reach)).all())
            .collect();
        let crawl = self.crabbing(input);
        self.turn_wheels(world, input, &near, &mut sum, &mut bump, wet, dt, crawl);
        self.afloat = self.meet_ground(world, &mut sum, &mut bump, dt);
        self.meet_things(&near, &mut sum, &mut bump, dt);
        self.paddle(world, &mut sum, crawl);
        self.hasten(sum, dt);
        (self.knock, self.scraping, self.hauled) = (bump.knock, bump.scraping, false);
        true
    }

    /// Where the driver's hands leave the front wheels. At a walk that is an
    /// angle. At speed it is a share of what the tyres will hold.
    fn turn_rack(&mut self, input: &Controls, dt: f32) {
        let lock = self.full_lock(input.steer);
        self.steer = towards(self.steer, input.steer.clamp(-1.0, 1.0) * lock, RACK * dt);
    }

    /// The angle that is, just now, with the wheel hard over, radians.
    pub(crate) fn full_lock(&self, direction: f32) -> f32 {
        let velocity = self.rot.inverse() * self.vel;
        let speed = velocity.xz().length();
        // At a road edge the more heavily loaded front tyre has more say.
        // With both in the air, split the difference until one touches down.
        let (left, right) = (&self.wheels[0], &self.wheels[1]);
        let load = left.load + right.load;
        let share = if load > 0.0 { right.load / load } else { 0.5 };
        let blend = |a: f32, b: f32| a + (b - a) * share;
        let holds = |i: usize| self.spec.wheels[i].tyre.map_or(0.0, |t| t.holds(self.wheels[i].surface));
        let grip = blend(holds(0), holds(1)).max(0.4) * GRAVITY;
        let round = (grip * self.spec.wheelbase() / (speed * speed).max(0.01)).atan();
        // In a slide, give the driver enough opposite lock to point the
        // wheels along the path of travel and still ask for a bite beyond
        // it. Straightening the rack and turning further into the bend
        // work as before.
        let slide = if velocity.z < 0.0 && velocity.x * direction > 0.0 {
            velocity.x.abs().atan2(-velocity.z)
        } else {
            0.0
        };
        let bite = blend(bites(left.surface), bites(right.surface));
        let lock = self.spec.lock.min(round.max(slide) + bite);
        // With two trailing axles the rear tyres scrub against each other.
        // The front pair must pull the nose round against that resistance.
        // Asking for the geometric steering angle plus a whole tyre's slip angle
        // ploughs straight past peak grip as the body starts to drift.
        if velocity.z >= -3.0 || self.spec.wheels.iter().filter(|w| !w.steers && w.tyre.is_some()).count() <= 2 {
            return lock;
        }
        // Measure the direction of travel at the rack, including yaw.
        // Leave some grip for drive and damping. Keep opposite lock
        // available when catching a slide.
        let front = self.spec.wheels[0].attach.z;
        let across = velocity.x + self.ang.dot(self.up()) * front;
        let path = (across * direction.signum()).atan2(-velocity.z);
        let peak = (path + 0.76 * bite).max(0.5 * round).max(slide);
        lock + ((-velocity.z - 3.0) / 2.0).min(1.0) * (peak.min(lock) - lock)
    }

    /// What is under a wheel, if its strut reaches that far.
    fn footing(&self, i: usize, world: &World, near: &[&Obstacle], wet: f32) -> Option<Footing> {
        let spec = &self.spec;
        let up = self.up();
        let tyre = spec.wheels[i].tyre?;
        let radius = tyre.radius;
        let reach = self.hangs(i) + radius;
        let top = self.pos + self.rot * spec.wheels[i].attach;
        // Solve tyre sink and strut compression together. The harder the
        // spring pushes, the further the tyre cuts into the loose layer.
        // Using last tick's load here makes a light wheel bounce between
        // the surface and the bed.
        let gap = |t: f32| {
            let p = top - up * t;
            let load = spec.spring * (reach - t);
            let left = (1.0 - tyre.pressure(load) / BOTTOMS).max(0.0);
            p.y - world.support(p.x, p.z, left).0
        };
        let (g0, g1) = (gap(0.0), gap(reach));
        let ground = if g0 <= 0.0 {
            Some(0.0)
        } else if g1 > 0.0 {
            None
        } else {
            let (mut a, mut ga, mut b, mut gb) = (0.0, g0, reach, g1);
            for _ in 0..3 {
                let t = a + (b - a) * ga / (ga - gb);
                let g = gap(t);
                if g > 0.0 { (a, ga) = (t, g) } else { (b, gb) = (t, g) }
            }
            Some(a + (b - a) * ga / (ga - gb))
        };
        // Or on something standing there, if the spring lets the wheel up
        // over it. What it cannot get over is met by `body`.
        let round = self.tread(i);
        let hub = |t: f32| top - up * (t - radius);
        let mut hit = ground.map(|t| (t, None));
        for ob in near {
            let (high, low) = (reach - spec.ride.strut(), hit.map_or(reach, |h| h.0));
            if low > high
                && let Some((t, n)) = round.rests(ob, hub(high), hub(low))
                && n.dot(up) > CLIMBABLE
            {
                hit = Some((high + (low - high) * t, Some((n, ob.look))));
            }
        }
        let (t, on) = hit?;
        let squeeze = reach - t;
        let comp = squeeze.min(spec.ride.strut());
        let at = on.map_or(top - up * t, |(n, _)| hub(t) - n * round.reach(n));
        let ground = world.ground(at.x, at.z);
        let (trod, worn) = (ground.footing(), ground.surface.worn(ground.worn, wet));
        Some(Footing {
            at,
            normal: on.map_or_else(|| world.normal(at.x, at.z), |on| on.0),
            surface: match on {
                Some((_, Look::Rock)) => Surface::Rock,
                Some((_, Look::Span)) => Surface::Deck,
                _ => ground.surface,
            },
            on_thing: on.is_some(),
            trod: if on.is_some() { (1.0, 1.0) } else { (trod.0 * worn.0, trod.1 * worn.1) },
            // Treat submerged sand as firm, like the bed beyond it.
            loose: if on.is_none() && ground.water.is_none() && ground.surface.packs() {
                ground.height - ground.hard
            } else {
                0.0
            },
            top: if on.is_some() { at.y } else { ground.height },
            comp,
            beyond: squeeze - comp,
        })
    }

    /// What the motor (or the brakes, against the way it rolls) is asked for
    /// with this much pedal at this speed, N, and whether it is the brakes.
    fn asked(&self, pedal: f32, speed: f32) -> (f32, bool) {
        let spec = &self.spec;
        if pedal * speed < 0.0 && speed.abs() > TURNS {
            return (pedal * spec.brakes, true);
        }
        let top = if pedal > 0.0 { spec.top } else { spec.top_reverse };
        let pace = speed.abs() / top;
        let left = if pace < 1.0 { 1.0 - pace.powi(5) } else { (1.0 - pace) * 2.0 };
        (pedal * spec.pull.min(spec.power / speed.abs().max(0.1)) * left.max(-1.0), false)
    }

    /// What the differential puts on the left wheel of a pair and takes off the
    /// right one, N: enough to bring the nose round as fast as the wheel is
    /// held over for, or to stop it swinging when it is held straight.
    fn shift(&self, input: &Controls) -> f32 {
        let speed = self.speed();
        let spec = &self.spec;
        if spec.vectors == 0.0 || self.hauled || self.grounded_wheels() < 4 {
            return 0.0;
        }
        let holds = self.wheels.iter().zip(&spec.wheels).filter_map(|(w, ws)| Some(ws.tyre?.holds(w.surface)));
        let grip = holds.sum::<f32>() / spec.tyres().count() as f32 * GRAVITY;
        let fast = speed.abs().max(0.1);
        // As tight as the lock allows, and no tighter than the ground does.
        let most = if input.handbrake { SWINGS } else { grip / fast };
        let bend = input.steer.clamp(-1.0, 1.0) * most.min(fast * spec.lock.tan() / spec.wheelbase()) * speed.signum();
        let short = bend + self.ang.dot(self.up());
        let track = spec.wheels[1].attach.x - spec.wheels[0].attach.x;
        let digs = self.wheels.iter().zip(&spec.wheels).filter(|(_, ws)| !ws.steers).fold(0.0, |most: f32, (w, _)| most.max(w.over.abs()));
        let open = 1.0 - ((digs - LOCKS.0) / (LOCKS.1 - LOCKS.0)).clamp(0.0, 1.0);
        short * open * spec.vectors * (fast / 2.0).min(1.0) * spec.inertia().y / track
    }

    pub(crate) fn crabbing(&self, input: &Controls) -> bool {
        input.jets && !input.handbrake && self.spec.can_crab()
    }

    /// An unloaded motor sees tread speed, even going backwards through
    /// the air. The freewheel lets a fast downhill launch outrun the motor.
    fn free_pull(&self, pedal: f32, tread: f32, crawl: bool) -> f32 {
        if pedal.abs() < 0.02 {
            return 0.0;
        }
        let (force, braking) = self.asked(pedal, tread);
        if braking {
            force
        } else if crawl {
            (WALK * pedal - tread).clamp(-1.0, 1.0) * self.spec.pull
        } else if force * pedal > 0.0 {
            force
        } else {
            0.0
        }
    }

    /// Every wheel's spring and tyre for a step.
    #[allow(clippy::too_many_arguments)]
    fn turn_wheels(&mut self, world: &World, input: &Controls, near: &[&Obstacle], sum: &mut Forces, bump: &mut Bump, wet: f32, dt: f32, crawl: bool) {
        let spec = self.spec.clone();
        let (up, speed) = (self.up(), self.speed());
        let coasting = self.throttle.abs() < 0.02;
        // Pushed along by something else, the wheels are let roll.
        let rolls = self.hauled || self.alight() > 0.0;
        let (mut asked, stopping) = if coasting { (0.0, false) } else { self.asked(self.throttle, speed) };
        // In low gear follow the pedal along the tread, even when the
        // rover is travelling obliquely. Only the motor can slow it here.
        if crawl && !coasting && !stopping {
            let along = self.vel.dot(self.rot * Quat::from_rotation_y(-self.steer) * Vec3::NEG_Z);
            let pull = spec.pull.min(spec.power / along.abs().max(0.1));
            asked = ((WALK * self.throttle - along) * spec.mass * 6.0).clamp(-pull, pull);
        }
        let slowing = crawl && (coasting && !rolls || asked * speed < 0.0);
        self.braking = speed.abs() > 0.2 && (stopping || slowing || input.handbrake);
        let parked = !rolls && speed.abs() < PARKS && (input.handbrake || (coasting && input.throttle == 0.0));
        // With steering at both ends the inside wheels trace a much
        // smaller circle. Parallel wheels scrub hard enough to stall at
        // walking pace. Aim all steering hubs about one turn centre.
        let slow = ((4.5 - speed.abs()) / 2.5).clamp(0.0, 1.0);
        let assist = slow * slow * (3.0 - 2.0 * slow);
        let front = spec.wheels[0].attach.z;
        let swivel = spec.wheels.iter().rev().find(|w| w.swivel);
        let geometry = swivel.filter(|_| assist > 0.0).map(|last| {
            // A fixed axle further aft becomes the pivot instead. The
            // very same pair then follows the nose on a longer frame.
            let back = spec.wheels.iter().rev().find(|w| w.tyre.is_some() && w.attach.z > last.attach.z);
            let arm = back.map_or((last.attach.z - front) * 0.5, |w| w.attach.z - front);
            let slope = self.steer.tan();
            // Leave enough radius for the inside knuckle at full lock.
            let radius = arm + 0.7 * last.attach.x.abs() * slope.abs();
            (front + arm, slope, radius)
        });
        for (w, ws) in self.wheels.iter_mut().zip(&spec.wheels) {
            let straight = if ws.steers { self.steer } else { 0.0 };
            let normal = match geometry {
                Some((pivot, slope, radius)) if ws.steers || ws.swivel => {
                    let angle = ((pivot - ws.attach.z) * slope).atan2(radius - ws.attach.x * slope);
                    straight + assist * (angle - straight)
                }
                _ => straight,
            };
            if swivel.is_some() {
                let target = if crawl { normal + assist * (self.steer - normal) } else { normal };
                w.steer = towards(w.steer, target, RACK * dt);
            } else {
                w.steer = normal;
            }
            w.tucked = towards(w.tucked, 0.0, LETS_DOWN * dt);
        }
        let feet: Vec<Option<Footing>> = (0..spec.wheels.len()).map(|i| self.footing(i, world, near, wet)).collect();
        // Keep a steady pedal through a jump without suddenly spinning
        // up all the unloaded wheels. Lift and squeeze again to pitch up.
        let pedal = input.throttle.clamp(-1.0, 1.0);
        if feet.iter().any(Option::is_some) || self.afloat > 0.2 || self.spread > 0.0 {
            self.launch_pedal = pedal;
        } else if input.handbrake || self.launch_pedal * pedal <= 0.0 {
            self.launch_pedal = 0.0;
        } else if pedal.abs() < self.launch_pedal.abs() {
            self.launch_pedal = pedal;
        }
        let free_pedal = pedal - self.launch_pedal;
        let shod = spec.tyres().count().max(1) as f32;
        // The front wheels divide their share, and so do the trailing wheels. Where
        // one is missing its shaft is held, and the other has the lot.
        let pairs = |steers: bool| (spec.wheels.iter().filter(|w| w.steers == steers && w.tyre.is_some()).count() as f32 * 0.5).max(0.5);
        let (leading, trailing) = (pairs(true), pairs(false));
        let pushed = |i: usize| feet[i].map_or(0.0, |f| f.comp);
        // A second trailing axle can help turn the long chassis against
        // tyre scrub. Back off as the tail steps out so the rear tyres
        // have the grip to catch it. Leave handbrake turns to the driver.
        let mut shift = self.shift(&Controls {
            steer: if crawl { input.steer * (1.0 - assist) } else { input.steer },
            ..*input
        });
        if trailing > 1.0 && !input.handbrake && speed > 2.0 {
            let drift = self.vel.dot(self.rot * Vec3::X).abs() / speed;
            let reserve = ((0.14 - drift) / 0.07).clamp(0.0, 1.0);
            shift *= 1.0 + 1.5 * (trailing - 1.0) * (1.0 - assist) * reserve;
        }
        let sprung = self.sprung(input);
        // Past what it could do by itself, the motor only runs along.
        let asked = if (sprung > 0.0 || self.alight() > 0.0 && !stopping) && speed > 0.0 { asked.max(0.0) } else { asked };
        // How fast the tread of the wheels that are down goes by, all told.
        let (mut tread, mut down) = (0.0, 0.0);
        for (i, ws) in spec.wheels.iter().enumerate() {
            let mut w = self.wheels[i];
            w.skid = None;
            let pairs = if ws.steers { leading } else { trailing };
            let share = 0.5 / pairs
                * match (ws.steers, stopping) {
                    (true, false) => spec.front_share,
                    (false, false) => 1.0 - spec.front_share,
                    (true, true) => 0.62,
                    (false, true) => 0.38,
                };
            let (Some(foot), Some(tyre)) = (feet[i], ws.tyre) else {
                if let Some(tyre) = ws.tyre {
                    let old = w.spin;
                    let tread = old * tyre.radius;
                    // Only the casing and rim spin. A swivel's knuckle stays
                    // still, while both casings of a twin turn together.
                    let rim = 0.52 * tyre.half / Tyre::SWIVEL.half * tyre.radius / Tyre::SWIVEL.radius;
                    let lever = input.handbrake && !ws.steers;
                    if ws.paddle && self.afloat > 0.02 {
                        // Independent drives can back one drum while the other pulls.
                        // Catch the swing on release by briefly reversing the split.
                        let split = (self.steer / spec.lock * 0.62 + self.ang.y * 0.21).clamp(-0.8, 0.8);
                        let pedal = (self.throttle - split * ws.attach.x.signum()).clamp(-1., 1.);
                        let target = if spec.pull > 0. && !lever { pedal * spec.paddle_top } else { 0. };
                        w.spin = towards(old, target / tyre.radius, 320. * dt);
                    } else if self.afloat > 0.2 {
                        // Paddling against water, the wheels cannot coast.
                        let top = if crawl { WALK } else if self.throttle > 0.0 { spec.top } else { spec.top_reverse };
                        let free = if spec.pull > 0.0 { self.throttle * top / tyre.radius } else { 0.0 };
                        w.spin = if lever { 0.0 } else { towards(old, free, 120.0 * dt) };
                    } else {
                        // With the wings out the pedals operate the jets and
                        // elevator. In neutral let the wheels carry their spin.
                        if lever {
                            w.spin = towards(old, 0.0, spec.brakes * 0.5 / trailing * dt / (rim * tyre.radius));
                        } else {
                            let force = self.free_pull(free_pedal, tread, crawl);
                            w.spin += force * share * dt / (rim * tyre.radius);
                        }
                        // The wheel turns about -X. The chassis takes the
                        // opposite angular impulse through the steered axle.
                        let axle = self.rot * (Quat::from_rotation_y(-w.steer) * Vec3::X);
                        sum.torque += axle * (rim * tyre.radius.powi(2) * (w.spin - old) / dt);
                    }
                } else {
                    w.spin = 0.0;
                }
                w.compression = (w.compression - 1.5 * dt).max(0.0);
                (w.load, w.slip, w.over, w.grounded, w.bend) = (0.0, 0.0, 0.0, false, Vec2::ZERO);
                w.angle = (w.angle + w.spin * dt) % std::f32::consts::TAU;
                self.wheels[i] = w;
                continue;
            };
            let r = foot.at - self.pos;
            let v = self.vel + self.ang.cross(r);
            let n = foot.normal;
            let vn = v.dot(n);

            // The spring only pushes along its strut. The edge of a step
            // pushes back square to itself, and harder the steeper it is.
            let steep = if foot.on_thing { n.dot(up).max(0.5) } else { 1.0 };
            let damper = if vn < 0.0 { spec.bump } else { spec.rebound };
            let stop = if foot.beyond > 0.0 { STOP * foot.beyond - STOP_D * vn } else { 0.0 };
            let level = spec.sway_bar * (foot.comp - pushed(i ^ 1));
            let load = ((spec.spring * foot.comp + level + stop - damper * vn) / steep).clamp(0.0, spec.mass * GRAVITY * 12.0);
            if foot.beyond > 0.0 && vn < -1.2 {
                bump.knock = bump.knock.max(-vn * 0.5);
            }

            // The wheel's own axes on the ground, and how it goes over it.
            let aim = self.rot * (Quat::from_rotation_y(-w.steer) * Vec3::NEG_Z);
            let along = (aim - n * aim.dot(n)).normalize_or_zero();
            let across = along.cross(n);
            let (v_along, v_across) = (v.dot(along), v.dot(across));
            let (slick, heavy) = foot.surface.wet();
            let hold = tyre.holds(foot.surface) * (1.0 - slick * wet) * foot.trod.0;
            // A wet tread loses purchase in every direction, including under braking.
            let hold = hold * (1.0 - 0.76 * w.film);
            let limit = load * hold * (1.0 - lets_go(foot.surface) * (1.0 - (-w.slip / 1.2).exp()));

            // The lever locks the back wheels, and only those.
            let lever = input.handbrake && !parked && !ws.steers;

            // A parked wheel's tread is a spring in both directions and does not
            // forget; a rolling one only bends sideways.
            let drags = if parked { v_along } else { 0.0 };
            let rolled = if parked { 0.0 } else { v_along.abs() * dt / RELAX };
            w.bend = (w.bend + Vec2::new(drags, v_across) * dt) / (1.0 + rolled);
            if !parked {
                w.bend.x = 0.0;
            }
            let bites = bites(foot.surface);
            w.bend = w.bend.clamp_length_max(1.25 * RELAX * bites);
            let stiff = limit / (RELAX * bites);
            let damp = 1.1 * (stiff * spec.mass / shod).sqrt() / (1.0 + v_along.abs() / 0.8);
            let mut f = -w.bend * stiff - Vec2::new(drags, v_across) * damp;
            if !parked {
                f.y = f.y.clamp(-limit, limit);
                f.x = (asked + sprung) * share;
                if coasting && !rolls {
                    // On a descent the motor also resists gravity. Each tyre
                    // takes its own share: load is normal to the slope, so
                    // divide by its cosine to recover the supported weight.
                    let downhill = (-along.y * v_along.signum()).max(0.0);
                    let weight = load / n.y.max(CLIMBABLE);
                    let decel = if crawl { CRAWL_BRAKE } else { COASTS };
                    let drag = weight * (decel / GRAVITY + downhill);
                    f.x = sprung * share
                        - (v_along / PARKS).clamp(-1.0, 1.0) * drag.min(spec.brakes * share).min(BRAKES * limit);
                } else if stopping {
                    f.x = f.x.clamp(-BRAKES * limit, BRAKES * limit);
                }
                // The back wheels do it, or the front pair while the lever is up.
                if ws.steers == input.handbrake {
                    f.x += (shift / pairs * -ws.attach.x.signum()).clamp(-SHIFTS * limit, SHIFTS * limit);
                }
                if lever {
                    // It drags against whichever way it slides, sideways as
                    // well as on, with only a little hold left over to keep
                    // the tail where it was.
                    let hold = f.y.clamp(-HANGS_ON * limit, HANGS_ON * limit);
                    f = Vec2::new(v_along, v_across) * (-BRAKES * limit / v.length().max(0.3));
                    f.y += hold;
                }
            }
            // One budget for all of it. What the motor asks for beyond that
            // only spins the wheel up.
            let wanted = f.length();
            let spare = if parked || stopping || lever { 0.0 } else { (f.x.abs() - limit).max(0.0) };
            f = f.clamp_length_max(limit);
            w.over = if spare > 0.0 {
                let cap = (self.throttle.abs() * spec.top - v_along.abs()).clamp(0.0, 7.0);
                (w.over.abs() + spare / TREAD_KG * dt).min(cap) * (asked + sprung).signum()
            } else {
                w.over * (-14.0 * dt).exp()
            };
            let locked = parked || lever;
            let turning = if locked { 0.0 } else { v_along + w.over };
            let slide = Vec2::new(v_along - turning, if wanted > limit { v_across } else { 0.0 });
            w.slip = if parked && v.length() < 0.1 { 0.0 } else { slide.length() };
            if w.slip > 0.05 {
                w.skid = Some(Skid {
                    surface_point: Vec3::new(foot.at.x, foot.top, foot.at.z),
                    normal: n,
                    velocity: along * slide.x + across * slide.y,
                });
            }

            // A tyre ploughs a deeper furrow as it settles. Compare the
            // buried part of its radius to a stock tyre at normal load.
            // Where the layer is already packed there is little to move.
            let packing = if foot.loose > 0.0 {
                let buried = (foot.top - foot.at.y).clamp(0.0, foot.loose);
                let relative = buried / foot.loose * BOTTOMS * Tyre::SWIVEL.radius / tyre.radius;
                1.0 + (foot.loose / 0.04).min(1.0) * (relative - 1.0).clamp(-0.55, 0.4)
            } else {
                1.0
            };
            let roll = load * foot.surface.rolling() * (1.0 + heavy * wet) * foot.trod.1 * 0.8;
            f.x -= roll * packing * (v_along / 0.25).clamp(-1.0, 1.0);
            sum.push(r, n * load + along * f.x + across * f.y);
            (tread, down) = (tread + turning * share, down + share);
            w.spin = turning / tyre.radius;
            w.angle = (w.angle + w.spin * dt) % std::f32::consts::TAU;
            (w.compression, w.load, w.grounded, w.surface) = (foot.comp, load, true, foot.surface);
            self.wheels[i] = w;
        }
        if down > 0.0 {
            self.run_down(sprung, tread / down, dt);
        }
    }

    /// Out of its depth it bobs, and the fat tyres turn into poor paddles.
    fn paddle(&self, world: &World, sum: &mut Forces, crawl: bool) {
        if self.afloat <= 0. || self.spec.pull == 0. { return; }
        let mut tyres = 0;
        for (i, ws) in self.spec.wheels.iter().enumerate() {
            if !ws.paddle {
                tyres += usize::from(ws.tyre.is_some());
                continue;
            }
            let hub = self.hub(i);
            let Some(level) = world.ground(hub.x, hub.z).water else { continue };
            // The returning scoops work against the lower ones when immersed.
            // Floats bring the axle up near the surface for a clean stroke.
            let depth = (level - hub.y) / ws.radius();
            let bite = ((1. - depth.abs()) * 1.8).clamp(0., 1.);
            let way = self.forward().with_y(0.);
            let speed = (self.point_vel(hub) - world.current(hub.x, hub.z)).dot(way);
            let slip = self.wheels[i].spin * ws.radius() - speed;
            let limit = self.spec.pull * 0.22;
            let force = (slip * 10.).clamp(-limit, limit) * bite;
            sum.push(hub - self.pos, way * force);
        }
        let share = tyres as f32 / self.spec.wheels.len() as f32;
        // On floats it sits so high that a little under is all there is.
        let afloat = self.afloat * (1.0 + CLEARS * self.spec.floats());
        if afloat <= 0.2 {
            return;
        }
        // The angle shared by front and rear paddles pushes the hull
        // diagonally. Only the remainder swings the bow round.
        let shared = self.spec.wheels.iter().zip(&self.wheels)
            .filter(|(ws, _)| !ws.steers && ws.tyre.is_some())
            .map(|(_, w)| w.steer * self.steer.signum())
            .reduce(f32::min).unwrap_or(0.0).clamp(0.0, self.steer.abs()) * self.steer.signum();
        let ahead = self.rot * Quat::from_rotation_y(-shared) * Vec3::NEG_Z;
        // The slow gearing also limits how fast the tread can push water.
        let thrust = PADDLES * share * self.throttle * afloat * if crawl { 0.45 } else { 1.0 };
        sum.force += Vec3::new(ahead.x, 0.0, ahead.z) * thrust;
        if crawl {
            // Bias the two sides against yaw from uneven drag, just as
            // the differential does ashore. No paddle thrust, no authority.
            let lever = self.spec.wheels[1].attach.x * shared.cos();
            let limit = thrust.abs() * lever * SHIFTS;
            let correction = self.ang.y * self.spec.vectors * self.spec.inertia().y;
            sum.torque.y -= correction.clamp(-limit, limit);
        }
        sum.torque -= Vec3::Y * ((self.steer - shared) * 9.0 * share * afloat.min(1.0));
    }
}
