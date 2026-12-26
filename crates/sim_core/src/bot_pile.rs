//! More than one bag on the bot. The first bag sits in the tray
//! (`rover_loaded`); every further one is piled on top of it and counted
//! here. Nothing holds a pile on but its own weight, so how many arrive is
//! the driver's business: the island only counts what was taken from the
//! depot, what reached a shelf, and what was left lying in the road for
//! somebody else to carry back.
use super::*;
use crate::RoverWord;

/// Bags that can be piled on top of the one in the tray.
pub const PILE: u8 = 4;

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

impl Sim {
    /// One more real bag off the depot store, onto the pile.
    pub fn rover_pile_take(&mut self, station: Id) -> bool {
        let Some(run) = self.shop_run().into_iter().chain(self.shed_run()).find(|r| r.station == station) else {
            return false;
        };
        if !self.s.rover_loaded
            || self.s.rover_meal.is_some()
            || self.s.rover_pile >= PILE
            || self.stock(run.cabinet, run.part) == 0
        {
            return false;
        }
        self.s.container_inventory[run.cabinet][run.part].count -= 1;
        self.s.rover_pile += 1;
        true
    }

    /// Bags that slid off the pile and were left where they fell. Whoever
    /// was nearest carries them back to the depot and says so; with nobody
    /// about they simply turn up there again. No salt is lost, only the trip.
    pub fn rover_pile_left(&mut self, bags: u8, seen_by: Option<Id>) -> bool {
        let bags = bags.min(self.s.rover_pile);
        let Some(run) = self.shop_run().into_iter().chain(self.shed_run()).next() else {
            return false;
        };
        if bags == 0 {
            return false;
        }
        self.s.rover_pile -= bags;
        self.s.container_inventory[run.cabinet][run.part].count += usize::from(bags);
        let who = seen_by.filter(|&w| {
            self.active_resident(w).is_some_and(|p| p.machine.is_none() && p.born_at.is_none())
                && !matches!(self.get(w).act, Sleep)
        });
        let Some(who) = who else { return true };
        let name = self.name(who);
        let what = if bags == 1 { "a bag of salt".to_string() } else { format!("{bags} bags of salt") };
        let detail = format!(
            "The delivery bot left {what} lying in the road. {} carried {} back to the ferry depot.",
            first(&name),
            if bags == 1 { "it" } else { "them" }
        );
        let event = self.log(who, "street", "carried the bot’s salt back", None, detail, Payload::Bot, vec![]);
        let serial = self.s.rover_word.serial + 1;
        let roll = (draw(self.s.seed, who * 67 + 9, self.s.clock.now + serial) % 3) as usize;
        let text = [
            "You’ve dropped something. Several somethings. I’ll take them back, shall I?",
            "Salt in the road, and the bot halfway to the quay. Typical.",
            "Too many at once, little one. These are going back on the shelf.",
        ][roll];
        self.s.rover_word = RoverWord { serial, who, text: text.into(), took: false };
        self.remember(who, event, "I carried the delivery bot’s spilled salt back to the depot.".to_string());
        true
    }

    /// Somebody close by watched a bag slide off the pile.
    pub fn rover_pile_fell(&mut self, who: Id, aboard: u8) -> bool {
        if self.active_resident(who).is_none_or(|p| p.machine.is_some() || p.born_at.is_some())
            || matches!(self.get(who).act, Sleep)
        {
            return false;
        }
        let serial = self.s.rover_word.serial + 1;
        let roll = (draw(self.s.seed, who * 71 + 13, self.s.clock.now + serial) % 4) as usize;
        let text = if aboard == 0 {
            [
                "And there goes the last of it. Well driven.",
                "That’s the lot, then. All over the road.",
                "Ha! Nothing left on top. Pick them up, go on.",
                "I’d have made two trips. Just saying.",
            ][roll]
        } else {
            [
                "Whoa, whoa! You’re shedding!",
                "There goes one. Slower round the corner, little one!",
                "Ha! I knew that pile was too tall.",
                "Mind the salt! That’s somebody’s winter, that is.",
            ][roll]
        };
        self.s.rover_word = RoverWord { serial, who, text: text.into(), took: false };
        true
    }

    /// The pile comes down by one as each bag goes onto a shelf. Whoever is
    /// minding the shop has something to say about a tall one arriving whole.
    pub(super) fn rover_pile_unloaded(&mut self, station: Id) {
        let pile = self.s.rover_pile;
        if pile == 0 {
            self.s.rover_loaded = false;
            return;
        }
        self.s.rover_pile -= 1;
        if pile < 2 {
            return;
        }
        let keeper = self
            .active_residents()
            .map(|p| p.id)
            .filter(|&j| self.get(j).room == station && self.get(j).act == Work)
            .min();
        let Some(who) = keeper else { return };
        let serial = self.s.rover_word.serial + 1;
        if self.s.rover_pile_praised != 0 && self.s.clock.now < self.s.rover_pile_praised + 30 {
            return;
        }
        self.s.rover_pile_praised = self.s.clock.now;
        let roll = (draw(self.s.seed, who * 73 + 17, self.s.clock.now) % 3) as usize;
        let n = pile + 1;
        let text = [
            format!("{n} bags in one go? On that? I’d not have bet on it."),
            format!("Look at the height of that. All {n} of them, and not one in the ditch."),
            format!("{n} at once! Somebody’s been showing off. Thank you, little one."),
        ][roll]
            .clone();
        let name = self.name(who);
        let place = self.s.data.rooms[station].spoken();
        let detail = format!("The delivery bot brought a pile of {n} bags of salt to {place} in one trip. {} watched it come in.", first(&name));
        let event = self.log(who, "street", "bot brought a pile", None, detail, Payload::Bot, vec![]);
        self.s.rover_word = RoverWord { serial, who, text, took: false };
        self.remember(who, event, format!("The delivery bot turned up with {n} bags of salt piled on its lid."));
    }
}

#[test]
fn a_pile_is_real_bags_from_depot_to_shelf() {
    let mut sim = Sim::new(42, crate::VILLAGE);
    let run = sim.shed_run().unwrap();
    let i = run.station;
    sim.s.container_inventory[run.cabinet][run.part].count = 4;
    sim.s.container_inventory[run.shelf][run.part].count = 0;
    assert!(!sim.rover_pile_take(i), "nothing piles on an empty tray");
    assert!(sim.rover_transfer(i, false));
    assert!(sim.rover_pile_take(i) && sim.rover_pile_take(i) && sim.rover_pile_take(i));
    assert!(!sim.rover_pile_take(i), "the depot is out");
    assert_eq!((sim.stock(run.cabinet, run.part), sim.s.rover_pile), (0, 3));
    // One slid off and was left: it goes back to the depot, not into the sea.
    assert!(sim.rover_pile_left(1, None));
    assert_eq!((sim.stock(run.cabinet, run.part), sim.s.rover_pile), (1, 2));
    for left in [2, 1, 0] {
        assert!(sim.rover_transfer(i, true));
        assert_eq!(sim.s.rover_pile, left.max(1) - 1);
        assert_eq!(sim.s.rover_loaded, left > 0);
    }
    assert_eq!(sim.stock(run.shelf, run.part), 3);
    assert_eq!(sim.s.rover_deliveries, 3);
    assert!(!sim.rover_transfer(i, true));
}
