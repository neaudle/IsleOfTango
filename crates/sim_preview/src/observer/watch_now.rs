//! What is going on right now that the story camera could stand beside.
use super::news;
use crate::{activity, bridge::Feed};
use sim_core::Act;

/// One live choice for the story camera.
/// Remember the start so a new shift in the same room cannot inherit a caption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Activity {
    pub who: usize,
    pub room: usize,
    start: u64,
    pub(super) kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Parcel,
    Meal,
    Shift,
    Conversation,
    Care,
    SharedFood,
    FieldWork,
    Ride,
    Service,
}

impl Kind {
    pub(super) fn priority(self) -> u8 {
        match self {
            Self::Ride | Self::Service => 4,
            Self::Care | Self::SharedFood => 3,
            Self::Parcel | Self::FieldWork => 2,
            Self::Conversation => 1,
            Self::Meal | Self::Shift => 0,
        }
    }
}

impl Activity {
    pub fn read(feed: &Feed, who: usize) -> Option<Self> {
        let person = feed.data.people.get(who)?;
        let f = &feed.view;
        let pose = f.poses.get(who)?;
        if !person.is_active()
            || person.machine.is_some()
            || pose.room >= feed.data.rooms.len()
            || !(pose.start..pose.end).contains(&f.minute)
        {
            return None;
        }
        let kind = if f.road_rides.iter().any(|r| r.rider == Some(who)) || crate::lifts::rider(feed, who).is_some_and(|r| r.2 > 0.) {
            Kind::Ride
        } else if f
            .services
            .iter()
            .any(|v| v.driver == Some(who) && v.moving_to.is_some())
        {
            Kind::Service
        } else if f
            .parcels
            .iter()
            .any(|p| p.carrier == Some(who) && !p.returning)
        {
            Kind::Parcel
        } else if pose.family_care.is_some()
            || pose.chisel_lesson.is_some()
            || (pose.act == Act::Assist && pose.partner.is_some())
        {
            Kind::Care
        } else if pose.plate.is_some_and(|p| p.batch.is_some()) && pose.act == Act::Eat {
            Kind::SharedFood
        } else if pose.voyage.is_some()
            || pose.road_patch.is_some()
            || f.reach_power.repair_activity(who).is_some()
        {
            Kind::FieldWork
        } else {
            match pose.act {
                Act::Eat if activity::at_table(&feed.data, pose) => Kind::Meal,
                Act::Work if pose.bench.is_some() || pose.duty.is_some() => Kind::Shift,
                Act::Talk if pose.partner.is_some() => Kind::Conversation,
                _ => return None,
            }
        };
        Some(Self {
            who,
            room: pose.room,
            start: pose.start,
            kind,
        })
    }

    pub fn caption(self, feed: &Feed) -> String {
        let d = &feed.data;
        let f = &feed.view;
        if self.kind == Kind::Ride
            && let Some(line) = crate::lifts::caption(feed, self.who)
        {
            return line;
        }
        if self.kind == Kind::Ride
            && let Some(ride) = f.road_rides.iter().find(|r| r.rider == Some(self.who))
        {
            let destination = &d.rooms[f.poses[self.who].target].name;
            if ride.refueling
                && f.poses[self.who].end.saturating_sub(f.minute) <= sim_core::REFUEL_MINUTES
            {
                return format!("{} is refueling at {destination}", d.people[self.who].name);
            }
            let cargo = if ride.loaded {
                " with a load on the rack"
            } else {
                ""
            };
            return format!(
                "{} is taking the {} to {destination}{cargo}",
                d.people[self.who].name,
                ride.kind.name()
            );
        }
        if self.kind == Kind::Service
            && let Some((task, _)) = crate::services::caption(d, f, self.who)
        {
            return format!(
                "{} is {}",
                d.people[self.who].name,
                task.lines().next().unwrap_or(&task)
            );
        }
        let doing = if self.kind == Kind::Parcel {
            format!("is carrying a parcel through {}", d.rooms[self.room].name)
        } else {
            news::doing(d, &feed.view, self.who)
        };
        format!("{} {doing}", d.people[self.who].name)
    }
}

pub(super) fn activities(feed: &Feed) -> impl Iterator<Item = Activity> {
    let mut groups: [Vec<_>; Kind::Service as usize + 1] = std::array::from_fn(|_| Vec::new());
    for person in feed.data.active_residents() {
        if let Some(activity) = Activity::read(feed, person.id) {
            groups[activity.kind as usize].push(activity);
        }
    }
    let rotation = (feed.view.minute / 30) as usize;
    let count = groups.len();
    groups.rotate_left(rotation % count);
    // Surface short trips while there is still time to see them.
    groups.sort_by_key(|group| {
        !group
            .first()
            .is_some_and(|a| matches!(a.kind, Kind::Ride | Kind::Service))
    });
    // The first round offers a different kind of action at each stop.
    for group in &mut groups {
        if !group.is_empty() {
            let offset = rotation % group.len();
            group.rotate_left(offset);
        }
    }
    let rounds = groups.iter().map(Vec::len).max().unwrap_or(0);
    (0..rounds).flat_map(move |round| {
        groups
            .each_ref()
            .map(|group| group.get(round).copied())
            .into_iter()
            .flatten()
    })
}
