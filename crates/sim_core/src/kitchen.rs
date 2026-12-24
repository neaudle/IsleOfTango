//! The pot on a communal table.
//!
//! A counter's stock is a count of servings. This module gives those servings
//! a maker and an origin. A hand whose shift is spent on the kitchen's cooking
//! duty puts a [`Pot`] on: one dish, a number of bowls, and the catch it was
//! made from when that catch was really landed for this counter (a kilogram
//! landed is one serving, as the stock already counts it). A diner who eats at
//! the counter takes a bowl from a pot that is ready, so the meal in front of
//! them has a cook, an hour and, where it is true, the hands that brought the
//! fish in. When no pot is ready the diner eats from the shelf as before, and
//! nobody is credited.
//!
//! The counter's own arithmetic (stock, seats, reserve) is untouched: a pot is
//! the story of servings the counter already had.

use super::*;
use std::collections::VecDeque;

/// The duties that are cooking for a counter's table.
const COOK_DUTIES: &[&str] = &[
    "reach-cafe-range",
    "bay-bakery-oven",
    "light-mess-galley",
    "kitt-hall-kitchen",
    "alder-crew-lunch",
    "drift-galley-broth",
    "switch-kitchen-stew",
];
/// The duties that are making up portions for a shop's shelf of prepared
/// meals. Nothing here is a counter duty with rules of its own.
const SHELF_DUTIES: &[&str] = &[
    "reach-co-op-shop-shelves",
    "bay-market-crates",
    "light-store-pantry",
    "kitt-store-shelves",
];
/// Servings in a pan cooked to order for people already at the table.
const TO_ORDER: usize = 8;
/// Minutes from the pot going on to the first bowl.
const SIMMER: Minute = 30;
/// Pots the island remembers, finished ones included.
const KEEP: usize = 400;
/// Landings a kitchen can still draw on.
const LANDINGS: usize = 80;
/// Words of thanks one pot can earn at the table.
const THANKS_PER_POT: usize = 3;

/// Part of a landed catch that went into a pot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    pub who: Id,
    pub resource: Id,
    pub kg: usize,
    /// The landing or harvest event.
    pub event: u64,
    pub at: Minute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Landing {
    counter: Id,
    who: Id,
    resource: Id,
    left: usize,
    event: u64,
    at: Minute,
}

/// How a pot came to be made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    /// Put on by a cook at the start of a shift in the kitchen.
    #[default]
    Stove,
    /// Made up in portions by a shop hand for the shelf of prepared meals.
    Shelf,
    /// Cooked on the spot because someone was waiting and nothing was ready.
    ToOrder,
}

/// One cooking of one dish for a communal table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pot {
    pub serial: u32,
    pub counter: Id,
    pub dish: Id,
    pub cook: Id,
    /// The event that recorded the pot going on.
    pub event: u64,
    pub on: Minute,
    pub ready: Minute,
    pub bowls: usize,
    pub left: usize,
    /// The catch it was made from, when that is known.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<Share>,
    /// Everyone who has eaten from it, in order, once each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub eaters: Vec<Id>,
    /// Who said something to the cook about it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thanked: Vec<Id>,
    /// When the last bowl went, or when what was left was cleared away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<Minute>,
    /// Bowls cleared away uneaten.
    #[serde(default)]
    pub cleared: usize,
    #[serde(default)]
    pub how: How,
    /// Bowls carried away from the table to someone: who took it, and for whom.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carried: Vec<(Id, Id)>,
    /// The last bowl offered across the table (`last_bowl.rs`): who offered
    /// it, to whom, and what they said to it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub given: Vec<(Id, Id, crate::last_bowl::Answer)>,
    /// How the minding went (`stove.rs`): the seasoning, then the simmer,
    /// 0 to 3 each. Empty for a pot nobody stood over.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<u8>,
    /// How it came out.
    #[serde(default)]
    pub taste: crate::stove::Taste,
    /// Bowls lost to the bottom of the pot when it caught.
    #[serde(default)]
    pub lost: usize,
    /// Someone at the table has said what they thought of it.
    #[serde(default)]
    pub remarked: bool,
}

/// The bowl a resident last had from a pot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bowl {
    pub pot: u32,
    pub cook: Id,
    pub dish: Id,
    pub at: Minute,
    /// Whether the cook has heard about it from this diner.
    #[serde(default)]
    pub told: bool,
    /// Who carried it to them, when it was not eaten at the table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Id>,
}

/// One pot as an inspector shows it: a line, and the whole story on demand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub cook: Id,
    /// The event that recorded the pot going on.
    pub event: u64,
    pub title: String,
    pub status: String,
    pub origin: Option<String>,
    pub story: Vec<String>,
    pub live: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    /// Bowls from pots, and meals off the shelf, today and yesterday.
    pub bowls: [usize; 2],
    pub shelf: [usize; 2],
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kitchens {
    #[serde(default)]
    pub pots: VecDeque<Pot>,
    #[serde(default)]
    landings: VecDeque<Landing>,
    #[serde(default)]
    next: u32,
    /// By counter.
    #[serde(default)]
    pub tally: Vec<Tally>,
    /// Who thanked which cook, and when: a diner says it once a day, and to
    /// the same cook once in three.
    #[serde(default)]
    thanks: VecDeque<(Id, Id, Minute)>,
    /// Bowls carried from a table to someone who went without, oldest first.
    #[serde(default)]
    pub runs: VecDeque<crate::carried::Run>,
    #[serde(default)]
    pub(crate) next_run: u32,
    /// Last bowls offered to someone else at the table, oldest first.
    #[serde(default)]
    pub offers: VecDeque<crate::last_bowl::Offer>,
    #[serde(default)]
    pub(crate) next_offer: u32,
    /// What each cook has made of the pots they stood over (`stove.rs`).
    #[serde(default)]
    pub(crate) cooks: BTreeMap<Id, crate::stove::CookLog>,
}

impl Kitchens {
    pub fn pot(&self, serial: u32) -> Option<&Pot> {
        self.pots.iter().rev().find(|p| p.serial == serial)
    }
    /// The pot a `kitchen/pot on` event recorded.
    pub fn pot_of(&self, event: u64) -> Option<&Pot> {
        self.pots.iter().rev().find(|p| p.event == event)
    }
    /// Pots at a counter that are cooking or still have bowls, oldest first.
    pub fn table(&self, counter: Id) -> impl Iterator<Item = &Pot> {
        self.pots
            .iter()
            .filter(move |p| p.counter == counter && p.done.is_none())
    }
    fn on_hand(&self, counter: Id) -> usize {
        self.table(counter).map(|p| p.left).sum()
    }
    pub(crate) fn tally_mut(&mut self, counter: Id) -> &mut Tally {
        if self.tally.len() <= counter {
            self.tally.resize(counter + 1, Tally::default());
        }
        &mut self.tally[counter]
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

pub(crate) fn clock(at: Minute) -> String {
    format!("{:02}:{:02}", at % 1440 / 60, at % 60)
}

/// "this morning", "yesterday afternoon", "two days ago".
pub fn when(now: Minute, at: Minute) -> String {
    let part = match at % 1440 / 60 {
        0..=4 => "night",
        5..=11 => "morning",
        12..=16 => "afternoon",
        _ => "evening",
    };
    match (now / 1440).saturating_sub(at / 1440) {
        0 if part == "night" => "in the night".into(),
        0 => format!("this {part}"),
        1 if part == "night" => "last night".into(),
        1 => format!("yesterday {part}"),
        n => format!("{n} days ago"),
    }
}

/// What the dish is cooked in: "a pot of", "a tray of", "a pan of".
pub fn vessel(key: &str) -> &'static str {
    let has = |words: &[&str]| words.iter().any(|w| key.contains(w));
    if has(&[
        "stew", "chowder", "broth", "porridge", "congee", "pottage", "hotpot", "noodles", "compote",
    ]) {
        "a pot of"
    } else if has(&[
        "bread", "loaf", "pie", "bake", "cake", "roll", "toast", "leather", "crisped", "pilaf",
    ]) {
        "a tray of"
    } else if has(&["salad", "bowl", "pickled", "ribbons", "platter", "supper"]) {
        "a dish of"
    } else {
        "a pan of"
    }
}

/// What one serving of it is called.
pub fn serving(key: &str) -> &'static str {
    match vessel(key) {
        "a pot of" => "bowl",
        "a tray of" => "piece",
        _ => "plate",
    }
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("one {word}")
    } else {
        format!("{n} {word}s")
    }
}

fn list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The dish as it is spoken of: the beer hall's suppers lose their mug.
pub fn dish_name(d: &Content, item: Id) -> String {
    let name = d.items[item].name.as_str();
    let name = name.strip_prefix("a bowl of ").unwrap_or(name);
    name.replace(" with a mug of beer", "")
        .replace(", bread and a mug of beer", " and bread")
}

impl Pot {
    /// "Wynn Quill's mussel congee".
    pub fn title(&self, d: &Content) -> String {
        format!("{}'s {}", d.people[self.cook].name, dish_name(d, self.dish))
    }

    /// What the cook did, without the name: "put a pot of mussel congee on
    /// at Island hall".
    pub fn made(&self, d: &Content) -> String {
        let item = &d.items[self.dish];
        let dish = dish_name(d, self.dish);
        let room = &d.rooms[d.objects[self.counter].room].name;
        match self.how {
            How::Stove => format!("put {} {dish} on at {room}", vessel(&item.key)),
            How::Shelf => format!(
                "made up {} portions of {dish} for the shelf at {room}",
                self.bowls
            ),
            How::ToOrder => format!(
                "cooked {} {dish} to order at {room}",
                vessel(&item.key)
            ),
        }
    }

    fn unit(&self, d: &Content) -> &'static str {
        if self.how == How::Shelf {
            "portion"
        } else {
            serving(&d.items[self.dish].key)
        }
    }

    /// Where the catch in it came from: "the shellfish Niko Cove landed this
    /// morning", or nothing when it was made from the stores.
    pub fn origin(&self, d: &Content, now: Minute) -> Option<String> {
        // One phrase per catch and time of day, naming everyone who brought it.
        let mut groups: Vec<(Id, String, Vec<Id>)> = vec![];
        for share in &self.from {
            let time = when(now, share.at);
            match groups
                .iter_mut()
                .find(|(r, t, _)| *r == share.resource && *t == time)
            {
                Some((_, _, who)) => {
                    if !who.contains(&share.who) {
                        who.push(share.who)
                    }
                }
                None => groups.push((share.resource, time, vec![share.who])),
            }
        }
        let parts: Vec<String> = groups
            .iter()
            .take(2)
            .map(|(resource, time, who)| {
                let mut names: Vec<String> =
                    who.iter().take(3).map(|&i| d.people[i].name.clone()).collect();
                if who.len() > 3 {
                    names.push("others".into());
                }
                format!(
                    "the {} {} brought in {time}",
                    d.resources[*resource].name,
                    list(&names)
                )
            })
            .collect();
        (!parts.is_empty()).then(|| list(&parts))
    }

    /// The whole of it in plain sentences, oldest fact first.
    pub fn story(&self, d: &Content, now: Minute) -> Vec<String> {
        let unit = self.unit(d);
        let mut lines = vec![];
        let mut seen: Vec<(Id, Id)> = vec![];
        for share in &self.from {
            if seen.contains(&(share.who, share.resource)) {
                continue;
            }
            seen.push((share.who, share.resource));
            let kg: usize = self
                .from
                .iter()
                .filter(|s| (s.who, s.resource) == (share.who, share.resource))
                .map(|s| s.kg)
                .sum();
            lines.push(format!(
                "{} brought in the {} {} at {}; {kg} kg of it went into this.",
                d.people[share.who].name,
                d.resources[share.resource].name,
                when(now, share.at),
                clock(share.at),
            ));
        }
        lines.push(format!(
            "{} {} {} at {}{}{}.",
            d.people[self.cook].name,
            self.made(d),
            when(now, self.on),
            clock(self.on),
            if self.how == How::Shelf {
                String::new()
            } else {
                format!(": {}", plural(self.bowls, unit))
            },
            if self.from.is_empty() { ", from the stores" } else { "" },
        ));
        lines.extend(self.minding(d));
        if now < self.ready {
            lines.push(format!("It will be ready at {}.", clock(self.ready)));
            return lines;
        }
        let names: Vec<String> = self
            .eaters
            .iter()
            .take(4)
            .map(|&i| first(&d.people[i].name).to_string())
            .collect();
        match (self.eaters.len(), self.done) {
            (0, None) => lines.push("Nobody has had any yet.".into()),
            (n, _) if n > 0 => lines.push(format!(
                "{} {} eaten from it{}.",
                if n == 5 {
                    format!("{} and one other", names.join(", "))
                } else if n > 4 {
                    format!("{} and {} others", names.join(", "), n - 4)
                } else {
                    list(&names)
                },
                if n == 1 { "has" } else { "have" },
                if self.done.is_none() {
                    format!("; {} left", plural(self.left, unit))
                } else {
                    String::new()
                }
            )),
            _ => {}
        }
        for &(giver, to, answer) in self.given.iter().take(2) {
            let (giver, to) = (&d.people[giver].name, &d.people[to].name);
            lines.push(match answer {
                crate::last_bowl::Answer::Took => {
                    format!("{giver} gave up a {unit} of it so that {to} could have one.")
                }
                crate::last_bowl::Answer::Declined => {
                    format!("{giver} offered {to} their {unit}. {} would not take it.", first(to))
                }
                crate::last_bowl::Answer::Halved => {
                    format!("{giver} and {to} split a {unit} between them.")
                }
            });
        }
        for &(carrier, to) in self.carried.iter().take(3) {
            lines.push(format!(
                "{} carried a {unit} of it over to {}.",
                d.people[carrier].name, d.people[to].name
            ));
        }
        if let Some(done) = self.done {
            lines.push(if self.cleared > 0 {
                format!(
                    "The last {} cleared away {}, uneaten.",
                    if self.cleared == 1 {
                        format!("{unit} was")
                    } else {
                        format!("{} {unit}s were", self.cleared)
                    },
                    when(now, done)
                )
            } else {
                format!(
                    "The last {unit} went at {}{}.",
                    clock(done),
                    self.eaters
                        .last()
                        .map_or(String::new(), |&i| format!(", to {}", d.people[i].name))
                )
            });
        }
        lines
    }
}

impl Sim {
    pub fn kitchens(&self) -> &Kitchens {
        &self.s.kitchen
    }

    /// The cooking duty of a counter's room, if it has one.
    fn cook_duty(&self, room: Id) -> Option<Id> {
        self.s.data.duties.iter().position(|d| {
            d.room == room
                && (COOK_DUTIES.contains(&d.key.as_str()) || SHELF_DUTIES.contains(&d.key.as_str()))
        })
    }

    /// How many meals this table serves in a day, by yesterday's count.
    fn usual(&self, counter: Id) -> usize {
        let tally = self.s.kitchen.tally.get(counter).copied().unwrap_or_default();
        let yesterday = tally.bowls[1] + tally.shelf[1];
        let today = tally.bowls[0] + tally.shelf[0];
        let room = self.s.data.objects[counter].room;
        let guess = self.s.data.index.diners[self.s.data.district(room)] / 2;
        if self.s.clock.now < 1440 {
            guess.max(today)
        } else {
            yesterday.max(today)
        }
        .max(6)
    }

    /// Whether the table needs another pot: what is on hand would not see it
    /// through supper and tomorrow's breakfast, and nothing is on the stove.
    fn table_short(&self, counter: Id) -> bool {
        let now = self.s.clock.now;
        let stoves = 1 + self.s.data.objects[counter].slots / 18;
        self.s.kitchen.table(counter).filter(|p| p.ready > now).count() < stoves
            && self.s.kitchen.on_hand(counter) < self.usual(counter) * 2 / 3
            && self.s.stock[counter] > self.s.kitchen.on_hand(counter)
    }

    /// A kitchen hand starting a shift cooks when the table is short and the
    /// cooking is theirs to do at this hour.
    pub(super) fn kitchen_duty(&self, i: Id, room: Id, picked: Option<Id>) -> Option<Id> {
        let Some(counter) = self.s.data.index.counters[room] else {
            return picked;
        };
        let Some(duty) = self.cook_duty(room) else {
            return picked;
        };
        let d = &self.s.data.duties[duty];
        let minute = self.s.clock.now % 1440;
        let role = self.s.data.people[i].role.to_lowercase();
        let open = (d.from..d.until).contains(&minute)
            && (d.roles.is_empty() || d.roles.iter().any(|r| *r == role));
        let stoves = 1 + self.s.data.objects[counter].slots / 18;
        let someone_cooking = self
            .present[room]
            .iter()
            .filter(|&&peer| {
                peer != i && self.get(peer).act == Act::Work && self.get(peer).duty == Some(duty)
            })
            .count()
            >= stoves;
        if picked.is_some() && open && !someone_cooking && self.table_short(counter) {
            Some(duty)
        } else {
            picked
        }
    }

    /// The dish a cook makes now: something the day's catch is in for, when
    /// there is such a catch, and not what is already on the table.
    fn choose_dish(&self, i: Id, counter: Id) -> Option<Id> {
        let menu = &self.s.data.objects[counter].resolved_meals;
        if menu.is_empty() {
            return None;
        }
        let on_table: Vec<Id> = self.s.kitchen.table(counter).map(|p| p.dish).collect();
        let last = self
            .s
            .kitchen
            .pots
            .iter()
            .rev()
            .find(|p| p.counter == counter)
            .map(|p| p.dish);
        let landed = |r: Id| -> usize {
            self.s
                .kitchen
                .landings
                .iter()
                .filter(|l| l.counter == counter && l.resource == r)
                .map(|l| l.left)
                .sum()
        };
        let own = self.favorite_meal(i);
        let weight = |m: Id| -> u64 {
            let item = &self.s.data.items[m];
            let fresh = item
                .resolved_ingredients
                .iter()
                .map(|&r| landed(r))
                .min()
                .unwrap_or(0);
            let mut w = 2 + (fresh as u64).min(24);
            if own == Some(m) {
                w += 4;
            }
            if on_table.contains(&m) {
                w = 0;
            } else if last == Some(m) {
                w = 1;
            }
            w
        };
        let total: u64 = menu.iter().map(|&m| weight(m)).sum();
        if total == 0 {
            return Some(menu[(draw(self.s.seed, i, self.s.clock.now) % menu.len() as u64) as usize]);
        }
        let mut pick = draw(self.s.seed, i, self.s.clock.now + 77) % total;
        menu.iter().copied().find(|&m| {
            let w = weight(m);
            let hit = pick < w;
            pick = pick.saturating_sub(w);
            hit
        })
    }

    /// A harvest or a boat's catch came in for a counter.
    pub(super) fn note_landing(&mut self, who: Id, resource: Id, kg: usize, event: u64) {
        let Some(counter) = self.s.data.resources[resource].service else {
            return;
        };
        if kg == 0 {
            return;
        }
        let at = self.s.clock.now;
        let k = &mut self.s.kitchen;
        k.landings.push_back(Landing {
            counter,
            who,
            resource,
            left: kg,
            event,
            at,
        });
        while k.landings.len() > LANDINGS {
            k.landings.pop_front();
        }
    }

    /// Take up to `kg` of a resource from what was landed for this counter,
    /// oldest first.
    fn draw_landings(&mut self, counter: Id, resource: Id, mut kg: usize) -> Vec<Share> {
        let mut shares = vec![];
        for l in self.s.kitchen.landings.iter_mut() {
            if kg == 0 {
                break;
            }
            if l.counter != counter || l.resource != resource || l.left == 0 {
                continue;
            }
            let take = l.left.min(kg);
            l.left -= take;
            kg -= take;
            shares.push(Share {
                who: l.who,
                resource,
                kg: take,
                event: l.event,
                at: l.at,
            });
        }
        self.s.kitchen.landings.retain(|l| l.left > 0);
        shares
    }

    /// A shift on the cooking duty begins: put a pot on if the table wants one.
    pub(super) fn begin_pot(&mut self, i: Id) {
        let a = self.get(i);
        let (room, duty, end) = (a.room, a.duty, a.end);
        let Some(counter) = self.s.data.index.counters[room] else {
            return;
        };
        if duty.is_none() || duty != self.cook_duty(room) || !self.table_short(counter) {
            return;
        }
        let bowls = (self.usual(counter) / 2)
            .clamp(6, 60)
            .min(self.s.stock[counter] - self.s.kitchen.on_hand(counter));
        if bowls < 4 {
            return;
        }
        let now = self.s.clock.now;
        let ready = (now + SIMMER).min(end.max(now + 1));
        let how = if duty.is_some_and(|k| SHELF_DUTIES.contains(&self.s.data.duties[k].key.as_str())) {
            How::Shelf
        } else {
            How::Stove
        };
        self.put_pot_on(i, counter, bowls, ready, how);
    }

    /// Nothing is ready and someone is at the table: a hand who is at work in
    /// the room cooks a pan to order.
    fn cook_to_order(&mut self, diner: Id, counter: Id) -> Option<u32> {
        let room = self.s.data.objects[counter].room;
        let now = self.s.clock.now;
        self.cook_duty(room)?;
        if self.s.kitchen.table(counter).any(|p| p.ready > now && p.ready <= now + 10) {
            return None;
        }
        let cook = self.present[room].iter().copied().find(|&p| {
            p != diner && self.s.data.people[p].job == room && self.get(p).act == Act::Work
        })?;
        let spare = self.s.stock[counter].saturating_sub(self.s.kitchen.on_hand(counter));
        self.put_pot_on(cook, counter, spare.min(TO_ORDER - 1) + 1, now, How::ToOrder)
    }

    /// Records a pot and returns its serial.
    pub(super) fn put_pot_on(
        &mut self,
        i: Id,
        counter: Id,
        bowls: usize,
        ready: Minute,
        how: How,
    ) -> Option<u32> {
        let dish = self.choose_dish(i, counter)?;
        let now = self.s.clock.now;
        let ingredients = self.s.data.items[dish].resolved_ingredients.clone();
        let mut from = vec![];
        if !ingredients.is_empty() {
            let each = bowls.div_ceil(ingredients.len());
            for &r in &ingredients {
                from.extend(self.draw_landings(counter, r, each));
            }
        }
        let serial = self.s.kitchen.next;
        self.s.kitchen.next += 1;
        let mut pot = Pot {
            serial,
            counter,
            dish,
            cook: i,
            event: 0,
            on: now,
            ready,
            bowls,
            left: bowls,
            from,
            eaters: vec![],
            thanked: vec![],
            done: None,
            cleared: 0,
            how,
            carried: vec![],
            given: vec![],
            marks: vec![],
            taste: crate::stove::Taste::Plain,
            lost: 0,
            remarked: false,
        };
        let d = &self.s.data;
        let detail = format!(
            "{} {}, {}.",
            d.people[i].name,
            pot.made(d),
            match pot.origin(d, now) {
                Some(origin) => format!("made with {origin}"),
                None => "from the stores".into(),
            }
        );
        let mut parents: Vec<u64> = pot.from.iter().map(|s| s.event).collect();
        parents.dedup();
        // The one whose catch most of it is hears of it in their own day.
        let supplier = pot
            .from
            .iter()
            .filter(|s| s.who != i)
            .max_by_key(|s| s.kg)
            .map(|s| s.who);
        pot.event = self.log(
            i,
            "kitchen",
            "pot on",
            supplier,
            detail,
            Payload::Item {
                item: dish,
                container: None,
                quantity: bowls,
                used: false,
            },
            parents,
        );
        let k = &mut self.s.kitchen;
        k.pots.push_back(pot);
        // Forget the oldest finished pot first; a pot still on a table stays.
        while k.pots.len() > KEEP {
            match k.pots.iter().position(|p| p.done.is_some()) {
                Some(at) => {
                    k.pots.remove(at);
                }
                None => break,
            }
        }
        Some(serial)
    }

    /// The cook thinks better of it before anything is seasoned: the pot
    /// becomes another dish off the same menu. The catch drawn for the first
    /// goes back to the kitchen and the new dish draws its own.
    pub(super) fn swap_dish(&mut self, serial: u32, dish: Id) -> Option<()> {
        let at = self.s.kitchen.pots.iter().rposition(|p| p.serial == serial)?;
        let old = self.s.kitchen.pots[at].clone();
        if old.dish == dish || !self.s.data.objects[old.counter].resolved_meals.contains(&dish) {
            return None;
        }
        for share in &old.from {
            self.s.kitchen.landings.push_back(Landing {
                counter: old.counter,
                who: share.who,
                resource: share.resource,
                left: share.kg,
                event: share.event,
                at: share.at,
            });
        }
        self.s.kitchen.landings.make_contiguous().sort_by_key(|l| l.at);
        let ingredients = self.s.data.items[dish].resolved_ingredients.clone();
        let mut from = vec![];
        if !ingredients.is_empty() {
            let each = old.bowls.div_ceil(ingredients.len());
            for &r in &ingredients {
                from.extend(self.draw_landings(old.counter, r, each));
            }
        }
        let now = self.s.clock.now;
        let mut pot = old.clone();
        pot.dish = dish;
        pot.from = from;
        let d = &self.s.data;
        let detail = format!(
            "{} thought better of the {} and {} instead, {}.",
            d.people[pot.cook].name,
            dish_name(d, old.dish),
            pot.made(d),
            match pot.origin(d, now) {
                Some(origin) => format!("made with {origin}"),
                None => "from the stores".into(),
            }
        );
        let mut parents: Vec<u64> = pot.from.iter().map(|s| s.event).collect();
        parents.dedup();
        let supplier = pot
            .from
            .iter()
            .filter(|s| s.who != pot.cook)
            .max_by_key(|s| s.kg)
            .map(|s| s.who);
        pot.event = self.log(
            pot.cook,
            "kitchen",
            "pot on",
            supplier,
            detail,
            Payload::Item {
                item: dish,
                container: None,
                quantity: pot.bowls,
                used: false,
            },
            parents,
        );
        self.s.kitchen.pots[at] = pot;
        Some(())
    }

    /// What a dish off this counter's menu would be made with right now:
    /// who brought in the catch that is waiting for it.
    pub(crate) fn fresh_for(&self, counter: Id, dish: Id) -> Option<String> {
        let d = &self.s.data;
        let now = self.s.clock.now;
        let best = self
            .s
            .kitchen
            .landings
            .iter()
            .filter(|l| {
                l.counter == counter
                    && l.left > 0
                    && d.items[dish].resolved_ingredients.contains(&l.resource)
            })
            .max_by_key(|l| l.left)?;
        Some(format!(
            "the {} {} brought in {}",
            d.resources[best.resource].name,
            d.people[best.who].name,
            when(now, best.at)
        ))
    }

    /// The dish a diner at this counter is served and the pot it came from.
    /// A favourite is taken when it is on the table; otherwise the oldest pot.
    pub(super) fn ladle(&mut self, i: Id, counter: Id) -> Option<(Id, Option<u64>)> {
        let now = self.s.clock.now;
        // A bowl someone gave up for this diner comes first.
        if let Some(served) = self.claim_last_bowl(i, counter) {
            return Some(served);
        }
        let favorite = self.favorite_meal(i);
        let ready = |p: &&Pot| p.ready <= now && self.bowl_free_for(p, i);
        let serial = self
            .s
            .kitchen
            .table(counter)
            .filter(ready)
            .find(|p| Some(p.dish) == favorite)
            .or_else(|| self.s.kitchen.table(counter).find(ready))
            .map(|p| p.serial);
        let serial = serial.or_else(|| self.cook_to_order(i, counter));
        let Some(serial) = serial else {
            self.nothing_to_yield(i);
            let dish = self.counter_dish(i, counter)?;
            self.s.kitchen.tally_mut(counter).shelf[0] += 1;
            return Some((dish, None));
        };
        // The diner may look at who is still waiting and give this one up.
        if let Some(instead) = self.offer_last_bowl(i, counter, serial) {
            return Some(instead);
        }
        self.s.kitchen.tally_mut(counter).bowls[0] += 1;
        let pot = self.take_bowl(i, serial)?;
        self.edit(i).bowl = Some(Bowl {
            pot: serial,
            cook: pot.cook,
            dish: pot.dish,
            at: now,
            told: false,
            by: None,
        });
        Some((pot.dish, Some(pot.event)))
    }

    /// One more serving off the same pot, wrapped to take away.
    pub(super) fn pack_from_pot(&mut self, i: Id) {
        let Some(bowl) = self.get(i).bowl else {
            return;
        };
        if bowl.at == self.s.clock.now && self.s.kitchen.pot(bowl.pot).is_some_and(|p| p.left > 0) {
            self.take_bowl(i, bowl.pot);
        }
    }

    pub(super) fn take_bowl(&mut self, i: Id, serial: u32) -> Option<Pot> {
        let now = self.s.clock.now;
        let pot = self
            .s
            .kitchen
            .pots
            .iter_mut()
            .rev()
            .find(|p| p.serial == serial)?;
        pot.left = pot.left.saturating_sub(1);
        if !pot.eaters.contains(&i) {
            pot.eaters.push(i);
        }
        if pot.left == 0 {
            pot.done = Some(now);
        }
        Some(pot.clone())
    }

    /// After the bowl: a word to the cook if they are in the room and there is
    /// something true to say, and the record of a pot that has run out.
    pub(super) fn after_bowl(&mut self, i: Id, ate: u64, hunger_before: i32) {
        let Some(bowl) = self.get(i).bowl else {
            return;
        };
        let now = self.s.clock.now;
        if bowl.at != now {
            return;
        }
        let Some(pot) = self.s.kitchen.pot(bowl.pot).cloned() else {
            return;
        };
        let room = self.get(i).room;
        let cook = pot.cook;
        let (name, cook_name) = (self.name(i), self.name(cook));
        let (me, you) = (first(&name).to_string(), first(&cook_name).to_string());
        let dish = dish_name(&self.s.data, pot.dish);
        let unit = pot.unit(&self.s.data);
        let own_catch = pot.from.iter().find(|s| s.who == i).copied();
        let fisher = pot.from.iter().find(|s| s.who != i && s.who != cook).copied();
        let favorite = self.favorite_meal(i) == Some(pot.dish);
        let famished = hunger_before >= 330;
        let feuding = [(i, cook), (cook, i)].iter().any(|&(x, y)| {
            self.get(x)
                .bonds
                .get(&y)
                .is_some_and(|b| b.feud.is_some() || b.rift.is_some())
        });
        if cook != i
            && self.get(cook).room == room
            && !matches!(self.get(cook).act, Act::Sleep | Act::Travel)
            && self.s.data.people[i].machine.is_none()
            && self.s.data.people[i].age >= 6
            && !feuding
            && me != you
            && pot.thanked.len() < if own_catch.is_some() { THANKS_PER_POT } else { 1 }
            && !pot.thanked.contains(&i)
            && !self.s.kitchen.thanks.iter().any(|&(who, whom, at)| {
                who == i
                    && (now.saturating_sub(at) < 1440
                        || whom == cook && now.saturating_sub(at) < 3 * 1440)
            })
            && (favorite || famished || own_catch.is_some())
        {
            let roll = |salt: u64, n: usize| (draw(self.s.seed, i * 131 + cook, now + salt) % n as u64) as usize;
            let (line, reply) = if let Some(share) = own_catch {
                let stuff = self.s.data.resources[share.resource].name.clone();
                (
                    [
                        format!("That's my {stuff} in there, {you}. You've done right by it."),
                        format!("I brought the {stuff} in myself, {you}, and I would not have known it. Good {dish}."),
                    ][roll(1, 2)]
                    .clone(),
                    [
                        format!("Bring me more like it and I'll do it again, {me}."),
                        "It was a good haul. Half the work was yours.".to_string(),
                    ][roll(2, 2)]
                    .clone(),
                )
            } else if favorite {
                (
                    [
                        format!("{you}, you made the {dish}. You know it's my favourite."),
                        format!("Nobody does the {dish} like this, {you}."),
                        format!("I'd walk across the island for this {dish}, {you}."),
                    ][roll(1, 3)]
                    .clone(),
                    match fisher {
                        Some(share) => format!(
                            "Thank {} too, for the {}.",
                            first(&self.name(share.who)),
                            self.s.data.resources[share.resource].name
                        ),
                        None => [
                            format!("I had a feeling you'd be in, {me}."),
                            "Then have another before it's gone.".to_string(),
                            format!("You say that every time, {me}. Sit down and eat."),
                            "It's what the stores had. But I did think of you.".to_string(),
                        ][roll(2, 4)]
                        .clone(),
                    },
                )
            } else {
                (
                    if now % 1440 < 14 * 60 {
                        [
                            format!("I woke up hollow, {you}. That put me right."),
                            format!("I needed that, {you}. I was running on nothing."),
                        ][roll(1, 2)]
                        .clone()
                    } else {
                        [
                            format!("First hot thing I've had all day, {you}. Thank you."),
                            format!("I needed that, {you}. I was running on nothing."),
                        ][roll(1, 2)]
                        .clone()
                    },
                    [
                        format!("You look it, {me}. Sit a while."),
                        "That's what it's for.".to_string(),
                    ][roll(2, 2)]
                    .clone(),
                )
            };
            let why = if own_catch.is_some() {
                "it was made from their own catch"
            } else if favorite {
                "it is their favourite"
            } else {
                "they had gone hungry"
            };
            let event = self.log(
                i,
                "kitchen",
                "thanked the cook",
                Some(cook),
                format!("{name} thanked {cook_name} for the {dish}: {why}."),
                Payload::Item {
                    item: pot.dish,
                    container: None,
                    quantity: 1,
                    used: true,
                },
                vec![ate, pot.event],
            );
            if let Some(e) = self.s.event_mut(event) {
                e.said = vec![
                    Line { who: i, text: line },
                    Line { who: cook, text: reply },
                ];
            }
            for (x, y, gain) in [(i, cook, 2), (cook, i, 2)] {
                let a = self.edit(x);
                let bond = a.bonds.entry(y).or_default();
                bond.trust = (bond.trust + gain).min(40);
                bond.familiar += 1;
                if bond.cause == 0 {
                    bond.cause = event;
                }
            }
            self.edit(cook).emotion += 6;
            self.s.kitchen.thanks.push_back((i, cook, now));
            while self.s.kitchen.thanks.len() > 240 {
                self.s.kitchen.thanks.pop_front();
            }
            self.edit(i).emotion += 3;
            if let Some(b) = self.edit(i).bowl.as_mut() {
                b.told = true;
            }
            if let Some(p) = self
                .s
                .kitchen
                .pots
                .iter_mut()
                .rev()
                .find(|p| p.serial == pot.serial)
            {
                p.thanked.push(i);
            }
        }
        self.word_on_the_pot(i, &pot, ate);
        if pot.done == Some(now) && pot.left == 0 {
            let fed = pot.eaters.len();
            let place = self.s.data.rooms[room].name.clone();
            self.log(
                i,
                "kitchen",
                "pot empty",
                Some(cook),
                if cook == i {
                    format!(
                        "{name} had the last {unit} of their own {dish} at {place}. It fed {fed} since {}.",
                        clock(pot.ready)
                    )
                } else {
                    format!(
                        "{name} had the last {unit} of {cook_name}'s {dish} at {place}. It fed {fed} since {}.",
                        clock(pot.ready)
                    )
                },
                Payload::Item {
                    item: pot.dish,
                    container: None,
                    quantity: pot.bowls,
                    used: true,
                },
                vec![ate, pot.event],
            );
        }
    }

    /// Dawn: yesterday's count is kept, and a pot that has sat through a whole
    /// day is cleared away.
    pub(super) fn turn_kitchens(&mut self) {
        let now = self.s.clock.now;
        let k = &mut self.s.kitchen;
        for tally in &mut k.tally {
            tally.bowls = [0, tally.bowls[0]];
            tally.shelf = [0, tally.shelf[0]];
        }
        k.landings.retain(|l| now.saturating_sub(l.at) < 1440 + 720);
        // A pot that has sat through a whole day is cleared away, and so is
        // whatever the counter itself no longer has servings for.
        let mut room: Vec<usize> = self.s.stock.clone();
        for pot in k.pots.iter_mut().rev() {
            if pot.done.is_some() {
                continue;
            }
            let keep = if now.saturating_sub(pot.on) > 1440 + 720 {
                0
            } else {
                pot.left.min(room[pot.counter])
            };
            room[pot.counter] -= keep;
            if keep < pot.left {
                pot.cleared = pot.left - keep;
                pot.left = keep;
                if keep == 0 {
                    pot.done = Some(now);
                }
            }
        }
    }

    /// A counter's pots for an inspector: what is cooking or still being
    /// eaten, then the last one finished today.
    pub fn table_cards(&self, counter: Id) -> Vec<Card> {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let k = &self.s.kitchen;
        let finished = k
            .pots
            .iter()
            .rev()
            .find(|p| p.counter == counter && p.done.is_some_and(|at| at / 1440 == now / 1440));
        k.table(counter)
            .chain(finished)
            .map(|p| {
                let item = &d.items[p.dish];
                let unit = serving(&item.key);
                let status = if p.done.is_some() {
                    format!("finished; it fed {}", p.eaters.len())
                } else if p.ready > now {
                    format!(
                        "on the stove, ready at {}{}",
                        clock(p.ready),
                        p.taste.aside().map_or(String::new(), |t| format!(" ({t})"))
                    )
                } else if let Some(short) = self.table_short_line(counter) {
                    short
                } else {
                    format!(
                        "{} left of {}{}",
                        plural(p.left, unit),
                        p.bowls,
                        p.taste.aside().map_or(String::new(), |t| format!(" ({t})"))
                    )
                };
                Card {
                    cook: p.cook,
                    event: p.event,
                    title: p.title(d),
                    status,
                    origin: p.origin(d, now),
                    story: p.story(d, now),
                    live: p.done.is_none(),
                }
            })
            .collect()
    }

    /// What food has to do with one resident lately, in plain sentences, each
    /// with the person it leads to: the bowl they last had, the pots they
    /// cooked and the pots their catch went into.
    pub fn food_lines(&self, who: Id) -> Vec<(String, Option<Id>)> {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let recent = |at: Minute| now.saturating_sub(at) < 1440;
        let mut lines = vec![];
        // A bowl given up across the table, or one given up for them.
        for (text, other, _) in self.last_bowl_lines(who) {
            lines.push((text, Some(other)));
        }
        // A bowl on its way to someone, or one that was brought.
        if let Some(c) = self.get(who).carrying {
            let to = &d.people[c.to].name;
            lines.push((
                if c.took.is_some() {
                    let whose = if c.cook == who {
                        "their own".to_string()
                    } else {
                        format!("{}'s", d.people[c.cook].name)
                    };
                    format!(
                        "Is carrying a {} of {whose} {} to {to}.",
                        crate::carried::unit_of(d, c.dish),
                        dish_name(d, c.dish)
                    )
                } else {
                    format!(
                        "Is on the way to {} to fetch {to} something to eat.",
                        d.rooms[d.objects[c.counter].room].name
                    )
                },
                Some(c.to),
            ));
        }
        for run in self
            .s
            .kitchen
            .runs
            .iter()
            .rev()
            .filter(|r| (r.who == who || r.to == who) && r.end.is_some_and(|(at, _)| recent(at)))
            .take(2)
        {
            let Some((at, end)) = run.end else { continue };
            let Some((_, cook, dish)) = run.bowl else { continue };
            use crate::carried::End;
            if !matches!(end, End::Given | End::Later) {
                continue;
            }
            let unit = crate::carried::unit_of(d, dish);
            let dish = dish_name(d, dish);
            let whose = |me: Id| {
                if cook == me {
                    "their own".to_string()
                } else {
                    format!("{}'s", d.people[cook].name)
                }
            };
            let from = &d.rooms[d.objects[run.counter].room].name;
            lines.push(if run.who == who {
                (
                    format!(
                        "Carried a {unit} of {} {dish} from {from} to {}, {} at {}.",
                        whose(who),
                        d.people[run.to].name,
                        when(now, at),
                        clock(at)
                    ),
                    Some(run.to),
                )
            } else {
                (
                    format!(
                        "{} brought them a {unit} of {} {dish} from {from}, {} at {}.",
                        d.people[run.who].name,
                        whose(who),
                        when(now, at),
                        clock(at)
                    ),
                    Some(run.who),
                )
            });
        }
        if let Some(bowl) = self.get(who).bowl.filter(|b| recent(b.at) && b.by.is_none())
            && let Some(pot) = self.s.kitchen.pot(bowl.pot)
        {
            let place = &d.rooms[d.objects[pot.counter].room].name;
            let whose = if pot.cook == who {
                format!("their own {}", dish_name(d, pot.dish))
            } else {
                pot.title(d)
            };
            let origin = match pot.from.iter().find(|s| s.who == who) {
                Some(share) => format!(
                    ", made with the {} they brought in themselves",
                    d.resources[share.resource].name
                ),
                None => pot
                    .origin(d, now)
                    .map_or(String::new(), |o| format!(", made with {o}")),
            };
            lines.push((
                format!(
                    "Last ate {whose} at {place}, {} at {}{origin}.",
                    when(now, bowl.at),
                    clock(bowl.at)
                ),
                (pot.cook != who).then_some(pot.cook),
            ));
        }
        for pot in self
            .s
            .kitchen
            .pots
            .iter()
            .rev()
            .filter(|p| p.cook == who && recent(p.on))
            .take(2)
        {
            let dish = dish_name(d, pot.dish);
            let unit = serving(&d.items[pot.dish].key);
            lines.push((
                if pot.ready > now {
                    format!("Has {} {dish} on the stove.", vessel(&d.items[pot.dish].key))
                } else if pot.eaters.is_empty() {
                    format!("Cooked {dish} {}; nobody has had any yet.", when(now, pot.on))
                } else {
                    format!(
                        "Cooked {dish} {}; {} eaten it{}.",
                        when(now, pot.on),
                        if pot.eaters.len() == 1 {
                            "one person has".to_string()
                        } else {
                            format!("{} people have", pot.eaters.len())
                        },
                        if pot.done.is_some() {
                            String::new()
                        } else {
                            format!(", {} left", plural(pot.left, unit))
                        }
                    )
                },
                None,
            ));
        }
        for pot in self
            .s
            .kitchen
            .pots
            .iter()
            .rev()
            .filter(|p| p.cook != who && recent(p.on) && p.from.iter().any(|s| s.who == who))
            .take(2)
        {
            let share = pot.from.iter().find(|s| s.who == who).unwrap();
            lines.push((
                format!(
                    "The {} they brought in {} went into {} at {}{}.",
                    d.resources[share.resource].name,
                    when(now, share.at),
                    pot.title(d),
                    d.rooms[d.objects[pot.counter].room].name,
                    match pot.eaters.len() {
                        0 => String::new(),
                        1 => "; one person has eaten it".into(),
                        n => format!("; {n} people have eaten it"),
                    }
                ),
                Some(pot.cook),
            ));
        }
        lines
    }

    /// What is on a counter's table, said plainly, for inspectors: one line
    /// per pot, the one being eaten first.
    pub fn table_lines(&self, counter: Id) -> Vec<String> {
        let now = self.s.clock.now;
        let d = &self.s.data;
        self.s
            .kitchen
            .table(counter)
            .map(|p| {
                let item = &d.items[p.dish];
                let unit = serving(&item.key);
                let origin = p
                    .origin(d, now)
                    .map_or(String::new(), |o| format!(" Made with {o}."));
                if p.ready > now {
                    format!(
                        "{} has {} {} on; ready at {}.{origin}",
                        d.people[p.cook].name,
                        vessel(&item.key),
                        dish_name(d, p.dish),
                        clock(p.ready)
                    )
                } else {
                    format!(
                        "{}, cooked {}: {} left of {}.{origin}",
                        p.title(d),
                        when(now, p.on),
                        plural(p.left, unit),
                        p.bowls
                    )
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_for_dishes() {
        assert_eq!(vessel("shellfish-stew"), "a pot of");
        assert_eq!(serving("groundfish-chowder"), "bowl");
        assert_eq!(vessel("pantry-bread"), "a tray of");
        assert_eq!(serving("pan-fried-groundfish"), "plate");
        assert_eq!(when(1440 + 600, 500), "yesterday morning");
        assert_eq!(when(600, 500), "this morning");
    }

    /// Reading aid: one pot's cook, its fisher and one of its diners, each in
    /// their own diary.
    #[test]
    #[ignore]
    fn diaries() {
        let mut sim = Sim::new(42, ISLAND);
        sim.advance(1440 + 13 * 60 + 30);
        let pot = sim
            .kitchens()
            .pots
            .iter()
            .rev()
            .find(|p| !p.from.is_empty() && p.eaters.len() > 3)
            .cloned()
            .expect("a pot made from a catch");
        let people = [pot.cook, pot.from[0].who, pot.eaters[0], *pot.eaters.last().unwrap()];
        for who in people {
            println!("DIARY of {}", sim.name(who));
            for line in crate::narrative::Follow::recent(&sim, who).lines() {
                println!("  {line}");
            }
        }
    }

    /// Five seeds, five days each, with the island's own audit.
    #[test]
    #[ignore]
    fn seeds() {
        for seed in [3, 5, 7, 11, 42] {
            let mut sim = Sim::new(seed, ISLAND);
            sim.advance(5 * 1440);
            assert!(sim.audit().is_empty(), "seed {seed}");
            let (bowls, shelf) = sim
                .kitchens()
                .tally
                .iter()
                .fold((0, 0), |(b, s), t| (b + t.bowls[1], s + t.shelf[1]));
            println!(
                "SEED {seed}: {} pots; yesterday {bowls} bowls from pots, {shelf} meals off a shelf",
                sim.kitchens().pots.len()
            );
            for pot in sim.kitchens().pots.iter() {
                assert!(pot.left <= pot.bowls && pot.eaters.len() <= pot.bowls);
            }
        }
    }

    /// Reading aid: every pot of the first days, what went into it, who ate
    /// it and what was said over it, then how many meals had a cook.
    #[test]
    #[ignore]
    fn pots() {
        let mut sim = Sim::new(42, ISLAND);
        let d = sim.state().data.clone();
        let mut seen = 0;
        let days = 4;
        for step in 1..=days * 48 {
            sim.advance(step * 30);
            for e in sim.state().events.iter().filter(|e| e.id > seen) {
                if e.system == "kitchen" {
                    println!(
                        "KITCHEN d{} {} [{}] {}",
                        e.time / 1440,
                        clock(e.time),
                        e.kind,
                        e.detail
                    );
                    for line in &e.said {
                        println!("  SAID {}: {}", first(&d.people[line.who].name), line.text);
                    }
                }
            }
            seen = sim.state().events.back().map_or(seen, |e| e.id);
            if step % 48 == 47 {
                for (k, o) in d.objects.iter().enumerate() {
                    let t = sim.kitchens().tally.get(k).copied().unwrap_or_default();
                    println!(
                        "TALLY d{} {} ({}): {} from pots, {} off the shelf",
                        step / 48,
                        o.key,
                        d.rooms[o.room].name,
                        t.bowls[0],
                        t.shelf[0]
                    );
                    for line in sim.table_lines(k) {
                        println!("  TABLE {line}");
                    }
                }
            }
        }
        let now = sim.state().clock.now;
        for pot in sim.kitchens().pots.iter() {
            println!("POT {} {}", pot.serial, pot.title(&d));
            for line in pot.story(&d, now) {
                println!("  {line}");
            }
        }
        assert!(sim.audit().is_empty(), "clean island");
    }
}
