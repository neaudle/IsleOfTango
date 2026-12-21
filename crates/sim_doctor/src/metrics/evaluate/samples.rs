//! Interval observations. Event counts such as completed travel are tracked separately.
use super::*;

#[derive(Clone, Default)]
pub(super) struct ResidentSamples {
    pub(super) minutes: BTreeMap<Act, u64>,
    pub(super) hours: [[u32; 24]; ACTS.len()],
    last: Option<BehaviourSample>,
    streak: u64,
    walking: Option<u64>,
}

impl ResidentSamples {
    pub(super) fn observe(
        &mut self,
        i: usize,
        sim: &Sim,
        at: u64,
        dt: u64,
        stall_minutes: u64,
        folder: &mut Folder,
    ) {
        let a = sim.get(i);
        let now = BehaviourSample {
            act: a.act,
            room: a.room,
            target: a.target,
        };
        *self.minutes.entry(now.act).or_default() += dt;
        if self.last == Some(now) {
            self.streak += dt
        } else {
            self.streak = 0
        }
        self.last = Some(now);
        // A shuttle traveler on the mainland is held as a chain of Waits at
        // Old Airstrip until the flight home lands. They are off the island,
        // not stuck on it, so a day away must not read as four stalls.
        if sim
            .air_trip(i)
            .is_some_and(|trip| trip.stage == sim_core::TripStage::Away)
        {
            self.streak = 0;
            return;
        }
        if anomaly::stalled(now, self.streak, stall_minutes) {
            let held = self.streak;
            self.streak = 0;
            folder.anomalies.stall_episodes += 1;
            folder.note(
                "stalled",
                i,
                at,
                format!("{:?} in room {} for {} minutes", now.act, now.room, held),
            );
        }
    }

    pub(super) fn record_hour(
        &mut self,
        a: &sim_core::Agent,
        person: &sim_core::Person,
        at: u64,
        dt: u64,
        routine: &mut [RoutineHour],
    ) {
        let hour = (at / 60 % 24) as usize;
        self.hours[slot(a.act)][hour] += dt.min(u32::MAX as u64) as u32;
        let slot = &mut routine[hour];
        slot.samples += dt;
        match a.act {
            Act::Sleep => slot.asleep += dt,
            Act::Work | Act::MendBoat => slot.working += dt,
            Act::Travel => slot.travelling += dt,
            _ => {}
        }
        if a.room == person.home {
            slot.at_home += dt
        }
        if a.room == person.job {
            slot.at_work += dt
        }
    }

    pub(super) fn travel(&mut self, act: Act, at: u64) -> Option<u64> {
        if act == Act::Travel {
            self.walking.get_or_insert(at);
            None
        } else {
            self.walking.take().map(|start| at - start)
        }
    }
}

#[derive(Default)]
pub(super) struct Legs {
    count: u64,
    total: u64,
    shortest: u64,
    longest: u64,
    longest_by: usize,
}

impl Legs {
    pub(super) fn record(&mut self, resident: usize, duration: u64) {
        if self.count == 0 || duration < self.shortest {
            self.shortest = duration;
        }
        if duration > self.longest {
            self.longest = duration;
            self.longest_by = resident;
        }
        self.total += duration;
        self.count += 1;
    }

    pub(super) fn summarize(self, chunk: u64, travel: &mut TravelStats) {
        travel.granularity_minutes = chunk;
        travel.minutes_min = self.shortest;
        travel.minutes_max = self.longest;
        travel.minutes_mean = self.total as f64 / self.count.max(1) as f64;
        if self.longest > 0 {
            travel.longest_leg = Some(format!(
                "resident {} travelled {} minutes",
                self.longest_by, self.longest
            ));
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Needs {
    pub(super) residents: usize,
    pub(super) unmet_meals: u64,
    pub(super) peak_hunger: i32,
    pub(super) peak_fatigue: i32,
    pub(super) peak_strain: i32,
    pub(super) peak_cold: i32,
    pub(super) hunger_minutes: u64,
    hunger_total: u64,
    samples: u64,
}

impl Needs {
    pub(super) fn record(&mut self, a: &sim_core::Agent, dt: u64) {
        self.peak_hunger = self.peak_hunger.max(a.hunger);
        self.peak_fatigue = self.peak_fatigue.max(a.fatigue);
        self.peak_strain = self.peak_strain.max(a.strain);
        self.peak_cold = self.peak_cold.max(a.cold);
        if a.hunger > crate::metrics::hunger::HUNGRY_ABOVE {
            self.hunger_minutes += dt;
        }
        self.hunger_total += a.hunger as u64;
        self.samples += 1;
    }
    pub(super) fn mean_hunger(&self) -> f64 {
        self.hunger_total as f64 / self.samples.max(1) as f64
    }
    pub(super) fn summary(self, settlement: String) -> SettlementNeeds {
        SettlementNeeds {
            settlement,
            residents: self.residents,
            unmet_meals: self.unmet_meals,
            peak_hunger: self.peak_hunger,
            mean_hunger: self.mean_hunger(),
            peak_fatigue: self.peak_fatigue,
            peak_strain: self.peak_strain,
            peak_cold: self.peak_cold,
            hunger_minutes: self.hunger_minutes,
        }
    }
}
