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
}

impl Exchange {
    pub fn trip(event: &Event, now: f64) -> Option<Self> {
        Some(Self {
            event: event.clone(),
            other: event.peer?,
            line: 0,
            last: now,
            elapsed: 0.,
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
        self.line < e.said.len()
    }

    pub fn frame(&self, feed: &Feed, view: &mut View, opening: bool) {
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
                    if (0.15..4.5).contains(&depth.abs())
                        && offset.dot(back.cross(Vec3::Y)).abs() < delta.length() * 0.5 + 0.55
                    {
                        balance += depth.signum() as i32;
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
