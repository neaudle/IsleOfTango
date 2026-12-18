//! Monthly material-fetch diagnostic. Usage: cargo run --release -p sim_cli --example fetch -- [seed] [days]
//! Follows one material from the job that asks for it to the job it frees: the
//! choice that sent a resident walking, the room they lifted the material from,
//! the kilograms they carried, the store they put them in, and the work that
//! was worked with them. Read only: the kernel is never written to, and the
//! counts printed here are the counts the kernel keeps.
//!
//! A load counts as used only where a craft at the room it arrived in spent
//! that very material after it arrived, so a walk is matched to a real debit
//! from the store, not to a craft that happens to share a room.
use sim_core::*;
use std::collections::BTreeMap;

/// One ask, the walk it caused, and the job it was meant to free.
struct Chain {
    /// The minute, resident and score of the choice that asked for it.
    asked: Option<(Minute, String, i32)>,
    /// The material, by name and by ordinal, and the rooms it walks between.
    material: String,
    resource: Id,
    from: String,
    to: String,
    /// The room the material was carried to, by ordinal.
    to_room: Id,
    /// The deferred job it was asked for.
    job: String,
    /// The minute, resident and kilograms of a load actually lifted.
    lifted: Option<(Minute, String, usize)>,
    /// The minute, kilograms and room of the load put in the store.
    delivered: Option<(Minute, usize, Id)>,
    /// The minute and words of the first job worked with the material.
    worked: Option<(Minute, String)>,
    /// The minute of the first job worked that was the very job asked for.
    the_job: Option<Minute>,
}

impl Default for Chain {
    fn default() -> Self {
        Self {
            asked: None,
            material: String::new(),
            resource: 0,
            from: String::new(),
            to: String::new(),
            to_room: 0,
            job: String::new(),
            lifted: None,
            delivered: None,
            worked: None,
            the_job: None,
        }
    }
}

/// One job worked, with the materials it took out of the store.
struct Worked {
    at: Minute,
    room: Id,
    recipe: String,
    spent: Vec<Id>,
    detail: String,
}

fn clock(now: Minute) -> String {
    format!(
        "day {} {:02}:{:02}",
        now / 1440,
        (now % 1440) / 60,
        now % 60
    )
}

fn main() {
    let mut args = std::env::args().skip(1);
    let seed = args.next().and_then(|a| a.parse().ok()).unwrap_or(42);
    let days: u64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(30);
    let mut sim = Sim::new(seed, VILLAGE);
    let mut chains: BTreeMap<u64, Chain> = BTreeMap::new();
    // The jobs worked, by minute, room, recipe, materials spent and words.
    let mut crafts: Vec<Worked> = vec![];
    // Trips that walked to a source that had come empty, and asks that were
    // given up on with a load already in hand.
    let mut empty = 0u64;
    let mut given_up = 0u64;
    let mut seen = 0u64;
    // The kernel's ring keeps the last 4,096 events, an island's worth of
    // morning, so the ring is read an hour at a time and never read late.
    for _ in 0..days * 24 {
        sim.advance(sim.state().clock.now + 60);
        sim.check();
        let fresh: Vec<Event> = sim
            .state()
            .events
            .iter()
            .filter(|e| e.id > seen)
            .cloned()
            .collect();
        seen = seen.max(sim.state().stats.events);
        for e in fresh {
            let name = || sim.state().data.people[e.actor].name.clone();
            match e.payload {
                Payload::Decision(plan) if plan.act == Act::Fetch => {
                    let room = sim.state().data.rooms[plan.to].name.clone();
                    let mut chain = Chain::default();
                    chain.to = room;
                    chain.asked = Some((e.time, name(), plan.score));
                    chains.insert(e.id, chain);
                }
                Payload::Fetch {
                    resource,
                    kg,
                    from,
                    to,
                    recipe,
                    request,
                } => {
                    let (material, from_room, to_room, job) = {
                        let data = &sim.state().data;
                        (
                            data.resources[resource].name.clone(),
                            data.rooms[from].name.clone(),
                            data.rooms[to].name.clone(),
                            data.recipes[recipe].key.clone(),
                        )
                    };
                    let chain = chains.entry(request).or_default();
                    chain.material = material;
                    chain.resource = resource;
                    chain.from = from_room;
                    chain.to = to_room.clone();
                    chain.to_room = to;
                    chain.job = job;
                    // A load put back where it lies is a walk given up on, not
                    // a load carried.
                    if kg == 0 {
                        given_up += 1;
                    } else {
                        chain.lifted = Some((e.time, name(), kg));
                    }
                }
                Payload::Deliver {
                    kg,
                    to,
                    recipe,
                    request,
                    ..
                } => {
                    let key = sim.state().data.recipes[recipe].key.clone();
                    let room = sim.state().data.rooms[to].name.clone();
                    let chain = chains.entry(request).or_default();
                    chain.delivered = Some((e.time, kg, to));
                    chain.job = key;
                    chain.to = room;
                }
                Payload::Craft { recipe, inputs, .. } => {
                    let (recipe, spent) = {
                        let data = &sim.state().data;
                        (data.recipes[recipe].key.clone(), inputs)
                    };
                    crafts.push(Worked {
                        at: e.time,
                        room: e.room,
                        recipe,
                        spent: spent.iter().map(|(j, _)| *j).collect(),
                        detail: e.detail.clone(),
                    });
                }
                _ => {
                    if e.kind == "failed" && e.detail.contains("nothing lying at the") {
                        empty += 1;
                    }
                }
            }
        }
    }

    // The first later job at the same room using the same material is an
    // association, not proof that it consumed this delivered load. The
    // room works the first job its shelf and store allow, which is not always
    // the one that asked, so both counts are printed.
    for chain in chains.values_mut() {
        let Some((at, _, room)) = chain.delivered else {
            continue;
        };
        chain.worked = crafts
            .iter()
            .find(|work| work.at >= at && work.room == room && work.spent.contains(&chain.resource))
            .map(|work| (work.at, work.detail.clone()));
        chain.the_job = crafts
            .iter()
            .find(|work| work.at >= at && work.room == room && work.recipe == chain.job)
            .map(|work| work.at);
    }
    let state = sim.state();
    let lifted: Vec<&Chain> = chains.values().filter(|c| c.lifted.is_some()).collect();
    let delivered: Vec<&Chain> = chains.values().filter(|c| c.delivered.is_some()).collect();
    let spent: Vec<&Chain> = chains.values().filter(|c| c.worked.is_some()).collect();
    let asked_for: Vec<&Chain> = chains.values().filter(|c| c.the_job.is_some()).collect();
    let mut by_material: BTreeMap<String, u64> = BTreeMap::new();
    for chain in &delivered {
        *by_material.entry(chain.material.clone()).or_default() += 1;
    }
    println!(
        "seed {seed}, {days} days, {} residents: {} asks, {} loads lifted, {} delivered, {} followed by a job at that room using the same material from the store, {} of those the very job asked for, {} trips that came home empty, {} asks given up on",
        state.data.people.len(),
        chains.len(),
        lifted.len(),
        delivered.len(),
        spent.len(),
        asked_for.len(),
        empty,
        given_up,
    );
    println!(
        "kilograms carried by hand to a job that was waiting: {}",
        state.stats.fetched
    );
    println!("materials delivered: {by_material:?}");
    for (request, chain) in chains.iter().filter(|(_, c)| c.worked.is_some()).take(3) {
        println!("\nrequest #{request}: {}", chain.material);
        if let Some((at, who, score)) = &chain.asked {
            println!(
                "  {}   request  {who} asked the {} for it, scored {score}",
                clock(*at),
                chain.job
            );
        }
        if let Some((at, who, kg)) = &chain.lifted {
            println!(
                "  {}   source   {who} lifted {kg} kg at the {}",
                clock(*at),
                chain.from
            );
        }
        if let Some((at, kg, _)) = &chain.delivered {
            println!(
                "  {}   carried  {kg} kg in the hands to the {}",
                clock(*at),
                chain.to
            );
        }
        if let Some((at, detail)) = &chain.worked {
            println!("  {}   used     {detail}", clock(*at));
        }
        if let Some(at) = chain.the_job {
            println!("  {}   the job  the {} worked", clock(at), chain.job);
        }
    }
}
