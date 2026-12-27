//! Off the ground. The bot's wheels follow the ground only while the ground
//! is there: drive over a crest, a bank or the end of the old loading ramp
//! faster than the ground falls away and it carries on up, comes round and
//! comes down. Nothing here is a stunt. A jump is the speed it had, the
//! slope it left and where the ground was when it got back.
//!
//! Coming down is a blow like any other. A drop of a hand's width is the
//! springs' business; from knee height the load shifts and the plate slops;
//! from the ramp, on the level, the load carries on without the bot; and
//! from high enough it dents. Ground that falls away under a landing takes
//! most of the blow out of it, which is the whole art.
use super::*;
use std::time::Instant;

const G: f32 = 9.81;
/// How far the wheels hang down to keep hold of ground that falls away.
const DROOP: f32 = 0.015;
/// Wheels this far up are not steering or driving anything.
const CLEAR: f32 = 0.06;
/// Closing speed with the ground that throws the load, and that dents.
const SHED: f32 = 4.5;
const DENT: f32 = 7.5;
/// Rear axle to front.
const WHEELBASE: f32 = 0.66;
/// How long and how far off the ground counts as a jump worth a word.
const AIRTIME: f32 = 0.3;
const FAR: f32 = 1.5;
/// How far away a jump can be seen from.
const SEEN: f32 = 35.;

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Air {
    /// Vertical speed, up positive; on the ground, the climb of the road.
    vy: f32,
    /// Height of the wheels over the ground under them.
    clearance: f32,
    /// Where the wheels last had the ground, and for how long they have not.
    from: Option<(Vec3, f32)>,
    /// How far the nose is up while it flies.
    pitch: f32,
    /// It left the ground from the old loading ramp.
    ramp: bool,
    /// Seconds until another landing can be called a jump.
    cool: f32,
    /// The last jump: tenths of a metre, how it landed, seconds left to say so.
    #[serde(skip)]
    last: Option<(u32, sim_core::Landing, f32)>,
    /// Something in the air that people further off turn to watch.
    #[serde(skip)]
    show: Option<(Vec3, Instant)>,
    #[cfg(test)]
    #[serde(skip)]
    pub jumps: Vec<(u32, sim_core::Landing)>,
    #[cfg(test)]
    #[serde(skip)]
    pub highest: f32,
}

impl Rover {
    /// The wheels have nothing under them.
    pub(super) fn flying(&self) -> bool {
        self.air.clearance > CLEAR
    }

    /// The nose-up angle to draw while it flies.
    pub(super) fn air_pitch(&self) -> Option<f32> {
        self.flying().then_some(self.air.pitch)
    }

    /// Climb per metre over the last wheelbase travelled along `dir`.
    fn grade_behind(&self, feed: &Feed, at: Vec3, dir: Vec3) -> f32 {
        (ground(feed, at).y - ground(feed, at - dir * WHEELBASE).y) / WHEELBASE
    }

    /// The wheels rolled to `next` on the ground. Either they are still on
    /// it, or the ground fell away faster than the bot could follow.
    pub(super) fn ride(&mut self, feed: &Feed, next: Vec3, dt: f32) -> Vec3 {
        let step = (next - self.pos).with_y(0.);
        let dir = step.normalize_or_zero();
        let free = self.pos.y + self.air.vy * dt - 0.5 * G * dt * dt;
        if dt > 0. && free > next.y + DROOP {
            if self.air.from.is_none() {
                self.air.from = Some((self.pos, 0.));
                self.air.ramp = crate::ramp::near(feed, self.pos, 0.6);
                self.air.pitch = self.grade_behind(feed, self.pos, dir).atan() * self.speed.signum();
            }
            self.air.vy -= G * dt;
            self.air.clearance = free - next.y;
            return next.with_y(free);
        }
        if self.air.from.is_some() {
            // The last hand's width of a fall, taken on the wheels.
            self.pos = next;
            self.touch_down(feed);
            return next;
        }
        self.air.clearance = 0.;
        self.air.vy = if dt > 0. { step.length() / dt * self.grade_behind(feed, next, dir) } else { 0. };
        next
    }

    /// Thrown straight up off its wheels at `speed`, keeping whatever way it
    /// had on. From here it is a flight like any other.
    pub(super) fn air_kick(&mut self, speed: f32) {
        self.air.from = Some((self.pos, 0.));
        self.air.ramp = false;
        self.air.pitch = 0.08 * self.speed.signum();
        self.air.vy = self.air.vy.max(0.) + speed;
        self.air.clearance = CLEAR + 0.02;
        self.pos.y += CLEAR + 0.02;
    }

    /// A frame with no ground under the wheels: nothing steers, drives or
    /// brakes. It keeps the speed it left with and falls.
    pub(super) fn fly(&mut self, feed: &Feed, dt: f32) {
        self.air.cool = (self.air.cool - dt).max(0.);
        let step = self.velocity() * dt;
        let mut under = ground(feed, self.pos + step);
        if !self.clear(under) {
            // A wall, or the sea: it stops there and comes straight down.
            self.wall(feed, step);
            self.set_velocity(Vec3::ZERO);
            under = ground(feed, self.pos);
        }
        let y = self.pos.y + self.air.vy * dt - 0.5 * G * dt * dt;
        self.air.vy -= G * dt;
        if let Some((_, t)) = &mut self.air.from {
            *t += dt;
        }
        self.wheel -= self.speed * dt / 0.19;
        if y > under.y + DROOP {
            self.pos = under.with_y(y);
            self.air.clearance = y - under.y;
            // The nose follows the way it is falling, slowly.
            let way = self.air.vy.atan2(self.speed.abs().max(0.5)) * self.speed.signum() * 0.5;
            self.air.pitch += (way - self.air.pitch) * (1. - (-1.6 * dt).exp());
            if self.air.clearance > 0.5 && self.air.show.is_none_or(|(_, t)| t.elapsed().as_secs_f32() > 1.) {
                self.air.show = Some((self.pos, Instant::now()));
            }
            #[cfg(test)]
            {
                self.air.highest = self.air.highest.max(self.air.clearance);
            }
        } else {
            self.pos = under;
            self.touch_down(feed);
        }
        self.contact(feed, dt);
        self.shift = Vec3::ZERO;
        self.drift = Vec3::ZERO;
    }

    /// The wheels meet the ground again.
    fn touch_down(&mut self, feed: &Feed) {
        let dir = self.velocity().try_normalize().unwrap_or_else(|| self.heading());
        let half = dir * (WHEELBASE * 0.5);
        let slope = (ground(feed, self.pos + half).y - ground(feed, self.pos - half).y) / WHEELBASE;
        let along = self.velocity().length() * slope;
        // The part of the fall the ground does not share.
        let closing = ((along - self.air.vy) / (1. + slope * slope).sqrt()).max(0.);
        self.air.vy = along;
        self.air.clearance = 0.;
        let h = self.handling(feed);
        let laden = self.spill.is_none()
            && (feed.view.rover_loaded
                || feed.view.rover_meal.is_some()
                || self.hand.carrying()
                || self.find_aboard(feed).is_some());
        // The nose goes down onto the springs and comes back.
        self.bumps.jolt_v.x -= (closing * 0.9).min(6.);
        self.springs_land(closing);
        let mut how = sim_core::Landing::Clean;
        if closing > 2. {
            self.set_velocity(self.velocity() * (1. - (closing * 0.035).min(0.3)));
        }
        if closing > SHED * h.spill && laden {
            self.drop_load(feed, dir);
            how = sim_core::Landing::Shed;
        }
        if closing > DENT * h.dent {
            self.dent(feed, self.pos);
            how = sim_core::Landing::Hard;
        }
        if closing > 3. {
            // It comes back up off its tyres once.
            self.air.vy += closing * 0.2;
            self.turn_heads(self.pos);
        }
        let Some((from, time)) = self.air.from.take() else { return };
        let far = (self.pos - from).with_y(0.).length();
        if time < AIRTIME || far < FAR || self.air.cool > 0. {
            return;
        }
        self.air.cool = 2.;
        let tenths = (far * 10.).round() as u32;
        self.air.last = Some((tenths, how, 7.));
        self.air.show = Some((self.pos, Instant::now()));
        #[cfg(test)]
        self.air.jumps.push((tenths, how));
        // Whoever is nearest and near enough saw it.
        let seen_by = feed
            .data
            .people
            .iter()
            .enumerate()
            .filter(|(_, p)| p.is_active())
            .map(|(i, _)| (i, crate::location(feed, i)))
            .map(|(i, at)| (i, at.distance_squared(self.pos).min(at.distance_squared(from))))
            .filter(|&(_, d)| d < SEEN * SEEN)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        let _ = feed.input.try_send(Cmd::RoverJump(
            tenths,
            [f64::from(self.pos.x), f64::from(self.pos.z)],
            self.air.ramp,
            how,
            seen_by,
        ));
    }

    /// Put down wherever it is, with no fall to answer for: someone carried
    /// it, or the driver let go of the wheel.
    pub(super) fn air_ground(&mut self, feed: &Feed) {
        if self.air.clearance > 0. || self.air.from.is_some() {
            self.pos = ground(feed, self.pos);
        }
        self.air.vy = 0.;
        self.air.clearance = 0.;
        self.air.from = None;
    }

    /// Tick the things that outlast a flight.
    pub(super) fn air_step(&mut self, dt: f32) {
        if !self.flying() {
            self.air.cool = (self.air.cool - dt).max(0.);
        }
        if let Some((_, _, left)) = &mut self.air.last {
            *left -= dt;
            if *left <= 0. {
                self.air.last = None;
            }
        }
    }

    /// A bot in the air, or just down, that someone at `p` would watch.
    pub(super) fn air_show(&self, p: Vec3) -> Option<Vec3> {
        let (at, when) = self.air.show?;
        (when.elapsed().as_secs_f32() < 4. && at.distance_squared(p) < SEEN * SEEN).then_some(if self.flying() {
            self.pos
        } else {
            at
        })
    }

    /// The one line about flying, when there is something to say.
    pub(super) fn air_instruction(&self, feed: &Feed) -> Option<String> {
        use sim_core::Landing::*;
        if self.flying() && self.air.clearance > 0.4 {
            return Some("In the air".into());
        }
        if let Some((tenths, how, _)) = self.air.last {
            let d = format!("{}.{} m", tenths / 10, tenths % 10);
            return Some(match how {
                Clean => format!("Jumped {d} and landed it"),
                Shed => format!("Jumped {d} · the load went on without you"),
                Hard => format!("Jumped {d} · came down hard"),
            });
        }
        if self.spill.is_some() || !crate::ramp::near(feed, self.pos, 4.) {
            return None;
        }
        let first = |who: usize| feed.data.people[who].name.split(' ').next().unwrap_or("Someone").to_string();
        Some(match &feed.view.rover_jump {
            Some(j) => format!(
                "The old loading ramp · the stake is at {}.{} m · {} saw it",
                j.decimetres / 10,
                j.decimetres % 10,
                first(j.seen_by)
            ),
            None => "The old loading ramp · nobody has ever gone off the end".into(),
        })
    }
}

#[cfg(test)]
fn island() -> Feed {
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 0);
    let bed = crate::roadbed::RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
    let _ = feed.roads.set(std::sync::Arc::new(bed));
    feed
}

#[cfg(test)]
fn press(key: KeyCode) -> ButtonInput<KeyCode> {
    let mut input = ButtonInput::default();
    input.press(key);
    input
}

#[test]
#[ignore = "builds the island terrain"]
fn off_the_end_of_the_ramp() {
    let feed = island();
    let site = crate::ramp::site(&feed).expect("the ramp");
    let mut r = Rover::default();
    r.start(&feed);
    // From a standing start at the head of the mat, flat out.
    r.pos = ground(&feed, site.foot - site.dir * 8.5);
    r.yaw = (-site.dir.x).atan2(-site.dir.z);
    r.speed = 0.;
    r.frame(&feed, &ButtonInput::default(), 0.016);
    let start = r.pos;
    let mut left = None;
    let mut top: f32 = 0.;
    for _ in 0..600 {
        r.frame(&feed, &press(KeyCode::KeyW), 1. / 60.);
        top = top.max(r.speed);
        if r.flying() && left.is_none() {
            left = Some((r.pos, r.speed));
        }
        if !r.air.jumps.is_empty() {
            break;
        }
    }
    let (lip, speed) = left.expect("it never left the ground");
    assert!(lip.distance(site.lip()) < 1., "left the ground at {lip:?}, lip {:?}", site.lip());
    let &(tenths, how) = r.air.jumps.first().expect("it never came down");
    println!(
        "start {start:?} top speed {top:.1} left at {speed:.1} m/s, flew {:.1} m, {:.2} m up, landed {how:?} at {:?}",
        tenths as f32 / 10.,
        r.air.highest,
        r.pos
    );
    assert!((40..120).contains(&tenths), "{tenths}");
    assert!(r.air.highest > 1.2);
    assert_eq!(how, sim_core::Landing::Clean);
    assert!(r.pos.y < site.foot.y, "it lands down the beach");
    // It does not end up in the sea when the driver brakes.
    for _ in 0..240 {
        r.frame(&feed, &press(KeyCode::Space), 1. / 60.);
    }
    assert!(r.speed.abs() < 0.1 && !r.flying() && r.clear(r.pos));
}

#[test]
#[ignore = "builds the island terrain"]
fn a_drop_is_fallen_off_not_stopped_at() {
    let feed = island();
    let site = crate::ramp::site(&feed).expect("the ramp");
    let mut r = Rover::default();
    r.start(&feed);
    // Standing on the deck near the lip, facing over its side.
    let side = site.dir.cross(Vec3::Y);
    r.pos = ground(&feed, site.foot + site.dir * (crate::ramp::LENGTH - 0.8));
    let deck = r.pos.y;
    r.yaw = (-side.x).atan2(-side.z);
    r.speed = 0.;
    let mut fell = false;
    for _ in 0..240 {
        r.frame(&feed, &press(KeyCode::KeyW), 1. / 60.);
        fell |= r.flying();
        if fell && !r.flying() {
            break;
        }
    }
    assert!(fell, "it never went over the side");
    assert!(r.pos.y < deck - 1., "it is still up at {:?}", r.pos);
    assert!((r.pos.y - ground(&feed, r.pos).y).abs() < 0.3 || r.flying());
    // Falling off the side is a hop at most.
    assert!(r.air.jumps.iter().all(|&(tenths, _)| tenths < 30), "{:?}", r.air.jumps);
    // Driving back at the side of the deck, it is a wall.
    r.yaw += std::f32::consts::PI;
    for _ in 0..120 {
        r.frame(&feed, &press(KeyCode::KeyW), 1. / 60.);
    }
    assert!(r.pos.y < deck - 1., "it climbed a trestle");
}

#[test]
#[ignore = "builds the island terrain"]
fn ordinary_driving_stays_on_the_ground() {
    let feed = island();
    let mut r = Rover::default();
    r.start(&feed);
    // Up the road from the depot towards the village, flat out.
    let mut airborne = 0;
    let mut frames = 0;
    r.yaw = (-0.894f32).atan2(0.447);
    for _ in 0..900 {
        r.frame(&feed, &press(KeyCode::KeyW), 1. / 60.);
        frames += 1;
        airborne += u32::from(r.flying());
    }
    println!("{airborne} of {frames} frames in the air, at {:?}, jumps {:?}", r.pos, r.air.jumps);
    assert!(airborne * 20 < frames, "{airborne} of {frames} frames in the air");
    assert!(r.air.jumps.is_empty());
}

#[test]
#[ignore = "builds the island terrain"]
fn a_load_does_not_land_with_the_bot() {
    let mut feed = island();
    let site = crate::ramp::site(&feed).expect("the ramp");
    let mut r = Rover::default();
    r.start(&feed);
    let stop = feed.view.salt_stops[r.stop];
    feed.input.try_send(Cmd::Rover { station: stop.station, unload: false, request: None }).unwrap();
    for _ in 0..3000 {
        feed.refresh();
        if feed.view.rover_loaded {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(feed.view.rover_loaded, "no bag came aboard");
    r.pos = ground(&feed, site.foot - site.dir * 8.5);
    r.yaw = (-site.dir.x).atan2(-site.dir.z);
    for _ in 0..600 {
        r.frame(&feed, &press(KeyCode::KeyW), 1. / 60.);
        if !r.air.jumps.is_empty() {
            break;
        }
    }
    let &(tenths, how) = r.air.jumps.first().expect("it never came down");
    println!("laden: flew {:.1} m, landed {how:?}", tenths as f32 / 10.);
    assert_eq!(how, sim_core::Landing::Shed);
    assert!(r.spill.is_some() || r.hand.fall.is_some(), "the bag stayed aboard");
}
