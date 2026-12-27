//! Down to the axles. Every long road has one soft place
//! (`sim_core::lifts::soft`, drawn by `crate::mire`), and in the wet it
//! takes the bot as it takes a truck. Nothing is rolled for: the wheels
//! go down while the bot is slow in it, faster under a load, slower in
//! low range, and come back up while it keeps moving. Carry speed through
//! and it is a patch of drag; arrive slow and heavy and it sits down.
//!
//! Out again is the driver's work. Rock it: forward and back in turn,
//! each push about as long as the last, and the swing builds until it
//! climbs out. Hold one way and it only digs. Or shut the claw on firm
//! ground and haul. Or sit there, and the next truck along that road
//! stops and whoever is in it gets down and shoves.
use super::*;
use sim_core::lifts::Wet;

/// Slower than this in the soft, the wheels go down, metres a second.
const FLOAT: f32 = 2.2;
/// Speed the soft takes for every metre through the worst of it.
const SUCK: f32 = 0.7;
/// Seconds standing in the worst of it, empty, before it is in.
const DOWN: f32 = 2.4;
/// A push shorter or longer than this does not build the swing, seconds.
const BEAT: std::ops::Range<f32> = 0.25..1.3;
/// How far the body sits down, metres.
const DROP: f32 = 0.085;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Mire {
    /// How far down the wheels are, nought to one.
    sink: f32,
    /// In, and where it sat down: the soft place and the spot.
    stuck: Option<(usize, Vec3)>,
    /// The swing built up by rocking, nought to one.
    rock: f32,
    /// The way of the push in hand, and how long it has been held.
    way: f32,
    held: f32,
    /// Seconds for which the ground cannot take it again.
    clear: f32,
    /// Hands were on it last frame.
    #[serde(skip)]
    hands: bool,
}

impl Rover {
    /// What the soft place is doing to the bot this frame. Run before
    /// the wheels are driven.
    pub(super) fn mire_step(&mut self, feed: &Feed, dt: f32) {
        self.mire.clear = (self.mire.clear - dt).max(0.);
        if let Some((spot, at)) = self.mire.stuck {
            // Hauled out by the claw, carried off, or the island says
            // somebody got it out.
            let aid = crate::lifts::aid(feed);
            if let Some((true, false)) = aid {
                self.mire.hands = true;
                let beat = crate::lifts::heave(crate::tempo::beat());
                self.bumps.jolt_v.x -= (0.4 + 1.8 * beat) * dt;
            }
            if self.pos.distance(at) > 0.45 {
                self.mire_out(feed, 0., true);
            } else if matches!(aid, Some((_, true))) || self.mire.hands && feed.view.rover_mired.is_none() {
                self.mire_out(feed, 2.4, false);
                self.gear_flash("Shoved out of the hole".into());
            } else if feed.view.mires.get(spot).is_none_or(|m| m.wet == Wet::Dry) && self.mire.sink > 0. {
                // The ground firms up under it and lets go by degrees.
                self.mire.sink = (self.mire.sink - dt / 20.).max(0.);
                if self.mire.sink < 0.5 {
                    self.mire_out(feed, 0., true);
                }
            }
            return;
        }
        // Close in behind a truck that is down in it, the bot stands on
        // what the truck has already pressed flat.
        let pressed = crate::lifts::bogged(feed).iter().any(|(_, at, ..)| at.distance_squared(self.pos) < 49.);
        let soft = crate::mire::under(feed, self.pos).filter(|_| !pressed && !self.find_floats(feed) && !self.flying() && self.mire.clear == 0.);
        let Some((spot, depth)) = soft else {
            self.mire.sink = (self.mire.sink - dt * 1.2).max(0.);
            return;
        };
        // It sucks at the wheels: every metre through it costs speed.
        let through = self.velocity() * (-SUCK * depth * dt).exp();
        self.set_velocity(through);
        let speed = through.length();
        if speed < FLOAT {
            let weight = 1. + 0.3 * self.loads(feed) + 0.12 * self.pile_up(feed) as f32;
            let crawl = if self.range() == range::Range::Low { 0.55 } else { 1. };
            self.mire.sink += depth * weight * crawl * (1. - speed / FLOAT) * dt / DOWN;
        } else {
            self.mire.sink -= 0.35 * dt;
        }
        self.mire.sink = self.mire.sink.clamp(0., 1.);
        if self.mire.sink >= 1. {
            self.mire.stuck = Some((spot, self.pos));
            self.mire.rock = 0.;
            self.mire.way = 0.;
            self.mire.held = 0.;
            self.mire.hands = false;
            self.set_velocity(Vec3::ZERO);
            self.bumps.jolt_v.x += 1.4;
            let h = self.heading();
            let _ = feed.input.try_send(Cmd::RoverMire(spot, [self.pos.x as f64, self.pos.z as f64, self.pos.y as f64], (h.z as f64).atan2(h.x as f64)));
        }
    }

    fn mire_out(&mut self, feed: &Feed, lurch: f32, tell: bool) {
        self.mire.stuck = None;
        self.mire.sink = 0.5;
        self.mire.rock = 0.;
        self.mire.clear = 2.5;
        self.mire.hands = false;
        self.set_velocity(self.heading() * lurch);
        self.bumps.jolt_v.x -= 1.6 * lurch.signum();
        if tell {
            let _ = feed.input.try_send(Cmd::RoverUnmire(feed.view.visual_time()));
        }
    }

    /// What the soft ground leaves of the bot's top speed.
    pub(super) fn mire_drag(&self, feed: &Feed) -> f32 {
        if self.find_floats(feed) {
            return 1.;
        }
        let depth = crate::mire::under(feed, self.pos).map_or(0., |(_, depth)| depth);
        (1. - 0.6 * depth) * (1. - 0.75 * self.mire.sink)
    }

    /// In to the axles: the wheels turn and the bot does not go. Rocking
    /// it builds a swing. True while it is held.
    pub(super) fn mire_holds(&mut self, feed: &Feed, throttle: f32, dt: f32) -> bool {
        if self.mire.stuck.is_none() {
            return false;
        }
        let m = &mut self.mire;
        let way = if throttle.abs() > 0.3 { throttle.signum() } else { 0. };
        if way != 0. && way == m.way {
            m.held += dt;
            // Held too long it only digs, and the swing dies.
            if m.held > BEAT.end {
                m.rock = (m.rock - 0.3 * dt).max(0.);
            }
        } else if way != 0. {
            // The other way. A push in time with the last one adds to it.
            if m.way != 0. && BEAT.contains(&m.held) {
                m.rock += if self.gearbox.range == range::Range::Low { 0.3 } else { 0.22 };
            }
            m.way = way;
            m.held = 0.;
            self.bumps.jolt_v.x += way * (0.9 + 1.4 * m.rock);
        } else {
            m.rock = (m.rock - 0.15 * dt).max(0.);
        }
        let (rock, way) = (self.mire.rock, self.mire.way);
        if rock >= 1. {
            self.mire_out(feed, 2.1 * way, true);
            return true;
        }
        // The wheels turn in the hole and throw it about; the body
        // swings a hand's breadth on the swing so far.
        let tread = throttle * 11. * traction::RADIUS;
        self.wheel -= tread * dt / traction::RADIUS;
        self.set_velocity(Vec3::ZERO);
        self.slipping = false;
        self.blocked = false;
        self.scour(feed, tread, dt);
        self.contact(feed, dt);
        true
    }

    #[cfg(test)]
    pub(super) fn mire_says(&self) -> String {
        format!("sink {:.2}, stuck {}, speed {:.2}, wanted {:.2}", self.mire.sink, self.mire.stuck.is_some(), self.velocity().length(), self.motor_target)
    }

    /// How far the body has sat down into the ground, metres.
    pub(super) fn mire_drop(&self) -> f32 {
        DROP * self.mire.sink * self.mire.sink
    }

    pub(super) fn mire_instruction(&self, feed: &Feed) -> Option<String> {
        self.mire.stuck?;
        Some(match crate::lifts::aid(feed) {
            Some((true, _)) => "They have their hands on you".to_string(),
            Some((false, _)) => "A truck has stopped for you".to_string(),
            None if feed.view.rover_mired.is_some_and(|m| m.help.is_some()) => "Down to the axles · a truck is coming this way".to_string(),
            None if self.mire.rock > 0. => "Rocking · W and S in turn, each as long as the last".to_string(),
            None => "Down to the axles · rock it out with W and S in turn, or haul on the claw".to_string(),
        })
    }
}

#[test]
#[ignore = "full island"]
fn the_bot_sits_down_in_the_hole_and_rocks_itself_out() {
    // Run the island until one of the holes is wet.
    let mut sim = sim_core::Sim::new(42, sim_core::EVERYONE);
    let mut minute = 0;
    let spot = loop {
        minute += 1;
        assert!(minute < 30 * 1440, "it never rained");
        sim.advance(minute);
        if let Some(k) = sim.mires().iter().position(|m| m.wet == Wet::Mud) {
            break k;
        }
    };
    let mut feed = Feed::from_sim(42, sim, minute);
    let bed = crate::roadbed::RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
    let _ = feed.roads.set(std::sync::Arc::new(bed));
    let m = feed.view.mires[spot].clone();
    let centre = crate::scene::world(m.at);
    let along = Vec3::new(m.heading.cos() as f32, 0., m.heading.sin() as f32);
    let place = |r: &mut Rover, back: f32| {
        r.pos = ground(&feed, centre - along * back);
        r.yaw = Transform::default().looking_to(along, Vec3::Y).rotation.to_euler(EulerRot::YXZ).0;
    };
    let mut w = ButtonInput::default();
    w.press(KeyCode::KeyW);
    let mut s = ButtonInput::default();
    s.press(KeyCode::KeyS);
    // With a run at it, empty, it goes through.
    let mut r = Rover::default();
    r.start(&feed);
    place(&mut r, 30.);
    let (mut slowest, mut deepest) = (f32::MAX, 0_f32);
    for _ in 0..1500 {
        r.frame(&feed, &w, 1. / 60.);
        if crate::mire::under(&feed, r.pos).is_some() {
            slowest = slowest.min(r.velocity().length());
            deepest = deepest.max(r.mire.sink);
        }
        if (r.pos - centre).dot(along) > 12. {
            break;
        }
    }
    println!("at a run: slowest {slowest:.2} m/s in it, sank {deepest:.2}, ended {:.1} m past", (r.pos - centre).dot(along));
    assert!(r.mire.stuck.is_none() && (r.pos - centre).dot(along) > 12., "a run at it should carry through");
    assert!(slowest < 4.5, "the soft should drag at it: {slowest}");
    // From a standing start at its edge with the throttle held open.
    for low in [false, true] {
        let mut r = Rover::default();
        r.start(&feed);
        place(&mut r, 5.5);
        if low {
            r.gearbox.range = range::Range::Low;
        }
        let mut t = 0.;
        while r.mire.stuck.is_none() && (r.pos - centre).dot(along) < 6. && t < 60. {
            r.frame(&feed, &w, 1. / 60.);
            t += 1. / 60.;
        }
        println!("held open from the edge, low {low}: {t:.1} s, sank {:.2}, stuck {}", r.mire.sink, r.mire.stuck.is_some());
    }
    // Crept into from the edge, it sits down.
    let mut r = Rover::default();
    r.start(&feed);
    place(&mut r, 5.5);
    let mut t = 0.;
    while r.mire.stuck.is_none() {
        // A careful driver, feathering it.
        let keys = if r.velocity().length() < 0.9 { &w } else { &ButtonInput::default() };
        r.frame(&feed, keys, 1. / 60.);
        t += 1. / 60.;
        assert!(t < 40., "never sat down: sink {:.2} at {:.1} m", r.mire.sink, (r.pos - centre).dot(along));
    }
    println!("crept in: down after {t:.1} s, {:.1} m from the middle, body {:.0} mm low", (r.pos - centre).dot(along), r.mire_drop() * 1000.);
    assert!(r.mire_instruction(&feed).is_some());
    // Holding it down gets nowhere.
    let at = r.pos;
    for _ in 0..300 {
        r.frame(&feed, &w, 1. / 60.);
    }
    assert!(r.mire.stuck.is_some() && r.pos.distance(at) < 0.01, "full throttle should only dig");
    // Rocked in time, it comes out.
    let mut pushes = 0;
    'out: for n in 0..20 {
        for _ in 0..36 {
            r.frame(&feed, if n % 2 == 0 { &s } else { &w }, 1. / 60.);
            if r.mire.stuck.is_none() {
                break 'out;
            }
        }
        pushes += 1;
    }
    println!("rocked out after {pushes} pushes, going {:.1} m/s", r.velocity().length());
    assert!(r.mire.stuck.is_none(), "rocking should get it out: swing {:.2}", r.mire.rock);
    let mired = |f: &Feed| f.view.rover_mired.is_some();
    for _ in 0..400 {
        feed.refresh();
        if !mired(&feed) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!mired(&feed), "the island knows it is out");
}
