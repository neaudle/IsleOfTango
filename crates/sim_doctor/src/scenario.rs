//! Reproducible scenario packs.
//!
//! A pack prepares a fresh simulation before its first advance, so a run stays
//! reproducible from its seed. Packs only use the public kernel API: they build the
//! fixture through `Sim::new` and then adjust content, or relocate a resident and let
//! `Sim::restore` rebuild and validate every derived lookup.

use crate::Error;
use sim_core::{Agent, Sim, State};
use std::fmt::{self, Display, Formatter};

/// A named starting condition that stresses a different part of the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Scenario {
    /// The authored fixture as shipped.
    #[default]
    Baseline,
    /// One resident is moved to a settlement it has never lived in and where it has
    /// no service beliefs. Exercises navigation and rumour acquisition.
    Newcomer,
    /// Wind is always above the ferry departure limit, so cross-settlement plans keep
    /// failing. Exercises travel denial and the need pressure behind it.
    Storm,
    /// Every meal service starts each day empty. Exercises supply failure and the
    /// meal fallback.
    Outage,
    /// One resident starts without social bonds at all. Exercises the isolation detector.
    Isolation,
}

impl Scenario {
    pub fn name(self) -> &'static str {
        match self {
            Scenario::Baseline => "baseline",
            Scenario::Newcomer => "newcomer",
            Scenario::Storm => "storm",
            Scenario::Outage => "outage",
            Scenario::Isolation => "isolation",
        }
    }
    pub fn summary(self) -> &'static str {
        match self {
            Scenario::Baseline => "authored fixture, unchanged",
            Scenario::Newcomer => "one resident arrives in an unfamiliar settlement",
            Scenario::Storm => "wind suspends every ferry departure",
            Scenario::Outage => "every meal service starts each day empty",
            Scenario::Isolation => "one resident starts without social bonds",
        }
    }
    pub fn all() -> [Scenario; 5] {
        [
            Scenario::Baseline,
            Scenario::Newcomer,
            Scenario::Storm,
            Scenario::Outage,
            Scenario::Isolation,
        ]
    }
    pub fn parse(text: &str) -> Result<Self, Error> {
        Scenario::all()
            .into_iter()
            .find(|pack| pack.name() == text)
            .ok_or(Error(format!(
                "unknown scenario {text:?}: expected baseline, newcomer, storm, outage or isolation"
            )))
    }
    /// Builds the scenario ready for its first `advance`.
    pub fn build(self, seed: u64, people: usize) -> Result<Sim, Error> {
        let mut sim = Sim::new(seed, people);
        match self {
            Scenario::Baseline => {}
            Scenario::Storm => {
                sim.s.data.climate.wind_min = 90;
                sim.s.data.climate.wind_max = 99;
            }
            Scenario::Outage => {
                for service in &mut sim.s.data.objects {
                    service.supply = 0
                }
                sim.s.stock.fill(0);
            }
            Scenario::Isolation => {
                let (mut state, mut agents) = sim.snapshot();
                let outsider = biological(&state, &agents).last().copied().ok_or(Error(
                    "the isolation scenario needs a biological resident".into(),
                ))?;
                state.data.people[outsider].social = -40;
                state.data.people[outsider].community = -40;
                agents[outsider].bonds.clear();
                for agent in agents.iter_mut() {
                    agent.bonds.remove(&outsider);
                }
                return Ok(Sim::restore(state, agents)?);
            }
            Scenario::Newcomer => {
                let (mut state, mut agents) = sim.snapshot();
                let arrival = biological(&state, &agents).last().copied().ok_or(Error(
                    "the newcomer scenario needs a biological resident".into(),
                ))?;
                let from = state.data.district(state.data.people[arrival].home);
                let to = (from + 1) % state.data.settlements.len();
                let gather = state.data.settlements[to].gather.clone();
                let room = state
                    .data
                    .rooms
                    .iter()
                    .position(|r| r.key == gather)
                    .ok_or(Error(format!("unknown gathering room {gather:?}")))?;
                state.data.people[arrival].home = room;
                state.data.people[arrival].job = room;
                agents[arrival].room = room;
                agents[arrival].target = room;
                return Ok(Sim::restore(state, agents)?);
            }
        }
        Ok(sim)
    }
}

impl Display for Scenario {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Biological residents in content order. Residents keep their content ordinal, so a
/// pack that names one stays stable across runs and worker counts.
pub fn biological(state: &State, agents: &[Agent]) -> Vec<usize> {
    (0..agents.len())
        .filter(|&i| {
            state
                .data
                .people
                .get(i)
                .is_some_and(|p| p.machine.is_none())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{Sim, VILLAGE};

    #[test]
    fn every_pack_runs_and_names_itself() {
        for pack in Scenario::all() {
            let mut sim = pack.build(7, VILLAGE).unwrap();
            sim.advance(180);
            sim.check();
            assert_eq!(Scenario::parse(pack.name()).unwrap(), pack);
            assert!(!pack.summary().is_empty());
        }
        assert!(Scenario::parse("nope").is_err());
    }

    #[test]
    fn a_storm_suspends_every_ferry_departure() {
        let mut storm = Scenario::Storm.build(7, VILLAGE).unwrap();
        let limit = storm
            .s
            .data
            .rooms
            .iter()
            .filter_map(|r| r.ferry.as_ref())
            .next();
        assert!(limit.is_some());
        for minute in (0..720).step_by(180) {
            storm.advance(minute + 180);
            assert!(storm.weather().wind_kmh > 48, "wind below the ferry limit");
        }
    }

    #[test]
    fn an_outage_empties_every_service() {
        let mut sim = Scenario::Outage.build(7, VILLAGE).unwrap();
        assert!(sim.s.stock.iter().all(|&meals| meals == 0));
        for minute in (0..1800).step_by(60) {
            sim.advance(minute + 60);
        }
        assert!(
            sim.s
                .events
                .iter()
                .any(|e| e.kind == "failed" && e.detail == "no seat or meal")
        );
    }

    #[test]
    fn an_isolated_resident_starts_without_bonds() {
        let sim = Scenario::Isolation.build(7, VILLAGE).unwrap();
        let outsider = sim
            .s
            .data
            .people
            .iter()
            .rposition(|p| p.machine.is_none())
            .unwrap();
        assert!(sim.get(outsider).bonds.is_empty());
        assert!(
            (0..sim.s.data.people.len())
                .filter(|&j| j != outsider)
                .all(|j| !sim.get(j).bonds.contains_key(&outsider))
        );
    }

    #[test]
    fn a_newcomer_starts_in_an_unfamiliar_settlement() {
        let before = Sim::new(7, VILLAGE).s;
        let arrival = before
            .data
            .people
            .iter()
            .rposition(|p| p.machine.is_none())
            .unwrap();
        let from = before.data.district(before.data.people[arrival].home);
        let sim = Scenario::Newcomer.build(7, VILLAGE).unwrap();
        let home = sim.s.data.people[arrival].home;
        assert_eq!(sim.s.data.district(home), (from + 1) % 2);
        assert_eq!(sim.get(arrival).room, home);
        assert_eq!(sim.get(arrival).target, home);
    }

    #[test]
    fn packs_are_reproducible_from_their_seed() {
        for pack in Scenario::all() {
            let left = pack.build(11, VILLAGE).unwrap().snapshot().0;
            let right = pack.build(11, VILLAGE).unwrap().snapshot().0;
            assert_eq!(
                serde_json::to_string(&left).unwrap(),
                serde_json::to_string(&right).unwrap()
            );
        }
    }
}
