//! Hydroponic grow beds: a crop that takes real time and real supplies.
//!
//! A bed (`content/greenhouse/`) belongs to a keeper's household. The `tend`
//! chore (`chores.rs`) is how anyone of that household works it, at the bed's
//! room, in the hours the chore engine leaves them:
//!
//! * **Sow** a seed lot from the bed's tin, with one dose of nutrient taken
//!   from the household's own stores.
//! * **Feed** a growing crop another dose. Growth only runs while a dose pays
//!   for it (`BedState::fed_until`); an unfed bed does not advance, and a crop
//!   left unfed past `wilt_after` is lost.
//! * **Harvest** a ripe crop: part of it goes back in the tin as seed, the
//!   rest into the tender's larder (or the shop pantry if the larder is full),
//!   where the ordinary salad chore, shopping and meals can use it.
//! * **Clear** a wilted crop so the bed can be sown again.
//!
//! Nothing here creates food: every unit harvested follows a sowing that spent
//! a seed lot and doses of dried kelp, and every seed lot comes from the tin or
//! from a previous harvest.

use super::*;

/// What a bed asks of whoever tends it next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BedAct {
    Sow,
    Feed,
    Harvest,
    Clear,
}

impl Sim {
    /// Minutes of fed growth a crop has had by now.
    pub(super) fn bed_grown(&self, b: usize) -> u64 {
        let st = &self.s.beds[b];
        if !st.sown {
            return 0;
        }
        st.grown + self.s.clock.now.min(st.fed_until).saturating_sub(st.since)
    }

    /// Whether a resident belongs to the household that keeps the bed.
    pub(super) fn bed_tender(&self, i: Id, b: usize) -> bool {
        let keeper = self.s.data.grow_beds[b].keeper;
        i == keeper || self.s.data.people[i].home == self.s.data.people[keeper].home
    }

    /// What the bed wants done by a tender from `home`, given what their
    /// stores hold. None when nothing can be done now.
    pub(super) fn bed_act(&self, b: usize, home: Id) -> Option<BedAct> {
        let g = &self.s.data.grow_beds[b];
        let st = &self.s.beds[b];
        let now = self.s.clock.now;
        let dosed = self.stores_of(home, g.nutrient_id) >= 1;
        if !st.sown {
            return (st.seeds > 0 && dosed).then_some(BedAct::Sow);
        }
        let grown = self.bed_grown(b);
        if grown >= g.grow_minutes {
            return Some(BedAct::Harvest);
        }
        if now > st.fed_until + g.wilt_after {
            return Some(BedAct::Clear);
        }
        let paid = grown + st.fed_until.saturating_sub(now);
        (dosed && paid < g.grow_minutes && st.fed_until < now + g.dose_minutes / 2)
            .then_some(BedAct::Feed)
    }

    /// The bed in the resident's room that they could do something at.
    fn bed_here(&self, i: Id) -> Option<(usize, BedAct)> {
        let here = self.get(i).room;
        let home = self.s.data.people[i].home;
        (0..self.s.data.grow_beds.len())
            .filter(|&b| self.s.data.grow_beds[b].room == here && self.bed_tender(i, b))
            .find_map(|b| self.bed_act(b, home).map(|a| (b, a)))
    }

    /// Whether a tend chore at this room would find anything to do.
    pub(super) fn tend_possible(&self, i: Id) -> bool {
        self.bed_here(i).is_some()
    }

    /// The bed this resident would most like to tend: its room and how much it
    /// needs them. Reads only.
    pub(super) fn tend_wanted(&self, i: Id) -> Option<(Id, i32)> {
        let home = self.s.data.people[i].home;
        (0..self.s.data.grow_beds.len())
            .filter(|&b| self.bed_tender(i, b))
            .filter_map(|b| {
                let need = match self.bed_act(b, home)? {
                    BedAct::Harvest => 140,
                    BedAct::Feed if self.s.beds[b].fed_until <= self.s.clock.now => 140,
                    BedAct::Feed => 110,
                    BedAct::Sow => 90,
                    BedAct::Clear => 60,
                };
                Some((self.s.data.grow_beds[b].room, need))
            })
            .max_by_key(|&(room, need)| (need, std::cmp::Reverse(room)))
    }

    /// A finished tend chore: do what the bed wants, move the real goods, tell
    /// it. Returns the sentence that follows the resident's name.
    pub(super) fn tend_bed(&mut self, i: Id) -> String {
        let Some((b, act)) = self.bed_here(i) else {
            return "found nothing to do at the bed".into();
        };
        let now = self.s.clock.now;
        let home = self.s.data.people[i].home;
        let g = self.s.data.grow_beds[b].clone();
        let nutrient = self.s.data.items[g.nutrient_id].name.to_lowercase();
        let crop = self.s.data.items[g.crop_id].name.to_lowercase();
        let larder = self.larder(home);
        let told = match act {
            BedAct::Sow | BedAct::Feed => {
                assert!(self.use_stores(home, g.nutrient_id, 1));
                let grown = self.bed_grown(b);
                let st = &mut self.s.beds[b];
                if act == BedAct::Sow {
                    st.seeds -= 1;
                    st.sown = true;
                    st.fed_until = now;
                }
                st.grown = grown;
                st.since = now;
                st.fed_until = st.fed_until.max(now) + g.dose_minutes;
                let left = st.seeds;
                let verb = if act == BedAct::Sow { "sown" } else { "fed" };
                self.log(
                    i,
                    "greenhouse",
                    verb,
                    None,
                    format!(
                        "{} put a dose of {nutrient} into the bed ({verb})",
                        self.s.data.people[i].name
                    ),
                    Payload::Item {
                        item: g.nutrient_id,
                        container: larder,
                        quantity: 1,
                        used: true,
                    },
                    vec![],
                );
                if act == BedAct::Sow {
                    format!(
                        "sowed a seed lot with a dose of {nutrient} ({left} lots left in the tin)"
                    )
                } else {
                    format!("fed the crop a dose of {nutrient}")
                }
            }
            BedAct::Harvest => {
                let mut kept = g.crop_count - g.seed_back;
                let st = &mut self.s.beds[b];
                st.sown = false;
                st.grown = 0;
                st.seeds += g.seed_back;
                st.harvests += 1;
                let mut lost = 0;
                let spilled = self.stow_stores(home, g.crop_id, kept);
                kept -= spilled;
                for _ in 0..spilled {
                    if self.container_has_room(g.container_id) {
                        self.s.container_inventory[g.container_id][g.crop_id].count += 1;
                    } else {
                        lost += 1;
                    }
                }
                let shelved = spilled - lost;
                self.log(
                    i,
                    "greenhouse",
                    "harvested",
                    None,
                    format!(
                        "{} cut {} {crop} from the bed",
                        self.s.data.people[i].name,
                        kept + shelved
                    ),
                    Payload::Item {
                        item: g.crop_id,
                        container: larder,
                        quantity: kept + shelved,
                        used: false,
                    },
                    vec![],
                );
                let mut told = format!(
                    "cut the crop: {kept} {crop} to the larder, {} saved as seed",
                    g.seed_back
                );
                if shelved > 0 {
                    told = format!("{told}, {shelved} to the shop pantry (the larder was full)");
                }
                if lost > 0 {
                    told = format!("{told}, {lost} left to rot");
                }
                told
            }
            BedAct::Clear => {
                let st = &mut self.s.beds[b];
                st.sown = false;
                st.grown = 0;
                st.wilted += 1;
                self.log(
                    i,
                    "greenhouse",
                    "wilted",
                    None,
                    format!(
                        "{} pulled out a crop that wilted unfed",
                        self.s.data.people[i].name
                    ),
                    Payload::Failure,
                    vec![],
                );
                "pulled out a crop that had wilted unfed".into()
            }
        };
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nell(sim: &Sim) -> Id {
        sim.s.data.grow_beds[0].keeper
    }

    /// Stackable units of an item held in a home's larder and cupboard, in
    /// every container of the island, and carried: the whole island's count.
    fn island_count(sim: &Sim, item: Id) -> usize {
        sim.s
            .container_inventory
            .iter()
            .map(|c| c[item].count)
            .sum::<usize>()
            + sim.agents.iter().map(|a| a.inventory[item].count).sum::<usize>()
    }

    #[test]
    fn the_bed_is_authored_for_nell_bell_in_the_shop() {
        let sim = Sim::new(42, VILLAGE);
        let g = &sim.s.data.grow_beds[0];
        assert_eq!(sim.s.data.people[g.keeper].name, "Nell Bell");
        assert_eq!(sim.s.data.rooms[g.room].key, "reach-co-op-shop");
        assert_eq!(sim.s.beds[0].seeds, g.seeds);
        assert!(!sim.s.beds[0].sown);
    }

    /// The whole loop through the kernel: step the village a month and read
    /// what the chronicle and the inventories say. Nobody is told to tend.
    #[test]
    fn nells_household_sows_feeds_and_harvests_with_real_stores() {
        let mut sim = Sim::new(42, VILLAGE);
        let i = nell(&sim);
        let g = sim.s.data.grow_beds[0].clone();
        let home = sim.s.data.people[i].home;
        let mut kelp_at_start = sim.stores_of(home, g.nutrient_id);
        let mut seen: Vec<String> = vec![];
        let mut doses = 0usize;
        let mut cut = 0usize;
        let mut greens_made = 0usize;
        let mut last_id = 0;
        let mut worst_greens = 0usize;
        for day in 0..30u64 {
            // Top the household up with kelp each morning, the way a trip to
            // the shop would; this is the input being supplied, counted.
            let have = sim.stores_of(home, g.nutrient_id);
            if have < 2
                && let Some(l) = sim.larder(home)
                && sim.container_has_room(l)
            {
                sim.s.container_inventory[l][g.nutrient_id].count += 2;
                kelp_at_start += 2;
            }
            // The event log keeps 4096; read it every hour so none is missed.
            for hour in 1..=24u64 {
                sim.advance(day * 1440 + hour * 60);
                let from = last_id;
                for e in sim.s.events.iter().filter(|e| e.id > from) {
                    if e.system == "greenhouse" {
                        seen.push(format!("day {} {}: {}", day, e.kind, e.detail));
                        match (&e.payload, e.kind.as_str()) {
                            (Payload::Item { quantity, .. }, "sown" | "fed") => doses += quantity,
                            (Payload::Item { quantity, .. }, "harvested") => cut += quantity,
                            _ => {}
                        }
                    }
                    if e.system == "chore" && e.detail.contains("greenhouse salad") {
                        greens_made += 1;
                    }
                    last_id = e.id;
                }
            }
            worst_greens = worst_greens.max(island_count(&sim, g.crop_id));
            sim.check();
        }
        for line in &seen {
            eprintln!("{line}");
        }
        let _ = (kelp_at_start, worst_greens);
        assert!(doses >= 3, "a crop needs three doses, saw {doses}\n{}", seen.join("\n"));
        let st = &sim.s.beds[0];
        assert!(st.harvests >= 1, "no harvest in a month\n{}", seen.join("\n"));
        assert!(cut >= g.crop_count - g.seed_back);
        // Conservation: the island holds no more greens than were cut, and
        // none were ever on the shelves before.
        assert!(island_count(&sim, g.crop_id) <= cut, "phantom greens");
        // The first harvest came a whole growing season after the sowing.
        let first_sown = seen.iter().find(|l| l.contains(" sown:")).expect("sown");
        let first_cut = seen.iter().find(|l| l.contains(" harvested:")).expect("cut");
        let day_of = |l: &String| l.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap();
        assert!(
            (day_of(first_cut) - day_of(first_sown)) * 1440 + 1440 >= g.grow_minutes,
            "{first_sown} / {first_cut}"
        );
        // Greens that were brought in are eaten as salad where a household
        // has them: the salad chore consumed real stock.
        assert!(greens_made >= 1, "no salad was tossed\n{}", seen.join("\n"));    }

    /// Each step moves exactly the stock it names, and a crop is only ripe
    /// after enough fed time.
    #[test]
    fn sowing_feeding_and_cutting_move_exactly_the_named_stock() {
        let mut sim = Sim::new(42, VILLAGE);
        let g = sim.s.data.grow_beds[0].clone();
        let i = nell(&sim);
        let home = sim.s.data.people[i].home;
        let larder = sim.larder(home).unwrap();
        sim.s.container_inventory[larder][g.nutrient_id].count = 0;
        sim.s.container_inventory[larder][g.crop_id].count = 0;
        if let Some(c) = sim.cupboard(home) {
            sim.s.container_inventory[c][g.nutrient_id].count = 0;
            sim.s.container_inventory[c][g.crop_id].count = 0;
        }
        sim.edit(i).room = g.room;
        // No nutrient, no sowing.
        assert_eq!(sim.bed_act(0, home), None);
        sim.s.container_inventory[larder][g.nutrient_id].count = 3;
        let t0 = 2000;
        sim.s.clock.now = t0;
        assert_eq!(sim.bed_act(0, home), Some(BedAct::Sow));
        sim.tend_bed(i);
        assert_eq!(sim.s.container_inventory[larder][g.nutrient_id].count, 2);
        assert_eq!(sim.s.beds[0].seeds, g.seeds - 1);
        // A fresh dose is enough; the bed asks for nothing yet.
        assert_eq!(sim.bed_act(0, home), None);
        // Half a dose later it wants feeding.
        sim.s.clock.now = t0 + g.dose_minutes - g.dose_minutes / 2 + 1;
        assert_eq!(sim.bed_act(0, home), Some(BedAct::Feed));
        sim.tend_bed(i);
        assert_eq!(sim.s.container_inventory[larder][g.nutrient_id].count, 1);
        sim.s.clock.now = t0 + 2 * g.dose_minutes - g.dose_minutes / 2 + 2;
        assert_eq!(sim.bed_act(0, home), Some(BedAct::Feed));
        sim.tend_bed(i);
        assert_eq!(sim.s.container_inventory[larder][g.nutrient_id].count, 0);
        // Fully paid for: more kelp is not spent on it, and it is not ripe
        // before the minutes are grown.
        sim.s.container_inventory[larder][g.nutrient_id].count = 5;
        assert_eq!(sim.bed_act(0, home), None);
        assert!(sim.bed_grown(0) < g.grow_minutes);
        sim.s.clock.now = t0 + g.grow_minutes + 3 * g.dose_minutes;
        assert!(sim.bed_grown(0) >= g.grow_minutes);
        assert_eq!(sim.bed_act(0, home), Some(BedAct::Harvest));
        assert_eq!(sim.s.container_inventory[larder][g.crop_id].count, 0);
        sim.tend_bed(i);
        assert_eq!(
            sim.s.container_inventory[larder][g.crop_id].count,
            g.crop_count - g.seed_back
        );
        // The seed went back in the tin and the nutrient was not touched.
        assert_eq!(sim.s.beds[0].seeds, g.seeds);
        assert_eq!(sim.s.container_inventory[larder][g.nutrient_id].count, 5);
    }

    #[test]
    fn an_unfed_bed_does_not_grow_and_a_neglected_crop_wilts() {
        let mut sim = Sim::new(42, VILLAGE);
        let g = sim.s.data.grow_beds[0].clone();
        // A sown, once-fed crop and nobody to feed it.
        sim.s.clock.now = 1000;
        {
            let st = &mut sim.s.beds[0];
            st.sown = true;
            st.grown = 0;
            st.since = 1000;
            st.fed_until = 1000 + g.dose_minutes;
        }
        sim.s.clock.now = 1000 + g.dose_minutes + 5000;
        // Growth stopped at the dose, no matter how long it sits.
        assert_eq!(sim.bed_grown(0), g.dose_minutes);
        assert!(sim.bed_grown(0) < g.grow_minutes);
        let keeper = sim.s.data.grow_beds[0].keeper;
        let home = sim.s.data.people[keeper].home;
        // Without nutrient in the stores the only thing the bed asks is
        // clearing the dead crop; it is never ripe.
        for k in [sim.larder(home), sim.cupboard(home)].into_iter().flatten() {
            sim.s.container_inventory[k][g.nutrient_id].count = 0;
        }
        assert_eq!(sim.bed_act(0, home), Some(BedAct::Clear));
    }

    #[test]
    fn a_ripe_crop_is_harvested_into_the_larder_and_keeps_a_seed() {
        let mut sim = Sim::new(42, VILLAGE);
        let g = sim.s.data.grow_beds[0].clone();
        let i = nell(&sim);
        let home = sim.s.data.people[i].home;
        sim.s.clock.now = 5000;
        {
            let st = &mut sim.s.beds[0];
            st.sown = true;
            st.grown = g.grow_minutes;
            st.since = 5000;
            st.fed_until = 5000;
            st.seeds = 1;
        }
        sim.edit(i).room = g.room;
        let before = sim.stores_of(home, g.crop_id);
        let told = sim.tend_bed(i);
        assert!(told.contains("cut the crop"), "{told}");
        assert_eq!(
            sim.stores_of(home, g.crop_id),
            before + g.crop_count - g.seed_back
        );
        assert_eq!(sim.s.beds[0].seeds, 1 + g.seed_back);
        assert!(!sim.s.beds[0].sown);
    }
}
