//! The coarse half of route planning, shared: one breadth-first tree over the
//! room graph per starting room and *effective* entry rights, reused by every
//! query and every resident whose rights admit exactly the same rooms.
//!
//! Before this cache every `route_for` (dozens per decision, from providers
//! asking "can I get there?") rebuilt the portal lists and searched the whole
//! graph. Now a query is a lookup plus a back-link walk, and the search runs
//! once per (origin, rights) until the graph changes.
//!
//! Rights are normalised before they become a key, so residents share trees
//! only when the rules of entry cannot tell them apart: a home that is not a
//! household room grants nothing, and a job that is not a staff room grants
//! nothing. Two residents of one cottage with public jobs share every tree;
//! the harbourmaster and a visitor never do.
//!
//! Invalidation is by change, not by clock: each lookup compares the room
//! graph's signature (every room's parent link and rule of entry) with the one
//! the trees were built on, and a change drops all trees. The comparison is a
//! tight pass over a compact array, far cheaper than one search, and it holds
//! even for code and tests that edit `Content::rooms` directly. Travellers
//! keep their own plans; nothing here touches an agent.
//!
//! A room's building (which decides which private rooms share a household)
//! is not in the signature: it is fixed by content and never edited at run
//! time; rebuilding the index on a content change starts a fresh cache.
//!
//! Results are identical to a fresh search (the tree is the same deterministic
//! room-order BFS, run to completion rather than stopped at the goal, which
//! does not change any back-link on the way to the goal), so caching cannot
//! change the simulation. Not shared: open-ground choice, closures and
//! pacing, which depend on weather, load and the minute (`journey.rs`,
//! `walk/open_ground.rs`).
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

/// A finished search from one room: each room's back-link, `NONE` if unreached.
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
            let sig = signature(&self.rooms);
            if sig.len() != t.signature.len() || !sig.eq(t.signature.iter().copied()) {
                if !t.by.is_empty() {
                    cache.invalidations.fetch_add(1, Relaxed);
                }
                t.by.clear();
                t.signature = signature(&self.rooms).collect();
            }
            if let Some(tree) = t.by.get(&(from, admit)) {
                return tree.clone();
            }
        }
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
        // Another thread may have changed nothing but raced us here; either
        // copy is the same tree. Insert only on the graph we searched.
        if signature(&self.rooms).eq(t.signature.iter().copied()) {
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

    /// Whether `to` is in the tree.
    pub(super) fn reaches(tree: &[u32], to: Id) -> bool {
        tree.get(to).is_some_and(|&v| v != NONE)
    }

    pub fn route_stats(&self) -> RouteStats {
        self.index.routes.stats()
    }
}
