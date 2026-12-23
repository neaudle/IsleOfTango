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

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{Payload, Sim, VILLAGE};
    use std::collections::BTreeSet;

    /// Runs the island on to `until` in five-minute steps and returns each
    /// fresh home routine the first time it is seen, plus what `watch` was
    /// doing at each step (act and room), plus every portion the run records
    /// as taken out of a container: who took it, when, which item and from
    /// which container.
    #[allow(clippy::type_complexity)]
    fn scan(
        sim: &mut Sim,
        until: u64,
        watch: usize,
    ) -> (
        Vec<Routine>,
        Vec<(Act, usize)>,
        BTreeSet<(usize, u64, usize, usize)>,
    ) {
        let (mut seen, mut doing) = (Vec::<Routine>::new(), Vec::new());
        let mut taken = BTreeSet::new();
        let mut last = sim.state().events.back().map_or(0, |e| e.id);
        while sim.state().clock.now < until {
            let next = sim.state().clock.now + 5;
            sim.advance(next);
            for e in sim.state().events.iter().filter(|e| e.id > last) {
                if let (
                    "take",
                    &Payload::Item {
                        item,
                        container: Some(container),
                        ..
                    },
                ) = (e.kind.as_str(), &e.payload)
                {
                    taken.insert((e.actor, e.time, item, container));
                }
            }
            last = sim.state().events.back().map_or(last, |e| e.id);
            let frame = Frame::read(sim, 0);
            let d = &sim.state().data;
            for r in fresh(d, &frame) {
                if !seen.contains(&r) {
                    seen.push(r);
                }
            }
            let pose = &frame.poses[watch];
            doing.push((pose.act, pose.room));
        }
        (seen, doing, taken)
    }

    /// Two ordinary households eat a real larder meal at home and residents
    /// lie down in their own beds on the first evening, without any setup.
    /// Then the matched control: empty one of those larders at 15:00, before
    /// that household cooks and serves its evening meal. The same resident no
    /// longer eats at home at that time; they get food some other way, and
    /// the camera has no home meal to show there.
    #[test]
    fn two_households_eat_and_turn_in_and_an_empty_larder_changes_the_meal() {
        const BEFORE: u64 = 15 * 60;
        let mut sim = Sim::new(42, VILLAGE);
        sim.advance(BEFORE);
        let (state, agents) = sim.snapshot();
        let mut ordinary = Sim::restore(state.clone(), agents.clone()).unwrap();
        let (seen, _, taken) = scan(&mut ordinary, 24 * 60, 0);
        let meals: Vec<_> = seen
            .iter()
            .filter(|r| matches!(r.kind, Kind::Meal(_)))
            .collect();
        let homes: BTreeSet<_> = meals.iter().map(|r| r.home).collect();
        assert!(
            homes.len() >= 2,
            "expected home meals in two households, saw {meals:?}"
        );
        let beds: BTreeSet<_> = seen
            .iter()
            .filter(|r| r.kind == Kind::Bed)
            .map(|r| r.home)
            .collect();
        assert!(
            beds.len() >= 2,
            "expected two households going to bed, saw {seen:?}"
        );

        // The control: the earliest evening home meal whose portion the run
        // records as taken from that home's larder when the meal began, with
        // that larder emptied. Skip a meal already under way when the larder
        // could be emptied. The 15:00 stock cannot say where supper comes
        // from: on this evening the larders hold raw staples, a household
        // member cooks them after work, and the portions go into the larder
        // to be served. A meal bought at a counter and carried home is eaten
        // at the same table, but emptying the larder cannot take it away.
        let from_larder = |r: &&&Routine| {
            let Kind::Meal(item) = r.kind else {
                return false;
            };
            sim.larder(r.home)
                .is_some_and(|l| taken.contains(&(r.who, r.start, item, l)))
        };
        let first = **meals
            .iter()
            .filter(|r| r.start > BEFORE + 30)
            .filter(from_larder)
            .min_by_key(|r| r.start)
            .expect("a larder meal starts after the larder can be emptied");
        let larder = sim.larder(first.home).expect("a home meal needs a larder");
        let (mut empty, agents) = (state, agents);
        for slot in &mut empty.container_inventory[larder] {
            slot.count = 0;
        }
        let mut control = Sim::restore(empty, agents).unwrap();
        let (control_seen, doing, control_taken) = scan(&mut control, first.start + 90, first.who);
        assert!(
            !control_taken.iter().any(|t| t.3 == larder),
            "nothing should be served from the emptied larder: {control_taken:?}"
        );
        assert!(
            !control_seen
                .iter()
                .any(|r| r.who == first.who && matches!(r.kind, Kind::Meal(_))),
            "with an empty larder the resident should not eat at home: {control_seen:?}"
        );
        // The resident adapts rather than freezing: by the time the home meal
        // would have ended they have eaten somewhere else or are doing
        // something other than sitting at home waiting.
        let d = &control.state().data;
        assert!(
            doing
                .iter()
                .any(|&(act, room)| (act == Act::Eat && !d.is_home(room)) || act == Act::Travel),
            "with an empty larder the resident should go out for food: {doing:?}"
        );
    }
}
