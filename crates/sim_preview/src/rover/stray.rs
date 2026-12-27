//! Something that fell off the back of a truck (`sim_core::lifts::shed`,
//! `crate::tailgate`). It lies in the road where it stopped rolling, and
//! it is somebody's: part of a load a room was waiting for. Stopped
//! beside it with the tray empty, the arm lifts it aboard. From then on
//! it is the bot's to do something about: take it to whoever lost it,
//! leave it at the door it was bound for, or put it down again.
//!
//! The island is told when it leaves the ground and when it is handed
//! over; the thanks are the island's.
use super::*;
use crate::bridge::StrayDo;
use sim_core::lifts::{Fallen, Taker, bundle};

/// How near its owner the bot must stop to hand it over, and how near
/// the door it was meant for.
const HAND: f32 = 5.5;
const DOOR: f32 = 9.;
/// What a bundle weighs on the arm.
const WEIGHT: f32 = 6.;

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
enum Doing {
    /// Off the road, onto the tray.
    Up(Vec3),
    /// Off the tray to here, for its owner, the door, or nobody.
    Down(Vec3, Option<bool>),
}

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Stray {
    /// The thing on the tray.
    aboard: Option<u32>,
    /// The arm at work on it.
    lift: Option<(u32, Doing, Hoist)>,
    /// Put down and not yet heard of from the island: where, and for how
    /// many more seconds that is believed.
    left: Option<(u32, Vec3, f32)>,
    /// Seconds the driver is still being told whose it is.
    told: f32,
}

fn first(feed: &Feed, who: usize) -> &str {
    feed.data.people[who].name.split_whitespace().next().unwrap_or("")
}

impl Rover {
    fn stray_of<'a>(&self, feed: &'a Feed, serial: u32) -> Option<&'a Fallen> {
        feed.view.fallen.iter().find(|f| f.serial == serial)
    }

    /// The arm is busy with it: the wheels stay where they are.
    pub(super) fn stray_working(&self) -> bool {
        self.stray.lift.is_some()
    }

    fn stray_quiet(&self, feed: &Feed) -> bool {
        self.hand.idle() && self.lift.is_none() && !self.pile_working() && !self.find_heaving() && self.stray.lift.is_none() && self.velocity().length() < 0.5 && feed.view.rover_meal.is_none()
    }

    /// The thing in the road the bot is stopped beside, with room for it.
    fn stray_near(&self, feed: &Feed) -> Option<(u32, Vec3)> {
        if self.stray.aboard.is_some() || feed.view.rover_loaded || self.find_busy(feed) || self.spill.is_some() || !self.stray_quiet(feed) {
            return None;
        }
        crate::tailgate::lying(feed)
            .into_iter()
            .map(|(serial, at)| (at.distance(self.pos), serial, at))
            .filter(|(d, ..)| *d <= REACH + 0.4)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, serial, at)| (serial, at))
    }

    /// Whom the thing aboard could go to from here: its owner standing
    /// by, or the door it was bound for.
    fn stray_taker(&self, feed: &Feed) -> Option<(bool, Vec3)> {
        let f = self.stray_of(feed, self.stray.aboard?)?;
        let owner = crate::location(feed, f.owner);
        let riding = crate::lifts::rider(feed, f.owner).is_some();
        if !riding && owner.distance(self.pos) <= HAND {
            return Some((true, owner));
        }
        let door = crate::scene::world(feed.data.anchor(f.dest));
        (door.with_y(self.pos.y).distance(self.pos) <= DOOR).then_some((false, door))
    }

    /// Where the arm would set it down: out to the side the taker is on.
    fn stray_spot(&self, feed: &Feed, toward: Option<Vec3>) -> Vec3 {
        let side = toward.map_or(1., |at| if self.to_local(at).x < 0. { -1. } else { 1. });
        ground(feed, self.to_world(Vec3::new(side * 1.15, 0., -0.9))) + Vec3::Y * 0.14
    }

    /// E, when there is a thing off a truck to do something about.
    pub(super) fn stray_key(&mut self, feed: &Feed) -> bool {
        if let Some((serial, at)) = self.stray_near(feed) {
            let at = at + Vec3::Y * 0.14;
            if !self.claw_can_reach(at) {
                return true;
            }
            self.stray.lift = Some((serial, Doing::Up(at), default()));
            self.set_velocity(Vec3::ZERO);
            return true;
        }
        let Some(serial) = self.stray.aboard else { return false };
        if !self.stray_quiet(feed) {
            return true;
        }
        let taker = self.stray_taker(feed);
        let to = self.stray_spot(feed, taker.map(|t| t.1));
        if !self.claw_can_reach(to) {
            return true;
        }
        self.stray.lift = Some((serial, Doing::Down(to, taker.map(|t| t.0)), default()));
        self.set_velocity(Vec3::ZERO);
        true
    }

    pub(super) fn stray_step(&mut self, feed: &Feed, dt: f32) {
        self.stray.told = (self.stray.told - dt).max(0.);
        if let Some((serial, at, left)) = self.stray.left {
            // Believed until the island says where it is, or that it is in.
            let heard = self.stray_of(feed, serial).is_none_or(|f| f.taken.is_none());
            self.stray.left = (left > dt && !heard).then_some((serial, at, left - dt));
        }
        // Brought in by somebody else, or a save from before it was lost.
        if let Some(serial) = self.stray.aboard
            && self.stray.lift.is_none()
            && self.stray_of(feed, serial).is_none_or(|f| f.taken != Some(Taker::Bot))
            && self.stray.told <= 0.
        {
            self.stray.aboard = None;
        }
        let Some((serial, doing, mut hoist)) = self.stray.lift.take() else { return };
        let (from, to) = match doing {
            Doing::Up(at) => (at, self.tray()),
            Doing::Down(at, _) => (self.tray(), at),
        };
        if !hoist.step(self, from, to, WEIGHT, dt) {
            self.stray.lift = Some((serial, doing, hoist));
            return;
        }
        match doing {
            Doing::Up(_) => {
                if feed.input.try_send(Cmd::RoverStray(serial, StrayDo::Lift)).is_ok() {
                    self.stray.aboard = Some(serial);
                    self.stray.told = 9.;
                }
            }
            Doing::Down(at, taker) => {
                let cmd = match taker {
                    Some(handed) => StrayDo::Bring(handed),
                    None => StrayDo::Set([at.x as f64, at.z as f64, at.y as f64]),
                };
                if feed.input.try_send(Cmd::RoverStray(serial, cmd)).is_ok() {
                    self.stray.aboard = None;
                    self.stray.left = Some((serial, at, 2.5));
                    self.stray.told = 0.;
                    if taker.is_some() {
                        self.turn_heads(at);
                    }
                }
            }
        }
    }

    /// Where the thing is while it is the bot's: in the jaws, on the
    /// tray, or just set down.
    pub(crate) fn stray_at(&self) -> Option<(u32, Vec3, Quat)> {
        let across = self.body * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        if let Some((serial, doing, hoist)) = self.stray.lift {
            let from = match doing {
                Doing::Up(at) => at,
                Doing::Down(..) => self.tray(),
            };
            return Some((serial, hoist.cargo(self, from) - Vec3::Y * 0.14, across));
        }
        if let Some(serial) = self.stray.aboard {
            return Some((serial, self.tray() - self.body * Vec3::Y * 0.12, across));
        }
        self.stray.left.map(|(serial, at, _)| (serial, at - Vec3::Y * 0.14, across))
    }

    /// Leaving the wheel: it stays on the tray, where the island has it.
    pub(super) fn stray_leave(&mut self) {
        if let Some((serial, Doing::Down(..), _)) = self.stray.lift.take() {
            self.stray.aboard = Some(serial);
        }
    }

    pub(super) fn stray_instruction(&self, feed: &Feed) -> Option<String> {
        let d = &feed.data;
        if let Some((serial, doing, _)) = self.stray.lift {
            let f = self.stray_of(feed, serial)?;
            let what = bundle(d, f.resource);
            return Some(match doing {
                Doing::Up(_) => format!("Lifting the {what}…"),
                Doing::Down(_, Some(true)) => format!("Setting it down for {}…", first(feed, f.owner)),
                Doing::Down(..) => "Setting it down…".into(),
            });
        }
        if let Some((serial, _)) = self.stray_near(feed) {
            let f = self.stray_of(feed, serial)?;
            return Some(format!("E pick up the {}   ·   it went off the back of {}’s truck", bundle(d, f.resource), first(feed, f.owner)));
        }
        let f = self.stray_of(feed, self.stray.aboard?)?;
        let (what, owner) = (bundle(d, f.resource), first(feed, f.owner));
        match self.stray_taker(feed) {
            Some((true, _)) if self.velocity().length() < 0.5 => Some(format!("E give {owner} the {what}")),
            Some((false, _)) if self.velocity().length() < 0.5 => Some(format!("E leave {owner}’s {what} at {}", d.rooms[f.dest].spoken())),
            _ if self.stray.told > 0. => Some(format!("{owner}’s {what} aboard   ·   it was bound for {}", d.rooms[f.dest].spoken())),
            _ => None,
        }
    }

    /// What E would do about it, for the key caps.
    pub(super) fn stray_cap(&self, feed: &Feed) -> Option<String> {
        if self.stray_near(feed).is_some() {
            return Some("Pick it up".into());
        }
        let f = self.stray_of(feed, self.stray.aboard?)?;
        if !self.stray_quiet(feed) {
            return None;
        }
        Some(match self.stray_taker(feed) {
            Some((true, _)) => format!("Give it to {}", first(feed, f.owner)),
            Some((false, _)) => "Leave it at the door".into(),
            None => "Put it down".into(),
        })
    }
}

/// A bundle nobody saw go lies on the Driftbank road on the first
/// morning. The bot stops beside it, lifts it, and brings it in.
#[test]
#[ignore = "full island"]
fn a_bundle_off_a_truck_is_lifted_and_brought_in() {
    let mut sim = sim_core::Sim::new(42, sim_core::EVERYONE);
    let mut minute = 0;
    while sim.fallen().iter().all(|f| f.taken.is_some() || f.since + 2 > minute) {
        minute += 1;
        assert!(minute < 30 * 1440, "nothing ever fell off a truck");
        sim.advance(minute);
    }
    let mut feed = Feed::from_sim(42, sim, minute);
    let bed = crate::roadbed::RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
    let _ = feed.roads.set(std::sync::Arc::new(bed));
    let (serial, at) = crate::tailgate::lying(&feed)[0];
    let fell = feed.view.fallen.iter().find(|f| f.serial == serial).unwrap().clone();
    let owner = first(&feed, fell.owner).to_owned();
    let tips = feed.view.rover_kit.tips;
    let mut r = Rover::default();
    r.start(&feed);
    r.pos = ground(&feed, at + Vec3::X * 1.6);
    r.speed = 0.;
    r.frame(&feed, &ButtonInput::default(), 0.016);
    let says = r.stray_instruction(&feed).expect("it is offered");
    println!("minute {minute}: {says}");
    assert!(says.contains("E pick up the bundle of driftwood") && says.contains(&owner), "{says}");
    assert_eq!(r.stray_cap(&feed).as_deref(), Some("Pick it up"));
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyE);
    r.frame(&feed, &keys, 0.016);
    r.complete_lift(&feed);
    let (_, rides, _) = r.stray_at().expect("it is on the tray");
    assert!(rides.distance(r.tray()) < 0.3, "{rides:?} against {:?}", r.tray());
    let wait = |feed: &mut Feed, done: &dyn std::ops::Fn(&Feed) -> bool| {
        for _ in 0..800 {
            feed.refresh();
            if done(feed) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the island never answered");
    };
    wait(&mut feed, &|f| f.view.fallen.iter().any(|x| x.serial == serial && x.taken == Some(Taker::Bot)));
    assert!(crate::tailgate::lying(&feed).is_empty(), "nothing left in the road");
    for _ in 0..700 {
        r.frame(&feed, &ButtonInput::default(), 0.016);
    }
    assert!(r.stray_instruction(&feed).is_none(), "nothing nags once it is aboard");
    // To the door it was bound for.
    let door = crate::scene::world(feed.data.anchor(fell.dest));
    r.pos = ground(&feed, door + Vec3::X * 3.);
    r.speed = 0.;
    r.frame(&feed, &ButtonInput::default(), 0.016);
    let says = r.stray_instruction(&feed).expect("somewhere to put it");
    println!("{says}");
    assert!(says.starts_with("E give") || says.starts_with("E leave"), "{says}");
    r.frame(&feed, &keys, 0.016);
    assert!(r.stray_working(), "{:?}", r.hand.note);
    r.complete_lift(&feed);
    wait(&mut feed, &|f| f.view.fallen.iter().all(|x| x.serial != serial));
    for _ in 0..200 {
        r.frame(&feed, &ButtonInput::default(), 0.016);
    }
    assert!(r.stray_at().is_none() && r.stray_instruction(&feed).is_none());
    println!("tips {tips} -> {}", feed.view.rover_kit.tips);
}
