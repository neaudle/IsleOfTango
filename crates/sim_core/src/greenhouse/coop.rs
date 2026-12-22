use super::*;

pub const COOP_GREENHOUSE: &str = "reach-greenhouse";
const NUTRIENTS: &str = "reach-greenhouse-nutrients";
pub(crate) const COOP_DISPATCH: &str = "reach-greenhouse-dispatch";

impl GrowBed {
    pub fn power_interrupted(&self, grid: &crate::power::Grid) -> bool {
        // Daylight is the mains bench's fallback when its grow lamp loses power.
        self.conditions.light == BedLight::Daylight
            && grid.room_service(crate::power::WORKSHOP) != crate::power::Service::Normal
    }
}

impl Sim {
    pub(crate) fn open_coop_greenhouse(&mut self) {
        let Some(room) = self
            .s
            .data
            .rooms
            .iter()
            .position(|room| room.key == COOP_GREENHOUSE)
        else {
            return;
        };
        let Some(keeper) = self
            .active_residents()
            .find(|p| p.job == room)
            .map(|p| p.id)
        else {
            return;
        };
        let Some(locker) = self.greenhouse_container(NUTRIENTS) else {
            return;
        };
        let Some(mut bed) = self.crop_bed(keeper, Crop::Basil) else {
            return;
        };
        bed.room = room;
        bed.name = "Backed basil bench".into();
        bed.seeds = 4;
        bed.crop_count = 4;
        bed.conditions.water = 90;
        self.s.container_inventory[locker][bed.nutrient].count =
            self.s.data.containers[locker].capacity;
        self.install_grow_bed(bed.clone());

        bed.name = "Mains basil bench".into();
        bed.conditions.light = BedLight::Daylight;
        self.install_grow_bed(bed);
    }

    fn greenhouse_container(&self, key: &str) -> Option<Id> {
        self.s.data.containers.iter().position(|c| c.key == key)
    }

    pub(crate) fn work_coop_greenhouse(&mut self, i: Id, room: Id) -> bool {
        if self.s.data.rooms[room].key != COOP_GREENHOUSE {
            return false;
        }
        let (Some(locker), Some(dispatch)) = (
            self.greenhouse_container(NUTRIENTS),
            self.greenhouse_container(COOP_DISPATCH),
        ) else {
            return true;
        };
        let now = self.s.clock.now;
        let free = self.s.data.containers[dispatch]
            .capacity
            .saturating_sub(self.container_load(dispatch));
        // A completed shift can service one cohort. Save a ripe cut first,
        // then service existing plants before filling unused growing space.
        let jobs = self.s.beds.iter().enumerate().filter_map(|(b, bed)| {
            if bed.room != room || bed.keeper != i {
                return None;
            }
            let nutrient = self.s.container_inventory[locker][bed.nutrient].count > 0;
            let choice = match bed.stage() {
                CropStage::Harvestable if free >= bed.coop_yield() => (0, BedAct::Harvest),
                CropStage::Senescent => (1, BedAct::Clear),
                CropStage::Empty if bed.seeds > 0 && nutrient => (3, BedAct::Sow),
                CropStage::Harvestable | CropStage::Empty => return None,
                _ if nutrient && bed.fed_until.saturating_sub(now) < 1440 => (2, BedAct::Feed),
                _ => return None,
            };
            Some((choice.0, b, choice.1))
        });
        let Some((_, b, action)) = jobs.min_by_key(|&(priority, b, _)| (priority, b)) else {
            return true;
        };
        let bed = &mut self.s.beds[b];
        let name = bed.name.clone();
        let causes = match action {
            BedAct::Clear => bed.cohort.as_ref(),
            BedAct::Harvest if bed.coop_yield() < bed.crop_count => bed.cohort.as_ref(),
            _ => None,
        }
        .map_or_else(Vec::new, |crop| crop.outage_causes.clone());
        let (kind, detail, payload) = match action {
            BedAct::Sow | BedAct::Feed => {
                self.s.container_inventory[locker][bed.nutrient].count -= 1;
                if action == BedAct::Sow {
                    bed.seeds -= 1;
                    bed.sown = true;
                    bed.cohort = Some(Cohort::sown(self.s.seed, b, now));
                }
                if bed.fed_until <= now {
                    bed.since = now;
                }
                bed.fed_until = bed.fed_until.max(now) + bed.dose_minutes;
                let (kind, detail) = if action == BedAct::Sow {
                    ("sown", format!("sowed the {name} at the propagation bench"))
                } else {
                    ("fed", format!("dosed the {name} at the nutrient station"))
                };
                (
                    kind,
                    detail,
                    Payload::Item {
                        item: bed.nutrient,
                        container: Some(locker),
                        quantity: 1,
                        used: true,
                    },
                )
            }
            BedAct::Harvest => {
                let quantity = bed.coop_yield();
                let grade = if quantity == bed.crop_count {
                    "first grade"
                } else {
                    "second grade"
                };
                let loss = if causes.is_empty() {
                    String::new()
                } else {
                    format!(" ({} fewer after losing power)", bed.crop_count - quantity)
                };
                self.s.container_inventory[dispatch][bed.crop].count += quantity;
                let target = bed.target();
                let cohort = bed.cohort.as_mut().unwrap();
                if let Some(percent) = bed.profile.regrowth(cohort.cuts) {
                    cohort.after_cut(target * percent / 100, now);
                } else {
                    bed.cohort = None;
                    bed.sown = false;
                }
                bed.harvests += 1;
                (
                    "harvested",
                    format!(
                        "packed {quantity} bunches of {grade} basil from the {name} into dispatch crates at the harvest bench{loss}"
                    ),
                    Payload::Item {
                        item: bed.crop,
                        container: Some(dispatch),
                        quantity,
                        used: false,
                    },
                )
            }
            BedAct::Clear => {
                bed.cohort = None;
                bed.sown = false;
                bed.wilted += 1;
                (
                    "wilted",
                    format!("cleared the spent crop from the {name}"),
                    Payload::Failure,
                )
            }
        };
        let who = &self.s.data.people[i].name;
        self.log(
            i,
            "greenhouse",
            kind,
            None,
            format!("{who} {detail}"),
            payload,
            causes,
        );
        true
    }
}
