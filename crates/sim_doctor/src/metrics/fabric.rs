//! Social fabric and ecology, once a day. A tie is a directed bond with positive
//! trust between two biological residents. Each day's row carries the tie count, how
//! strong the ties are, how many residents have no tie at all, and the island's
//! wildlife head counts, then names any value that has run away or collapsed.
use super::*;

/// Trust runs -40..=40. A tie is weak up to this, steady up to `STEADY_MAX`, strong beyond.
pub(super) const WEAK_MAX: i32 = 13;
pub(super) const STEADY_MAX: i32 = 26;

/// Pure judgement of one day against the bounds, so the thresholds can be tested
/// without running a world.
pub(super) fn flags(day: &FabricDay, residents: u64, bounds: &FabricBounds) -> Vec<String> {
    let mut out = vec![];
    let pairs = (residents * residents.saturating_sub(1)).max(1);
    let density = day.ties as f64 / pairs as f64;
    let per_resident = day.ties as f64 / residents.max(1) as f64;
    if residents > 0 && per_resident < bounds.min_ties_per_resident {
        out.push(format!(
            "ties collapsed: {per_resident:.2} per resident, under {:.2}",
            bounds.min_ties_per_resident
        ));
    }
    if density > bounds.max_tie_density {
        out.push(format!(
            "ties runaway: {:.1}% of all possible, over {:.1}%",
            density * 100.,
            bounds.max_tie_density * 100.
        ));
    }
    let isolated = day.isolated as f64 / residents.max(1) as f64;
    if isolated > bounds.max_isolated_share {
        out.push(format!(
            "isolation: {} of {residents} residents have no tie, over {:.0}%",
            day.isolated,
            bounds.max_isolated_share * 100.
        ));
    }
    // An all-zero count is the world before its first ecology day, not a collapse.
    if day.wildlife.iter().any(|&n| n > 0) {
        for (k, &n) in day.wildlife.iter().enumerate() {
            let name = sim_core::ecology::SPECIES[k];
            if n < bounds.min_population {
                out.push(format!(
                    "{name} collapsed: {n}, under {}",
                    bounds.min_population
                ));
            } else if n > bounds.max_population {
                out.push(format!(
                    "{name} runaway: {n}, over {}",
                    bounds.max_population
                ));
            }
        }
    }
    out
}

#[derive(Default)]
pub(super) struct FabricWatch {
    machine: Vec<bool>,
    days: Vec<FabricDay>,
}

impl FabricWatch {
    pub(super) fn new(machine: &[bool]) -> Self {
        Self {
            machine: machine.to_vec(),
            days: vec![],
        }
    }

    /// Reads the world at `minute`; asking twice for one minute keeps the first row.
    pub(super) fn record(&mut self, sim: &Sim, minute: u64) {
        if self.days.last().is_some_and(|d| d.minute == minute) {
            return;
        }
        let mut day = FabricDay {
            day: minute.div_ceil(1440).max(1),
            minute,
            wildlife: sim.state().ecology.counts,
            ..Default::default()
        };
        let mut tied = vec![false; self.machine.len()];
        let mut sum = 0i64;
        for (i, _) in self.machine.iter().enumerate().filter(|(_, m)| !**m) {
            for (&j, bond) in sim.get(i).bonds.iter() {
                if bond.trust <= 0 || self.machine.get(j).is_none_or(|m| *m) {
                    continue;
                }
                day.ties += 1;
                sum += bond.trust as i64;
                let band = match bond.trust {
                    t if t <= WEAK_MAX => 0,
                    t if t <= STEADY_MAX => 1,
                    _ => 2,
                };
                day.strength[band] += 1;
                tied[i] = true;
                tied[j] = true;
            }
        }
        day.mean_strength = sum as f64 / day.ties.max(1) as f64;
        day.isolated = self
            .machine
            .iter()
            .zip(&tied)
            .filter(|(machine, tied)| !**machine && !**tied)
            .count() as u64;
        self.days.push(day);
    }

    pub(super) fn finish(mut self, cfg: &Config) -> FabricReport {
        let residents = self.machine.iter().filter(|m| !**m).count() as u64;
        let bounds = cfg.fabric_bounds;
        for day in self.days.iter_mut() {
            day.flags = flags(day, residents, &bounds);
        }
        FabricReport {
            residents,
            flagged_days: self.days.iter().filter(|d| !d.flags.is_empty()).count() as u64,
            pass: self.days.iter().all(|d| d.flags.is_empty()),
            days: self.days,
            bounds,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(ties: u64, isolated: u64, wildlife: [u32; 4]) -> FabricDay {
        FabricDay {
            ties,
            isolated,
            wildlife,
            ..Default::default()
        }
    }

    #[test]
    fn fabric_thresholds_flag_runaway_and_collapsed_values() {
        let bounds = FabricBounds::default();
        let healthy = day(60, 1, [500, 80, 600, 600]);
        assert!(flags(&healthy, 30, &bounds).is_empty());

        let none = flags(&day(0, 30, [500, 80, 600, 600]), 30, &bounds);
        assert!(
            none.iter().any(|f| f.starts_with("ties collapsed")),
            "{none:?}"
        );
        assert!(none.iter().any(|f| f.starts_with("isolation")), "{none:?}");

        let every = flags(&day(30 * 29, 0, [500, 80, 600, 600]), 30, &bounds);
        assert!(
            every.iter().any(|f| f.starts_with("ties runaway")),
            "{every:?}"
        );

        let wild = flags(&day(60, 0, [5, 80, 2000, 600]), 30, &bounds);
        assert!(
            wild.iter().any(|f| f == "seabirds collapsed: 5, under 20"),
            "{wild:?}"
        );
        assert!(
            wild.iter().any(|f| f.starts_with("fish shoals runaway")),
            "{wild:?}"
        );
        assert_eq!(wild.len(), 2, "{wild:?}");

        // The edges are inclusive of the bound: exactly at a limit is fine.
        let edge = [bounds.min_population, bounds.max_population, 100, 100];
        assert!(flags(&day(60, 0, edge), 30, &bounds).is_empty());
        // Before the first ecology day the counts are all zero, which is not a collapse.
        assert!(flags(&day(60, 0, [0; 4]), 30, &bounds).is_empty());
    }

    #[test]
    fn fabric_section_has_one_row_per_day_and_does_not_change_the_world() {
        let cfg = Config::new(42, VILLAGE, 2 * 1440);
        let report = evaluate(&cfg).unwrap();
        let fabric = &report.fabric;
        assert_eq!(fabric.days.len(), 2, "{:?}", fabric.days);
        assert_eq!(fabric.days[0].day, 1);
        assert_eq!(fabric.days[1].minute, 2 * 1440);
        for d in fabric.days.iter() {
            assert_eq!(d.strength.iter().sum::<u64>(), d.ties);
            assert!(d.isolated <= fabric.residents);
            assert_eq!(d.flags, flags(d, fabric.residents, &fabric.bounds));
        }
        assert_eq!(fabric.pass, fabric.flagged_days == 0);
        let text = report.text();
        assert!(text.contains("fabric   per day"), "{text}");
        // Impossible bounds flag every day without moving the simulation.
        let strict = evaluate(&Config {
            fabric_bounds: FabricBounds {
                min_ties_per_resident: f64::MAX,
                ..FabricBounds::default()
            },
            ..cfg
        })
        .unwrap();
        assert!(strict.same_state(&report), "a bound changed the world");
        assert!(!strict.fabric.pass);
        assert_eq!(strict.fabric.flagged_days, 2);
        assert!(strict.text().contains("FAIL"));
    }
}
