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


    /// The shared tree from `from` for these rights (see `access/cache.rs`).
    fn tree_for(&self, who: Credentials, from: Id) -> cache::Tree {
        self.tree(from, self.admit_key(who.home, who.job))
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
