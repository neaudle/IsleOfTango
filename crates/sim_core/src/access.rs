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
            Entry::Household => who.home == self.household_room(room),
            Entry::Staff => who.job == Some(room),
            Entry::Closed => false,
        })
    }

    /// The home a private room belongs to. A private room that opens off
    /// another private room of the same building (a cottage bedroom off its
    /// hall) belongs to that room's household; any other private room is its
    /// own home.
    pub fn household_room(&self, room: Id) -> Id {
        let mut at = room;
        for _ in 0..self.rooms.len() {
            let Some(r) = self.rooms.get(at) else {
                break;
            };
            let Some(up) = self.rooms.get(r.parent) else {
                break;
            };
            if r.parent == at
                || r.rule() != Entry::Household
                || up.rule() != Entry::Household
                || up.building != r.building
            {
                break;
            }
            at = r.parent;
        }
        at
    }

    pub fn can_enter(&self, person: Id, room: Id) -> bool {
        self.people
            .get(person)
            .is_some_and(|p| self.admits(p.into(), room))
    }

    /// A prospective resident must still be able to reach work from the room.
    pub(super) fn can_enter_new_home(&self, person: Id, home: Id) -> bool {
        let job = self.people[person].job;
        self.path(
            Credentials {
                home,
                job: Some(job),
            },
            home,
            job,
        )
        .is_some()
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
        // Pick a resident with a real intermediate stop, not a fixed roster
        // slot whose workplace might move next door.
        let (person, home, job, via) = d
            .people
            .iter()
            .find_map(|p| {
                let route = d.route_for(p.id, p.home, p.job)?;
                let (&via, rest) = route.split_first()?;
                (via == d.rooms[p.home].parent
                    && !rest.is_empty()
                    && d.adjacent(p.home, via)
                    && d.rooms[via].entry.is_none()
                    && !d.rooms[via].private
                    && d.rooms[via].restricted != Some(true))
                .then_some((p.id, p.home, p.job, via))
            })
            .expect("a resident must commute through a separate room");
        assert!(d.resolve().is_ok());
        d.rooms[via].entry = Some(Entry::Closed);
        assert!(
            d.can_enter(person, job),
            "the workplace is still open to its worker"
        );
        assert!(d.route_for(person, home, job).is_none());
        assert!(d.resolve().unwrap_err().contains("cannot reach"));
        d.rooms[via].entry = None;
        d.rooms[home].entry = Some(Entry::Public);
        assert!(d.resolve().unwrap_err().contains("conflicting"));
    }

    /// The lighthouse cottage: its hall (the home every keeper is assigned),
    /// the bedroom and bathroom that open off it, and the yard outside.
    fn cottage(d: &Content) -> [Id; 4] {
        [
            "light-cottage",
            "light-cottage-bedroom",
            "light-cottage-bathroom",
        ]
        .map(|key| crate::tests::room(d, key))
        .into_iter()
        .chain([crate::tests::room(d, "light-yard")])
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
    }

    /// Turn resident `i` toward `to` as resident control does: a walk they had
    /// already set out on gives back its place in the room it was heading for.
    fn send(sim: &mut Sim, i: Id, to: Id) {
        if sim.get(i).act == Travel {
            let target = sim.get(i).target;
            sim.reserved[target] -= 1;
        }
        sim.edit(i).plan = None;
        sim.run_activity_plan(
            i,
            Plan {
                visit: None,
                packed: None,
                act: Wait,
                to,
                peer: None,
                score: 0,
                errand: None,
                chore: None,
                why: None,
            },
        );
        sim.edit(i).plan = None;
    }

    /// Send resident `i` one leg at a time toward `to` through the kernel's
    /// own route and scheduler, returning every room they stood in.
    fn walk_legs(sim: &mut Sim, i: Id, to: Id) -> Vec<Id> {
        let mut stood = vec![sim.get(i).room];
        for _ in 0..8 {
            if sim.get(i).room == to {
                break;
            }
            send(sim, i, to);
            assert_eq!(sim.get(i).act, Travel, "a permitted leg starts");
            let next = sim.get(i).target;
            let end = sim.get(i).end;
            sim.advance(end);
            assert_eq!(sim.get(i).room, next, "the leg arrives");
            stood.push(next);
        }
        stood
    }

    #[test]
    fn cottage_indoor_keeper_walks_hall_doors_to_bedroom_and_bathroom() {
        let mut sim = Sim::new(42, VILLAGE);
        let [hall, bed, bath, yard] = cottage(&sim.s.data);
        let keeper = sim.household(hall)[0];
        let d = &sim.s.data;
        // Each inner room is its own room behind a named door off the hall.
        for room in [bed, bath] {
            let r = &d.rooms[room];
            assert_eq!(r.parent, hall);
            assert_eq!(d.household_room(room), hall);
            assert!(r.name.starts_with(&d.rooms[hall].name));
            let door = d.door(room).expect("an inner room has a door");
            assert!(d.leg(hall, room).points().contains(&door));
            assert!(d.leg(room, hall).points().contains(&door));
            assert!(d.can_enter(keeper, room));
        }
        assert_eq!(d.route_for(keeper, yard, bed), Some(vec![hall, bed]));
        assert_eq!(d.route_for(keeper, bed, bath), Some(vec![hall, bath]));
        // The resident walks it through the scheduler, door by door.
        if sim.get(keeper).room != hall {
            walk_legs(&mut sim, keeper, hall);
        }
        assert_eq!(walk_legs(&mut sim, keeper, bed), [hall, bed]);
        assert_eq!(walk_legs(&mut sim, keeper, bath), [bed, hall, bath]);
        assert_eq!(walk_legs(&mut sim, keeper, hall), [bath, hall]);
    }

    #[test]
    fn cottage_indoor_outsiders_cannot_enter_or_cross_the_bedroom() {
        let mut sim = Sim::new(42, VILLAGE);
        let [hall, bed, bath, yard] = cottage(&sim.s.data);
        let d = &sim.s.data;
        let outsiders: Vec<Id> = d
            .people
            .iter()
            .filter(|p| p.home != hall)
            .map(|p| p.id)
            .collect();
        assert!(!outsiders.is_empty());
        for &o in &outsiders {
            for room in [hall, bed, bath] {
                assert!(!d.can_enter(o, room), "{} enters", d.people[o].name);
                assert!(d.route_for(o, yard, room).is_none());
            }
            // No route of theirs passes through the cottage's rooms.
            let prev = d.search((&d.people[o]).into(), d.people[o].home, None);
            assert!([hall, bed, bath].iter().all(|&r| prev[r].is_none()));
        }
        // A lighthouse neighbour sent to the bedroom is turned back.
        let neighbour = *outsiders
            .iter()
            .find(|&&o| d.district(d.people[o].home) == d.district(hall))
            .unwrap_or(&outsiders[0]);
        let before = sim.get(neighbour).room;
        send(&mut sim, neighbour, bed);
        assert_ne!(sim.get(neighbour).target, hall);
        assert_ne!(sim.get(neighbour).target, bed);
        assert_eq!(sim.get(neighbour).room, before);
    }

    #[test]
    fn cottage_indoor_route_survives_save_and_resume() {
        let mut sim = Sim::new(42, VILLAGE);
        let [hall, bed, bath, _] = cottage(&sim.s.data);
        let keeper = sim.household(hall)[0];
        if sim.get(keeper).room != hall {
            walk_legs(&mut sim, keeper, hall);
        }
        walk_legs(&mut sim, keeper, bed);
        // Set out for the bathroom and save mid-way through the bedroom door.
        send(&mut sim, keeper, bath);
        assert_eq!(
            (sim.get(keeper).act, sim.get(keeper).target),
            (Travel, hall)
        );
        let left = sim.get(keeper).end - sim.state().clock.now;
        let (state, agents) = sim.snapshot();
        let mut copy = Sim::restore(state, agents).expect("the save loads");
        let end = sim.get(keeper).end + 1;
        sim.advance(end);
        copy.advance(end);
        assert_eq!(sim.get(keeper).room, hall);
        assert_eq!(
            format!("{:?}", sim.snapshot()),
            format!("{:?}", copy.snapshot()),
            "the resumed copy matches"
        );
        // The rest of the route through a resumed world, then audit a further
        // save and resume from the bathroom.
        assert_eq!(walk_legs(&mut copy, keeper, bath), [hall, bath]);
        assert!(copy.audit_resume(left.max(30)).is_empty());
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
