// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What people know has been going on, and what they make of it.
//!
//! Whatever anybody does that is worth a mention (`of`) is known to them and
//! to whoever saw it. Everybody else only hears of it from somebody who
//! knows, face to face (`company`) or at home (`at_home`). Nobody knows a thing any other way.
//!
//! What the rover did is news like the rest. Somebody who has heard it did a
//! good turn has a wave for it when they next see it. Somebody who has heard
//! it knocks people over keeps further out of its way, until they hear better.

use super::*;
use crate::fishing::Stage;
use crate::hearing::hidden;

/// Something worth a mention.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Deed {
    /// Went off their feet.
    Fell,
    /// The rover had them off their feet.
    Knocked,
    /// The rover had a board off their house.
    Broken,
    /// The wind got their umbrella.
    Blown,
    /// Ran after something that had got away.
    Chased,
    /// Celebrated a goal.
    Celebrated,
    /// Carried something to where it was wanted.
    Brought,
    /// Landed a fish.
    Caught,
    /// Had one on, and it got off. It was enormous.
    Lost,
    /// Got the rover out of trouble with their own hands.
    Rescued,
    /// The rover did them a good turn.
    Helped,
    /// Saw the rover fly, and come down on its wheels (see `leaps`).
    Flew,
    /// Saw it come down on anything else.
    Flopped,
    /// Had their feet in hot water (see `sitting`).
    Soaked,
    /// Had a go on the swing (see `swing`).
    Swung,
    /// Put their boat back in the water (see `boats`).
    Launched,
    /// Come over the sound by boat (see `crossing`).
    Crossed,
    /// Been a long way from home to look at something (see `outings`).
    Viewed,
    /// Nailed on the last piece of something they had been making (see `makings`).
    Finished,
    /// Sat down at a table with whoever was there.
    Sat,
}

impl Deed {
    /// Good for a laugh afterwards.
    pub fn comic(self) -> bool {
        matches!(self, Deed::Fell | Deed::Blown | Deed::Chased | Deed::Lost | Deed::Flopped)
    }

    /// Only worth hearing from whoever did it.
    pub(crate) fn small(self) -> bool {
        matches!(self, Deed::Brought | Deed::Celebrated | Deed::Caught | Deed::Lost | Deed::Sat)
    }

    /// Worth telling even if it happened to somebody else.
    pub(crate) fn big(self) -> bool {
        matches!(self, Deed::Knocked | Deed::Broken | Deed::Rescued | Deed::Helped | Deed::Flew | Deed::Soaked | Deed::Viewed | Deed::Finished | Deed::Crossed)
    }

    /// What it says of the rover, if anything: for it, or against.
    fn of_rover(self) -> Option<bool> {
        match self {
            Deed::Helped => Some(true),
            Deed::Knocked | Deed::Broken => Some(false),
            _ => None,
        }
    }
}

/// One thing that happened.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct News {
    pub who: usize,
    pub deed: Deed,
    pub at: Vec3,
    /// Island seconds.
    pub when: f64,
}

/// Everything somebody has to tell.
#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Known {
    #[serde(deserialize_with = "crate::game::save::since::legible")]
    all: Vec<News>,
    /// What they are in the middle of, so that it is only news once.
    #[serde(deserialize_with = "crate::game::save::since::legible_one")]
    now: Option<Deed>,
    /// The rover has just done something for them.
    pub(super) thankful: bool,
    /// And they have not said so yet (`talk.rs`).
    #[serde(default)]
    pub(super) word: bool,
    /// The longest they have seen the rover fly, m.
    #[serde(default)]
    pub(super) flown: f32,
    /// Everybody they have ever stopped for a proper word with.
    #[serde(default)]
    words: Vec<Words>,
    /// They think well of the rover, and have not had the chance to show it.
    owes: bool,
}

/// How much two people have had to say to one another.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Words {
    with: usize,
    times: u32,
    /// Island seconds.
    last: f64,
}

/// How far off anybody sees what somebody else is up to, m.
const SIGHT: f32 = 22.0;
/// The same again from the same person is no news for this long, island seconds.
const AGAIN: f64 = 3.0 * 3600.0;
/// Older than this it is not worth bringing up, and then it is forgotten.
const STALE: f64 = 24.0 * 3600.0;
const FORGOTTEN: f64 = 72.0 * 3600.0;
/// As many words as this with somebody, and they are a friend.
const CLOSE: u32 = 4;
/// How much anybody keeps in their head.
const MOST: usize = 10;

impl Known {
    pub fn iter(&self) -> impl Iterator<Item = &News> {
        self.all.iter()
    }

    /// Whether they have just thanked the rover, once.
    pub(crate) fn take_word(&mut self) -> bool {
        std::mem::take(&mut self.word)
    }

    /// To the people there are since the game changed. Nobody talks of somebody who is not here.
    pub(crate) fn follow(&mut self, to: &crate::game::save::since::Moves) {
        self.all = self.all.iter().filter_map(|n| Some(News { who: to.person(n.who)?, ..*n })).collect();
        self.words = self.words.iter().filter_map(|w| Some(Words { with: to.person(w.with)?, ..*w })).collect();
        self.now = None;
    }

    pub(crate) fn had_word(&mut self, with: usize, clock: f64) {
        match self.words.iter_mut().find(|w| w.with == with) {
            Some(w) => (w.times, w.last) = (w.times + 1, clock),
            None => self.words.push(Words { with, times: 1, last: clock }),
        }
    }

    /// How many times they have had a proper word with this one.
    pub fn words(&self, with: usize) -> u32 {
        self.words.iter().find(|w| w.with == with).map_or(0, |w| w.times)
    }

    /// And when the last of them was, island seconds.
    pub fn last_word(&self, with: usize) -> Option<f64> {
        self.words.iter().find(|w| w.with == with).map(|w| w.last)
    }

    /// Who they have had the most to say to, once it is often enough to mean anything.
    pub fn closest(&self) -> Option<usize> {
        self.words.iter().filter(|w| w.times >= CLOSE).max_by_key(|w| w.times).map(|w| w.with)
    }

    /// Let them know of something (tools and tests, not play).
    pub fn put_about(&mut self, n: News) {
        self.learn(n);
    }

    fn has(&self, n: &News) -> bool {
        self.all.iter().any(|k| k == n)
    }

    /// Take it in. A thing already known is no news.
    pub(super) fn learn(&mut self, n: News) {
        if self.has(&n) {
            return;
        }
        if self.all.len() >= MOST {
            // The oldest goes, but never the last they heard of the rover.
            let last = self.of_rover();
            let old = (0..self.all.len()).filter(|&i| Some(self.all[i]) != last).min_by(|&a, &b| self.all[a].when.total_cmp(&self.all[b].when));
            if let Some(i) = old {
                self.all.remove(i);
            }
        }
        self.all.push(n);
        if self.of_rover() == Some(n) {
            self.owes = n.deed == Deed::Helped;
        }
    }

    /// The last thing they know of that the rover did to anybody.
    fn of_rover(&self) -> Option<News> {
        self.all.iter().filter(|n| n.deed.of_rover().is_some()).max_by(|a, b| a.when.total_cmp(&b.when)).copied()
    }

    /// Whether they think well of the rover, if they think anything of it.
    pub fn rover(&self) -> Option<bool> {
        self.of_rover().and_then(|n| n.deed.of_rover())
    }

    /// It is there in front of them: whether they had a wave saved up for it.
    pub(super) fn greets(&mut self) -> bool {
        std::mem::take(&mut self.owes)
    }
}

/// The freshest thing that the first of these could tell the second.
pub(super) fn tell(from: usize, a: &Resident, to: usize, b: &Resident, clock: f64) -> Option<News> {
    let worth = |n: &&News| n.who != to && clock - n.when < STALE && (n.who == from || !n.deed.small()) && !b.news.has(n);
    a.news.all.iter().filter(worth).max_by(|x, y| x.when.total_cmp(&y.when)).copied()
}

/// Somebody has come in. Under one roof, what one of them knows the rest soon do.
pub(super) fn at_home(people: &mut [Resident], i: usize, clock: f64) {
    let Some(house) = people[i].house else { return };
    for k in 0..people.len() {
        if k == i || people[k].outdoors() || people[k].house != Some(house) {
            continue;
        }
        for (from, to) in [(i, k), (k, i)] {
            for _ in 0..MOST {
                let Some(news) = tell(from, &people[from], to, &people[to], clock) else { break };
                people[to].news.learn(news);
            }
        }
    }
}

/// What anybody watching would say they are up to.
fn of(p: &Resident) -> Option<Deed> {
    match p.doing {
        Doing::Sprawled(_) | Doing::Rising(_) if p.body.is_some_and(|b| b.run_down()) => Some(Deed::Knocked),
        Doing::Sprawled(_) | Doing::Rising(_) => Some(Deed::Fell),
        Doing::Wrestling(_) => Some(Deed::Blown),
        Doing::Fumbling(_) | Doing::Chasing | Doing::Scooping(_) => Some(Deed::Chased),
        Doing::Cheering(_) if p.game.is_some() => Some(Deed::Celebrated),
        Doing::Setting(_) => Some(Deed::Brought),
        Doing::Righting(_) | Doing::Pushing(_) => Some(Deed::Rescued),
        Doing::At(Act::Soak) if p.crouch > 0.9 => Some(Deed::Soaked),
        Doing::Swinging if p.body.is_some() => Some(Deed::Swung),
        Doing::At(Act::View) if p.crouch > 0.9 => Some(Deed::Viewed),
        Doing::At(Act::Table) if p.crouch > 0.9 => Some(Deed::Sat),
        Doing::Boating => match p.rod?.stage {
            Stage::Landing => Some(Deed::Caught),
            Stage::Lost => Some(Deed::Lost),
            _ => None,
        },
        _ => None,
    }
}

/// Somebody has done a thing that can be seen from all along the shore.
pub(crate) fn told(people: &mut [Resident], world: &World, who: usize, deed: Deed, at: Vec3, clock: f64) {
    let news = News { who, deed, at, when: clock };
    for (i, p) in people.iter_mut().enumerate() {
        if i == who || p.outdoors() && p.pos.distance(at) < 4.0 * SIGHT && !hidden(world, p.face_at(), at + Vec3::Y * 1.5) {
            p.news.learn(news);
        }
    }
}

/// The rover has left the ground, and these saw how that went.
pub(crate) fn flew(people: &mut [Resident], saw: &[usize], deed: Deed, at: Vec3, clock: f64) {
    let Some(&who) = saw.first() else { return };
    for &i in saw {
        let p = &mut people[i];
        // Whatever they are making a fuss about, it is not a goal.
        p.news.now = of(p);
        // A morning of it is one thing to tell.
        p.news.all.retain(|n| n.deed != deed || clock - n.when >= AGAIN);
        p.news.learn(News { who, deed, at, when: clock });
    }
}

/// The rover has had a board off somebody's house. Whoever is in hears it, and
/// whoever is out and looking sees it.
pub(crate) fn broken(people: &mut [Resident], world: &World, house: usize, at: Vec3, clock: f64) {
    let Some(who) = people.iter().position(|p| p.house == Some(house) && !p.young) else { return };
    let news = News { who, deed: Deed::Broken, at, when: clock };
    for p in people {
        let heard = !p.outdoors() && p.house == Some(house);
        // A little towards them, or the wall it was on would be in the way.
        let near = at + (p.face_at() - at).normalize_or_zero() * 0.3;
        if !(heard || p.outdoors() && p.pos.distance(at) < SIGHT && !hidden(world, p.face_at(), near)) {
            continue;
        }
        // Three boards in one go is the one thing to tell.
        match p.news.all.iter_mut().find(|n| n.who == who && n.deed == Deed::Broken && clock - n.when < AGAIN) {
            Some(old) => old.when = clock,
            None => p.news.learn(news),
        }
    }
}

/// Let everybody who can see it know what has just begun.
pub(super) fn spread(people: &mut [Resident], world: &World, clock: f64) {
    for i in 0..people.len() {
        let p = &mut people[i];
        if p.news.all.iter().any(|n| clock - n.when >= FORGOTTEN) {
            p.news.all.retain(|n| clock - n.when < FORGOTTEN);
            p.news.owes &= p.news.rover() == Some(true);
        }
        let deed = of(p);
        let begun = if deed != p.news.now { deed } else { None };
        p.news.now = deed;
        let thankful = std::mem::take(&mut p.news.thankful);
        let at = p.pos;
        for deed in [begun, thankful.then_some(Deed::Helped)].into_iter().flatten() {
            if people[i].news.all.iter().any(|n| n.who == i && n.deed == deed && clock - n.when < AGAIN) {
                continue;
            }
            let news = News { who: i, deed, at, when: clock };
            for (k, q) in people.iter_mut().enumerate() {
                if k == i || q.outdoors() && q.pos.distance(at) < SIGHT && !hidden(world, q.face_at(), at + Vec3::Y) {
                    q.news.learn(news);
                }
            }
            // They have thanked it already.
            if deed == Deed::Helped {
                people[i].news.owes = false;
            }
        }
    }
}
