//! Quiet-time broadcast shots of ordinary home life: a resident eating a real
//! dish from their larder at the household table, or lying down in their own
//! bed. The simulation already chooses these (`decide/body.rs`) and Preview
//! already draws the seated pose, the plate and the bed pose; without a shot
//! the roof stays on and nobody sees them. The director only falls back to a
//! routine when no live News story wants the camera, so stories keep priority.

use crate::bridge::{Frame, Pose};
use sim_core::{Act, Content};

/// How long after an action starts the camera may still pick it up, in island
/// minutes. The shot should open on someone sitting down to eat or settling
/// into bed, not join a meal that is nearly over.
const FRESH: u64 = 20;
/// Settling into bed is the readable part of turning in. After this the
/// household is simply asleep, so the shot ends and the camera moves on.
const SETTLING: u64 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// The meal item being eaten, from the household's larder.
    Meal(usize),
    Bed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Routine {
    pub who: usize,
    /// Where the action happens: the hall for a meal, the bedroom for bed.
    pub room: usize,
    /// The household's front room, used to vary which home is shown.
    pub home: usize,
    pub kind: Kind,
    pub start: u64,
}

/// The home routine this pose shows, if any. The conditions match what
/// Preview draws: `activity::home_stool` seats a home meal only in the hall
/// and `goods::home_plates` needs the eaten item, and the bed pose needs the
/// resident's own bed in the room they are in.
pub(super) fn read(d: &Content, pose: &Pose, who: usize) -> Option<Routine> {
    if !d.people.get(who)?.is_active() || pose.room >= d.rooms.len() {
        return None;
    }
    let kind = match pose.act {
        Act::Eat if d.is_home(pose.room) && pose.seat.is_none() && pose.potluck_place.is_none() => {
            Kind::Meal(pose.eating?)
        }
        Act::Sleep
            if pose.storm_lodging.is_none()
                && d.bed_location(who)
                    .is_some_and(|(room, _)| room == pose.room) =>
        {
            Kind::Bed
        }
        _ => return None,
    };
    Some(Routine {
        who,
        room: pose.room,
        home: d.household_room(pose.room),
        kind,
        start: pose.start,
    })
}

impl Routine {
    /// Whether the same action is still under way: the same resident, act,
    /// start and room. Bed stops being live once the resident has settled.
    pub(super) fn live(&self, d: &Content, frame: &Frame) -> bool {
        frame
            .poses
            .get(self.who)
            .and_then(|pose| read(d, pose, self.who))
            .is_some_and(|now| now == *self)
            && (self.kind != Kind::Bed || frame.minute.saturating_sub(self.start) <= SETTLING)
    }

    pub(super) fn caption(&self, d: &Content, live: bool) -> String {
        let name = &d.people[self.who].name;
        let home = &d.rooms[self.home].name;
        match (self.kind, live) {
            (Kind::Meal(item), true) => {
                format!("{name} eats {} at the table in {home}", d.items[item].name)
            }
            (Kind::Meal(item), false) => {
                format!("{name} finished {} in {home}", d.items[item].name)
            }
            (Kind::Bed, true) => format!("{name} turns in for the night at {home}"),
            (Kind::Bed, false) => format!("{name} is asleep at {home}"),
        }
    }

    pub(super) fn label(&self) -> &'static str {
        match self.kind {
            Kind::Meal(_) => "meal",
            Kind::Bed => "bed",
        }
    }
}

/// Every home routine that has just started, so a shot can show it from the
/// beginning.
pub(super) fn fresh<'a>(d: &'a Content, frame: &'a Frame) -> impl Iterator<Item = Routine> + 'a {
    frame
        .poses
        .iter()
        .enumerate()
        .filter_map(|(who, pose)| read(d, pose, who))
        .filter(|r| {
            frame
                .minute
                .checked_sub(r.start)
                .is_some_and(|age| age <= FRESH)
        })
}

/// The routine to show next, skipping households shown recently so the
/// camera visits different homes. Meals outrank bed (a plate on the table
/// reads at a glance), then the most recent start.
pub(super) fn pick(d: &Content, frame: &Frame, recent_homes: &[usize]) -> Option<Routine> {
    fresh(d, frame)
        .filter(|r| !recent_homes.contains(&r.home))
        .max_by_key(|r| {
            (
                matches!(r.kind, Kind::Meal(_)),
                r.start,
                std::cmp::Reverse(r.who),
            )
        })
}
