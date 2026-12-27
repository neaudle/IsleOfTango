//! Someone comes out for the bag. As the loaded bot nears a shop, whoever
//! asked for the salt (if they are close by) or whoever is at work inside
//! walks out of the door, stands beside the pad with their hands out, and
//! takes the bag: from the pad once it lands there, or straight out of the
//! claw if it is held out to them. Then they carry it in.
//!
//! The island's own account of where they are is never changed: like
//! someone stopping for the bot (`wait.rs`), this is only where they are
//! drawn, met and bumped into. The shelf, the tip and the thanks are the
//! island's, counted the moment the bag is delivered.
use super::*;
use sim_core::Act;
use std::collections::HashMap;

/// The loaded bot this near the pad brings them out.
const CALL: f32 = 32.;
/// Whoever asked comes over from this far off; further, they are not about.
const NEARBY: f32 = 60.;
/// Someone only passing takes it in for the shop from this close.
const PASSING: f32 = 28.;
/// The bot gone this far from the pad, they stop waiting.
const GIVE_UP: f32 = 48.;
/// How long anyone stands at a pad for a bot that does not come.
const PATIENCE: f32 = 150.;
const STROLL: f32 = 1.5;
const BRISK: f32 = 2.8;
/// With a bag of salt in their arms.
const LADEN: f32 = 1.2;
/// Bending to the bag before it is theirs.
const STOOP: f32 = 1.3;
/// Hands come out for it once the bot is this close.
const AT_HAND: f32 = 4.5;

/// Where someone taking a delivery is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    pub at: Vec3,
    pub heading: f64,
    pub walking: bool,
}

pub type Takers = std::sync::Mutex<HashMap<usize, Drawn>>;

/// Whether someone is out for a delivery, for whoever draws or meets them.
pub fn taking(feed: &Feed, who: usize) -> Option<Drawn> {
    feed.takers.lock().ok()?.get(&who).copied()
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
enum Phase {
    /// Out of the door and over to the pad.
    Out,
    /// Beside the pad, turned to the bot.
    Wait,
    /// The bag is down: over to it and stoop.
    Reach,
    /// In with it.
    In,
    /// Back to where the island has them.
    Back,
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Taker {
    who: usize,
    stop: usize,
    at: Vec3,
    heading: f64,
    walking: bool,
    path: Vec<Vec3>,
    phase: Phase,
    /// Seconds in this phase.
    t: f32,
    /// Deliveries counted when they set out.
    seen: u64,
    /// Where the bag lies, once it is down.
    lies: Option<Vec3>,
    /// In their arms.
    bag: bool,
}

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Handoff {
    taker: Option<Taker>,
    /// Seconds before anyone is looked for again.
    rest: f32,
    /// The claw let go of the bag into their hands this frame.
    handed: bool,
    /// How far a staged handover has got (`stage_handoff`).
    staged: u8,
}

fn door(feed: &Feed, station: usize) -> Vec3 {
    let room = &feed.data.rooms[station];
    if room.outdoor {
        return ground(feed, scene::center(room));
    }
    let out = scene::facing(&feed.data, station);
    ground(feed, scene::center(room) + out * Vec3::new(room.door_x as f32, 0., room.depth as f32 * 0.5 + 0.5))
}

fn toward(from: Vec3, to: Vec3) -> Option<f64> {
    let gap = to - from;
    (gap.xz().length_squared() > 1e-4).then(|| f64::from(gap.z.atan2(gap.x)))
}

impl Taker {
    /// One step along the path; true once there is nowhere left to go.
    fn walk(&mut self, feed: &Feed, speed: f32, dt: f32) -> bool {
        let Some(&next) = self.path.first() else {
            self.walking = false;
            return true;
        };
        let gap = (next - self.at).with_y(0.);
        let length = gap.length();
        let step = speed * dt;
        if length <= step {
            self.at = ground(feed, next);
            self.path.remove(0);
        } else {
            self.at = ground(feed, self.at + gap / length * step);
            self.heading = f64::from(gap.z.atan2(gap.x));
        }
        self.walking = !self.path.is_empty();
        self.path.is_empty()
    }

    fn turn(&mut self, phase: Phase) {
        self.phase = phase;
        self.t = 0.;
    }
}

impl Rover {
    /// Who would come out for a bag at this stop: whoever asked, if they
    /// are about, or else whoever is at work inside.
    fn taker_for(&self, feed: &Feed, stop: usize) -> Option<usize> {
        let s = feed.view.salt_stops[stop];
        let pad = dock(feed, s.station);
        let free = |who: usize| {
            let pose = &feed.view.poses[who];
            let p = &feed.data.people[who];
            p.is_active()
                && p.machine.is_none()
                && pose.voyage.is_none()
                && pose.partner.is_none()
                && !matches!(pose.act, Act::Talk | Act::Eat | Act::Sleep)
        };
        let near = |who: usize| crate::location(feed, who).distance(pad);
        let people = 0..feed.view.poses.len();
        self.calls
            .asked_by(stop)
            .filter(|&who| free(who) && near(who) < NEARBY)
            .or_else(|| self.keeper(feed, s.station).filter(|&who| free(who)))
            // Someone who works there, about the place but not at the counter.
            .or_else(|| {
                people
                    .clone()
                    .filter(|&who| feed.data.people[who].job == s.station && free(who) && near(who) < NEARBY)
                    .min_by(|&a, &b| near(a).total_cmp(&near(b)))
            })
            // Or whoever is passing: they will put it inside for the shop.
            .or_else(|| {
                people
                    .filter(|&who| {
                        feed.data.people[who].age >= 16
                            && free(who)
                            && self.street_distance(feed, who).is_some()
                            && near(who) < PASSING
                    })
                    .min_by(|&a, &b| near(a).total_cmp(&near(b)))
            })
    }

    fn summon(&mut self, feed: &Feed) -> Option<Taker> {
        let f = &feed.view;
        if !f.rover_loaded || f.rover_meal.is_some() || self.spill.is_some() {
            return None;
        }
        let s = *f.salt_stops.get(self.stop)?;
        let pad = dock(feed, s.station);
        if !s.space || self.pos.distance(pad) > CALL {
            return None;
        }
        let door = door(feed, s.station);
        let rigged = self.handoff.staged > 0;
        let who = self.taker_for(feed, self.stop).or_else(|| {
            // A still wants somebody in the picture whatever the hour.
            (0..f.poses.len()).filter(|_| rigged).find(|&who| {
                let p = &feed.data.people[who];
                p.is_active() && p.machine.is_none() && p.age >= 16
                    && f.poses[who].voyage.is_none()
                    && !matches!(f.poses[who].act, Act::Sleep | Act::Eat)
            })
        })?;
        let mut from = crate::location(feed, who);
        if from.distance(pad) > NEARBY {
            if !rigged {
                return None;
            }
            from = door - (pad - door);
        }
        // Beside the pad, a little towards the door, on the side the bot
        // is not coming from.
        let home = (door - pad).with_y(0.).normalize_or_zero();
        let across = Vec3::new(-home.z, 0., home.x);
        let side = if (self.pos - pad).dot(across) > 0. { -1. } else { 1. };
        let spot = [side, -side]
            .into_iter()
            .map(|side| pad + across * side * 1.35 + home * 0.5)
            .find(|&p| self.clear(p))
            .unwrap_or(pad + home * 1.5);
        let indoors = (rigged || f.poses[who].room == s.station) && !feed.data.rooms[s.station].outdoor;
        let mut path = vec![];
        if indoors {
            path.push(door);
        }
        path.push(ground(feed, spot));
        let asked = self.calls.asked_by(self.stop) == Some(who);
        let theirs = asked || feed.data.people[who].job == s.station;
        let piled = self.pile_height(feed) > 0.5;
        let line = match (asked, s.bags, piled) {
            (true, ..) => "There you are! Bring it here, I’ll take it in myself.",
            _ if !theirs && who % 2 == 0 => "Nobody’s in. Give it here, I’ll put it on their shelf.",
            _ if !theirs => "They’ve all gone off. Here, I’ll take it in for them.",
            (_, _, true) => "Would you look at the height of that. Easy now. Easy…",
            (_, 0, _) => "Salt! We’ve been scraping the bin. Over here, little one.",
            _ if who % 2 == 0 => "Is that for us? Set it down here, I’ll carry it in.",
            _ => "Over here, little one. I’ve hands free.",
        };
        self.calls.aside(who, line);
        Some(Taker {
            who,
            stop: self.stop,
            at: from,
            heading: toward(from, path[0]).unwrap_or(0.),
            walking: true,
            path,
            phase: Phase::Out,
            t: 0.,
            seen: f.rover_deliveries,
            lies: None,
            bag: false,
        })
    }

    /// False once they are back on their own errand.
    fn taker_step(&mut self, feed: &Feed, t: &mut Taker, handed: bool, dt: f32) -> bool {
        let f = &feed.view;
        let pose = &f.poses[t.who];
        let sim = crate::sample_pose(feed, t.who);
        // Nobody is drawn away from a meal or their bed, or from far off.
        if matches!(pose.act, Act::Eat | Act::Sleep) || pose.voyage.is_some() {
            return false;
        }
        let station = f.salt_stops[t.stop].station;
        let pad = dock(feed, station);
        t.t += dt;
        let delivered = f.rover_deliveries > t.seen;
        match t.phase {
            Phase::Out | Phase::Wait => {
                if t.phase == Phase::Out {
                    let speed = if t.at.distance(pad) > 12. { BRISK } else { STROLL };
                    if t.walk(feed, speed, dt) {
                        t.turn(Phase::Wait);
                    }
                } else {
                    t.walking = false;
                    if let Some(heading) = toward(t.at, self.pos) {
                        t.heading = heading;
                    }
                }
                let lost = !f.rover_loaded && !delivered && self.spill.is_none();
                if handed {
                    t.bag = true;
                } else if lost
                    || (self.stop != t.stop && !delivered)
                    || self.pos.distance(pad) > GIVE_UP
                    || (t.phase == Phase::Wait && t.t > PATIENCE)
                {
                    t.path.clear();
                    t.turn(Phase::Back);
                }
                // Every bag is off the bot: time to take one in.
                if delivered && !f.rover_loaded && self.spill.is_none() {
                    if t.bag {
                        t.path = vec![door(feed, station)];
                        t.turn(Phase::In);
                    } else {
                        let lies = self.hand.sent.map_or(pad + Vec3::Y * 0.28, |(at, _)| at);
                        let off = (t.at - lies).with_y(0.).normalize_or_zero();
                        t.lies = Some(lies);
                        t.path = vec![ground(feed, lies + off * 0.5)];
                        t.turn(Phase::Reach);
                    }
                }
            }
            Phase::Reach => {
                if !t.walk(feed, STROLL, dt) {
                    t.t = 0.;
                } else if let Some(lies) = t.lies {
                    t.heading = toward(t.at, lies).unwrap_or(t.heading);
                    if t.t > STOOP {
                        if feed.data.people[t.who].job != station && self.calls.asked_by(t.stop) != Some(t.who) {
                            let shop = &feed.data.rooms[station].name;
                            self.calls.aside(t.who, &format!("There. On the {shop} shelf it goes. I’ll say who brought it."));
                        }
                        t.bag = true;
                        t.lies = None;
                        t.path = vec![door(feed, station)];
                        t.turn(Phase::In);
                    }
                }
            }
            Phase::In => {
                if t.walk(feed, LADEN, dt) {
                    t.bag = false;
                    t.turn(Phase::Back);
                }
            }
            Phase::Back => {
                let gap = (sim.0 - t.at).with_y(0.);
                let length = gap.length();
                if length < 0.6 || length > NEARBY + 20. {
                    return false;
                }
                t.path = vec![sim.0];
                t.walk(feed, BRISK, dt);
            }
        }
        true
    }

    pub(super) fn handoff_step(&mut self, feed: &Feed, dt: f32) {
        // Taken out while the island's own places are read.
        let Ok(mut shown) = feed.takers.lock().map(|mut m| std::mem::take(&mut *m)) else { return };
        shown.clear();
        let handed = std::mem::take(&mut self.handoff.handed);
        let mut taker = self.handoff.taker.take();
        if taker.is_none() {
            self.handoff.rest -= dt;
            if self.handoff.rest <= 0. {
                self.handoff.rest = 0.5;
                taker = self.summon(feed);
            }
        }
        if let Some(mut t) = taker {
            if self.taker_step(feed, &mut t, handed, dt) {
                shown.insert(t.who, Drawn { at: t.at, heading: t.heading, walking: t.walking });
                self.handoff.taker = Some(t);
            } else {
                self.handoff.rest = 6.;
            }
        }
        if let Ok(mut shared) = feed.takers.lock() {
            *shared = shown;
        }
    }

    /// Parked or carried off: everyone is back where the island has them.
    pub(super) fn handoff_end(&mut self, feed: &Feed) {
        self.handoff.taker = None;
        if let Ok(mut shown) = feed.takers.lock() {
            shown.clear();
        }
    }

    /// A development rig for stills (`rehearse.rs`, `drive=`): the bot is
    /// driven from its bay with these keys held (W A S D, B to brake, L
    /// for the range lever in low) for
    /// one frame. Gives where it is, which way it faces and the view from
    /// behind it.
    pub fn stage_drive(&mut self, feed: &Feed, keys: &str, dt: f32) -> Option<(Vec3, Vec3, Transform)> {
        if feed.view.salt_stops.is_empty() {
            return None;
        }
        self.init(feed);
        let mut input = ButtonInput::default();
        for key in keys.chars() {
            input.press(match key.to_ascii_uppercase() {
                'W' => KeyCode::KeyW,
                'A' => KeyCode::KeyA,
                'S' => KeyCode::KeyS,
                'D' => KeyCode::KeyD,
                'B' => KeyCode::Space,
                _ => continue,
            });
        }
        self.rig = true;
        // L in a step is the lever held in low for that step.
        let low = keys.chars().any(|k| k.eq_ignore_ascii_case(&'L'));
        if low != (self.range() == range::Range::Low) && !self.out_of_mesh() {
            self.throw_lever(feed);
        }
        let seat = self.frame(feed, &input, dt);
        Some((self.pos, self.heading(), seat))
    }

    /// How the rig's bot is riding, for the rehearsal's one printed line.
    pub fn stage_report(&self) -> String {
        format!(
            "{:.1} m/s, body nose {:+.3} roll {:+.3} heave {:+.3}, eye {:.1} m back",
            self.speed,
            self.springs.at.x,
            self.springs.at.y,
            self.springs.at.z,
            self.chase_back()
        )
    }

    /// A development rig for stills (`rehearse.rs`, `handoff=1`): the bot
    /// stands loaded in front of a shop with someone in, and on `deliver`
    /// its bag goes down on the pad. Gives where the bot and the pad are
    /// once the bag is aboard.
    pub fn stage_handoff(&mut self, feed: &Feed, deliver: bool, dt: f32) -> Option<(Vec3, Vec3)> {
        let f = &feed.view;
        if f.salt_stops.is_empty() {
            return None;
        }
        if self.handoff.staged == 0 {
            self.init(feed);
            if let Some(stop) = (0..f.salt_stops.len()).find(|&i| {
                let s = f.salt_stops[i];
                s.space && s.available > 0 && self.taker_for(feed, i).is_some()
            }) {
                self.stop = stop;
            }
            let _ = feed.input.try_send(Cmd::Rover { station: f.salt_stops[self.stop].station, unload: false, request: None });
            self.handoff.staged = 1;
        }
        let station = f.salt_stops[self.stop].station;
        let pad = dock(feed, station);
        let out = (pad - door(feed, station)).with_y(0.).normalize_or(Vec3::X);
        self.pos = ground(feed, pad + out * 2.4 + Vec3::new(-out.z, 0., out.x) * 0.5);
        self.yaw = out.x.atan2(out.z);
        self.settle(feed);
        if self.handoff.staged == 1 && !f.rover_loaded {
            return None;
        }
        if deliver && self.handoff.staged == 1 {
            let _ = feed.input.try_send(Cmd::Rover { station, unload: true, request: None });
            self.handoff.staged = 2;
        }
        self.handoff_step(feed, dt);
        Some((self.pos, pad))
    }

    /// Whoever has the delivered bag, or is going over to it.
    pub(super) fn taken_in_by(&self) -> Option<usize> {
        self.handoff
            .taker
            .as_ref()
            .filter(|t| t.bag || matches!(t.phase, Phase::Reach | Phase::In))
            .map(|t| t.who)
    }

    /// Whoever is standing at the pad for the bag, and where their hands are.
    pub(super) fn hands_out(&self, feed: &Feed) -> Option<(usize, Vec3)> {
        let t = self.handoff.taker.as_ref().filter(|t| t.phase == Phase::Wait && !t.bag)?;
        let s = feed.view.salt_stops[t.stop];
        (t.stop == self.stop && feed.view.rover_loaded && s.space).then_some((t.who, t.at))
    }

    /// The claw opened with the bag held out to them: it is theirs.
    pub(super) fn handed_over(&mut self) {
        self.handoff.handed = true;
    }

    /// Who is out for the bag at this stop, for the card.
    pub(super) fn taker_out(&self, stop: usize) -> Option<usize> {
        self.handoff
            .taker
            .as_ref()
            .filter(|t| t.stop == stop && matches!(t.phase, Phase::Out | Phase::Wait))
            .map(|t| t.who)
    }

    /// How someone's arms are held for the bag: the angle at the shoulder
    /// and how far into it they are.
    pub fn holding(&self, who: usize) -> Option<(f32, f32)> {
        let t = self.handoff.taker.as_ref().filter(|t| t.who == who)?;
        match t.phase {
            _ if t.bag => Some((-0.95, 1.)),
            // Down to it, hands under it, and up.
            Phase::Reach if !t.walking => Some((-0.55, (t.t / STOOP * 3.).min(1.))),
            Phase::Wait if self.pos.distance(t.at) < AT_HAND => Some((-0.8, 0.85)),
            _ => None,
        }
    }

    /// How far someone is bent over the bag on the ground, in radians.
    pub fn stooping(&self, who: usize) -> Option<f32> {
        let t = self
            .handoff
            .taker
            .as_ref()
            .filter(|t| t.who == who && t.phase == Phase::Reach && !t.walking)?;
        Some(0.03 + 0.62 * (t.t / STOOP * std::f32::consts::PI).sin().max(0.))
    }

    /// The bag once it has left the bot: on the ground where it landed, or
    /// in the arms of whoever came out for it.
    pub(super) fn handed_bag(&self) -> Option<(Vec3, Quat)> {
        let t = self.handoff.taker.as_ref()?;
        // Held across the body, a forearm's length in front of the chest.
        let turn = Quat::from_rotation_y(-t.heading as f32);
        let held = |bob: f32| t.at + turn * Vec3::new(0.4, 0.98 + bob, 0.);
        if t.bag {
            let bob = if t.walking { (t.t * 7.).sin().abs() * 0.03 } else { 0. };
            return Some((held(bob), turn));
        }
        // Lifted off the ground as they straighten.
        let lies = t.lies?;
        let up = if t.walking { 0. } else { ((t.t / STOOP - 0.55) / 0.45).clamp(0., 1.) };
        let up = up * up * (3. - 2. * up);
        Some((lies.lerp(held(0.), up), turn))
    }
}

#[cfg(test)]
fn until(feed: &mut Feed, what: impl Fn(&Feed) -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !what(feed) {
        assert!(std::time::Instant::now() < end, "the island never caught up");
        std::thread::sleep(std::time::Duration::from_millis(5));
        feed.refresh();
    }
}

#[test]
fn whoever_is_in_comes_out_for_the_bag_and_carries_it_in() {
    // A morning with someone at work in a shop that has room for a bag.
    let mut found = None;
    'days: for minute in (540..1020).step_by(30) {
        let feed = Feed::at(42, minute);
        let mut rover = Rover::default();
        rover.init(&feed);
        for (stop, s) in feed.view.salt_stops.iter().enumerate() {
            if s.space && s.available > 0 && rover.keeper(&feed, s.station).is_some() {
                rover.stop = stop;
                if rover.taker_for(&feed, stop).is_some() {
                    found = Some((feed, rover));
                    break 'days;
                }
            }
        }
    }
    let (mut feed, mut rover) = found.expect("a shop with someone in and room on the shelf");
    let stop = rover.stop;
    let s = feed.view.salt_stops[stop];
    let pad = dock(&feed, s.station);
    rover.active = true;

    // An empty bot brings nobody out.
    rover.pos = pad + Vec3::X * 6.;
    rover.handoff_step(&feed, 0.6);
    assert!(rover.handoff.taker.is_none());

    let _ = feed.input.try_send(Cmd::Rover { station: s.station, unload: false, request: None });
    until(&mut feed, |f| f.view.rover_loaded);
    // Nor does a loaded one that is still streets away.
    rover.pos = pad + Vec3::X * (CALL + 20.);
    rover.handoff_step(&feed, 0.6);
    assert!(rover.handoff.taker.is_none());

    rover.pos = ground(&feed, pad + (pad - door(&feed, s.station)).with_y(0.).normalize() * 3.);
    rover.handoff_step(&feed, 0.6);
    let who = rover.handoff.taker.as_ref().expect("someone sets out").who;
    assert_eq!(rover.taker_out(stop), Some(who));
    let island = {
        let shown = std::mem::take(&mut *feed.takers.lock().unwrap());
        let island = crate::location(&feed, who);
        *feed.takers.lock().unwrap() = shown;
        island
    };
    for _ in 0..600 {
        rover.handoff_step(&feed, 0.1);
        if rover.handoff.taker.as_ref().unwrap().phase == Phase::Wait {
            break;
        }
    }
    rover.handoff_step(&feed, 0.1);
    // They stand beside the pad, clear of it, turned to the bot, hands out.
    let (at, heading, walking) = crate::sample_pose(&feed, who);
    let gap = (at - pad).xz().length();
    assert!((0.9..2.2).contains(&gap), "{gap}");
    assert!(!walking);
    let face = Vec3::new(heading.unwrap().cos() as f32, 0., heading.unwrap().sin() as f32);
    assert!(face.dot((rover.pos - at).with_y(0.).normalize()) > 0.9);
    assert!(rover.holding(who).is_some());
    assert_eq!(rover.hands_out(&feed).map(|h| h.0), Some(who));
    assert!(rover.handed_bag().is_none());

    // The bag goes down on the pad: the shelf has it, and they come for it.
    let before = feed.view.rover_deliveries;
    let _ = feed.input.try_send(Cmd::Rover { station: s.station, unload: true, request: None });
    until(&mut feed, |f| f.view.rover_deliveries > before);
    assert!(!feed.view.rover_loaded);
    let mut carried = false;
    let mut steps = 0;
    while rover.handoff.taker.is_some() {
        rover.handoff_step(&feed, 0.1);
        steps += 1;
        assert!(steps < 2000, "they never went back in");
        if let Some(t) = &rover.handoff.taker
            && t.bag
        {
            carried = true;
            let (bag, _) = rover.handed_bag().unwrap();
            assert!((bag - t.at).xz().length() < 0.5 && bag.y > t.at.y + 0.8);
        }
    }
    assert!(carried, "nobody picked the bag up");
    assert!(feed.takers.lock().unwrap().is_empty());
    assert_eq!(crate::location(&feed, who), island);
}
