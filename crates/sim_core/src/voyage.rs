//! One read of a resident's boat outing: who is aboard which boat, between
//! which mooring and which water, and whether they are putting out, working
//! the water or coming home. It owns no state. The resident's `Agent::boat`,
//! the boat's own record and the event log stay the only sources; everything
//! that draws a hull, labels a sailor or writes up a catch reads them here,
//! so none of them has to work out on its own that someone is afloat.
use crate::{Act, Agent, Content, Event, Id, Payload, Portal};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct BoatCatch {
    pub resource: Id,
    pub kg: usize,
    pub event: u64,
}

/// Where an outing stands. Ashore is no voyage at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Under way from the mooring to the water.
    Outbound,
    /// On the water on shift, hauling its catch.
    Working,
    /// On the water for anything else: a pastime, or stopped by a fault.
    Afloat,
    /// Under way from the water back to the mooring.
    Returning,
}

/// A resident out in a boat. Every field is a stable ID: the crew member, the
/// boat's thing serial and the two rooms of the trip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voyage {
    pub crew: Id,
    pub boat: u32,
    /// The mooring the boat put out from and comes home to.
    pub harbor: Id,
    /// The offshore room the boat sails to or lies at.
    pub water: Id,
    pub stage: Stage,
    pub catch_kg: usize,
    pub assisting: Option<Id>,
}

impl Voyage {
    /// The outing a resident is on now, from their own state alone.
    pub fn of(d: &Content, crew: Id, a: &Agent) -> Option<Self> {
        let boat = a.boat?;
        let sea = |r: Id| matches!(d.rooms[r].portal, Portal::Sea);
        let (stage, harbor, water) = if a.act == Act::Travel {
            if sea(a.target) && d.rooms[a.target].parent == a.room {
                (Stage::Outbound, a.room, a.target)
            } else if sea(a.room) && d.rooms[a.room].parent == a.target {
                (Stage::Returning, a.target, a.room)
            } else {
                return None;
            }
        } else if sea(a.room) {
            let stage = if a.act == Act::Work {
                Stage::Working
            } else {
                Stage::Afloat
            };
            (stage, d.rooms[a.room].parent, a.room)
        } else {
            return None;
        };
        Some(Self {
            crew,
            boat,
            harbor,
            water,
            stage,
            catch_kg: a.boat_catch.iter().map(|load| load.kg).sum(),
            assisting: None,
        })
    }

    /// Moving between the mooring and the water, leaving a wake.
    pub fn underway(&self) -> bool {
        matches!(self.stage, Stage::Outbound | Stage::Returning)
    }

    /// The room this leg ends in, or the water the boat lies at.
    pub fn heading(&self) -> Id {
        match self.stage {
            Stage::Returning => self.harbor,
            _ => self.water,
        }
    }

    /// The one sentence for this outing, given the boat's name when known.
    /// The hull's label, the inspector and News all use it.
    pub fn caption(&self, d: &Content, boat: Option<&str>) -> String {
        let there = &d.rooms[self.heading()].name;
        let mut caption = match (self.stage, boat) {
            (Stage::Outbound | Stage::Returning, Some(boat)) => {
                format!("Sailing aboard {boat} to {there}")
            }
            (Stage::Outbound | Stage::Returning, None) => format!("Sailing to {there}"),
            (Stage::Working, Some(boat)) => format!("Working aboard {boat} at {there}"),
            (Stage::Working, None) => format!("Working afloat at {there}"),
            (Stage::Afloat, Some(boat)) => format!("Aboard {boat} at {there}"),
            (Stage::Afloat, None) => format!("Afloat at {there}"),
        };
        if let Some(owner) = self.assisting {
            caption.push_str(&format!(" on a rescue trip for {}", d.people[owner].name));
        }
        if self.catch_kg > 0 {
            caption.push_str(&format!(" with {} kg of catch", self.catch_kg));
        }
        caption
    }
}

/// A haul recorded out on the water: the harvest event itself, read back.
/// A cancelled shift (rough seas) or an empty net records no catch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Catch {
    pub event: u64,
    pub crew: Id,
    pub water: Id,
    pub resource: Id,
    pub kg: usize,
    pub boat: Option<u32>,
}

impl Catch {
    pub fn of(d: &Content, e: &Event) -> Option<Self> {
        let Payload::Harvest {
            resource: Some(resource),
            kg,
            boat,
            ..
        } = e.payload
        else {
            return None;
        };
        (e.system == "resources"
            && e.kind == "harvest"
            && kg > 0
            && d.rooms
                .get(e.room)
                .is_some_and(|r| matches!(r.portal, Portal::Sea)))
        .then_some(Self {
            event: e.id,
            crew: e.actor,
            water: e.room,
            resource,
            kg,
            boat,
        })
    }
}

impl crate::Sim {
    /// The boat outing this resident is on now, if any.
    pub fn voyage(&self, i: Id) -> Option<Voyage> {
        let mut voyage = Voyage::of(&self.s.data, i, self.get(i))?;
        voyage.assisting = self.assisted_by(i);
        Some(voyage)
    }
}
