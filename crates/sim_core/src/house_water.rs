//! Household washing draws from stored rainwater or a pail carried home
//! from the existing wash-house tank.

use super::*;

/// Units a full butt holds.
pub const BUTT_FULL: i32 = 6;
/// Units one carried pail puts back.
pub const PAIL: i32 = 4;
/// The chore kind that fills a pail at the water point and pours it in.
pub(crate) const FETCH_KIND: &str = "fetch-water";

impl Sim {
    /// Units of water in a home's butt now.
    pub fn house_water(&self, home: Id) -> i32 {
        (BUTT_FULL - self.upkeep(home).water_drawn).clamp(0, BUTT_FULL)
    }

    /// Take units of water out of a home's butt for washing. False, and
    /// nothing taken, when the butt holds less than that.
    pub(crate) fn draw_house_water(&mut self, home: Id, units: i32) -> bool {
        if units <= 0 {
            return true;
        }
        if self.house_water(home) < units {
            return false;
        }
        self.s.upkeep.entry(home).or_default().water_drawn += units;
        true
    }

    /// Put units back in a home's butt, as far as it holds.
    fn fill_house_water(&mut self, home: Id, units: i32) -> i32 {
        let u = self.s.upkeep.entry(home).or_default();
        let added = units.min(u.water_drawn).max(0);
        u.water_drawn -= added;
        added
    }

    /// What a stack of unwashed dishes takes off a meal at home: nothing
    /// for a few after the last meal, then more with each one, so a table
    /// buried since the butt ran dry sends the household to the counter.
    pub(crate) fn dishes_piled(&self, home: Id) -> i32 {
        ((self.upkeep(home).dishes - 6).max(0) * 3).min(24)
    }

    /// The water washing a home's waiting dishes needs, beyond what its
    /// butt holds now. Zero when nothing waits or the butt has enough.
    pub fn water_short(&self, home: Id) -> i32 {
        let up = self.upkeep(home);
        if up.dishes < 3 {
            return 0;
        }
        let need = self
            .s
            .data
            .chores
            .iter()
            .filter(|c| c.kind == "wash" && c.water > 0)
            .map(|c| c.water)
            .min()
            .unwrap_or(0);
        (need - self.house_water(home)).max(0)
    }

    fn water_point(&self, home: Id) -> Option<Id> {
        let room = self.wash_house_room()?;
        (self.s.data.district(home) == self.s.data.district(room)).then_some(room)
    }

    fn water_point_closed(&self, i: Id, room: Id) -> Option<&'static str> {
        let now = self.s.clock.now;
        if storms::spell_at(self.s.seed, now).is_some_and(|s| s.kind == storms::SpellKind::Gale) {
            return Some("a gale is blowing");
        }
        if !self.can_draw_household_pail() {
            return Some("the wash-house tank has too little water to spare");
        }
        self.present[room]
            .iter()
            .any(|&j| j != i && self.filling_pail(j, room))
            .then_some("someone else was already filling at the wash house")
    }

    /// Whether a resident is at work filling a pail in this room.
    fn filling_pail(&self, j: Id, room: Id) -> bool {
        let a = self.get(j);
        a.room == room
            && a.act == Personal
            && a.chore_run
                .is_some_and(|k| self.s.data.chores[k].kind == FETCH_KIND)
    }

    /// The chore offer for the water: home with a pail in hand, or out to
    /// the water point when washing waits on it. The need, or None.
    pub(crate) fn water_offer(&self, i: Id) -> Option<(Id, i32)> {
        let home = self.s.data.people[i].home;
        let up = self.upkeep(home);
        if up.pail == Some(i) {
            return Some((home, 300));
        }
        if up.pail.is_some() || self.water_short(home) == 0 {
            return None;
        }
        let point = self.water_point(home)?;
        if self.water_point_closed(i, point).is_some() {
            return None;
        }
        // Worth a little less than the washing it makes possible: the walk
        // is the price of clean dishes.
        Some((point, up.dishes * 9 - 15))
    }

    /// A fetch chore has reached its room: the water point (fill) or home
    /// (pour). Returns why it cannot go on.
    pub(crate) fn begin_fetch_water(&self, i: Id, here: Id) -> Option<String> {
        let home = self.s.data.people[i].home;
        let up = self.upkeep(home);
        if here == home {
            return (up.pail != Some(i)).then(|| "there was no pail to pour".into());
        }
        if up.pail.is_some() {
            return Some("a pail was already on its way home".into());
        }
        if Some(here) != self.water_point(home) {
            return Some("there is no wash-house tank here".into());
        }
        self.water_point_closed(i, here).map(String::from)
    }

    /// A fetch chore is done: the pail is filled, or poured into the butt.
    pub(crate) fn settle_fetch_water(&mut self, i: Id, here: Id) -> String {
        let home = self.s.data.people[i].home;
        if here == home {
            return self.pour_pail(i).map_or_else(
                || "set down an empty pail".into(),
                |added| {
                    format!(
                        "poured {added} units of water into the butt; it holds {} of {BUTT_FULL}",
                        self.house_water(home)
                    )
                },
            );
        }
        if self.upkeep(home).pail.is_some() || !self.draw_household_pail() {
            return "left without filling a pail".into();
        }
        self.s.upkeep.entry(home).or_default().pail = Some(i);
        format!(
            "filled a pail at {} to carry home for the washing",
            self.s.data.rooms[here].name
        )
    }

    /// Empty the resident's pail into the home's butt. The units it added.
    fn pour_pail(&mut self, i: Id) -> Option<i32> {
        let home = self.s.data.people[i].home;
        if self.upkeep(home).pail != Some(i) {
            return None;
        }
        let now = self.s.clock.now;
        let u = self.s.upkeep.entry(home).or_default();
        u.pail = None;
        u.water_fetched = Some((i, now));
        Some(self.fill_house_water(home, PAIL))
    }

    /// A pail carried home but not poured by its chore (the evening ran out,
    /// or a meal came first) is emptied when the carrier next finishes
    /// anything else at home.
    pub(crate) fn pour_pail_on_the_way_in(&mut self, i: Id, act: Act) {
        let home = self.s.data.people[i].home;
        if matches!(act, Travel | Personal)
            || self.get(i).room != home
            || self.upkeep(home).pail != Some(i)
        {
            return;
        }
        let Some(added) = self.pour_pail(i) else {
            return;
        };
        let note = format!(
            "{} emptied {added} units into the water butt: {} of {BUTT_FULL} units",
            self.s.data.people[i].name,
            self.house_water(home)
        );
        self.log(
            i,
            "household",
            "water",
            None,
            note,
            Payload::Failure,
            vec![],
        );
    }

    /// Credit the rain that actually fell during the completed day to
    /// every home's butt.
    pub(crate) fn rain_into_butts(&mut self, day: u64) {
        let wet = (0..1440)
            .step_by(240)
            .filter(|m| self.weather_at(day * 1440 + m + 239).precip)
            .count() as i32;
        if wet == 0 {
            return;
        }
        let homes: Vec<Id> = self
            .s
            .upkeep
            .iter()
            .filter(|(_, u)| u.water_drawn > 0)
            .map(|(&h, _)| h)
            .collect();
        for home in homes {
            self.fill_house_water(home, wet);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sim_with_home() -> (Sim, Id, Id) {
        let sim = Sim::new(42, ISLAND);
        let i = sim
            .s
            .data
            .active_residents()
            .find(|p| p.machine.is_none() && sim.water_point(p.home).is_some())
            .unwrap()
            .id;
        let home = sim.s.data.people[i].home;
        (sim, i, home)
    }

    /// Washing draws real units and is refused when the butt is short; a
    /// fetched pail puts water back and is recorded against its carrier.
    #[test]
    fn washing_draws_the_butt_and_a_fetched_pail_refills_it() {
        let (mut sim, i, home) = sim_with_home();
        assert_eq!(sim.house_water(home), BUTT_FULL);
        assert!(sim.draw_house_water(home, 4));
        assert!(!sim.draw_house_water(home, 4), "no phantom water");
        assert_eq!(sim.house_water(home), 2);
        sim.s.upkeep.entry(home).or_default().dishes = 9;
        sim.s.upkeep.entry(home).or_default().water_drawn = BUTT_FULL;
        assert!(sim.water_short(home) > 0);
        let point = sim.water_point(home).unwrap();
        sim.settle_fetch_water(i, point);
        assert!(!sim.can_draw_household_pail());
        assert_eq!(sim.upkeep(home).pail, Some(i));
        // Another of the household does not set out with a pail on its way.
        assert_eq!(sim.water_offer(i).map(|o| o.0), Some(home));
        sim.settle_fetch_water(i, home);
        assert_eq!(sim.house_water(home), PAIL);
        assert_eq!(sim.upkeep(home).pail, None);
        assert_eq!(sim.upkeep(home).water_fetched.map(|w| w.0), Some(i));
    }
}
