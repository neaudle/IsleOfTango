//! Short exchanges on the street. A yes sets the bearing, never reserves
//! stock. Only the simulation's receipt for this stop earns a thank-you.
use super::*;
use sim_core::{Act, SaltStop};

#[derive(Clone, Copy)]
struct Call {
    who: usize,
    stop: usize,
    bags: usize,
    minute: u64,
}

#[derive(Default)]
pub(super) struct Calls {
    offer: Option<Call>,
    job: Option<Call>,
    handed_over: Option<u64>,
    next: Vec<u64>,
    line: Option<(usize, String)>,
    seconds: f32,
    scan_in: f32,
    pub fish: bool,
    pub sprig: bool,
    last: Option<usize>,
}

fn wanted(s: SaltStop, loaded: bool) -> bool {
    // Keep two bags at the source for the crew on optional top-ups.
    s.space && (loaded || s.available > 0)
        && (s.bags < s.low || (s.bags < s.low * 3 && (loaded || s.available > 2)))
}

impl Rover {
    fn caller(&self, feed: &Feed) -> Option<Call> {
        let f = &feed.view;
        let mut best = None;
        for (stop, &s) in f.salt_stops.iter().enumerate() {
            if !wanted(s, f.rover_loaded) || self.calls.next[stop] > f.minute {
                continue;
            }
            for (who, pose) in f.poses.iter().enumerate() {
                let p = &feed.data.people[who];
                if !(p.job == s.station || p.job == s.depot || pose.dest == s.station)
                    || !p.is_active() || p.machine.is_some() || p.age < 16
                    || !matches!(pose.act, Act::Work | Act::Travel | Act::Wait | Act::Rest)
                    || pose.voyage.is_some()
                    || !(feed.data.rooms[pose.room].outdoor || pose.act == Act::Travel)
                {
                    continue;
                }
                let delta = crate::location(feed, who) - self.pos;
                if delta.length_squared() > 64. || delta.y.abs() > 3. {
                    continue;
                }
                let rank = (s.bags >= s.low, s.bags, p.job != s.station,
                    (delta.length_squared() * 100.) as u32);
                if best.as_ref().is_none_or(|(key, _)| rank < *key) {
                    best = Some((rank, Call { who, stop, bags: s.bags, minute: f.minute }));
                }
            }
        }
        best.map(|(_, call)| call)
    }

    pub(super) fn street(&mut self, feed: &Feed, keys: &ButtonInput<KeyCode>, dt: f32) {
        let f = &feed.view;
        let c = &mut self.calls;
        c.next.resize(f.salt_stops.len(), 0);
        c.seconds -= dt;
        c.scan_in -= dt;
        if c.seconds <= 0. {
            c.line = None;
            c.offer = None;
        }
        if let Some(job) = c.job {
            let s = f.salt_stops[job.stop];
            let shed = feed.data.rooms[s.station].key == "bay-kelp-shed";
            if c.handed_over.is_some_and(|n| f.rover_deliveries > n) {
                let pin = if shed { &mut c.sprig } else { &mut c.fish };
                let thanks = match (shed, *pin) {
                    (_, true) => "You again! I knew I could count on you.",
                    (true, false) => "That’s the next batch covered. I made you a little kelp pin.",
                    (false, false) => "Got it! See the little fish on your back? That’s from me.",
                };
                *pin = true;
                c.last = Some(job.who);
                c.say(job.who, thanks);
            } else if !s.space || s.bags > job.bags || f.minute >= job.minute + 180 {
                c.say(job.who, if !s.space || s.bags > job.bags {
                    "Someone beat us to it. You can take that run off your list."
                } else {
                    "Leave it with the crew now. Thanks for trying."
                });
            } else if keys.just_pressed(KeyCode::KeyN) {
                c.say(job.who, "All right. I’ll leave it to the crew.");
            }
            return;
        }
        if self.pull.is_some() || self.arm.is_some() || self.lift.is_some() || self.spill.is_some() {
            return;
        }
        if let Some(call) = c.offer {
            let s = f.salt_stops[call.stop];
            if !wanted(s, f.rover_loaded) || s.bags != call.bags || f.minute >= call.minute + 180 {
                c.offer = None;
            } else if keys.just_pressed(KeyCode::KeyY) {
                self.stop = call.stop;
                c.job = c.offer.take();
            } else if keys.just_pressed(KeyCode::KeyN) {
                c.say(call.who, if f.rover_loaded {
                    "Oh, you’ve got a load already. On you go."
                } else {
                    "No worries. I’ll ask on the quay."
                });
            }
        } else if c.line.is_none() && self.speed.abs() < 5. && c.scan_in <= 0. {
            c.scan_in = 0.25;
            let Some(call) = self.caller(feed) else { return };
            let c = &mut self.calls;
            c.offer = Some(call);
            c.seconds = 12.;
            c.next[call.stop] = f.minute + 180;
        }
    }
}

impl Calls {
    fn say(&mut self, who: usize, text: &str) {
        self.job = None;
        self.offer = None;
        self.handed_over = None;
        self.seconds = 7.;
        self.line = Some((who, text.into()));
    }

    pub fn sent(&mut self, stop: usize, deliveries: u64) {
        self.handed_over = self.job.filter(|job| job.stop == stop).map(|_| deliveries);
    }

    pub fn reminder(&self, ui: &mut egui::Ui, feed: &Feed, stop: usize) {
        if let Some(job) = self.job {
            let person = &feed.data.people[job.who].name;
            let place = &feed.data.rooms[feed.view.salt_stops[job.stop].station].name;
            let select = if stop == job.stop { "" } else { "   Tab to return" };
            let left = (job.minute + 180).saturating_sub(feed.view.minute);
            ui.colored_label(
                crate::theme::LAMP,
                format!("{person} asked for salt at {place} · {left} min left{select}   N cancel"),
            );
        }
    }
}

impl Rover {
    pub fn caption(&self, feed: &Feed) -> Option<(usize, String)> {
        if self.pull.is_some() || self.arm.is_some() || self.lift.is_some() {
            return None;
        }
        let c = &self.calls;
        let Some(call) = c.offer else { return c.line.clone() };
        let s = feed.view.salt_stops[call.stop];
        let shed = feed.data.rooms[s.station].key == "bay-kelp-shed";
        let hello = if c.last == Some(call.who) { "There you are again! " } else { "" };
        let reason = match (shed, call.bags) {
            (true, 0) => "We can’t cure another bundle.",
            (false, 0) => "There’s none left to sell.",
            (_, 1) => "We’re down to the last bag.",
            (true, _) => "A spare would help with the next batch.",
            (false, _) => "Just a spare for the counter.",
        };
        let place = &feed.data.rooms[s.station].name;
        Some((call.who, format!("{hello}Could you run a bag of salt to the {place}? {reason}   Y yes   N pass")))
    }
}

#[test]
fn save_the_last_bags_for_shortages() {
    let mut stop = SaltStop {
        depot: 0,
        station: 1,
        available: 2,
        bags: 3,
        low: 2,
        space: true,
    };
    assert!(!wanted(stop, false));
    stop.bags = 0;
    assert!(wanted(stop, false));
    stop.available = 0;
    assert!(!wanted(stop, false));
    assert!(wanted(stop, true));
    stop.space = false;
    assert!(!wanted(stop, true));
}
