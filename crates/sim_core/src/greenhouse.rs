//! A hydroponic grow bed: a crop that takes real time and real supplies.
//!
//! Opt-in. The default world has no bed: a scenario installs one
//! (`Sim::install_grow_bed`, `State::beds`) and assigns a resident to work it
//! (`Sim::assign_chore`, `State::assigned`). The `tend` chore (`chores.rs`)
//! is how a member of the keeper's household works it, at the bed's room:
//!
//! * **Sow** a seed lot from the bed's tin, with one dose of nutrient taken
//!   from the household's own stores.
//! * **Feed** a growing crop another dose. Growth only runs while a dose pays
//!   for it (`GrowBed::fed_until`); an unfed bed does not advance, and a crop
//!   left unfed past `wilt_after` is lost.
//! * **Harvest** a ripe crop: part of it goes back in the tin as seed, the
//!   rest into the tender's larder. A ripe crop waits in the bed until the
//!   stores have room for all of it, so nothing is cut to be thrown away.
//! * **Clear** a wilted crop so the bed can be sown again.
//!
//! From the larder the greens are ordinary stock: the `toss-a-green-salad`
//! cook chore takes them out and leaves portions of green salad, eaten like
//! any other home meal. Nothing here creates food: every unit cut follows a
//! sowing that spent a seed lot and a dose of the household's own nutrient.
//! There is no ledger of its own: the larder, the chore log and the meal log
//! are the accounts.

use super::*;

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
    /// Minutes of fed growth from sowing to ripe.
    pub grow_minutes: u64,
    /// Minutes of growth one dose of nutrient pays for.
    pub dose_minutes: u64,
    /// Minutes unfed after which an unripe crop wilts.
    pub wilt_after: u64,
    /// Seed lots in the bed's tin.
    pub seeds: usize,
    /// A crop is in the bed.
    #[serde(default)]
    pub sown: bool,
    /// Fed minutes of growth counted up to `since`.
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
}

/// What a bed asks of whoever tends it next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BedAct {
    Sow,
    Feed,
    Harvest,
    Clear,
}

impl Sim {
    /// A bed of salad greens fed on dried kelp, in the keeper's own home:
    /// two seed lots, three bunches a cut with one kept back as seed, five
    /// days of fed growth. The scenario that installs it may set other times.
    pub fn salad_bed(&self, keeper: Id) -> Option<GrowBed> {
        let d = &self.s.data;
        Some(GrowBed {
            name: "hydroponic salad bed".into(),
            room: d.people.get(keeper)?.home,
            keeper,
            nutrient: d.item_id("dried-kelp")?,
            crop: d.item_id("salad-greens")?,
            crop_count: 3,
            seed_back: 1,
            grow_minutes: 5 * 1440,
            dose_minutes: 3 * 1440,
            wilt_after: 2 * 1440,
            seeds: 2,
            sown: false,
            grown: 0,
            since: 0,
            fed_until: 0,
            harvests: 0,
            wilted: 0,
        })
    }

    /// Put a bed on the island. Returns its index in `State::beds`.
    pub fn install_grow_bed(&mut self, bed: GrowBed) -> usize {
        let d = &self.s.data;
        assert!(
            bed.room < d.rooms.len()
                && bed.keeper < d.people.len()
                && d.people[bed.keeper].machine.is_none()
                && d.items[bed.nutrient].category == "grocery"
                && d.items[bed.crop].category == "grocery"
                && bed.crop != bed.nutrient
                && bed.seed_back < bed.crop_count
                && bed.grow_minutes > 0
                && bed.dose_minutes > 0,
            "invalid grow bed {}",
            bed.name
        );
        self.s.beds.push(bed);
        self.s.beds.len() - 1
    }

    /// Hand a resident a chore by key, to take up at their next decision in
    /// place of their own choice. A `bed` chore goes to the bed their
    /// household keeps, any other to their home.
    pub fn assign_chore(&mut self, i: Id, key: &str) -> bool {
        let Some(k) = self.s.data.chores.iter().position(|c| c.key == key) else {
            return false;
        };
        let room = if self.s.data.chores[k].venue == "bed" {
            match (0..self.s.beds.len()).find(|&b| self.bed_tender(i, b)) {
                Some(b) => self.s.beds[b].room,
                None => return false,
            }
        } else {
            self.s.data.people[i].home
        };
        self.s
            .assigned
            .insert(i, assigned_plan(Personal, room, Some(k), None));
        true
    }

    /// Hand a resident a portion from their own larder to eat at home.
    pub fn assign_home_meal(&mut self, i: Id, item: Id) {
        let home = self.s.data.people[i].home;
        self.s
            .assigned
            .insert(i, assigned_plan(Eat, home, None, Some(item)));
    }

    pub(super) fn take_assignment(&mut self, i: Id) -> Option<Plan> {
        if self.s.assigned.is_empty() {
            return None;
        }
        self.s.assigned.remove(&i)
    }

    /// Minutes of fed growth a crop has had by now.
    pub fn bed_grown(&self, b: usize) -> u64 {
        let st = &self.s.beds[b];
        if !st.sown {
            return 0;
        }
        st.grown + self.s.clock.now.min(st.fed_until).saturating_sub(st.since)
    }

    /// Whether a resident belongs to the household that keeps the bed.
    pub(super) fn bed_tender(&self, i: Id, b: usize) -> bool {
        let people = &self.s.data.people;
        let keeper = self.s.beds[b].keeper;
        people[i].machine.is_none() && (i == keeper || people[i].home == people[keeper].home)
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
    pub fn bed_act(&self, b: usize, home: Id) -> Option<BedAct> {
        let st = &self.s.beds[b];
        let now = self.s.clock.now;
        let dosed = self.stores_of(home, st.nutrient) >= 1;
        if !st.sown {
            return (st.seeds > 0 && dosed).then_some(BedAct::Sow);
        }
        let grown = self.bed_grown(b);
        if grown >= st.grow_minutes {
            let kept = st.crop_count - st.seed_back;
            return (self.stores_room(home) >= kept).then_some(BedAct::Harvest);
        }
        if now > st.fed_until + st.wilt_after {
            return Some(BedAct::Clear);
        }
        let paid = grown + st.fed_until.saturating_sub(now);
        (dosed && paid < st.grow_minutes && st.fed_until < now + st.dose_minutes / 2)
            .then_some(BedAct::Feed)
    }

    /// The bed in the resident's room that they could do something at.
    fn bed_here(&self, i: Id) -> Option<(usize, BedAct)> {
        let here = self.get(i).room;
        let home = self.s.data.people[i].home;
        (0..self.s.beds.len())
            .filter(|&b| self.s.beds[b].room == here && self.bed_tender(i, b))
            .find_map(|b| self.bed_act(b, home).map(|a| (b, a)))
    }

    /// Whether a tend chore at this room would find anything to do.
    pub(super) fn tend_possible(&self, i: Id) -> bool {
        self.bed_here(i).is_some()
    }

    /// A finished tend chore: do what the bed wants, move the real goods, log
    /// it. Returns the sentence that follows the resident's name.
    pub(super) fn tend_bed(&mut self, i: Id) -> String {
        let Some((b, act)) = self.bed_here(i) else {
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
                    st.fed_until = now;
                }
                st.grown = grown;
                st.since = now;
                st.fed_until = st.fed_until.max(now) + g.dose_minutes;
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
                st.sown = false;
                st.grown = 0;
                st.seeds += g.seed_back;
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
                let told = format!(
                    "harvested {kept} {crop} from the {} at {at} into the {place}, {} saved as seed",
                    g.name, g.seed_back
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
                st.wilted += 1;
                let told = format!(
                    "pulled a crop that wilted unfed out of the {} at {at}",
                    g.name
                );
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

fn assigned_plan(act: Act, to: Id, chore: Option<Id>, packed: Option<Id>) -> Plan {
    Plan {
        visit: None,
        packed,
        act,
        to,
        peer: None,
        score: 0,
        errand: None,
        chore,
        why: None,
    }
}

#[cfg(test)]
mod tests;
