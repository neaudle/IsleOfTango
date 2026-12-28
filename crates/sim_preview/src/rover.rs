//! A hand-driven cooler. Cargo belongs to the simulation from the end of
//! pickup through delivery, including a spill or a break to watch a story.
//! The preview owns the real-time motion and the bag's position.
use crate::{
    bridge::{Cmd, Feed},
    scene, terrain, water,
};
use bevy::prelude::*;
use bevy_egui::egui;

mod air;
mod alone;
mod gestures;
mod board;
mod braking;
mod scrub;
mod shove;
mod mire;
mod lead;
mod body;
mod calls;
mod camera;
mod chart;
mod console;
mod direct;
mod finds;
mod guide;
mod hand;
mod handoff;
mod keys;
mod kit;
mod knock;
mod mend;
mod pace;
mod pile;
mod stray;
mod plate;
mod range;
mod traction;
mod wait;
use hand::assist::Hoist;
pub use alone::{menu, status};
pub use direct::{direct, direct_begin};
pub use finds::{beam, beam_build, relics};
pub use lead::leads;
pub use camera::sight;
pub(crate) use knock::{cars, into};
pub use wait::{Halts, halted};
pub use handoff::{Takers, taking};

fn ground(feed: &Feed, p: Vec3) -> Vec3 {
    // The road bed where there is one: the bot rides the gravel, not the
    // turf under it.
    // The deck of the old loading ramp is ground too, where it stands.
    crate::ramp::over(feed, p.with_y(crate::roadbed::ground(feed, p.x as f64, p.z as f64)))
}

fn dock(feed: &Feed, id: usize) -> Vec3 {
    let room = &feed.data.rooms[id];
    let offset = if room.outdoor {
        Vec3::X * 3.
    } else {
        scene::facing(&feed.data, id)
            * Vec3::new(room.door_x as f32, 0., room.depth as f32 * 0.5 + 4.)
    };
    ground(feed, scene::center(room) + offset)
}

const REACH: f32 = 2.2;
const BAY_LENGTH: f32 = 1.75;

// Reserve the whole strip from the rear wheels to just beyond the sack.
fn bay_clearance(bot: Vec3, dir: Vec3, people: &[Vec3]) -> f32 {
    people
        .iter()
        .map(|p| {
            let delta = *p - bot;
            let along = delta.dot(dir).clamp(-0.5, BAY_LENGTH + 0.6);
            (delta - dir * along).length()
        })
        .fold(f32::INFINITY, f32::min)
}

impl Rover {
    /// A rehearsal rig has the wheel (`stage_drive`).
    pub(crate) fn rehearsed(&self) -> bool {
        self.rig && !self.active
    }

    /// Where the bot stands in the world, once it has been put there.
    pub(crate) fn standing_at(&self) -> Option<Vec3> {
        self.initialized.then_some(self.pos)
    }
}

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Rover {
    pub active: bool,
    pub requested: bool,
    pub park: bool,
    pub requested_stop: Option<usize>,
    calls: calls::Calls,
    plate: plate::Plates,
    initialized: bool,
    depot_pad: Vec3,
    pos: Vec3,
    yaw: f32,
    speed: f32,
    wheel: f32,
    /// Looking out from the bot's own lens instead of from behind it.
    cockpit: bool,
    #[serde(skip)]
    cam: camera::Chase,
    overview: bool,
    stop: usize,
    #[serde(skip)]
    walls: Vec<scene::Footprint>,
    lift: Option<Lift>,
    hand: hand::Hand,
    #[serde(skip)]
    pointer: hand::Pointer,
    /// A sign to make this frame, for whoever drives without a mouse.
    #[serde(skip)]
    cue: Option<gestures::Sign>,
    blocked: bool,
    slipping: bool,
    grip: traction::Grip,
    motor_target: f32,
    scrub: scrub::Scrub,
    body: Quat,
    spill: Option<Vec3>,
    shift: Vec3,
    drift: Vec3,
    cinema: bool,
    bumps: knock::Bumps,
    #[serde(default)]
    shove: shove::Shove,
    #[serde(default)]
    mire: mire::Mire,
    #[serde(default)]
    lead: lead::Docking,
    detour: Option<(usize, u64)>,
    #[serde(skip)]
    signals: gestures::Signals,
    gear: kit::Gear,
    pace: pace::Pace,
    alone: alone::Alone,
    direct: direct::Direct,
    pile: pile::Pile,
    #[serde(default)]
    stray: stray::Stray,
    #[serde(skip)]
    console: console::Console,
    /// Who gave up waiting for the bot, and for how many more seconds.
    snubbed: Vec<(usize, f32)>,
    handoff: handoff::Handoff,
    air: air::Air,
    finds: finds::Finds,
    springs: traction::Springs,
    mend: mend::Mending,
    /// The brake is on, or the motor is pulling against the way it rolls.
    stopping: bool,
    /// The range box and its lever.
    gearbox: range::Shift,
    /// Driven by a rehearsal rig, not by the player.
    #[serde(skip)]
    rig: bool,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Lift {
    unload: bool,
    motion: Hoist,
}

impl Rover {
    pub(crate) fn validate_save(&self, sim: &sim_core::Sim) -> Result<(), String> {
        if self.active && !self.initialized
            || self.initialized && self.stop >= sim.salt_stops().len()
        {
            return Err("Invalid rover destination".into());
        }
        Ok(())
    }

    pub(crate) fn restored(&mut self, feed: &Feed) {
        if self.initialized {
            self.walls = scene::ground_footprints(&feed.data);
        }
        if self.active {
            // Rebuild the lens on the first frame without grounding an airborne rover.
            self.chase_reset();
            self.requested = true;
        }
    }

    fn start(&mut self, feed: &Feed) {
        self.init(feed);
        if let Some(index) = self.requested_stop.take() {
            self.stop = index;
        }
        self.air_ground(feed);
        self.settle(feed);
        self.active = true;
    }

    /// Put the bot in the world, at the depot, the first time it is wanted.
    fn init(&mut self, feed: &Feed) {
        if !self.initialized {
            self.walls = scene::ground_footprints(&feed.data);
            self.stop = feed
                .view
                .salt_stops
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| (!s.space, s.bags))
                .unwrap()
                .0;
            let stop = feed.view.salt_stops[self.stop];
            let depot = dock(feed, stop.depot);
            let dir = (dock(feed, stop.station) - depot)
                .with_y(0.)
                .normalize_or_zero();
            self.yaw = (-dir.x).atan2(-dir.z);
            // Keep the approach pointed down the route. Choose the loading
            // bay once so a passing crowd can't move the pad during a lift.
            let people: Vec<_> = feed
                .data
                .people
                .iter()
                .enumerate()
                .filter(|(_, p)| p.is_active())
                .map(|(i, _)| crate::location(feed, i))
                .filter(|p| p.distance_squared(depot) < 100.)
                .collect();
            let side = dir.cross(Vec3::Y);
            let parked = knock::cars(feed);
            let mut best = -1.;
            for offset in (0..=16).flat_map(|i| [i as f32 * 0.5, i as f32 * -0.5]) {
                let pad = ground(feed, depot + side * offset);
                let bot = ground(feed, pad - dir * BAY_LENGTH);
                if !self.clear(bot)
                    || !self.clear(pad)
                    || (bot.y - pad.y).abs() > 0.25
                    || !knock::off_cars(&parked, bot, 0.8)
                    || !knock::off_cars(&parked, pad, 0.7)
                {
                    continue;
                }
                // A van parked beside the bay fills the view as surely as a
                // person standing in it: count a vehicle's distance too.
                let berth = [4., 3., 2.2, 1.6, 1.1]
                    .into_iter()
                    .find(|&m| knock::off_cars(&parked, bot, m) && knock::off_cars(&parked, pad, m))
                    .unwrap_or(0.7);
                let space = bay_clearance(bot, dir, &people).min(berth / 2.4);
                if space > best {
                    self.pos = bot;
                    self.depot_pad = pad;
                    best = space;
                }
                if space >= 1.25 {
                    break;
                }
            }
            if best < 0. {
                self.depot_pad = depot;
                self.pos = ground(feed, depot - dir * 1.4);
            }
            self.bumps.home = Some((self.pos, self.yaw));
            self.initialized = true;
            self.settle(feed);
        }
    }

    fn target(&self, feed: &Feed) -> Vec3 {
        if let Some(bag) = self.spill {
            return bag;
        }
        if let Some(at) = self.find_target(feed) {
            return at;
        }
        if let Some(at) = self.plate_target(feed) {
            return at;
        }
        let s = feed.view.salt_stops[self.stop];
        if feed.view.rover_loaded {
            dock(feed, s.station)
        } else {
            self.depot_pad
        }
    }

    fn clear(&self, p: Vec3) -> bool {
        p.y > water::LEVEL + 0.1
            && !self.walls.iter().any(|f| {
                // Reject distant buildings before rotating into each doorway's frame.
                let delta = p - f.centre;
                if delta.x.abs().max(delta.z.abs()) > f.half.x + f.half.y + 1.2 {
                    return false;
                }
                let q = Quat::from_rotation_y(-f.yaw) * delta;
                q.x.abs() < f.half.x + 0.6 && q.z.abs() < f.half.y + 0.6
            })
    }

    fn roll(&mut self, feed: &Feed, throttle: f32, turn: f32, brake: bool, dt: f32) {
        if self.flying() {
            // Nothing under the wheels to steer, drive or brake with.
            return self.fly(feed, dt);
        }
        let old_velocity = self.velocity();
        // Fat tyres scrub: it comes round like a barge.
        let helm = if self.find_floats(feed) { 0.62 } else { 1. };
        self.yaw += turn * dt * 2.0 * helm / (1. + self.speed.abs() * 0.12);
        let load = self.loads(feed);
        let laden = load > 0.;
        // Every dent costs speed and drags the steering to one side.
        let dents = feed.view.rover_dents.min(sim_core::BENT);
        let h = self.handling(feed);
        let top = if laden { h.top * 0.75 } else { h.top } * [1., 0.85, 0.7, 0.3][dents as usize];
        // Every bag on top is more for the motor to shift.
        let top = top * (1. - 0.04 * self.pile_up(feed) as f32);
        // Gravel rolls easily; open turf drags at the wheels.
        let (grip, drag) = self.purchase(feed, self.pos, load);
        let top = top * drag * self.mire_drag(feed);
        self.grip = grip;
        self.yaw -= f32::from(dents) * 0.02 * self.speed * dt;
        self.stopping = brake || throttle * self.speed < -0.2;
        // The range and the hill decide what the throttle is worth.
        let (wanted, acceleration) = match self.drive_through(feed, throttle, top, &h, dt) {
            _ if brake => (0., h.brake),
            through => through,
        };
        self.motor_target = wanted;
        if self.mire_holds(feed, throttle, dt) {
            return;
        }
        self.steer(old_velocity, wanted, acceleration, dt);
        let step = self.velocity() * dt;
        let next = ground(feed, self.pos + step);
        // Sample ahead by half a wheelbase even when starting from rest.
        // A tiny frame step must not let us creep up a cliff.
        let run = step.length().max(0.33);
        let rise = ground(feed, self.pos + step.normalize_or_zero() * run).y - self.pos.y;
        let grade = rise / run;
        let limit = self.grip.grade;
        // A wall stops it. A drop does not: it goes off the edge (`air`).
        // Boards give way to a bot that is going fast enough (`mend`).
        let fenced = self.shed_blocks(feed, next, step);
        let next = if fenced { next } else { ground(feed, next + self.shed_shift()) };
        self.blocked = fenced || !self.clear(next) || grade > 1.15;
        // Carry momentum across a short steep patch, forwards or backwards.
        // Only cancel drive actually applied this frame, never charge a
        // second braking impulse for climbing with the brakes on.
        let speed = self.velocity().length();
        let steep = !self.blocked && grade > limit;
        self.slipping = steep && speed <= 1.5;
        if steep && !self.slipping {
            let coast = speed.min(old_velocity.length());
            let left = (coast - 9.81 * grade * dt).max(0.);
            self.set_velocity(self.velocity() * (left / speed));
        }
        if self.slipping {
            let tread = throttle * 14. * traction::RADIUS;
            self.wheel -= tread * dt / traction::RADIUS;
            self.set_velocity(Vec3::ZERO);
            self.scour(feed, tread, dt);
            self.contact(feed, dt);
            return;
        }
        if self.blocked {
            // The load goes over the lip and the bot comes back off the
            // wall. Keep the bag on the reachable side of the impact even
            // at a shoreline or a building corner.
            self.wall(feed, step);
        } else {
            // Under hard braking the wheels slow faster than the chassis
            // when the surface cannot supply the requested deceleration.
            let tread = if brake {
                self.speed * (self.grip.acceleration / h.brake).clamp(0., 1.)
            } else {
                self.speed + throttle * self.gearbox.spin * 2.5
            };
            self.wheel -= tread * dt / traction::RADIUS;
            self.scour(feed, tread, dt);
            self.pos = self.ride(feed, next, dt);
            self.odometer(feed, step.length());
        }
        self.contact(feed, dt);
        // A shallow tray and elastic straps. Integrate relative to the
        // cooler so braking sends the load forward and turning banks it.
        if laden && self.spill.is_none() {
            let relative =
                Quat::from_rotation_y(-self.yaw) * (old_velocity - self.velocity());
            self.drift += relative;
            let sway = h.sway;
            let steps = (dt * 100.).ceil().max(1.) as u32;
            let h = dt / steps as f32;
            for _ in 0..steps {
                self.drift -= (self.shift * 95. + self.drift * 10.) * h;
                self.shift = (self.shift + self.drift * h).clamp_length_max(sway);
            }
        } else {
            self.shift = Vec3::ZERO;
            self.drift = Vec3::ZERO;
        }
    }

    // A crew can take the last bag or fill the shelf while we aim.
    // A spilled bag is already ours, even if the depot has since run out.
    fn ready(&self, feed: &Feed) -> bool {
        // A part on the tray, or one being fetched, is the errand: no salt.
        if self.spill.is_none() && (self.find_busy(feed) || self.find_target(feed).is_some()) {
            return false;
        }
        if self.spill.is_none() && self.plating(feed) {
            return self.plate_ready(feed);
        }
        self.can_transfer(feed.view.salt_stops[self.stop], feed.view.rover_loaded)
    }

    fn can_transfer(&self, stop: sim_core::SaltStop, loaded: bool) -> bool {
        self.spill.is_some()
            || if loaded {
                stop.space
            } else {
                stop.available > 0
            }
    }

    fn finish(&mut self, feed: &Feed, unload: bool) {
        if self.spill.is_none() && self.plating(feed) {
            return self.plate_finish(feed);
        }
        if self.spill.take().is_none() {
            let sent = feed.input.try_send(Cmd::Rover {
                station: feed.view.salt_stops[self.stop].station,
                unload,
                request: self.calls.request(feed, self.stop),
            });
            if sent.is_ok() && unload {
                self.calls.sent(self.stop, feed.view.rover_deliveries);
            }
        }
    }

    fn tray(&self) -> Vec3 {
        self.seat() + self.body * (Vec3::new(0., 0.8, 0.18) + self.shift)
    }

    fn pad_bag(&self, feed: &Feed) -> Vec3 {
        let lift = if self.spill.is_some() {
            0.16
        } else if feed.view.rover_meal.is_some() {
            // Held up to the hands of whoever it is for.
            0.9
        } else {
            0.28
        };
        self.target(feed) + Vec3::Y * lift
    }

    fn assisting(&self) -> bool {
        self.lift.is_some() || self.pile_working() || self.find_heaving() || self.stray_working()
    }

    fn transfer_points(&self, feed: &Feed, unload: bool) -> (Vec3, Vec3) {
        if unload {
            let top = self.pile_up(feed).checked_sub(1)
                .map_or_else(|| self.tray(), |j| self.pile_at(feed, j));
            (top, self.pad_bag(feed))
        } else {
            (self.pad_bag(feed), self.tray())
        }
    }

    fn frame(&mut self, feed: &Feed, keys: &ButtonInput<KeyCode>, dt: f32) -> Transform {
        use KeyCode::*;
        self.scrub.step(dt);
        let sign = self.hand_step(feed, keys, dt).or(self.cue.take());
        let sign = self.mend_step(feed, sign, dt);
        let sign = self.signals_step(feed, sign, dt);
        self.street(feed, sign, dt);
        self.plate_street(feed, sign, dt);
        self.gear_step(feed, keys, dt);
        self.range_step(feed, keys, dt);
        self.halt_step(feed, dt);
        self.handoff_step(feed, dt);
        self.pile_step(feed, dt);
        self.stray_step(feed, dt);
        self.plate_ride(feed, dt);
        self.air_step(dt);
        self.shove_step(feed, dt);
        self.mire_step(feed, dt);
        self.finds_step(feed, keys, dt);
        if keys.just_pressed(KeyM) {
            self.overview = !self.overview;
        }
        if keys.just_pressed(KeyH) {
            self.console.help = !self.console.help;
        }
        if keys.just_pressed(KeyV) {
            self.cockpit = !self.cockpit;
            self.chase_reset();
        }
        let held = |k| u8::from(keys.pressed(k)) as f32;
        if self.held(feed) || self.pile_working() || self.find_heaving() || self.stray_working() {
            self.set_velocity(Vec3::ZERO);
        } else if self.lift.is_some() && (!self.ready(feed) || !self.claw_can_reach(self.pad_bag(feed))) {
            self.lift = None;
            self.hand.shut = false;
        } else if let Some(mut lift) = self.lift.take() {
            let (from, to) = self.transfer_points(feed, lift.unload);
            let kg = if feed.view.rover_meal.is_some() { 1. } else { knock::LOAD };
            if lift.motion.step(self, from, to, kg, dt) {
                self.set_down(feed, lift.unload, to);
            } else {
                self.lift = Some(lift);
            }
        } else {
            if keys.just_pressed(Tab) {
                self.next_destination(feed);
            }
            self.roll(
                feed,
                held(KeyW) - held(KeyS),
                held(KeyA) - held(KeyD),
                keys.pressed(Space),
                dt,
            );
            let serving = feed.view.rover_meal.is_some() && self.spill.is_none();
            let unload = (feed.view.rover_loaded || serving) && self.spill.is_none();
            let at = self.target(feed);
            if keys.just_pressed(KeyZ) && self.can_mend(feed) {
                self.set_velocity(Vec3::ZERO);
                let _ = feed.input.try_send(Cmd::RoverMend);
            } else if keys.just_pressed(KeyE) && self.stray_key(feed) {
                // Something off the back of a truck: up, down, or handed over.
            } else if keys.just_pressed(KeyE) && self.find_key(feed) {
                // A part off the ground, or handed in at the depot.
            } else if keys.just_pressed(KeyE) && self.pile_key(feed) {
                // One more on top, or one back on from the road.
            } else if keys.just_pressed(KeyE)
                && self.pos.distance(at) <= REACH
                && self.velocity().length() < 0.5
                && self.hand.idle()
                && self.ready(feed)
                && self.claw_can_reach(self.pad_bag(feed))
            {
                // The bot's own slow, sure lift, for when the claw is a bother.
                self.set_velocity(Vec3::ZERO);
                self.lift = Some(Lift {
                    unload,
                    motion: default(),
                });
            }
        }
        self.lead_step(feed, dt);
        self.springs_step(feed, dt);
        self.settle(feed);
        if !self.cockpit || self.assisting() {
            let driven = held(KeyW) + held(KeyS) + held(KeyA) + held(KeyD) > 0. || self.velocity().length() > 0.6;
            self.chase_view(feed, driven, dt)
        } else {
            let turn = self.body * Quat::from_rotation_y(self.cam.look.x);
            Transform::from_translation(self.seat() + self.body * Vec3::new(0.19, 1.02, -0.36))
                .looking_to(turn * Vec3::NEG_Z - Vec3::Y * (0.18 + self.cam.look.y * 0.5), Vec3::Y)
        }
    }
}

pub fn drive(
    v: &mut crate::View,
    feed: &Feed,
    watch: &mut crate::observer::Watch,
    keys: &ButtonInput<KeyCode>,
    dt: f32,
    camera: &mut Transform,
    lens: &mut Projection,
    flight: &mut crate::free_camera::Flight,
) -> bool {
    if std::mem::take(&mut v.rover.requested) && !feed.view.salt_stops.is_empty() {
        flight.hand_over(lens);
        v.rover.cinema = watch.cinema;
        watch.stop_tour(v);
        v.release_follow();
        v.embodiment = None;
        v.join = false;
        v.room = None;
        v.cut = false;
        v.atlas = false;
        v.peek = None;
        v.quiet_ui = false;
        // The island had it working: it is the driver's again, from where
        // it stands and with whatever is in its tray.
        if feed.view.rover_shift.as_ref().is_some_and(|s| s.placed()) {
            v.rover.alone_step(feed, 0.);
            let _ = feed.input.try_send(Cmd::RoverShift(None));
        }
        if !v.rover.active {
            v.rover.start(feed);
            v.rover.pace_start(feed);
        } else {
            let _ = feed.input.try_send(Cmd::Rate(1));
        }
        v.rover.chase_reset();
        *lens = Projection::Perspective(PerspectiveProjection {
            fov: 1.18,
            near: 0.05,
            far: 30000.,
            ..default()
        });
    }
    if !v.rover.active {
        v.rover.alone_step(feed, dt);
        return false;
    }
    // Leaving the wheel is a choice: Esc parks it, L leaves it working.
    let leave = !v.keyboard && keys.just_pressed(KeyCode::KeyL) && v.rover.can_leave(feed);
    if leave {
        v.rover.let_go(feed);
        v.rover.leave(feed);
    }
    if leave || std::mem::take(&mut v.rover.park) || keys.just_pressed(KeyCode::Escape) {
        v.rover.active = false;
        v.rover.overview = false;
        v.rover.stopping = false;
        v.rover.scrub = default();
        v.rover.set_velocity(Vec3::ZERO);
        v.rover.lift = None;
        // Let go of the wheel in mid-air and it is on the ground under it.
        v.rover.air_ground(feed);
        v.rover.let_go(feed);
        v.rover.pile_leave(feed);
        v.rover.stray_leave();
        *lens = scene::main_projection();
        watch.play_stories(v, feed);
        watch.cinema = v.rover.cinema;
        v.rover.pace_end(feed);
        v.rover.halt_end(feed);
        v.rover.handoff_end(feed);
        *camera = v.place_overhead(lens, false, 0., crate::free_camera::floor(feed));
        return true;
    }
    let idle = ButtonInput::default();
    v.rover.pace_step(feed, if v.keyboard { &idle } else { keys }, dt);
    *camera = v.rover.frame(feed, if v.keyboard { &idle } else { keys }, dt);
    v.aim = v.rover.pos;
    v.focus = v.aim;
    v.span = 45.;
    v.zoom = v.span;
    true
}

pub fn hud(ctx: &egui::Context, feed: &Feed, r: &Rover, project: impl Fn(Vec3) -> Option<egui::Pos2>) {
    // One strip: trouble when there is some, then the gauges and the keys
    // that do something now. Everything else is behind H.
    let frame = egui::Frame::new()
        .fill(crate::theme::NIGHT.gamma_multiply(0.9))
        .inner_margin(egui::Margin::symmetric(12, 7));
    let charging = r.charge_view(feed);
    egui::TopBottomPanel::bottom("rover").frame(frame).show_separator_line(false).show(ctx, |ui| {
        if !charging {
            r.pace_row(ui, feed);
        }
        r.gear_rows(ui, feed);
        r.plate_rows(ui, feed);
        r.knock_rows(ui, feed);
        if r.console.help {
            r.calls.reminder(ui, feed, r.stop);
            r.signal_hint(ui, feed);
        }
        if charging {
            r.charge_strip(ui, feed);
        } else {
            r.strip(ui, feed);
        }
    });
    r.thanks_float(ctx, feed, &project);
    if charging {
        let area = ctx.available_rect().shrink(10.);
        if r.overview {
            r.chart(&ctx.layer_painter(egui::LayerId::background()), feed, area);
        }
        if r.gear.shop {
            r.board(ctx, feed, egui::pos2(area.right() - 278., area.top()), area.height());
        }
    } else {
        r.guide(ctx, feed, project);
    }
    r.report(ctx, feed);
}

#[derive(Component, Clone, Copy)]
pub enum Part {
    Body(Vec3),
    /// A tyre or its rim at this wheel: the set it came with, or a set
    /// the island fitted.
    Tyre(Vec3, Option<sim_core::Fit>),
    Grit(usize),
    /// What holds this wheel on: the swing arm, the coil, the damper's
    /// body under the tub and the rod that runs up into it.
    Swing(Vec3),
    Coil(Vec3),
    Damper(Vec3),
    Rod(Vec3),
    Pedestal,
    Pivot,
    Link(bool),
    Joint,
    Claw(f32),
    /// The bar across the wrist that the two jaws slide on.
    Palm,
    /// A tail lamp, lit: shown while the bot is braking.
    Brake(Vec3),
    /// The whip aerial on the lid: its foot, its wire and the bead on top.
    Whip(u8),
    Sack,
    Stripe,
    /// The bag once someone has come out for it: on the ground, then in
    /// their arms.
    Handed,
    /// A piece of one of the bags piled on the tray's own.
    Piled(usize),
    Pad,
    Flag,
    Corner(Vec3),
    Flower(Vec3, u64),
    Pin(Vec3, bool, f32),
    /// An open plate: each piece by its height above the plate's middle.
    Dish(f32),
    /// The food on it, which leans, sinks and goes over the rim.
    Stew,
    /// A lump riding in the food, by where it sits on the plate.
    Lump(Vec3),
    /// A spoonful that has left the plate, in the air or on the road.
    Drop(usize),
    /// The bowl charm earned by the first plate brought to someone.
    Charm(Vec3),
    /// The bell someone tied on after one knock too many.
    Bell(Vec3),
    /// A dent, shown once the bot has that many.
    Dent(Vec3, u8),
    /// A riveted patch, one for each of the first repairs.
    Patch(Vec3, u32),
    /// A piece of a fitted part; the flag is set for one that turns with
    /// the wheels.
    Fitted(sim_core::Fit, Vec3, bool),
    /// Road it is carrying about, shown from that level of grime up; the
    /// flag is set for a piece that turns with the wheels.
    Mud(Vec3, u8, bool),
    /// A piece of something a resident left on it, and how it leans.
    Worn(sim_core::Trim, Vec3, f32),
    /// Dust blown out from under it by the start-cart bottle.
    Puff,
}

#[derive(Resource)]
pub struct LooseGround([Handle<StandardMaterial>; 3]);

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    materials: ResMut<Assets<StandardMaterial>>,
) {
    let cube = meshes.add(Cuboid::default());
    let wheel = meshes.add(Cylinder::new(0.5, 1.));
    let ball = meshes.add(Sphere::new(0.5));
    let materials = std::cell::RefCell::new(materials);
    let paint = |rgb: [u8; 3]| {
        materials.borrow_mut().add(StandardMaterial {
            base_color: Color::srgb_u8(rgb[0], rgb[1], rgb[2]),
            perceptual_roughness: 0.65,
            ..default()
        })
    };
    let blue = paint([23, 128, 143]);
    let cream = paint([250, 234, 191]);
    let orange = paint([255, 137, 32]);
    let rubber = paint([28, 38, 52]);
    let mut spawn =
        |part: Part, mesh: &Handle<Mesh>, color: &Handle<StandardMaterial>, size: Vec3| {
            commands.spawn((
                part,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(color.clone()),
                Transform::from_scale(size),
                Visibility::Hidden,
            ));
        };
    use Part::*;
    // The cooler itself, modelled (`body.rs`): its colours are in the
    // meshes, so each kind of surface is one plain material.
    let fleck = meshes.add(Sphere::new(0.5).mesh().ico(0).unwrap());
    let mut made = body::pieces();
    let mut piece = |name: &str| meshes.add(made.remove(name).expect("a piece of the bot"));
    let surface = |tint: [u8; 3], rough: f32, metal: f32, glow: f32| {
        let colour = Color::srgb_u8(tint[0], tint[1], tint[2]);
        materials.borrow_mut().add(StandardMaterial {
            base_color: colour,
            perceptual_roughness: rough,
            metallic: metal,
            emissive: LinearRgba::from(colour) * glow,
            ..default()
        })
    };
    let plain = surface([255, 255, 255], 0.6, 0., 0.);
    let steel = surface([255, 255, 255], 0.45, 0.7, 0.);
    let tyre = surface([255, 255, 255], 0.95, 0., 0.);
    let lit = surface([255, 240, 205], 0.25, 0., 0.5);
    for (name, paint) in [("body", &plain), ("body_metal", &steel), ("body_rubber", &tyre), ("lamp", &lit)] {
        spawn(Body(Vec3::ZERO), &piece(name), paint, Vec3::ONE);
    }
    // Three rims in the cream it left the works with, and one off
    // something else.
    let rims = [
        surface([244, 228, 188], 0.55, 0.1, 0.),
        surface([244, 228, 188], 0.55, 0.1, 0.),
        surface([196, 110, 70], 0.7, 0.1, 0.),
        surface([244, 228, 188], 0.55, 0.1, 0.),
    ];
    let alloy = surface([226, 226, 218], 0.4, 0.6, 0.);
    let grit = LooseGround([[150, 137, 111], [93, 64, 40], [223, 239, 250]].map(paint));
    for i in 0..scrub::COUNT {
        spawn(Grit(i), &fleck, &grit.0[0], Vec3::ONE);
    }
    let (tread, rim) = (piece("wheel_tyre"), piece("wheel_hub"));
    let (swing, coil, damper, rod) = (piece("swing_arm"), piece("spring"), piece("damper"), piece("rod"));
    let jaw = piece("jaw");
    use traction::{AXLE, RADIUS, TRACK};
    for (i, (x, z)) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)].into_iter().enumerate() {
        // The same tyre in three sizes: as it came, knobbly, and the fat
        // aircraft ones that stand well out from the body.
        for (fit, size, out) in [
            (None, Vec3::ONE, TRACK),
            (Some(sim_core::Fit::Knobbly), Vec3::new(1.25, 1.3, 1.3), TRACK + 0.02),
            (Some(sim_core::Fit::Balloons), Vec3::new(1.9, 1.58, 1.58), 0.5),
        ] {
            let at = Vec3::new(x * out, RADIUS * size.y, z * AXLE);
            spawn(Tyre(at, fit), &tread, &tyre, size);
            spawn(Tyre(at, fit), &rim, if fit == Some(sim_core::Fit::Balloons) { &alloy } else { &rims[i] }, size);
        }
        let hub = Vec3::new(x * TRACK, RADIUS, z * AXLE);
        spawn(Swing(hub), &swing, &steel, Vec3::ONE);
        spawn(Coil(hub), &coil, &plain, Vec3::ONE);
        spawn(Damper(hub), &damper, &plain, Vec3::ONE);
        spawn(Rod(hub), &rod, &steel, Vec3::ONE);
    }
    for side in [-1., 1.] {
        spawn(Claw(side), &jaw, &plain, Vec3::ONE);
    }
    spawn(Palm, &piece("palm"), &plain, Vec3::ONE);
    let glow = surface([255, 60, 40], 0.3, 0., 6.);
    for side in [-1., 1.] {
        spawn(Brake(Vec3::new(side * 0.29, 0.475, 0.491)), &ball, &glow, Vec3::new(0.054, 0.054, 0.026));
    }
    spawn(Whip(0), &wheel, &tyre, Vec3::new(0.05, 0.03, 0.05));
    spawn(Whip(1), &rod, &steel, Vec3::new(0.7, 0.62, 0.7));
    spawn(Whip(2), &ball, &orange, Vec3::splat(0.045));
    let (link, joint) = (piece("link"), piece("joint"));
    // Enamel pins on the rear lid, above the orange delivery studs.
    let green = paint([123, 209, 98]);
    let mut pin = |x, y, z, fish, angle, color, width, height| {
        spawn(
            Pin(Vec3::new(x, y, z), fish, angle),
            &ball,
            color,
            Vec3::new(width, height, 0.025),
        );
    };
    pin(-0.19, 0.60, 0.52, true, 0., &orange, 0.205, 0.11);
    for sign in [-1., 1.] {
        pin(
            -0.301,
            0.60 + sign * 0.021,
            0.52,
            true,
            -sign * 0.62,
            &orange,
            0.09,
            0.05,
        );
    }
    pin(-0.134, 0.61, 0.535, true, 0., &rubber, 0.024, 0.024);
    for j in -1..=1 {
        let side = j as f32;
        pin(
            0.20 + side * 0.047,
            0.605,
            0.52,
            false,
            -side * 0.66,
            &green,
            0.046,
            0.16,
        );
    }
    for n in 1..=5 {
        spawn(
            Flower(Vec3::new((n as f32 - 3.) * 0.12, 0.42, 0.49), n),
            &ball,
            &orange,
            Vec3::new(0.095, 0.095, 0.04),
        );
    }
    spawn(Pedestal, &link, &alloy, Vec3::splat(0.105));
    spawn(Pivot, &joint, &plain, Vec3::splat(0.155));
    spawn(Link(false), &link, &orange, Vec3::splat(0.09));
    spawn(Link(true), &link, &cream, Vec3::splat(0.075));
    spawn(Joint, &joint, &plain, Vec3::splat(0.13));
    spawn(Sack, &ball, &cream, Vec3::new(0.48, 0.32, 0.55));
    spawn(Stripe, &ball, &blue, Vec3::new(0.49, 0.33, 0.10));
    spawn(Handed, &ball, &cream, Vec3::new(0.48, 0.32, 0.55));
    spawn(Handed, &ball, &blue, Vec3::new(0.49, 0.33, 0.10));
    for slot in 0..=sim_core::PILE as usize {
        spawn(Piled(slot), &ball, &cream, Vec3::new(0.48, 0.32, 0.55));
        spawn(Piled(slot), &ball, &blue, Vec3::new(0.49, 0.33, 0.10));
    }
    // An open enamel plate with a rolled rim, and what is on it.
    let stew = paint([186, 104, 44]);
    let potato = paint([236, 214, 150]);
    let leek = paint([118, 150, 84]);
    spawn(Dish(-0.085), &wheel, &rubber, Vec3::new(0.3, 0.05, 0.3));
    spawn(Dish(-0.04), &wheel, &cream, Vec3::new(0.5, 0.06, 0.5));
    spawn(Dish(-0.015), &wheel, &blue, Vec3::new(0.53, 0.022, 0.53));
    spawn(Stew, &wheel, &stew, Vec3::new(0.44, 0.05, 0.44));
    spawn(Lump(Vec3::new(0.07, 0.03, 0.04)), &ball, &potato, Vec3::new(0.11, 0.07, 0.1));
    spawn(Lump(Vec3::new(-0.09, 0.03, -0.05)), &ball, &potato, Vec3::new(0.09, 0.06, 0.1));
    spawn(Lump(Vec3::new(-0.01, 0.03, 0.11)), &ball, &leek, Vec3::new(0.06, 0.04, 0.09));
    spawn(Lump(Vec3::new(0.03, 0.03, -0.12)), &ball, &leek, Vec3::new(0.08, 0.04, 0.05));
    for i in 0..plate::DROPS {
        spawn(Drop(i), &ball, &stew, Vec3::splat(0.06));
    }
    spawn(
        Charm(Vec3::new(0., 0.60, 0.52)),
        &ball,
        &cream,
        Vec3::new(0.13, 0.075, 0.025),
    );
    spawn(
        Charm(Vec3::new(0., 0.627, 0.533)),
        &ball,
        &orange,
        Vec3::new(0.085, 0.022, 0.02),
    );
    let brass = paint([232, 186, 70]);
    let rust = paint([168, 92, 58]);
    let soot = paint([16, 62, 72]);
    let lamp = paint([255, 214, 120]);
    let olive = paint([92, 98, 72]);
    let glass = paint([207, 224, 220]);
    spawn(Bell(Vec3::new(-0.3, 0.70, -0.42)), &cube, &rubber, Vec3::new(0.02, 0.18, 0.02));
    spawn(Bell(Vec3::new(-0.3, 0.82, -0.42)), &ball, &brass, Vec3::new(0.13, 0.14, 0.13));
    spawn(Bell(Vec3::new(-0.3, 0.76, -0.42)), &ball, &rubber, Vec3::splat(0.035));
    for (n, x) in [(1, 0.2), (2, -0.17), (3, 0.02)] {
        spawn(
            Dent(Vec3::new(x, 0.3 + 0.045 * f32::from(n), -0.475), n),
            &ball,
            &soot,
            Vec3::new(0.2, 0.15, 0.05),
        );
    }
    spawn(Patch(Vec3::new(-0.347, 0.38, 0.12), 1), &cube, &rust, Vec3::new(0.012, 0.17, 0.24));
    spawn(Patch(Vec3::new(0.347, 0.33, -0.2), 2), &cube, &cream, Vec3::new(0.012, 0.14, 0.2));
    spawn(Patch(Vec3::new(0.12, 0.637, -0.2), 3), &cube, &rust, Vec3::new(0.22, 0.012, 0.18));
    // The road it carries about (`sim_core::bot_looks`): a film of dust
    // along the skirts and over the hubs, then splashes thrown up behind
    // each wheel, then clods, packed tread and a coat to the waist.
    let dust = paint([150, 132, 100]);
    let mud = paint([98, 78, 54]);
    let clod = paint([66, 54, 41]);
    for side in [-1., 1.] {
        spawn(Mud(Vec3::new(side * 0.347, 0.215, 0.), 1, false), &cube, &dust, Vec3::new(0.012, 0.11, 0.94));
        spawn(Mud(Vec3::new(0., 0.215, side * 0.482), 1, false), &cube, &dust, Vec3::new(0.67, 0.11, 0.012));
        for z in [-0.33, 0.33] {
            spawn(Mud(Vec3::new(side * 0.349, 0.34, z + 0.1), 2, false), &ball, &mud, Vec3::new(0.03, 0.3, 0.3));
            spawn(Mud(Vec3::new(side * 0.35, 0.44, z + 0.19), 2, false), &ball, &mud, Vec3::new(0.026, 0.13, 0.11));
            spawn(Mud(Vec3::new(side * 0.352, 0.49, z + 0.05), 2, false), &ball, &mud, Vec3::new(0.02, 0.07, 0.06));
            spawn(Mud(Vec3::new(side * 0.43, 0.19, z), 3, true), &wheel, &clod, Vec3::new(0.405, 0.1, 0.405));
            spawn(Mud(Vec3::new(side * 0.37, 0.31, z), 3, false), &ball, &clod, Vec3::new(0.07, 0.17, 0.44));
        }
    }
    for (x, y, z, w, h) in [(0.12, 0.3, -0.484, 0.3, 0.2), (-0.2, 0.25, -0.484, 0.22, 0.15), (-0.05, 0.31, 0.484, 0.36, 0.24), (0.22, 0.4, 0.484, 0.12, 0.1)] {
        spawn(Mud(Vec3::new(x, y, z), 2, false), &ball, &mud, Vec3::new(w, h, 0.03));
    }
    for (x, z, w, d) in [(0.27, 0.36, 0.1, 0.08), (-0.29, -0.08, 0.07, 0.11), (0.12, -0.42, 0.09, 0.06), (-0.1, 0.44, 0.06, 0.07)] {
        spawn(Mud(Vec3::new(x, 0.637, z), 2, false), &ball, &mud, Vec3::new(w, 0.012, d));
    }
    spawn(Mud(Vec3::new(0., 0.24, 0.), 3, false), &cube, &clod, Vec3::new(0.705, 0.17, 0.975));
    spawn(Mud(Vec3::new(-0.2, 0.639, 0.26), 3, false), &ball, &mud, Vec3::new(0.24, 0.02, 0.3));
    spawn(Mud(Vec3::new(-0.08, 0.64, 0.02), 3, false), &ball, &mud, Vec3::new(0.2, 0.018, 0.22));
    spawn(Mud(Vec3::new(0.2, 0.639, -0.2), 3, false), &ball, &dust, Vec3::new(0.24, 0.016, 0.3));
    spawn(Mud(Vec3::new(0.2, 0.42, -0.5), 3, false), &ball, &clod, Vec3::new(0.2, 0.13, 0.07));
    // What people have left on it, each piece where its giver put it.
    {
        use sim_core::Trim::*;
        let red = paint([190, 44, 40]);
        let gold = paint([242, 204, 78]);
        let leaf = paint([96, 142, 84]);
        let lupin = paint([112, 96, 196]);
        let navy = paint([44, 58, 96]);
        let white = paint([240, 238, 230]);
        let steel = paint([120, 126, 132]);
        let straw = paint([224, 192, 122]);
        let pieces: [(sim_core::Trim, &Handle<Mesh>, &Handle<StandardMaterial>, [f32; 3], [f32; 3], f32); 24] = [
            // A bow on the end of the lamp bar, tails hanging.
            (Ribbon, &ball, &red, [0.27, 0.47, -0.545], [0.07, 0.07, 0.07], 0.),
            (Ribbon, &cube, &red, [0.215, 0.47, -0.55], [0.1, 0.07, 0.02], 0.5),
            (Ribbon, &cube, &red, [0.325, 0.47, -0.55], [0.1, 0.07, 0.02], -0.5),
            (Ribbon, &cube, &red, [0.245, 0.39, -0.552], [0.03, 0.14, 0.012], 0.25),
            (Ribbon, &cube, &red, [0.295, 0.39, -0.552], [0.03, 0.14, 0.012], -0.25),
            // A paper star stuck flat on the lid.
            (Star, &cube, &gold, [0.24, 0.638, -0.36], [0.17, 0.008, 0.06], 0.),
            (Star, &cube, &gold, [0.24, 0.639, -0.36], [0.06, 0.008, 0.17], 0.),
            (Star, &wheel, &gold, [0.24, 0.64, -0.36], [0.11, 0.006, 0.11], 0.),
            // Lupin under the lid strap, nodding out over the side.
            (Sprig, &cube, &leaf, [0.37, 0.7, 0.02], [0.014, 0.2, 0.014], -0.5),
            (Sprig, &ball, &lupin, [0.43, 0.76, 0.02], [0.06, 0.07, 0.06], 0.),
            (Sprig, &ball, &lupin, [0.455, 0.8, 0.02], [0.05, 0.06, 0.05], 0.),
            (Sprig, &ball, &lupin, [0.475, 0.835, 0.02], [0.035, 0.05, 0.035], 0.),
            (Sprig, &ball, &leaf, [0.35, 0.665, 0.05], [0.1, 0.012, 0.05], 0.),
            // A knitted cap pulled down over the left lamp.
            (Cap, &ball, &navy, [-0.16, 0.49, -0.535], [0.15, 0.14, 0.13], 0.),
            (Cap, &wheel, &white, [-0.16, 0.455, -0.535], [0.16, 0.035, 0.14], 0.),
            (Cap, &ball, &white, [-0.16, 0.57, -0.535], [0.05, 0.05, 0.05], 0.),
            // A pennant on a wire at the back.
            (Pennant, &cube, &steel, [0.3, 0.98, 0.47], [0.012, 0.7, 0.012], 0.),
            (Pennant, &cube, &gold, [0.3, 1.27, 0.55], [0.012, 0.11, 0.16], 0.),
            (Pennant, &cube, &red, [0.3, 1.27, 0.66], [0.012, 0.06, 0.08], 0.),
            // A straw hat in the tray, or on top of whatever is in it.
            (Hat, &wheel, &straw, [0., 0.652, 0.2], [0.52, 0.016, 0.52], 0.),
            (Hat, &ball, &straw, [0., 0.7, 0.2], [0.29, 0.22, 0.29], 0.),
            (Hat, &wheel, &red, [0., 0.682, 0.2], [0.295, 0.035, 0.295], 0.),
            (Hat, &wheel, &straw, [0., 0.76, 0.2], [0.2, 0.06, 0.2], 0.),
            (Hat, &cube, &red, [0.1, 0.664, 0.36], [0.03, 0.012, 0.09], 0.),
        ];
        for (kind, mesh, color, at, size, lean) in pieces {
            spawn(Worn(kind, Vec3::from(at), lean), mesh, color, Vec3::from(size));
        }
    }
    // Parts the depot can bolt on (`sim_core::bot_kit`).
    use sim_core::Fit;
    for side in [-1., 1.] {
        spawn(
            Fitted(Fit::Rails, Vec3::new(side * 0.33, 0.74, 0.18), false),
            &cube,
            &orange,
            Vec3::new(0.03, 0.03, 0.62),
        );
        spawn(
            Fitted(Fit::Rails, Vec3::new(0., 0.74, 0.18 + side * 0.31), false),
            &cube,
            &orange,
            Vec3::new(0.69, 0.03, 0.03),
        );
        for z in [-0.13, 0.49] {
            spawn(
                Fitted(Fit::Rails, Vec3::new(side * 0.33, 0.69, z), false),
                &cube,
                &rubber,
                Vec3::new(0.03, 0.12, 0.03),
            );
        }
        spawn(
            Fitted(Fit::Fender, Vec3::new(side * 0.3, 0.3, -0.5), false),
            &cube,
            &rubber,
            Vec3::new(0.03, 0.03, 0.14),
        );
    }
    spawn(
        Fitted(Fit::Fender, Vec3::new(0., 0.3, -0.6), false),
        &ball,
        &cream,
        Vec3::new(0.9, 0.2, 0.2),
    );
    spawn(
        Fitted(Fit::Fender, Vec3::new(0., 0.3, -0.6), false),
        &ball,
        &orange,
        Vec3::new(0.2, 0.215, 0.215),
    );
    spawn(
        Fitted(Fit::Overwound, Vec3::new(0., 0.24, 0.53), false),
        &cube,
        &rust,
        Vec3::new(0.36, 0.2, 0.14),
    );
    for x in [-0.12, 0., 0.12] {
        spawn(
            Fitted(Fit::Overwound, Vec3::new(x, 0.24, 0.6), false),
            &cube,
            &brass,
            Vec3::new(0.035, 0.24, 0.05),
        );
    }
    spawn(
        Fitted(Fit::SecondCell, Vec3::new(0.4, 0.44, 0.12), false),
        &cube,
        &soot,
        Vec3::new(0.12, 0.2, 0.42),
    );
    spawn(
        Fitted(Fit::SecondCell, Vec3::new(0.465, 0.47, 0.12), false),
        &cube,
        &brass,
        Vec3::new(0.012, 0.06, 0.3),
    );
    // The start-cart bottle slung under the tail, nozzle down, with its
    // yellow band and the lever that fires it.
    spawn(
        Fitted(Fit::Bottle, Vec3::new(0., 0.4, 0.62), false),
        &wheel,
        &olive,
        Vec3::new(0.24, 0.5, 0.24),
    );
    spawn(
        Fitted(Fit::Bottle, Vec3::new(0., 0.5, 0.62), false),
        &wheel,
        &lamp,
        Vec3::new(0.25, 0.05, 0.25),
    );
    spawn(
        Fitted(Fit::Bottle, Vec3::new(0., 0.12, 0.62), false),
        &wheel,
        &brass,
        Vec3::new(0.09, 0.1, 0.09),
    );
    spawn(
        Fitted(Fit::Bottle, Vec3::new(0., 0.68, 0.62), false),
        &cube,
        &brass,
        Vec3::new(0.2, 0.03, 0.03),
    );
    // The searchlight lamp on a stub of its yoke at the front corner.
    spawn(
        Fitted(Fit::Searchlight, Vec3::new(0.3, 0.84, -0.3), false),
        &cube,
        &rust,
        Vec3::new(0.04, 0.2, 0.04),
    );
    spawn(
        Fitted(Fit::Searchlight, Vec3::new(0.3, 0.98, -0.3), false),
        &ball,
        &olive,
        Vec3::new(0.26, 0.26, 0.3),
    );
    spawn(
        Fitted(Fit::Searchlight, Vec3::new(0.3, 0.98, -0.42), false),
        &ball,
        &glass,
        Vec3::new(0.2, 0.2, 0.08),
    );
    spawn(Puff, &wheel, &cream, Vec3::new(1., 0.02, 1.));
    // Crab-pot wire feelers out past the front corners, a bead on each.
    for side in [-1., 1.] {
        spawn(
            Fitted(Fit::Feelers, Vec3::new(side * 0.39, 0.2, -0.66), false),
            &cube,
            &brass,
            Vec3::new(0.014, 0.014, 0.4),
        );
        spawn(
            Fitted(Fit::Feelers, Vec3::new(side * 0.39, 0.2, -0.87), false),
            &ball,
            &orange,
            Vec3::splat(0.05),
        );
    }
    // The homing lamp on its mast at the back.
    spawn(
        Fitted(Fit::Homing, Vec3::new(-0.3, 0.9, 0.47), false),
        &cube,
        &soot,
        Vec3::new(0.025, 0.56, 0.025),
    );
    spawn(
        Fitted(Fit::Homing, Vec3::new(-0.3, 1.2, 0.47), false),
        &ball,
        &lamp,
        Vec3::splat(0.1),
    );
    // The hot box slung on the left flank, with a pot-lid knob.
    spawn(
        Fitted(Fit::HotBox, Vec3::new(-0.41, 0.44, 0.12), false),
        &cube,
        &rust,
        Vec3::new(0.13, 0.22, 0.38),
    );
    spawn(
        Fitted(Fit::HotBox, Vec3::new(-0.41, 0.57, 0.12), false),
        &ball,
        &brass,
        Vec3::new(0.06, 0.05, 0.06),
    );
    spawn(Pad, &cube, &orange, Vec3::new(0.8, 0.12, 0.8));
    for x in [-0.32, 0.32] {
        for z in [-0.34, 0.34] {
            spawn(
                Corner(Vec3::new(x, 0., z)),
                &ball,
                &orange,
                Vec3::splat(0.11),
            );
        }
    }
    spawn(Flag, &cube, &blue, Vec3::new(0.10, 1.65, 0.10));
    commands.insert_resource(grit);
}

pub fn draw(
    v: Res<crate::View>,
    feed: Res<Feed>,
    grit: Res<LooseGround>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
    time: Option<Res<Time>>,
    mut jaws: Local<f32>,
) {
    let r = &v.rover;
    if !r.initialized {
        return;
    }
    let rotation = r.body;
    let local = |offset: Vec3| r.seat() + rotation * offset;
    // The jaws take a moment to run along their bar: they do not jump.
    let gap = if r.hand.planted() {
        0.12
    } else if matches!(r.hand.hold, Some(hand::Hold::Find { .. }))
        && let Some(fit) = r.find_aboard(&feed)
    {
        finds::radius(fit) + 0.02
    } else if r.hand.shut {
        0.245
    } else {
        0.33
    };
    *jaws = match time {
        Some(time) if *jaws > 0. => *jaws + (gap - *jaws).clamp(-time.delta_secs() * 1.1, time.delta_secs() * 1.1),
        _ => gap,
    };
    // Keep the destination visible for a second shot with the bumper.
    let pad = if r.spill.is_some() {
        dock(&feed, feed.view.salt_stops[r.stop].station)
    } else if r.find_aboard(&feed).is_some() {
        r.depot_pad
    } else {
        r.target(&feed)
    };
    let stowed = r.tray();
    let plating = r.spill.is_none() && r.plating(&feed);
    let serving = plating && feed.view.rover_meal.is_some();
    let mut sack = if r.spill.is_none() && (feed.view.rover_loaded || serving) {
        stowed
    } else {
        r.pad_bag(&feed)
    };
    let grip = r.claw();
    if let Some(at) = r.cargo_shown() {
        sack = at;
    }
    if let Some(lift) = &r.lift {
        let (from, _) = r.transfer_points(&feed, lift.unload);
        sack = lift.motion.cargo(r, from);
    }
    // Where the claw is over the ground, and whether shutting or opening
    // it here would do something.
    let under = ground(&feed, grip) + Vec3::Y * 0.05;
    let apt = r.find_in_jaws(&feed) || r.drop_spot(&feed).is_some()
        || r.cargo_free(&feed).is_some_and(|(at, _)| at.distance(grip) < hand::GRAB);
    let shoulder = local(hand::SHOULDER);
    let load_top = if r.pile_aboard(&feed) > 0 {
        0.96 + r.pile_height(&feed) + r.shift.y
    } else {
        0.72
    };
    let (pivot, elbow) = hand::clearance::joints(r.to_local(grip), load_top);
    let (pivot, elbow) = (local(pivot), local(elbow));
    let mut fish_pin = false;
    let mut kelp_pin = false;
    for favor in &feed.view.rover_favors {
        if feed.data.rooms[favor.station].key == "bay-kelp-shed" {
            kelp_pin = true;
        } else {
            fish_pin = true;
        }
    }
    let grime = sim_core::Grime::of(feed.view.rover_kit.soil) as u8;
    for (part, mut t, mut vis, mut material) in &mut parts {
        use Part::*;
        if let Grit(i) = *part {
            if let Some((pose, kind)) = r.scrub.pose(i) {
                material.set_if_neq(MeshMaterial3d(grit.0[kind].clone()));
                *t = pose;
                vis.set_if_neq(Visibility::Inherited);
            } else {
                vis.set_if_neq(Visibility::Hidden);
            }
            continue;
        }
        let mut show = true;
        t.rotation = rotation;
        t.translation = match *part {
            Body(p) => local(p),
            Pin(p, fish, angle) => {
                show = if fish { fish_pin } else { kelp_pin };
                t.rotation *= Quat::from_rotation_z(angle);
                local(p)
            }
            Flower(p, n) => {
                show = feed.view.rover_deliveries >= n;
                local(p)
            }
            Grit(_) => unreachable!(),
            Tyre(p, fit) => {
                use sim_core::Fit::{Balloons, Knobbly};
                let kit = &feed.view.rover_kit;
                show = match fit {
                    None => !kit.has(Knobbly) && !kit.has(Balloons),
                    Some(Knobbly) => !kit.has(Balloons) && kit.has(Knobbly),
                    Some(other) => kit.has(other),
                };
                let (at, turn) = r.wheel_frame(p);
                // One rim, made for the right: the left wears it turned about.
                t.rotation = if p.x < 0. { turn * Quat::from_rotation_y(std::f32::consts::PI) } else { turn };
                at
            }
            Swing(hub) | Coil(hub) | Damper(hub) | Rod(hub) => {
                // The arm swings on the frame between the axles and holds
                // the hub; the coil stands on it, near the wheel, and runs
                // up to its seat under the tub.
                let (x, z) = (hub.x.signum(), hub.z.signum());
                let pivot = local(Vec3::new(x * 0.3, 0.235, z * 0.16));
                let (end, _) = r.wheel_frame(Vec3::new(x * 0.31, hub.y, hub.z));
                let foot = pivot.lerp(end, 0.8) + rotation * Vec3::Y * 0.02;
                let top = local(Vec3::new(x * 0.322, 0.35, hub.z - z * 0.035));
                let reach = (top - foot).length().max(0.02);
                let stand = Quat::from_rotation_arc(Vec3::Y, (top - foot) / reach);
                match *part {
                    Swing(_) => {
                        let level = Quat::from_rotation_y(if z < 0. { std::f32::consts::PI } else { 0. });
                        let way = (rotation.inverse() * (end - pivot)).normalize_or(level * Vec3::Z);
                        t.rotation = rotation * Quat::from_rotation_arc(level * Vec3::Z, way) * level;
                        pivot
                    }
                    Coil(_) => {
                        t.rotation = stand;
                        t.scale.y = reach;
                        foot
                    }
                    Damper(_) => {
                        t.rotation = stand;
                        top
                    }
                    _ => {
                        t.rotation = stand;
                        t.scale.y = (reach - 0.05).max(0.01);
                        foot
                    }
                }
            }
            Corner(offset) => {
                show = r.active && !r.assisting() && !r.hand.planted();
                t.scale = Vec3::splat(if apt { 0.16 } else { 0.08 });
                t.rotation = Quat::from_rotation_y(r.yaw);
                // The marks close in as the claw comes down to the ground.
                let spread = 0.35 + ((grip.y - under.y) * 0.5).clamp(0., 0.65);
                under + Quat::from_rotation_y(r.yaw) * offset * spread
            }
            Dish(height) => {
                show = serving || r.active && plating && r.plate_ready(&feed);
                t.rotation = Quat::from_rotation_y(r.yaw);
                sack + Vec3::Y * height
            }
            Stew | Lump(_) => {
                let (left, lean) = if serving { r.plate_surface() } else { (1., Quat::IDENTITY) };
                show = (serving || r.active && plating && r.plate_ready(&feed)) && left > 0.02;
                let turn = Quat::from_rotation_y(r.yaw);
                // It sinks and draws in from the rim as it goes.
                let level = 0.004 + 0.012 * left;
                let width = 0.26 + 0.18 * left;
                match *part {
                    Lump(at) => {
                        show &= left > 0.35 + at.x.abs() * 3.;
                        t.rotation = turn * lean;
                        sack + turn * (lean * (at * Vec3::new(width / 0.44, 1., width / 0.44)) + Vec3::Y * level)
                    }
                    _ => {
                        t.scale = Vec3::new(width, 0.012 + 0.03 * left, width);
                        t.rotation = turn * lean;
                        sack + Vec3::Y * level
                    }
                }
            }
            Drop(i) => match r.plate.drops.get(i) {
                Some(d) => {
                    t.rotation = Quat::IDENTITY;
                    t.scale = match d.lain {
                        Some(age) => Vec3::new(0.15, 0.012, 0.13) * (1. - (age / 40.).powi(4)).max(0.),
                        None => Vec3::splat(0.06),
                    };
                    d.p
                }
                None => {
                    show = false;
                    r.pos
                }
            },
            Charm(p) => {
                show = !feed.view.rover_meals.is_empty();
                local(p)
            }
            Bell(p) => {
                show = feed.view.rover_bell.is_some();
                local(p)
            }
            Dent(p, n) => {
                show = feed.view.rover_dents >= n;
                local(p)
            }
            Patch(p, n) => {
                show = feed.view.rover_mends >= n;
                local(p)
            }
            Mud(p, level, turns) => {
                show = grime >= level;
                if turns {
                    let (at, turn) = r.wheel_frame(p);
                    t.rotation = turn * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
                    at
                } else {
                    local(p)
                }
            }
            Worn(kind, p, lean) => {
                show = feed.view.rover_looks.wears(kind);
                t.rotation = rotation * Quat::from_rotation_z(lean);
                // The hat rides on top of whatever is in the tray.
                let lift = if kind == sim_core::Trim::Hat && (feed.view.rover_loaded || serving) { 0.31 + r.pile_height(&feed) } else { 0. };
                local(p + Vec3::Y * lift)
            }
            Fitted(fit, p, turns) => {
                show = feed.view.rover_kit.has(fit);
                if turns {
                    let (at, turn) = r.wheel_frame(p);
                    t.rotation = turn * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
                    at
                } else {
                    local(p)
                }
            }
            Pad | Flag => {
                show = r.active && !serving;
                pad + if matches!(part, Flag) {
                    Vec3::new(0.38, 0.825, 0.38)
                } else {
                    Vec3::Y * 0.06
                }
            }
            Puff => match r.find_puff() {
                Some(wide) => {
                    t.rotation = Quat::IDENTITY;
                    t.scale = Vec3::new(wide, 0.02, wide);
                    ground(&feed, r.pos) + Vec3::Y * 0.03
                }
                None => {
                    show = false;
                    r.pos
                }
            },
            Sack | Stripe => {
                // Fetching a part, there is no bag waiting where it lies.
                show = !plating
                    && (feed.view.rover_loaded
                        || r.active && feed.view.salt_stops[r.stop].available > 0 && r.find_target(&feed).is_none());
                if r.lift.is_none() && (r.hand.fall.is_some() || r.spill.is_some() || r.hand.sent.is_some()) {
                    t.rotation = r.hand.loose_rotation;
                } else if !feed.view.rover_loaded
                    || r.lift.is_some()
                    || !r.hand.idle()
                {
                    t.rotation = Quat::from_rotation_y(r.yaw);
                }
                sack
            }
            Handed => match r.handed_bag() {
                Some((at, turn)) => {
                    t.rotation = turn;
                    at
                }
                None => {
                    show = false;
                    r.pos
                }
            },
            Piled(slot) => match r.pile_shown(&feed, slot) {
                Some((at, turn)) => {
                    t.rotation = turn;
                    at
                }
                None => {
                    show = false;
                    r.pos
                }
            },
            Pivot => pivot,
            Pedestal => {
                t.scale.y = shoulder.distance(pivot);
                shoulder.lerp(pivot, 0.5)
            }
            Joint => elbow,
            Link(upper) => {
                let end = if upper { grip } else { pivot };
                t.scale.y = end.distance(elbow);
                t.rotation = Quat::from_rotation_arc(Vec3::Y, (end - elbow).normalize());
                elbow.lerp(end, 0.5)
            }
            Palm => grip + rotation * Vec3::Y * 0.125,
            Brake(p) => {
                show = r.stopping;
                local(p)
            }
            Whip(piece) => {
                let foot = Vec3::new(-0.3, 0.645, 0.2);
                let whip = r.springs.whip;
                let lean = rotation * Quat::from_rotation_x(whip.x) * Quat::from_rotation_z(whip.y);
                t.rotation = lean;
                match piece {
                    0 => local(foot),
                    1 => local(foot),
                    _ => local(foot) + lean * Vec3::Y * 0.62,
                }
            }
            Claw(side) => {
                if side < 0. {
                    t.rotation = rotation * Quat::from_rotation_y(std::f32::consts::PI);
                }
                grip + rotation * Vec3::X * side * *jaws
            }
        };
        *vis = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[test]
fn a_full_shelf_blocks_unloading_but_never_recovery() {
    let stop = sim_core::SaltStop {
        depot: 0,
        station: 1,
        available: 0,
        bags: 8,
        low: 2,
        space: false,
    };
    let mut rover = Rover::default();
    assert!(!rover.can_transfer(stop, true));
    assert!(!rover.can_transfer(stop, false));
    rover.spill = Some(Vec3::X);
    assert!(rover.can_transfer(stop, true));
}

#[test]
#[ignore = "full island"]
fn salt_drive() {
    drive_route(false);
}

#[test]
#[ignore = "full island"]
fn manual_salt_drive() {
    drive_route(true);
}

#[cfg(test)]
fn drive_route(manual: bool) {
    use KeyCode::*;
    let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 5060);
    let mut rover = Rover::default();
    rover.start(&feed);
    let initial = feed.view.salt_stops[rover.stop];
    guide::check_hud(&rover, &feed, "E load salt");
    let drive = |r: &mut Rover, f: &Feed, key: Option<KeyCode>| {
        let mut keys = ButtonInput::default();
        if let Some(k) = key {
            keys.press(k);
        }
        let camera = r.frame(f, &keys, 0.05);
        assert!(camera.translation.is_finite());
    };
    let transfer = |r: &mut Rover, f: &mut Feed, loaded: bool| {
        if manual {
            // By hand: the pointer on the load, shut the jaws, carry it
            // across, open them.
            let parked = r.pos;
            for _ in 0..30 {
                drive(r, f, Some(KeyR));
            }
            let (from, _) = r.cargo_free(f).expect("something to grip");
            let to = if loaded { r.tray() } else { r.target(f) + Vec3::Y * 0.4 };
            for _ in 0..30 {
                r.point_at(from, false, false);
                drive(r, f, None);
            }
            r.point_at(from, true, false);
            drive(r, f, None);
            assert!(r.hand.carrying());
            for _ in 0..50 {
                let to = if loaded { r.tray() } else { to };
                r.point_at(to, false, false);
                drive(r, f, None);
                f.refresh();
            }
            assert!(r.drop_spot(f).is_some(), "claw {:?} bot {:?}", r.claw(), r.pos);
            r.point_at(to, false, true);
            for _ in 0..24 {
                drive(r, f, None);
            }
            assert_eq!(r.pos, parked);
        } else {
            drive(r, f, Some(KeyE));
            assert!(
                r.lift.is_some(),
                "{} m from pad",
                r.pos.distance(r.target(f))
            );
            r.complete_lift(f);
            let shown = r.cargo_shown().expect("cargo stays put until counted");
            let goal = if loaded { r.tray() } else { r.pad_bag(f) };
            assert!(shown.distance(goal) < 0.02);
        }
        for _ in 0..500 {
            f.refresh();
            if f.view.rover_loaded == loaded {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("no transfer");
    };
    drive(&mut rover, &feed, None);
    let (who, line) = rover.caption(&feed).expect("quayside request");
    assert!(line.contains("spare"), "{line}");
    assert!(crate::location(&feed, who).distance(rover.pos) <= 8.);
    let mut pass = Rover::default();
    pass.start(&feed);
    drive(&mut pass, &feed, None);
    pass.cue = Some(gestures::Sign::Side);
    drive(&mut pass, &feed, None);
    assert!(pass.caption(&feed).unwrap().1.contains("No worries"));
    pass.frame(&feed, &ButtonInput::default(), 8.);
    // Turned down, they do not ask for that again; another shelf, or a
    // neighbour on the quay, is a different matter.
    assert!(pass.caption(&feed).is_none_or(|(_, again)| again != line), "{:?}", pass.caption(&feed));
    assert!(rover.caption(&feed).unwrap().1.contains("dip the arm"));
    rover.cue = Some(gestures::Sign::Nod);
    drive(&mut rover, &feed, None);
    assert!(rover.caption(&feed).is_none());
    let mut late = Rover::default();
    late.start(&feed);
    drive(&mut late, &feed, None);
    late.cue = Some(gestures::Sign::Nod);
    drive(&mut late, &feed, None);
    transfer(&mut rover, &mut feed, true);
    assert_eq!(
        feed.view.salt_stops[rover.stop].available + 1,
        initial.available
    );
    guide::check_hud(&rover, &feed, "Deliver salt to");
    drive(&mut rover, &feed, Some(KeyM));
    assert!(rover.overview);
    guide::check_hud(&rover, &feed, "Deliver salt to");
    drive(&mut rover, &feed, Some(KeyM));
    for _ in &feed.view.salt_stops {
        drive(&mut rover, &feed, Some(Tab));
        guide::check_hud(&rover, &feed, "Deliver salt to");
    }
    // Hit a wall at speed, recover the very same bag, then finish the run.
    let mut crash = Rover::default();
    crash.start(&feed);
    crash.speed = 5.;
    crash.walls.push(scene::Footprint {
        centre: crash.pos + Quat::from_rotation_y(crash.yaw) * Vec3::NEG_Z * 1.8,
        yaw: crash.yaw,
        half: Vec2::splat(1.),
    });
    drive(&mut crash, &feed, Some(KeyW));
    assert!(crash.hand.fall.is_some());
    crash.speed = 0.;
    for _ in 0..40 {
        drive(&mut crash, &feed, None);
    }
    assert!(crash.spill.is_some());
    guide::check_hud(&crash, &feed, "E recover bag");
    drive(&mut crash, &feed, Some(KeyE));
    crash.complete_lift(&feed);
    assert!(crash.spill.is_none());
    drive(&mut rover, &feed, Some(KeyV));
    assert!(rover.cockpit);
    // Join the open line across the quay first: straight from a bay chosen
    // clear of the parked vans, the way to the shop clips a corner.
    // Pass seaward of the van parked on the quay, then join the open line
    // across it: straight from the bay the way to the shop clips both.
    let mut marks = vec![
        Vec3::new(20046.064, 0., 374.891).lerp(rover.target(&feed), 0.2),
        Vec3::new(20051.5, 0., 386.),
    ];
    for _ in 0..2400 {
        if marks.last().is_some_and(|q| q.distance(rover.pos) < 3.) {
            marks.pop();
        }
        let delta = marks.last().copied().unwrap_or(rover.target(&feed)) - rover.pos;
        if marks.is_empty() && delta.length() < 2.05 {
            break;
        }
        let local = Quat::from_rotation_y(-rover.yaw) * delta;
        let angle = local.x.atan2(-local.z);
        // Wider than half of one frame's turn at rest, or it only wags.
        // In high range it comes into the yard too fast to stop on the
        // pad: off the throttle and onto the brake on the way in.
        let key = if marks.is_empty() && rover.speed > 2.5 && delta.length() < 3. + rover.speed * 1.2 {
            Space
        } else if angle.abs() < 0.06 {
            KeyW
        } else if angle < 0. {
            KeyA
        } else {
            KeyD
        };
        drive(&mut rover, &feed, Some(key));
        assert!(!rover.blocked, "blocked at {:?}", rover.pos);
    }
    assert!(rover.spill.is_none(), "nothing on the road knocked the bag off");
    for _ in 0..8 {
        drive(&mut rover, &feed, Some(Space));
    }
    guide::check_hud(&rover, &feed, "E unload salt");
    transfer(&mut rover, &mut feed, false);
    assert_eq!(feed.view.salt_stops[rover.stop].bags, initial.bags + 1);
    assert_eq!(feed.view.rover_deliveries, 1);
    // A second driver who only saw the stock rise gets no credit.
    drive(&mut late, &feed, None);
    assert_eq!(late.caption(&feed).unwrap().0, who);
    assert!(late.caption(&feed).unwrap().1.contains("beat us"));
    drive(&mut rover, &feed, None);
    assert_eq!(feed.view.rover_favors.len(), 1);
    assert_eq!(feed.view.rover_favors[0].who, who);
    let shed = feed.data.rooms[feed.view.salt_stops[rover.stop].station].key == "bay-kelp-shed";
    let thanks = rover.caption(&feed).unwrap().1;
    assert!(thanks.contains(if shed { "kelp pin" } else { "little fish" }), "{thanks}");
    // Thanks that cost them something: the tip came out of their pocket.
    let kit = &feed.view.rover_kit;
    assert_eq!(kit.tips, kit.ledger.iter().map(|t| t.amount).sum::<u64>());
    assert!(kit.ledger.iter().all(|t| t.who == who && t.thanks == sim_core::Thanks::Asked));
    println!("tips {} from {}", kit.tips, feed.data.people[who].name);
    let mut returning = Rover::default();
    returning.start(&feed);
    drive(&mut returning, &feed, None);
    let (familiar, greeting) = returning.caption(&feed).expect("a greeting with stocked shelves");
    assert_eq!(familiar, who);
    if greeting.contains("dip the arm") {
        // Another shelf is short today, so the same person asks again, and
        // as someone who knows the bot rather than as a stranger.
        assert!(greeting.contains("Remember"), "{greeting}");
        return;
    }
    assert!(greeting.contains(if shed { "salt dry" } else { "little fish" }), "{greeting}");
    returning.frame(&feed, &ButtonInput::default(), 8.);
    assert!(returning.caption(&feed).is_none());
    assert_eq!(rover.caption(&feed).unwrap().0, who);
}

#[test]
#[ignore = "full island"]
fn depot_sightline() {
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 5067);
    let mut r = Rover::default();
    r.start(&feed);
    let camera = r.frame(&feed, &ButtonInput::default(), 0.016);
    let bag = r.pad_bag(&feed);
    let eye = camera.translation;
    let dir = Quat::from_rotation_y(r.yaw) * Vec3::NEG_Z;
    let people: Vec<_> = feed
        .data
        .people
        .iter()
        .enumerate()
        .filter(|(_, p)| p.is_active())
        .map(|(i, _)| crate::location(&feed, i))
        .collect();
    assert!(bay_clearance(r.pos, dir, &people) >= 1.25);
    assert!(knock::off_cars(&knock::cars(&feed), r.pos, 0.8));
    assert!(r.clear(r.pos) && r.clear(r.depot_pad));
    assert!(r.pos.distance(r.depot_pad) < REACH);
    let local = camera.rotation.inverse() * (bag - eye);
    // From behind, the bag sits ahead of the bot near the middle of the picture.
    assert!(local.x.abs() < -local.z * 0.2 && local.y.abs() < -local.z * 0.60);
    let parked = r.pos;
    r.start(&feed);
    assert_eq!(r.pos, parked);
    assert_eq!(r.pad_bag(&feed), bag);
}

#[test]
fn saves_mid_lift_and_drives_away_with_one_bag() {
    use crate::{View, saves};
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 5060);
    let mut v = View::default();
    v.rover.start(&feed);
    let before = feed.view.salt_stops[v.rover.stop].available;
    let mut key = ButtonInput::default();
    key.press(KeyCode::KeyE);
    v.rover.frame(&feed, &key, 0.05);
    for _ in 0..120 {
        if matches!(v.rover.lift.as_ref().unwrap().motion, Hoist::Swing) {
            break;
        }
        v.rover.frame(&feed, &ButtonInput::default(), 0.025);
    }
    assert!(matches!(v.rover.lift.as_ref().unwrap().motion, Hoist::Swing));
    let claw = v.rover.claw();
    let path = std::path::PathBuf::from(format!("../../target/lift-{}.save", rand::random::<u64>()));
    saves::save(&feed, &v, path.clone(), false).unwrap();
    drop(feed);
    let bytes = std::fs::read(&path).unwrap();
    assert!(saves::read(&bytes[..bytes.len()-1]).is_err());
    let (sim, place) = saves::read(&bytes[..]).unwrap();
    assert_eq!(sim.state().clock.now, 5060);
    let mut feed = Feed::from_sim(42, sim, 5060);
    let mut restored = View::default();
    place.install(&mut restored, &feed);
    let r = &mut restored.rover;
    assert_eq!(r.pos, v.rover.pos);
    assert!(r.claw().distance(claw) < 0.001);
    assert_eq!(r.caption(&feed), v.rover.caption(&feed));
    r.complete_lift(&feed);
    for _ in 0..500 {
        feed.refresh();
        if feed.view.rover_loaded { break; }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(feed.view.rover_loaded);
    assert_eq!(feed.view.salt_stops[r.stop].available + 1, before);
    let mut throttle = ButtonInput::default();
    throttle.press(KeyCode::KeyW);
    for _ in 0..30 {
        r.frame(&feed, &throttle, 0.05);
    }
    assert!(r.pos.distance(v.rover.pos) > 0.5);
    let at = r.pos;
    let pending = saves::start_save(&feed, &restored, path.clone(), true).unwrap();
    for _ in 0..10 {
        restored.rover.frame(&feed, &throttle, 0.05);
    }
    assert!(restored.rover.pos.distance(at) > 0.1);
    // Leaving play must finish publishing the position at the keypress.
    drop(pending);
    let (sim, place) = saves::read(std::fs::File::open(&path).unwrap()).unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(sim.state().rover_loaded);
    let feed = Feed::from_sim(42, sim, 5060);
    place.install(&mut v, &feed);
    assert_eq!(v.rover.pos, at);
}
