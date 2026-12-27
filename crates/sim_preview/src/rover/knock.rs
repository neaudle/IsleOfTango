//! Contact. The bot is a small, light body among heavier ones: people it
//! can stagger or bowl over, people who shoulder it aside, trucks that do
//! not move for it and Icons that do not notice. A collision shares out
//! momentum by weight; what the person's body does with their share is
//! `crate::tumble`, and what anyone makes of it is `sim_core::bot_knocks`.
use super::*;
use std::time::Instant;

/// The bumper, as a circle on the ground.
const BOT: f32 = 0.55;
/// A resident's shins, and an Icon's footing.
const SHINS: f32 = 0.28;
const ICON: f32 = 0.75;
/// Closing speed above which a touch is a knock, and a knock is a hard one.
const KNOCK: f32 = 1.2;
const HARD: f32 = 3.5;
/// Closing speed on something solid that leaves a dent.
const DENT: f32 = 2.8;
const WALL_DENT: f32 = 4.5;
/// Above this the load leaves the tray.
const SPILL: f32 = 4.;
/// The bot's own weight, and a load's, in kilograms.
pub(super) const MASS: f32 = 45.;
pub(super) const LOAD: f32 = 12.;
/// How much of a knock's closing speed comes back as bounce.
const BOUNCE: f32 = 0.25;
/// Slower than this, pressing on someone does not move them.
const PRESS: f32 = 0.35;
/// Someone lying in the road, as circles along them.
const LYING: f32 = 0.24;
/// Seconds before the same person can be knocked into again.
const AGAIN: f32 = 1.5;
/// How fast the bot must be coming, how soon it would arrive and how near
/// it would pass, for someone to step out of its way.
const BEARING: f32 = 2.2;
const NOTICE: std::ops::Range<f32> = 0.15..0.8;
const BERTH: f32 = 0.75;

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Bumps {
    /// Velocity the wheels did not ask for: a shove, a rebound, a skid.
    pub push: Vec3,
    spin: f32,
    /// Pitch and roll of the body on its springs after a hit.
    pub jolt: Vec2,
    pub(super) jolt_v: Vec2,
    recent: Vec<(usize, f32)>,
    seen: Vec<(usize, Vec3)>,
    pub(super) cars: Vec<Vec3>,
    cool: f32,
    /// A crash everyone nearby turns to look at.
    #[serde(skip)]
    bang: Option<(Vec3, Instant)>,
    note: Option<(String, f32)>,
    pub home: Option<(Vec3, f32)>,
    walled: Option<u64>,
    #[cfg(test)]
    #[serde(skip)]
    pub knocks: Vec<(usize, bool)>,
    /// Whether anyone sees the bot coming, when a test must know.
    #[cfg(test)]
    #[serde(skip)]
    pub looking: Option<bool>,
    #[cfg(test)]
    #[serde(skip)]
    pub dents: u32,
}

/// Parked and moving vehicles as boxes on the ground.
pub(crate) fn cars(feed: &Feed) -> Vec<scene::Footprint> {
    let turn = |heading: f64| (std::f64::consts::FRAC_PI_2 - heading) as f32;
    let f = &feed.view;
    let trucks = f.freight.iter().map(|truck| {
        let (centre, heading) = crate::freight::vehicle_pose(feed, truck);
        let half = if truck.vehicle == sim_core::Vehicle::Truck {
            Vec2::new(1.05, 2.2)
        } else {
            Vec2::new(0.7, 1.25)
        };
        scene::Footprint { centre, yaw: turn(heading), half }
    });
    let vans = f.services.iter().map(|v| {
        let (centre, heading) = crate::services::pose(feed, v);
        let long = if v.role == sim_core::ServiceRole::Shuttle { 2.72 } else { 2.27 };
        scene::Footprint { centre, yaw: turn(heading), half: Vec2::new(1.01, long) }
    });
    trucks.chain(vans).chain(crate::lifts::footprints(feed)).collect()
}

/// How far a circle at `p` is inside a box, and the way out.
pub(crate) fn into(f: &scene::Footprint, p: Vec3, radius: f32) -> Option<(Vec3, f32)> {
    let q = Quat::from_rotation_y(-f.yaw) * (p - f.centre);
    let q = Vec2::new(q.x, q.z);
    let near = q.clamp(-f.half, f.half);
    let gap = q - near;
    let (normal, depth) = if gap.length_squared() > 1e-8 {
        let d = gap.length();
        if d >= radius {
            return None;
        }
        (gap / d, radius - d)
    } else {
        // Inside the box: out through the nearest side.
        let room = f.half - q.abs();
        if room.x < room.y {
            (Vec2::new(q.x.signum(), 0.), room.x + radius)
        } else {
            (Vec2::new(0., q.y.signum()), room.y + radius)
        }
    };
    Some((Quat::from_rotation_y(f.yaw) * Vec3::new(normal.x, 0., normal.y), depth))
}

/// Whether a point keeps `margin` clear of every vehicle.
pub(super) fn off_cars(cars: &[scene::Footprint], p: Vec3, margin: f32) -> bool {
    cars.iter().all(|f| into(f, p, margin).is_none())
}

impl Rover {
    /// Everyone within a few steps of the bot, as of the last frame.
    /// Something worth looking round at happened here.
    pub(super) fn turn_heads(&mut self, at: Vec3) {
        self.bumps.bang = Some((at, Instant::now()));
    }

    pub(super) fn near(&self) -> &[(usize, Vec3)] {
        &self.bumps.seen
    }

    pub(super) fn heading(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z
    }

    /// Bags that have already slid off are still ours, but the wheels
    /// no longer have to stop them. Count a bag in the claw just once.
    pub(super) fn loads(&self, feed: &Feed) -> f32 {
        let cargo = self.hand.carrying() || self.find_aboard(feed).is_some()
            || (self.spill.is_none() && self.hand.fall.is_none()
                && (feed.view.rover_loaded || feed.view.rover_meal.is_some()));
        u8::from(cargo) as f32 + self.pile_up(feed) as f32
    }

    pub(super) fn velocity(&self) -> Vec3 {
        self.heading() * self.speed + self.bumps.push
    }

    /// Wheels keep what lies along them. The rest is a skid.
    pub(super) fn set_velocity(&mut self, v: Vec3) {
        let v = v.with_y(0.);
        let fwd = self.heading();
        self.speed = v.dot(fwd);
        self.bumps.push = v - fwd * self.speed;
    }

    fn shake(&mut self, normal: Vec3, closing: f32) {
        let local = Quat::from_rotation_y(-self.yaw) * normal;
        let kick = (closing * 0.5).min(3.);
        self.bumps.jolt_v += Vec2::new(local.z, -local.x) * kick;
    }

    fn step_out(&mut self, feed: &Feed, by: Vec3) {
        let next = ground(feed, self.pos + by);
        if self.clear(next) && (next.y - self.pos.y).abs() < 0.6 {
            self.pos = next;
        }
    }

    /// Whatever is in the tray goes over the side.
    pub(super) fn plate_lost(&mut self, feed: &Feed) {
        let _ = feed.input.try_send(Cmd::RoverSpill);
        self.plate.job = None;
        self.bumps.note = Some(("The plate went over. Nothing left to deliver.".into(), 6.));
    }

    pub(super) fn dent(&mut self, feed: &Feed, at: Vec3) {
        self.bumps.bang = Some((at, Instant::now()));
        if self.bumps.cool > 0. {
            return;
        }
        self.bumps.cool = 1.5;
        #[cfg(test)]
        {
            self.bumps.dents += 1;
        }
        if feed.view.rover_dents < sim_core::BENT {
            let _ = feed.input.try_send(Cmd::RoverCrash);
            self.bumps.note = Some((
                if feed.view.rover_dents + 1 >= sim_core::BENT {
                    "Axle bent. Limp back to the depot."
                } else {
                    "Dented. The depot can beat that out."
                }
                .into(),
                5.,
            ));
        }
    }

    /// A wall or a drop the wheels drove into.
    pub(super) fn wall(&mut self, feed: &Feed, step: Vec3) {
        let hit = self.velocity().length();
        let way = step.normalize_or_zero();
        let h = self.handling(feed);
        if hit > SPILL * h.spill {
            self.drop_load(feed, -way);
        }
        if hit > DENT {
            self.shake(-way, hit);
            self.set_velocity(self.velocity() * -0.25);
            if hit > WALL_DENT * h.dent {
                self.dent(feed, self.pos + way);
            }
        } else {
            self.set_velocity(Vec3::ZERO);
        }
    }

    /// Through a boarded wall (`mend`): the boards take half its way off,
    /// the body rocks, and what a wall would have cost it is still owed.
    pub(super) fn breach_blow(&mut self, feed: &Feed, way: Vec3) {
        let hit = self.velocity().length();
        let h = self.handling(feed);
        if hit > SPILL * h.spill {
            self.drop_load(feed, -way);
        }
        self.shake(-way, hit * 1.6);
        if hit > WALL_DENT * 1.15 * h.dent {
            self.dent(feed, self.pos + way);
        }
        self.set_velocity(self.velocity() * 0.5);
    }

    /// Everything the bot can touch, once a frame while it is driving.
    pub(super) fn contact(&mut self, feed: &Feed, dt: f32) {
        let b = &mut self.bumps;
        b.cool -= dt;
        b.recent.retain_mut(|(_, left)| {
            *left -= dt;
            *left > 0.
        });
        if let Some((_, t)) = &mut b.note {
            *t -= dt;
            if *t <= 0. {
                b.note = None;
            }
        }
        self.vehicles(feed, dt);
        self.people(feed, dt);
        self.bots(feed);
        // The next drive step carries the full collision velocity.
        let b = &mut self.bumps;
        self.yaw += b.spin * dt;
        b.spin *= (-6. * dt).exp();
        let steps = (dt * 200.).ceil().max(1.) as u32;
        let h = dt / steps as f32;
        for _ in 0..steps {
            b.jolt_v -= (b.jolt * 120. + b.jolt_v * 9.) * h;
            b.jolt = (b.jolt + b.jolt_v * h).clamp_length_max(0.3);
        }
    }

    fn vehicles(&mut self, feed: &Feed, dt: f32) {
        let boxes = cars(feed);
        let h = self.handling(feed);
        let last = std::mem::take(&mut self.bumps.cars);
        for (i, f) in boxes.iter().enumerate() {
            if f.centre.distance_squared(self.pos) > 100. || (f.centre.y - self.pos.y).abs() > 2. {
                continue;
            }
            let Some((n, depth)) = into(f, self.pos, BOT) else { continue };
            let car = last
                .get(i)
                .map_or(Vec3::ZERO, |&was| ((f.centre - was) / dt.max(1e-3)).with_y(0.).clamp_length_max(15.));
            let relative = self.velocity() - car;
            let closing = -relative.dot(n);
            if closing > 0. {
                let bounce = if closing > 1.5 { 1.3 } else { 1. };
                self.bumps.spin += self.heading().cross(n).y * closing * 0.6;
                self.set_velocity(relative + n * closing * bounce + car);
                self.shake(n, closing);
                if closing > SPILL * h.spill {
                    self.drop_load(feed, n);
                }
                if closing > DENT * h.dent {
                    self.dent(feed, self.pos - n * BOT);
                }
            }
            self.step_out(feed, n * depth);
        }
        self.bumps.cars = boxes.iter().map(|f| f.centre).collect();
    }

    /// The island's own bots are bodies too: lighter than this one, thrown
    /// by it and, hit hard enough, put on their sides (`town_bots/body.rs`).
    fn bots(&mut self, feed: &Feed) {
        let mine = MASS + LOAD * self.loads(feed);
        let Some(hit) = crate::town_bots::strike(feed, self.pos, self.velocity(), mine, BOT) else { return };
        if hit.closing > KNOCK {
            let h = self.handling(feed);
            self.shake(hit.normal, hit.closing);
            self.bumps.spin += self.heading().cross(hit.normal).y * hit.closing * 0.4;
            if hit.closing > SPILL * h.spill {
                self.drop_load(feed, hit.normal);
            }
            if hit.closing > DENT * h.dent {
                self.bumps.bang = Some((self.pos - hit.normal * BOT, Instant::now()));
            }
        }
        self.set_velocity(hit.velocity);
        self.step_out(feed, hit.normal * hit.depth);
    }

    fn people(&mut self, feed: &Feed, dt: f32) {
        let d = &feed.data;
        let h = self.handling(feed);
        let seen = std::mem::take(&mut self.bumps.seen);
        let mut now = Vec::new();
        // A stiffer front (`hard` below 1) lands like a heavier bot.
        let mine = (MASS + LOAD * self.loads(feed)) / h.hard;
        for (i, person) in d.people.iter().enumerate() {
            let pose = &feed.view.poses[i];
            // A cheap test first: who is in a room far from here.
            if !person.is_active()
                || person.born_at.is_some()
                || pose.voyage.is_some()
                || pose.act == sim_core::Act::Sleep
                || crate::freight::riding(feed, i)
                || crate::services::riding(feed, i)
            {
                continue;
            }
            let at = crate::location(feed, i);
            let gap = (self.pos - at).with_y(0.);
            if gap.length_squared() > 16. || (at.y - self.pos.y).abs() > 1. {
                continue;
            }
            now.push((i, at));
            let icon = person.machine.is_some();
            let lying = crate::tumble::lying(feed, i);
            let spots: Vec<(Vec3, f32)> = match lying {
                Some(along) => along.into_iter().map(|p| (p, LYING)).collect(),
                None => vec![(at, if icon { ICON } else { SHINS })],
            };
            let walk = seen
                .iter()
                .find(|s| s.0 == i)
                .map_or(Vec3::ZERO, |s| ((at - s.1) / dt.max(1e-3)).with_y(0.).clamp_length_max(2.5));
            let mut touched = false;
            for (spot, radius) in spots {
                let gap = (self.pos - spot).with_y(0.);
                let reach = BOT + radius;
                let dist = gap.length();
                if dist >= reach {
                    continue;
                }
                touched = true;
                let n = if dist > 1e-3 { gap / dist } else { -self.heading() };
                let v = self.velocity();
                let closing = -v.dot(n);
                let knock = closing > KNOCK;
                if knock {
                    self.shake(n, closing);
                    self.bumps.spin += self.heading().cross(n).y * closing * 0.4;
                    if closing > SPILL * h.spill {
                        self.drop_load(feed, n);
                    }
                }
                let mut hard = closing > HARD * h.hard;
                if icon {
                    // An Icon does not move.
                    self.set_velocity(v + n * closing.max(0.) * if knock { 1.5 } else { 1. });
                } else if lying.is_some() {
                    // Nobody is driven over: the bot stops against them.
                    self.set_velocity(v + n * closing.max(0.));
                    hard = true;
                    if knock {
                        crate::tumble::push(feed, i, -n * closing * 0.5, self.pos);
                    }
                } else if closing > PRESS {
                    // Two bodies share the blow by their weights.
                    let theirs = crate::tumble::mass(feed, i);
                    let spring = 1. + if knock { BOUNCE } else { 0. };
                    self.set_velocity(v + n * spring * closing * theirs / (mine + theirs));
                    let dv = -n * spring * closing * mine / (mine + theirs);
                    hard = crate::tumble::would_fall(feed, i, dv);
                    crate::tumble::push(feed, i, dv, self.pos);
                } else {
                    // Leaning on someone, or in their way: they do not give,
                    // and somebody walking simply moves the bot aside.
                    let along = walk.dot(n).max(0.);
                    let mut v = v + n * closing.max(0.);
                    if along > 0.2 {
                        v += n * (along + 0.4 - v.dot(n)).max(0.);
                    }
                    self.set_velocity(v);
                }
                if knock && !self.bumps.recent.iter().any(|r| r.0 == i) {
                    let _ = feed.input.try_send(Cmd::RoverKnock(i, hard));
                    #[cfg(test)]
                    self.bumps.knocks.push((i, hard));
                    self.bumps.recent.push((i, AGAIN));
                    if hard {
                        self.bumps.bang = Some((at, Instant::now()));
                    }
                }
                self.step_out(feed, n * (reach - dist));
            }
            if !touched && !icon && lying.is_none() {
                self.warn(feed, i, at);
            }
        }
        self.bumps.seen = now;
    }

    /// Something of the bot's other than its bumper hit someone: the claw,
    /// or a bag it threw.
    pub(super) fn struck(&mut self, feed: &Feed, who: usize, hard: bool, at: Vec3) {
        if self.bumps.recent.iter().any(|r| r.0 == who) {
            return;
        }
        let _ = feed.input.try_send(Cmd::RoverKnock(who, hard));
        #[cfg(test)]
        self.bumps.knocks.push((who, hard));
        self.bumps.recent.push((who, AGAIN));
        if hard {
            self.bumps.bang = Some((at, Instant::now()));
        }
    }

    /// Someone who sees the bot bearing down on them steps out of its way.
    /// With a bell on, everyone hears it coming.
    fn warn(&self, feed: &Feed, who: usize, at: Vec3) {
        let v = self.velocity();
        let speed = v.length();
        if speed < BEARING || crate::tumble::busy(feed, who) {
            return;
        }
        let to = (at - self.pos).with_y(0.);
        let arrives = to.dot(v) / (speed * speed);
        let miss = to - v * arrives;
        if !NOTICE.contains(&arrives) || miss.length() > BERTH {
            return;
        }
        // Whether they were looking: the same answer for the whole approach.
        let looking = feed.view.rover_bell.is_some() || (who as u64 * 7 + feed.view.minute / 2) % 4 != 0;
        #[cfg(test)]
        let looking = self.bumps.looking.unwrap_or(looking);
        if !looking {
            return;
        }
        let side = miss.try_normalize().unwrap_or_else(|| {
            let across = Vec3::Y.cross(v / speed);
            if who % 2 == 0 { across } else { -across }
        });
        crate::tumble::step_aside(feed, who, side * (BOT + SHINS + 0.2 - miss.length()).clamp(0.35, 0.95));
    }

    /// The bot may not drive: it is on the bench or facing the wall.
    pub(super) fn held(&mut self, feed: &Feed) -> bool {
        let f = &feed.view;
        if let Some(g) = f.rover_grounded
            && self.bumps.walled != Some(g.until)
        {
            self.bumps.walled = Some(g.until);
            if let Some((home, yaw)) = self.bumps.home {
                self.pos = home;
                self.yaw = yaw + std::f32::consts::PI;
            }
            self.air_ground(feed);
            self.bumps.push = Vec3::ZERO;
            self.lift = None;
            self.let_go(feed);
            self.overview = false;
        }
        f.rover_grounded.is_some() || f.rover_bench.is_some() || f.rover_kit.fitting.is_some()
    }

    pub(super) fn can_mend(&self, feed: &Feed) -> bool {
        let f = &feed.view;
        f.rover_dents > 0
            && f.rover_bench.is_none()
            && self.velocity().length() < 0.5
            && self.bumps.home.is_some_and(|(home, _)| home.distance(self.pos) < 6.)
    }

    pub(super) fn knock_instruction(&self, feed: &Feed) -> Option<String> {
        let f = &feed.view;
        let d = &feed.data;
        let first = |who: usize| d.people[who].name.split(' ').next().unwrap_or("Someone").to_string();
        if let Some(g) = f.rover_grounded {
            return Some(format!(
                "Facing the wall · {} carried you home · {} min",
                first(g.by),
                g.until.saturating_sub(f.minute).max(1)
            ));
        }
        if let Some(b) = f.rover_bench {
            let left = b.until.saturating_sub(f.minute).max(1);
            return Some(match b.by {
                Some(who) => format!("On the bench · {} is beating out the dents · {left} min", first(who)),
                None => format!("On the depot cradle · nobody is in, so it is slow · {left} min"),
            });
        }
        if let Some((note, _)) = self.bumps.note.as_ref().filter(|_| self.spill.is_none()) {
            return Some(note.clone());
        }
        (self.can_mend(feed) && !f.rover_loaded && f.rover_meal.is_none())
            .then(|| "Z have the dents beaten out".to_string())
    }

    /// The bottom bar: what state the bot is in and what it is wearing.
    pub(super) fn knock_rows(&self, ui: &mut egui::Ui, feed: &Feed) {
        let f = &feed.view;
        let first = |who: usize| feed.data.people[who].name.split(' ').next().unwrap_or("Someone");
        if f.rover_dents > 0 && f.rover_bench.is_none() {
            let state = if f.rover_dents >= sim_core::BENT {
                "Bent axle · limping".to_string()
            } else {
                format!("Dented ×{} · slower and pulling to one side", f.rover_dents)
            };
            ui.colored_label(crate::theme::LAMP, format!("{state}   Z at the depot to have it mended"));
        }
        if let Some(bell) = f.rover_bell {
            let left = (bell.deliveries + 2).saturating_sub(f.rover_deliveries).max(1);
            ui.label(format!(
                "Wearing {}’s bell · {left} careful {} and it comes off",
                first(bell.by),
                if left == 1 { "delivery" } else { "deliveries" }
            ));
        }
    }

    /// A crash close by that someone standing at `p` would turn to.
    pub fn bang(&self, p: Vec3) -> Option<Vec3> {
        if let Some(at) = self.air_show(p) {
            return Some(at);
        }
        let (at, when) = self.bumps.bang?;
        let t = when.elapsed().as_secs_f32();
        ((0.25..3.).contains(&t) && (1.5..144.).contains(&at.distance_squared(p))).then_some(at)
    }
}

#[test]
fn a_box_pushes_a_circle_out_the_nearest_way() {
    let f = scene::Footprint {
        centre: Vec3::new(10., 0., 10.),
        yaw: std::f32::consts::FRAC_PI_2,
        half: Vec2::new(1., 2.),
    };
    // Turned a quarter, the long side lies along X.
    assert!(into(&f, Vec3::new(12.7, 0., 10.), 0.5).is_none());
    let (n, depth) = into(&f, Vec3::new(12.3, 0., 10.), 0.5).unwrap();
    assert!(n.distance(Vec3::X) < 1e-4 && (depth - 0.2).abs() < 1e-4);
    let (n, depth) = into(&f, Vec3::new(10., 0., 10.6), 0.5).unwrap();
    assert!(n.distance(Vec3::Z) < 1e-4 && (depth - 0.9).abs() < 1e-4, "{n} {depth}");
    assert!(off_cars(&[f], Vec3::new(10., 0., 11.6), 0.5));
}

#[test]
#[ignore = "full island"]
fn bumps() {
    use KeyCode::*;
    // Day 3, late morning: the depot truck is parked where the bot loads.
    let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 3580);
    let mut r = Rover::default();
    r.start(&feed);
    let boxes = cars(&feed);
    assert!(off_cars(&boxes, r.pos, BOT) && off_cars(&boxes, r.depot_pad, 0.4), "loads clear of the truck");
    let home = r.pos;
    let step = |r: &mut Rover, f: &Feed, key: Option<KeyCode>| {
        let mut keys = ButtonInput::default();
        if let Some(k) = key {
            keys.press(k);
        }
        assert!(r.frame(f, &keys, 0.02).translation.is_finite());
        crate::tumble::step(f, 0.02);
    };
    let wait = |f: &mut Feed, done: &dyn std::ops::Fn(&Feed) -> bool| {
        for _ in 0..500 {
            f.refresh();
            if done(f) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the island never answered");
    };
    // Flat out into the side of a parked vehicle.
    let (truck, run) = boxes
        .iter()
        .filter(|f| f.centre.distance(home) < 80.)
        .find_map(|f| {
            let side = Quat::from_rotation_y(f.yaw) * Vec3::X;
            [1., -1.].into_iter().find_map(|s| {
                let from = ground(&feed, f.centre + side * s * (f.half.x + 5.));
                let open = (0..10).all(|i| r.clear(ground(&feed, from.lerp(f.centre, i as f32 / 10. * 0.75))));
                (open && (from.y - f.centre.y).abs() < 0.4).then_some((*f, from))
            })
        })
        .expect("a vehicle with room beside it");
    r.pos = run;
    let to = (truck.centre - run).with_y(0.).normalize();
    r.yaw = (-to.x).atan2(-to.z);
    let mut fastest = 0_f32;
    let mut rebound = false;
    for _ in 0..120 {
        step(&mut r, &feed, Some(KeyW));
        fastest = fastest.max(r.speed);
        rebound |= r.speed < -0.3;
        assert!(into(&truck, r.pos, BOT - 0.05).is_none(), "the bot never enters the truck");
    }
    assert!(fastest > 4. && rebound, "top {fastest}");
    assert!(r.bumps.dents >= 1);
    wait(&mut feed, &|f| f.view.rover_dents >= 1);
    step(&mut r, &feed, None);
    assert!(plate::shown(&r, &feed).contains("Dented"));
    // Into someone standing in the open.
    let d = feed.data.clone();
    let who = (0..d.people.len())
        .filter(|&i| {
            let p = &d.people[i];
            let pose = &feed.view.poses[i];
            p.is_active() && p.machine.is_none() && p.born_at.is_none() && pose.act != sim_core::Act::Sleep
        })
        .find(|&i| {
            let at = crate::location(&feed, i);
            let g = ground(&feed, at);
            (g.y - at.y).abs() < 0.3
                && r.clear(g)
                && r.clear(ground(&feed, g + Vec3::X * 3.))
                && off_cars(&boxes, g, 4.)
                && (0..d.people.len()).all(|j| j == i || crate::location(&feed, j).distance(at) > 4.5)
        })
        .expect("someone out in the open");
    let stood = crate::location(&feed, who);
    r.pos = ground(&feed, stood + Vec3::X * 3.);
    r.yaw = std::f32::consts::FRAC_PI_2;
    r.speed = 0.;
    r.bumps.knocks.clear();
    // They see it coming, a little to one side of them, and step clear.
    r.bumps.looking = Some(true);
    r.pos = ground(&feed, stood + Vec3::X * 6. + Vec3::Z * 0.3);
    for _ in 0..100 {
        step(&mut r, &feed, Some(KeyW));
    }
    assert!(r.pos.x < stood.x - 1., "the bot went by");
    assert!(r.bumps.knocks.is_empty(), "and touched nobody: {:?}", r.bumps.knocks);
    let aside = crate::tumble::body(&feed, who).expect("they stepped aside");
    assert!(aside.root().y < stood.z - 0.4 && aside.falls == 0, "{aside:?}");
    for _ in 0..600 {
        crate::tumble::step(&feed, 0.02);
    }
    assert_eq!(crate::location(&feed, who), stood, "and stepped back");
    // Looking the other way, they are hit.
    r.bumps.looking = Some(false);
    r.pos = ground(&feed, stood + Vec3::X * 3.);
    r.speed = 0.;
    for _ in 0..60 {
        step(&mut r, &feed, Some(KeyW));
        let them = crate::location(&feed, who);
        assert!(r.pos.with_y(0.).distance(them.with_y(0.)) > BOT + SHINS - 0.12, "never through them");
    }
    assert_eq!(r.bumps.knocks.len(), 1, "one knock, not one a frame");
    assert_eq!(r.bumps.knocks[0].0, who);
    for _ in 0..40 {
        step(&mut r, &feed, None);
    }
    // The blow moved them: the way the bot was going, stepping or falling.
    let thrown = crate::tumble::body(&feed, who).expect("they are thrown");
    assert!(thrown.root().x < stood.x - 0.2, "{thrown:?}");
    assert!(thrown.steps + thrown.falls >= 1 && !crate::tumble::busy(&feed, who + 1));
    assert!(!r.bumps.knocks[0].1 || thrown.falls > 0, "a hard knock is one that floors them");
    println!("{} steps, {} falls", thrown.steps, thrown.falls);
    // Left alone they get up, look, walk back and are where they were.
    for _ in 0..1500 {
        crate::tumble::step(&feed, 0.02);
    }
    assert!(!crate::tumble::busy(&feed, who));
    assert_eq!(crate::location(&feed, who), stood);
    wait(&mut feed, &|f| f.view.rover_word.who == who && f.view.rover_word.serial > 0);
    step(&mut r, &feed, None);
    let (speaker, line) = r.caption(&feed).expect("they say so");
    assert_eq!(speaker, who);
    println!("{}: {line}", feed.data.people[who].name);
    // Twice more and the bot wears a bell; once more and it is carried home.
    for _ in 0..2 {
        feed.input.try_send(Cmd::RoverKnock(who, false)).unwrap();
    }
    wait(&mut feed, &|f| f.view.rover_bell.is_some());
    let text = plate::shown(&r, &feed);
    assert!(text.contains("bell"), "{text}");
    feed.input.try_send(Cmd::RoverKnock(who, false)).unwrap();
    wait(&mut feed, &|f| f.view.rover_grounded.is_some());
    step(&mut r, &feed, Some(KeyW));
    assert_eq!(r.pos, home);
    for _ in 0..20 {
        step(&mut r, &feed, Some(KeyW));
    }
    assert_eq!(r.pos, home, "facing the wall, going nowhere");
    assert!(plate::shown(&r, &feed).contains("Facing the wall"));
    println!("{}", feed.view.rover_word.text);
}
