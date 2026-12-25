//! The last bowl of a pot, given up to someone else at the table.
//!
//! People eating from a pot one after another is routine. This is the
//! choice in it: the diner who is about to be served the last bowl looks at
//! who is still waiting, and may say "you have it". They only do so for a
//! reason that is true at that minute: the other brought in the catch it
//! was made from, or cooked it, or it is their favourite, or they are a
//! child, or old, or came in famished, or gave up a bowl of their own for
//! this diner a few days ago. The other answers for themselves: they take
//! it, or will not hear of it, or (between people who are close) the two
//! split it.
//!
//! All of it is real. The one who gives the bowl up eats the pantry's fried rice
//! off the same counter instead, which fills less. The bowl stays in the
//! pot, held for the one it was given to until they are served. A bowl
//! given is remembered: the one who took it is far readier to give up
//! their own to the same person later, and says why.
//!
//! The observer can prompt the same thing with a whisper (`whisper.rs`,
//! `Nudge::Yield`) to someone at a table where there are fewer bowls left
//! than people waiting.
use super::*;
use crate::carried::unit_of;
use crate::dialogue::Line;
use crate::kitchen::{Bowl, Pot, dish_name};
use crate::whisper::Nudge;

/// How many offers the island remembers.
const KEPT: usize = 60;
/// How long a bowl given up stays in the pot for the one it was given to.
const HOLD: Minute = 60;
/// How long a bowl given is owed back.
const OWED_FOR: Minute = 6 * 1440;
/// Nobody makes a habit of it: one offer a person in this long.
const APART: Minute = 20 * 60;
/// Hunger from which a diner is seen to have come in famished.
const FAMISHED: i32 = 300;

/// Why the diner thought the other should have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reason {
    /// Their catch is in the pot and they have not tasted it.
    OwnCatch,
    /// They cooked it and have not had any.
    Cook,
    /// They gave up a bowl for this diner not long ago.
    Owed,
    Child,
    /// It is their favourite dish.
    Favourite,
    Famished,
    Elder,
    /// The observer whispered it, and nothing else singles them out.
    Asked,
}

/// What the other said to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Took,
    Declined,
    Halved,
}

/// One offer of a last bowl and what came of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub serial: u32,
    pub at: Minute,
    pub giver: Id,
    pub to: Id,
    pub counter: Id,
    pub pot: u32,
    pub cook: Id,
    pub dish: Id,
    pub reason: Reason,
    pub answer: Answer,
    pub event: u64,
    #[serde(default)]
    pub whispered: bool,
    /// What the giver ate instead (or what filled out a bowl split in two).
    pub instead: Id,
    /// When the one it was for was served.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub served: Option<Minute>,
    /// When the kindness was returned, bowl for bowl.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repaid: Option<Minute>,
    /// The whole of it in one plain sentence.
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Line>,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn bowls(n: usize, unit: &str) -> String {
    match n {
        1 => format!("one {unit}"),
        2 => format!("two {unit}s"),
        3 => format!("three {unit}s"),
        4 => format!("four {unit}s"),
        n => format!("{n} {unit}s"),
    }
}

/// "earlier today", "yesterday", "3 days ago".
pub(crate) fn days_ago(now: Minute, at: Minute) -> String {
    match now / 1440 - at / 1440 {
        0 => "earlier today".into(),
        1 => "yesterday".into(),
        n @ 2..=10 => format!(
            "{} days ago",
            ["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"][n as usize - 2]
        ),
        n => format!("{n} days ago"),
    }
}

impl Sim {
    /// The bowl `j` gave up for `i` that has not been returned yet: the
    /// offer's serial and when it was.
    pub(crate) fn owed_bowl(&self, i: Id, j: Id) -> Option<(u32, Minute)> {
        let now = self.s.clock.now;
        self.s
            .kitchen
            .offers
            .iter()
            .rev()
            .find(|o| {
                o.giver == j
                    && o.to == i
                    && o.answer == Answer::Took
                    && o.served.is_some()
                    && o.repaid.is_none()
                    && now < o.at + OWED_FOR
            })
            .map(|o| (o.serial, o.at))
    }

    /// `i` has given `j` a bowl back.
    pub(crate) fn repay_bowl(&mut self, i: Id, j: Id) {
        let now = self.s.clock.now;
        if let Some((serial, _)) = self.owed_bowl(i, j)
            && let Some(o) = self.s.kitchen.offers.iter_mut().find(|o| o.serial == serial)
        {
            o.repaid = Some(now);
        }
    }

    /// Every offer of a last bowl still remembered, oldest first.
    pub fn last_bowls(&self) -> &VecDeque<Offer> {
        &self.s.kitchen.offers
    }

    /// Whether `j` is sitting at this counter with their meal still to come.
    fn waiting_at(&self, j: Id, counter: Id) -> bool {
        let b = self.get(j);
        b.act == Eat
            && b.seat.is_some()
            && b.room == self.s.data.objects[counter].room
            && b.end > self.s.clock.now
    }

    /// Everyone still waiting at this counter, in the order they will be served.
    fn line_at(&self, counter: Id) -> Vec<Id> {
        let room = self.s.data.objects[counter].room;
        let mut line: Vec<Id> = self
            .occupants(room)
            .iter()
            .copied()
            .filter(|&j| self.waiting_at(j, counter))
            .collect();
        line.sort_by_key(|&j| (self.get(j).end, j));
        line
    }

    /// Who the last bowl of this pot is being held for, if it is.
    pub(crate) fn bowl_held_for(&self, pot: u32) -> Option<Id> {
        let now = self.s.clock.now;
        self.s
            .kitchen
            .offers
            .iter()
            .rev()
            .take(12)
            .find(|o| {
                o.pot == pot
                    && o.answer == Answer::Took
                    && o.served.is_none()
                    && now < o.at + HOLD
                    && self.waiting_at_or_due(o.to, o.counter)
            })
            .map(|o| o.to)
    }

    /// Still at the table, counting the minute they are served in.
    fn waiting_at_or_due(&self, j: Id, counter: Id) -> bool {
        let b = self.get(j);
        b.act == Eat
            && b.seat.is_some()
            && b.room == self.s.data.objects[counter].room
            && b.end >= self.s.clock.now
    }

    /// Whether `i` may be served from this pot: there is a bowl in it that is
    /// not being held for someone else.
    pub(crate) fn bowl_free_for(&self, pot: &Pot, i: Id) -> bool {
        pot.left > usize::from(self.bowl_held_for(pot.serial).is_some_and(|j| j != i))
    }

    /// Bowls ready on this counter that nobody has a claim on.
    fn free_bowls(&self, counter: Id) -> usize {
        let now = self.s.clock.now;
        self.s
            .kitchen
            .table(counter)
            .filter(|p| p.ready <= now)
            .map(|p| p.left - usize::from(p.left > 0 && self.bowl_held_for(p.serial).is_some()))
            .sum()
    }

    /// What the one who gives up a bowl eats instead: the pantry's fried rice, or
    /// failing that anything else the counter has.
    fn instead_of(&self, i: Id, counter: Id, dish: Id) -> Option<Id> {
        let d = &self.s.data;
        let menu = &d.objects[counter].resolved_meals;
        menu.iter()
            .copied()
            .find(|&m| m != dish && d.items[m].key == "pantry-fried-rice")
            .or_else(|| self.counter_dish(i, counter).filter(|&m| m != dish))
            .or_else(|| menu.iter().copied().find(|&m| m != dish))
    }

    /// The truest reason `i` has to let `j` have a bowl of this pot.
    fn reason_to_yield(&self, i: Id, j: Id, pot: &Pot) -> Option<Reason> {
        let (a, b) = (self.get(i), self.get(j));
        let (p, q) = (&self.s.data.people[i], &self.s.data.people[j]);
        let tasted = pot.eaters.contains(&j);
        let owed = self.owed_bowl(i, j).is_some();
        if pot.from.iter().any(|s| s.who == j) && !tasted && !pot.from.iter().any(|s| s.who == i) {
            Some(Reason::OwnCatch)
        } else if owed {
            Some(Reason::Owed)
        } else if pot.cook == j && !tasted {
            Some(Reason::Cook)
        } else if q.age < 13 && p.age >= 16 {
            Some(Reason::Child)
        } else if self.favorite_meal(j) == Some(pot.dish) && self.favorite_meal(i) != Some(pot.dish) {
            Some(Reason::Favourite)
        } else if b.hunger >= FAMISHED && b.hunger >= a.hunger + 70 {
            Some(Reason::Famished)
        } else if q.age >= 72 && p.age + 20 <= q.age {
            Some(Reason::Elder)
        } else {
            None
        }
    }

    fn close_to(&self, i: Id, j: Id) -> bool {
        let (p, q) = (&self.s.data.people[i], &self.s.data.people[j]);
        p.home == q.home
            || p.friend == j
            || q.friend == i
            || self
                .get(i)
                .bonds
                .get(&j)
                .is_some_and(|b| b.friends.is_some() || b.romance.is_some())
    }

    fn sour_with(&self, i: Id, j: Id) -> bool {
        [(i, j), (j, i)].iter().any(|&(x, y)| {
            self.get(x)
                .bonds
                .get(&y)
                .is_some_and(|b| b.feud.is_some() || b.rift.is_some())
        })
    }

    /// The whisper "let them have your bowl" fits `i` now for each of these:
    /// `i` is in line for a bowl from the pot and they are not. With each, how
    /// many bowls are left and how many are waiting.
    pub(crate) fn could_yield_to(&self, i: Id) -> Vec<(Id, usize, usize)> {
        let Some(counter) = self.s.data.index.counters[self.get(i).room] else {
            return vec![];
        };
        if !self.waiting_at(i, counter) {
            return vec![];
        }
        let line = self.line_at(counter);
        let left = self.free_bowls(counter);
        let Some(place) = line.iter().position(|&j| j == i) else {
            return vec![];
        };
        if left == 0 || place >= left || line.len() <= left {
            return vec![];
        }
        line[left..]
            .iter()
            .copied()
            .filter(|&j| {
                self.s.data.people[j].machine.is_none()
                    && !self.sour_with(i, j)
                    && !self.just_given(j)
                    && first(&self.name(i)) != first(&self.name(j))
            })
            .map(|j| (j, left, line.len()))
            .collect()
    }

    /// Someone has offered `j` a bowl lately.
    fn just_given(&self, j: Id) -> bool {
        let now = self.s.clock.now;
        self.s.kitchen.offers.iter().any(|o| o.to == j && now < o.at + APART)
    }

    /// The dish and serving `i` is in line for at the counter they sit at.
    pub(crate) fn bowl_in_line(&self, i: Id) -> Option<(String, &'static str)> {
        let now = self.s.clock.now;
        let counter = self.s.data.index.counters[self.get(i).room]?;
        let favorite = self.favorite_meal(i);
        let ready = |p: &&Pot| p.ready <= now && p.left > 0;
        let pot = self
            .s
            .kitchen
            .table(counter)
            .filter(ready)
            .find(|p| Some(p.dish) == favorite)
            .or_else(|| self.s.kitchen.table(counter).find(ready))?;
        Some((dish_name(&self.s.data, pot.dish), unit_of(&self.s.data, pot.dish)))
    }

    /// `i` is about to be served from `pot`. They may give the bowl up to
    /// someone still waiting. Returns what they eat instead when the bowl was
    /// given and taken; `None` when they eat it after all.
    pub(super) fn offer_last_bowl(&mut self, i: Id, counter: Id, pot: u32) -> Option<(Id, Option<u64>)> {
        let now = self.s.clock.now;
        let pot = self.s.kitchen.pot(pot)?.clone();
        let asked = self.get(i).whisper.filter(|w| w.nudge == Nudge::Yield);
        let p = &self.s.data.people[i];
        if p.machine.is_some() || p.age < 12 {
            return None;
        }
        let instead = self.instead_of(i, counter, pot.dish)?;
        let (name, me) = (self.name(i), first(&self.name(i)).to_string());
        let (to, reason) = if let Some(w) = asked {
            if !self.waiting_at(w.peer, counter) || self.sour_with(i, w.peer) || self.just_given(w.peer) {
                let you = first(&self.name(w.peer)).to_string();
                self.told_step(
                    w.serial,
                    if self.just_given(w.peer) {
                        format!("By the time {me} was served, someone else had seen to {you}.")
                    } else {
                        format!("By the time {me} was served, {you} had left the table.")
                    },
                );
                self.close_whisper(i, w.serial);
                return None;
            }
            (w.peer, self.reason_to_yield(i, w.peer, &pot).unwrap_or(Reason::Asked))
        } else {
            let a = self.get(i);
            let d = &self.s.data;
            if pot.left != 1
                || d.items[instead].hunger >= d.items[pot.dish].hunger
                || pot.bowls < 4
                || a.hunger >= FAMISHED + 40
                || self.s.kitchen.offers.iter().any(|o| o.giver == i && now < o.at + APART)
            {
                return None;
            }
            let (j, reason, chance) = self
                .line_at(counter)
                .into_iter()
                .filter(|&j| {
                    j != i
                        && self.s.data.people[j].machine.is_none()
                        && !self.sour_with(i, j)
                        && !self.just_given(j)
                        && first(&self.name(j)) != me
                })
                .filter_map(|j| {
                    let reason = self.reason_to_yield(i, j, &pot)?;
                    let base = match reason {
                        Reason::Owed => 85,
                        Reason::Child => 65,
                        Reason::OwnCatch => 55,
                        Reason::Cook => 50,
                        Reason::Famished => 45,
                        Reason::Favourite | Reason::Asked => 35,
                        Reason::Elder => 28,
                    };
                    let trust = a.bonds.get(&j).map_or(0, |b| b.trust);
                    let close = if self.close_to(i, j) { 15 } else { 0 };
                    Some((j, reason, base + p.community / 3 + trust * 2 + close))
                })
                .max_by_key(|&(j, _, chance)| (chance, std::cmp::Reverse(j)))?;
            let mut chance = chance;
            // Giving up one's own favourite is harder.
            if self.favorite_meal(i) == Some(pot.dish) {
                chance -= 20;
            }
            if a.hunger >= 260 {
                chance -= 15;
            }
            if (draw(self.s.seed, i * 211 + j, now + 41) % 100) as i32 >= chance {
                return None;
            }
            (j, reason)
        };
        let other = self.name(to);
        let you = first(&other).to_string();
        let (q, b) = (&self.s.data.people[to], self.get(to));
        let pick = |salt: u64, n: usize| (draw(self.s.seed, i * 173 + to, now + 600 + salt) % n as u64) as usize;
        // The other answers for themselves.
        let close = self.close_to(i, to);
        let mut no = match reason {
            Reason::Child => 0,
            Reason::Owed => 8,
            Reason::Famished => 10,
            Reason::OwnCatch | Reason::Cook => 18,
            Reason::Favourite => 22,
            Reason::Asked => 28,
            Reason::Elder => 40,
        };
        if b.hunger < 150 && reason != Reason::Child {
            no += 20;
        }
        let roll = (draw(self.s.seed, to * 211 + i, now + 43) % 100) as i32;
        let answer = if roll < no {
            Answer::Declined
        } else if close && !matches!(reason, Reason::Child | Reason::Owed) && roll >= 55 {
            Answer::Halved
        } else {
            Answer::Took
        };
        let d = &self.s.data;
        let dish = dish_name(d, pot.dish);
        let unit = unit_of(d, pot.dish);
        let place = d.rooms[d.objects[counter].room].spoken();
        let loaf = d.items[instead].name.to_lowercase();
        let loaf = if loaf.starts_with("a ") || loaf.starts_with("an ") {
            loaf
        } else {
            format!("the {loaf}")
        };
        let the_loaf = capital(&loaf);
        let last = pot.left == 1;
        let the_last = if last {
            format!("the last {unit}")
        } else {
            format!("their {unit}")
        };
        let whose = if pot.cook == i {
            "their own".to_string()
        } else if pot.cook == to && answer != Answer::Halved {
            format!("{you}'s own")
        } else {
            format!("{}'s", self.name(pot.cook))
        };
        let stuff = pot
            .from
            .iter()
            .find(|s| s.who == to)
            .map_or("catch".to_string(), |s| d.resources[s.resource].name.clone());
        let before = self
            .s
            .kitchen
            .offers
            .iter()
            .rev()
            .find(|o| o.giver == to && o.to == i && o.answer == Answer::Took && o.repaid.is_none())
            .map(|o| (o.serial, o.at, dish_name(d, o.dish), o.event));
        let ago = before.as_ref().map_or("the other day".to_string(), |&(_, at, _, _)| {
            match now / 1440 - at / 1440 {
                0 => "earlier today".into(),
                1 => "yesterday".into(),
                n => days_ago(now, now - n * 1440),
            }
        });
        let offer = match reason {
            _ if !last => [
                format!("There's not enough to go round, {you}. Have mine. I don't know why, I just want you to."),
                format!("{you}, take this one. Something tells me you should have it."),
                format!("Have my {unit}, {you}. I'd sooner you had it than went without."),
            ][pick(1, 3)]
            .clone(),
            Reason::OwnCatch => [
                format!("Last {unit} of the {dish}, {you}, and it's your {stuff} in it. You have it."),
                format!("You brought the {stuff} in, {you}. You're not going without. Take this one."),
            ][pick(1, 2)]
            .clone(),
            Reason::Cook => [
                format!("You made it and haven't had a bite of it yourself, {you}. The last {unit}'s yours."),
                format!("The cook doesn't go without, {you}. Have the last {unit}."),
            ][pick(1, 2)]
            .clone(),
            Reason::Owed => [
                format!("You gave me yours {ago}, {you}. Fair's fair. This one's yours."),
                format!("I haven't forgotten {ago}, {you}. You're having the last {unit} this time."),
            ][pick(1, 2)]
            .clone(),
            Reason::Child => [
                format!("Here, {you}. Last {unit}. You're growing and I'm not."),
                format!("That's the last of the {dish}, {you}, and it's got your name on it."),
            ][pick(1, 2)]
            .clone(),
            Reason::Favourite => [
                format!("That's the last of the {dish}, {you}. I know what it is to you. Go on."),
                format!("It's your favourite, isn't it, {you}? Have it. It's all the same to me."),
            ][pick(1, 2)]
            .clone(),
            Reason::Famished => [
                format!("You look worse off than I am, {you}. Take the last {unit}."),
                format!("When did you last eat, {you}? Have this one. I'll manage."),
            ][pick(1, 2)]
            .clone(),
            Reason::Elder => [
                format!("Last {unit}, {you}. You have it. The fried rice will do me."),
                format!("You have the last of the {dish}, {you}. I'd not enjoy it with you watching."),
                format!("After you, {you}. That's the last {unit} and you've waited long enough for it."),
            ][pick(1, 3)]
            .clone(),
            Reason::Asked => [
                format!("That's the last {unit}, {you}. Have it. I don't know why, I just want you to."),
                format!("{you}, take the last one. Something tells me you should have it."),
            ][pick(1, 2)]
            .clone(),
        };
        let (reply, close_line) = match answer {
            Answer::Took => (
                match reason {
                    Reason::Child => [
                        "Really? Thank you!".to_string(),
                        format!("Thanks, {me}! I'll eat it all."),
                    ][pick(2, 2)]
                    .clone(),
                    Reason::Owed => [
                        "I didn't do it to be paid back. But I won't say no.".to_string(),
                        format!("You remembered. Then we're square, {me}."),
                    ][pick(2, 2)]
                    .clone(),
                    Reason::Famished => [
                        format!("I won't pretend I don't want it. Thank you, {me}."),
                        "Nothing since last night. Bless you.".to_string(),
                    ][pick(2, 2)]
                    .clone(),
                    _ => [
                        format!("You're sure? Then I won't forget it, {me}."),
                        format!("That's good of you, {me}. I'll remember."),
                        "I'd have fought you for it. Thank you.".to_string(),
                        format!("I was trying not to look at it. Thank you, {me}."),
                        format!("I owe you one, {me}. I mean it."),
                    ][pick(2, 5)]
                    .clone(),
                },
                Some(
                    [
                        format!("{the_loaf} will do me."),
                        format!("Eat. I like {loaf} well enough."),
                        "Go on, before it's cold.".to_string(),
                    ][pick(3, 3)]
                    .clone(),
                ),
            ),
            Answer::Declined => (
                match reason {
                    Reason::Elder => [
                        format!("I'm not so old I take food off the young, {me}. Eat."),
                        "Sit down. I've had sixty years of last bowls.".to_string(),
                        format!("Kind of you, {me}, but no. I eat like a bird these days."),
                    ][pick(2, 3)]
                    .clone(),
                    Reason::Cook => "I've been tasting it all morning. It's yours.".to_string(),
                    _ => [
                        format!("No, {me}. You were before me. Eat it while it's hot."),
                        format!("I'll not take it off you. {the_loaf} is fine by me."),
                    ][pick(2, 2)]
                    .clone(),
                },
                None,
            ),
            Answer::Halved => (
                [
                    "Halves. Fetch another spoon.".to_string(),
                    format!("Not all of it. We'll split it, and {loaf} with it."),
                ][pick(2, 2)]
                .clone(),
                Some(["Halves, then.".to_string(), "Go on, then. Halves.".to_string()][pick(3, 2)].clone()),
            ),
        };
        let clause = match reason {
            Reason::OwnCatch => format!("because {you} brought in the {stuff} it was made with"),
            Reason::Cook => format!("because {you} cooked it and had not had any"),
            Reason::Owed => format!("because {you} gave up a {unit} for {me} {ago}"),
            Reason::Child | Reason::Elder => format!("because {you} is {}", q.age),
            Reason::Favourite => format!("because it is {you}'s favourite"),
            Reason::Famished => format!("because {you} had come in famished"),
            Reason::Asked => format!("because {you} would have gone without"),
        };
        let (kind, detail) = match answer {
            Answer::Took => (
                "gave up a bowl",
                format!(
                    "{name} let {other} have {the_last} of {whose} {dish} at {place}, {clause}, and had {loaf} instead."
                ),
            ),
            Answer::Declined => (
                "offered a bowl",
                format!(
                    "{name} offered {other} {the_last} of {whose} {dish} at {place}, {clause}. {you} would not take it."
                ),
            ),
            Answer::Halved => (
                "split a bowl",
                format!(
                    "{name} offered {other} {the_last} of {whose} {dish} at {place}, {clause}. They split it between them, with {loaf} to fill it out."
                ),
            ),
        };
        let mut parents = vec![pot.event];
        if let Some(w) = asked {
            parents.push(w.event);
        }
        if reason == Reason::Owed
            && let Some((_, _, _, event)) = &before
        {
            parents.push(*event);
        }
        let event = self.log(
            i,
            "kitchen",
            kind,
            Some(to),
            detail.clone(),
            Payload::Item {
                item: pot.dish,
                container: None,
                quantity: 1,
                used: false,
            },
            parents,
        );
        let mut said = vec![
            Line { who: i, text: offer },
            Line { who: to, text: reply },
        ];
        if let Some(text) = close_line {
            said.push(Line { who: i, text });
        }
        if let Some(e) = self.s.event_mut(event) {
            e.said = said.clone();
        }
        let (mine, theirs, glad) = match answer {
            Answer::Took => (2, 4, 6),
            Answer::Declined => (1, 1, 2),
            Answer::Halved => (3, 3, 5),
        };
        for (x, y, gain) in [(i, to, mine), (to, i, theirs)] {
            let a = self.edit(x);
            let bond = a.bonds.entry(y).or_default();
            bond.trust = (bond.trust + gain).min(40);
            bond.familiar += 1;
            if bond.cause == 0 {
                bond.cause = event;
            }
            a.emotion += glad;
        }
        if reason == Reason::Owed
            && answer == Answer::Took
            && let Some((serial, _, _, _)) = &before
            && let Some(o) = self.s.kitchen.offers.iter_mut().find(|o| o.serial == *serial)
        {
            o.repaid = Some(now);
        }
        match answer {
            Answer::Took => {
                self.remember(i, event, format!("I gave {other} my {unit} of {dish}."));
                self.remember(to, event, format!("{name} gave me their {unit} of {dish}."));
            }
            Answer::Halved => {
                self.remember(i, event, format!("I split my {unit} of {dish} with {other}."));
                self.remember(to, event, format!("{name} split their {unit} of {dish} with me."));
            }
            Answer::Declined => {}
        }
        if let Some(w) = asked {
            let words: Vec<String> = said.iter().map(|l| format!("\"{}\"", l.text)).collect();
            self.told_step(w.serial, format!("{detail} {}", words.join(" ")));
            if let Some(t) = self.s.whispers.told.iter_mut().find(|t| t.serial == w.serial) {
                t.said = said.clone();
            }
            self.s.whispers.talked += 1;
            self.close_whisper(i, w.serial);
        }
        let k = &mut self.s.kitchen;
        let serial = k.next_offer;
        k.next_offer += 1;
        k.offers.push_back(Offer {
            serial,
            at: now,
            giver: i,
            to,
            counter,
            pot: pot.serial,
            cook: pot.cook,
            dish: pot.dish,
            reason,
            answer,
            event,
            whispered: asked.is_some(),
            instead,
            served: (answer == Answer::Declined).then_some(now),
            repaid: None,
            text: detail,
            said,
        });
        while k.offers.len() > KEPT {
            k.offers.pop_front();
        }
        if let Some(p) = k.pots.iter_mut().rev().find(|p| p.serial == pot.serial) {
            p.given.push((i, to, answer));
        }
        if answer == Answer::Took {
            self.s.kitchen.tally_mut(counter).shelf[0] += 1;
            Some((instead, Some(event)))
        } else {
            None
        }
    }

    /// The pot was empty by the time someone meaning to give their bowl
    /// away was served: the whispered thought ends there.
    pub(super) fn nothing_to_yield(&mut self, i: Id) {
        let Some(w) = self.get(i).whisper.filter(|w| w.nudge == Nudge::Yield) else {
            return;
        };
        let me = first(&self.name(i)).to_string();
        self.told_step(
            w.serial,
            format!("The pot was empty by the time {me} was served. There was no bowl to give."),
        );
        self.close_whisper(i, w.serial);
    }

    /// A diner is being served: the bowl someone gave up for them, or their
    /// half of one, comes first.
    pub(super) fn claim_last_bowl(&mut self, i: Id, counter: Id) -> Option<(Id, Option<u64>)> {
        let now = self.s.clock.now;
        let at = self.s.kitchen.offers.iter().rposition(|o| {
            o.to == i && o.counter == counter && o.served.is_none() && now < o.at + HOLD
        })?;
        let o = self.s.kitchen.offers[at].clone();
        self.s.kitchen.offers[at].served = Some(now);
        match o.answer {
            Answer::Took => {
                if self.s.kitchen.pot(o.pot).is_none_or(|p| p.left == 0) {
                    return None;
                }
                self.s.kitchen.tally_mut(counter).bowls[0] += 1;
                self.take_bowl(i, o.pot)?;
                self.edit(i).bowl = Some(Bowl {
                    pot: o.pot,
                    cook: o.cook,
                    dish: o.dish,
                    at: now,
                    told: false,
                    by: None,
                });
                Some((o.dish, Some(o.event)))
            }
            Answer::Halved => {
                if let Some(p) = self.s.kitchen.pots.iter_mut().rev().find(|p| p.serial == o.pot)
                    && !p.eaters.contains(&i)
                {
                    p.eaters.push(i);
                }
                self.s.kitchen.tally_mut(counter).shelf[0] += 1;
                Some((o.instead, Some(o.event)))
            }
            Answer::Declined => None,
        }
    }

    /// What giving and being given last bowls has to do with one resident
    /// lately, newest first.
    pub fn last_bowl_lines(&self, who: Id) -> Vec<(String, Id, u64)> {
        let now = self.s.clock.now;
        self.s
            .kitchen
            .offers
            .iter()
            .rev()
            .filter(|o| (o.giver == who || o.to == who) && now < o.at + 3 * 1440)
            .take(3)
            .map(|o| {
                let other = if o.giver == who { o.to } else { o.giver };
                let mut text = format!("{} {}", crate::kitchen::when(now, o.at), o.text);
                if o.answer == Answer::Took && o.repaid.is_some() {
                    text.push_str(&format!(
                        " {} has since given one back.",
                        first(&self.name(o.to))
                    ));
                } else if o.answer == Answer::Took && o.to == who {
                    text.push_str(&format!(" {} has not forgotten it.", first(&self.name(who))));
                }
                (capital(&text), other, o.event)
            })
            .collect()
    }

    /// Tables where a whisper could matter this minute: the minute, the
    /// room, someone who is in line for a bowl and would hear a whisper,
    /// someone who will miss out, and a sentence. Shaped like
    /// `plans_ahead` so the observer's "Coming up" can show both.
    pub fn bowls_short(&self) -> Vec<(Minute, Id, Id, Id, String)> {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let mut out = vec![];
        for (counter, o) in d.objects.iter().enumerate() {
            if d.index.counters[o.room] != Some(counter) {
                continue;
            }
            let line = self.line_at(counter);
            let left = self.free_bowls(counter);
            if left == 0 || line.len() <= left {
                continue;
            }
            let Some((who, other)) = line[..left].iter().find_map(|&i| {
                if self.whisper_block(i).is_some() {
                    return None;
                }
                self.could_yield_to(i).first().map(|&(j, _, _)| (i, j))
            }) else {
                continue;
            };
            let Some((dish, unit)) = self.bowl_in_line(who) else {
                continue;
            };
            let (a, b) = (self.name(who), self.name(other));
            out.push((
                now,
                o.room,
                who,
                other,
                format!(
                    "{} of {dish} left at {} and {} waiting. {a} will get one and {b} will not, unless {} hears a whisper.",
                    capital(&bowls(left, unit)),
                    d.rooms[o.room].name,
                    line.len(),
                    first(&a)
                ),
            ));
        }
        out
    }

    /// A line for the table when there are fewer bowls ready than people
    /// waiting: the moment a whisper could matter.
    pub fn table_short_line(&self, counter: Id) -> Option<String> {
        let line = self.line_at(counter);
        let left = self.free_bowls(counter);
        if left == 0 || line.len() <= left {
            return None;
        }
        let now = self.s.clock.now;
        let pot = self.s.kitchen.table(counter).find(|p| p.ready <= now && p.left > 0)?;
        let d = &self.s.data;
        let unit = unit_of(d, pot.dish);
        let last = first(&d.people[*line.last()?].name).to_string();
        Some(format!(
            "{} left and {} waiting. {last} sat down last.",
            capital(&bowls(left, unit)),
            line.len()
        ))
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tell(sim: &Sim, o: &Offer) {
        let d = &sim.state().data;
        println!(
            "OFFER {} d{} {} [{:?}/{:?}{}] {}",
            o.serial,
            o.at / 1440,
            crate::kitchen::clock(o.at),
            o.reason,
            o.answer,
            if o.whispered { ", whispered" } else { "" },
            o.text
        );
        for line in &o.said {
            println!("  SAID {}: {}", first(&d.people[line.who].name), line.text);
        }
        if let Some(at) = o.repaid {
            println!("  REPAID d{} {}", at / 1440, crate::kitchen::clock(at));
        }
    }

    /// Reading aid: every last bowl offered in eight days of seed 42, then
    /// five seeds with counts and the island's own audit.
    #[test]
    #[ignore]
    fn offered() {
        let mut sim = Sim::new(42, ISLAND);
        sim.advance(8 * 1440);
        for o in sim.last_bowls() {
            tell(&sim, o);
        }
        for run in sim.bowl_runs().iter().filter(|r| r.why == crate::carried::Why::Owed) {
            println!("RETURNED d{} {}", run.at / 1440, crate::kitchen::clock(run.at));
            for (at, step) in &run.steps {
                println!("  {} {step}", crate::kitchen::clock(*at));
            }
        }
        if let Some(o) = sim.last_bowls().back() {
            for who in [o.giver, o.to] {
                println!("LINES for {}", sim.name(who));
                for (text, _, _) in sim.last_bowl_lines(who) {
                    println!("  {text}");
                }
            }
        }
        for seed in [3, 5, 7, 11, 42] {
            let mut sim = Sim::new(seed, ISLAND);
            let (mut took, mut no, mut halved, mut repaid, mut total) = (0, 0, 0, 0, 0);
            let mut seen = 0;
            for day in 1..=8 {
                sim.advance(day * 1440);
                for o in sim.last_bowls().iter().filter(|o| o.serial >= seen) {
                    total += 1;
                    match o.answer {
                        Answer::Took => took += 1,
                        Answer::Declined => no += 1,
                        Answer::Halved => halved += 1,
                    }
                }
                seen = sim.last_bowls().back().map_or(seen, |o| o.serial + 1);
            }
            repaid += sim.last_bowls().iter().filter(|o| o.repaid.is_some()).count();
            let unserved = sim
                .last_bowls()
                .iter()
                .filter(|o| o.served.is_none() && sim.state().clock.now > o.at + HOLD)
                .count();
            println!(
                "SEED {seed}: {total} offers in 8 days: {took} taken, {no} declined, {halved} halved; {repaid} repaid; {unserved} never served"
            );
            assert!(sim.audit().is_empty(), "seed {seed}");
        }
    }

    /// Reading aid: the whisper, tried every ten minutes of four days on
    /// whoever it fits.
    #[test]
    #[ignore]
    fn prompted() {
        let mut sim = Sim::new(42, ISLAND);
        let (mut fits, mut made, mut heeded) = (0, 0, 0);
        for step in 1..=4 * 144 {
            sim.advance(step * 10);
            let people: Vec<Id> = sim.active_residents().map(|p| p.id).collect();
            let mut moments = 0;
            for i in people {
                let Some(c) = sim
                    .whisper_choices(i)
                    .into_iter()
                    .find(|c| c.nudge == Nudge::Yield)
                else {
                    continue;
                };
                fits += 1;
                moments += 1;
                if moments > 1 || made >= 40 {
                    continue;
                }
                println!(
                    "CHOICE d{} {} to {}: {} ({})",
                    step / 144,
                    crate::kitchen::clock(sim.state().clock.now),
                    sim.name(i),
                    c.label,
                    c.hint
                );
                made += 1;
                if sim.whisper(i, c.nudge, c.peer) == Ok(true) {
                    heeded += 1;
                }
            }
        }
        sim.advance(4 * 1440 + 120);
        for t in sim.whispers().iter().filter(|t| t.nudge == Nudge::Yield) {
            println!("WHISPER {} to {} about {}", t.serial, sim.name(t.who), sim.name(t.peer));
            for (at, step) in &t.steps {
                println!("  {} {step}", crate::kitchen::clock(*at));
            }
        }
        println!("{fits} fitting moments at ten-minute looks, {made} whispered, {heeded} heeded");
        let mut shown = 0;
        for step in 1..=144 {
            sim.advance(4 * 1440 + 120 + step * 10);
            for (_, _, _, _, text) in sim.bowls_short() {
                if shown < 12 {
                    println!("SHORT {} {text}", crate::kitchen::clock(sim.state().clock.now));
                }
                shown += 1;
            }
        }
        println!("{shown} short tables at ten-minute looks in one day");
        assert!(sim.audit().is_empty(), "clean island");
    }

    /// A bowl given up is eaten by the one it was given to, and the giver
    /// eats something else.
    #[test]
    fn a_bowl_given_up_is_eaten_by_the_other() {
        let mut sim = Sim::new(42, ISLAND);
        sim.advance(4 * 1440);
        let offers: Vec<Offer> = sim.last_bowls().iter().cloned().collect();
        assert!(!offers.is_empty(), "someone offers a last bowl in four days");
        for o in offers.iter().filter(|o| o.answer == Answer::Took && o.served.is_some()) {
            let pot = sim.kitchens().pot(o.pot).expect("the pot is remembered");
            assert!(pot.eaters.contains(&o.to), "the one it was for ate from the pot");
            assert_ne!(o.instead, o.dish);
        }
    }
}
