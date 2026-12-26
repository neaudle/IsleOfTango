//! Standing over the pot.
//!
//! A pot put on a stove (`kitchen.rs`) is not finished by the clock alone.
//! Its cook seasons it a few minutes in, and later has to mind the heat:
//! hold a pot at a simmer, a tray at a steady oven, a pan hot without
//! burning. Each of the two is a moment that can go well or badly, by the
//! cook's own hand: a practised cook rarely slips, a new one sometimes
//! does, and a cook who has been called away from the stove leaves it to
//! itself. What happens is real. A pot that catches on the bottom loses
//! servings the table was counting on and comes late; a heavy hand with the
//! salt is tasted by everyone who eats it; one that goes exactly right is
//! remembered by the people who had it and by the cook.
//!
//! The observer can take the spoon ([`Sim::take_spoon`]): the island then
//! waits a few minutes at each of the two moments for the observer's own
//! seasoning and minding ([`Sim::stove_play`]), and the cook does it alone
//! if no answer comes.

use super::*;
use crate::kitchen::{How, Pot, dish_name};

/// Minutes after the pot goes on: the seasoning, then the heat.
pub const STEPS: [Minute; 2] = [4, 16];
/// The step before either: what to make, while nothing is seasoned yet.
/// Only the observer is ever waited on for it.
pub const DISH: usize = 2;
/// A pot with less time on the stove than this is not stood over.
const FULL: Minute = 25;
/// Minutes the island waits on the observer at each step.
const PATIENCE: u8 = 4;
/// A caught pot comes to the table this much later.
const LATE: Minute = 10;

/// What the dish is cooked on or in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fire {
    Pot,
    Oven,
    Pan,
}

impl Fire {
    /// A cold dish has no fire and nobody stands over it.
    pub fn of(key: &str) -> Option<Fire> {
        match crate::kitchen::vessel(key) {
            "a pot of" => Some(Fire::Pot),
            "a tray of" => Some(Fire::Oven),
            "a pan of" => Some(Fire::Pan),
            _ => None,
        }
    }

    /// "the simmer": the second step.
    pub fn heat(self) -> &'static str {
        match self {
            Fire::Pot => "the simmer",
            Fire::Oven => "the bake",
            Fire::Pan => "the frying",
        }
    }

    /// "pot", "tray", "pan".
    pub fn vessel(self) -> &'static str {
        match self {
            Fire::Pot => "pot",
            Fire::Oven => "tray",
            Fire::Pan => "pan",
        }
    }

    /// "catch on the bottom": what the dish does when the heat is lost hold of.
    fn catch(self) -> &'static str {
        match self {
            Fire::Pot => "catch on the bottom",
            Fire::Oven => "burn in the oven",
            Fire::Pan => "burn in the pan",
        }
    }

    /// "caught on the bottom".
    pub fn caught(self) -> &'static str {
        match self {
            Fire::Pot => "caught on the bottom",
            Fire::Oven => "burnt in the oven",
            Fire::Pan => "burnt in the pan",
        }
    }

    /// "never off a simmer": the heat held exactly.
    fn exact(self) -> &'static str {
        match self {
            Fire::Pot => "never off a simmer",
            Fire::Oven => "out of the oven at the very minute",
            Fire::Pan => "off the heat at the very moment",
        }
    }

    /// What a mark at a step was, in a few words.
    pub fn mark_words(self, step: usize, mark: u8) -> &'static str {
        match (step, mark, self) {
            (0, 0, _) => "far too much salt",
            (0, 1, _) => "seasoned by guesswork",
            (0, 2, _) => "seasoned well",
            (0, _, _) => "seasoned exactly",
            (_, 0, _) => self.caught(),
            (_, 1, Fire::Pot) => "it never held a simmer",
            (_, 1, Fire::Oven) => "pale in the middle",
            (_, 1, Fire::Pan) => "the pan was never hot enough",
            (_, 2, Fire::Pot) => "simmered well",
            (_, 2, Fire::Oven) => "baked well",
            (_, 2, Fire::Pan) => "fried well",
            _ => self.exact(),
        }
    }
}

/// How a pot came out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Taste {
    /// Nothing anyone would remark on.
    #[default]
    Plain,
    /// Well made.
    Good,
    /// Seasoned exactly and the heat never lost hold of.
    Fine,
    /// Too much salt.
    Salty,
    /// It caught on the bottom, or burnt.
    Caught,
}

impl Taste {
    /// A few words for a status line, when there is something to say.
    pub fn aside(self) -> Option<&'static str> {
        match self {
            Taste::Plain => None,
            Taste::Good => Some("it came out well"),
            Taste::Fine => Some("it came out exactly right"),
            Taste::Salty => Some("too much salt in it"),
            Taste::Caught => Some("it caught, and some was lost"),
        }
    }

    pub fn of(marks: &[u8]) -> Taste {
        match *marks {
            [_, 0] => Taste::Caught,
            [0, _] | [0] => Taste::Salty,
            [3, 3] => Taste::Fine,
            [a, b] if a + b >= 4 => Taste::Good,
            _ => Taste::Plain,
        }
    }
}

/// What a cook has made of the pots they stood over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CookLog {
    /// Pots seen through both steps.
    pub pots: u32,
    pub fine: u32,
    pub salty: u32,
    pub caught: u32,
}

/// The step of a pot that waits on the observer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Wait {
    serial: u32,
    step: usize,
    waited: u8,
}

/// A dish the cook could make instead, and what speaks for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub dish: Id,
    pub name: String,
    /// The one already on.
    pub on: bool,
    /// Plain reasons, the strongest first.
    pub why: Vec<String>,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

impl Pot {
    /// The fire this pot is stood over, when it is one a cook stands over.
    pub fn fire(&self, d: &Content) -> Option<Fire> {
        (self.how == How::Stove && self.ready >= self.on + FULL)
            .then(|| Fire::of(&d.items[self.dish].key))
            .flatten()
    }

    /// The step still to come, and when it is due.
    fn next_step(&self, d: &Content) -> Option<(usize, Minute)> {
        let step = self.marks.len();
        (step < STEPS.len() && self.done.is_none() && self.fire(d).is_some())
            .then(|| (step, self.on + STEPS[step]))
    }

    /// How the minding went, for the pot's story.
    pub(crate) fn minding(&self, d: &Content) -> Vec<String> {
        let Some(fire) = Fire::of(&d.items[self.dish].key) else {
            return vec![];
        };
        let cook = first(&d.people[self.cook].name);
        let unit = crate::kitchen::serving(&d.items[self.dish].key);
        let mut lines = match self.marks[..] {
            [] => vec![],
            [a] => vec![format!("{cook} has seasoned it: {}.", fire.mark_words(0, a))],
            [a, b, ..] => vec![match self.taste {
                Taste::Fine => format!(
                    "{cook} got it exactly right: seasoned to the grain and {}.",
                    fire.exact()
                ),
                Taste::Caught => format!(
                    "It {} while {cook} had it on. {} lost to the {}, and it came to the table late.",
                    fire.caught(),
                    match self.lost {
                        1 => format!("One {unit} was"),
                        n => format!("{n} {unit}s were"),
                    },
                    fire.vessel()
                ),
                Taste::Salty => format!("{cook} was heavy-handed with the salt."),
                _ => format!(
                    "{cook} stood over it: {}, {}.",
                    fire.mark_words(0, a),
                    fire.mark_words(1, b)
                ),
            }],
        };
        if let Some((extra, salt)) = self.stretch {
            let why = if salt == 0 { "to save it from too much salt" } else { "to make it go further" };
            lines.insert(0, format!("{cook} mixed in {extra} more unseasoned servings {why}."));
        }
        lines
    }
}

/// The mark a hand of this skill earns on a roll of 0 to 99.
pub(crate) fn mark_by(skill: u64, roll: u64) -> u8 {
    let slip = 10u64.saturating_sub(skill / 8).max(2);
    let rough = slip + 34u64.saturating_sub(skill / 3);
    let exact = 100u64.saturating_sub(skill / 2 + 4);
    match roll {
        r if r < slip => 0,
        r if r < rough => 1,
        r if r < exact => 2,
        _ => 3,
    }
}

impl Sim {
    pub fn cook_log(&self, i: Id) -> CookLog {
        self.s.kitchen.cooks.get(&i).copied().unwrap_or_default()
    }

    /// How sure a hand this resident has at a stove, 15 to 90: what they
    /// came with, and two points for every pot they have seen through.
    pub fn cook_skill(&self, i: Id) -> u32 {
        let role = self.s.data.people[i].role.to_lowercase();
        let trade = if role.contains("cook") || role.contains("baker") { 10 } else { 0 };
        let born = 15 + (draw(self.s.seed, i, 60_113) % 26) as u32;
        born + trade + (self.cook_log(i).pots * 2).min(40)
    }

    /// The cook is at the stove: at work in the pot's own room.
    fn at_stove(&self, pot: &Pot) -> bool {
        let a = self.get(pot.cook);
        a.act == Act::Work && a.room == self.s.data.objects[pot.counter].room
    }

    /// What the cook's own hand makes of a step.
    fn own_mark(&self, pot: &Pot, step: usize) -> u8 {
        let roll = draw(self.s.seed, pot.cook, u64::from(pot.serial) * 7 + step as u64) % 100;
        if !self.at_stove(pot) {
            // Nobody is standing over it.
            return match step {
                0 => 1,
                _ => u8::from(roll >= 45),
            };
        }
        mark_by(u64::from(self.cook_skill(pot.cook) + self.steady_bonus()), roll)
    }

    /// The pot this resident is standing over, while a step is still to come.
    pub fn stove_pot(&self, i: Id) -> Option<&Pot> {
        let d = &self.s.data;
        self.s
            .kitchen
            .pots
            .iter()
            .rev()
            .take(12)
            .find(|p| p.cook == i && p.next_step(d).is_some() && self.at_stove(p))
    }

    /// The newest pot this resident stood over, for a card.
    pub fn last_pot(&self, i: Id) -> Option<&Pot> {
        let d = &self.s.data;
        self.s
            .kitchen
            .pots
            .iter()
            .rev()
            .take(60)
            .find(|p| p.cook == i && p.fire(d).is_some())
    }

    /// Everyone standing over a pot with a step still to come, the soonest
    /// step first.
    pub fn stove_cooks(&self) -> Vec<Id> {
        let d = &self.s.data;
        let mut v: Vec<(Minute, Id)> = self
            .s
            .kitchen
            .pots
            .iter()
            .rev()
            .take(12)
            .filter(|p| self.at_stove(p))
            .filter_map(|p| Some((p.next_step(d)?.1, p.cook)))
            .collect();
        v.sort();
        let mut seen = vec![];
        v.retain(|x| {
            !seen.contains(&x.1) && {
                seen.push(x.1);
                true
            }
        });
        v.into_iter().map(|x| x.1).collect()
    }

    /// Whose spoon the observer has taken.
    pub fn stove_hand(&self) -> Option<Id> {
        self.stove_hand
    }

    /// The cook whose pot waits on the observer, and the step it is at.
    pub fn stove_waiting(&self) -> Option<(Id, usize)> {
        let wait = self.stove_wait?;
        Some((self.stove_hand?, wait.step))
    }

    /// The observer takes the spoon of someone standing over a pot. When
    /// nothing is seasoned yet there is still time to make something else,
    /// and the island waits on that choice first.
    pub fn take_spoon(&mut self, i: Id) -> Result<(), String> {
        let Some(pot) = self.stove_pot(i) else {
            return Err("They have nothing on the stove that still wants minding.".into());
        };
        let (serial, open) = (
            pot.serial,
            pot.marks.is_empty() && self.s.clock.now < pot.on + STEPS[0],
        );
        self.stove_hand = Some(i);
        self.stove_wait = (open && self.stove_menu(i).len() > 1).then_some(Wait {
            serial,
            step: DISH,
            waited: 0,
        });
        Ok(())
    }

    /// What this cook could have on instead, the dish already on first.
    pub fn stove_menu(&self, i: Id) -> Vec<Choice> {
        let Some(pot) = self.stove_pot(i).filter(|p| p.marks.is_empty()) else {
            return vec![];
        };
        let d = &self.s.data;
        let room = d.objects[pot.counter].room;
        let district = d.district(room);
        let on_table: Vec<Id> = self
            .s
            .kitchen
            .table(pot.counter)
            .filter(|p| p.serial != pot.serial)
            .map(|p| p.dish)
            .collect();
        let locals: Vec<Id> = (0..d.people.len())
            .filter(|&p| {
                d.people[p].is_active()
                    && d.people[p].machine.is_none()
                    && d.district(d.people[p].home) == district
            })
            .collect();
        let favourites: Vec<Option<Id>> = locals.iter().map(|&p| self.favorite_meal(p)).collect();
        let mut menu: Vec<Choice> = d.objects[pot.counter]
            .resolved_meals
            .iter()
            .copied()
            .filter(|&m| m == pot.dish || Fire::of(&d.items[m].key).is_some())
            .map(|m| {
                let mut why = vec![];
                if m == pot.dish {
                    if let Some(origin) = pot.origin(d, self.s.clock.now) {
                        why.push(format!("Made with {origin}."));
                    }
                } else if let Some(fresh) = self.fresh_for(pot.counter, m) {
                    why.push(format!("There is {fresh} to make it with."));
                }
                let fond: Vec<&str> = locals
                    .iter()
                    .zip(&favourites)
                    .filter(|&(&p, &f)| f == Some(m) && p != i)
                    .map(|(&p, _)| first(&d.people[p].name))
                    .collect();
                match fond.as_slice() {
                    [] => {}
                    [one] => why.push(format!("It is {one}'s favourite.")),
                    [one, two] => why.push(format!("It is the favourite of {one} and {two}.")),
                    [one, two, rest @ ..] => why.push(format!(
                        "It is the favourite of {one}, {two} and {} more around here.",
                        rest.len()
                    )),
                }
                if self.favorite_meal(i) == Some(m) {
                    why.push(format!("It is {}'s own favourite.", first(&d.people[i].name)));
                }
                if on_table.contains(&m) {
                    why.push("There is some on the table already.".into());
                }
                Choice {
                    dish: m,
                    name: dish_name(d, m),
                    on: m == pot.dish,
                    why,
                }
            })
            .collect();
        menu.sort_by_key(|c| !c.on);
        menu
    }

    /// The observer's answer to what should be made: another dish off the
    /// menu, or `None` to leave on what the cook chose.
    pub fn stove_choose(&mut self, i: Id, dish: Option<Id>) -> Result<(), String> {
        let Some(wait) = self
            .stove_wait
            .filter(|w| w.step == DISH && self.stove_hand == Some(i))
        else {
            return Err("It is too late to make something else.".into());
        };
        if let Some(dish) = dish
            && self.stove_menu(i).iter().any(|c| c.dish == dish && !c.on)
        {
            self.swap_dish(wait.serial, dish);
        }
        self.stove_wait = None;
        Ok(())
    }

    pub fn stove_stretch(&mut self, cook: Id, serial: u32) -> Result<(), String> {
        if self.stove_hand != Some(cook)
            || !self.stove_wait.is_some_and(|w| w.serial == serial && w.step == 1)
        {
            return Err("The food is already on the heat.".into());
        }
        self.stretch_batch(serial).ok_or_else(|| "No more to spare in this kitchen.".into())
    }

    /// The observer steps back from the stove.
    pub fn drop_spoon(&mut self) {
        self.stove_hand = None;
        self.stove_wait = None;
    }

    /// What the observer's hand made of the step that is waiting.
    pub fn stove_play(&mut self, i: Id, mark: u8) -> Result<(), String> {
        let Some(wait) = self
            .stove_wait
            .filter(|w| w.step != DISH && self.stove_hand == Some(i))
        else {
            return Err("The stove is not waiting on anyone just now.".into());
        };
        self.stove_wait = None;
        self.mind_step(wait.serial, wait.step, mark.min(3));
        Ok(())
    }

    pub(super) fn stove_deadline(&self) -> u64 {
        let now = self.s.clock.now;
        if self.stove_wait.is_some() {
            return now + 1;
        }
        let d = &self.s.data;
        self.s
            .kitchen
            .pots
            .iter()
            .rev()
            .take(12)
            .filter_map(|p| p.next_step(d))
            .map(|(_, due)| due.max(now + 1))
            .min()
            .unwrap_or(u64::MAX)
    }

    /// Each pot whose step has come is seasoned or minded: by the observer
    /// when they hold that cook's spoon, else by the cook.
    pub(super) fn update_stove(&mut self) {
        let now = self.s.clock.now;
        if self.stove_hand.is_some_and(|i| self.stove_pot(i).is_none()) {
            self.drop_spoon();
        }
        // The choice of dish is only waited on until the seasoning is due.
        if let Some(wait) = self.stove_wait.filter(|w| w.step == DISH) {
            let open = self
                .s
                .kitchen
                .pot(wait.serial)
                .is_some_and(|p| p.marks.is_empty() && now < p.on + STEPS[0]);
            self.stove_wait = (open && wait.waited < PATIENCE).then_some(Wait {
                waited: wait.waited + 1,
                ..wait
            });
        }
        let d = &self.s.data;
        let due: Vec<(u32, usize, Id)> = self
            .s
            .kitchen
            .pots
            .iter()
            .rev()
            .take(12)
            .filter_map(|p| {
                let (step, at) = p.next_step(d)?;
                (at <= now).then_some((p.serial, step, p.cook))
            })
            .collect();
        for (serial, step, cook) in due {
            if self.stove_hand == Some(cook) {
                let waited = self
                    .stove_wait
                    .filter(|w| w.serial == serial && w.step == step)
                    .map_or(0, |w| w.waited);
                if waited < PATIENCE {
                    self.stove_wait = Some(Wait {
                        serial,
                        step,
                        waited: waited + 1,
                    });
                    continue;
                }
                self.stove_wait = None;
            }
            let Some(pot) = self.s.kitchen.pot(serial).cloned() else {
                continue;
            };
            let mark = self.own_mark(&pot, step);
            // A practiced cook tastes before heating, even after a handoff.
            if step == 1 && pot.taste == Taste::Salty && self.at_stove(&pot)
                && self.cook_skill(cook) >= 40
            {
                self.stretch_batch(serial);
            }
            self.mind_step(serial, step, mark);
        }
    }

    fn stove_line(&self, i: Id, salt: u64, lines: &[&str]) -> String {
        let turn = u64::from(self.cook_log(i).pots);
        let pick = (draw(self.s.seed, i, salt * 7919 + self.s.clock.now) >> 7) + turn;
        lines[(pick % lines.len() as u64) as usize].to_string()
    }

    /// Someone else awake in the room who could say a word.
    fn stove_witness(&self, room: Id, cook: Id) -> Option<Id> {
        self.present[room].iter().copied().find(|&p| {
            p != cook
                && !matches!(self.get(p).act, Act::Sleep | Act::Travel)
                && self.s.data.people[p].machine.is_none()
                && self.s.data.people[p].age >= 10
        })
    }

    /// Records a step and, after the second, how the pot came out.
    fn mind_step(&mut self, serial: u32, step: usize, mark: u8) {
        let now = self.s.clock.now;
        let Some(at) = self.s.kitchen.pots.iter().rposition(|p| p.serial == serial) else {
            return;
        };
        if self.s.kitchen.pots[at].marks.len() != step {
            return;
        }
        let Some(fire) = self.s.kitchen.pots[at].fire(&self.s.data) else {
            return;
        };
        self.s.kitchen.pots[at].marks.push(mark);
        let taste = Taste::of(&self.s.kitchen.pots[at].marks);
        self.s.kitchen.pots[at].taste = taste;
        let pot = self.s.kitchen.pots[at].clone();
        let cook = pot.cook;
        let room = self.s.data.objects[pot.counter].room;
        let place = self.s.data.rooms[room].spoken();
        let name = self.name(cook);
        let dish = dish_name(&self.s.data, pot.dish);
        let payload = Payload::Item {
            item: pot.dish,
            container: None,
            quantity: pot.bowls,
            used: false,
        };
        let witness = self.stove_witness(room, cook).filter(|_| self.at_stove(&pot));
        let me = first(&name).to_string();
        let vessel = fire.vessel();
        if step == 0 {
            if mark == 0 {
                let event = self.log(
                    cook,
                    "kitchen",
                    "pot salty",
                    witness,
                    format!("{name} was heavy-handed with the salt in the {dish} at {place}."),
                    payload,
                    vec![pot.event],
                );
                let mut said = vec![Line {
                    who: cook,
                    text: self.stove_line(
                        cook,
                        1,
                        &[
                            "Oh, no. That was the whole spoon.",
                            "Too much. That is far too much.",
                            "The lid came off the salt. Of course it did.",
                        ],
                    ),
                }];
                if let Some(w) = witness {
                    said.push(Line {
                        who: w,
                        text: self.stove_line(
                            w,
                            2,
                            &[
                                "It's in now. Say nothing and see who notices.",
                                "They'll drink more tea with it, that's all.",
                                &format!("It's in now, {me}. Nothing to do but serve it."),
                            ],
                        ),
                    });
                }
                if let Some(e) = self.s.event_mut(event) {
                    e.said = said;
                }
                self.edit(cook).emotion -= 4;
                self.s.kitchen.cooks.entry(cook).or_default().salty += 1;
            }
            return;
        }
        let log = self.s.kitchen.cooks.entry(cook).or_default();
        log.pots += 1;
        match taste {
            Taste::Caught => {
                log.caught += 1;
                let lost = (pot.left / 4).clamp(1, 8).min(pot.left);
                {
                    let p = &mut self.s.kitchen.pots[at];
                    p.left -= lost;
                    p.lost = lost;
                    p.ready += LATE;
                    if p.left == 0 {
                        p.done = Some(now);
                    }
                }
                self.s.stock[pot.counter] = self.s.stock[pot.counter].saturating_sub(lost);
                let unit = crate::kitchen::serving(&self.s.data.items[pot.dish].key);
                let event = self.log(
                    cook,
                    "kitchen",
                    "pot caught",
                    witness,
                    format!(
                        "{name} let the {dish} {} at {place}: {} lost to the {vessel}, and it will come to the table ten minutes late.",
                        fire.catch(),
                        match lost {
                            1 => format!("one {unit} was"),
                            n => format!("{n} {unit}s were"),
                        }
                    ),
                    payload,
                    vec![pot.event],
                );
                let mut said = vec![Line {
                    who: cook,
                    text: match fire {
                        Fire::Pot => self.stove_line(
                            cook,
                            3,
                            &[
                                "No, no, no. I only turned my back for a minute.",
                                "Can you smell that? Oh, it's caught.",
                                "That's the bottom gone. Don't scrape it, it'll taint the rest.",
                            ],
                        ),
                        Fire::Oven => self.stove_line(
                            cook,
                            3,
                            &[
                                "No, no, no. I only turned my back for a minute.",
                                "Can you smell that? Oh, the back row's black.",
                                "That oven runs hot at the back. I know it does. I know.",
                            ],
                        ),
                        Fire::Pan => self.stove_line(
                            cook,
                            3,
                            &[
                                "No, no, no. I only turned my back for a minute.",
                                "Can you smell that? Oh, that batch is gone.",
                                "Too hot, too hot. That lot's for the gulls.",
                            ],
                        ),
                    },
                }];
                if let Some(w) = witness {
                    said.push(Line {
                        who: w,
                        text: self.stove_line(
                            w,
                            4,
                            &[
                                &format!("Save what's good. I'll get the {vessel} soaking."),
                                &format!("It happens, {me}. There's most of it left."),
                                "Open the door, let the smoke out. There's most of it left.",
                            ],
                        ),
                    });
                }
                if let Some(e) = self.s.event_mut(event) {
                    e.said = said;
                }
                self.edit(cook).emotion -= 8;
            }
            Taste::Fine => {
                log.fine += 1;
                let nth = log.fine;
                let event = self.log(
                    cook,
                    "kitchen",
                    "pot fine",
                    witness,
                    format!(
                        "{name} got the {dish} at {place} exactly right: seasoned to the grain and {}.",
                        fire.exact()
                    ),
                    payload,
                    vec![pot.event],
                );
                let mut said = vec![Line {
                    who: cook,
                    text: if nth == 1 {
                        self.stove_line(
                            cook,
                            5,
                            &[
                                "Taste that. No, really, taste that. I've never got it like this.",
                                "Well. Look at that. I didn't know I could.",
                                "That's the first one I wouldn't change a thing about.",
                            ],
                        )
                    } else {
                        self.stove_line(
                            cook,
                            5,
                            &[
                                "There. That's how it's meant to be.",
                                "Taste that. I wouldn't change a thing.",
                                "That's the one. Get the plates out.",
                            ],
                        )
                    },
                }];
                if let Some(w) = witness {
                    said.push(Line {
                        who: w,
                        text: self.stove_line(
                            w,
                            6,
                            &[
                                &format!("Oh, that's good, {me}. That's very good."),
                                "Don't tell anyone or there'll be a queue.",
                                "Whatever you did, do it again tomorrow.",
                            ],
                        ),
                    });
                }
                if let Some(e) = self.s.event_mut(event) {
                    e.said = said;
                }
                self.edit(cook).emotion += 8;
            }
            _ => {}
        }
    }

    /// The bowl is eaten: a pot that came out well or badly is felt by
    /// whoever has it, and the first of them to sit near the cook says so.
    pub(super) fn word_on_the_pot(&mut self, i: Id, pot: &Pot, ate: u64) {
        let lift = match pot.taste {
            Taste::Fine => 3,
            Taste::Good => 1,
            Taste::Plain => 0,
            Taste::Salty | Taste::Caught => -2,
        };
        if lift == 0 {
            return;
        }
        self.edit(i).emotion += lift;
        let cook = pot.cook;
        let now = self.s.clock.now;
        let told = self.get(i).bowl.is_some_and(|b| b.told);
        let p = &self.s.data.people[i];
        if pot.remarked
            || told
            || matches!(pot.taste, Taste::Good)
            || cook == i
            || self.get(cook).room != self.get(i).room
            || matches!(self.get(cook).act, Act::Sleep | Act::Travel)
            || p.machine.is_some()
            || p.age < 6
        {
            return;
        }
        let (name, cook_name) = (self.name(i), self.name(cook));
        let (me, you) = (first(&name).to_string(), first(&cook_name).to_string());
        if me == you {
            return;
        }
        let dish = dish_name(&self.s.data, pot.dish);
        let vessel = Fire::of(&self.s.data.items[pot.dish].key).map_or("pot", Fire::vessel);
        let roll = |salt: u64, n: usize| {
            ((draw(self.s.seed, i * 131 + cook, now * 31 + salt) >> 7) % n as u64) as usize
        };
        let (kind, detail, line, reply, trust) = match pot.taste {
            Taste::Fine => (
                "praised the pot",
                format!("{name} told {cook_name} that nothing better than the {dish} had come out of that kitchen."),
                [
                    format!("{you}. What did you do to this? It's the best {dish} I've had here."),
                    format!("Is there more of this, {you}? Don't change anything. Ever."),
                    format!("I was going to eat and go, {you}. Now I'm going to sit here and enjoy it."),
                ][roll(11, 3)]
                .clone(),
                [
                    "I stood over it, that's all. It went right for once.".to_string(),
                    format!("I know. I tasted it. Eat it while it's hot, {me}."),
                    "Tell the others. No, don't, there isn't enough.".to_string(),
                ][roll(12, 3)]
                .clone(),
                2,
            ),
            Taste::Salty => (
                "remarked on the pot",
                format!("{name} told {cook_name} the {dish} was too salty."),
                [
                    format!("Did the lid come off the salt, {you}?"),
                    format!("I'll want the whole kettle after this, {you}."),
                    format!("It's good, {you}. It's very... seasoned."),
                ][roll(11, 3)]
                .clone(),
                [
                    "I know. I know. Drink something with it.".to_string(),
                    format!("One spoon too many, {me}. It won't happen tomorrow."),
                    "You're not the first to say so. I can count.".to_string(),
                ][roll(12, 3)]
                .clone(),
                0,
            ),
            _ => (
                "remarked on the pot",
                format!("{name} told {cook_name} the burning in the {dish} could be tasted."),
                [
                    format!("There's a bit of smoke in this, {you}."),
                    format!("Did this one catch, {you}? I can taste the {vessel}."),
                    format!("Short measure today, {you}?"),
                ][roll(11, 3)]
                .clone(),
                [
                    "It caught. I saved what I could.".to_string(),
                    format!("Don't, {me}. I've had the {vessel} soaking since."),
                    format!("The rest of it is still stuck to the {vessel}."),
                ][roll(12, 3)]
                .clone(),
                0,
            ),
        };
        let event = self.log(
            i,
            "kitchen",
            kind,
            Some(cook),
            detail,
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
        for (x, y) in [(i, cook), (cook, i)] {
            let a = self.edit(x);
            let bond = a.bonds.entry(y).or_default();
            bond.trust = (bond.trust + trust).min(40);
            bond.familiar += 1;
            if bond.cause == 0 {
                bond.cause = event;
            }
        }
        if pot.taste == Taste::Fine {
            self.edit(cook).emotion += 4;
        }
        if let Some(p) = self
            .s
            .kitchen
            .pots
            .iter_mut()
            .rev()
            .find(|p| p.serial == pot.serial)
        {
            p.remarked = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tastes() {
        assert_eq!(Taste::of(&[]), Taste::Plain);
        assert_eq!(Taste::of(&[0]), Taste::Salty);
        assert_eq!(Taste::of(&[2]), Taste::Plain);
        assert_eq!(Taste::of(&[3, 3]), Taste::Fine);
        assert_eq!(Taste::of(&[3, 0]), Taste::Caught);
        assert_eq!(Taste::of(&[0, 3]), Taste::Salty);
        assert_eq!(Taste::of(&[2, 2]), Taste::Good);
        assert_eq!(Taste::of(&[1, 2]), Taste::Plain);
        assert_eq!(Fire::of("mussel-congee"), Some(Fire::Pot));
        assert_eq!(Fire::of("kelp-salad"), None);
    }

    fn first_cook(sim: &mut Sim) -> (Id, u64) {
        let mut m = 0;
        loop {
            m += 1;
            sim.advance(m);
            if let Some(&cook) = sim.stove_cooks().first() {
                return (cook, m);
            }
            assert!(m < 3 * 1440, "nobody cooked in three days");
        }
    }

    /// The observer's hand: the island waits at each step, takes the
    /// answer, and a pot seasoned and minded exactly comes out fine.
    #[test]
    fn a_hand_at_the_stove() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let (cook, mut m) = first_cook(&mut sim);
        let serial = sim.stove_pot(cook).unwrap().serial;
        sim.take_spoon(cook).unwrap();
        assert_eq!(sim.stove_hand(), Some(cook));
        if sim.stove_waiting() == Some((cook, DISH)) {
            sim.stove_choose(cook, None).unwrap();
        }
        for step in 0..2 {
            let mut waited = 0;
            while sim.stove_waiting().is_none() {
                m += 1;
                sim.advance(m);
                waited += 1;
                assert!(waited < 30, "step {step} never waited");
                if sim.stove_waiting() == Some((cook, DISH)) {
                    sim.stove_choose(cook, None).unwrap();
                }
            }
            assert_eq!(sim.stove_waiting(), Some((cook, step)));
            sim.stove_play(cook, 3).unwrap();
            assert_eq!(sim.stove_waiting(), None);
        }
        let pot = sim.kitchens().pot(serial).unwrap().clone();
        assert_eq!(pot.marks, vec![3, 3]);
        assert_eq!(pot.taste, Taste::Fine);
        assert_eq!(sim.cook_log(cook).fine, 1);
        sim.advance(m + 1);
        assert_eq!(sim.stove_hand(), None, "nothing left to mind");
        assert!(sim.stove_play(cook, 3).is_err());
        assert!(sim.audit().is_empty());
    }

    #[test]
    fn experienced_cook_tastes_after_a_handoff() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let (cook, mut m) = first_cook(&mut sim);
        let serial = sim.stove_pot(cook).unwrap().serial;
        sim.s.kitchen.cooks.entry(cook).or_default().pots = 20;
        sim.take_spoon(cook).unwrap();
        if sim.stove_waiting() == Some((cook, DISH)) {
            sim.stove_choose(cook, None).unwrap();
        }
        while sim.stove_waiting().is_none() {
            m += 1;
            assert!(m <= sim.kitchens().pot(serial).unwrap().on + STEPS[0]);
            sim.advance(m);
        }
        sim.stove_play(cook, 0).unwrap();
        sim.drop_spoon();
        sim.advance(m + STEPS[1]);
        let pot = sim.kitchens().pot(serial).unwrap();
        assert!(matches!(pot.stretch, Some((_, 0))));
        assert_eq!(pot.marks.len(), 2);
        assert_ne!(pot.taste, Taste::Salty);
    }

    #[test]
    fn rescue_a_salty_batch() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let (cook, mut m) = first_cook(&mut sim);
        let original = sim.stove_pot(cook).unwrap().clone();
        let serial = original.serial;
        sim.take_spoon(cook).unwrap();
        if sim.stove_waiting() == Some((cook, DISH)) {
            sim.stove_choose(cook, None).unwrap();
        }
        for step in 0..2 {
            while sim.stove_waiting().is_none() {
                m += 1;
                assert!(m < original.ready);
                sim.advance(m);
            }
            assert_eq!(sim.stove_waiting(), Some((cook, step)));
            if step == 0 {
                assert!(sim.stove_stretch(cook, serial).is_err());
                sim.stove_play(cook, 0).unwrap();
            }
        }
        let counter = original.counter;
        let stock = sim.s.stock[counter];
        let reserved = sim.kitchens().table(counter).map(|p| p.left).sum::<usize>();
        let proposal = sim.stove_extra(serial);
        println!("{} making {} at {m}, {} servings, {reserved} reserved of {stock}, extra {proposal:?}",
            sim.name(cook), dish_name(&sim.s.data, original.dish), original.bowls);
        sim.s.stock[counter] = reserved;
        assert!(sim.stove_stretch(cook, serial).is_err());
        sim.s.stock[counter] = stock;
        let (extra, _) = proposal.unwrap();
        sim.stove_stretch(cook, serial).unwrap();
        assert!(sim.stove_stretch(cook, serial).is_err());
        sim.stove_play(cook, 3).unwrap();
        let pot = sim.kitchens().pot(serial).unwrap();
        assert_eq!(pot.taste, Taste::Good);
        assert_eq!(pot.left, original.left + extra);
        assert_eq!(pot.bowls, pot.left);
        assert_eq!(sim.s.stock[counter], stock);
        sim.advance(m + 180);
        let pot = sim.kitchens().pot(serial).unwrap();
        println!("After three hours: {:?}", pot.story(&sim.s.data, sim.s.clock.now));
        assert!(sim.audit().is_empty());
    }

    /// A careless hand: the pot catches, servings are really lost from the
    /// counter, and it comes late.
    #[test]
    fn a_careless_hand_costs_the_table() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let (cook, mut m) = first_cook(&mut sim);
        let before = sim.stove_pot(cook).unwrap().clone();
        sim.take_spoon(cook).unwrap();
        for _ in 0..2 {
            while sim.stove_waiting().is_none_or(|w| w.1 == DISH) {
                if sim.stove_waiting().is_some() {
                    sim.stove_choose(cook, None).unwrap();
                }
                m += 1;
                sim.advance(m);
            }
            let stock = sim.state().stock[before.counter];
            sim.stove_play(cook, 0).unwrap();
            let after = sim.kitchens().pot(before.serial).unwrap();
            if after.marks.len() == 2 {
                assert_eq!(after.taste, Taste::Caught);
                assert!(after.lost > 0 && after.left == before.left - after.lost);
                assert_eq!(after.ready, before.ready + LATE);
                assert_eq!(sim.state().stock[before.counter], stock - after.lost);
            }
        }
        assert_eq!(sim.cook_log(cook).caught, 1);
        assert!(sim.audit().is_empty());
    }

    /// Taking the spoon before anything is seasoned offers the menu; the
    /// dish chosen is the one that is made, and the catch drawn for the
    /// first goes back to the kitchen.
    #[test]
    fn the_dish_can_be_changed_before_the_seasoning() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let mut m = 0;
        let (cook, menu) = loop {
            m += 1;
            sim.advance(m);
            assert!(m < 3 * 1440, "no cook had a choice in three days");
            let Some(&cook) = sim.stove_cooks().first() else {
                continue;
            };
            let menu = sim.stove_menu(cook);
            if menu.len() > 1 {
                break (cook, menu);
            }
        };
        assert!(menu[0].on && menu[1..].iter().all(|c| !c.on));
        for c in &menu {
            println!("{}: {:?}", c.name, c.why);
        }
        let serial = sim.stove_pot(cook).unwrap().serial;
        sim.take_spoon(cook).unwrap();
        assert_eq!(sim.stove_waiting(), Some((cook, DISH)));
        assert!(sim.stove_play(cook, 3).is_err());
        let other = menu[1].dish;
        sim.stove_choose(cook, Some(other)).unwrap();
        assert_eq!(sim.stove_waiting(), None);
        let pot = sim.kitchens().pot(serial).unwrap().clone();
        assert_eq!(pot.dish, other);
        assert!(sim.kitchens().pot_of(pot.event).is_some());
        let e = sim.state().events.iter().find(|e| e.id == pot.event).unwrap();
        println!("{}", e.detail);
        assert!(e.detail.contains("thought better of"));
        assert!(sim.stove_choose(cook, None).is_err());
        sim.advance(m + 40);
        assert_eq!(sim.kitchens().pot(serial).unwrap().marks.len(), 2);
        assert!(sim.audit().is_empty());
    }

    /// A hand that never answers: the cook does it after a few minutes.
    #[test]
    fn an_idle_hand_is_not_waited_on_for_long() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let (cook, m) = first_cook(&mut sim);
        let serial = sim.stove_pot(cook).unwrap().serial;
        sim.take_spoon(cook).unwrap();
        sim.advance(m + 40);
        assert_eq!(sim.kitchens().pot(serial).unwrap().marks.len(), 2);
        assert_eq!(sim.stove_waiting(), None);
    }

    #[test]
    #[ignore = "reading aid, 40 s: how pots come out over eight days"]
    fn pots() {
        for seed in [42, 7] {
            let mut sim = Sim::new(seed, crate::ISLAND);
            let mut seen = 0;
            for hour in 1..=8 * 24 {
                sim.advance(hour * 60);
                for e in sim.state().events.iter().filter(|e| {
                    e.id > seen
                        && e.system == "kitchen"
                        && matches!(
                            e.kind.as_str(),
                            "pot salty" | "pot caught" | "pot fine" | "praised the pot" | "remarked on the pot"
                        )
                }) {
                    println!(
                        "  [{}] day {} {} {}",
                        e.kind,
                        e.time / 1440 + 1,
                        crate::kitchen::clock(e.time),
                        e.detail
                    );
                    for l in &e.said {
                        println!("      {}: {}", sim.name(l.who), l.text);
                    }
                }
                seen = sim.state().events.iter().map(|e| e.id).max().unwrap_or(seen);
            }
            let d = &sim.state().data;
            let pots = &sim.kitchens().pots;
            let minded: Vec<&Pot> = pots.iter().filter(|p| p.marks.len() == 2).collect();
            let count = |t: Taste| minded.iter().filter(|p| p.taste == t).count();
            println!(
                "seed {seed}: {} pots, {} stood over: plain {}, good {}, fine {}, salty {}, caught {}; {} stove pots not minded",
                pots.len(),
                minded.len(),
                count(Taste::Plain),
                count(Taste::Good),
                count(Taste::Fine),
                count(Taste::Salty),
                count(Taste::Caught),
                pots.iter().filter(|p| p.how == How::Stove && p.fire(d).is_none()).count(),
            );
            let mut cooks: Vec<(Id, CookLog)> =
                sim.s.kitchen.cooks.iter().map(|(&i, &l)| (i, l)).collect();
            cooks.sort_by_key(|c| std::cmp::Reverse(c.1.pots));
            for (i, log) in cooks.iter().take(8) {
                println!("  {} skill {} {:?}", sim.name(*i), sim.cook_skill(*i), log);
            }
            assert!(sim.audit().is_empty());
        }
    }
}
