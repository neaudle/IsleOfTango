//! The fuel works keeps raw material and finished fuel separate. Both
//! stores use the same unit as the generator, a feeder-minute at the engine.
use super::*;

const HOUR: u64 = 60 * CAPACITY;
const VAT: u64 = 48 * HOUR;
const DEPOT: u64 = 30 * HOUR;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Works {
    raw: u64,
    ready: u64,
    delivered: Option<u64>,
    last_kelp: Option<(Id, Minute)>,
    last_scraps: Option<(Id, Minute)>,
}

impl Default for Works {
    fn default() -> Self {
        Self {
            raw: VAT / 2,
            ready: DEPOT / 2,
            delivered: None,
            last_kelp: None,
            last_scraps: None,
        }
    }
}

impl Works {
    // Recover only offcuts. Edible weights are already net of trimming.
    pub(crate) fn trim(&mut self, who: Id, now: Minute, kg: usize) {
        if kg > 0 && self.raw < VAT {
            self.raw = VAT.min(self.raw + kg as u64 * 40 * CAPACITY);
            self.last_kelp = Some((who, now));
        }
    }

    pub(crate) fn scraps(&mut self, who: Option<Id>, now: Minute, portions: usize) -> bool {
        if portions == 0 || self.raw == VAT {
            return false;
        }
        self.raw = VAT.min(self.raw + portions as u64 * 3 * CAPACITY);
        if let Some(id) = who {
            self.last_scraps = Some((id, now));
        }
        true
    }

    pub(super) fn process(&mut self, sunlight: u64) {
        // The works has its own array with the same exposure as the roofs.
        let batch = sunlight.min(self.raw).min(DEPOT - self.ready);
        self.raw -= batch;
        self.ready += batch;
    }

    pub(super) fn deliver(&mut self, tank: &mut u64) {
        let sent = self.ready.min(TANK - *tank);
        self.ready -= sent;
        *tank += sent;
        self.delivered = Some(sent);
    }
}

impl Grid {
    pub fn reserve_minutes(&self) -> u64 {
        self.stored() / CAPACITY
    }

    pub fn vat_percent(&self) -> u64 {
        self.works.raw * 100 / VAT
    }

    pub fn works_status(&self) -> &'static str {
        match &self.works {
            w if w.ready == DEPOT => "Biodiesel store full",
            w if w.raw == 0 => "Waiting for kelp trimmings or kitchen scraps",
            _ if self.solar == 0 => "Fuel works waiting for sunlight",
            _ => "Making biodiesel on solar power",
        }
    }

    /// Full-load minutes awaiting transport and sent on the last run.
    pub fn fuel_runs(&self) -> (u64, Option<u64>) {
        (self.works.ready / CAPACITY, self.works.delivered.map(|n| n / CAPACITY))
    }

    pub fn fuel_sources(&self) -> [(&'static str, Option<(Id, Minute)>); 2] {
        [
            ("Kelp trimmings", self.works.last_kelp),
            ("Kitchen scraps", self.works.last_scraps),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_morning_run_can_only_move_fuel_already_made() {
        let mut works = Works {
            raw: 0,
            ready: 0,
            ..Works::default()
        };
        let mut tank = 0;
        works.process(HOUR);
        works.trim(3, 120, 2);
        works.process(0);
        works.deliver(&mut tank);
        assert_eq!(tank, 0);

        let potential = works.raw;
        works.process(HOUR);
        assert_eq!(works.ready, HOUR);
        tank = TANK - 5;
        works.deliver(&mut tank);
        assert_eq!((tank, works.ready), (TANK, HOUR - 5));
        works.process(VAT);
        assert_eq!((works.raw, works.ready), (0, potential - 5));
        works.scraps(Some(7), 810, 1);
        works.process(VAT);
        assert!(works.ready > potential - 5);
    }
}
