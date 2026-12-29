// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A save names what it is talking about. While the game runs, people,
//! things, places and errands are known by their place in the game's lists,
//! and those lists move whenever the island gains or loses something. A save
//! therefore carries the name of everything it counts, in the order it
//! counted them, and a load works out where each has got to since. Anything
//! this island no longer has drops out; nothing lands on a neighbour.
//!
//! Adding to the island: give a new thing a tag nobody else has
//! ([`crate::cargo::Item::tagged`]), a new resident or place a name nobody
//! else has, and put it anywhere in its list. Never reuse a retired name for
//! something else.

/// Where the entries of one saved list are in the same list today.
pub struct Map {
    /// For each saved position, today's position. `None` for the whole map
    /// means the save did not say, and positions are taken as they stand.
    to: Option<Vec<Option<usize>>>,
    len: usize,
}

impl Map {
    /// Nothing has moved: a list of this length, read as it stands.
    pub fn same(len: usize) -> Map {
        Map { to: None, len }
    }

    /// The saved list held these names, in this order. An empty name stands
    /// for something that never had one and is taken to be where it was.
    pub fn named<S: AsRef<str>>(saved: impl IntoIterator<Item = S>, len: usize, find: impl Fn(&str) -> Option<usize>) -> Map {
        let to = saved
            .into_iter()
            .enumerate()
            .map(|(i, name)| match name.as_ref() {
                "" => (i < len).then_some(i),
                name => find(name),
            })
            .collect();
        Map { to: Some(to), len }
    }

    /// Where each saved position has been sent, spelled out.
    pub fn placed(to: Vec<Option<usize>>, len: usize) -> Map {
        Map { to: Some(to), len }
    }

    /// Today's position of what the save had at `was`, if it is still here.
    pub fn get(&self, was: usize) -> Option<usize> {
        match &self.to {
            Some(to) => to.get(was).copied().flatten().filter(|&now| now < self.len),
            None => (was < self.len).then_some(was),
        }
    }

    /// How long the list is today.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// A per-thing list from the save, laid out as the list is today.
    pub fn carry<T: Clone>(&self, saved: &[T], blank: T) -> Vec<T> {
        let mut now = vec![blank; self.len];
        for (was, v) in saved.iter().enumerate() {
            if let Some(i) = self.get(was) {
                now[i] = v.clone();
            }
        }
        now
    }
}

/// Everything a save can point at, and where each has got to.
pub struct Remap {
    pub people: Map,
    pub items: Map,
    pub places: Map,
    pub errands: Map,
    pub holes: Map,
}

/// The island as saves knew it before they started naming things (versions
/// 1 to 4). These lists are history: they never change.
pub mod v4 {
    pub const PEOPLE: [&str; 8] = ["Maro", "Tove", "Ibuki", "Renn", "Halla", "Sorrel", "Bram", "Kaede"];
    pub const ITEMS: [&str; 15] = [
        "jetty-battery",
        "hull-paint",
        "relay-part",
        "jetty-tote",
        "net-float",
        "signal-lamp",
        "tarn-paddle",
        "dinner-tin",
        "spare-tin",
        "drive-belt",
        "lamp-room-greens",
        "depot-boards-a",
        "depot-boards-b",
        "ramsfold-boards-a",
        "ramsfold-boards-b",
    ];
    /// Each errand goes by the tag of the thing it is about.
    pub const ERRANDS: [&str; 7] = ["hull-paint", "relay-part", "net-float", "signal-lamp", "tarn-paddle", "drive-belt", "lamp-room-greens"];
}
