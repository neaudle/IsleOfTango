// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What people know of the useful things lying about: where they last saw one,
//! and where they looked and there was none. They see for themselves, or somebody
//! tells them (`company`, and `news::at_home`), and nobody knows any other way.
//! So a thing can be gone when they get there.
//!
//! Who goes out looking, and what for, is `gleaning.rs`.

use super::news::{Deed, News};
use super::*;
use crate::hearing::hidden;

/// How far off anybody sees what is lying about, m.
pub const SIGHT: f32 = 20.0;
/// And how near they have to be to see that it no longer is.
const BARE: f32 = 12.0;
/// Moved less than this, it is still where it was, m.
const STIRRED: f32 = 1.0;
/// Nobody remembers it for longer, island seconds.
const FORGOTTEN: f64 = 48.0 * 3600.0;
/// How many things anybody keeps in their head.
const MOST: usize = 12;

/// The last they know of one thing.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Sighting {
    pub item: usize,
    pub at: Vec3,
    /// Island seconds.
    pub when: f64,
    /// It was there. Otherwise that is where it had been.
    pub there: bool,
}

/// How much somebody could do with one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Want {
    #[default]
    None,
    /// Before long. They will take a word about it, and give one.
    Soon,
    /// They are out for one, or have none left. What they know of they keep to themselves.
    Now,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Finds {
    all: Vec<Sighting>,
    /// Which stretches of the shore they have looked along, and after which high water.
    looked: Vec<(usize, i64)>,
    pub want: Want,
}

impl Finds {
    /// Everything they believe is lying somewhere.
    pub fn there(&self) -> impl Iterator<Item = &Sighting> {
        self.all.iter().filter(|s| s.there)
    }

    /// Take it in, unless they know better already.
    pub fn learn(&mut self, s: Sighting) {
        if let Some(old) = self.all.iter_mut().find(|o| o.item == s.item) {
            if old.when < s.when {
                *old = s;
            }
            return;
        }
        if self.all.len() >= MOST {
            let oldest = (0..MOST).min_by(|&a, &b| self.all[a].when.total_cmp(&self.all[b].when)).unwrap_or(0);
            self.all.remove(oldest);
        }
        self.all.push(s);
    }

    /// The sea has not been up since they looked along here.
    pub(crate) fn has_looked(&self, beach: usize, tide: i64) -> bool {
        self.looked.iter().any(|&(b, t)| b == beach && t >= tide)
    }

    pub(crate) fn look_along(&mut self, beach: usize, tide: i64) {
        self.looked.retain(|&(b, t)| b != beach && t >= tide);
        self.looked.push((beach, tide));
    }
}

/// Everybody who is out looks about them. `lying` is what is there to be seen.
pub(crate) fn look_about(people: &mut [Resident], world: &World, lying: &[(usize, Vec3)], clock: f64) {
    for p in people.iter_mut().filter(|p| p.outdoors() && p.body.is_none()) {
        let eye = p.face_at();
        let known = &mut p.finds;
        known.all.retain(|s| clock - s.when < FORGOTTEN);
        for &(item, at) in lying {
            if at.distance_squared(eye) > SIGHT * SIGHT {
                continue;
            }
            // Something they know is there takes no finding.
            let same = |s: &Sighting| s.item == item && s.there && s.at.distance(at) < STIRRED;
            if known.all.iter().any(same) || !hidden(world, eye, at + Vec3::Y * 0.15) {
                known.learn(Sighting { item, at, when: clock, there: true });
            }
        }
        for s in known.all.iter_mut().filter(|s| s.there && s.at.distance_squared(eye) < BARE * BARE) {
            let still = lying.iter().any(|&(item, at)| item == s.item && at.distance(s.at) < STIRRED);
            if !still && !hidden(world, eye, s.at + Vec3::Y * 0.15) {
                (s.there, s.when) = (false, clock);
            }
        }
    }
}

/// Something the first of these could point out to the second, who wants one
/// and does not know where there is any.
pub(super) fn tip(from: usize, a: &Resident, b: &Resident) -> Option<News> {
    if b.finds.want == Want::None || a.finds.want == Want::Now || b.finds.there().next().is_some() {
        return None;
    }
    let fresh = |s: &&Sighting| !b.finds.all.iter().any(|o| o.item == s.item && o.when >= s.when);
    let gap = |s: &Sighting| s.at.distance(b.pos);
    let s = a.finds.there().filter(fresh).min_by(|x, y| gap(x).total_cmp(&gap(y)))?;
    Some(News { who: from, deed: Deed::Spotted, at: s.at, when: s.when })
}

/// They have been told where.
pub(super) fn heard(people: &mut [Resident], from: usize, to: usize, word: News) {
    let meant = people[from].finds.there().find(|s| s.at.distance(word.at) < STIRRED).copied();
    if let Some(s) = meant {
        people[to].finds.learn(s);
    }
}

/// Under one roof, where one of them has been the others know of.
pub(super) fn share(people: &mut [Resident], from: usize, to: usize) {
    let Finds { all, looked, .. } = people[from].finds.clone();
    let known = &mut people[to].finds;
    for s in all {
        known.learn(s);
    }
    for (beach, tide) in looked {
        if !known.has_looked(beach, tide) {
            known.look_along(beach, tide);
        }
    }
}

/// Stood looking along the shore, one way and then the other.
pub(super) fn scan(p: &mut Resident, clock: f64) {
    if p.gaze.is_some() || p.talk.is_some() {
        return;
    }
    let t = (clock / crate::game::TIME_RATE) as f32;
    // A good look each way, not a steady sweep.
    let to = p.heading + 1.1 * (3.0 * (t * 1.3 + p.door.x).sin()).tanh();
    p.gaze = Some(p.pos + Vec3::new(to.sin(), 0.0, -to.cos()) * 11.0);
}
