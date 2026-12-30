// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The running gear: steering, springs, shafts and brakes, and the step that
//! puts them together with the body.

use super::*;
use crate::world::Obstacle;
use glam::Vec3Swizzles;

/// The steepest edge a wheel will be lifted over: how much of the way it
/// pushes has to be up along the strut.
const CLIMBABLE: f32 = 0.15;
/// A steep edge lifts a wheel in no time at all. This is as much of that as
/// the tyre passes on to the strut.
const STEEPEST: f32 = 0.5;
/// The stop a strut comes up against, N/m and N s/m.
const STOP: f32 = 60_000.0;
const STOP_D: f32 = 300.0;

/// What passes between the front pair and the back for each rad/s one gets
/// ahead of the other, N m, and the most of it.
const COUPLING: f32 = 0.2;
const COUPLED: f32 = 7.0;
/// What an open differential passes to its slower wheel anyhow, N m: it is old
/// and full of cold grease.
const STIFF: f32 = 0.9;

/// How quickly the pedal and the wheels follow the driver's hands: full
/// travels a second, and rad/s.
const FOLLOWS: f32 = 14.0;
const STEERS: f32 = 6.0;
/// Between these speeds, m/s, the steering goes from pointing the wheels to
/// leaning on them: at a walk the driver sets an angle, and at speed how much
/// harder than straight ahead the front tyres are asked to work.
const POINTS: f32 = 1.4;
const LEANS: f32 = 4.0;
/// Full lock asks for no more than this share of the hold there is.
const LEAVES: f32 = 0.45;
/// How far the front wheels swing by themselves to the way the nose is
/// really going, as a caster does. This is what catches a slide.
const CASTER: f32 = 0.9;
/// With nobody steering it holds the line it was on: how hard the front
/// wheels answer each radian off it, and the most they will do about it.
const KEEPS: f32 = 1.6;
const KEEPS_MOST: f32 = 0.35;
/// How much they lean against the nose coming round any faster than it was
/// asked to, rad for each rad/s.
const STEADIES: f32 = 0.07;
/// The slide that full lock asks for, radians. With the tail out further than
/// this the front wheels stop pulling the nose round and start to hold it, so
/// a slide settles there and does not turn into a spin.
const HOLDS: f32 = 0.42;
/// The motor holds back this much of its torque with the pedal let go.
const COASTS: f32 = 0.36;
/// And at a crawl this much more, so that a light foot stops where it means to.
const SETTLES: f32 = 0.5;
/// How much faster than the ground a driven tyre may run before the motor
/// starts to ease it, m/s, and more for each m/s it is going.
const SPINS: f32 = 1.0;
const SPINS_MORE: f32 = 0.3;
/// Pulling away with the wheel turned it is let off this much less, or the tail
/// would be round before the rover was going anywhere.
const SPINS_TURNED: f32 = 0.6;
/// The front pair is let off much less: it has the steering to do as well.
const SPINS_FRONT: f32 = 0.35;
const PARKED_NM: f32 = 14.0;
/// The lever lets a wheel drag this many times further behind the ground than
/// where it holds best, when the driver is steering. Locked solid it would
/// push nowhere but back, and the tail would come right round.
const DRAGS: f32 = 1.8;
/// With the tail this far out, radians, the motor starts to ease, and by the
/// second it has little left to push it further with.
const SIDEWAYS: (f32, f32) = (0.6, 1.1);
/// At speed the back tyres hold this much less than the front, so that it is
/// the tail that goes first and the driver who decides how far.
const TAIL: f32 = 0.13;

/// From nothing at a walk to one at speed: how much of the above there is.
fn quick(speed: f32) -> f32 {
    let t = ((speed - POINTS) / (LEANS - POINTS)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where one wheel stands this step.
#[derive(Clone, Copy)]
struct Footing {
    at: Vec3,
    normal: Vec3,
    surface: Surface,
    /// Standing on some thing, and not the ground.
    on_thing: bool,
    worn: f32,
    trod: (f32, f32),
    /// The top of the loose layer there.
    top: f32,
    /// How far the strut is pushed up, and how much further it would have to be.
    comp: f32,
    beyond: f32,
}

impl Rover {
    pub(super) fn hub_local(&self, i: usize) -> Vec3 {
        self.spec.wheels[i].attach - Vec3::Y * (self.spec.strut - self.wheels[i].compression)
    }

    /// The shape of a tyre, turned as its wheel is.
    pub(super) fn tread(&self, steer: f32) -> Tread {
        Tread { radius: self.spec.wheel_radius, half: self.spec.tyre_half(), axle: self.rot * (Quat::from_rotation_y(-steer) * Vec3::X) }
    }

    /// Where the driver's hands leave the front wheels.
    fn work_the_rack(&mut self, steer: f32, dt: f32) {
        let axle = self.pos + self.rot * Vec3::new(0.0, 0.0, self.spec.wheels[0].attach.z);
        let v = self.rot.inverse() * self.point_vel(axle);
        let lean = if v.z < 0.0 { quick(v.xz().length()) } else { 0.0 };
        // The most hold there is to be had, and no lock beyond it.
        let best = tyre::best_slip(self.wheels[0].surface).max(tyre::best_slip(self.wheels[1].surface));
        let most = self.spec.max_steer;
        let grip = self.wheels[0].surface.grip() * GRAVITY;
        // Nor a bend that would take all the tyres have and leave them
        // nothing to pull away with.
        let round = (LEAVES * grip * self.spec.build.wheelbase / v.length_squared().max(0.01)).atan().max(best * 1.1);
        let reach = (most + (best * 1.1 - most) * lean).min(round);
        let astray = v.x.atan2(-v.z);
        let steer = steer.clamp(-1.0, 1.0);
        let out = (-astray * steer.signum()).max(0.0);
        // At a walk, too, a tail that has stepped out has to be caught.
        let catches = lean.max((v.xz().length() - 0.5).clamp(0.0, 1.0) * (out / (HOLDS * 0.5)).min(1.0));
        let reach = reach * (1.0 - catches * (out / HOLDS).min(2.0));
        // As fast as a bend this hard comes round, when the tyres hold it.
        let turning = -self.ang.dot(self.up());
        let asked = steer * (grip / v.length().max(LEANS)).min(-v.z * most.tan() / self.spec.build.wheelbase).max(0.0);
        let rolling = (-v.z - 0.4).clamp(0.0, 1.0);
        let mut trim = (asked - turning) * STEADIES;
        if steer.abs() > 0.03 || rolling == 0.0 || turning.abs() > 1.5 {
            self.line = None;
        } else {
            let line = *self.line.get_or_insert(self.heading());
            let off = (line - self.heading() + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            trim += (off * KEEPS).clamp(-KEEPS_MOST, KEEPS_MOST);
        }
        let want = (steer * reach + astray.clamp(-most, most) * CASTER * catches + trim * rolling).clamp(-most, most);
        self.steer += (want - self.steer).clamp(-STEERS * dt, STEERS * dt);
    }

    /// What is under a wheel, if its strut reaches that far.
    fn footing(&self, i: usize, world: &World, near: &[&Obstacle]) -> Option<Footing> {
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
            let (high, low) = (reach - spec.build.springs.travel, hit.map_or(reach, |h| h.0));
            if low > high
                && let Some((t, n)) = round.rests(ob, hub(high), hub(low))
                && n.dot(up) > CLIMBABLE
            {
                hit = Some((high + (low - high) * t, Some((n, ob.look))));
            }
        }
        let (t, on) = hit?;
        let at = on.map_or(top - up * t, |(n, _)| hub(t) - n * round.reach(n));
        let ground = world.ground(at.x, at.z);
        let squeeze = reach - t;
        let comp = squeeze.min(spec.build.springs.travel);
        let on_thing = on.is_some();
        Some(Footing {
            at,
            normal: on.map_or_else(|| world.normal(at.x, at.z), |on| on.0),
            surface: if on.is_some_and(|on| on.1 == Look::Rock) { Surface::Rock } else { ground.surface },
            on_thing,
            worn: if on_thing { 0.0 } else { ground.worn },
            trod: if on_thing { (1.0, 1.0) } else { ground.footing() },
            top: if on_thing { at.y } else { ground.height },
            comp,
            beyond: squeeze - comp,
        })
    }

    pub(super) fn advance(&mut self, world: &World, input: &Controls, dt: f32, air: Air, still: bool) {
        let spec = self.spec.clone();
        let speed = self.speed();
        // The driver's hands: quick, but not instant.
        let pedal = input.throttle.clamp(-1.0, 1.0);
        self.throttle += (pedal - self.throttle).clamp(-FOLLOWS * dt, FOLLOWS * dt);
        self.work_the_rack(input.steer, dt);

        let live = !self.flooded;
        // A drive that has had water in it comes back weak and misses
        // beats, fewer and shorter as the last of the damp leaves it.
        let wetness = (self.damp / Rover::WAKES).min(1.0);
        self.cough = if self.damp > 0.0 { self.cough + dt } else { 0.0 };
        let beat = (self.cough * 7.3).sin() * (self.cough * 2.9).sin() + 0.35 * (self.cough * 17.0).sin();
        self.coughing = live && self.damp > 0.0 && beat > 1.05 - 0.8 * wetness;

        let mut sum = Forces { force: std::mem::take(&mut self.push), torque: std::mem::take(&mut self.twist) };
        let mut bump = Bump::default();
        let mut work = Work::default();
        // What stands close enough for any part of it to touch.
        let near: Vec<_> = world
            .solids_near(self.pos.x, self.pos.z)
            .filter(|_| !still)
            .filter(|ob| ob.to_local(self.pos).abs().cmple(ob.half * 1.1 + Vec3::splat(1.0)).all())
            .collect();
        if !still {
            work = self.turn_wheels(world, input, &near, &mut sum, &mut bump, air, dt);
        }
        for w in &mut self.wheels {
            w.angle = (w.angle + w.spin * dt) % std::f32::consts::TAU;
        }
        self.drive.warm(work.waste, speed, dt);
        // Sense retarding torque at grounded hubs, including lift-off braking.
        // Two thresholds (m/s² equivalent) keep chatter out of the lamps.
        let slowing = -work.hubs * speed.signum() / (spec.wheel_radius * spec.mass);
        self.braking = speed.abs() > 0.2 && (input.handbrake || slowing > if self.braking { 0.4 } else { 0.9 });

        if !still {
            let wet = self.meet_ground(world, &mut sum, &mut bump, dt);
            self.meet_things(&near, &mut sum, &mut bump, dt);
            self.soak(wet, air.rain, dt);
            self.integrate(sum, dt);
        } else {
            self.soak(0.0, air.rain, dt);
            (self.vel, self.ang) = (Vec3::ZERO, Vec3::ZERO);
        }
        self.feed(work, air, speed, live, dt);
        self.odometer += self.vel.length() * dt;
        (self.knock, self.knock_at, self.struck, self.scraping) = (bump.knock, bump.at, bump.struck, bump.scraping);
    }

    /// Every wheel's spring, tyre, motor and brake for a step.
    #[allow(clippy::too_many_arguments)]
    fn turn_wheels(&mut self, world: &World, input: &Controls, near: &[&Obstacle], sum: &mut Forces, bump: &mut Bump, air: Air, dt: f32) -> Work {
        let spec = self.spec.clone();
        let springs = spec.build.springs;
        let up = self.up();
        let speed = self.speed();
        let mut work = Work::default();
        // A flat battery still crawls home.
        let wetness = (self.damp / Rover::WAKES).min(1.0);
        let power = if self.flooded || self.coughing {
            0.0
        } else if !self.powered() {
            0.12
        } else {
            (1.0 - 0.4 * wetness) * power::vigour(self.volts)
        };
        let strength = self.drive.strength();
        let along = self.rot.inverse() * self.vel;
        let astray = if along.length() > 1.0 && along.z < 0.0 { along.x.abs().atan2(-along.z) } else { 0.0 };
        let gathers = 1.0 - 0.85 * ((astray - SIDEWAYS.0) / (SIDEWAYS.1 - SIDEWAYS.0)).clamp(0.0, 1.0);
        let free = spec.free_speed * power::pace(self.volts);
        // Parked: the motor holds the wheels.
        let slow = speed.abs() < 0.35;
        let idle = self.throttle.abs() < 0.03 && input.throttle == 0.0;
        let parked = slow && (input.handbrake || (self.hauling.is_none() && idle));

        for (w, ws) in self.wheels.iter_mut().zip(&spec.wheels) {
            w.steer = w.bent + if ws.steers { self.steer } else { 0.0 };
        }
        let feet: Vec<Option<Footing>> = (0..self.wheels.len()).map(|i| self.footing(i, world, near)).collect();
        let pushed = |i: usize| feet[i].map_or(0.0, |f| f.comp);
        // Through an open differential the motor turns at the average of its wheels.
        let turned: Vec<f32> = self.wheels.iter().zip(&spec.wheels).filter(|(_, ws)| ws.driven).map(|(w, _)| w.spin).collect();
        let shaft = turned.iter().sum::<f32>() / turned.len().max(1) as f32;
        let asked = self.drive.torque(self.throttle, shaft / free);
        let braking = self.throttle.abs() > 0.02 && asked * shaft < 0.0;

        for (i, ws) in spec.wheels.iter().enumerate() {
            let mut w = self.wheels[i];
            // What turns it: the motor, or the brakes against it. With the
            // pedal let go the motor drags, and the brakes hold it at a stop.
            let mut drive = power
                * if self.throttle.abs() <= 0.02 {
                    -(COASTS + SETTLES * (1.0 - speed.abs() / 1.5).max(0.0)) * spec.pull(i) * (w.spin / 5.0).clamp(-1.0, 1.0)
                } else if braking {
                    let hold = self.drive.torque(self.throttle, w.spin / free);
                    if hold * w.spin < 0.0 { spec.brake(i) * strength * hold } else { 0.0 }
                } else {
                    spec.pull(i) * strength * asked * gathers
                };
            // Hauled on the arm with no throttle, a wheel is a ratchet.
            let ratchet = self.hauling.is_some_and(|way| slow && input.throttle == 0.0 && w.spin * way < -0.2);
            // Pulled straight, the handbrake is a brake on every wheel. With
            // the wheel turned it is let off the front pair, which has the
            // steering to do, and it is the back that drags.
            let steered = input.steer.abs().min(1.0);
            let lever = input.handbrake && !(ws.steers && steered > 0.9);
            let mut resist = if parked || ratchet || lever { PARKED_NM } else { 0.0 };

            let mut ground_torque = 0.0;
            w.skid = None;
            if let Some(foot) = feet[i] {
                let r = foot.at - self.pos;
                let v = self.vel + self.ang.cross(r);
                let n = foot.normal;
                let vn = v.dot(n);
                // The spring only pushes along its strut. The edge of a step
                // pushes back square to itself, so partly against the way
                // the wheel is going, and harder the steeper it is.
                let lean = if foot.on_thing { n.dot(up).max(STEEPEST) } else { 1.0 };
                let damper = if vn < 0.0 { springs.bump } else { springs.rebound };
                let stop = if foot.beyond > 0.0 { STOP * foot.beyond - STOP_D * vn } else { 0.0 };
                let level = springs.bar * (foot.comp - pushed(i ^ 1));
                let load = ((springs.rate * foot.comp + level + stop - damper * vn) / lean).clamp(0.0, spec.mass * GRAVITY * 12.0);
                if foot.beyond > 0.0 && vn < -1.2 {
                    bump.knock = bump.knock.max(-vn * 0.5);
                    let others = (0..feet.len()).filter(|&j| j != i && feet[j].is_some()).count();
                    w.take(-vn, v.dot(self.rot * Vec3::X), others);
                }
                // The tyre's own axes on the ground.
                let aim = self.rot * (Quat::from_rotation_y(-w.steer) * Vec3::NEG_Z);
                let along = (aim - n * aim.dot(n)).normalize_or_zero();
                let across = along.cross(n);
                let roll = w.spin * spec.wheel_radius;
                let v_along = v.dot(along);
                let slide = Vec2::new(v_along - roll, v.dot(across));
                let ground = spec.build.tyre.on(foot.surface, air.wet, foot.worn, foot.trod, load * if ws.steers { 1.0 } else { 1.0 - TAIL * quick(speed) });
                let (f, sliding) = ground.pull(&mut w.tread, slide, roll, dt);
                // A wheel that has stopped turning neither slows the rover
                // well nor holds it straight, so the brakes stop short of
                // that. The lever does not, if the driver is steering: that
                // is how to bring the tail round.
                let spare = (ground.limit * ground.limit - f.y * f.y).max(0.0).sqrt() * spec.wheel_radius;
                if !slow {
                    let way = v_along.signum();
                    let most = 0.92 * spare;
                    if drive * way < 0.0 {
                        drive = drive.clamp(-most, most);
                    }
                    if lever {
                        let behind = (v_along - roll) * way / v_along.abs().max(1.0);
                        let lock = (PARKED_NM - most).max(0.0) * (1.0 - behind / (DRAGS * ground.peak)).clamp(-1.0, 1.0);
                        resist = if ws.steers { most * 0.8 * (1.0 - steered) } else { (most * (0.72 + 0.28 * steered) + lock * steered).max(0.0) };
                    }
                }
                // A tyre running away from the ground under it is eased, not
                // stopped: on anything loose there is always some spin in it.
                if ws.driven && !braking && drive * self.throttle > 0.0 {
                    let runs = (roll - v_along) * drive.signum();
                    let turned = 1.0 - SPINS_TURNED * steered * (1.0 - quick(speed));
                    let may = (SPINS + SPINS_MORE * v_along.abs()) * if ws.steers { SPINS_FRONT } else { turned };
                    drive *= 1.0 - ((runs - may) / may).clamp(0.0, 1.0);
                }
                work.hubs += drive;
                w.slip = if sliding { slide.length() } else { 0.0 };
                if sliding {
                    w.skid = Some(Skid { surface_point: Vec3::new(foot.at.x, foot.top, foot.at.z), normal: n, velocity: along * slide.x + across * slide.y });
                }
                // Rolling resistance drags on the machine itself: soft ground
                // has to be pushed aside whether or not the wheel is turning.
                let drag = -ground.drag * (v_along / 0.25).clamp(-1.0, 1.0);
                sum.push(r, n * load + along * (f.x + drag) + across * f.y);
                ground_torque = -f.x * spec.wheel_radius;
                (w.compression, w.load, w.grounded, w.surface) = (foot.comp, load, true, foot.surface);
            } else {
                w.compression = (w.compression - 1.5 * dt).max(0.0);
                (w.load, w.slip, w.grounded, w.tread) = (0.0, 0.0, false, Vec2::ZERO);
            }
            // A single pulse can spin a light wheel past the speed that is
            // asked for, and put the brakes on next step.
            if ws.driven && !braking && self.throttle.abs() > 0.02 {
                let most = (self.throttle * free - shaft).abs() * spec.wheel_inertia / dt;
                drive = drive.clamp(-most, most);
            }
            if ws.driven && !braking {
                work.effort += drive / (spec.build.motor.torque * strength);
                // More comes out of the battery than reaches the road, and a
                // little goes back in when the road turns the motor.
                let shaft_w = drive * w.spin;
                work.watts += if shaft_w > 0.0 { shaft_w / 0.8 } else { shaft_w * 0.3 };
            }
            w.spin += (drive + ground_torque) / spec.wheel_inertia * dt;
            let stops = resist / spec.wheel_inertia * dt;
            w.spin = if w.spin.abs() <= stops { 0.0 } else { w.spin - stops * w.spin.signum() };
            self.wheels[i] = w;
        }
        self.share_out(dt);
        work.waste = spec.build.motor.waste * work.effort * work.effort;
        work.watts += work.waste;
        work
    }

    /// What the shafts carry from one wheel to another.
    fn share_out(&mut self, dt: f32) {
        let give = dt / self.spec.wheel_inertia;
        if self.spec.all_driven() {
            let ahead = (self.wheels[0].spin + self.wheels[1].spin - self.wheels[2].spin - self.wheels[3].spin) * 0.5;
            let step = (COUPLING * ahead).clamp(-COUPLED, COUPLED) * 0.5 * give;
            for (i, w) in self.wheels.iter_mut().enumerate() {
                w.spin += if i < 2 { -step } else { step };
            }
        }
        for (pair, ws) in self.wheels.chunks_exact_mut(2).zip(self.spec.wheels.chunks_exact(2)) {
            if ws[0].driven {
                let step = STIFF * ((pair[0].spin - pair[1].spin) / 3.0).clamp(-1.0, 1.0) * give;
                pair[0].spin -= step;
                pair[1].spin += step;
            }
        }
    }

    /// The battery, and all that draws on it.
    fn feed(&mut self, work: Work, air: Air, speed: f32, live: bool, dt: f32) {
        // The motor draws straight on the battery. The camera with its wiper
        // and the lamps share the converter.
        let fed = if live { self.fed() } else { 0.0 };
        let mut converter_w = if !self.coughing && fed > 0.0 { 9.0 } else { 0.0 };
        converter_w += self.glass.step(&self.wheels, fed > 0.0, dt, air.rain, speed.max(0.0));
        // Return the switch to automatic when daylight catches up.
        if self.head_override == Some(self.dusk(air.light)) {
            self.head_override = None;
        }
        let (head, reverse) = self.lamps(air.light);
        for (on, watts) in [(head, 12.0), (self.brake_lights(), 4.0), (reverse, 4.0)] {
            if on {
                converter_w += watts;
            }
        }
        self.power_w = work.watts + converter_w;
        // The voltage follows the load about as quickly as a lamp dims.
        let ease = (dt / 0.1).min(1.0);
        self.volts += (self.spec.build.pack.under(self.charge(), self.power_w) - self.volts) * ease;
        self.rail += (power::rail(self.volts, converter_w) - self.rail) * ease;
        let full = self.spec.battery_wh;
        let draw = self.power_w * dt / 3600.0 + self.energy_error_wh;
        let next = (self.battery_wh - draw).clamp(0.0, full);
        self.energy_error_wh = if next > 0.0 && next < full { draw - (self.battery_wh - next) } else { 0.0 };
        self.battery_wh = next;
    }
}

/// What the motor did in one step.
#[derive(Clone, Copy, Default)]
struct Work {
    /// Torque on the hubs of the wheels that are down, N m.
    hubs: f32,
    /// How much of its standstill torque the motor gave, -1..1.
    effort: f32,
    /// What it drew, W, and how much of that went to heat.
    watts: f32,
    waste: f32,
}
