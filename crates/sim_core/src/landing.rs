//! A basket of fish got from a boat to the scale on the pier.
//!
//! A boat that comes home lands its catch (`production::land_boat_catch`):
//! the kilos go on a counter's stock and a line goes in the log. This is
//! the part that has hands on it. The pier stands well above the water, so
//! a basket goes up its face on a whip: the one in the boat hooks it on,
//! and whoever is on the pier with their hands free hauls it up, takes a
//! handle and walks it to the scale with them. With nobody there the
//! fisher climbs the ladder and hauls it up alone, and while their back is
//! turned making the line fast a gull may go into the basket. What the
//! gull leaves with never reaches the counter.
//!
//! The scale has a board beside it. Each basket is chalked up under the
//! day, so the first of the morning, the heaviest so far and whose it beat
//! are things the island knows and people at the pier can see.
//!
//! What must stay true:
//! - Nothing is made. A basket weighs what the boat landed, less what a
//!   gull took, and that is what the counter gets.
//! - Whoever hauls was at that landing that minute, with their hands free
//!   and no basket of their own in the last few minutes.
//! - The account is whole when it is written. The picture
//!   (`sim_preview::landing`) plays the same basket, the same hands and
//!   the same ending; it decides nothing.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "harbor";
/// How many the island keeps: a few days of every pier's board.
const KEPT: usize = 200;
/// Somebody with a basket of their own this lately is still busy with it.
const BUSY: Minute = 4;
/// The lightest basket a gull finds worth the trouble, kilograms.
const WORTH: usize = 3;
/// The landings with a whip at each berth and a scale on the pier. A
/// catch landed anywhere else is counted as it always was.
pub const WEIGHED: [&str; 1] = ["crosswind-landing"];
/// How long a basket takes from the boat to the scale, minutes.
pub const TAKES: Minute = 5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Basket {
    pub serial: u32,
    pub event: u64,
    /// Whose basket, and who hauled it up for them.
    pub who: Id,
    #[serde(default)]
    pub hand: Option<Id>,
    /// The landing, the boat and what was in it.
    pub pier: Id,
    #[serde(default)]
    pub boat: Option<u32>,
    pub resource: Id,
    pub at: Minute,
    pub until: Minute,
    /// What the scale read, and what a gull left with before it got there.
    pub kg: u32,
    #[serde(default)]
    pub lost: u32,
    /// Which basket off this boat this minute: the second waits its turn.
    #[serde(default)]
    pub turn: u8,
    /// The first on the board that day.
    #[serde(default)]
    pub first: bool,
    /// Heavier than anything on the board that day, and whose it beat.
    #[serde(default)]
    pub best: bool,
    #[serde(default)]
    pub beat: Option<(Id, u32)>,
    /// Somebody was there with free hands and would not lend them.
    #[serde(default)]
    pub cold: Option<Id>,
    pub wind: u32,
    #[serde(default)]
    pub tale: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Baskets {
    #[serde(default)]
    pub all: Vec<Basket>,
    #[serde(default)]
    next: u32,
    /// Who last tied up, and in which boat: read the same minute.
    #[serde(skip)]
    pub(crate) docked: Option<(Id, u32)>,
}

impl Baskets {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.next == 0
    }
}

/// What was settled before the basket was weighed.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Hands {
    pub hand: Option<Id>,
    pub cold: Option<Id>,
    pub lost: usize,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// In a thousand: a gull at a basket left alone on the pier in this wind.
/// They work a pier harder when the boats are in and less in a blow.
pub fn gull_chance(kg: usize, wind_kmh: u32, watched: bool) -> u32 {
    if kg < WORTH || watched {
        return 0;
    }
    let calm = 60u32.saturating_sub(wind_kmh.min(60));
    50 + calm * 3 / 2 + (kg.min(10) as u32) * 8
}

impl Sim {
    /// Every basket the island still remembers, oldest first.
    pub fn baskets(&self) -> &[Basket] {
        &self.s.baskets.all
    }

    /// The board at a pier for a day: who landed what, in the order it
    /// was chalked up.
    pub fn landing_board(&self, pier: Id, day: u64) -> Vec<(Id, u32)> {
        self.s.baskets.all.iter().filter(|b| b.pier == pier && b.at / 1440 == day).map(|b| (b.who, b.kg)).collect()
    }

    /// Who is on the pier for a basket of `kg`, and whether a gull gets
    /// into it. Settled before the catch is counted, so what the gull has
    /// is never on the counter.
    pub(crate) fn landing_hands(&self, i: Id, pier: Id, kg: usize) -> Hands {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let d = &self.s.data;
        if kg == 0 || d.people[i].machine.is_some() || !WEIGHED.contains(&d.rooms[pier].key.as_str()) {
            return Hands::default();
        }
        let busy = |j: Id| self.s.baskets.all.iter().rev().take(24).any(|b| now < b.at + BUSY && (b.who == j || b.hand == Some(j)));
        let mut cold = None;
        let mut best: Option<(i64, Id)> = None;
        for j in 0..self.agents.len() {
            let a = self.get(j);
            if j == i
                || a.room != pier
                || d.people[j].machine.is_some()
                || d.people[j].age < 12
                || a.carrying.is_some()
                || a.carried.is_some_and(|c| c.lifted != Minute::MAX)
                || !a.boat_catch.is_empty()
                || !matches!(a.act, Travel | Wait | Talk | Work | Personal)
                || self.armful(j) > 0
                || busy(j)
            {
                continue;
            }
            let b = a.bonds.get(&i);
            let (trust, rivalry, feud, friends) = b.map_or((0, 0, false, false), |b| (b.trust, b.rivalry, b.feud.is_some(), b.friends.is_some()));
            if feud || rivalry >= 8 {
                cold.get_or_insert(j);
                continue;
            }
            // Friends first, then whoever the draw says.
            let keen = i64::from(trust) * 10 + if friends { 60 } else { 0 } + (draw(seed, j * 43 + 5, now) % 40) as i64;
            if best.is_none_or(|(k, _)| keen > k) {
                best = Some((keen, j));
            }
        }
        let hand = best.map(|(_, j)| j);
        let wind = self.weather().wind_kmh as u32;
        let took = (draw(seed, i * 47 + 11, now) % 1000) < u64::from(gull_chance(kg, wind, hand.is_some()));
        Hands { hand, cold: if hand.is_none() { cold } else { None }, lost: usize::from(took) }
    }

    /// The basket is on the scale: chalk it up and write what happened.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn weigh_basket(&mut self, i: Id, pier: Id, resource: Id, boat: Option<u32>, kg: usize, hands: Hands, landed: u64) {
        if kg == 0 || self.s.data.people[i].machine.is_some() || !WEIGHED.contains(&self.s.data.rooms[pier].key.as_str()) {
            return;
        }
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let day = now / 1440;
        let serial = self.s.baskets.next;
        let roll = |salt: usize, n: u64| draw(seed, i * 53 + salt, now + u64::from(serial) * 13) % n;
        let d = &self.s.data;
        let me = &d.people[i];
        let name = first(&me.name).to_string();
        let place = d.rooms[pier].spoken();
        let fish = d.resources[resource].name.clone();
        let board = self.landing_board(pier, day);
        let is_first = board.is_empty();
        let top = board.iter().copied().filter(|&(w, _)| w != i).max_by_key(|&(_, kg)| kg);
        let own = board.iter().filter(|&&(w, _)| w == i).map(|&(_, kg)| kg).max().unwrap_or(0);
        let best = !is_first && kg as u32 > own && top.is_some_and(|(_, t)| kg as u32 > t);
        let beat = if best { top } else { None };
        let turn = self.s.baskets.all.iter().rev().take(8).filter(|b| b.at == now && b.pier == pier && b.boat == boat).count() as u8;
        let Hands { hand, cold, lost } = hands;
        let hand_name = hand.map(|j| first(&d.people[j].name).to_string()).unwrap_or_default();
        let cold_name = cold.map(|j| first(&d.people[j].name).to_string()).unwrap_or_default();
        let beat_name = beat.map(|(j, _)| first(&d.people[j].name).to_string()).unwrap_or_default();

        let mut detail = format!("{} hooked a basket of {fish} on the whip at {place}.", me.name);
        match (hand, cold) {
            (Some(_), _) => match roll(1, 3) {
                0 => write!(detail, " {hand_name} hauled it up the pier face hand over hand, took the other handle and walked it to the scale with {name}.").unwrap(),
                1 => write!(detail, " {hand_name} was on the pier and had the line before {name} asked: up it went, and the two of them carried it to the scale between them.").unwrap(),
                _ => write!(detail, " {hand_name} brought it up, swung it in over the edge and took a handle to the scale.").unwrap(),
            },
            (None, Some(_)) => write!(detail, " {cold_name} was on the pier with both hands free and found something to look at out to sea, so {name} climbed the ladder and hauled it up alone.").unwrap(),
            (None, None) => write!(detail, " There was nobody on the pier, so {name} climbed the ladder and hauled it up alone.").unwrap(),
        }
        if lost > 0 {
            write!(detail, " While {name} was making the line fast a gull went into the basket and left with the fish off the top.").unwrap();
        }
        write!(detail, " The scale read {kg} kg").unwrap();
        if lost > 0 {
            write!(detail, ", a kilo short of what came out of the boat").unwrap();
        }
        detail.push('.');
        if is_first {
            write!(detail, " It was the first on the board that morning.").unwrap();
        } else if let Some((_, t)) = beat {
            write!(detail, " That put it top of the day's board, over {beat_name}'s {t}.").unwrap();
        }

        let (pick, answer) = (roll(2, 4) as usize, roll(3, 4) as usize);
        let mut said: Vec<Line> = vec![];
        let mut say = |who: Id, text: &str| said.push(Line { who, text: text.to_string() });
        if let Some(j) = hand {
            say(i, ["Line's on. Haul away!", "Take her up. She's heavy.", "Hooked. Up she goes.", "Mind the edge with it."][pick]);
            say(j, ["Got it. Good water today?", "Coming up. What's in it?", "Easy. Easy. There.", "Now that's a basket."][answer]);
        } else if cold.is_some() {
            say(i, ["Don't trouble yourself.", "No, no. I've got it.", "Lovely view out there, is it?", "I'll remember that."][pick]);
        }
        if lost > 0 {
            say(i, ["Oi! That's the café's!", "Thief! Bring that back!", "Every time I turn my back.", "That was the best one in it!"][answer]);
        }
        if best {
            say(i, ["Chalk that up.", "Read it and weep.", "That's the board, I think.", "Top line. Mine."][pick]);
            if let (Some(j), Some((b, _))) = (hand, beat)
                && j == b
            {
                say(j, ["Enjoy it while it lasts.", "The day's not over.", "I carried that for you.", "Hm. By a tail."][answer]);
            }
        } else if is_first {
            say(i, ["First fish of the morning.", "First on the board.", "Somebody has to start it.", "Board's open."][pick]);
        }
        let kind = if lost > 0 {
            "gull in the basket"
        } else if best {
            "top of the board"
        } else {
            "basket on the scale"
        };
        let event = self.log(i, SYSTEM, kind, hand, detail, Payload::Basket { serial }, vec![landed]);
        let mut tale = self.s.event(event).map(|e| e.detail.clone()).unwrap_or_default();
        for line in &said {
            write!(tale, " “{}”", line.text).unwrap();
        }
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }

        // What it leaves behind.
        let a = self.edit(i);
        a.emotion = (a.emotion + if best { 6 } else { 0 } - if lost > 0 { 5 } else { 0 }).clamp(-1000, 1000);
        if let Some(j) = hand {
            let b = self.edit(i).bonds.entry(j).or_default();
            b.trust = (b.trust + 1).min(40);
            let b = self.edit(j).bonds.entry(i).or_default();
            b.trust = (b.trust + 1).min(40);
            let a = self.edit(j);
            a.emotion = (a.emotion + 2).min(1000);
            self.remember(i, event, format!("{hand_name} hauled my basket up at {place} and carried it to the scale with me."));
            self.remember(j, event, format!("I hauled {name}'s basket up the pier at {place}: {kg} kg of {fish}."));
        }
        if let Some(j) = cold {
            let b = self.edit(i).bonds.entry(j).or_default();
            b.rivalry = (b.rivalry + 1).min(40);
            self.remember(i, event, format!("{cold_name} stood on the pier at {place} and watched me haul my own basket."));
        }
        if lost > 0 {
            self.remember(i, event, format!("A gull had the top fish out of my basket at {place} while I made the line fast."));
        }
        if let Some((j, t)) = beat {
            let a = self.edit(j);
            a.emotion = (a.emotion - 2).max(-1000);
            self.remember(j, event, format!("{name} put {kg} kg on the scale at {place} and took the top of the board from my {t}."));
            self.remember(i, event, format!("My {kg} kg went top of the board at {place}, over {beat_name}'s {t}."));
        }

        self.s.baskets.next += 1;
        self.s.baskets.all.push(Basket {
            serial,
            event,
            who: i,
            hand,
            pier,
            boat,
            resource,
            at: now,
            until: now + TAKES,
            kg: kg as u32,
            lost: lost as u32,
            turn,
            first: is_first,
            best,
            beat,
            cold,
            wind: self.weather().wind_kmh as u32,
            tale,
        });
        if self.s.baskets.all.len() > KEPT {
            self.s.baskets.all.remove(0);
        }
    }

    /// The baskets worth telling, for the island's stories: a gull, a
    /// board taken off somebody, hands that were not lent. An ordinary
    /// basket is on the board and nowhere else.
    pub fn basket_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        let now = self.s.clock.now;
        self.s
            .baskets
            .all
            .iter()
            .filter(|b| now >= b.until && (b.lost > 0 || b.beat.is_some() || b.cold.is_some()))
            .filter_map(|b| {
                let name = |i: Id| first(&d.people[i].name).to_string();
                let who = name(b.who);
                let place = d.rooms[b.pier].spoken();
                let headline = match (b.lost > 0, b.beat, b.cold) {
                    (true, _, _) => format!("A gull had the top fish out of {who}'s basket"),
                    (_, Some((j, _)), _) => format!("{who} took the top of the board from {}", name(j)),
                    (_, _, Some(j)) => format!("{} watched {who} haul a basket alone", name(j)),
                    _ => format!("{who} landed a basket at {place}"),
                };
                if !b.tale.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) && !place.to_lowercase().contains(needle) {
                    return None;
                }
                let mut people = vec![b.who];
                people.extend(b.hand);
                people.extend(b.cold);
                people.extend(b.beat.map(|(j, _)| j));
                people.dedup();
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                Some(Told {
                    opening: b.event,
                    last: b.event,
                    day: b.at / 1440,
                    category: "Harbour",
                    headline,
                    story: crate::stories::brief(&b.tale, &names),
                    cited: vec![b.event],
                    people,
                    rooms: vec![b.pier],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gull_wants_a_calm_day_a_full_basket_and_nobody_watching() {
        assert_eq!(gull_chance(2, 0, false), 0);
        assert_eq!(gull_chance(8, 0, true), 0);
        assert!(gull_chance(8, 5, false) > gull_chance(8, 50, false));
        assert!(gull_chance(8, 20, false) > gull_chance(3, 20, false));
        assert!(gull_chance(10, 0, false) < 500);
    }

    /// Every basket is a real landing: the scale reads what the counter
    /// got, a gull's fish is on no counter, whoever hauled was on that
    /// pier with nothing of their own, and the board adds up.
    #[test]
    fn baskets_are_real_landings_and_the_board_adds_up() {
        let mut sim = Sim::new(42, EVERYONE);
        let (mut seen, mut hauled, mut robbed, mut topped) = (0, 0, 0, 0);
        for minute in 0..12 * 1440 {
            sim.advance(minute);
            let fresh: Vec<Basket> = sim.baskets().iter().filter(|b| b.at == minute).cloned().collect();
            for b in fresh {
                seen += 1;
                let landed: u32 = sim
                    .s
                    .events
                    .iter()
                    .filter(|e| e.time == minute && e.actor == b.who && e.kind == "landed catch")
                    .map(|e| match e.payload {
                        Payload::Harvest { kg, .. } => kg as u32,
                        _ => 0,
                    })
                    .sum();
                assert_eq!(landed, b.kg, "{b:?}");
                assert!(b.kg > 0 && b.lost <= 1);
                assert!(WEIGHED.contains(&sim.s.data.rooms[b.pier].key.as_str()));
                assert!(b.boat.is_some(), "{b:?}");
                if let Some(j) = b.hand {
                    hauled += 1;
                    assert_ne!(j, b.who);
                    // On the pier, or walked off it later this same minute.
                    assert!(sim.get(j).room == b.pier || sim.get(j).start == minute, "{b:?}");
                    assert_eq!(b.lost, 0, "nobody is robbed with a hand on the pier");
                    assert!(!sim.baskets().iter().any(|o| o.serial != b.serial && o.who == j && o.at + BUSY > minute && o.at <= minute));
                }
                robbed += b.lost;
                if let Some((j, kg)) = b.beat {
                    topped += 1;
                    assert!(b.best && j != b.who && b.kg > kg);
                }
                assert!(!b.tale.is_empty());
            }
        }
        println!("{seen} baskets, {hauled} hauled by a hand, {robbed} robbed, {topped} took the board");
        assert!(seen >= 40, "only {seen} baskets in twelve days");
        assert!(hauled >= 5, "only {hauled} hauled by somebody else");
        assert!(robbed >= 2, "only {robbed} robbed");
        assert!(topped >= 2, "only {topped} took the board");
        assert!(!sim.basket_told("").is_empty());
    }

    /// `cargo test -p sim_core --release landing::tests::when -- --ignored --nocapture`
    /// lists each basket, for pointing a capture.
    #[test]
    #[ignore]
    fn when() {
        let mut sim = Sim::new(42, EVERYONE);
        for minute in 0..8 * 1440 {
            sim.advance(minute);
            for b in sim.baskets().iter().filter(|b| b.at == minute) {
                println!(
                    "minute {minute} (day {} {:02}:{:02}) {} who {} hand {:?} cold {:?} boat {:?} turn {} kg {} lost {} first {} best {} beat {:?}\n  {}",
                    minute / 1440,
                    minute % 1440 / 60,
                    minute % 60,
                    sim.s.data.rooms[b.pier].key,
                    b.who,
                    b.hand,
                    b.cold,
                    b.boat,
                    b.turn,
                    b.kg,
                    b.lost,
                    b.first,
                    b.best,
                    b.beat,
                    b.tale
                );
                let hull = b.boat.and_then(|boat| sim.things().into_iter().find(|t| t.serial == boat));
                println!("  hull {:?}", hull.map(|t| (t.place, t.user, t.name.clone())));
            }
        }
    }
}
