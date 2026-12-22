//! One access answer for a resident's journey: may they go from here to
//! there, how (on foot, on wheels, by boat), by which steps, and if not, the
//! typed reason why.
//!
//! The answer is built from the systems that already own each part: the
//! room graph and its rules of entry (`access.rs`), the open-ground lines and
//! what keeps a walker off them (`walk/open_ground.rs`), and the temporary
//! closures the surge puts on the working apron and the ferry gangway
//! (`surge.rs`). Departure, the planner's estimates and Preview's drawn route
//! all read this one answer, so the route a resident is shown taking is the
//! route they take, and a refusal names the real room or closure.
//!
//! The room route comes from the shared search trees in `cache.rs`; the
//! open-ground choice and closures below are worked out fresh at each call,
//! since they turn on weather, load and the minute.
//!
//! Boat readiness and rough water, ferry wind and capacity, and full rooms
//! are checked at departure. Preview can read ferry service conditions through
//! `Sim::ferry_availability` without attempting to board.
use super::*;
use crate::walk::{Hop, OpenGround};

/// How a traveller covers the next step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Walking: free to cut across safe open ground.
    Foot,
    /// A machine body, a cart or a truck: keeps to the made way.
    Wheels,
    /// Putting out to sea or coming home in a boat.
    Boat,
}

/// Why a journey cannot start now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Blocked {
    /// The rules of entry refuse them `room`: the destination itself, the
    /// room they stand in, or a room the shortest way passes through.
    NoEntry {
        room: Id,
    },
    /// No portal joins the two places for anyone.
    NoLink,
    Steps {
        room: Id,
    },
    /// The surge has closed the working apron the next step enters.
    ApronClosed {
        room: Id,
    },
    WastewaterClosed {
        room: Id,
    },
    /// A flash flood is over the crossing on the step into `room`, or has
    /// left it scoured and unfit for wheels (`flash_flood.rs`).
    Flooded {
        room: Id,
    },
    /// The ford on the step into `room` is running too high to wade
    /// after a wet day (`crossings.rs`).
    FordHigh {
        room: Id,
    },
    /// The ferry's gangway is broken, so nobody can board at `ferry`.
    GangwayBroken {
        ferry: Id,
    },
    /// The ferry vessel is tied up for repair (`ferry_parts.rs`).
    FerryOutOfService {
        ferry: Id,
    },
}

impl Blocked {
    /// The failure detail the event log has always carried for this reason.
    pub fn detail(self) -> &'static str {
        match self {
            Blocked::NoEntry { .. } | Blocked::NoLink => "no permitted route",
            Blocked::Steps { .. } => "the route requires stairs",
            Blocked::ApronClosed { .. } => "the working apron is closed",
            Blocked::WastewaterClosed { .. } => "the wastewater outflow is blocked",
            Blocked::Flooded { .. } => "floodwater has cut the crossing",
            Blocked::FordHigh { .. } => "the ford is running too high to wade",
            Blocked::GangwayBroken { .. } => "the Lantern Bay ferry gangway is broken",
            Blocked::FerryOutOfService { .. } => "the ferry is tied up for repair",
        }
    }

    /// A plain sentence naming the real room or closure, for an observer.
    pub fn describe(self, d: &Content, to: Id) -> String {
        let name = |room: Id| d.rooms.get(room).map_or("that place", |r| r.name.as_str());
        let why = |room: Id| match d.rooms.get(room).map(Room::rule) {
            Some(Entry::Household) => "is someone else's home",
            Some(Entry::Staff) => "is for its staff only",
            Some(Entry::Closed) => "is closed",
            _ => "would not let them in",
        };
        match self {
            Blocked::NoEntry { room } if room == to => {
                format!("They could not go in: {} {}.", name(room), why(room))
            }
            Blocked::NoEntry { room } => format!(
                "The way to {} passes through {}, which {}.",
                name(to),
                name(room),
                why(room)
            ),
            Blocked::Steps { room } => format!(
                "The way to {} requires the stairs at {}.",
                name(to),
                name(room)
            ),
            Blocked::NoLink => format!("No path leads to {}.", name(to)),
            Blocked::WastewaterClosed { room } => {
                format!("{} is closed because its outflow backed up.", name(room))
            }
            Blocked::ApronClosed { room } => {
                format!("{} was closed for the surge.", name(room))
            }
            Blocked::Flooded { room } => format!(
                "The way to {} was cut where a flooded stream crossed the road.",
                name(room)
            ),
            Blocked::FordHigh { room } => format!(
                "The way to {} fords a stream that was running too high to wade.",
                name(room)
            ),
            Blocked::GangwayBroken { ferry } => format!(
                "The gangway at {} was broken, so nobody could board.",
                name(ferry)
            ),
            Blocked::FerryOutOfService { ferry } => format!(
                "The ferry was tied up at {} for repair, so nobody could cross.",
                name(ferry)
            ),
        }
    }
}

/// A permitted journey: the room route and how the first step is taken.
#[derive(Clone, Debug)]
pub struct Access {
    pub mode: Mode,
    /// What keeps them to the made way whatever the ground, if anything.
    pub load: Option<&'static str>,
    /// The permitted room route, door by door, without `from`.
    pub path: Vec<Id>,
    /// Open ground weighed against the route for the first step.
    pub(crate) open: Option<OpenGround>,
}

impl Access {
    /// The first step: across open ground when it is safe and worth it,
    /// else the next room on the route. `None` when already there.
    pub(crate) fn next(&self) -> Option<Hop> {
        match self.open.filter(|o| o.unwise.is_none()) {
            Some(o) => Some(Hop {
                to: o.to,
                crossing: Some(o.crossing),
            }),
            None => self.path.first().map(|&to| Hop { to, crossing: None }),
        }
    }

    /// The room the first step reaches.
    pub fn next_room(&self) -> Option<Id> {
        self.next().map(|h| h.to)
    }

    /// Why safe-looking open ground was passed up for the route, if it was.
    pub fn kept_to_route(&self) -> Option<&'static str> {
        self.open.and_then(|o| o.unwise)
    }
}

impl Sim {
    pub(crate) fn check_steps(&self, i: Id, from: Id, path: &[Id]) -> Result<(), Blocked> {
        let d = &self.s.data;
        if d.people[i].needs_step_free_path {
            for (here, next) in std::iter::once(from)
                .chain(path.iter().copied())
                .zip(path.iter().copied())
            {
                let child = if d.rooms[next].parent == here {
                    next
                } else if d.rooms[here].parent == next {
                    here
                } else {
                    continue;
                };
                if matches!(d.rooms[child].portal, Portal::Stairs) {
                    return Err(Blocked::Steps { room: child });
                }
            }
        }
        Ok(())
    }

    /// The one access answer: the permitted route for resident `i` from
    /// `from` to `to` on a journey for `act`, the mode and first step they
    /// would take now, or the typed reason they cannot set out. Temporary
    /// closures are checked on the first step, where the walker meets them.
    pub fn access(&self, i: Id, from: Id, to: Id, act: Option<Act>) -> Result<Access, Blocked> {
        if from != to && !self.wastewater_room_open(to) {
            return Err(Blocked::WastewaterClosed { room: to });
        }
        let path = self.resident_route(i, from, to, act)?;
        let load = self.load_reason(i, act);
        let open = (!path.is_empty())
            .then(|| self.open_ground(i, from, &path, load))
            .flatten();
        let mut access = Access {
            mode: Mode::Foot,
            load,
            path,
            open,
        };
        if let Some(next) = access.next_room() {
            access.mode = self.travel_mode(i, from, next);
            if let Some(closed) = self.closure_on(i, from, next) {
                return Err(closed);
            }
        }
        Ok(access)
    }

    /// How resident `i` covers the step from `here` to `next`.
    pub fn travel_mode(&self, i: Id, here: Id, next: Id) -> Mode {
        let d = &self.s.data;
        let sea = |room: Id| {
            d.rooms
                .get(room)
                .is_some_and(|r| matches!(r.portal, Portal::Sea))
        };
        if sea(here) || sea(next) {
            Mode::Boat
        } else if d.people.get(i).is_some_and(|p| p.machine.is_some())
            || (self.agents.get(i).is_some() && (self.hauling_freight(i) || self.on_service_run(i)))
        {
            Mode::Wheels
        } else {
            Mode::Foot
        }
    }

    /// A temporary closure on the step from `here` to `next`, if one is in force.
    pub(crate) fn closure_on(&self, i: Id, here: Id, next: Id) -> Option<Blocked> {
        if !self.wastewater_room_open(next) {
            return Some(Blocked::WastewaterClosed { room: next });
        }
        if self.apron_leg_closed(i, here, next) {
            return Some(Blocked::ApronClosed { room: next });
        }
        if self.flood_closes_leg(i, here, next) {
            return Some(Blocked::Flooded { room: next });
        }
        if self.high_ford_on(here, next).is_some() {
            return Some(Blocked::FordHigh { room: next });
        }
        let ferry = self.s.data.ferry_between(here, next)?;
        if self.gangway_blocks_leg(here, next) {
            return Some(Blocked::GangwayBroken { ferry });
        }
        self.ferry_out_of_service(ferry)
            .then_some(Blocked::FerryOutOfService { ferry })
    }
}
