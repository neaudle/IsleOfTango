//! Compare missed meals across revisions with the seed-42 doctor baseline.
//! Usage: reach_hunger_trace [people] [end_minute] [resident_name] [from_minute]

use sim_core::{Act, VILLAGE};
use sim_doctor::Config;

// The kernel counts unmet meals above 430 when an activity finishes.
const HUNGRY_ABOVE: i32 = 430;
const SUSTAINED_MINUTES: u64 = 60;

struct Episode {
    replay_from: u64,
    start: u64,
    last_hungry: u64,
    recovered_at: Option<u64>,
}

impl Episode {
    fn is_sustained(&self) -> bool {
        self.last_hungry - self.start >= SUSTAINED_MINUTES
    }
}

#[derive(Default)]
struct HungerTrace {
    peak: i32,
    peak_at: u64,
    previous: i32,
    replay_from: u64,
    episode: Option<Episode>,
}

impl HungerTrace {
    fn sample(&mut self, at: u64, chunk: u64, hunger: i32) {
        if hunger > self.peak {
            self.peak = hunger;
            self.peak_at = at;
        }
        if self
            .episode
            .as_ref()
            .is_some_and(|episode| episode.recovered_at.is_some())
        {
            return;
        }
        // Include the preceding sample when replaying a drop so the trace
        // captures any meal that happened between the two samples.
        if hunger < self.previous {
            self.replay_from = at.saturating_sub(chunk);
        }
        self.previous = hunger;
        if hunger > HUNGRY_ABOVE {
            let episode = self.episode.get_or_insert(Episode {
                replay_from: self.replay_from,
                start: at,
                last_hungry: at,
                recovered_at: None,
            });
            episode.last_hungry = at;
        } else if let Some(episode) = &mut self.episode {
            if episode.is_sustained() {
                episode.recovered_at = Some(at);
            } else {
                self.episode = None;
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let people = args.next().map_or(Ok(VILLAGE), |arg| arg.parse())?;
    let end = args.next().map_or(Ok(30 * 1440), |arg| arg.parse())?;
    let name = args.next();
    let from = args.next().map_or(Ok(0), |arg| arg.parse())?;
    if args.next().is_some() || from > end {
        return Err("expected [people] [end_minute] [resident_name] [from_minute]".into());
    }
    let cfg = Config::new(42, people, end);
    cfg.validate()?;
    let mut sim = cfg.scenario.build(cfg.seed, cfg.people)?;
    sim.parallel = false;
    let data = &sim.state().data;
    let reach = data
        .settlements
        .iter()
        .position(|town| town.name == "Kettle Reach")
        .ok_or("Kettle Reach is missing")?;
    let focus = name
        .as_ref()
        .map(|name| {
            data.people
                .iter()
                .position(|person| &person.name == name)
                .ok_or("resident is outside this fixture")
        })
        .transpose()?;
    let residents: Vec<_> = data
        .people
        .iter()
        .enumerate()
        .filter(|(_, person)| person.machine.is_none())
        .map(|(i, person)| (i, data.district(person.home) == reach, sim.get(i).hungry))
        .collect();
    let mut previous: Vec<_> = residents.iter().map(|&(_, _, hungry)| hungry).collect();
    let mut reach_traces: Vec<_> = residents
        .iter()
        .filter(|&&(_, in_reach, _)| in_reach)
        .map(|&(i, _, _)| (i, HungerTrace::default()))
        .collect();
    let mut last_event = sim.state().stats.events;
    println!(
        "seed={} people={people} end={end} chunk={}",
        cfg.seed, cfg.chunk
    );
    let mut at = 0u64;
    while at < end {
        // Like evaluate(), sample peak hunger before advancing, and include
        // completions through the end of the last advance.
        for (i, trace) in &mut reach_traces {
            trace.sample(at, cfg.chunk, sim.get(*i).hunger);
        }
        at = at.saturating_add(cfg.chunk).min(end);
        sim.advance(at);
        let state = sim.state();
        let rooms = &state.data.rooms;
        for (&(i, in_reach, _), prior) in residents.iter().zip(&mut previous) {
            let agent = sim.get(i);
            if in_reach && agent.hungry > *prior {
                println!(
                    "miss\t{at}\t{}\t{}\t{}\t{}\t{:?}\t{}\t{}",
                    state.data.people[i].name,
                    agent.hungry - *prior,
                    agent.hungry,
                    agent.hunger,
                    agent.act,
                    rooms[agent.room].name,
                    rooms[agent.target].name,
                );
            }
            *prior = agent.hungry;
        }
        if let Some(i) = focus.filter(|_| at >= from) {
            let agent = sim.get(i);
            let events: Vec<_> = state
                .events
                .iter()
                .rev()
                .take_while(|e| e.id > last_event)
                .filter(|e| e.actor == i)
                .collect();
            for event in events.into_iter().rev() {
                println!(
                    "event\t{}\t{}\t{}\t{}\t{}",
                    event.time, rooms[event.room].name, event.system, event.kind, event.detail,
                );
            }
            println!(
                "focus\t{at}\t{}\t{}\t{:?}\t{}\t{}\t{:?}",
                agent.hunger,
                agent.hungry,
                agent.act,
                rooms[agent.room].name,
                rooms[agent.target].name,
                sim.why(i),
            );
            for plan in agent.weighed.iter().filter(|plan| plan.act == Act::Eat) {
                println!(
                    "meal\t{}\t{}\t{:?}\t{:?}",
                    rooms[plan.to].name,
                    plan.score,
                    plan.packed.map(|item| &state.data.items[item].name),
                    plan.why,
                );
            }
            for (object, stock) in state.data.objects.iter().zip(&state.stock) {
                if !object.meals.is_empty() && state.data.district(object.room) == reach {
                    println!(
                        "stock\t{}\t{}\t{stock}\t{:?}",
                        rooms[object.room].name,
                        object.name,
                        sim.meal_counter_availability(object.room),
                    );
                }
            }
        }
        last_event = state.stats.events;
    }
    let mut reach_missed = 0;
    let mut island_missed = 0;
    for (i, in_reach, start) in residents {
        let missed = sim.get(i).hungry - start;
        island_missed += missed;
        if in_reach {
            reach_missed += missed;
        }
    }
    let peak = reach_traces
        .iter()
        .map(|(_, trace)| trace.peak)
        .max()
        .unwrap_or(0);
    for (i, trace) in reach_traces.iter().filter(|(_, trace)| trace.peak == peak) {
        let name = &sim.state().data.people[*i].name;
        println!("worst\t{name}\t{peak}\t{}", trace.peak_at);
        if let Some(episode) = trace
            .episode
            .as_ref()
            .filter(|episode| episode.is_sustained())
        {
            let recovery = episode
                .recovered_at
                .map_or_else(|| "ongoing".to_owned(), |minute| minute.to_string());
            println!(
                "first_sustained\t{name}\t{}\t{recovery}\treplay_from={}",
                episode.start, episode.replay_from,
            );
        } else {
            println!("first_sustained\t{name}\tnone");
        }
    }
    println!("reach_peak={peak} reach_missed={reach_missed} island_missed={island_missed}");
    Ok(())
}
