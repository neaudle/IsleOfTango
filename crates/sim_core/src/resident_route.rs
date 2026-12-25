//! The route a resident may actually walk, and where they sleep.

use super::*;

impl Sim {
    pub(super) fn resident_route(
        &self,
        i: Id,
        from: Id,
        to: Id,
        act: Option<Act>,
    ) -> Result<Vec<Id>, Blocked> {
        let path = self.s.data.route_answer(i, from, to)?;
        let path = self.route_during_ferry_outage(i, from, to, act, path);
        self.check_steps(i, from, &path)?;
        Ok(path)
    }

    pub(super) fn decision_route(&self, i: Id, from: Id, plan: &Plan) -> Result<Vec<Id>, Blocked> {
        self.resident_route(i, from, plan.to, Some(plan.act))
    }

    pub(super) fn home_sleep_room(&self, i: Id) -> Id {
        let d = &self.s.data;
        d.bed_location(i).map_or(d.people[i].home, |(room, _)| room)
    }
}

impl Content {
    /// `inn` is the guest room the resident has booked at the inn, if any:
    /// a booked guest sleeps there instead of at home.
    pub(super) fn lodging_location_ok(&self, i: Id, a: &Agent, inn: Option<Id>) -> bool {
        let home = self.people[i].home;
        self.can_enter(i, a.room)
            && self.can_enter(i, a.target)
            && (a.act != Sleep || self.household_room(a.room) == home || inn == Some(a.room))
    }
}
