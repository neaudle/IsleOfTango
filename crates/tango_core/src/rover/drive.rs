// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Driving: what the pedal, the wheel and the lever ask for, and how much of
//! it the ground will give.
//!
//! Every tyre has one budget: its load times how well the ground holds. The
//! motor, the brakes and the bend all spend from it. Ask for more and it
//! slides, and there is a little less of it until it stops. All of the
//! handling comes from that and from where the weight is, but for two helping
//! hands: the front wheels swing into a slide by themselves (`CATCHES`), and
//! the body is eased towards the bend it is being steered round (`FOLLOWS`).

use super::body::{Bump, Forces};
use super::{Controls, GRAVITY, Rover, Skid};
use crate::world::{Look, Obstacle, Surface, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// How quickly pedal and rack follow the driver's hands: full travels a
/// second, and rad/s.
const PEDAL: f32 = 12.0;
const RACK: f32 = 7.0;
/// The angle off straight ahead at which a tyre holds all it can, radians.
/// Paving bites early. Loose ground lets it hang out further before it does.
fn bites(surface: Surface) -> f32 {
    match surface {
        Surface::Asphalt | Surface::Deck | Surface::Rock => 0.13,
        Surface::Sand | Surface::Mud | Surface::Snow => 0.24,
        _ => 0.19,
    }
}
/// Rolling distance over which a tread forgets a bend, m.
const RELAX: f32 = 0.12;
/// How far the front wheels swing by themselves the way it is really going.
const CATCHES: f32 = 0.75;
/// Less of a slide than this is only the way tyres hold on a bend or a camber,
/// and nothing to catch, radians.
const EASY: f32 = 0.08;
/// How quickly the body is eased towards the bend asked for, per second.
const FOLLOWS: f32 = 3.5;
/// Target deceleration on level ground and descents with the pedal up, m/s².
const COASTS: f32 = 1.5;
/// Slower than this with nobody on the pedal, the motor holds it, m/s.
const PARKS: f32 = 0.4;
/// Rolling the other way slower than this, the pedal is the motor and not the
/// brakes: a rover sliding back down a bank digs for it, m/s.
const TURNS: f32 = 1.2;
/// Brakes stop short of locking a wheel by this much.
const BRAKES: f32 = 0.92;
/// With less than this share of the weight on the back wheels, the lever eases
/// off the front ones.
const LIFTS: f32 = 0.2;
/// What a wheel weighs to spin up, kg at the tread. The lower, the sooner a
/// heavy foot shows.
const TREAD_KG: f32 = 3.0;
/// How far up from the ground to the balance point a tyre's sideways push
/// acts. All the way down it would lean hard and go over in a tight bend.
const LEANS: f32 = 0.12;
/// The steepest edge a wheel will be lifted over: how much of the way it
/// pushes has to be up along the strut.
const CLIMBABLE: f32 = 0.15;
/// The stop a strut comes up against, N/m and N s/m.
const STOP: f32 = 60_000.0;
const STOP_D: f32 = 300.0;
/// What the wheels push with as paddles, N.
const PADDLES: f32 = 55.0;

/// What a surge adds to the pull and the power of the motor, as a share of
/// them, and to how fast it goes flat out, m/s.
const SURGE: (f32, f32) = (0.9, 2.4);
const SURGE_TOP: f32 = 5.0;
/// Off the paving the tyres have no more to give an ordinary motor, let alone
/// that one. It pulses, and the treads dig in: how much better they hold.
const DIGS: f32 = 0.45;
/// How long a cell lasts at that, s, and how long the sun on its lid takes to
/// fill it again.
const LASTS: f32 = 2.6;
const FILLS: f32 = 30.0;
/// And how long braking or coasting does, at 10 m/s, s.
const REGAINS: f32 = 3.5;
/// One that has run flat is not worth another go before it has this much.
const WORTH: f32 = 0.2;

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
        if self.gather(world, input, dt, wet) {
            self.drift(dt);
        }
    }

    /// The first half of a step: how fast it is going by the end of it, but
    /// not yet anywhere else. What it is coupled to has its say in between.
    /// False if it is at rest, and is to be left there.
    pub(crate) fn gather(&mut self, world: &World, input: &Controls, dt: f32, wet: f32) -> bool {
        self.throttle = towards(self.throttle, input.throttle.clamp(-1.0, 1.0), PEDAL * dt);
        self.turn_rack(input, dt);
        self.run_cells(input, dt);
        if self.rests(world, input, dt) {
            return false;
        }
        let mut sum = Forces { force: std::mem::take(&mut self.push), torque: std::mem::take(&mut self.twist) };
        let mut bump = Bump::default();
        // What stands close enough for any part of it to touch.
        let near: Vec<_> = world
            .solids_near(self.pos.x, self.pos.z)
            .filter(|ob| ob.to_local(self.pos).abs().cmple(ob.half * 1.1 + Vec3::splat(1.0)).all())
            .collect();
        self.turn_wheels(world, input, &near, &mut sum, &mut bump, wet, dt);
        self.afloat = self.meet_ground(world, &mut sum, &mut bump, dt);
        self.meet_things(&near, &mut sum, &mut bump, dt);
        self.paddle(&mut sum);
        self.hasten(sum, dt);
        (self.knock, self.scraping, self.hauled) = (bump.knock, bump.scraping, false);
        true
    }

    /// Let the cells go while they are asked for, and fill them the rest of the time.
    fn run_cells(&mut self, input: &Controls, dt: f32) {
        // A trailer has none, and is told how hard to push.
        if self.spec.cells == 0.0 {
            return;
        }
        // Under way it goes on to the last of it.
        let on = input.surge && input.throttle.abs() > 0.1 && self.charge > WORTH * (1.0 - self.surging);
        self.surging = towards(self.surging, f32::from(on), 7.0 * dt);
        let rolls = self.grounded_wheels() > 1 && (self.braking || input.throttle == 0.0);
        let gains = if on {
            -1.0 / LASTS
        } else {
            1.0 / FILLS + if rolls { self.speed().abs() / (10.0 * REGAINS) } else { 0.0 }
        };
        self.charge = (self.charge + gains * dt).clamp(0.0, self.spec.cells);
    }

    /// How fast it goes flat out at the moment, m/s.
    fn flat_out(&self) -> f32 {
        self.spec.top + SURGE_TOP * self.surging
    }

    /// Where the driver's hands leave the front wheels. At a walk that is an
    /// angle. At speed it is a share of what the tyres will hold.
    fn turn_rack(&mut self, input: &Controls, dt: f32) {
        let v = self.rot.inverse() * self.vel;
        let speed = v.xz().length();
        let quick = ((speed - 1.0) / 2.5).clamp(0.0, 1.0);
        let grip = self.spec.holds(self.wheels[0].surface).max(0.4) * GRAVITY;
        let round = (grip * self.spec.wheelbase() / (speed * speed).max(0.01)).atan();
        let lock = self.spec.lock.min(round + bites(self.wheels[0].surface));
        let off = if v.z < 0.0 { v.x.atan2(-v.z) } else { 0.0 };
        let sliding = (off - off.clamp(-EASY, EASY)) * CATCHES * quick;
        let want = (input.steer.clamp(-1.0, 1.0) * lock + sliding).clamp(-self.spec.lock, self.spec.lock);
        self.steer = towards(self.steer, want, RACK * dt);
    }

    /// What is under a wheel, if its strut reaches that far.
    fn footing(&self, i: usize, world: &World, near: &[&Obstacle], wet: f32) -> Option<Footing> {
        let spec = &self.spec;
        let up = self.up();
        let reach = spec.strut + spec.wheel_radius;
        let top = self.pos + self.rot * spec.wheels[i].attach;
        // Find where the strut's line meets firm ground.
        let gap = |t: f32| {
            let p = top - up * t;
            p.y - world.footing(p.x, p.z).0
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
        let round = self.tread(self.wheels[i].steer);
        let hub = |t: f32| top - up * (t - spec.wheel_radius);
        let mut hit = ground.map(|t| (t, None));
        for ob in near {
            let (high, low) = (reach - spec.travel, hit.map_or(reach, |h| h.0));
            if low > high
                && let Some((t, n)) = round.rests(ob, hub(high), hub(low))
                && n.dot(up) > CLIMBABLE
            {
                hit = Some((high + (low - high) * t, Some((n, ob.look))));
            }
        }
        let (t, on) = hit?;
        let squeeze = reach - t;
        let comp = squeeze.min(spec.travel);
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
        let top = if pedal > 0.0 { self.flat_out() } else { spec.top_reverse };
        let (pull, power) = (spec.pull * (1.0 + SURGE.0 * self.surging), spec.power * (1.0 + SURGE.1 * self.surging));
        let pace = speed.abs() / top;
        let left = if pace < 1.0 { 1.0 - pace.powi(5) } else { (1.0 - pace) * 2.0 };
        (pedal * pull.min(power / speed.abs().max(0.1)) * left.max(-1.0), false)
    }

    /// Every wheel's spring and tyre for a step.
    #[allow(clippy::too_many_arguments)]
    fn turn_wheels(&mut self, world: &World, input: &Controls, near: &[&Obstacle], sum: &mut Forces, bump: &mut Bump, wet: f32, dt: f32) {
        let spec = self.spec.clone();
        let (up, speed) = (self.up(), self.speed());
        let coasting = self.throttle.abs() < 0.02;
        let (asked, stopping) = if coasting { (0.0, false) } else { self.asked(self.throttle, speed) };
        self.braking = speed.abs() > 0.2 && (stopping || input.handbrake);
        let parked = !self.hauled && speed.abs() < PARKS && (input.handbrake || (coasting && input.throttle == 0.0));
        let steered = input.steer.abs().min(1.0);
        for (w, ws) in self.wheels.iter_mut().zip(&spec.wheels) {
            w.steer = if ws.steers { self.steer } else { 0.0 };
        }
        let feet: [Option<Footing>; 4] = std::array::from_fn(|i| self.footing(i, world, near, wet));
        let pushed = |i: usize| feet[i].map_or(0.0, |f| f.comp);
        let height = spec.ride_height() + spec.balance.y;
        // The share of the weight that was on the back pair a step ago.
        let borne = |pair: &[super::Wheel]| pair.iter().map(|w| w.load).sum::<f32>();
        let behind = borne(&self.wheels[2..]) / borne(&self.wheels).max(1.0);
        for (i, ws) in spec.wheels.iter().enumerate() {
            let mut w = self.wheels[i];
            w.skid = None;
            let share = 0.5
                * match (ws.steers, stopping) {
                    (true, false) => spec.front_share,
                    (false, false) => 1.0 - spec.front_share,
                    (true, true) => 0.62,
                    (false, true) => 0.38,
                };
            let Some(foot) = feet[i] else {
                // Off the ground it runs up to whatever the pedal says.
                let free = self.throttle * if self.throttle > 0.0 { self.flat_out() } else { spec.top_reverse } / spec.wheel_radius;
                w.spin = if input.handbrake && !ws.steers { 0.0 } else { towards(w.spin, free, 120.0 * dt) };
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
            let hold = spec.holds(foot.surface) * (1.0 - slick * wet) * foot.trod.0;
            let paved = matches!(foot.surface, Surface::Asphalt | Surface::Deck | Surface::Rock);
            let hold = if paved { hold } else { hold * (1.0 + DIGS * self.surging) };
            let limit = load * hold * (1.0 - lets_go(foot.surface) * (1.0 - (-w.slip / 1.2).exp()));

            // The lever locks the back pair, and pulled straight brakes all four.
            let lever = input.handbrake && !parked;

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
            let damp = 1.1 * (stiff * spec.mass / 4.0).sqrt() / (1.0 + v_along.abs() / 0.8);
            let mut f = -w.bend * stiff - Vec2::new(drags, v_across) * damp;
            if !parked {
                f.y = f.y.clamp(-limit, limit);
                f.x = asked * share;
                if coasting && !self.hauled {
                    // On a descent the motor also resists gravity. Each tyre
                    // takes its own share: load is normal to the slope, so
                    // divide by its cosine to recover the supported weight.
                    let downhill = (-along.y * v_along.signum()).max(0.0);
                    let weight = load / n.y.max(CLIMBABLE);
                    let drag = weight * (COASTS / GRAVITY + downhill);
                    f.x = -(v_along / PARKS).clamp(-1.0, 1.0)
                        * drag.min(spec.brakes * share).min(BRAKES * limit);
                } else if stopping {
                    f.x = f.x.clamp(-BRAKES * limit, BRAKES * limit);
                }
                if lever {
                    let drag = BRAKES * (1.0 - steered) + if ws.steers { 0.0 } else { 0.6 * steered };
                    // The front pair lets up as the back goes light, or a tall
                    // load would take the whole machine over its nose.
                    let drag = if ws.steers && v_along > 0.0 { drag * (behind / LIFTS).min(1.0) } else { drag };
                    f.x = -(v_along / 0.3).clamp(-1.0, 1.0) * drag * limit;
                    if !ws.steers {
                        // Steering with the lever up is how to bring the tail round.
                        f.y *= 1.0 - 0.5 * steered;
                    }
                }
            }
            // One budget for all of it. What the motor asks for beyond that
            // only spins the wheel up.
            let wanted = f.length();
            let spare = if parked || stopping || lever { 0.0 } else { (f.x.abs() - limit).max(0.0) };
            f = f.clamp_length_max(limit);
            w.over = if spare > 0.0 {
                let cap = (self.throttle.abs() * self.flat_out() - v_along.abs()).clamp(0.0, 7.0);
                (w.over.abs() + spare / TREAD_KG * dt).min(cap) * asked.signum()
            } else {
                w.over * (-14.0 * dt).exp()
            };
            let locked = parked || (lever && !ws.steers);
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

            // Soft ground has to be pushed aside, whoever is doing the pushing.
            let roll = load * foot.surface.rolling() * (1.0 + heavy * wet) * foot.trod.1 * 0.8;
            f.x -= roll * (v_along / 0.25).clamp(-1.0, 1.0);
            sum.push(r, n * load + along * f.x);
            sum.push(r + up * (LEANS * height), across * f.y);
            w.spin = turning / spec.wheel_radius;
            w.angle = (w.angle + w.spin * dt) % std::f32::consts::TAU;
            (w.compression, w.load, w.grounded, w.surface) = (foot.comp, load, true, foot.surface);
            self.wheels[i] = w;
        }
        self.follow(input, sum);
    }

    /// Ease the body towards the bend it is being steered round, as far as the
    /// ground would let any rover follow it.
    fn follow(&self, input: &Controls, sum: &mut Forces) {
        let speed = self.speed();
        if self.grounded_wheels() < 3 || speed.abs() < 0.8 || (input.handbrake && input.steer != 0.0) {
            return;
        }
        let grip = self.wheels.iter().map(|w| self.spec.holds(w.surface)).sum::<f32>() * 0.25;
        let tightest = speed.abs() * self.spec.lock.tan() / self.spec.wheelbase();
        let bend = input.steer.clamp(-1.0, 1.0) * (grip * GRAVITY / speed.abs()).min(tightest) * speed.signum();
        let up = self.up();
        let turning = -self.ang.dot(up);
        let firm = grip * ((speed.abs() - 0.8) / 2.0).min(1.0);
        sum.torque -= up * ((bend - turning) * FOLLOWS * firm * self.spec.inertia().y);
    }

    /// Out of its depth it bobs, and the fat tyres turn into poor paddles.
    fn paddle(&self, sum: &mut Forces) {
        // On floats it sits so high that a little under is all there is.
        let afloat = self.afloat * self.spec.paddles;
        if afloat <= 0.2 {
            return;
        }
        let ahead = self.forward();
        sum.force += Vec3::new(ahead.x, 0.0, ahead.z) * (PADDLES * self.throttle * afloat);
        sum.torque -= Vec3::Y * (self.steer * 9.0 * afloat.min(1.0));
    }
}
