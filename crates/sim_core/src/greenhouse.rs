//! Household and paid greenhouse growing on the shared crop clock.

use super::*;

mod coop;
mod crop;
pub(crate) use coop::COOP_DISPATCH;
pub use coop::COOP_GREENHOUSE;
mod scene;
pub use crop::{BedConditions, BedLight, Cohort, Crop, CropStage};
pub use scene::COMPARE_AFTER_SOWING;

/// One grow bed and the crop in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrowBed {
    pub name: String,
    pub room: Id,
    /// The resident whose household tends it.
    pub keeper: Id,
    /// Grocery fed to the crop, one dose at a time.
    pub nutrient: Id,
    /// Grocery the crop yields.
    pub crop: Id,
    /// Units a harvest gives.
    pub crop_count: usize,
    /// Of those, units kept back as seed for the next sowing.
    pub seed_back: usize,
    /// Favorable growth minutes from sowing to the first cut.
    pub grow_minutes: u64,
    /// Minutes of growth one dose of nutrient pays for.
    pub dose_minutes: u64,
    /// Minutes of accumulated severe stress the crop can survive.
    pub wilt_after: u64,
    /// Seed lots in the bed's tin.
    pub seeds: usize,
    /// A crop is in the bed.
    #[serde(default)]
    pub sown: bool,
    /// Fed minutes carried by a legacy crop before its current dose.
    #[serde(default)]
    pub grown: Minute,
    #[serde(default)]
    pub since: Minute,
    /// The minute the last dose of nutrient runs out.
    #[serde(default)]
    pub fed_until: Minute,
    #[serde(default)]
    pub harvests: u32,
    #[serde(default)]
    pub wilted: u32,
    #[serde(default)]
    pub profile: Crop,
    #[serde(default)]
    pub conditions: BedConditions,
    /// Absent for an empty bed or a crop already sown in an older save.
    #[serde(default)]
    pub cohort: Option<Cohort>,
}

/// What a bed asks of whoever tends it next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BedAct {
    Sow,
    Feed,
    Harvest,
    Clear,
}

pub(crate) const WINDOWSILL_SALAD_BED: &str = "windowsill salad bed";

impl Sim {
    pub(super) fn open_home_gardens(&mut self) {
        let gardeners: Vec<_> = self
            .active_residents()
            .filter(|p| p.machine.is_none() && p.likes == "gardening")
            .map(|p| p.id)
            .collect();
        for keeper in gardeners {
            let Some(mut bed) = self.salad_bed(keeper) else {
                continue;
            };
            let home = bed.room;
            let room = &self.s.data.rooms[home];
            if room.outdoor
                || room.width < 8.0
                || room.depth < 6.0
                || !(16..=22).contains(&room.temperature)
                || self.larder(home).is_none()
                || self.stores_room(home) < bed.crop_count
                || self.stores_of(home, bed.nutrient) == 0
                || self.s.beds.iter().any(|existing| existing.room == home)
            {
                continue;
            }
            // A passive tray needs daylight and longer doses than the lamp bed.
            bed.name = WINDOWSILL_SALAD_BED.into();
            bed.conditions.light = BedLight::Daylight;
            bed.dose_minutes = 7 * 1440;
            self.install_grow_bed(bed);
        }
    }

    /// A bed of salad greens fed on dried kelp, in the keeper's own home:
    /// two seed lots and two bunches a cut after roughly five favorable days. The scenario that installs it may set other times.
    pub fn salad_bed(&self, keeper: Id) -> Option<GrowBed> {
        let d = &self.s.data;
        Some(GrowBed {
            name: "hydroponic salad bed".into(),
            room: d.people.get(keeper)?.home,
            keeper,
            nutrient: d.item_id("dried-kelp")?,
            crop: d.item_id("salad-greens")?,
            crop_count: 2,
            seed_back: 0,
            grow_minutes: Crop::Lettuce.maturity(),
            dose_minutes: 3 * 1440,
            wilt_after: 2 * 1440,
            seeds: 2,
            sown: false,
            grown: 0,
            since: 0,
            fed_until: 0,
            harvests: 0,
            wilted: 0,
            profile: Crop::Lettuce,
            conditions: BedConditions::default(),
            cohort: None,
        })
    }

    /// Put a bed on the island. Returns its index in `State::beds`.
    pub fn install_grow_bed(&mut self, bed: GrowBed) -> usize {
        assert!(
            bed.valid(&self.s.data, self.s.clock.now),
            "invalid grow bed {}",
            bed.name
        );
        self.s.beds.push(bed);
        self.s.beds.len() - 1
    }


    pub(super) fn take_assignment(&mut self, i: Id) -> Option<Plan> {
        if self.s.assigned.is_empty() {
            return None;
        }
        self.s.assigned.remove(&i)
    }

    /// Minutes of fed growth a crop has had by now.
    fn bed_grown(&self, b: usize) -> u64 {
        let st = &self.s.beds[b];
        if !st.sown {
            return 0;
        }
        if let Some(crop) = &st.cohort {
            return crop.growth / 100;
        }
        st.grown + self.s.clock.now.min(st.fed_until).saturating_sub(st.since)
    }

    /// Whether a resident belongs to the household that keeps the bed.
    pub(super) fn bed_tender(&self, i: Id, b: usize) -> bool {
        let people = &self.s.data.people;
        let keeper = self.s.beds[b].keeper;
        self.s.data.rooms[self.s.beds[b].room].key != COOP_GREENHOUSE
            && people[i].machine.is_none()
            && (i == keeper || people[i].home == people[keeper].home)
    }

    /// Units of free room in a home's larder and cupboard.
    fn stores_room(&self, home: Id) -> usize {
        [self.larder(home), self.cupboard(home)]
            .into_iter()
            .flatten()
            .map(|c| {
                self.s.data.containers[c]
                    .capacity
                    .saturating_sub(self.container_load(c))
            })
            .sum()
    }

    /// What the bed wants done by a tender from `home`, given what their
    /// stores hold. None when nothing can be done now.
    fn bed_act(&self, b: usize, home: Id) -> Option<BedAct> {
        let st = &self.s.beds[b];
        let now = self.s.clock.now;
        let dosed = self.stores_of(home, st.nutrient) >= 1;
        if !st.sown {
            return (st.seeds > 0 && dosed).then_some(BedAct::Sow);
        }
        if st.cohort.is_some() {
            return match st.stage() {
                CropStage::Senescent => Some(BedAct::Clear),
                CropStage::Harvestable => (self.stores_room(home) >= st.crop_count - st.seed_back)
                    .then_some(BedAct::Harvest),
                _ => (dosed && st.fed_until.saturating_sub(now) < st.dose_minutes.div_ceil(2))
                    .then_some(BedAct::Feed),
            };
        }
        // Let already-sown lots from old saves finish under their original rules.
        let grown = self.bed_grown(b);
        if grown >= st.grow_minutes {
            let kept = st.crop_count - st.seed_back;
            return (self.stores_room(home) >= kept).then_some(BedAct::Harvest);
        }
        if now > st.fed_until.saturating_add(st.wilt_after) {
            return Some(BedAct::Clear);
        }
        let paid = grown + st.fed_until.saturating_sub(now);
        (dosed && paid < st.grow_minutes && st.fed_until < now + st.dose_minutes / 2)
            .then_some(BedAct::Feed)
    }

    /// The bed in the resident's room that they could do something at.
    pub(crate) fn bed_work_at(&self, i: Id, room: Id) -> Option<(usize, BedAct)> {
        let home = self.s.data.people[i].home;
        (0..self.s.beds.len())
            .filter(|&b| self.s.beds[b].room == room && self.bed_tender(i, b))
            .find_map(|b| self.bed_act(b, home).map(|a| (b, a)))
    }

    /// Whether this room holds a grow bed the resident's household keeps:
    /// the one place their leisure gardening is done.
    pub fn garden_at(&self, i: Id, room: Id) -> bool {
        (0..self.s.beds.len()).any(|b| self.s.beds[b].room == room && self.bed_tender(i, b))
    }

    /// Whether a tend chore at this room would find anything to do.
    pub(super) fn tend_possible(&self, i: Id) -> bool {
        self.bed_work_at(i, self.get(i).room).is_some()
    }

    /// A finished tend chore: do what the bed wants, move the real goods, log
    /// it. Returns the sentence that follows the resident's name.
    pub(super) fn tend_bed(&mut self, i: Id) -> String {
        let Some((b, act)) = self.bed_work_at(i, self.get(i).room) else {
            return "found nothing to do at the bed".into();
        };
        let now = self.s.clock.now;
        let home = self.s.data.people[i].home;
        let who = self.s.data.people[i].name.clone();
        let g = self.s.beds[b].clone();
        let at = self.s.data.rooms[g.room].name.clone();
        let nutrient = self.s.data.items[g.nutrient].name.to_lowercase();
        let crop = self.s.data.items[g.crop].name.to_lowercase();
        let (kind, told, payload) = match act {
            BedAct::Sow | BedAct::Feed => {
                // The dose comes out of the household's own stores.
                let from = [self.larder(home), self.cupboard(home)]
                    .into_iter()
                    .flatten()
                    .find(|&c| self.s.container_inventory[c][g.nutrient].count > 0);
                assert!(self.use_stores(home, g.nutrient, 1));
                let grown = self.bed_grown(b);
                let st = &mut self.s.beds[b];
                if act == BedAct::Sow {
                    st.seeds -= 1;
                    st.sown = true;
                    st.grown = 0;
                    st.fed_until = now;
                    st.cohort = Some(Cohort::sown(self.s.seed, b, now));
                }
                if st.cohort.is_none() {
                    st.grown = grown;
                    st.since = now;
                } else if st.fed_until <= now {
                    st.since = now;
                }
                st.fed_until = st.fed_until.max(now).saturating_add(g.dose_minutes);
                let left = st.seeds;
                let (kind, told) = if act == BedAct::Sow {
                    (
                        "sown",
                        format!(
                            "sowed the {} at {at} with a dose of {nutrient} ({left} seed lots left in the tin)",
                            g.name
                        ),
                    )
                } else {
                    (
                        "fed",
                        format!("fed the {} at {at} a dose of {nutrient}", g.name),
                    )
                };
                let payload = Payload::Item {
                    item: g.nutrient,
                    container: from,
                    quantity: 1,
                    used: true,
                };
                (kind, told, payload)
            }
            BedAct::Harvest => {
                let kept = g.crop_count - g.seed_back;
                let larder = self.larder(home);
                let in_larder =
                    |sim: &Sim| larder.map_or(0, |l| sim.s.container_inventory[l][g.crop].count);
                let before = in_larder(self);
                let spilled = self.stow_stores(home, g.crop, kept);
                assert_eq!(
                    spilled, 0,
                    "a harvest is only cut when the stores have room"
                );
                let to_larder = in_larder(self) - before;
                let st = &mut self.s.beds[b];
                let regrowth = st
                    .cohort
                    .as_ref()
                    .and_then(|crop| st.profile.regrowth(crop.cuts));
                if let Some(percent) = regrowth {
                    let growth = st.target() * percent / 100;
                    st.cohort.as_mut().unwrap().after_cut(growth, now);
                } else {
                    st.sown = false;
                    st.grown = 0;
                    st.cohort = None;
                    st.seeds += g.seed_back;
                }
                st.harvests += 1;
                // Groceries go to the larder first and the cupboard after.
                let into = if to_larder > 0 {
                    larder
                } else {
                    self.cupboard(home)
                };
                let name = |c: Option<Id>| {
                    c.map_or_else(
                        || "household stores".to_string(),
                        |c| self.s.data.containers[c].name.clone(),
                    )
                };
                let place = if to_larder > 0 && to_larder < kept {
                    format!("{} and {}", name(larder), name(self.cupboard(home)))
                } else {
                    name(into)
                };
                let result = if regrowth.is_some() {
                    ", leaving the plants to regrow".to_owned()
                } else if g.seed_back > 0 {
                    format!(", {} saved as seed", g.seed_back)
                } else {
                    String::new()
                };
                let told = format!(
                    "harvested {kept} {crop} from the {} at {at} into the {place}{result}",
                    g.name
                );
                let payload = Payload::Item {
                    item: g.crop,
                    container: into,
                    quantity: kept,
                    used: false,
                };
                ("harvested", told, payload)
            }
            BedAct::Clear => {
                let st = &mut self.s.beds[b];
                st.sown = false;
                st.grown = 0;
                st.cohort = None;
                st.wilted += 1;
                let told = format!("cleared the spent crop from the {} at {at}", g.name);
                ("wilted", told, Payload::Failure)
            }
        };
        self.log(
            i,
            "greenhouse",
            kind,
            None,
            format!("{who} {told}"),
            payload,
            vec![],
        );
        told
    }
}

#[cfg(test)]
mod garden_tests {
    use super::*;

    /// Leisure gardening happens at a grow tray the household keeps, never
    /// on bare ground in the street.
    #[test]
    fn gardeners_garden_at_their_own_tray() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let gardening = sim.s.data.leisure("gardening").unwrap();
        let gardeners: Vec<Id> = sim
            .active_residents()
            .filter(|p| p.machine.is_none() && p.likes == "gardening")
            .map(|p| p.id)
            .collect();
        let housed = gardeners
            .iter()
            .filter(|&&i| sim.garden_at(i, sim.s.data.people[i].home))
            .count();
        println!("{} gardeners, {housed} with a tray at home", gardeners.len());
        assert!(housed * 10 >= gardeners.len() * 9, "{housed} of {}", gardeners.len());
        let mut sessions = 0;
        for step in 1..=7 * 96 {
            sim.advance(step * 15);
            for &i in &gardeners {
                let a = sim.get(i);
                if a.session == Some(gardening) {
                    sessions += 1;
                    assert!(sim.garden_at(i, a.room), "gardening with nothing to tend");
                }
            }
        }
        println!("{sessions} quarter hours of gardening in a week");
        assert!(sessions > 0);
    }
}

