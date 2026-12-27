//! Two people in one shot. The subtitle clock starts when the camera arrives,
//! even if the conversation has been going on elsewhere for a while.
use crate::{View, bridge::Feed, location, panel};
use bevy::prelude::*;
use sim_core::Event;

pub(super) struct Exchange {
    pub event: Event,
    pub other: usize,
    pub line: usize,
    last: f64,
    elapsed: f64,
    /// The words are said and the two have set to the job they were about
    /// (`haul`): the shot stays for it.
    working: bool,
    /// The camera has yet to come round for the work.
    turn: std::sync::atomic::AtomicBool,
}

/// How long the shot stays with two people shifting crates once the talk is
/// over: the walk to the stack, the first heave and a carry or two.
const WORK_SECONDS: f64 = 34.;
/// And the longest it will wait there for a handle to get away.
const WORK_LONGEST: f64 = 62.;

impl Exchange {
    pub fn trip(event: &Event, now: f64) -> Option<Self> {
        Some(Self {
            event: event.clone(),
            other: event.peer?,
            line: 0,
            last: now,
            elapsed: 0.,
            working: false,
            turn: default(),
        })
    }

    pub fn pick(feed: &Feed, now: f64, seen: &[u64], requested: Option<usize>) -> Option<Self> {
        let f = &feed.view;
        if f.speed > 40 {
            return None;
        }
        let (event, other) = f
            .poses
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let j = p.partner?;
                if i >= j || requested.is_some_and(|who| who != i && who != j) {
                    return None;
                }
                panel::social_partner(f, i)?;
                let (event, _, end) = panel::live_words(f, i)?;
                let other = event.peer?;
                if seen.contains(&event.id)
                    || event.said.len() < 2
                    || !event.said.iter().all(|l| l.who == i || l.who == j)
                    || f.poses[j].start != event.time
                    || location(feed, i).distance(location(feed, j)) > 6.
                {
                    return None;
                }
                // Leave a little margin for a minute already partly elapsed.
                let seconds = end.saturating_sub(f.minute + 1) as f64 * 60. / f.speed.max(1) as f64;
                if requested.is_none() && seconds < event.said.len() as f64 * panel::LINE_SECONDS {
                    return None;
                }
                Some((event, other))
            })
            .max_by_key(|(e, _)| {
                (
                    matches!(e.system.as_str(), "romance" | "meetup" | "birthday"),
                    e.said.len(),
                    e.id,
                )
            })?;
        let mut event = event.clone();
        // Cut past small talk for a requested invitation. Keep confessions
        // and confidences intact, and leave the full transcript in the frame.
        if requested.is_some() && event.system == "social"
            && let Some(m) = &f.filmed_plan
            && m.made == event.time && m.said.len() >= 2 && event.said.ends_with(&m.said)
        {
            event.said.clone_from(&m.said);
        }
        Some(Self {
            event,
            other,
            line: 0,
            last: now,
            elapsed: 0.,
            working: false,
            turn: default(),
        })
    }

    pub fn advance(&mut self, feed: &Feed, now: f64) -> bool {
        let f = &feed.view;
        let e = &self.event;
        if e.system == sim_core::trek::SYSTEM {
            if !f.journey.as_ref().and_then(|j| j.line_event.as_ref()).is_some_and(|line| line.id == e.id)
                || [e.actor, self.other].iter().any(|&i| f.poses[i].room != e.room)
            {
                return false;
            }
        } else if f.speed > 40
            || ![e.actor, self.other].into_iter().all(|i| {
                f.poses
                    .get(i)
                    .is_some_and(|p| p.room == e.room && p.start == e.time)
            })
            || !panel::social_partner(f, e.actor).is_some_and(|(_, j)| j == self.other)
        {
            return false;
        }
        if f.speed != 0 {
            self.elapsed += (now - self.last).max(0.);
        }
        self.last = now;
        self.line = (self.elapsed / panel::LINE_SECONDS) as usize;
        if self.line < e.said.len() {
            return true;
        }
        // An offer of help that was taken ends in the help itself.
        let after = self.elapsed - e.said.len() as f64 * panel::LINE_SECONDS;
        // Nobody leaves just before the handle gets away: the shot outstays
        // its time, within reason, for the first drop and the look after it.
        // The job the two have set to: whether it is still going, how far
        // in it is, and when something first goes wrong with it.
        let job = crate::haul::plan(feed, e.actor)
            .map(|job| (job.unfinished(), job.clock, job.first_slip()))
            .or_else(|| crate::fold::plan(feed, e.actor).map(|job| (job.unfinished(), job.clock, job.first_slip())))
            .or_else(|| {
                // Stopped for somebody an end caught, the shot stays.
                crate::plank::plan(feed, e.actor)
                    .map(|job| (job.unfinished(), job.clock, if job.oops.is_some() { Some(job.clock) } else { job.first_slip() }))
            });
        let stays = |clock: f32, slip: Option<f32>| {
            after < WORK_SECONDS || after < WORK_LONGEST && slip.is_some_and(|slip| clock < slip + 7.)
        };
        if job.is_some_and(|(unfinished, clock, slip)| unfinished && stays(clock, slip)) {
            if !self.working {
                self.working = true;
                self.turn.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            self.line = e.said.len() - 1;
            return true;
        }
        false
    }

    /// The talk is over and the shot is on the work that came of it.
    pub fn working(&self) -> bool {
        self.working
    }

    pub fn frame(&self, feed: &Feed, view: &mut View, opening: bool) {
        if opening {
            // Help that was offered begins when the offer has been heard.
            let talk = self.event.said.len() as f64 * panel::LINE_SECONDS + 0.6;
            crate::haul::open(feed, self.event.actor, talk);
            crate::fold::open(feed, self.event.actor, talk);
            crate::plank::open(feed, self.event.actor, talk);
        }
        let a = location(feed, self.event.actor);
        let b = location(feed, self.other);
        let delta = b - a;
        view.story_room = Some(self.event.room);
        // What they say rises above their heads: keep the upper third of
        // the picture clear for it, and their feet above the controls.
        let tall = [self.event.actor, self.other]
            .iter()
            .any(|&i| feed.data.people[i].machine.is_some());
        view.aim = a.lerp(b, 0.5) + Vec3::Y * if tall { 2.5 } else { 1.3 };
        if self.working {
            // Lower, to take in the crate and the hands on it.
            view.aim.y -= 0.35;
            let plan = crate::haul::plan(feed, self.event.actor);
            if let Some(plan) = &plan {
                // Hold on the lane and let them cross the picture, rather
                // than backing away ahead of them into whatever is behind.
                let middle = plan.middle();
                view.aim = Vec3::new(middle.x, view.aim.y, middle.z);
            }
            if let Some(job) = crate::plank::plan(feed, self.event.actor) {
                // Both stacks, the whole board and the room its ends swing
                // through stay in the picture, from high enough that the
                // board reads as a line across the floor.
                let middle = job.middle();
                view.aim = Vec3::new(middle.x, view.aim.y - 0.15, middle.z);
                if self.turn.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    let crowd = |out: Vec3| {
                        feed.view
                            .poses
                            .iter()
                            .enumerate()
                            .filter(|&(k, p)| p.room == self.event.room && k != job.a && k != job.b)
                            .map(|(k, _)| {
                                let off = location(feed, k) - middle;
                                let ahead = off.dot(out);
                                let aside = (off - out * ahead).with_y(0.).length();
                                if ahead > 2.2 && ahead < 9. && aside < 0.6 + ahead * 0.22 { 2 + ahead as usize } else { 0 }
                            })
                            .sum::<usize>()
                    };
                    let (along, floor) = job.lane();
                    let out = [0.75_f32, -0.75, 1.2, -1.2, 0.4, -0.4, 2.4, -2.4]
                        .into_iter()
                        .enumerate()
                        .map(|(n, turn)| (n, Quat::from_rotation_y(turn) * along))
                        .min_by_key(|&(n, out)| 4 * crowd(out) + n)
                        .map_or(along, |(_, out)| out);
                    view.yaw = out.x.atan2(out.z);
                    view.tilt = 0.46;
                    view.zoom = floor + 0.9;
                    view.clearance = default();
                }
                return;
            }
            let folding = crate::fold::plan(feed, self.event.actor);
            if let Some(job) = &folding {
                // The basket stays put and so does the shot.
                let middle = job.middle();
                view.aim = Vec3::new(middle.x, view.aim.y + 0.1, middle.z);
                if self.turn.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    // Square to the blanket, so both of them and all of
                    // it are in the picture, or a little round from that:
                    // whichever way has fewest people between the lens
                    // and the pair, and those furthest from the lens.
                    let crowd = |out: Vec3| {
                        feed.view
                            .poses
                            .iter()
                            .enumerate()
                            .filter(|&(k, p)| p.room == self.event.room && k != job.a && k != job.b)
                            .map(|(k, _)| {
                                let off = location(feed, k) - middle;
                                let ahead = off.dot(out);
                                let aside = (off - out * ahead).with_y(0.).length();
                                if ahead > 0.5 && ahead < 8. && aside < 0.6 + ahead * 0.22 { 2 + ahead as usize } else { 0 }
                            })
                            .sum::<usize>()
                    };
                    let side = job.broadside();
                    let out = [0., std::f32::consts::PI, 0.5, -0.5, std::f32::consts::PI + 0.5, std::f32::consts::PI - 0.5]
                        .into_iter()
                        .enumerate()
                        .map(|(n, turn)| (n, Quat::from_rotation_y(turn) * side))
                        .min_by_key(|&(n, out)| 4 * crowd(out) + n)
                        .map_or(side, |(_, out)| out);
                    view.yaw = out.x.atan2(out.z);
                    // High enough to see over whoever is sitting near.
                    view.tilt = 0.4;
                    view.zoom = 4.3;
                    view.clearance = default();
                }
                return;
            }
            if self.turn.swap(false, std::sync::atomic::Ordering::Relaxed)
                && let Some(plan) = plan
            {
                // From ahead of them and a little to one side, so neither
                // carrier hides the other and the crate comes toward the
                // lens; from whichever side has the clearer floor.
                let (along, reach) = plan.lane();
                // The middle of the lane, not of where they stand now.
                let middle = plan.middle() + Vec3::Y * 0.9;
                let out = [0.62_f32, -0.62, 0.3, -0.3, 0.95, -0.95, 2.4, -2.4]
                    .into_iter()
                    .enumerate()
                    .map(|(n, turn)| (n, Quat::from_rotation_y(turn) * along))
                    .min_by_key(|&(n, out)| 4 * crate::haul::hidden(feed, &plan, middle, middle + out * 10.) + n)
                    .map_or(along, |(_, out)| out);
                view.yaw = out.x.atan2(out.z);
                // Low and close enough to stay under a yard's roof.
                view.tilt = 0.29;
                view.zoom = reach + 2.1;
                view.clearance = default();
            }
            return;
        }
        if opening {
            view.focus = view.aim;
            view.zoom = (delta.length() * 0.95 + 1.6).max(if tall { 7. } else { 3.45 });
            view.span = view.zoom;
            // Look across the pair from the nearer of the two broadside
            // angles. Set it only at the cut so hand orbit stays put.
            if delta.xz().length_squared() > 0.01 {
                let yaw = (-delta.z).atan2(delta.x);
                // Prefer a clear view when there are bystanders between
                // the lens and the speakers on one side of the pair.
                let back = Vec3::new(yaw.sin(), 0., yaw.cos());
                let mut balance = 0_i32;
                for (i, pose) in feed.view.poses.iter().enumerate() {
                    if pose.room != self.event.room || i == self.event.actor || i == self.other {
                        continue;
                    }
                    let offset = location(feed, i) - view.aim;
                    let depth = offset.dot(back);
                    // An Icon is ten feet tall and as long again: it hides
                    // far more of the picture than a neighbour does, from
                    // further off.
                    let (far, wide, weight) =
                        if feed.data.people[i].machine.is_some() { (9., 3.2, 4) } else { (4.5, 0.55, 1) };
                    if (0.15..far).contains(&depth.abs())
                        && offset.dot(back.cross(Vec3::Y)).abs() < delta.length() * 0.5 + wide
                    {
                        balance += weight * depth.signum() as i32;
                    }
                }
                // A counter or a table between the lens and the pair hides
                // them to the chest: stand on the side with open floor.
                let floor = crate::screening::clear_floor(&feed.data, self.event.room);
                let middle = a.lerp(b, 0.5);
                for reach in [0.9, 1.5, 2.1, 2.7] {
                    balance += 2 * (i32::from(!floor(middle + back * reach)) - i32::from(!floor(middle - back * reach)));
                }
                view.yaw = if balance > 0 || (balance == 0 && (yaw - view.yaw).cos() < 0.) {
                    yaw + std::f32::consts::PI
                } else {
                    yaw
                };
            }
            view.tilt = 0.31;
            // Furniture on both sides (two people behind a shop counter
            // with the wall at their backs): look down over it instead of
            // through it.
            let out = Vec3::new(view.yaw.sin(), 0., view.yaw.cos());
            let floor = crate::screening::clear_floor(&feed.data, self.event.room);
            let middle = a.lerp(b, 0.5);
            if [0.9, 1.5, 2.1].iter().filter(|&&reach| !floor(middle + out * reach)).count() >= 2 {
                view.tilt = 0.66;
                view.aim.y -= 0.25;
                view.focus = view.aim;
            }
            view.clearance = default();
        }
    }
}
