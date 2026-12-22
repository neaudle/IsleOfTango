//! Saved lots advance on a fixed simulation clock, independent of resident
//! turns and of how callers split up Sim::advance.

use super::*;

const STEP: Minute = 30;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Crop {
    #[default]
    Lettuce,
    Basil,
    Tomato,
}

impl Crop {
    pub(super) fn maturity(self) -> Minute {
        match self {
            Self::Lettuce => 5 * 1440,
            Self::Basil => 7 * 1440,
            Self::Tomato => 15 * 1440,
        }
    }

    fn optimum(self) -> i32 {
        match self {
            Self::Lettuce => 19,
            Self::Basil => 23,
            Self::Tomato => 25,
        }
    }

    fn harvest_window(self, grow_minutes: Minute) -> Minute {
        let divisor = match self {
            Self::Lettuce => 4,
            Self::Basil => 3,
            Self::Tomato => 2,
        };
        (grow_minutes / divisor).max(24 * 60)
    }

    pub(super) fn regrowth(self, cuts: u8) -> Option<u64> {
        match self {
            Self::Basil if cuts == 0 => Some(55),
            Self::Tomato if cuts < 2 => Some(80),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Lettuce => "Lettuce",
            Self::Basil => "Basil",
            Self::Tomato => "Tomato",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BedLight {
    #[default]
    Lamp,
    Daylight,
    Shade,
}

/// Water and oxygen are separate, abstract availability scores (0–100).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BedConditions {
    pub light: BedLight,
    pub water: u8,
    pub oxygen: u8,
}

impl Default for BedConditions {
    fn default() -> Self {
        Self {
            light: BedLight::Lamp,
            water: 100,
            oxygen: 100,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CropStage {
    Empty,
    Germinating,
    Seedling,
    Leafing,
    Mature,
    Harvestable,
    Regrowing,
    Senescent,
}

impl CropStage {
    pub fn label(self, crop: Crop) -> &'static str {
        match self {
            Self::Empty => "Empty bed",
            Self::Germinating => "Germinating",
            Self::Seedling => "Seedlings",
            Self::Leafing => "Putting on leaves",
            Self::Mature if crop == Crop::Tomato => "Flowering and setting fruit",
            Self::Mature => "Filling out",
            Self::Harvestable => "Ready to harvest",
            Self::Regrowing => "Regrowing after a cut",
            Self::Senescent => "Past harvest",
        }
    }
}

/// One lot shares growth and stress. Growth is measured in hundredths of a
/// favorable minute. The saved deadline prevents replaying a step on resume.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cohort {
    next: Minute,
    pub(super) growth: u64,
    stress: Minute,
    vigor: u64,
    #[serde(default)]
    root_deficit: u64,
    #[serde(default)]
    pub(super) outage_causes: Vec<u64>,
    ready_since: Option<Minute>,
    dead: bool,
    pub(super) cuts: u8,
}

impl Cohort {
    pub(super) fn sown(seed: u64, bed: usize, now: Minute) -> Self {
        Self {
            next: now.saturating_add(STEP),
            growth: 0,
            stress: 0,
            root_deficit: 0,
            vigor: 92 + draw(seed, bed, now) % 9,
            outage_causes: Vec::new(),
            ready_since: None,
            dead: false,
            cuts: 0,
        }
    }

    pub(super) fn after_cut(&mut self, growth: u64, now: Minute) {
        self.cuts += 1;
        self.root_deficit = 0;
        self.outage_causes.clear();
        self.growth = growth;
        self.ready_since = None;
        self.next = now.saturating_add(STEP);
    }

    fn stage(&self, target: u64) -> CropStage {
        if self.dead {
            CropStage::Senescent
        } else if self.ready_since.is_some() {
            CropStage::Harvestable
        } else if self.cuts > 0 {
            CropStage::Regrowing
        } else if self.growth < target * 15 / 100 {
            CropStage::Germinating
        } else if self.growth < target * 45 / 100 {
            CropStage::Seedling
        } else if self.growth < target * 80 / 100 {
            CropStage::Leafing
        } else {
            CropStage::Mature
        }
    }

    fn step(&mut self, now: Minute, target: u64, sample: Sample) {
        self.next = now.saturating_add(STEP);
        let root = sample.water.min(sample.oxygen).min(sample.thermal);
        let resources = if self.growth < target * 15 / 100 && self.cuts == 0 {
            // The seed supplies its own reserves until emergence.
            root
        } else {
            root.min(sample.light).min(sample.nutrient)
        };
        let stress_rate = root.min(sample.nutrient);
        if stress_rate < 25 {
            self.stress = self.stress.saturating_add(STEP).min(sample.wilt_after);
        } else if stress_rate >= 60 {
            self.stress = self.stress.saturating_sub(STEP);
        }
        self.dead = self.stress >= sample.wilt_after
            || self
                .ready_since
                .is_some_and(|at| now - at >= sample.harvest_window);
        if self.dead || self.ready_since.is_some() {
            return;
        }
        self.root_deficit = self
            .root_deficit
            .saturating_add(STEP * 85_u64.saturating_sub(root));
        self.growth = (self.growth + STEP * resources * self.vigor / 100).min(target);
        if self.growth == target {
            self.ready_since = Some(now);
        }
    }
}

struct Sample {
    light: u64,
    thermal: u64,
    water: u64,
    oxygen: u64,
    nutrient: u64,
    wilt_after: Minute,
    harvest_window: Minute,
}

impl GrowBed {
    pub(super) fn target(&self) -> u64 {
        self.grow_minutes * 100
    }

    pub(super) fn coop_yield(&self) -> usize {
        if self
            .cohort
            .as_ref()
            .is_some_and(|crop| crop.root_deficit > self.grow_minutes * 5)
        {
            self.crop_count.div_ceil(2)
        } else {
            self.crop_count
        }
    }

    pub fn stage(&self) -> CropStage {
        match &self.cohort {
            Some(crop) => crop.stage(self.target()),
            None if self.sown => CropStage::Leafing,
            None => CropStage::Empty,
        }
    }

    pub(crate) fn valid(&self, data: &Content, now: Minute) -> bool {
        self.room < data.rooms.len()
            && data
                .people
                .get(self.keeper)
                .is_some_and(|p| p.machine.is_none())
            && [self.nutrient, self.crop].iter().all(|&i| {
                data.items
                    .get(i)
                    .is_some_and(|item| item.category == "grocery")
            })
            && self.crop != self.nutrient
            && self.seed_back < self.crop_count
            && (1..=u64::MAX / 10_000).contains(&self.grow_minutes)
            && self.dose_minutes > 0
            && self.wilt_after > 0
            && self.conditions.water <= 100
            && self.conditions.oxygen <= 100
            && self.cohort.as_ref().is_none_or(|crop| {
                self.sown
                    && (92..=100).contains(&crop.vigor)
                    && crop.growth <= self.target()
                    && (crop.dead || crop.next > now)
                    && crop
                        .ready_since
                        .is_none_or(|at| at <= now && crop.growth == self.target())
            })
    }
}

impl Sim {
    /// Reuse the authored bed and stores for herbs and later-season fruit.
    pub fn crop_bed(&self, keeper: Id, crop: Crop) -> Option<GrowBed> {
        let mut bed = self.salad_bed(keeper)?;
        bed.profile = crop;
        bed.grow_minutes = crop.maturity();
        match crop {
            Crop::Lettuce => {}
            Crop::Basil => {
                bed.name = "hydroponic basil bed".into();
                bed.crop = self.s.data.item_id("fresh-basil")?;
            }
            Crop::Tomato => {
                bed.name = "hydroponic tomato bed".into();
                bed.crop = self.s.data.item_id("ripe-tomatoes")?;
            }
        }
        Some(bed)
    }

    pub(crate) fn crop_deadline(&self) -> Minute {
        self.s
            .beds
            .iter()
            .filter_map(|bed| {
                bed.cohort
                    .as_ref()
                    .filter(|crop| !crop.dead)
                    .map(|crop| crop.next)
            })
            .min()
            .unwrap_or(Minute::MAX)
    }

    pub(crate) fn update_crops(&mut self) {
        let now = self.s.clock.now;
        for b in 0..self.s.beds.len() {
            let bed = &self.s.beds[b];
            if !bed
                .cohort
                .as_ref()
                .is_some_and(|crop| !crop.dead && crop.next == now)
            {
                continue;
            }
            let room = &self.s.data.rooms[bed.room];
            let sample_at = now - STEP / 2;
            let weather = self.weather_at(sample_at);
            let mains_out = room.key == COOP_GREENHOUSE && bed.power_interrupted(&self.s.power);
            let temp = if mains_out {
                (room.temperature + weather.celsius) / 2
            } else if room.outdoor {
                weather.celsius
            } else {
                room.temperature
            };
            let daylit = (360..1080).contains(&(sample_at % 1440));
            let light = match bed.conditions.light {
                _ if room.key == COOP_GREENHOUSE && !mains_out => 100,
                BedLight::Lamp => 100,
                BedLight::Daylight if daylit && !weather.fog => 100,
                BedLight::Daylight if daylit => 55,
                BedLight::Shade if daylit => 25,
                _ => 0,
            };
            let target = bed.target();
            let temperature_gap = (i64::from(temp) - i64::from(bed.profile.optimum())).abs();
            let fed_minutes = bed
                .fed_until
                .min(now)
                .saturating_sub(bed.since.max(now - STEP));
            let sample = Sample {
                light,
                thermal: (100 - (temperature_gap - 3).max(0) * 8).clamp(0, 100) as u64,
                water: bed.conditions.water.into(),
                oxygen: if mains_out {
                    18
                } else {
                    bed.conditions.oxygen.into()
                },
                nutrient: fed_minutes * 100 / STEP,
                wilt_after: bed.wilt_after,
                harvest_window: bed.profile.harvest_window(bed.grow_minutes),
            };
            let cause = mains_out
                .then(|| {
                    self.s
                        .events
                        .iter()
                        .rev()
                        .find(|event| {
                            event.system == "power"
                                && (event.kind == "outage" || event.kind == "brownout")
                                && matches!(
                                    event.payload,
                                    Payload::GridPower { .. } | Payload::FeederRepair { .. }
                                )
                        })
                        .map(|event| event.id)
                })
                .flatten();
            let crop = self.s.beds[b].cohort.as_mut().unwrap();
            if let Some(cause) = cause.filter(|cause| !crop.outage_causes.contains(cause)) {
                crop.outage_causes.push(cause);
            }
            crop.step(now, target, sample);
        }
    }
}
