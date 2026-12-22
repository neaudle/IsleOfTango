use super::*;
mod cache;
mod journey;
pub use cache::{RouteCache, RouteStats};
pub use journey::{Access, Blocked, Mode};

/// Rooms grouped under the room they open off, in room order: the portal
/// graph as compact lists, rebuilt per query so content edits are never stale.
struct Graph {
    start: Vec<usize>,
    kids: Vec<Id>,
}
impl Graph {
    fn new(rooms: &[Room]) -> Self {
        let n = rooms.len();
        let mut start = vec![0; n + 1];
        for (j, r) in rooms.iter().enumerate() {
            if r.parent != j && r.parent < n {
                start[r.parent + 1] += 1;
            }
        }
        for k in 0..n {
            start[k + 1] += start[k];
        }
        let mut fill = start.clone();
        let mut kids = vec![0; start[n]];
        for (j, r) in rooms.iter().enumerate() {
            if r.parent != j && r.parent < n {
                kids[fill[r.parent]] = j;
                fill[r.parent] += 1;
            }
        }
        Self { start, kids }
    }
    fn of(&self, i: Id) -> &[Id] {
        &self.kids[self.start[i]..self.start[i + 1]]
    }
}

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

    /// Rooms joined to `i` by a portal, in room order: its parent and the
    /// rooms that open off it. Built once per query from `children`.
    fn neighbours<'a>(&'a self, children: &'a Graph, i: Id) -> impl Iterator<Item = Id> + 'a {
        let up = self.rooms[i].parent;
        let kids = children.of(i);
        let at = kids.partition_point(|&k| k < up);
        let parent = (up != i && kids.get(at) != Some(&up)).then_some(up);
        kids[..at]
            .iter()
            .copied()
            .chain(parent)
            .chain(kids[at..].iter().copied())
    }

    /// Breadth-first search over the room graph from `from`, admitting only
    /// rooms `admit` allows. Neighbours are visited in room order, so among
    /// equal-length routes the one through lower-numbered rooms wins, exactly
    /// as the earlier all-rooms scan chose. Linear in rooms per query.
    fn search_by(&self, from: Id, goal: Option<Id>, admit: impl Fn(Id) -> bool) -> Vec<Option<Id>> {
        let mut prev = vec![None; self.rooms.len()];
        if from >= self.rooms.len() || !admit(from) {
            return prev;
        }
        let children = Graph::new(&self.rooms);
        prev[from] = Some(from);
        let mut q = VecDeque::from([from]);
        while let Some(i) = q.pop_front() {
            if Some(i) == goal {
                break;
            }
            for j in self.neighbours(&children, i) {
                if prev[j].is_none() && admit(j) {
                    prev[j] = Some(i);
                    q.push_back(j);
                }
            }
        }
        prev
    }

    /// A fresh, uncached search; the parity oracle for the shared trees.
    #[cfg(test)]
    fn search(&self, who: Credentials, from: Id, goal: Option<Id>) -> Vec<Option<Id>> {
        self.search_by(from, goal, |room| self.admits(who, room))
    }

    /// The shared tree from `from` for these rights (see `access/cache.rs`).
    fn tree_for(&self, who: Credentials, from: Id) -> cache::Tree {
        self.tree(from, self.admit_key(who.home, who.job))
    }

    /// The earlier all-rooms scan, kept only as the parity oracle for the
    /// graph search above.
    #[cfg(test)]
    fn search_scan(&self, who: Credentials, from: Id, goal: Option<Id>) -> Vec<Option<Id>> {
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

    /// Walk a search's back-links from `to` to `from`, without `from`.
    #[cfg(test)]
    fn unwind(prev: &[Option<Id>], from: Id, to: Id) -> Option<Vec<Id>> {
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

    fn path(&self, who: Credentials, from: Id, to: Id) -> Option<Vec<Id>> {
        if from >= self.rooms.len() {
            return None;
        }
        Self::unwind_tree(&self.tree_for(who, from), from, to)
    }

    /// The permitted room route for a resident, or the typed reason there is
    /// none: the room the rules of entry refuse them (the destination, where
    /// they stand, or the first refused room on the shortest way ignoring
    /// entry), or no link at all. This is the room half of [`Sim::access`];
    /// `route_for` is the same answer without the reason.
    pub fn route_answer(&self, person: Id, from: Id, to: Id) -> Result<Vec<Id>, Blocked> {
        let n = self.rooms.len();
        let Some(p) = self.people.get(person).filter(|_| from < n && to < n) else {
            return Err(Blocked::NoLink);
        };
        let who = Credentials::from(p);
        if let Some(path) = self.path(who, from, to) {
            return Ok(path);
        }
        for room in [to, from] {
            if !self.admits(who, room) {
                return Err(Blocked::NoEntry { room });
            }
        }
        let open = Self::unwind_tree(&self.tree(from, cache::Admit::Open), from, to);
        match open.and_then(|line| line.into_iter().find(|&r| !self.admits(who, r))) {
            Some(room) => Err(Blocked::NoEntry { room }),
            None => Err(Blocked::NoLink),
        }
    }

    /// Household-only query for callers without a resident identity.
    pub fn route(&self, from: Id, to: Id, home: Id) -> Option<Vec<Id>> {
        self.path(Credentials { home, job: None }, from, to)
    }
    pub fn route_for(&self, person: Id, from: Id, to: Id) -> Option<Vec<Id>> {
        self.route_answer(person, from, to).ok()
    }

    /// A lodging room's own door is the only private portal a guest gets.
    pub(super) fn lodging_route(
        &self,
        i: Id,
        from: Id,
        to: Id,
        leaving: Option<Id>,
        entering: Option<Id>,
    ) -> Result<Vec<Id>, Blocked> {
        let exit = leaving == Some(from) && !self.can_enter(i, from);
        let enter = entering == Some(to) && !self.can_enter(i, to);
        if from == to && (exit || enter) {
            return Ok(vec![]);
        }
        let start = if exit { self.rooms[from].parent } else { from };
        let end = if enter { self.rooms[to].parent } else { to };
        let mut path = self.route_answer(i, start, end)?;
        if exit {
            path.insert(0, start);
        }
        if enter {
            path.push(to);
        }
        Ok(path)
    }

    pub(super) fn validate_access(&self) -> Result<(), String> {
        for r in &self.rooms {
            if r.entry.is_some() && (r.private || r.restricted == Some(true)) {
                return Err(format!("conflicting entry rules for {}", r.key));
            }
        }
        for p in &self.people {
            let prev = self.tree_for(p.into(), p.home);
            let require = |room: Id| {
                if !Self::reaches(&prev, room) {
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
                if (0..prev.len()).any(|j| Self::reaches(&prev, j) && self.district(j) == id) {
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
        // A town's own public places (centre, gathering place, trail, shore,
        // meal services) must stay public, and `resolve` rejects a closed one
        // before it checks anyone's route. Closing one would test that rule
        // instead of the route check. Since Tern's door opens onto the Market
        // Walk, the first resident found otherwise lives under one.
        let town_place = |key: &str| {
            d.settlements.iter().any(|t| {
                [&t.center, &t.gather, &t.primary, &t.backup]
                    .into_iter()
                    .chain(t.trail.as_ref())
                    .chain(t.shore.as_ref())
                    .any(|k| {
                        k == key
                            || d.objects
                                .iter()
                                .any(|o| &o.key == k && d.rooms[o.room].key == key)
                    })
            })
        };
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
                    && d.rooms[via].restricted != Some(true)
                    && !town_place(&d.rooms[via].key))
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
        sim.edit(i).crowd_wait = None;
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
        while sim.get(i).crowd_wait.is_some() {
            sim.advance(sim.get(i).end);
        }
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
    fn cottage_indoor_keepers_sleep_and_wash_on_their_ordinary_schedule() {
        let mut sim = Sim::new(42, VILLAGE);
        let [hall, bed, bath, _] = cottage(&sim.s.data);
        let keepers = sim.household(hall);
        let mut routines = vec![[false; 5]; keepers.len()];
        for &i in &keepers {
            assert_eq!(sim.s.data.bed_location(i).unwrap().0, bed);
            assert_eq!((sim.get(i).act, sim.get(i).room), (Wake, bed));
        }
        for minute in 1..=3 * 1440 {
            sim.advance(minute);
            for (&i, steps) in keepers.iter().zip(&mut routines) {
                let a = sim.get(i);
                let purpose = a.plan.as_ref().map(|p| (p.act, p.to));
                let washing = purpose == Some((Rest, bath))
                    && a.plan
                        .as_ref()
                        .and_then(|p| p.why.as_ref())
                        .is_some_and(|why| why.provider == crate::home_rooms::MORNING_WASH);
                steps[0] |= (a.act, a.room, a.target) == (Travel, hall, bed)
                    && purpose == Some((Sleep, bed));
                steps[1] |= steps[0] && (a.act, a.room) == (Sleep, bed);
                steps[2] |= steps[1] && washing && (a.act, a.room, a.target) == (Travel, bed, hall);
                steps[3] |=
                    steps[2] && washing && (a.act, a.room, a.target) == (Travel, hall, bath);
                steps[4] |= steps[3] && (a.act, a.room) == (Rest, bath);
            }
            if routines.iter().all(|steps| steps[4]) {
                sim.check();
                return;
            }
        }
        panic!("keepers' bedtime and morning steps: {routines:?}");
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

    /// Every resident's searches from every room, with and without a goal,
    /// agree with the all-rooms scan they replace: the same reach, the same
    /// back-links and so the same equal-length tie breaks, through locked
    /// doors and around unreachable rooms. Prints the repeated-query timing.
    #[test]
    fn graph_search_matches_the_room_scan_through_locked_doors() {
        let mut d = Sim::new(42, VILLAGE).s.data;
        let n = d.rooms.len();
        let parity = |d: &Content| {
            let mut unreachable = 0;
            for p in &d.people {
                let who: Credentials = p.into();
                for from in 0..n {
                    let graph = d.search(who, from, None);
                    assert_eq!(
                        graph,
                        d.search_scan(who, from, None),
                        "{} from {from}",
                        p.name
                    );
                    unreachable += graph.iter().filter(|v| v.is_none()).count();
                }
                for to in 0..n {
                    assert_eq!(
                        d.search(who, p.home, Some(to)),
                        d.search_scan(who, p.home, Some(to)),
                        "{} to {to}",
                        p.name
                    );
                }
            }
            assert!(unreachable > 0, "some rooms are refused to someone");
        };
        parity(&d);
        // Lock the first public room someone passes through on the way to work.
        let via = d
            .people
            .iter()
            .find_map(|p| {
                let route = d.route_for(p.id, p.home, p.job)?;
                route
                    .iter()
                    .copied()
                    .find(|&r| r != p.job && d.rooms[r].rule() == Entry::Public)
            })
            .expect("someone commutes through a public room");
        d.rooms[via].entry = Some(Entry::Closed);
        parity(&d);

        // Repeated room queries, as departure and the planners make them.
        let pairs: Vec<(Id, Id, Id)> = d
            .people
            .iter()
            .flat_map(|p| (0..n).step_by(3).map(move |to| (p.id, p.home, to)))
            .collect();
        let time = |f: &dyn Fn(Credentials, Id, Id) -> Vec<Option<Id>>| {
            let t = std::time::Instant::now();
            for &(i, from, to) in &pairs {
                std::hint::black_box(f((&d.people[i]).into(), from, to));
            }
            t.elapsed()
        };
        let graph = time(&|w, a, b| d.search(w, a, Some(b)));
        let scan = time(&|w, a, b| d.search_scan(w, a, Some(b)));
        eprintln!(
            "room route queries: {} over {n} rooms, graph {graph:?}, scan {scan:?}",
            pairs.len()
        );
    }

    /// The shared trees answer exactly what a fresh search answers, for every
    /// resident, origin and goal; residents whose rights the rules of entry
    /// cannot tell apart share trees; and closing a room on someone's way
    /// drops the stale trees at the next lookup, changing that route while a
    /// route that never passed the room is unchanged. Prints the repeated
    /// query timing, cached against fresh, and the search counts.
    #[test]
    fn shared_route_trees_match_fresh_search_and_follow_a_closure() {
        let mut d = Sim::new(42, VILLAGE).s.data;
        let n = d.rooms.len();
        let fresh = |d: &Content, who: Credentials, from: Id, to: Id| {
            Content::unwind(&d.search(who, from, Some(to)), from, to)
        };
        let parity = |d: &Content| {
            for p in &d.people {
                let who: Credentials = p.into();
                for from in (0..n).step_by(2) {
                    let tree = d.tree_for(who, from);
                    let full = d.search(who, from, None);
                    assert_eq!(tree.len(), full.len());
                    for to in 0..n {
                        assert_eq!(
                            Content::unwind_tree(&tree, from, to),
                            Content::unwind(&full, from, to),
                            "{} from {from} to {to}",
                            p.name
                        );
                    }
                }
                for to in 0..n {
                    assert_eq!(
                        d.path(who, p.home, to),
                        fresh(d, who, p.home, to),
                        "{} to {to}",
                        p.name
                    );
                }
            }
        };
        parity(&d);
        // Rights the rules cannot tell apart share one tree: a public room
        // as "job" grants nothing a jobless visitor lacks.
        let p = &d.people[0];
        assert_eq!(d.rooms[0].rule(), Entry::Public);
        let (visitor, clerk) = (
            Credentials {
                home: p.home,
                job: None,
            },
            Credentials {
                home: p.home,
                job: Some(0),
            },
        );
        let first = d.path(visitor, p.home, 0);
        let warm = d.route_stats();
        assert_eq!(d.path(clerk, p.home, 0), first);
        let shared = d.route_stats();
        assert_eq!(
            shared.searches, warm.searches,
            "matching rights reuse the tree"
        );
        assert_eq!(shared.queries, warm.queries + 1);
        // Find a commuter through a public room, and someone whose own
        // commute never touches it.
        let (via, walker) = d
            .people
            .iter()
            .find_map(|p| {
                let route = d.route_for(p.id, p.home, p.job)?;
                let via = route
                    .iter()
                    .copied()
                    .find(|&r| r != p.job && d.rooms[r].rule() == Entry::Public)?;
                Some((via, p.id))
            })
            .expect("someone commutes through a public room");
        let unrelated = d
            .people
            .iter()
            .find(|p| {
                p.id != walker
                    && p.home != via
                    && d.route_for(p.id, p.home, p.job)
                        .is_some_and(|r| !r.contains(&via))
            })
            .map(|p| (p.id, d.route_for(p.id, p.home, p.job)))
            .expect("someone commutes elsewhere");
        let (wh, wj) = (d.people[walker].home, d.people[walker].job);
        let before = d.route_for(walker, wh, wj);
        let was = d.rooms[via].entry;
        d.rooms[via].entry = Some(Entry::Closed);
        let after = d.route_for(walker, wh, wj);
        assert_ne!(before, after, "the closure changes the cached route");
        assert!(after.as_ref().is_none_or(|r| !r.contains(&via)));
        assert_eq!(
            d.route_answer(walker, wh, wj).err().is_some(),
            after.is_none()
        );
        let (o, route) = unrelated;
        let (oh, oj) = (d.people[o].home, d.people[o].job);
        assert_eq!(d.route_for(o, oh, oj), route, "an unrelated route is kept");
        assert!(d.route_stats().invalidations >= 1);
        parity(&d);
        // Reopen: the original route comes back.
        d.rooms[via].entry = was;
        assert_eq!(d.route_for(walker, wh, wj), before);

        // Repeated room queries, as departure and the planners make them.
        let pairs: Vec<(Id, Id, Id)> = d
            .people
            .iter()
            .flat_map(|p| (0..n).step_by(3).map(move |to| (p.id, p.home, to)))
            .collect();
        let time = |f: &dyn Fn(Credentials, Id, Id) -> Option<Vec<Id>>| {
            let t = std::time::Instant::now();
            for _ in 0..5 {
                for &(i, from, to) in &pairs {
                    std::hint::black_box(f((&d.people[i]).into(), from, to));
                }
            }
            t.elapsed()
        };
        let s0 = d.route_stats();
        let cached = time(&|w, a, b| d.path(w, a, b));
        let s1 = d.route_stats();
        let uncached = time(&|w, a, b| fresh(&d, w, a, b));
        eprintln!(
            "room route queries: {} x5 over {n} rooms, cached {cached:?} ({} searches, {} rooms expanded), fresh {uncached:?}",
            pairs.len(),
            s1.searches - s0.searches,
            s1.expanded - s0.expanded,
        );
    }

    /// Put resident `i` idle in `room` at the current minute.
    fn place(sim: &mut Sim, i: Id, room: Id) {
        let old = sim.get(i).room;
        sim.present[old].remove(&i);
        sim.present[room].insert(i);
        let end = sim.get(i).end;
        sim.s.clock.queue.remove(&(end, i));
        let now = sim.s.clock.now;
        let a = sim.edit(i);
        a.room = room;
        a.target = room;
        a.act = Wait;
        a.start = now;
        a.end = now;
        a.plan = None;
        sim.s.clock.queue.insert((now, i));
    }

    /// The last activity failure logged for resident `i`.
    fn last_failure(sim: &Sim, i: Id) -> Option<&Event> {
        sim.s
            .events
            .iter()
            .rev()
            .find(|e| e.actor == i && e.system == "activity" && e.kind == "failed")
    }

    /// A walk from the Lantern Bay working apron on the coast to an indoor
    /// room goes through the one access answer: every leg the scheduler
    /// starts is the answer's first step, the steps Preview draws are real
    /// links, and the walker arrives indoors.
    #[test]
    fn coast_to_indoors_walk_follows_the_access_answer() {
        let mut sim = Sim::new(42, VILLAGE);
        let apron = crate::tests::room(&sim.s.data, "bay-working-apron");
        let d = &sim.s.data;
        let (i, home) = d
            .people
            .iter()
            .filter(|p| p.machine.is_none() && !d.rooms[p.home].outdoor)
            .find_map(|p| {
                let path = d.route_for(p.id, apron, p.home)?;
                (path.len() >= 2).then_some((p.id, p.home))
            })
            .expect("someone can walk from the apron to an indoor home");
        place(&mut sim, i, apron);
        let access = sim
            .access(i, apron, home, Some(Wait))
            .expect("a permitted walk");
        assert_eq!(access.mode, Mode::Foot);
        assert_eq!(
            Some(access.path.clone()),
            sim.s.data.route_for(i, apron, home)
        );
        // Preview's drawn route is made only of real links.
        let planned = sim.planned_route(i, apron, home).expect("a planned route");
        assert_eq!(planned.last(), Some(&home));
        let mut at = apron;
        for &next in &planned {
            assert!(
                sim.s.data.adjacent(at, next) || sim.s.data.crossing_between(at, next).is_some(),
                "Preview step {at} -> {next} is not a link"
            );
            at = next;
        }
        for _ in 0..12 {
            let here = sim.get(i).room;
            if here == home {
                break;
            }
            let expected = sim
                .access(i, here, home, Some(Wait))
                .expect("still permitted")
                .next_room();
            send(&mut sim, i, home);
            assert_eq!(sim.get(i).act, Travel, "a permitted leg starts");
            assert_eq!(
                Some(sim.get(i).target),
                expected,
                "the leg is the answer's step"
            );
            let end = sim.get(i).end;
            sim.advance(end);
        }
        assert_eq!(sim.get(i).room, home);
        assert!(!sim.s.data.rooms[home].outdoor);
    }

    /// The surge closes the working apron: a walker heading onto it is
    /// refused at departure with the typed closure, logged with the same
    /// detail as ever, and stays put; its crew may still go. Private rooms
    /// and a locked door on the way give their own typed refusals.
    #[test]
    fn closures_and_private_rooms_refuse_with_a_typed_reason() {
        let mut sim = Sim::new(42, VILLAGE);
        let (apron, crew) = sim.close_apron_for_inspection();
        let gate = sim.s.data.rooms[apron].parent;
        let d = &sim.s.data;
        let walker = d
            .people
            .iter()
            .find(|p| {
                p.machine.is_none()
                    && !crew.contains(&p.id)
                    && d.route_for(p.id, gate, apron) == Some(vec![apron])
            })
            .expect("someone else may stand at the apron's gate")
            .id;
        let blocked = Blocked::ApronClosed { room: apron };
        assert_eq!(sim.access(walker, gate, apron, None).unwrap_err(), blocked);
        assert!(sim.access(crew[0], gate, apron, None).is_ok());
        place(&mut sim, walker, gate);
        send(&mut sim, walker, apron);
        assert_eq!((sim.get(walker).act, sim.get(walker).room), (Wait, gate));
        let e = last_failure(&sim, walker).expect("the refusal is logged");
        assert_eq!(e.detail, "the working apron is closed");
        assert!(
            matches!(e.payload, Payload::Access { to, blocked: b, .. } if to == apron && b == blocked)
        );
        assert!(
            blocked
                .describe(&sim.s.data, apron)
                .contains(&sim.s.data.rooms[apron].name)
        );

        // Someone else's bedroom is refused as such, by room.
        let [hall, bed, _, yard] = cottage(&sim.s.data);
        let d = &sim.s.data;
        let outsider = d.people.iter().find(|p| p.home != hall).unwrap().id;
        assert_eq!(
            d.route_answer(outsider, yard, bed),
            Err(Blocked::NoEntry { room: bed })
        );
        assert!(
            Blocked::NoEntry { room: bed }
                .describe(d, bed)
                .contains("someone else's home")
        );
    }

    #[test]
    fn locked_door_on_the_way_is_named() {
        let mut d = Sim::new(42, VILLAGE).s.data;
        let (person, home, job, via) = d
            .people
            .iter()
            .find_map(|p| {
                let route = d.route_for(p.id, p.home, p.job)?;
                let via = route
                    .iter()
                    .copied()
                    .find(|&r| r != p.job && d.rooms[r].rule() == Entry::Public)?;
                Some((p.id, p.home, p.job, via))
            })
            .expect("someone commutes through a public room");
        d.rooms[via].entry = Some(Entry::Closed);
        match d.route_answer(person, home, job) {
            Err(Blocked::NoEntry { room }) => assert!(!d.can_enter(person, room)),
            other => panic!("expected a named refusal, got {other:?}"),
        }
        assert_eq!(d.route_for(person, home, job), None);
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
