//! What the island makes of a delivery bot that drives into things.
//!
//! The preview owns the collision itself. This owns what it costs: the
//! person who was hit answers for themselves and remembers it, a third
//! knock earns the bot a bell, a fourth gets it carried home, and a hard
//! crash leaves a dent that only the depot can beat out. Careful
//! deliveries take the bell off again.
use super::*;

/// A knock is forgiven by one step for every this long without another.
const FORGIVEN: Minute = 12 * 60;
/// How long a carried-home bot is left facing the wall.
const WALL: Minute = 4;
/// Careful deliveries before whoever tied the bell on takes it off.
const CAREFUL: u64 = 2;
/// Dents at which the bot can only limp.
pub const BENT: u8 = 3;
/// Bench minutes per dent with someone at the depot, and on the cradle.
const BY_HAND: Minute = 3;
const CRADLE: Minute = 6;

/// How often the bot has driven into one person, lately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Knock {
    pub who: Id,
    pub count: u32,
    pub last: Minute,
}

/// The bell someone tied on so the street can hear the bot coming.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bell {
    pub by: Id,
    /// Deliveries made when it went on.
    pub deliveries: u64,
    pub event: u64,
}

/// The bot is at the depot having its dents beaten out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bench {
    pub until: Minute,
    pub by: Option<Id>,
    pub dents: u8,
}

/// The bot was carried back to the depot and left facing the wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grounded {
    pub until: Minute,
    pub by: Id,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

impl Sim {
    pub(super) fn rover_depot(&self) -> Option<Id> {
        self.s.data.rooms.iter().position(|room| room.key == crate::supply::DEPOT)
    }

    /// Someone working at the depot who could take a mallet to the bot.
    pub fn rover_mechanic(&self) -> Option<Id> {
        let depot = self.rover_depot()?;
        self.active_residents()
            .map(|p| p.id)
            .filter(|&j| {
                let a = self.get(j);
                a.room == depot && a.act == Work && self.s.data.people[j].machine.is_none()
            })
            .min()
    }

    /// The bot drove into someone. They answer; the island remembers.
    pub fn rover_knock(&mut self, who: Id, hard: bool) -> bool {
        if self.s.rover_grounded.is_some()
            || self.active_resident(who).is_none_or(|p| p.born_at.is_some())
            || matches!(self.get(who).act, Sleep)
        {
            return false;
        }
        let now = self.s.clock.now;
        let serial = self.s.rover_word.serial + 1;
        let roll = |n: usize| (draw(self.s.seed, who * 173 + 11, now + serial * 41) % n as u64) as usize;
        let name = self.name(who);
        let place = self.s.data.rooms[self.get(who).room].spoken();
        if self.s.data.people[who].machine.is_some() {
            // An Icon does not move, and does not mind.
            let text = [
                "Easy, small cousin. I am not a road.",
                "You will dent before I do, little one.",
                "Slowly. The island is not going anywhere.",
            ][roll(3)];
            let detail = format!("The delivery bot drove into {name} at {place} and bounced off.");
            let event = self.log(who, "street", "bot bumped", None, detail, Payload::Bot, vec![]);
            self.rover_said(event, serial, who, text.into());
            return true;
        }
        let knocks = &mut self.s.rover_knocks;
        let at = knocks.iter().position(|k| k.who == who).unwrap_or_else(|| {
            knocks.push(Knock { who, count: 0, last: now });
            knocks.len() - 1
        });
        let k = &mut knocks[at];
        let forgiven = (now.saturating_sub(k.last) / FORGIVEN) as u32;
        k.count = k.count.saturating_sub(forgiven) + 1;
        k.last = now;
        let count = k.count;
        let helped = self.s.rover_meals.iter().any(|r| r.who == who)
            || self.s.rover_favors.iter().any(|r| r.who == who);
        let belled = self.s.rover_bell.is_some();
        let (kind, text, detail) = match count {
            1 if helped => (
                "bot bumped",
                [
                    "Oof! You again? After what you brought me, I’ll let that one go.",
                    "Steady, little one. You’re forgiven. Once.",
                ][roll(2)]
                .to_string(),
                format!("The delivery bot drove into {name} at {place}. {} let it go.", first(&name)),
            ),
            1 if hard => (
                "bot bumped",
                [
                    "Ow! Down I go. That’s my shin, you tin menace!",
                    "Oof! Flat on my back. Who is driving that thing?",
                    "Oi! I was standing there, and now I’m lying here!",
                ][roll(3)]
                .to_string(),
                format!("The delivery bot knocked {name} off their feet at {place}."),
            ),
            1 => (
                "bot bumped",
                [
                    "Oof. Mind where you’re going, little one.",
                    "Steady! I’m not a loading pad.",
                    "Hey now. Eyes on the road.",
                ][roll(3)]
                .to_string(),
                format!("The delivery bot bumped into {name} at {place}."),
            ),
            2 => (
                "bot bumped",
                [
                    "That’s twice. I’m counting.",
                    "Twice now! Does the depot know you’re out?",
                    "Again? One more and I’m finding you a bell.",
                ][roll(3)]
                .to_string(),
                format!("The delivery bot drove into {name} a second time, at {place}."),
            ),
            3 if !belled => (
                "belled the bot",
                [
                    "Right. Hold still. If you can’t look, you can jingle.",
                    "Three times! You’re wearing a bell until you learn.",
                ][roll(2)]
                .to_string(),
                format!(
                    "{name} tied a bell to the delivery bot at {place} after it drove into them three times."
                ),
            ),
            3 => (
                "bot bumped",
                [
                    "Even with a bell on! Once more and you’re going home.",
                    "I heard you coming and you still hit me.",
                ][roll(2)]
                .to_string(),
                format!("The delivery bot, bell and all, drove into {name} again at {place}."),
            ),
            _ => (
                "sent the bot home",
                [
                    "That’s enough. Back to the depot with you, and face the wall.",
                    "No. Up you come. You can think about it at the depot.",
                ][roll(2)]
                .to_string(),
                format!(
                    "{name} picked up the delivery bot at {place}, carried it back to the depot and left it facing the wall."
                ),
            ),
        };
        let event = self.log(who, "street", kind, None, detail, Payload::Bot, vec![]);
        match kind {
            "belled the bot" => {
                self.s.rover_bell = Some(Bell {
                    by: who,
                    deliveries: self.s.rover_deliveries,
                    event,
                });
            }
            "sent the bot home" => {
                self.s.rover_grounded = Some(Grounded { until: now + WALL, by: who });
                // Carried home is punishment enough: the next knock is not
                // the fifth.
                if let Some(k) = self.s.rover_knocks.iter_mut().find(|k| k.who == who) {
                    k.count = 2;
                }
            }
            _ => {}
        }
        if let Some(bell) = &mut self.s.rover_bell {
            bell.deliveries = self.s.rover_deliveries;
        }
        let a = self.edit(who);
        a.emotion = (a.emotion - if hard { 20 } else { 8 }).max(-1000);
        self.s.stats.changes += 1;
        self.remember(
            who,
            event,
            match kind {
                "belled the bot" => "The delivery bot drove into me three times, so I tied a bell on it.".to_string(),
                "sent the bot home" => "I carried the delivery bot back to the depot after it kept driving into me.".to_string(),
                _ => "The delivery bot drove into me.".to_string(),
            },
        );
        self.rover_said(event, serial, who, text);
        true
    }

    fn rover_said(&mut self, event: u64, serial: u64, who: Id, text: String) {
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who, text: text.clone() }];
        }
        self.s.rover_word = RoverWord { serial, who, text, took: false };
    }

    /// The bot hit something that does not give. One more dent.
    pub fn rover_crash(&mut self) -> bool {
        if self.s.rover_dents >= BENT || self.s.rover_bench.is_some() {
            return false;
        }
        self.s.rover_dents += 1;
        true
    }

    /// A hard knock tips the plate out of the tray. The serving is gone.
    pub fn rover_spill(&mut self) -> bool {
        let Some(meal) = self.s.rover_meal.take() else {
            return false;
        };
        let d = &self.s.data;
        let dish = crate::kitchen::dish_name(d, meal.dish);
        let unit = crate::carried::unit_of(d, meal.dish);
        let cook = self.name(meal.cook);
        let detail = format!(
            "The delivery bot crashed and tipped a {unit} of {}’s {dish} onto the road.",
            first(&cook)
        );
        self.log(
            meal.cook,
            "kitchen",
            "bot spilled a bowl",
            None,
            detail,
            Payload::Item {
                item: meal.dish,
                container: None,
                quantity: 1,
                used: false,
            },
            vec![meal.event],
        );
        true
    }

    /// The bot asks the depot to mend it. Whoever is working there does it
    /// by hand; with nobody in, the cradle does it slowly.
    pub fn rover_mend(&mut self) -> bool {
        if self.s.rover_dents == 0 || self.s.rover_bench.is_some() || self.s.rover_grounded.is_some() {
            return false;
        }
        let now = self.s.clock.now;
        let dents = self.s.rover_dents;
        let by = self.rover_mechanic();
        let each = if by.is_some() { BY_HAND } else { CRADLE };
        self.s.rover_bench = Some(Bench {
            until: now + each * Minute::from(dents),
            by,
            dents,
        });
        if let Some(who) = by {
            let serial = self.s.rover_word.serial + 1;
            let roll = (draw(self.s.seed, who * 59 + 3, now + serial) % 3) as usize;
            let text = match dents {
                BENT.. => [
                    "What have you done to your axle? Up on the bench. Don’t watch.",
                    "You limped all the way here like that? Hold still.",
                    "That wheel’s pointing at the sea. Give me a few minutes.",
                ][roll],
                _ => [
                    "Let’s have a look at you. That’ll knock out.",
                    "Been in the wars? Up you come.",
                    "I’ve seen worse. I’ve mended worse. Hold still.",
                ][roll],
            };
            self.s.rover_word = RoverWord { serial, who, text: text.into(), took: false };
        }
        true
    }

    /// Finish a repair or a spell facing the wall whose time has come.
    pub(super) fn update_rover_bench(&mut self) {
        let now = self.s.clock.now;
        if self.s.rover_grounded.is_some_and(|g| now >= g.until) {
            self.s.rover_grounded = None;
        }
        let Some(bench) = self.s.rover_bench.filter(|b| now >= b.until) else {
            return;
        };
        self.s.rover_bench = None;
        self.s.rover_dents = 0;
        self.s.rover_mends += 1;
        let Some(who) = bench.by else { return };
        let name = self.name(who);
        let work = if bench.dents >= BENT {
            "straightened the delivery bot’s axle and beat out its dents".to_string()
        } else if bench.dents == 1 {
            "beat a dent out of the delivery bot".to_string()
        } else {
            "beat the dents out of the delivery bot".to_string()
        };
        let detail = format!("{name} {work} at the depot and riveted a patch over the worst of it.");
        let event = self.log(who, "street", "mended the bot", None, detail, Payload::Bot, vec![]);
        let serial = self.s.rover_word.serial + 1;
        let roll = (draw(self.s.seed, who * 61 + 5, now) % 3) as usize;
        let text = [
            "There. Try not to bring it back by supper.",
            "Good as I can get it. The patch is free.",
            "Off you go. Slower, this time.",
        ][roll];
        self.rover_said(event, serial, who, text.into());
        self.remember(who, event, "I beat the dents out of the delivery bot.".to_string());
    }

    /// A delivery made with a bell on. Enough careful ones and whoever
    /// tied it takes it off again.
    pub(super) fn rover_good_turn(&mut self) {
        let Some(bell) = self.s.rover_bell else { return };
        if self.s.rover_deliveries < bell.deliveries + CAREFUL {
            return;
        }
        self.s.rover_bell = None;
        if let Some(k) = self.s.rover_knocks.iter_mut().find(|k| k.who == bell.by) {
            k.count = 0;
        }
        if self.active_resident(bell.by).is_none() {
            return;
        }
        let name = self.name(bell.by);
        let detail = format!(
            "{name} took the bell off the delivery bot after it made {CAREFUL} deliveries without driving into anyone."
        );
        let event = self.log(bell.by, "street", "bell came off", None, detail, Payload::Bot, vec![bell.event]);
        self.remember(bell.by, event, "I took my bell back off the delivery bot. It had earned that.".to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn someone(sim: &Sim) -> Id {
        sim.active_residents()
            .map(|p| p.id)
            .find(|&j| {
                let p = &sim.s.data.people[j];
                p.machine.is_none() && p.born_at.is_none() && sim.get(j).act != Sleep
            })
            .unwrap()
    }

    #[test]
    fn three_knocks_earn_a_bell_and_a_fourth_a_trip_home() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(9 * 60);
        let who = someone(&sim);
        let mood = sim.get(who).emotion;
        assert!(sim.rover_knock(who, false));
        assert_eq!(sim.s.rover_word.who, who);
        assert!(sim.get(who).emotion < mood);
        assert!(sim.rover_knock(who, true));
        assert!(sim.s.rover_bell.is_none());
        assert!(sim.rover_knock(who, false));
        assert_eq!(sim.s.rover_bell.unwrap().by, who);
        let belled = sim.s.events.iter().rev().find(|e| e.kind == "belled the bot").unwrap();
        assert!(belled.detail.contains(&sim.name(who)) && belled.said.len() == 1);
        assert!(sim.rover_knock(who, false));
        let home = sim.s.rover_grounded.expect("carried home");
        assert!(!sim.rover_knock(who, false), "nothing to hit while facing the wall");
        sim.advance(home.until + 1);
        assert!(sim.s.rover_grounded.is_none());
        // Somebody else starts from the beginning.
        let other = sim
            .active_residents()
            .map(|p| p.id)
            .find(|&j| j != who && sim.s.data.people[j].machine.is_none() && sim.get(j).act != Sleep
                && sim.s.data.people[j].born_at.is_none())
            .unwrap();
        assert!(sim.rover_knock(other, false));
        assert!(sim.s.events.back().unwrap().kind == "bot bumped");
        assert!(sim.audit().is_empty(), "{:?}", sim.audit());
        let (knocks, bell) = (sim.s.rover_knocks.clone(), sim.s.rover_bell);
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.s.rover_knocks, knocks);
        assert_eq!(restored.s.rover_bell, bell);
    }

    #[test]
    fn knocks_are_forgiven_and_careful_deliveries_take_the_bell_off() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(9 * 60);
        let who = someone(&sim);
        sim.rover_knock(who, false);
        sim.rover_knock(who, false);
        sim.advance(9 * 60 + 2 * FORGIVEN + 1);
        sim.rover_knock(who, false);
        assert_eq!(sim.s.rover_knocks[0].count, 1, "two half days forgive two knocks");
        assert!(sim.s.rover_bell.is_none());
        sim.s.rover_knocks[0].count = 2;
        sim.rover_knock(who, false);
        assert!(sim.s.rover_bell.is_some());
        sim.s.rover_deliveries += 1;
        sim.rover_good_turn();
        assert!(sim.s.rover_bell.is_some());
        sim.s.rover_deliveries += 1;
        sim.rover_good_turn();
        assert!(sim.s.rover_bell.is_none());
        assert_eq!(sim.s.events.back().unwrap().kind, "bell came off");
    }

    #[test]
    fn dents_stay_until_the_depot_beats_them_out() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(10 * 60);
        assert!(!sim.rover_mend(), "nothing to mend");
        for _ in 0..5 {
            sim.rover_crash();
        }
        assert_eq!(sim.s.rover_dents, BENT);
        assert!(sim.rover_mend());
        assert!(!sim.rover_mend() && !sim.rover_crash(), "already on the bench");
        let bench = sim.s.rover_bench.unwrap();
        sim.advance(bench.until - 1);
        assert_eq!(sim.s.rover_dents, BENT);
        sim.advance(bench.until + 1);
        assert_eq!((sim.s.rover_dents, sim.s.rover_mends), (0, 1));
        assert!(sim.s.rover_bench.is_none());
        if let Some(who) = bench.by {
            let e = sim.s.events.iter().rev().find(|e| e.kind == "mended the bot").unwrap();
            assert!(e.detail.contains(&sim.name(who)));
        }
        assert!(sim.audit().is_empty(), "{:?}", sim.audit());
    }

    #[test]
    fn an_icon_does_not_budge() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        sim.advance(10 * 60);
        let icon = sim
            .active_residents()
            .map(|p| p.id)
            .find(|&j| sim.s.data.people[j].machine.is_some() && sim.get(j).act != Sleep);
        let Some(icon) = icon else { return };
        for _ in 0..5 {
            assert!(sim.rover_knock(icon, true));
        }
        assert!(sim.s.rover_bell.is_none() && sim.s.rover_grounded.is_none());
        assert!(sim.s.rover_knocks.is_empty());
    }
}
