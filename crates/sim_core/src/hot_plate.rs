//! A plate the delivery bot carries to someone who has worked through a meal.
//!
//! It is the same kindness as `carried.rs`, done on wheels. The serving is
//! a real one off a real pot, so the counter and the pot both lose it the
//! minute the bot lifts it. The one it is for decides what happens next:
//! they eat it where they stand, keep it for later, or send the bot on to
//! someone who needs it more. A plate eaten this way is remembered like any
//! other bowl, so the cook can still hear about it.
use super::*;
use crate::kitchen::{Bowl, dish_name};

/// Hunger from which the island counts someone as having missed a meal.
const MISSED: i32 = 215;
/// How long they have been at their work before that counts.
const KEPT_AT_IT: Minute = 40;
/// A plate older than this is no longer hot.
const GOES_COLD: Minute = 100;
/// Someone who has eaten sends a fresh plate on, up to this age.
const SEND_ON: Minute = 60;
/// How many hungry workers the bot is told about at once.
const CALLS: usize = 4;

/// A pot with a serving the bot could lift now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct OpenPot {
    pub serial: u32,
    pub room: Id,
    pub dish: Id,
    pub cook: Id,
    pub left: usize,
}

/// Someone kept at their work through a meal, and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MealCall {
    pub who: Id,
    pub room: Id,
    pub hunger: i32,
    /// When they started the work they are still at.
    pub since: Minute,
}

/// The serving in the bot's tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoverMeal {
    pub pot: u32,
    pub counter: Id,
    pub cook: Id,
    pub dish: Id,
    pub took: Minute,
    /// The event in which it was lifted.
    pub event: u64,
    /// How much of it has slopped out on the road, in hundredths. The
    /// plate is open: only the driving keeps the food on it.
    #[serde(default)]
    pub spilt: u8,
}

/// With this much gone, whoever gets the plate remarks on it.
pub const SLOPPED: u8 = 25;
/// With this much gone there is hardly a meal left, and no tip.
pub const SCRAPED: u8 = 65;

/// One record per person the bot has fed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MealFavor {
    pub who: Id,
    pub meals: u64,
    pub dish: Id,
    pub cook: Id,
    pub last_minute: Minute,
    pub delivery: u64,
}

/// What the last person the bot offered a plate said. Never saved: it is
/// only for whoever is watching the handover.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoverWord {
    pub serial: u64,
    pub who: Id,
    pub text: String,
    pub took: bool,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn meal_at(now: Minute) -> &'static str {
    match now % 1440 / 60 {
        4..=10 => "breakfast",
        11..=15 => "lunch",
        _ => "supper",
    }
}

impl Sim {
    /// Pots with a free serving, in every town the bot's roads reach.
    pub fn open_pots(&self) -> Vec<OpenPot> {
        let now = self.s.clock.now;
        self.s
            .kitchen
            .pots
            .iter()
            .filter(|p| {
                p.done.is_none()
                    && p.ready <= now
                    && self.bowl_free_for(p, Id::MAX)
                    && self.s.stock[p.counter] > 0
            })
            .map(|p| OpenPot {
                serial: p.serial,
                room: self.s.data.objects[p.counter].room,
                dish: p.dish,
                cook: p.cook,
                left: p.left,
            })
            .collect()
    }

    /// Whether someone is kept at their work, hungry, with nobody already
    /// on the way to them with a bowl.
    pub(super) fn working_hungry(&self, j: Id) -> bool {
        let now = self.s.clock.now;
        let a = self.get(j);
        a.act == Work
            && a.hunger >= MISSED
            && now >= a.start + KEPT_AT_IT
            && a.carrying.is_none()
            && self.s.data.people[j].machine.is_none()
            && self.can_interrupt_routine(j)
            && !self.s.kitchen.runs.iter().any(|r| r.to == j && r.end.is_none())
    }

    /// The hungriest people still at their work, for a driver who would
    /// like to know where a plate is wanted.
    pub fn meal_calls(&self) -> Vec<MealCall> {
        let mut calls: Vec<_> = self
            .active_residents()
            .map(|p| p.id)
            .filter(|&j| self.working_hungry(j))
            .map(|j| {
                let a = self.get(j);
                MealCall {
                    who: j,
                    room: a.room,
                    hunger: a.hunger,
                    since: a.start,
                }
            })
            .collect();
        calls.sort_by_key(|c| (std::cmp::Reverse(c.hunger), c.who));
        calls.truncate(CALLS);
        calls
    }

    /// The bot lifts one serving off a pot. Its tray holds one thing.
    pub fn rover_meal_take(&mut self, pot: u32) -> bool {
        if self.s.rover_loaded || self.s.rover_meal.is_some() {
            return false;
        }
        let free = self
            .s
            .kitchen
            .pot(pot)
            .is_some_and(|p| p.done.is_none() && p.ready <= self.s.clock.now && self.bowl_free_for(p, Id::MAX));
        if !free {
            return false;
        }
        let Some(p) = self.take_for_another(pot) else {
            return false;
        };
        let d = &self.s.data;
        let (dish, unit) = (dish_name(d, p.dish), crate::carried::unit_of(d, p.dish));
        let from = d.rooms[d.objects[p.counter].room].spoken();
        let cook = self.name(p.cook);
        let detail = format!(
            "The delivery bot lifted a {unit} of {}'s {dish} from {from} to take to someone who had not eaten.",
            first(&cook)
        );
        let event = self.log(
            p.cook,
            "kitchen",
            "bot took a bowl",
            None,
            detail,
            Payload::Item {
                item: p.dish,
                container: None,
                quantity: 1,
                used: false,
            },
            vec![p.event],
        );
        self.s.rover_meal = Some(RoverMeal {
            pot: p.serial,
            counter: p.counter,
            cook: p.cook,
            dish: p.dish,
            took: self.s.clock.now,
            event,
            spilt: 0,
        });
        true
    }

    /// The driver braked, cornered or hit something: this much of the
    /// plate, in hundredths, is on the road by now. It never goes back.
    pub fn rover_meal_slop(&mut self, spilt: u8) {
        if let Some(meal) = &mut self.s.rover_meal {
            meal.spilt = meal.spilt.max(spilt.min(100));
        }
    }

    /// A plate off a pot ends up with someone: in their hands to eat where
    /// they stand, or put by for later. Shared by every bot that carries one.
    pub(super) fn plate_lands(&mut self, meal: &RoverMeal, to: Id, eats: bool) {
        let now = self.s.clock.now;
        let here = self.get(to).room;
        self.edit(to).inventory[meal.dish].count += 1;
        if eats {
            let last = self.get(to).last_chat;
            self.account_for_interrupted_chat(to, now);
            self.edit(to).last_chat = last;
            self.start(to, Eat, here, 15);
            let a = self.edit(to);
            a.packed = Some(meal.dish);
            a.plate = Some(crate::plate::Plate {
                item: meal.dish,
                made: None,
                batch: None,
            });
            a.bowl = Some(Bowl {
                pot: meal.pot,
                cook: meal.cook,
                dish: meal.dish,
                at: now,
                told: meal.cook == to,
                by: None,
            });
            if let Some(p) = self.s.kitchen.pots.iter_mut().rev().find(|p| p.serial == meal.pot)
                && !p.eaters.contains(&to)
            {
                let at = p.eaters.len().saturating_sub(usize::from(p.done.is_some()));
                p.eaters.insert(at, to);
            }
        }
    }

    /// The bot holds its plate out to someone. They may eat it, keep it or
    /// send the bot on; only the first two empty the tray.
    pub fn rover_meal_give(&mut self, to: Id) -> bool {
        let Some(meal) = self.s.rover_meal else {
            return false;
        };
        if self.active_resident(to).is_none_or(|p| p.machine.is_some() || p.born_at.is_some())
            || matches!(self.get(to).act, Sleep)
        {
            return false;
        }
        let now = self.s.clock.now;
        let here = self.get(to).room;
        let name = self.name(to);
        let d = &self.s.data;
        let dish = dish_name(d, meal.dish);
        let unit = crate::carried::unit_of(d, meal.dish);
        let place = d.rooms[here].spoken();
        let from = d.rooms[d.objects[meal.counter].room].spoken();
        let cook_name = self.name(meal.cook);
        let cook = first(&cook_name).to_string();
        let hunger = self.get(to).hunger;
        let age = now.saturating_sub(meal.took);
        let cold = age >= GOES_COLD;
        let has_room = self.get(to).inventory[meal.dish].count < d.items[meal.dish].stack;
        let at_work = self.get(to).act == Work;
        let busy = !self.can_interrupt_routine(to);
        let eats = hunger >= 120 && has_room && !busy;
        let favorite = self.favorite_meal(to) == Some(meal.dish);
        let serial = self.s.rover_word.serial + 1;
        let roll = |n: usize| (draw(self.s.seed, to * 311 + 7, now + serial * 37) % n as u64) as usize;
        if !eats && (!has_room || (age < SEND_ON && hunger < 120)) {
            let text = [
                "I’ve only just eaten, little one. Take it to someone who’s gone without.",
                "Not for me, I’m full. Somebody out there has missed a meal, though.",
                "Kind of you, but I couldn’t. Find someone still at their work.",
            ][roll(3)];
            self.s.rover_word = RoverWord {
                serial,
                who: to,
                text: text.into(),
                took: false,
            };
            return false;
        }
        let spilt = meal.spilt;
        let text = if eats && spilt >= SCRAPED {
            [
                "There’s more of it down your side than on the plate. Did you come by the rocks?".to_string(),
                "Three spoonfuls and a clean rim. I’ll take them, mind.".to_string(),
                format!("That was {cook}’s {dish} once. You’re wearing most of it, little one."),
            ][roll(3)]
            .clone()
        } else if eats && spilt >= SLOPPED {
            [
                "Lost some on the road, did you? Half a plate is still half a plate. Thank you.".to_string(),
                format!("{cook}’s {dish}, what’s left of it. I’ll not complain."),
                "Easy on the brake next time. Still, it’s hot and it’s here.".to_string(),
            ][roll(3)]
            .clone()
        } else if eats && spilt == 0 && !cold && meal.cook != to && roll(3) == 0 {
            [
                "Hot, and not a drop over the rim. You drive better than the ferry.".to_string(),
                format!("Full to the edge! {cook} couldn’t have carried it steadier."),
            ][roll(2)]
            .clone()
        } else if !eats {
            if busy && hunger >= 120 {
                "I can’t stop just now. Set it down by me. I’ll have it after.".to_string()
            } else {
                [
                    "I’ve eaten, but I’ll not say no. It’ll do for later.".to_string(),
                    format!("You drove that all this way? I’ll keep it for later. Thank {cook} for me."),
                ][roll(2)]
                .clone()
            }
        } else if meal.cook == to {
            [
                "My own cooking, brought back to me on wheels. I never do sit down to it.",
                "I made that! And never had any. Well. Thank you, little one.",
            ][roll(2)]
            .to_string()
        } else if favorite {
            [
                format!("{cook}’s {dish}. How did a bot know that’s my favourite?"),
                format!("My favourite, and I never said a word. Thank you, little one."),
            ][roll(2)]
            .clone()
        } else if cold {
            [
                format!("Gone cold on the road, has it? I’m hungry enough not to mind. Thank you."),
                format!("{cook}’s {dish}, a bit past hot. It’ll still go down. Thank you."),
            ][roll(2)]
            .clone()
        } else if hunger >= 330 {
            [
                "I hadn’t stopped since morning. Bless your little wheels.".to_string(),
                "I could eat it twice over. Thank you, little one.".to_string(),
                format!("I’d have gone on till I dropped. Is that {cook}’s {dish}?"),
            ][roll(3)]
            .clone()
        } else {
            [
                format!("Is that for me? {cook}’s {dish}, still warm. Thank you, little one."),
                format!("I’d lost track of the time. Tell {cook} I said thank you."),
                "A hot plate, all the way out here. I’ll remember this.".to_string(),
                format!("I missed {} and you noticed. Thank you.", meal_at(now)),
            ][roll(4)]
            .clone()
        };
        let tail = if meal.cook == to {
            format!("who had cooked it and not eaten, at {place}")
        } else if at_work {
            format!("who was working through {} at {place}", meal_at(now))
        } else {
            format!("who had gone without, at {place}")
        };
        let detail = if eats {
            format!("The delivery bot brought {name} a {unit} of {cook}’s {dish} from {from}, {tail}.")
        } else {
            format!(
                "The delivery bot brought {name} a {unit} of {cook}’s {dish} from {from} at {place}. {} kept it for later.",
                first(&name)
            )
        };
        let detail = match spilt {
            SCRAPED.. => format!("{detail} Most of it had slopped out on the road."),
            SLOPPED.. => format!("{detail} Some of it had slopped out on the road."),
            _ => detail,
        };
        let pot = self.s.kitchen.pot(meal.pot).cloned();
        let mut parents = vec![meal.event];
        if let Some(p) = &pot {
            parents.push(p.event);
        }
        let event = self.log(
            to,
            "kitchen",
            "bot brought a bowl",
            None,
            detail,
            Payload::Item {
                item: meal.dish,
                container: None,
                quantity: 1,
                used: eats,
            },
            parents,
        );
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line {
                who: to,
                text: text.clone(),
            }];
        }
        self.plate_lands(&meal, to, eats);
        let a = self.edit(to);
        a.emotion = (a.emotion + if eats { 25 } else { 10 }).min(1000);
        self.s.stats.changes += 1;
        self.remember(
            to,
            event,
            if eats {
                format!("The delivery bot brought me a {unit} of {cook}’s {dish} when I had not eaten.")
            } else {
                format!("The delivery bot brought me a {unit} of {cook}’s {dish}, and I kept it for later.")
            },
        );
        if meal.cook != to {
            let (tip, thanks) = match (eats, hunger >= 330) {
                (true, true) => (3, crate::Thanks::Plate),
                (true, _) => (2, crate::Thanks::Plate),
                _ => (1, crate::Thanks::Kept),
            };
            // A plate that arrives half empty is worth less; one scraped
            // clean on the way is thanks and nothing more.
            let tip = match spilt {
                SCRAPED.. => 0,
                SLOPPED.. => tip - 1,
                _ => tip,
            };
            self.rover_tip(to, tip, thanks);
        }
        self.rover_helped(to, Some(event), crate::Earned::Plates);
        let delivery = self.s.rover_deliveries + 1;
        self.s.rover_deliveries = delivery;
        let favors = &mut self.s.rover_meals;
        if let Some(old) = favors.iter_mut().find(|r| r.who == to) {
            old.meals += 1;
            old.dish = meal.dish;
            old.cook = meal.cook;
            old.last_minute = now;
            old.delivery = delivery;
        } else {
            favors.push(MealFavor {
                who: to,
                meals: 1,
                dish: meal.dish,
                cook: meal.cook,
                last_minute: now,
                delivery,
            });
        }
        self.s.rover_meal = None;
        self.rover_good_turn();
        self.s.rover_word = RoverWord {
            serial,
            who: to,
            text,
            took: true,
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run until someone is working hungry while a pot stands open.
    fn a_call(seed: u64) -> (Sim, MealCall, OpenPot) {
        let mut sim = Sim::new(seed, crate::EVERYONE);
        for minute in 1..=4 * 1440 {
            sim.advance(minute);
            if let (Some(call), Some(pot)) = (sim.meal_calls().first(), sim.open_pots().first()) {
                return (sim, *call, *pot);
            }
        }
        panic!("nobody worked through a meal in four days");
    }

    #[test]
    fn the_bot_feeds_someone_who_missed_a_meal() {
        let (mut sim, call, pot) = a_call(42);
        let counter = sim.s.kitchen.pot(pot.serial).unwrap().counter;
        let stock = sim.s.stock[counter];
        assert!(!sim.rover_meal_give(call.who), "nothing to give yet");
        assert!(sim.rover_meal_take(pot.serial));
        assert!(!sim.rover_meal_take(pot.serial), "one plate at a time");
        assert!(!sim.rover_transfer(sim.salt_stops()[0].station, false), "the tray is taken");
        assert_eq!(sim.s.stock[counter], stock - 1);
        assert_eq!(sim.s.kitchen.pot(pot.serial).unwrap().left, pot.left - 1);
        let hunger = sim.get(call.who).hunger;
        assert!(sim.rover_meal_give(call.who));
        assert!(sim.s.rover_meal.is_none());
        assert_eq!(sim.get(call.who).act, Eat);
        assert_eq!(sim.get(call.who).bowl.unwrap().pot, pot.serial);
        assert!(sim.s.rover_word.took && sim.s.rover_word.who == call.who);
        assert_eq!(sim.s.rover_meals.len(), 1);
        assert_eq!(sim.s.rover_deliveries, 1);
        let told = sim.s.events.iter().rev().find(|e| e.kind == "bot brought a bowl").unwrap();
        assert!(told.detail.contains(&sim.name(call.who)), "{}", told.detail);
        assert_eq!(told.said.len(), 1);
        sim.advance(sim.s.clock.now + 30);
        assert!(sim.get(call.who).hunger < hunger, "the plate was eaten");
        assert!(!sim.meal_calls().iter().any(|c| c.who == call.who));
        assert!(sim.audit().is_empty(), "{:?}", sim.audit());
        // The record survives a save.
        let meals = sim.s.rover_meals.clone();
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.s.rover_meals, meals);
    }

    #[test]
    fn a_plate_slopped_on_the_road_is_remarked_on_and_earns_less() {
        let run = |spilt: u8| {
            let (mut sim, call, pot) = a_call(42);
            sim.edit(call.who).money = 5;
            assert!(sim.rover_meal_take(pot.serial));
            sim.rover_meal_slop(spilt);
            sim.rover_meal_slop(spilt / 2);
            assert_eq!(sim.s.rover_meal.unwrap().spilt, spilt, "what is on the road stays there");
            assert!(sim.rover_meal_give(call.who));
            let told = sim.s.events.iter().rev().find(|e| e.kind == "bot brought a bowl").unwrap().detail.clone();
            let tip = if pot.cook == call.who { None } else { Some(sim.s.rover_kit.tips) };
            (sim.s.rover_word.text.clone(), told, tip)
        };
        let (_, whole, full) = run(0);
        let (_, some, less) = run(SLOPPED);
        let (said, most, none) = run(SCRAPED);
        assert!(!whole.contains("slopped"));
        assert!(some.contains("Some of it had slopped out"), "{some}");
        assert!(most.contains("Most of it had slopped out"), "{most}");
        assert!(said.contains("plate") || said.contains("rim") || said.contains("wearing"), "{said}");
        if let (Some(full), Some(less), Some(none)) = (full, less, none) {
            assert!(full > less && none == 0, "{full} {less} {none}");
        }
    }

    #[test]
    fn someone_who_has_eaten_sends_a_hot_plate_on() {
        let (mut sim, call, pot) = a_call(42);
        let fed = sim
            .active_residents()
            .map(|p| p.id)
            .find(|&j| {
                let a = sim.get(j);
                j != call.who && a.hunger < 100 && a.act != Sleep && sim.s.data.people[j].machine.is_none()
                    && sim.s.data.people[j].born_at.is_none()
            })
            .expect("someone who has eaten");
        assert!(sim.rover_meal_take(pot.serial));
        assert!(!sim.rover_meal_give(fed));
        assert!(sim.s.rover_meal.is_some(), "the plate stays in the tray");
        assert!(!sim.s.rover_word.took && sim.s.rover_word.who == fed);
        assert!(sim.s.rover_meals.is_empty());
        // Past an hour on the road they take it off the bot's hands.
        sim.s.rover_meal.as_mut().unwrap().took -= SEND_ON.min(sim.s.clock.now);
        if sim.get(fed).inventory[pot.dish].count < sim.s.data.items[pot.dish].stack {
            assert!(sim.rover_meal_give(fed));
            assert!(sim.s.rover_meal.is_none());
        }
    }

    #[test]
    #[ignore = "measurement"]
    fn how_often_a_plate_is_wanted() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let (mut with_call, mut served, mut total) = (0, 0, 0);
        for minute in 1..=7 * 1440 {
            sim.advance(minute);
            if minute % 10 != 0 {
                continue;
            }
            total += 1;
            let calls = sim.meal_calls();
            if !calls.is_empty() {
                with_call += 1;
                if !sim.open_pots().is_empty() {
                    served += 1;
                }
            }
            if minute % 120 == 0 {
                let names: Vec<_> = calls
                    .iter()
                    .map(|c| format!("{} {} @{}", sim.name(c.who), c.hunger, sim.s.data.rooms[c.room].name))
                    .collect();
                let pots: Vec<_> = sim
                    .open_pots()
                    .iter()
                    .map(|p| sim.s.data.rooms[p.room].name.clone())
                    .collect();
                println!("{:5} {:02}:00 {names:?} pots {pots:?}", minute / 1440, minute % 1440 / 60);
            }
        }
        println!("{with_call}/{total} samples with a call, {served} with an open pot too");
    }
}
