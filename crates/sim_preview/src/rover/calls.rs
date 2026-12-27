//! Short exchanges on the street. A yes sets the bearing, never reserves
//! stock. Only the simulation's receipt for this stop earns a thank-you.
use super::*;
use sim_core::{Act, SaltStop};

#[derive(Clone, Copy)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Call {
    who: usize,
    stop: usize,
    bags: usize,
    minute: u64,
}

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Calls {
    offer: Option<Call>,
    job: Option<Call>,
    handed_over: Option<u64>,
    next: Vec<u64>,
    line: Option<(usize, String)>,
    seconds: f32,
    scan_in: f32,
    greet_after: u64,
}

fn wanted(s: SaltStop, loaded: bool) -> bool {
    // Keep two bags at the source for the crew on optional top-ups.
    s.space && (loaded || s.available > 0)
        && (s.bags < s.low || (s.bags < s.low * 3 && (loaded || s.available > 2)))
}

impl Rover {
    pub(super) fn in_earshot(&self, feed: &Feed, who: usize) -> Option<f32> {
        self.street_distance(feed, who).filter(|&sq| sq <= 64.)
    }

    pub(super) fn street_distance(&self, feed: &Feed, who: usize) -> Option<f32> {
        let pose = &feed.view.poses[who];
        if !feed.data.people[who].is_active()
            || !matches!(pose.act, Act::Work | Act::Travel | Act::Wait | Act::Rest)
            || pose.voyage.is_some()
            || !(feed.data.rooms[pose.room].outdoor || pose.act == Act::Travel)
        {
            return None;
        }
        let delta = crate::location(feed, who) - self.pos;
        (delta.y.abs() <= 3.).then_some(delta.length_squared())
    }

    fn caller(&self, feed: &Feed, hailed: Option<usize>) -> Option<Call> {
        let f = &feed.view;
        let mut best = None;
        for (stop, &s) in f.salt_stops.iter().enumerate() {
            if !wanted(s, f.rover_loaded) || self.calls.next[stop] > f.minute {
                continue;
            }
            for (who, pose) in f.poses.iter().enumerate() {
                let p = &feed.data.people[who];
                if !(p.job == s.station || p.job == s.depot || pose.dest == s.station)
                    || p.machine.is_some() || p.age < 16
                {
                    continue;
                }
                let distance_sq = match hailed {
                    Some(id) if id == who => self.pos.distance_squared(crate::location(feed, who)),
                    Some(_) => continue,
                    None => {
                        let Some(sq) = self.in_earshot(feed, who) else { continue };
                        sq
                    }
                };
                let rank = (s.bags >= s.low, s.bags, p.job != s.station,
                    (distance_sq * 100.) as u32);
                if best.as_ref().is_none_or(|(key, _)| rank < *key) {
                    best = Some((rank, Call { who, stop, bags: s.bags, minute: f.minute }));
                }
            }
        }
        best.map(|(_, call)| call)
    }

    pub(super) fn salt_offer(&self) -> bool {
        self.calls.offer.is_some()
    }

    pub(super) fn hail(&mut self, feed: &Feed, who: usize) {
        if !self.calls.idle() || self.plate.engaged() || self.plate_caption(feed).is_some()
            || feed.view.rover_meal.is_some() || self.spill.is_some()
        {
            return;
        }
        if !feed.view.rover_loaded {
            self.ask_for_plate(feed, Some(who));
            if self.plate.engaged() {
                return;
            }
        }
        self.calls.next.resize(feed.view.salt_stops.len(), 0);
        if let Some(call) = self.caller(feed, Some(who)) {
            self.calls.offer(call);
        } else {
            let line = self.greeting(feed, who);
            self.calls.say(who, &line);
            self.calls.greet_after = feed.view.minute + 60;
        }
    }

    /// Calling a run off is said to the face of whoever asked for it.
    pub(super) fn facing_caller(&self, feed: &Feed) -> bool {
        self.calls.job.is_some_and(|job| self.in_earshot(feed, job.who).is_some())
    }

    pub(super) fn street(&mut self, feed: &Feed, sign: Option<gestures::Sign>, dt: f32) {
        use gestures::Sign;
        let f = &feed.view;
        let facing = self.facing_caller(feed);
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
            if let Some(before) = c.handed_over
                && let Some(receipt) = f.rover_favors.iter().find(|r| {
                    r.delivery > before && r.who == job.who && r.station == s.station
                })
            {
                let first = !f.rover_favors.iter().any(|r| {
                    r.station == s.station && (r.who != job.who || r.runs > 1)
                });
                let thanks = match (shed, first, receipt.runs) {
                    (true, true, _) => "That’s the next batch covered. I made you a little kelp pin.",
                    (false, true, _) => "Got it! See the little fish on your back? That’s from me.",
                    (true, _, 1) => "Thanks! I see the crew’s already given you a sprig.",
                    (false, _, 1) => "Thanks! I wondered who earned that fish.",
                    (true, _, _) => "I saved you a strip of kelp. Still no mouth, eh?",
                    (false, _, _) => "I knew I could count on you. Same spot by the till as last time.",
                };
                c.greet_after = f.minute + 60;
                c.say(job.who, thanks);
            } else if !s.space || s.bags > job.bags || f.minute >= job.minute + 180 {
                c.say(job.who, if !s.space || s.bags > job.bags {
                    "Someone beat us to it. You can take that run off your list."
                } else {
                    "Leave it with the crew now. Thanks for trying."
                });
            } else if sign == Some(Sign::Side) && facing {
                c.say(job.who, "All right. I’ll leave it to the crew.");
            }
            return;
        }
        if self.plate.engaged() || f.rover_meal.is_some() {
            c.offer = None;
            return;
        }
        if self.lift.is_some() || self.spill.is_some() || !self.hand.idle() {
            return;
        }
        if let Some(call) = c.offer {
            let s = f.salt_stops[call.stop];
            if !wanted(s, f.rover_loaded) || s.bags != call.bags || f.minute >= call.minute + 180 {
                c.offer = None;
            } else if sign == Some(Sign::Nod) {
                self.stop = call.stop;
                c.job = c.offer.take();
            } else if sign == Some(Sign::Side) {
                c.say(call.who, if f.rover_loaded {
                    "Oh, you’ve got a load already. On you go."
                } else {
                    "No worries. I’ll ask on the quay."
                });
            }
        } else if c.line.is_none() && self.speed.abs() < 5. && c.scan_in <= 0. {
            c.scan_in = 0.25;
            let Some(call) = self.caller(feed, None) else {
                // A familiar face can just say hello, even with full shelves.
                if f.minute >= self.calls.greet_after
                    && let Some(r) = f.rover_favors.iter()
                        .filter(|r| self.in_earshot(feed, r.who).is_some())
                        .max_by_key(|r| r.delivery)
                {
                    let shed = feed.data.rooms[r.station].key == "bay-kelp-shed";
                    let greeting = match (shed, r.runs) {
                        (true, 1) => "You kept the salt dry. More than I can say for my boots.",
                        (true, _) => "Here comes the fastest set of wheels at the shed!",
                        (false, 1) => "Look at you, still wearing that little fish!",
                        (false, _) => "There’s my regular. Just passing through today?",
                    };
                    self.calls.say(r.who, greeting);
                    self.calls.greet_after = f.minute + 180;
                }
                return;
            };
            self.calls.offer(call);
        }
    }
}

impl Calls {
    fn offer(&mut self, call: Call) {
        self.offer = Some(call);
        self.seconds = 12.;
        self.next[call.stop] = call.minute + 180;
    }

    /// Who asked for the run to this stop, if the driver said yes.
    pub fn asked_by(&self, stop: usize) -> Option<usize> {
        self.job.filter(|job| job.stop == stop).map(|job| job.who)
    }

    /// Who asked for the run to this stop, and when.
    pub fn asked(&self, stop: usize) -> Option<(usize, u64)> {
        self.job.filter(|job| job.stop == stop).map(|job| (job.who, job.minute))
    }

    /// Thanks for something nobody asked for. Never talks over a request.
    pub fn thank(&mut self, who: usize, text: &str) {
        if self.offer.is_none() && self.job.is_none() {
            self.seconds = 6.;
            self.line = Some((who, text.into()));
        }
    }

    /// A word in passing that leaves a run in hand as it is.
    pub fn aside(&mut self, who: usize, text: &str) {
        if self.offer.is_none() {
            self.seconds = 6.;
            self.line = Some((who, text.into()));
        }
    }

    /// Nothing being asked, answered or run for.
    pub fn idle(&self) -> bool {
        self.offer.is_none() && self.job.is_none() && self.line.is_none()
    }

    fn say(&mut self, who: usize, text: &str) {
        self.job = None;
        self.offer = None;
        self.handed_over = None;
        self.seconds = 7.;
        self.line = Some((who, text.into()));
    }

    pub fn request(&self, feed: &Feed, stop: usize) -> Option<sim_core::RoverRequest> {
        let call = self.job.filter(|job| job.stop == stop)?;
        Some(sim_core::RoverRequest {
            who: call.who,
            station: feed.view.salt_stops[stop].station,
            asked: call.minute,
            bags: call.bags,
        })
    }

    pub fn sent(&mut self, stop: usize, deliveries: u64) {
        self.handed_over = self.job.filter(|job| job.stop == stop).map(|_| deliveries);
    }

    pub fn reminder(&self, ui: &mut egui::Ui, feed: &Feed, stop: usize) {
        if let Some(job) = self.job {
            let person = &feed.data.people[job.who].name;
            let place = &feed.data.rooms[feed.view.salt_stops[job.stop].station].name;
            let select = if stop == job.stop { "" } else { "   pick it on the board to return" };
            let left = (job.minute + 180).saturating_sub(feed.view.minute);
            ui.colored_label(
                crate::theme::LAMP,
                format!("For {person} · Drop salt at the {place} pad · {left} min left{select}"),
            );
        }
    }
}

impl Rover {
    pub fn caption(&self, feed: &Feed) -> Option<(usize, String)> {
        if self.lift.is_some() {
            return None;
        }
        if let Some(plate) = self.plate_caption(feed) {
            return Some(plate);
        }
        let c = &self.calls;
        let Some(call) = c.offer else { return c.line.clone() };
        let s = feed.view.salt_stops[call.stop];
        let shed = feed.data.rooms[s.station].key == "bay-kelp-shed";
        let hello = match feed.view.rover_favors.iter().filter(|r| r.who == call.who).max_by_key(|r| r.delivery) {
            Some(r) if r.station != s.station => "I’ve got a different stop for you. ",
            Some(_) if shed => "Remember that last batch we cured? ",
            Some(_) => "There’s my little fish! ",
            None => "",
        };
        let reason = match (shed, call.bags) {
            (true, 0) => "We can’t cure another bundle.",
            (false, 0) => "There’s none left to sell.",
            (_, 1) => "We’re down to the last bag.",
            (true, _) => "A spare would help with the next batch.",
            (false, _) => "Just a spare for the counter.",
        };
        let place = &feed.data.rooms[s.station].name;
        Some((call.who, format!("{hello}Could you run a bag of salt to the {place}? {reason}   (dip the arm: yes · swing it: no)")))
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
