use crate::Result;
use sim_core::{Payload, Sim};

#[derive(Default)]
pub(super) struct Report {
    verdicts: usize,
    disagreements: usize,
}

impl Report {
    pub(super) fn absorb(&mut self, sim: &Sim, prior: u64) -> Result<()> {
        let state = sim.state();
        let fresh = state.stats.events - prior;
        if fresh > state.events.len() as u64 {
            return Err("pastime shadow report exceeded the history buffer".into());
        }
        let verdict = |keeps| if keeps { "keep" } else { "resume" };
        for event in state.events.iter().rev().take(fresh as usize).rev() {
            let Some(shadow) = sim.pastime_shadow(event) else {
                continue;
            };
            let Payload::Pastime { trial, hobby, .. } = &event.payload else {
                continue;
            };
            let data = &state.data;
            let resident = &data.people[event.actor].name;
            let room = &data.rooms[event.room].name;
            let tried = &data.hobby(*hobby).name;
            let previous = &data.hobby(trial.previous).name;
            let neural_keeps = shadow.neural_keeps();
            self.verdicts += 1;
            self.disagreements += usize::from(shadow.utility_keeps != neural_keeps);
            println!(
                "Pastime shadow seed {} minute {} event {} | {resident} at {room} | keep {tried} or resume {previous} | utility {} | neural {} ({:+}) | enjoyment above old-hobby bar {:+}, trust {:+}, final session lift {:+}",
                state.seed,
                event.time,
                event.id,
                verdict(shadow.utility_keeps),
                verdict(neural_keeps),
                shadow.neural_score,
                shadow.enjoyment_margin,
                shadow.trust,
                shadow.last_lift,
            );
        }
        Ok(())
    }

    pub(super) fn summary(&self) {
        println!(
            "Pastime shadow compared {} completed trials with {} disagreements.",
            self.verdicts, self.disagreements
        );
    }
}
