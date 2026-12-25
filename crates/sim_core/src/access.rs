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

    /// The name as it reads in a sentence: "the Cafe", "the Co-op shop",
    /// "the Lantern Beer Hall", but a home ("West 2") or a proper name
    /// ("Tern Lane") as it stands.
    pub fn spoken(&self) -> String {
        let name = self.name.as_str();
        if let Some(rest) = name.strip_prefix("The ") {
            return format!("the {rest}");
        }
        let last = name.rsplit(' ').next().unwrap_or(name);
        let common = !name.contains(' ')
            || last.starts_with(|c: char| c.is_lowercase())
            || matches!(last, "Hall" | "Hut" | "Counter");
        if self.private || !self.beds.is_empty() || !common {
            name.to_string()
        } else {
            format!("the {name}")
        }
    }
}

#[cfg(test)]
mod spoken_tests {
    use crate::*;

    #[test]
    fn a_shop_takes_an_article_and_a_home_does_not() {
        let sim = Sim::new(42, VILLAGE);
        let said = |name: &str| {
            let room = sim.s.data.rooms.iter().find(|r| r.name == name);
            room.map(|r| r.spoken())
        };
        assert_eq!(said("Cafe").as_deref(), Some("the Cafe"));
        assert_eq!(said("Co-op shop").as_deref(), Some("the Co-op shop"));
        for (name, spoken) in [
            ("Lantern Beer Hall", "the Lantern Beer Hall"),
            ("Kittiwake Weather Hut", "the Kittiwake Weather Hut"),
            ("Tern Lane", "Tern Lane"),
            ("The rise", "the rise"),
        ] {
            for r in sim.s.data.rooms.iter().filter(|r| r.name == name) {
                if !r.private && r.beds.is_empty() {
                    assert_eq!(r.spoken(), spoken);
                }
            }
        }
        for r in &sim.s.data.rooms {
            if r.private || !r.beds.is_empty() {
                assert_eq!(r.spoken(), r.name);
            }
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
    pub(super) fn route_answer(&self, person: Id, from: Id, to: Id) -> Result<Vec<Id>, Blocked> {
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
