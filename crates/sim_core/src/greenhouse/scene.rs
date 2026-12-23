use super::*;

/// Seed 42 is the capture preset. The two branches share a grower, room and
/// sowing turn. Only oxygen changes. The demo compresses the growing season.
pub const COMPARE_AFTER_SOWING: Minute = 840;

impl Sim {
    pub fn hydroponic_scene(seed: u64, low_oxygen: bool) -> Option<Self> {
        let mut sim = Self::hydroponic_home(seed)?;
        sim.s.beds[0].grow_minutes = 720;
        sim.s.beds[0].dose_minutes = 2 * 1440;
        // Keep the crop and the cut greens available for the staged chores.
        for chore in &mut sim.s.data.chores {
            if chore.kind == "tend" || chore.key == "toss-a-green-salad" {
                chore.assigned_only = true;
            }
        }
        if low_oxygen {
            sim.s.beds[0].conditions.oxygen = 18;
        }
        if !sim.assign_chore(sim.s.beds[0].keeper, "tend-the-grow-bed") {
            return None;
        }
        sim.advance_grow_demo(|sim| sim.s.beds[0].sown)
            .then_some(sim)
    }

    /// Start with an empty lamp bed and let the household decide when to tend it.
    pub fn hydroponic_home(seed: u64) -> Option<Self> {
        let mut sim = Self::new(seed, VILLAGE);
        sim.s.beds.clear();
        let keeper = sim
            .active_residents()
            .find(|p| {
                let room = &sim.s.data.rooms[p.home];
                let Some(kelp) = sim.s.data.item_id("dried-kelp") else {
                    return false;
                };
                p.machine.is_none()
                    && !room.outdoor
                    && (16..=22).contains(&room.temperature)
                    && sim.larder(p.home).is_some()
                    && sim.stores_of(p.home, kelp) >= 2
                    && sim.stores_room(p.home) >= 2
            })?
            .id;
        let mut bed = sim.salad_bed(keeper)?;
        bed.grow_minutes = 1800;
        bed.dose_minutes = 1440;
        sim.install_grow_bed(bed);
        Some(sim)
    }

    /// Finish real resident chores for the harvest and supper snapshots.
    pub fn hydroponic_demo_harvest(&mut self, cook: bool) -> bool {
        let Some(bed) = self.s.beds.first() else {
            return false;
        };
        let keeper = bed.keeper;
        let harvests = bed.harvests;
        let home = self.s.data.people[keeper].home;
        if self.bed_act(0, home) != Some(BedAct::Harvest)
            || !self.assign_chore(keeper, "tend-the-grow-bed")
            || !self.advance_grow_demo(|sim| sim.s.beds[0].harvests > harvests)
        {
            return false;
        }
        if !cook {
            return true;
        }
        let Some(chore) = self
            .s
            .data
            .chores
            .iter()
            .position(|chore| chore.key == "toss-a-green-salad")
        else {
            return false;
        };
        // Someone can take a portion on the same turn the cook puts it away.
        let last = self.s.stats.events;
        self.assign_chore(keeper, "toss-a-green-salad")
            && self.advance_grow_demo(|sim| {
                sim.s.events.iter().rev().take_while(|e| e.id > last).any(|e| {
                    e.actor == keeper && e.room == home
                        && matches!(e.payload, Payload::Chore { chore: id, stage: ChoreStage::Done, .. } if id == chore)
                })
            })
    }

    /// Stop with the keeper working at the ripe bed, before stock moves.
    pub fn hydroponic_demo_tending(&mut self) -> bool {
        let Some(bed) = self.s.beds.first() else {
            return false;
        };
        let (keeper, room) = (bed.keeper, bed.room);
        self.assign_chore(keeper, "tend-the-grow-bed")
            && self.advance_grow_demo(|sim| {
                let agent = sim.get(keeper);
                agent.room == room
                    && agent.task.as_ref().is_some_and(|task| {
                        sim.s.data.chores[task.chore].key == "tend-the-grow-bed"
                    })
            })
    }

    /// Eat through the same home meal action as the fixture test.
    pub fn hydroponic_demo_dinner(&mut self) -> bool {
        if !self.hydroponic_demo_harvest(true) {
            return false;
        }
        let keeper = self.s.beds[0].keeper;
        let home = self.s.data.people[keeper].home;
        let Some(salad) = self.s.data.item_id("green-salad") else {
            return false;
        };
        let last = self.s.stats.events;
        self.assign_home_meal(keeper, salad);
        self.advance_grow_demo(|sim| {
            sim.s.events.iter().rev().take_while(|e| e.id > last).any(|e| {
                e.actor == keeper && e.room == home && e.system == "items" && e.kind == "use"
                    && matches!(e.payload, Payload::Item { item, used: true, .. } if item == salad)
            })
        })
    }

    fn advance_grow_demo(&mut self, done: impl Fn(&Self) -> bool) -> bool {
        let limit = self.s.clock.now + 30 * 60;
        while self.s.clock.now < limit {
            let next = self.s.clock.queue.first().map_or(limit, |&(t, _)| t);
            self.advance(next.clamp(self.s.clock.now + 1, limit));
            if done(self) {
                return true;
            }
        }
        false
    }
}
