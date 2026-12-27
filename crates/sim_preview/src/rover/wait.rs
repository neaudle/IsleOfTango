//! People stop for the bot. Someone on foot who is speaking to it, waving
//! back at it, or about to be handed a plate stands where they are and
//! turns to it while it is close, then walks on briskly to where the island
//! has them by now. The island's own account of where they are is never
//! changed: this is only where they are drawn, met and bumped into.
use super::*;
use std::collections::HashMap;

/// How close the bot must come before someone waits for it.
const NEAR: f32 = 7.;
/// How far it may back off before they give up on it.
const GONE: f32 = 11.;
/// How long anyone stands for a bot that does nothing.
const PATIENCE: f32 = 30.;
/// Catching up afterwards, in metres a second.
const BRISK: f32 = 3.2;
/// After giving up on the bot, how long before they will stop for it again.
const SNUBBED: f32 = 60.;
/// Further than this from where the island has them, they are simply there.
const FAR: f32 = 45.;

#[derive(Clone, Copy, Debug)]
pub struct Halt {
    at: Vec3,
    face: Vec3,
    held: f32,
    /// Metres walked back towards their own errand once let go.
    back: Option<f32>,
}

pub type Halts = std::sync::Mutex<HashMap<usize, Halt>>;

impl Halt {
    /// Where they are drawn, given where the island has them.
    pub fn pose(&self, feed: &Feed, sim: (Vec3, Option<f64>, bool)) -> (Vec3, Option<f64>, bool) {
        let Some(walked) = self.back else {
            let to = self.face - self.at;
            return (self.at, Some(f64::from(to.z.atan2(to.x))), false);
        };
        let gap = sim.0 - self.at;
        let length = gap.length();
        if walked >= length || length > FAR {
            return sim;
        }
        let at = crate::ground_walker(feed, self.at + gap / length * walked);
        (at, Some(f64::from(gap.z.atan2(gap.x))), true)
    }
}

/// Whether someone has stopped for the bot, for whoever draws or meets them.
pub fn halted(feed: &Feed, who: usize) -> Option<Halt> {
    feed.halts.lock().ok()?.get(&who).copied()
}

impl Rover {
    /// Whoever has business with the bot this moment.
    fn awaited(&self, feed: &Feed) -> Vec<usize> {
        let mut list = Vec::new();
        if feed.view.rover_meal.is_some()
            && self.spill.is_none()
            && let Some(job) = self.plate.job
        {
            list.push(job.who);
        }
        if let Some((who, _)) = self.caption(feed) {
            list.push(who);
        }
        if let Some((who, _)) = self.signals.reply {
            list.push(who);
        }
        if let Some((who, _)) = self.thanking() {
            list.push(who);
        }
        list
    }

    pub(super) fn halt_step(&mut self, feed: &Feed, dt: f32) {
        // Time let run is not time to stand about in.
        if feed.view.speed > pace::REAL {
            return self.halt_end(feed);
        }
        let awaited = self.awaited(feed);
        self.halt_for(feed, &awaited, dt);
    }

    pub(super) fn halt_for(&mut self, feed: &Feed, awaited: &[usize], dt: f32) {
        self.snubbed.retain_mut(|(_, left)| {
            *left -= dt;
            *left > 0.
        });
        let mut snubbed = std::mem::take(&mut self.snubbed);
        // Taken out while the island's own places are read.
        let Ok(mut halts) = feed.halts.lock().map(|mut h| std::mem::take(&mut *h)) else { return };
        let near = |at: Vec3, range: f32| {
            let gap = at - self.pos;
            gap.xz().length() < range && gap.y.abs() < 2.
        };
        for &who in awaited {
            if snubbed.iter().any(|s| s.0 == who) {
                continue;
            }
            let sim = crate::sample_pose(feed, who);
            match halts.get_mut(&who) {
                None if sim.2 && near(sim.0, NEAR) => {
                    halts.insert(who, Halt { at: sim.0, face: self.pos, held: 0., back: None });
                }
                // Called back before they had caught up.
                Some(h) if h.back.is_some() => {
                    let at = h.pose(feed, sim).0;
                    if near(at, NEAR) && at.distance(sim.0) < FAR {
                        *h = Halt { at, face: self.pos, held: 0., back: None };
                    }
                }
                _ => {}
            }
        }
        halts.retain(|who, h| {
            let sim = crate::sample_pose(feed, *who);
            let length = sim.0.distance(h.at);
            match &mut h.back {
                None => {
                    h.face = self.pos;
                    h.held += dt;
                    if h.held > PATIENCE {
                        snubbed.push((*who, SNUBBED));
                    }
                    if !awaited.contains(who) || !near(h.at, GONE) || h.held > PATIENCE || length > FAR {
                        h.back = Some(0.);
                    }
                    true
                }
                Some(walked) => {
                    *walked += BRISK * dt;
                    *walked < length && length <= FAR
                }
            }
        });
        self.snubbed = snubbed;
        if let Ok(mut shared) = feed.halts.lock() {
            *shared = halts;
        }
    }

    /// Parked or carried off: everyone is back on their own errand.
    pub(super) fn halt_end(&mut self, feed: &Feed) {
        if let Ok(mut halts) = feed.halts.lock() {
            halts.clear();
        }
    }
}

#[test]
fn someone_on_foot_stops_for_the_bot_and_catches_up_after() {
    let mut feed = Feed::at(42, 740);
    let step = |feed: &mut Feed| {
        let minute = feed.view.minute;
        let _ = feed.input.try_send(Cmd::Step);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while feed.view.minute == minute {
            assert!(std::time::Instant::now() < end, "the island never stepped");
            std::thread::sleep(std::time::Duration::from_millis(5));
            feed.refresh();
        }
    };
    // Someone walking who will still be walking, somewhere else, next minute.
    let mut found = None;
    for _ in 0..240 {
        let walkers: Vec<(usize, Vec3)> = (0..feed.data.people.len())
            .filter(|&i| feed.data.people[i].is_active())
            .map(|i| (i, crate::sample_pose(&feed, i)))
            .filter(|(_, pose)| pose.2)
            .map(|(i, pose)| (i, pose.0))
            .collect();
        step(&mut feed);
        found = walkers.into_iter().find(|&(i, was)| {
            let now = crate::sample_pose(&feed, i);
            now.2 && (3. ..FAR).contains(&now.0.distance(was))
        });
        if found.is_some() {
            break;
        }
    }
    let (who, _) = found.expect("someone walks somewhere within four hours");
    let stood = crate::location(&feed, who);
    let mut rover = Rover { active: true, pos: stood + Vec3::X * 4., ..default() };

    // Nobody stops for a bot that has no business with them.
    rover.halt_for(&feed, &[], 0.1);
    assert!(halted(&feed, who).is_none());

    rover.halt_for(&feed, &[who], 0.1);
    let (at, heading, walking) = crate::sample_pose(&feed, who);
    assert_eq!(at, stood);
    assert!(!walking && heading.is_some_and(|h| (h.cos() - 1.).abs() < 1e-3), "{heading:?}");

    // The island moves them on; they are still drawn waiting, turned to the bot.
    step(&mut feed);
    rover.pos = stood + Vec3::Z * 3.;
    rover.halt_for(&feed, &[who], 0.1);
    let (at, heading, walking) = crate::sample_pose(&feed, who);
    assert_eq!(at, stood);
    assert!(!walking && heading.is_some_and(|h| (h.sin() - 1.).abs() < 1e-3));
    let sim = {
        let held = feed.halts.lock().unwrap().remove(&who).unwrap();
        let sim = crate::sample_pose(&feed, who);
        feed.halts.lock().unwrap().insert(who, held);
        sim
    };
    assert!(sim.0.distance(stood) > 0.5, "the island kept them walking");

    // The bot's business done, they walk after their errand and arrive.
    rover.halt_for(&feed, &[], 0.1);
    rover.halt_for(&feed, &[], 0.25);
    let (at, _, walking) = crate::sample_pose(&feed, who);
    assert!(walking && at.distance(stood) > 0.5 && at.distance(sim.0) < sim.0.distance(stood));
    for _ in 0..400 {
        rover.halt_for(&feed, &[], 0.25);
    }
    assert!(halted(&feed, who).is_none());
    assert_eq!(crate::location(&feed, who), sim.0);

    // Patience runs out on a bot that only sits there. The first walker
    // may have arrived during the last step. Approach someone still walking.
    let who = (0..feed.data.people.len())
        .find(|&i| feed.data.people[i].is_active() && crate::sample_pose(&feed, i).2)
        .expect("someone still on foot");
    let stood = crate::location(&feed, who);
    rover.pos = stood + Vec3::X * 2.;
    rover.halt_for(&feed, &[who], 0.1);
    assert!(halted(&feed, who).is_some_and(|h| h.back.is_none()));
    rover.halt_for(&feed, &[who], PATIENCE);
    assert!(halted(&feed, who).is_none_or(|h| h.back.is_some()));
    // And they do not stop again the moment they set off.
    for _ in 0..40 {
        rover.halt_for(&feed, &[who], 0.25);
    }
    assert!(halted(&feed, who).is_none_or(|h| h.back.is_some()));
    rover.halt_end(&feed);
    assert!(feed.halts.lock().unwrap().is_empty());
}
