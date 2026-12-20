//! The island's living things: seabirds, seals, fish shoals and shellfish.
//!
//! Numbers move once a day, deterministically, with the time of year, hard
//! weather and how much the residents took. A notable day (a big arrival, a
//! thin shore) is logged as the island's own news, harvests read the
//! abundance, and the `Wildwatch` provider sends people out to look.

use super::*;

pub const SPECIES: [&str; 4] = ["seabirds", "seals", "fish shoals", "shellfish"];

/// The sea and shore harvests that live on a wild stock, by resource key and
/// the `SPECIES` index they draw on. Everything else (gardens, berries, grain,
/// the bakery) grows or is made regardless of how the shoals are doing.
pub const SEAFOOD: [(&str, usize); 2] = [("groundfish", 2), ("shellfish", 3)];

/// Which of `SPECIES` a resource is harvested from, if it is sea or shore food.
pub fn stock_of(key: &str) -> Option<usize> {
    SEAFOOD.iter().find(|(k, _)| *k == key).map(|&(_, s)| s)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ecology {
    /// Head counts by `SPECIES`; all zero until the first day settles them.
    #[serde(default)]
    pub counts: [u32; 4],
    /// Kilograms residents harvested from the sea and shore since the last day.
    #[serde(default)]
    pub taken: u32,
    /// The species worth going out to see, and the day it was noted.
    #[serde(default)]
    pub notable: Option<(u8, u64)>,
}

/// What the island can carry of each species on a day of the year.
fn capacity(k: usize, doy: u64) -> u32 {
    let (low, high, peak): (u32, u32, u64) = match k {
        0 => (120, 900, 150), // seabirds nest in early summer
        1 => (30, 140, 300),  // seals haul out to pup in autumn
        2 => (300, 1000, 210),
        _ => (400, 800, 120),
    };
    let off = (doy + 365 - peak) % 365;
    let dist = off.min(365 - off) as u32; // 0 at the peak, 182 opposite
    high - (high - low) * dist.min(120) / 120
}

impl Ecology {
    /// Sea and shore abundance in percent of what the season carries on `doy`
    /// (day of the year, `day % 365`), clamped to 40..=120.
    pub fn abundance(&self, doy: u64) -> u32 {
        if self.counts == [0; 4] {
            return 100;
        }
        let cap = (capacity(2, doy) + capacity(3, doy)).max(1);
        ((self.counts[2] + self.counts[3]) * 100 / cap).clamp(40, 120)
    }
    /// A harvest of `kg` as the living stock allows it.
    pub fn yield_of(&self, kg: usize, doy: u64) -> usize {
        if kg == 0 {
            return 0;
        }
        (kg * self.abundance(doy) as usize / 100).max(1)
    }
    /// One stock's abundance in percent of what the season carries on `doy`
    /// (day of the year, `day % 365`), clamped to 40..=120.
    pub fn stock_abundance(&self, species: usize, doy: u64) -> u32 {
        if self.counts == [0; 4] {
            return 100;
        }
        (self.counts[species] * 100 / capacity(species, doy % 365).max(1)).clamp(40, 120)
    }
    /// A harvest of `kg` of the resource `key`: sea and shore food follows its
    /// own stock and counts toward what the residents took; any other harvest
    /// is returned untouched.
    pub fn harvest(&mut self, key: &str, kg: usize, doy: u64) -> usize {
        let Some(species) = stock_of(key) else {
            return kg;
        };
        if kg == 0 {
            return 0;
        }
        let kg = (kg * self.stock_abundance(species, doy) as usize / 100).max(1);
        self.taken += kg as u32;
        kg
    }
}

impl Sim {
    /// The day of the year (`day % 365`) on the simulation clock, as `ecology_day` reckons it.
    pub(crate) fn ecology_doy(&self) -> u64 {
        self.s.clock.now / 1440 % 365
    }

    /// One day of the island's wildlife.
    pub(crate) fn ecology_day(&mut self, day: u64) {
        let seed = self.s.seed;
        let doy = day % 365;
        let noon = day * 1440 + 720;
        let gale = storms::spell_at(seed, noon).filter(|s| s.kind == storms::SpellKind::Gale);
        let cold = storms::spell_at(seed, noon).filter(|s| s.kind == storms::SpellKind::ColdSnap);
        let taken = std::mem::take(&mut self.s.ecology.taken);
        let fresh = self.s.ecology.counts == [0; 4];
        let mut news: Option<(u8, &'static str, String)> = None;
        for k in 0..4 {
            let cap = capacity(k, doy);
            let was = if fresh {
                cap * 3 / 4
            } else {
                self.s.ecology.counts[k]
            };
            // Drift a tenth of the way to what the season carries, with a little chance.
            let jitter = (draw(seed, 9300 + k, day) % 7) as i64 - 3;
            let mut n = was as i64 + (cap as i64 - was as i64) / 10 + jitter * (cap as i64) / 200;
            if let Some(g) = gale {
                // A gale scatters birds and shoals; seals ride it out ashore.
                let pct = match k {
                    0 => 6,
                    2 => 5,
                    3 => 2,
                    _ => 1,
                } * g.severity as i64;
                n -= n * pct / 100;
            }
            if let Some(c) = cold {
                if k == 0 || k == 3 {
                    n -= n * 3 * c.severity as i64 / 100;
                }
            }
            if k >= 2 {
                n -= taken as i64 / 2;
            }
            let n = n.clamp(10, cap as i64 * 5 / 4) as u32;
            self.s.ecology.counts[k] = n;
            if fresh || news.is_some() {
                continue;
            }
            let name = SPECIES[k];
            if n * 100 >= cap * 95 && was * 100 < cap * 95 && cap >= capacity(k, (doy + 364) % 365)
            {
                news = Some((
                    k as u8,
                    "sighting",
                    match k {
                        0 => format!("The cliffs are loud with seabirds: about {n} on the ledges"),
                        1 => format!("Seals are hauled out on the skerries: about {n} counted"),
                        2 => "The water is dark with fish shoals close inshore".to_string(),
                        _ => "The low-tide rocks are thick with shellfish".to_string(),
                    },
                ));
            } else if n * 100 < was * 88 {
                news = Some((
                    k as u8,
                    "scarce",
                    format!(
                        "The {name} have thinned: {n} where there were {was}{}",
                        if gale.is_some() {
                            " before the storm"
                        } else if k >= 2 && taken > 0 {
                            " before the hauls"
                        } else {
                            ""
                        }
                    ),
                ));
            }
        }
        let Some((k, kind, what)) = news else { return };
        let Some(keeper) = self
            .active_residents()
            .find(|p| p.machine.is_none())
            .map(|p| p.id)
        else {
            return;
        };
        if kind == "sighting" {
            self.s.ecology.notable = Some((k, day));
        }
        let count = self.s.ecology.counts[k as usize];
        self.log(
            keeper,
            "nature",
            kind,
            None,
            what,
            Payload::Wildlife { species: k, count },
            vec![],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edible(sim: &Sim, key: &str) -> bool {
        sim.s
            .data
            .resources
            .iter()
            .any(|r| r.key == key && r.edible)
    }

    #[test]
    fn land_crop_ignores_collapsed_shellfish() {
        let sim = Sim::new(42, VILLAGE);
        let mut eco = sim.s.ecology.clone();
        eco.counts = [400, 80, 700, 10]; // shellfish all but gone
        for crop in ["wild-berries", "sea-beet"] {
            assert!(
                edible(&sim, crop),
                "{crop} should be an edible land harvest"
            );
            assert_eq!(stock_of(crop), None);
            assert_eq!(
                eco.harvest(crop, 4, 0),
                4,
                "{crop} must not follow the shellfish"
            );
        }
        assert_eq!(eco.taken, 0, "land harvests do not thin the sea stocks");
        // The shellfish themselves do feel it.
        assert!(eco.harvest("shellfish", 10, 0) < 10);
    }

    #[test]
    fn seasonal_abundance_reads_seeded_winter_stocks_as_healthy() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.ecology_day(0);
        for k in [2, 3] {
            let pct = sim.s.ecology.stock_abundance(k, 0);
            assert!(
                pct >= 70,
                "{} read {pct}% on a seeded winter day",
                SPECIES[k]
            );
        }
        assert!(sim.s.ecology.abundance(0) >= 70);
    }

    #[test]
    fn seasonal_abundance_is_100_at_capacity_and_about_half_at_half() {
        let mut eco = Ecology::default();
        // Winter (doy 0) and each species' peak day.
        for (k, doy) in [(2, 0), (3, 0), (2, 210), (3, 120)] {
            eco.counts = [1; 4];
            eco.counts[k] = capacity(k, doy);
            assert_eq!(eco.stock_abundance(k, doy), 100, "species {k} on day {doy}");
        }
        // Half of a peak-day capacity is 50, above the 40 clamp.
        eco.counts[2] = capacity(2, 210) / 2;
        assert_eq!(eco.stock_abundance(2, 210), 50);
        // Fish and shellfish both at capacity read 100 together.
        eco.counts = [1, 1, capacity(2, 0), capacity(3, 0)];
        assert_eq!(eco.abundance(0), 100);
        assert_eq!(eco.yield_of(10, 0), 10);
    }

    #[test]
    fn fish_harvest_drops_when_shoals_are_scarce() {
        let sim = Sim::new(42, VILLAGE);
        assert!(edible(&sim, "groundfish"));
        let mut good = sim.s.ecology.clone();
        good.counts = [400, 80, capacity(2, 0), 400]; // shoals at winter capacity
        let mut thin = good.clone();
        thin.counts[2] = 50;
        let full = good.harvest("groundfish", 10, 0);
        let scarce = thin.harvest("groundfish", 10, 0);
        assert_eq!(full, 10);
        assert!(
            scarce < full,
            "scarce shoals give {scarce} kg, good shoals {full} kg"
        );
        assert_eq!(
            thin.taken, scarce as u32,
            "the catch feeds back into the stocks"
        );
        // Deterministic: the same stock gives the same catch.
        let mut again = sim.s.ecology.clone();
        again.counts = thin.counts;
        assert_eq!(again.harvest("groundfish", 10, 0), scarce);
    }
}
