//! Reproducible scenario packs.
//!
//! A pack prepares a fresh simulation before its first advance, so a run stays
//! reproducible from its seed. Packs only use the public kernel API: they build the
//! fixture through `Sim::new` and then adjust content, or relocate a resident and let
//! `Sim::restore` rebuild and validate every derived lookup.

pub mod spec;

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
        let (mut state, mut agents) = Sim::initial_state(seed, people);
        match self {
            Scenario::Baseline => {}
            Scenario::Storm => {
                state.data.climate.wind_min = 90;
                state.data.climate.wind_max = 99;
            }
            Scenario::Outage => {
                for service in &mut state.data.objects {
                    service.supply = 0
                }
                state.stock.fill(0);
            }
            Scenario::Isolation => {
                let outsider = outsider(&state, &agents).ok_or(Error(
                    "the isolation scenario needs a biological resident".into(),
                ))?;
                state.data.people[outsider].social = -40;
                state.data.people[outsider].community = -40;
                agents[outsider].bonds.clear();
                for agent in agents.iter_mut() {
                    agent.bonds.remove(&outsider);
                }
            }
            Scenario::Newcomer => {
                let arrival = villager(&state, &agents).ok_or(Error(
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
            }
        }
        Ok(Sim::restore(state, agents)?)
    }
}

impl Display for Scenario {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The last biological resident of a village, a settlement with enough people
/// that being left out is possible: a lighthouse crew or an island hamlet of
/// a handful is never "isolated" in the sense these packs measure.
pub fn villager(state: &State, agents: &[Agent]) -> Option<usize> {
    const VILLAGE_MIN: usize = 20;
    biological(state, agents).into_iter().rev().find(|&i| {
        let town = state.data.district(state.data.people[i].home);
        state
            .data
            .people
            .iter()
            .filter(|p| state.data.district(p.home) == town)
            .count()
            >= VILLAGE_MIN
    })
}

/// The authored resident the isolation pack cuts off: Gil Tan, a quiet Bay
/// ferry hand. The pack used to take the last `villager`, so it named someone
/// else each time a resident was appended. When Needle Cove added Milo Float
/// (a baker on the Bay bakery counter), every seed's outsider was back in
/// conversation by trade within the week and the pack stopped showing anyone
/// left out. Naming the resident keeps the pack about the same life. Falls back
/// to the last villager on a roster without Gil Tan.
pub const ISOLATED_RESIDENT: &str = "Gil Tan";

/// The resident the isolation pack starts without bonds.
pub fn outsider(state: &State, agents: &[Agent]) -> Option<usize> {
    biological(state, agents)
        .into_iter()
        .find(|&i| state.data.people[i].name == ISOLATED_RESIDENT)
        .or_else(|| villager(state, agents))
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
