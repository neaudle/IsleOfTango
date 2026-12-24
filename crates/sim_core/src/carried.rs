//! A bowl carried to someone who went without.
//!
//! A meal at a communal table is routine. This is the deviation: a diner who
//! has just eaten thinks of someone who has not, takes one more bowl from the
//! pot and walks it over. The one they think of is someone true to the
//! moment: a housemate or friend laid up with a cold, one kept at their work
//! through the meal, or the fisher whose catch is in the pot and who has not
//! tasted it. The bowl is a real serving off a real pot (the counter's stock
//! and the pot both lose it), the walk is a real walk, and the one it is for
//! eats it where they stand, from a named cook, and can say so to the cook
//! later like any other diner.
//!
//! The observer can start the same errand with a whisper (`whisper.rs`,
//! `Nudge::Feed`): a resident with no meal in hand goes to the nearest table
//! with a pot on it first.
//!
//! Each errand is kept as a [`Run`] in `Kitchens::runs`, with what came of it
//! in plain sentences and the words that were said.
use super::*;
use crate::dialogue::Line;
use crate::kitchen::{Bowl, Pot, dish_name, serving};

/// The provider name a carrying plan has on its reason.
pub const CARRY: &str = "a bowl carried";
/// A bowl not handed over in this long has gone cold.
const GOES_COLD: Minute = 100;
/// How many times the carrier goes looking before giving up.
const TRIES: u8 = 2;
/// How many errands the island remembers.
const KEPT: usize = 80;
/// Hunger from which a bowl brought over is welcome.
pub(crate) const WANTS: i32 = 200;
/// Hunger of someone who has worked through a meal.
const MISSED_A_MEAL: i32 = 225;
/// How long someone has been at their work before it counts as working
/// through a meal.
const KEPT_AT_IT: Minute = 40;
/// The quiet between two unasked bowls carried to people at work,
/// island-wide. Closer together and a kindness becomes a delivery round.
const APART: Minute = 150;
/// The furthest anyone carries a bowl unasked, in minutes of walking.
const FAR: Minute = 40;

/// Why the carrier thought of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// Laid up with a cold.
    Ill,
    /// Kept at their work through the meal.
    AtWork,
    /// Their own catch is in the pot and they have not tasted it.
    OwnCatch,
    /// The observer whispered it.
    Asked,
    /// They gave up a bowl of their own for the carrier a few days ago
    /// (`last_bowl.rs`).
    Owed,
}

/// How an errand ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    /// Handed over and eaten.
    Given,
    /// Handed over to someone who had eaten by then, and kept for later.
    Later,
    /// The carrier could not find them and kept the bowl.
    Missed,
    /// Never set out; the bowl went cold.
    Cold,
    /// There was nothing on the table to take.
    Bare,
}

/// What a resident on the errand is holding to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Carry {
    pub serial: u32,
    pub to: Id,
    pub counter: Id,
    pub why: Why,
    pub at: Minute,
    /// When the bowl was taken; until then the carrier is on the way to the table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took: Option<Minute>,
    #[serde(default)]
    pub pot: u32,
    #[serde(default)]
    pub cook: Id,
    #[serde(default)]
    pub dish: Id,
    /// The event in which the bowl was taken, or the thought arrived.
    #[serde(default)]
    pub event: u64,
    #[serde(default)]
    pub tries: u8,
    #[serde(default)]
    pub waits: u8,
    /// The whisper that began it, if one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whisper: Option<u32>,
}

/// One errand and what came of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub serial: u32,
    pub at: Minute,
    pub who: Id,
    pub to: Id,
    pub counter: Id,
    pub why: Why,
    #[serde(default)]
    pub whispered: bool,
    /// The pot, its cook and the dish, once a bowl was taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bowl: Option<(u32, Id, Id)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<(Minute, End)>,
    /// The event that tells it best so far.
    #[serde(default)]
    pub event: u64,
    /// What happened, in order, in plain sentences.
    #[serde(default)]
    pub steps: Vec<(Minute, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Line>,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// What one serving carried away is called: a bowl, a piece, a plate, or a
/// helping of a dish whose name already says what it is served in.
pub(crate) fn unit_of(d: &Content, dish: Id) -> &'static str {
    let name = dish_name(d, dish);
    if ["bowl", "platter", "toast", "plate"].iter().any(|w| name.contains(w)) {
        "helping"
    } else if name.contains("pilaf") {
        "plate"
    } else {
        serving(&d.items[dish].key)
    }
}

fn meal_at(now: Minute) -> &'static str {
    match now % 1440 / 60 {
        4..=10 => "breakfast",
        11..=15 => "lunch",
        _ => "supper",
    }
}

impl Plan {
    pub fn is_carry(&self) -> bool {
        self.act == Act::Talk && self.why.as_ref().is_some_and(|why| why.provider == CARRY)
    }
}

impl Sim {
    /// Every bowl errand still remembered, oldest first.
    pub fn bowl_runs(&self) -> &VecDeque<Run> {
        &self.s.kitchen.runs
    }

    fn run_mut(&mut self, serial: u32) -> Option<&mut Run> {
        self.s.kitchen.runs.iter_mut().rev().find(|r| r.serial == serial)
    }

    fn run_step(&mut self, serial: u32, text: String) {
        let now = self.s.clock.now;
        if let Some(run) = self.run_mut(serial) {
            run.steps.push((now, text));
        }
    }

    fn at_odds(&self, i: Id, j: Id) -> bool {
        [(i, j), (j, i)].iter().any(|&(x, y)| {
            self.get(x)
                .bonds
                .get(&y)
                .is_some_and(|b| b.feud.is_some() || b.rift.is_some())
        })
    }

    /// Whether a bowl brought to `j` by `i` now would be welcome.
    pub(crate) fn could_use_a_bowl(&self, i: Id, j: Id) -> bool {
        self.bowl_welcome(i, j, WANTS)
    }

    /// The same, for someone at least this hungry.
    fn bowl_welcome(&self, i: Id, j: Id, wants: i32) -> bool {
        let now = self.s.clock.now;
        let b = self.get(j);
        i != j
            && self.within_reach(i, j)
            && self.s.data.people[j].machine.is_none()
            && b.hunger >= wants
            && !matches!(b.act, Sleep | Travel | Eat)
            && b.carrying.is_none()
            && !self.at_odds(i, j)
            && !self
                .s
                .kitchen
                .runs
                .iter()
                .any(|r| r.to == j && (r.end.is_none() || now < r.at + 12 * 60))
    }

    /// A pot with something in it that `i` could walk to now, nearest first:
    /// the pot's serial, its room and the walk.
    pub(crate) fn pot_within_reach(&self, i: Id) -> Option<(u32, Id, Minute)> {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let here = self.get(i).room;
        self.s
            .kitchen
            .pots
            .iter()
            .filter(|p| {
                p.done.is_none()
                    && p.ready <= now
                    && self.bowl_free_for(p, i)
                    && self.s.stock[p.counter] > 0
            })
            .filter_map(|p| {
                let room = d.objects[p.counter].room;
                if d.district(room) != d.district(here) {
                    return None;
                }
                let walk = if room == here {
                    0
                } else {
                    self.walk_estimate(i, here, room)?
                };
                Some((p.serial, room, walk))
            })
            .min_by_key(|&(serial, _, walk)| (walk, serial))
    }

    /// Who a diner who has just had a bowl from `pot` might think of.
    fn absent_one(&self, i: Id, pot: &Pot) -> Option<(Id, Why)> {
        let now = self.s.clock.now;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let mut known: Vec<Id> = a.bonds.keys().copied().collect();
        for share in &pot.from {
            if !known.contains(&share.who) {
                known.push(share.who);
            }
        }
        known
            .into_iter()
            .filter(|&j| {
                // A bowl owed is brought once the kindness is a few hours old,
                // and to someone only peckish too.
                self.could_use_a_bowl(i, j)
                    || self
                        .owed_bowl(i, j)
                        .is_some_and(|(_, at)| now >= at + 180 && self.bowl_welcome(i, j, 130))
            })
            .filter_map(|j| {
                let b = self.get(j);
                let q = &self.s.data.people[j];
                let bond = a.bonds.get(&j);
                let trust = bond.map_or(0, |x| x.trust);
                let owed = self.owed_bowl(i, j).is_some_and(|(_, at)| now >= at + 180);
                let close = owed
                    || q.home == p.home
                    || p.friend == j
                    || bond.is_some_and(|x| x.friends.is_some() || x.owed > 0 || x.trust >= 7);
                let why = if pot.from.iter().any(|s| s.who == j) && !pot.eaters.contains(&j) {
                    Why::OwnCatch
                } else if owed {
                    Why::Owed
                } else if !close {
                    return None;
                } else if b.ill_until > now {
                    Why::Ill
                } else if b.act == Work
                    && b.hunger >= MISSED_A_MEAL
                    && now >= b.start + KEPT_AT_IT
                    && self
                        .s
                        .kitchen
                        .runs
                        .iter()
                        .filter(|r| r.why == Why::AtWork && !r.whispered && now < r.at + APART)
                        .count()
                        == 0
                {
                    Why::AtWork
                } else {
                    return None;
                };
                if !self.can_interrupt_routine(j) {
                    return None;
                }
                let walk = if b.room == a.room {
                    0
                } else {
                    self.walk_estimate(i, a.room, b.room).filter(|&w| w <= FAR)?
                };
                let weight = match why {
                    Why::OwnCatch => 150,
                    Why::Owed => 140,
                    Why::Ill => 120,
                    _ => 0,
                };
                Some((b.hunger + weight + trust * 3 - walk as i32, j, why))
            })
            .max_by_key(|&(score, j, _)| (score, std::cmp::Reverse(j)))
            .map(|(_, j, why)| (j, why))
    }

    /// One serving off the pot and off the counter, into the carrier's hands.
    fn take_for_another(&mut self, serial: u32) -> Option<Pot> {
        let now = self.s.clock.now;
        let counter = self.s.kitchen.pot(serial)?.counter;
        if self.s.stock[counter] == 0 {
            return None;
        }
        self.take_serving(counter);
        self.s.stats.item_taken += 1;
        self.s.kitchen.tally_mut(counter).bowls[0] += 1;
        let pot = self.s.kitchen.pots.iter_mut().rev().find(|p| p.serial == serial)?;
        pot.left = pot.left.saturating_sub(1);
        if pot.left == 0 {
            pot.done = Some(now);
        }
        Some(pot.clone())
    }

    fn whose(&self, carrier: Id, pot_cook: Id) -> String {
        if pot_cook == carrier {
            "their own".into()
        } else {
            format!("{}'s", self.name(pot_cook))
        }
    }

    /// The carrier's reason, as the end of "... for Bea Orr, who ...".
    fn carry_reason(&self, why: Why, to: Id, pot: &Pot) -> String {
        let d = &self.s.data;
        match why {
            Why::Ill => "is laid up with a cold".into(),
            Why::AtWork => format!(
                "was still at work at {} and had not stopped for {}",
                d.rooms[self.get(to).room].name,
                meal_at(self.s.clock.now)
            ),
            Why::OwnCatch => {
                let stuff = pot
                    .from
                    .iter()
                    .find(|s| s.who == to)
                    .map_or("catch", |s| d.resources[s.resource].name.as_str());
                format!("brought in the {stuff} it was made with and had not had any")
            }
            Why::Asked => "had gone a long time without a meal".into(),
            Why::Owed => format!(
                "had given up a {} for them {}",
                unit_of(d, pot.dish),
                self.owed_bowl_ago(to)
            ),
        }
    }

    /// When the one now carrying a bowl to `to` was given theirs, in words.
    /// Read while the errand is being decided, so the carrier is whoever
    /// `to` gave a bowl to most recently.
    fn owed_bowl_ago(&self, to: Id) -> String {
        let now = self.s.clock.now;
        self.last_bowls()
            .iter()
            .rev()
            .find(|o| o.giver == to && o.repaid.is_none())
            .map_or("the other day".to_string(), |o| crate::last_bowl::days_ago(now, o.at))
    }

    /// A diner has just had a bowl at `counter`. Now and then they think of
    /// someone who has not eaten, and take one more to carry over.
    pub(super) fn think_of_absent(&mut self, i: Id, counter: Id) {
        let now = self.s.clock.now;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let Some(bowl) = a.bowl.filter(|b| b.at == now) else {
            return;
        };
        if p.machine.is_some()
            || p.is_tourist()
            || p.age < 16
            || a.ill_until > now
            || a.whisper.is_some()
            || a.carrying.is_some()
            || a.fatigue >= 800
            || !(6..21).contains(&(now % 1440 / 60))
            || self.active_resident(i).is_none()
            || self.s.kitchen.runs.iter().any(|r| r.who == i && now < r.at + 20 * 60)
        {
            return;
        }
        let Some(pot) = self.s.kitchen.pot(bowl.pot).cloned() else {
            return;
        };
        // Nobody empties the table for someone who is not there.
        if pot.left < 2 || pot.ready > now || self.s.stock[counter] < 4 {
            return;
        }
        let Some((to, why)) = self.absent_one(i, &pot) else {
            return;
        };
        let trust = a.bonds.get(&to).map_or(0, |b| b.trust);
        let roll = (draw(self.s.seed, i * 197 + to, now + 31) % 100) as i32;
        if roll >= 45 + p.community / 2 + trust + if why == Why::Owed { 40 } else { 0 } {
            return;
        }
        let Some(pot) = self.take_for_another(pot.serial) else {
            return;
        };
        let serial = self.s.kitchen.next_run;
        self.s.kitchen.next_run += 1;
        self.s.kitchen.runs.push_back(Run {
            serial,
            at: now,
            who: i,
            to,
            counter,
            why,
            whispered: false,
            bowl: None,
            end: None,
            event: 0,
            steps: vec![],
            said: vec![],
        });
        while self.s.kitchen.runs.len() > KEPT {
            self.s.kitchen.runs.pop_front();
        }
        let carry = Carry {
            serial,
            to,
            counter,
            why,
            at: now,
            took: None,
            pot: 0,
            cook: 0,
            dish: 0,
            event: 0,
            tries: 0,
            waits: 0,
            whisper: None,
        };
        self.note_taken(i, carry, &pot, true);
    }

    /// Records the bowl in the carrier's hands: the event, the words, the errand.
    fn note_taken(&mut self, i: Id, mut carry: Carry, pot: &Pot, second: bool) {
        let now = self.s.clock.now;
        let to = carry.to;
        let (name, other) = (self.name(i), self.name(to));
        let you = first(&other).to_string();
        let d = &self.s.data;
        let dish = dish_name(d, pot.dish);
        let unit = unit_of(d, pot.dish);
        let place = d.rooms[d.objects[pot.counter].room].name.clone();
        let whose = self.whose(i, pot.cook);
        let reason = self.carry_reason(carry.why, to, pot);
        let detail = format!(
            "{name} took {} {unit} of {whose} {dish} at {place} for {other}, who {reason}.",
            if second { "one more" } else { "a" }
        );
        let roll = (draw(self.s.seed, i * 131 + to, now + 9 + u64::from(carry.serial) * 53) % 3) as usize;
        let aloud = match carry.why {
            Why::Ill => [
                format!("One more to take with me. {you} is in bed with a cold."),
                format!("{you} won't have cooked, not with that cold. I'll take one over."),
                format!("I'll take {you} some of this. A cold wants feeding."),
            ][roll]
                .clone(),
            Why::AtWork => [
                format!("One more to take with me. {you} won't have stopped to eat."),
                format!("{you} is still at it. I'll take one over before this is gone."),
                format!("I haven't seen {you} in here today. One more, and I'll walk it over."),
            ][roll]
                .clone(),
            Why::OwnCatch => [
                format!("{you} brought this in and hasn't had a taste of it. One more, to take over."),
                format!("One more, for {you}. It's only right, it was {you} who brought it in."),
                format!("{you} ought to taste what came of that haul. I'll take some over."),
            ][roll]
                .clone(),
            Why::Owed => [
                format!("{you} went without so I could eat. One more, and this time I'm the one carrying it."),
                format!("One more, for {you}. I owe {you} a {unit} and I've not forgotten."),
                format!("I've a debt to {you} that a {unit} of this will settle. One more."),
            ][roll]
                .clone(),
            Why::Asked => [
                format!("One to take with me, for {you}."),
                format!("A {unit} for {you}. I'll carry it over."),
                format!("This one's for {you}. I'll not be long."),
            ][roll]
                .clone(),
        };
        let mut parents = vec![pot.event];
        if carry.event != 0 {
            parents.push(carry.event);
        }
        let event = self.log(
            i,
            "kitchen",
            "took a bowl",
            Some(to),
            detail,
            Payload::Item {
                item: pot.dish,
                container: None,
                quantity: 1,
                used: false,
            },
            parents,
        );
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line {
                who: i,
                text: aloud.clone(),
            }];
        }
        carry.took = Some(now);
        carry.pot = pot.serial;
        carry.cook = pot.cook;
        carry.dish = pot.dish;
        carry.event = event;
        carry.tries = 0;
        carry.waits = 0;
        self.edit(i).carrying = Some(carry);
        let me = first(&name).to_string();
        let step = format!(
            "{me} took {} {unit} of {whose} {dish} at {place} for {you}, who {reason}. \"{aloud}\"",
            if second { "one more" } else { "a" }
        );
        if let Some(run) = self.run_mut(carry.serial) {
            run.bowl = Some((pot.serial, pot.cook, pot.dish));
            run.event = event;
            run.steps.push((now, step.clone()));
        }
        if let Some(w) = carry.whisper {
            self.told_step(w, step);
        }
        self.remember(i, event, format!("I took a {unit} of {dish} for {other}."));
    }

    /// The observer's whisper to fetch a bowl for `to` has been taken up.
    pub(super) fn begin_whispered_carry(&mut self, i: Id, to: Id, whisper: u32, event: u64) -> bool {
        let now = self.s.clock.now;
        let Some((pot, _, _)) = self.pot_within_reach(i) else {
            return false;
        };
        let counter = self.s.kitchen.pot(pot).map_or(0, |p| p.counter);
        let serial = self.s.kitchen.next_run;
        self.s.kitchen.next_run += 1;
        self.s.kitchen.runs.push_back(Run {
            serial,
            at: now,
            who: i,
            to,
            counter,
            why: Why::Asked,
            whispered: true,
            bowl: None,
            end: None,
            event,
            steps: vec![],
            said: vec![],
        });
        while self.s.kitchen.runs.len() > KEPT {
            self.s.kitchen.runs.pop_front();
        }
        self.edit(i).carrying = Some(Carry {
            serial,
            to,
            counter,
            why: Why::Asked,
            at: now,
            took: None,
            pot: 0,
            cook: 0,
            dish: 0,
            event,
            tries: 0,
            waits: 0,
            whisper: Some(whisper),
        });
        true
    }

    /// Where the errand takes the carrier now, and the walk: the table while
    /// there is a bowl to fetch, then the room the other is in.
    pub(crate) fn carry_goal(&self, i: Id) -> Option<(Id, Minute)> {
        let a = self.get(i);
        let c = a.carrying?;
        let room = if c.took.is_none() {
            self.s.data.objects[c.counter].room
        } else {
            if !self.within_reach(i, c.to) {
                return None;
            }
            let b = self.get(c.to);
            // Nobody is woken for it or chased down the road.
            if matches!(b.act, Sleep | Travel) {
                return None;
            }
            b.room
        };
        if room == a.room {
            return Some((room, 0));
        }
        self.walk_estimate(i, a.room, room).map(|walk| (room, walk))
    }

    /// Ends the errand: the record, the whisper it came from, the hands.
    fn end_carry(&mut self, i: Id, c: Carry, end: End, step: String) {
        let now = self.s.clock.now;
        self.edit(i).carrying = None;
        if let Some(run) = self.run_mut(c.serial) {
            run.end = Some((now, end));
            run.steps.push((now, step.clone()));
        }
        if let Some(w) = c.whisper {
            self.told_step(w, step);
            self.close_whisper(i, w);
        }
    }

    /// The carrier is left holding the bowl: it is theirs for later if they
    /// have room for it.
    fn keep_the_bowl(&mut self, i: Id, c: &Carry) -> bool {
        if c.took.is_none() {
            return false;
        }
        let stack = self.s.data.items[c.dish].stack;
        if self.get(i).inventory[c.dish].count < stack {
            self.edit(i).inventory[c.dish].count += 1;
            true
        } else {
            false
        }
    }

    /// A bowl nobody found a moment to take over goes cold.
    pub(super) fn update_carries(&mut self) {
        let now = self.s.clock.now;
        let stale: Vec<Id> = self
            .s
            .kitchen
            .runs
            .iter()
            .filter(|r| r.end.is_none())
            .map(|r| r.who)
            .collect();
        for i in stale {
            let Some(c) = self.get(i).carrying else {
                continue;
            };
            if now < c.took.unwrap_or(c.at) + GOES_COLD
                || self.get(i).plan.as_ref().is_some_and(Plan::is_carry)
            {
                continue;
            }
            let (me, you) = (self.name(i), self.name(c.to));
            let (me, you) = (first(&me).to_string(), first(&you).to_string());
            let step = if c.took.is_none() {
                format!("{me} never found a moment to go for it, and the thought of {you} faded.")
            } else if self.keep_the_bowl(i, &c) {
                format!("{me} could not get it to {you} while it was hot, and kept it for later.")
            } else {
                format!("{me} could not get it to {you} while it was hot.")
            };
            self.end_carry(i, c, End::Cold, step);
        }
    }

    /// The end of a walk on the errand: at the table for the bowl, or where
    /// the carrier expected to find the one it is for.
    pub(super) fn keep_carry(&mut self, i: Id, peer: Id) {
        let now = self.s.clock.now;
        let here = self.get(i).room;
        let Some(c) = self.get(i).carrying.filter(|c| c.to == peer) else {
            return self.fail(i, "nothing to carry");
        };
        let (name, other) = (self.name(i), self.name(peer));
        let (me, you) = (first(&name).to_string(), first(&other).to_string());
        let place = self.s.data.rooms[here].name.clone();
        if c.took.is_none() {
            // The table: whatever is ready, the one they like best first.
            let favorite = self.favorite_meal(peer);
            let ready = |p: &&Pot| p.ready <= now && p.left > 0;
            let counter = self.s.data.index.counters[here];
            let serial = counter.and_then(|k| {
                self.s
                    .kitchen
                    .table(k)
                    .filter(ready)
                    .find(|p| Some(p.dish) == favorite)
                    .or_else(|| self.s.kitchen.table(k).find(ready))
                    .map(|p| p.serial)
            });
            let Some(pot) = serial.and_then(|s| self.take_for_another(s)) else {
                self.end_carry(
                    i,
                    c,
                    End::Bare,
                    format!("{me} went to {place} for a bowl for {you}, but the table was bare."),
                );
                return self.fail(i, "nothing on the table to take");
            };
            self.note_taken(i, c, &pot, false);
            return self.start(i, Wait, here, 3);
        }
        let there = self.get(peer).room == here;
        let free = self.can_interrupt_routine(peer);
        if there && !free && c.waits < 4 && !matches!(self.get(peer).act, Sleep | Eat) {
            if c.waits == 0 {
                self.run_step(
                    c.serial,
                    format!("{me} found {you} at {place}, busy, and waited."),
                );
            }
            if let Some(mine) = &mut self.edit(i).carrying {
                mine.waits += 1;
            }
            return self.start(i, Wait, here, 5);
        }
        if !there || self.get(peer).act == Sleep {
            if !there && c.tries + 1 < TRIES {
                self.run_step(
                    c.serial,
                    format!("{me} went to {place} with it, but {you} had already gone."),
                );
                if let Some(mine) = &mut self.edit(i).carrying {
                    mine.tries += 1;
                }
                return self.fail(i, "could not find them");
            }
            let kept = self.keep_the_bowl(i, &c);
            let step = match (there, kept) {
                (true, true) => format!("{you} was asleep by then, and {me} kept it for later."),
                (true, false) => format!("{you} was asleep by then."),
                (false, true) => format!("{me} could not find {you}, and kept it for later."),
                (false, false) => format!("{me} could not find {you}."),
            };
            self.end_carry(i, c, End::Missed, step);
            return self.fail(i, "could not hand the bowl over");
        }
        self.hand_bowl_over(i, peer, c);
    }

    /// The bowl changes hands, and the one it is for eats it where they are.
    fn hand_bowl_over(&mut self, i: Id, peer: Id, c: Carry) {
        let now = self.s.clock.now;
        let here = self.get(i).room;
        let (name, other) = (self.name(i), self.name(peer));
        let (me, you) = (first(&name).to_string(), first(&other).to_string());
        let d = &self.s.data;
        let dish = dish_name(d, c.dish);
        let unit = unit_of(d, c.dish);
        let place = d.rooms[here].name.clone();
        let from = d.rooms[d.objects[c.counter].room].name.clone();
        let cook_name = self.name(c.cook);
        // Two people with one first name: the cook gets the whole of theirs.
        let cook = if first(&cook_name) == you && c.cook != peer {
            cook_name.clone()
        } else {
            first(&cook_name).to_string()
        };
        let whose = self.whose(i, c.cook);
        let stack = d.items[c.dish].stack;
        let hunger = self.get(peer).hunger;
        let favorite = self.favorite_meal(peer) == Some(c.dish);
        let pot = self.s.kitchen.pot(c.pot).cloned();
        let stuff = pot
            .as_ref()
            .and_then(|p| p.from.iter().find(|s| s.who == peer))
            .map(|s| self.s.data.resources[s.resource].name.clone());
        let has_room = self.get(peer).inventory[c.dish].count < stack;
        let busy = !self.can_interrupt_routine(peer);
        let eats = hunger >= 120 && has_room && !busy;
        // Why it was put by instead of eaten, as the end of "Bea ...".
        let put_by = if self.get(peer).act == Eat {
            "was already at a meal, and kept it for later"
        } else if busy && hunger >= 120 {
            "could not stop just then, and kept it for after"
        } else {
            "had eaten by then, and kept it for later"
        };
        let owed_ago = self
            .owed_bowl(i, peer)
            .map_or("the other day".to_string(), |(_, at)| crate::last_bowl::days_ago(now, at));
        if c.why == Why::Owed {
            self.repay_bowl(i, peer);
        }
        let roll = |salt: u64, n: usize| {
            (draw(self.s.seed, i * 311 + peer, now + 700 + salt + u64::from(c.serial) * 37) % n as u64) as usize
        };
        let theirs = if c.cook == i {
            "my".to_string()
        } else {
            format!("{cook}'s")
        };
        // A stew is carried hot; a loaf or a dish of pickles is not.
        let hot = unit == "bowl" || crate::kitchen::vessel(&self.s.data.items[c.dish].key) == "a pan of";
        let (while_hot, still_hot) = if hot {
            ("Eat it while it's hot.", "still hot")
        } else {
            ("Have it now, while you can sit.", "fresh off the table")
        };
        let offer = if c.cook == peer {
            [
                format!("Your own {dish}, {you}. You feed everyone but yourself."),
                format!("Sit down, {you}. You made this and never had any."),
            ][roll(1, 2)]
            .clone()
        } else {
            match (c.why, &stuff) {
                (Why::OwnCatch, Some(stuff)) if c.cook == i => [
                    format!("I made {dish} of your {stuff}, {you}. You ought to taste it."),
                    format!("Your {stuff}, {you}, and my {dish}. Tell me if I did right by it."),
                ][roll(1, 2)]
                .clone(),
                (Why::OwnCatch, Some(stuff)) => [
                    format!("You brought in the {stuff}, {you}, and {cook} made {dish} out of your haul. You'd not had any."),
                    format!("Your {stuff}, {you}, in {theirs} {dish}. {while_hot}"),
                    format!("You brought the {stuff} in and never saw what came of it, {you}. Here. {cook} made {dish}."),
                ][roll(1, 3)]
                .clone(),
                (Why::Ill, _) => [
                    format!("You'll not mend on an empty stomach, {you}. I brought {dish} from {from}."),
                    format!("Don't get up, {you}. It's {theirs} {dish}, {still_hot}."),
                    format!("How's the head, {you}? I brought you {theirs} {dish}."),
                    format!("I was at {from}, {you}, and you were not. So here is {dish}."),
                ][roll(1, 4)]
                .clone(),
                (Why::Owed, _) => [
                    format!("You gave me yours {owed_ago}, {you}, and ate bread. This is {theirs} {dish}. Now sit."),
                    format!("I said I'd not forget, {you}. It's {theirs} {dish}, {still_hot}."),
                    format!("A {unit} for a {unit}, {you}. You went without for me {owed_ago}."),
                ][roll(1, 3)]
                .clone(),
                (Why::AtWork, _) => [
                    format!("You missed {}, {you}. I brought you some of {theirs} {dish}.", meal_at(now)),
                    format!("Put that down a minute, {you}. There's {dish} here, {still_hot}."),
                    format!("I didn't see you at {from}, {you}. This is {theirs} {dish}. {while_hot}"),
                    format!("Nobody works well hungry, {you}. It's {theirs} {dish}."),
                ][roll(1, 4)]
                .clone(),
                _ => [
                    format!("Something told me you'd not eaten, {you}. It's {theirs} {dish}, from {from}."),
                    format!("I was at {from} and thought of you, {you}. Here. It's {dish}."),
                    format!("Don't ask me why, {you}. I just thought you could do with {theirs} {dish}."),
                ][roll(1, 3)]
                .clone(),
            }
        };
        let reply = if !eats {
            if busy && hunger >= 120 && self.get(peer).act != Eat {
                format!("I can't stop now, {me}. Leave it by me. I'll have it after.")
            } else {
                [
                    format!("I've eaten, {me}. But I'll not say no. It'll do for later."),
                    format!("You carried that all this way? I'll keep it for later, {me}. Thank you."),
                ][roll(2, 2)]
                .clone()
            }
        } else if c.cook == peer {
            [
                format!("I never do get round to it. Thank you, {me}."),
                format!("Is it any good? Nobody tells the cook. Thank you, {me}."),
            ][roll(2, 2)]
            .clone()
        } else if favorite {
            [
                format!("{}. You remembered.", capital(&dish)),
                format!("My favourite, and I never said a word. Thank you, {me}."),
            ][roll(2, 2)]
            .clone()
        } else if c.why == Why::Owed {
            [
                format!("I never gave it to get one back. But thank you, {me}."),
                format!("Then we're square, {me}. Stay while I eat."),
                format!("You walked that over for me? You didn't owe me a thing, {me}."),
            ][roll(2, 3)]
            .clone()
        } else if c.why == Why::OwnCatch && c.cook != i {
            [
                format!("So that's where it went. Tell {cook} it's good."),
                format!("I'd wondered what became of it. Thank you, {me}."),
                format!("Mine, is it? Then I'd better see what {cook} made of it."),
            ][roll(2, 3)]
            .clone()
        } else if hunger >= 330 {
            [
                format!("I hadn't stopped since morning. Thank you, {me}."),
                format!("I could eat it twice over. Bless you, {me}."),
                format!("I'd have gone on till I dropped. Thank you, {me}."),
            ][roll(2, 3)]
            .clone()
        } else if c.why == Why::Ill {
            [
                format!("I couldn't face cooking. That's kind, {me}."),
                format!("You shouldn't come near me with this cold. But thank you, {me}."),
                format!("I've not been able to taste a thing. I'll try. Thank you, {me}."),
                format!("You're good to me, {me}. Leave it there. I'll sit up."),
            ][roll(2, 4)]
            .clone()
        } else {
            [
                format!("That's kind, {me}. Stay a minute while I eat."),
                format!("You didn't have to, {me}. I'm glad you did."),
                format!("I'll remember this, {me}."),
                format!("I'd lost track of the time. Thank you, {me}."),
            ][roll(2, 4)]
            .clone()
        };
        let said = vec![
            Line { who: i, text: offer },
            Line {
                who: peer,
                text: reply,
            },
        ];
        // Why this bowl, for someone reading the one sentence.
        let tail = if c.cook == peer {
            format!("who had cooked it at {place} and not eaten")
        } else {
            match (c.why, &stuff) {
                (Why::OwnCatch, Some(stuff)) => {
                    format!("who had brought in the {stuff} it was made with, at {place}")
                }
                (Why::Owed, _) => {
                    format!("who had given up a {unit} for them {owed_ago}, at {place}")
                }
                (Why::Ill, _) => format!("laid up with a cold at {place}"),
                (Why::AtWork, _) => format!("who was working through {} at {place}", meal_at(now)),
                _ => format!("who had gone without, at {place}"),
            }
        };
        let detail = if eats {
            format!("{name} carried a {unit} of {whose} {dish} from {from} to {other}, {tail}.")
        } else {
            format!(
                "{name} carried a {unit} of {whose} {dish} from {from} to {other} at {place}. {you} {put_by}."
            )
        };
        let mut parents = vec![c.event];
        if let Some(p) = &pot {
            parents.push(p.event);
        }
        let event = self.log(
            i,
            "kitchen",
            "carried a bowl",
            Some(peer),
            detail,
            Payload::Item {
                item: c.dish,
                container: None,
                quantity: 1,
                used: eats,
            },
            parents,
        );
        if let Some(e) = self.s.event_mut(event) {
            e.said = said.clone();
        }
        if has_room {
            self.edit(peer).inventory[c.dish].count += 1;
        }
        if eats {
            // They put down what they were at and eat it here.
            let last = self.get(peer).last_chat;
            self.account_for_interrupted_chat(peer, now);
            self.edit(peer).last_chat = last;
            self.start(peer, Eat, here, 15);
            let a = self.edit(peer);
            a.packed = Some(c.dish);
            a.plate = Some(crate::plate::Plate {
                item: c.dish,
                made: None,
                batch: None,
            });
            a.bowl = Some(Bowl {
                pot: c.pot,
                cook: c.cook,
                dish: c.dish,
                at: now,
                told: c.cook == i,
                by: Some(i),
            });
            if let Some(p) = self.s.kitchen.pots.iter_mut().rev().find(|p| p.serial == c.pot) {
                // The pot may have been scraped clean at the table since.
                if !p.eaters.contains(&peer) {
                    let at = p.eaters.len().saturating_sub(usize::from(p.done.is_some()));
                    p.eaters.insert(at, peer);
                }
                p.carried.push((i, peer));
            }
        }
        for (x, y, gain) in [(i, peer, 2), (peer, i, if eats { 5 } else { 3 })] {
            let a = self.edit(x);
            let bond = a.bonds.entry(y).or_default();
            bond.trust = (bond.trust + gain).min(40);
            bond.familiar += 1;
            bond.cause = event;
            a.emotion = (a.emotion + 15).min(1000);
            self.s.stats.changes += 1;
        }
        self.remember(i, event, format!("I took {other} a {unit} of {dish}."));
        self.remember(
            peer,
            event,
            format!("{name} brought me a {unit} of {dish} when I had not eaten."),
        );
        let step = if eats {
            format!(
                "{me} found {you} at {place} and handed it over. {you} ate it there{}.",
                if hunger >= 330 { ", famished" } else { "" }
            )
        } else {
            format!("{me} found {you} at {place}. {you} {put_by}.")
        };
        if let Some(run) = self.run_mut(c.serial) {
            run.said = said.clone();
            run.event = event;
        }
        if let Some(w) = c.whisper
            && let Some(t) = self.s.whispers.told.iter_mut().find(|t| t.serial == w)
        {
            t.said.extend(said);
        }
        self.end_carry(i, c, if eats { End::Given } else { End::Later }, step);
        // The carrier stays while the first of it is eaten.
        self.start(i, Wait, here, 6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kitchen::clock;

    fn tell(sim: &Sim, run: &Run) {
        let d = &sim.s.data;
        println!(
            "RUN d{} {} {} -> {} [{:?}] {:?}",
            run.at / 1440,
            clock(run.at),
            d.people[run.who].name,
            d.people[run.to].name,
            run.why,
            run.end.map(|(_, end)| end)
        );
        for (at, step) in &run.steps {
            println!("   {} {step}", clock(*at));
        }
        for line in &run.said {
            println!("   SAID {}: {}", first(&d.people[line.who].name), line.text);
        }
    }

    /// Every bowl carried in some days, with what came of it. A reading aid:
    /// cargo test -p sim_core --lib carried::tests -- --include-ignored --nocapture
    #[test]
    #[ignore]
    fn carried() {
        for seed in [42u64, 7, 3, 5, 11] {
            let mut sim = Sim::new(seed, ISLAND);
            let days = if seed == 42 { 6 } else { 4 };
            sim.advance(days * 1440);
            let runs = sim.bowl_runs();
            let count = |end: End| runs.iter().filter(|r| r.end.is_some_and(|(_, e)| e == end)).count();
            println!(
                "SEED {seed}: {} runs in {days} days: given {} later {} missed {} cold {} bare {} open {}",
                runs.len(),
                count(End::Given),
                count(End::Later),
                count(End::Missed),
                count(End::Cold),
                count(End::Bare),
                runs.iter().filter(|r| r.end.is_none()).count()
            );
            for why in [Why::Ill, Why::AtWork, Why::OwnCatch] {
                println!("   {why:?}: {}", runs.iter().filter(|r| r.why == why).count());
            }
            if seed == 42 {
                for run in runs {
                    tell(&sim, run);
                }
            }
            let audit = sim.audit();
            assert!(audit.is_empty(), "seed {seed}: {audit:?}");
        }
    }

    /// The first few errands as their people's diaries, the resident page and
    /// the pot's own story tell them.
    #[test]
    #[ignore]
    fn told() {
        let mut sim = Sim::new(42, ISLAND);
        let mut seen = 0;
        let mut shown = 0;
        while sim.s.clock.now < 5 * 1440 && shown < 4 {
            let next = sim.s.clock.now + 20;
            sim.advance(next);
            let done: Vec<Run> = sim
                .bowl_runs()
                .iter()
                .filter(|r| r.serial >= seen && r.end.is_some())
                .cloned()
                .collect();
            for run in done {
                seen = run.serial + 1;
                shown += 1;
                tell(&sim, &run);
                let d = sim.s.data.clone();
                for who in [run.who, run.to] {
                    println!("  DIARY {}", d.people[who].name);
                    for line in crate::narrative::Follow::recent(&sim, who).lines() {
                        if ["arried", "ook ", "brought", "helping", "taking", "bowl"]
                            .iter()
                            .any(|w| line.contains(w))
                        {
                            println!("    {line}");
                        }
                    }
                    for (line, _) in sim.food_lines(who) {
                        println!("    FOOD {line}");
                    }
                }
                if let Some((pot, _, _)) = run.bowl
                    && let Some(pot) = sim.kitchens().pot(pot)
                {
                    for line in pot.story(&d, sim.s.clock.now) {
                        println!("    POT {line}");
                    }
                }
            }
        }
    }

    /// A bowl that is carried is eaten by the one it was for, from a real pot.
    #[test]
    fn a_carried_bowl_is_eaten_by_the_one_it_was_for() {
        let mut sim = Sim::new(42, ISLAND);
        sim.advance(4 * 1440);
        let given: Vec<&Run> = sim
            .bowl_runs()
            .iter()
            .filter(|r| r.end.is_some_and(|(_, e)| e == End::Given))
            .collect();
        assert!(!given.is_empty(), "nobody carried a bowl in four days");
        for run in given {
            let (pot, _, _) = run.bowl.expect("a given bowl came from a pot");
            let pot = sim.kitchens().pot(pot).expect("the pot is remembered");
            assert!(pot.eaters.contains(&run.to));
            assert!(pot.carried.contains(&(run.who, run.to)));
            assert_eq!(run.said.len(), 2);
        }
    }
}
