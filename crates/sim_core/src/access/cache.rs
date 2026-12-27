//! Find routes between rooms without searching from scratch every time.
//!
//! From one starting room, search all rooms the resident can enter. Save the
//! way back from each room. Residents with the same access can share the
//! result, but a visitor can't borrow a staff member's route.
//!
//! Once per advance or standalone query, compare parents and entry rules with the
//! ones from the last search. If either changed, discard the saved routes.
//! This also catches direct room edits in tests. A room's building is fixed
//! while the game runs; reloading the content starts with an empty cache.
//!
//! Searching every reachable room keeps the same route as stopping at the
//! destination: both visit rooms in the same order. This cache doesn't change
//! trips already underway or decide outdoor routes, closures, or travel time.
use super::*;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering::Relaxed},
};

/// Trees kept before the cache starts over. Each is 4 bytes a room.
const MAX_TREES: usize = 4096;
const NONE: u32 = u32::MAX;

/// Who a search admits: the rules of entry for one set of rights, or every
/// room (used to name the room that refuses someone).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(super) enum Admit {
    Rules { home: u32, job: u32 },
    Open,
}

/// Each room points to the previous room on its route. `NONE` means unreachable.
pub(super) type Tree = Arc<Vec<u32>>;

#[derive(Default)]
struct Trees {
    /// Each room's parent and rule of entry when these trees were built.
    signature: Vec<u64>,
    by: BTreeMap<(Id, Admit), Tree>,
}

/// Counters for benchmarking: how many queries were answered, how many ran a
/// search, and how many rooms those searches expanded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RouteStats {
    pub queries: u64,
    pub searches: u64,
    pub expanded: u64,
    pub invalidations: u64,
}

#[derive(Default)]
pub struct RouteCache {
    trees: Mutex<Trees>,
    fixed_rooms: bool,
    queries: AtomicU64,
    searches: AtomicU64,
    expanded: AtomicU64,
    invalidations: AtomicU64,
}

impl Clone for RouteCache {
    /// A copy starts cold: trees are cheap to rebuild and a clone (a Preview
    /// snapshot, a forked scenario) may edit its rooms independently.
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl std::fmt::Debug for RouteCache {
    /// Constant: snapshots are compared by their debug text, and a cache's
    /// warmth is not part of the world.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RouteCache")
    }
}

impl RouteCache {
    fn validate(&self, rooms: &[Room], trees: &mut Trees) {
        let sig = signature(rooms);
        if sig.len() != trees.signature.len() || !sig.eq(trees.signature.iter().copied()) {
            if !trees.by.is_empty() {
                self.invalidations.fetch_add(1, Relaxed);
            }
            trees.by.clear();
            trees.signature = signature(rooms).collect();
        }
    }

    pub fn stats(&self) -> RouteStats {
        RouteStats {
            queries: self.queries.load(Relaxed),
            searches: self.searches.load(Relaxed),
            expanded: self.expanded.load(Relaxed),
            invalidations: self.invalidations.load(Relaxed),
        }
    }
}

fn signature(rooms: &[Room]) -> impl ExactSizeIterator<Item = u64> + '_ {
    rooms.iter().map(|r| {
        let rule = match r.rule() {
            Entry::Public => 0u64,
            Entry::Household => 1,
            Entry::Staff => 2,
            Entry::Closed => 3,
        };
        ((r.parent as u64) << 2) | rule
    })
}

impl Content {
    // Advance has exclusive access and never edits room connections or
    // entry rules. Validate before sharing routes among its worker threads.
    pub(crate) fn begin_room_queries(&mut self) {
        let cache = &mut self.index.routes;
        {
            let mut trees = cache.trees.lock().unwrap_or_else(|e| e.into_inner());
            cache.validate(&self.rooms, &mut trees);
        }
        cache.fixed_rooms = true;
    }

    pub(crate) fn end_room_queries(&mut self) {
        let cache = &mut self.index.routes;
        cache.fixed_rooms = false;
        debug_assert!(signature(&self.rooms).eq(
            cache.trees.get_mut().unwrap_or_else(|e| e.into_inner()).signature.iter().copied()
        ));
    }


    /// The key for a resident's rights: only what the rules of entry can see.
    pub(super) fn admit_key(&self, home: Id, job: Option<Id>) -> Admit {
        let rule = |r: Id| self.rooms.get(r).map(Room::rule);
        let home = if rule(home) == Some(Entry::Household) {
            home as u32
        } else {
            NONE
        };
        let job = match job {
            Some(j) if rule(j) == Some(Entry::Staff) => j as u32,
            _ => NONE,
        };
        Admit::Rules { home, job }
    }

    /// The finished search from `from` for `admit`, from the cache or fresh.
    pub(super) fn tree(&self, from: Id, admit: Admit) -> Tree {
        let cache = &self.index.routes;
        cache.queries.fetch_add(1, Relaxed);
        {
            let mut t = cache.trees.lock().unwrap_or_else(|e| e.into_inner());
            if !cache.fixed_rooms {
                cache.validate(&self.rooms, &mut t);
            }
            if let Some(tree) = t.by.get(&(from, admit)) {
                return tree.clone();
            }
        }
        // Search without holding the cache lock so other workers can use it.
        let (tree, expanded) = match admit {
            Admit::Rules { home, job } => {
                let who = Credentials {
                    home: home as Id,
                    job: (job != NONE).then_some(job as Id),
                };
                self.search_full(from, |room| self.admits(who, room))
            }
            Admit::Open => self.search_full(from, |_| true),
        };
        cache.searches.fetch_add(1, Relaxed);
        cache.expanded.fetch_add(expanded, Relaxed);
        let tree = Arc::new(tree);
        let mut t = cache.trees.lock().unwrap_or_else(|e| e.into_inner());
        // Two workers may build the same result. That's fine, but don't
        // save it if the room layout changed while we were searching.
        if cache.fixed_rooms || signature(&self.rooms).eq(t.signature.iter().copied()) {
            if t.by.len() >= MAX_TREES {
                t.by.clear();
            }
            t.by.insert((from, admit), tree.clone());
        }
        tree
    }

    /// Room-order BFS from `from` to every admitted room, as compact links,
    /// and how many rooms it expanded.
    fn search_full(&self, from: Id, admit: impl Fn(Id) -> bool) -> (Vec<u32>, u64) {
        let prev = self.search_by(from, None, admit);
        let expanded = prev.iter().filter(|p| p.is_some()).count() as u64;
        let tree = prev
            .into_iter()
            .map(|p| p.map_or(NONE, |v| v as u32))
            .collect();
        (tree, expanded)
    }

    /// Walk a cached tree's back-links from `to` to `from`, without `from`.
    pub(super) fn unwind_tree(tree: &[u32], from: Id, to: Id) -> Option<Vec<Id>> {
        let mut result = vec![];
        let mut cursor = to;
        if *tree.get(cursor)? == NONE {
            return None;
        }
        for _ in 0..tree.len() {
            if cursor == from {
                result.reverse();
                return Some(result);
            }
            result.push(cursor);
            cursor = match tree[cursor] {
                NONE => return None,
                v => v as Id,
            };
        }
        None
    }

    pub(super) fn reaches(tree: &[u32], to: Id) -> bool {
        tree.get(to).is_some_and(|&v| v != NONE)
    }

    pub fn route_stats(&self) -> RouteStats {
        self.index.routes.stats()
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn room_edits_are_seen_on_both_sides_of_an_advance() {
        let mut sim = Sim::new(42, VILLAGE);
        let data = &mut sim.s.data;
        let to = data.rooms.iter().position(|r| r.name == "Cafe").unwrap();
        let from = data.rooms[to].parent;
        let route = |d: &Content| d.route_for(0, from, to);
        assert_eq!(route(data), Some(vec![to]));

        let original = data.rooms[to].entry;
        data.rooms[to].entry = Some(Entry::Closed);
        data.begin_room_queries();
        assert_eq!(route(data), None);
        let searches = data.route_stats().searches;
        assert_eq!(route(data), None);
        assert_eq!(data.route_stats().searches, searches);
        data.end_room_queries();

        data.rooms[to].entry = original;
        assert_eq!(route(data), Some(vec![to]));
    }
}
