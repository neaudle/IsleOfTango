use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Entry {
    Public,
    Household,
    Staff,
    Closed,
}

impl Room {
    pub fn rule(&self) -> Entry {
        if self.restricted == Some(true) {
            Entry::Closed
        } else if self.private {
            Entry::Household
        } else {
            self.entry.unwrap_or(Entry::Public)
        }
    }
}

#[derive(Clone, Copy)]
struct Credentials {
    home: Id,
    job: Option<Id>,
}
impl From<&Person> for Credentials {
    fn from(p: &Person) -> Self {
        Self {
            home: p.home,
            job: Some(p.job),
        }
    }
}
impl Content {
    fn admits(&self, who: Credentials, room: Id) -> bool {
        self.rooms.get(room).is_some_and(|r| match r.rule() {
            Entry::Public => true,
            Entry::Household => who.home == room || r.household == Some(who.home),
            Entry::Staff => who.job == Some(room),
            Entry::Closed => false,
        })
    }

    /// Whether `room` is the home room itself or a room inside that home.
    pub fn in_home(&self, room: Id, home: Id) -> bool {
        room == home || self.rooms.get(room).is_some_and(|r| r.household == Some(home))
    }

    /// The room a resident sleeps in: the one with their bed, else their home.
    pub fn bedroom(&self, person: Id) -> Id {
        match self.index.beds.get(person) {
            Some(Some((_, _, room))) => *room,
            _ => self.people[person].home,
        }
    }

    /// A room of the resident's home with this fitting, if the home has one.
    pub fn fitting_room(&self, person: Id, fitting: &str) -> Option<Id> {
        let home = self.people.get(person)?.home;
        (0..self.rooms.len())
            .find(|&r| self.in_home(r, home) && self.rooms[r].fittings.iter().any(|f| f == fitting))
    }

    pub fn can_enter(&self, person: Id, room: Id) -> bool {
        self.people
            .get(person)
            .is_some_and(|p| self.admits(p.into(), room))
    }

    pub(super) fn adjacent(&self, a: Id, b: Id) -> bool {
        a != b && (self.rooms[a].parent == b || self.rooms[b].parent == a)
    }

    // Preserve room-order tie breaking for equal-length routes.
    fn search(&self, who: Credentials, from: Id, goal: Option<Id>) -> Vec<Option<Id>> {
        let mut prev = vec![None; self.rooms.len()];
        if !self.admits(who, from) {
            return prev;
        }
        prev[from] = Some(from);
        let mut q = VecDeque::from([from]);
        while let Some(i) = q.pop_front() {
            if Some(i) == goal {
                break;
            }
            for (j, via) in prev.iter_mut().enumerate() {
                if via.is_none() && self.adjacent(i, j) && self.admits(who, j) {
                    *via = Some(i);
                    q.push_back(j);
                }
            }
        }
        prev
    }

    fn path(&self, who: Credentials, from: Id, to: Id) -> Option<Vec<Id>> {
        let prev = self.search(who, from, Some(to));
        let mut result = vec![];
        let mut cursor = to;
        prev.get(cursor).copied().flatten()?;
        while cursor != from {
            result.push(cursor);
            cursor = prev[cursor]?;
        }
        result.reverse();
        Some(result)
    }

    /// Household-only query for callers without a resident identity.
    pub fn route(&self, from: Id, to: Id, home: Id) -> Option<Vec<Id>> {
        self.path(Credentials { home, job: None }, from, to)
    }
    pub fn route_for(&self, person: Id, from: Id, to: Id) -> Option<Vec<Id>> {
        self.path(self.people.get(person)?.into(), from, to)
    }

    pub(super) fn validate_access(&self) -> Result<(), String> {
        for r in &self.rooms {
            if r.entry.is_some() && (r.private || r.restricted == Some(true)) {
                return Err(format!("conflicting entry rules for {}", r.key));
            }
            if let Some(h) = r.household {
                let home = self.rooms.get(h);
                if !r.private
                    || r.outdoor
                    || home.is_none_or(|b| b.household.is_some() || b.rule() != Entry::Household)
                {
                    return Err(format!("{} must be a private room inside a home", r.key));
                }
            }
        }
        for p in &self.people {
            let prev = self.search(p.into(), p.home, None);
            let require = |room: Id| {
                if prev[room].is_none() {
                    Err(format!("{} cannot reach {}", p.name, self.rooms[room].key))
                } else {
                    Ok(())
                }
            };
            require(p.home)?;
            require(p.job)?;
            let home = &self.index.towns[self.district(p.home)];
            if p.machine.is_none() && self.people.len() >= VILLAGE {
                require(self.index.towns[home.visit].gather)?;
            }
            // Every district the resident can enter offers local leisure and meals.
            for (id, town) in self.index.towns.iter().enumerate() {
                if prev
                    .iter()
                    .enumerate()
                    .any(|(j, via)| via.is_some() && self.district(j) == id)
                {
                    require(town.gather)?;
                    if p.machine.is_none() {
                        require(self.objects[town.primary].room)?;
                        require(self.objects[town.backup].room)?;
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn household_and_work_permissions_are_independent() {
        let d = Sim::new(42, VILLAGE).s.data;
        let shop = d
            .rooms
            .iter()
            .position(|r| r.key == "reach-workshop")
            .unwrap();
        let worker = d.people.iter().find(|p| p.job == shop).unwrap();
        let other = d
            .people
            .iter()
            .find(|p| p.job != shop && p.home != worker.home)
            .unwrap();
        assert!(d.can_enter(worker.id, shop));
        assert!(d.route_for(worker.id, worker.home, shop).is_some());
        assert!(!d.can_enter(other.id, shop));
        assert!(d.route_for(other.id, other.home, shop).is_none());
        assert!(d.route_for(other.id, other.home, worker.home).is_none());
        for person in &d.people {
            assert_eq!(
                d.can_enter(person.id, worker.home),
                person.home == worker.home
            );
            assert!(!d.can_enter(person.id, 10));
            assert!(d.can_enter(person.id, 0));
        }
    }

    #[test]
    fn blocked_intermediate_room_rejected_before_scheduling() {
        let mut d = Sim::new(42, VILLAGE).s.data;
        let home = d.people[0].home;
        let job = d.people[0].job;
        let via = d.rooms[home].parent;
        assert_ne!(via, job);
        d.rooms[via].entry = Some(Entry::Closed);
        assert!(d.route_for(0, home, job).is_none());
        assert!(d.resolve().is_err());
        d.rooms[via].entry = None;
        d.rooms[home].entry = Some(Entry::Public);
        assert!(d.resolve().unwrap_err().contains("conflicting"));
    }

    #[test]
    fn refuse_pending_travel_into_unassigned_worksite() {
        let (s, mut agents) = Sim::new(42, VILLAGE).snapshot();
        assert!(!s.data.can_enter(0, 5));
        agents[0].room = 0;
        agents[0].target = 5;
        agents[0].act = Act::Travel;
        assert!(Sim::restore(s, agents).is_err());
    }
}
