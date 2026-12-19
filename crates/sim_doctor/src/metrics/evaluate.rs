//! Sample the world before each advance and fold events immediately afterwards.
use super::hunger::HungerWatch;
use super::routine::{ACTS, profile, slot, variety};
use super::*;
mod samples;
use samples::{Legs, Needs, ResidentSamples};
use std::time::Instant;

/// Runs one scenario and measures it. The kernel's invariant audit runs during the
/// window and its violations are part of the report, so a broken world is named.
pub fn evaluate(cfg: &Config) -> Result<Report, Error> {
    cfg.validate()?;
    let mut sim = cfg.scenario.build(cfg.seed, cfg.people)?;
    let residents = sim.state().data.people.len();
    let settlement: Vec<String> = sim
        .state()
        .data
        .settlements
        .iter()
        .map(|t| t.name.clone())
        .collect();
    let home: Vec<usize> = (0..residents)
        .map(|i| sim.state().data.district(sim.state().data.people[i].home))
        .collect();
    let machine: Vec<bool> = (0..residents)
        .map(|i| sim.state().data.people[i].machine.is_some())
        .collect();
    let address: Vec<(usize, usize)> = (0..residents)
        .map(|i| {
            let p = &sim.state().data.people[i];
            (p.home, p.job)
        })
        .collect();
    let start_counts: Vec<BTreeMap<Act, u64>> =
        (0..residents).map(|i| sim.get(i).counts.clone()).collect();
    let start_hungry: Vec<u64> = (0..residents).map(|i| sim.get(i).hungry).collect();

    let mut people = vec![ResidentSamples::default(); residents];
    let mut needs = vec![Needs::default(); settlement.len()];
    let mut routine = vec![vec![RoutineHour::default(); 24]; settlement.len()];
    let mut focus = Needs::default();
    let mut timeline = Vec::new();
    let mut legs = Legs::default();
    let mut hunger = HungerWatch::new(&sim, &machine);
    let mut fabric = super::fabric::FabricWatch::new(&machine);
    // A long window sampled every minute would flood the report, so the recorded
    // interval widens until the timeline fits, and the report names the interval used.
    let step = if cfg.watch_minutes == 0 {
        0
    } else {
        cfg.watch_minutes
            .max(cfg.minutes.div_ceil(512))
            .div_ceil(cfg.chunk)
            .saturating_mul(cfg.chunk)
    };
    let limit = 40;
    let mut folder = Folder::new(&sim, &settlement, &home, residents, limit, cfg.focus);
    // The world audits itself twice a day; what it finds is reported, not panicked on.
    let mut invariants: Vec<sim_core::Violation> = vec![];
    let audit = |sim: &Sim, kept: &mut Vec<sim_core::Violation>| {
        let room = 64usize.saturating_sub(kept.len());
        kept.extend(sim.audit().into_iter().take(room));
    };
    let advance_ms = replay::with_workers(cfg.workers, || {
        sim.parallel = cfg.workers > 1;
        let clock = Instant::now();

        let mut at = 0;
        while at < cfg.minutes {
            let end = at.saturating_add(cfg.chunk).min(cfg.minutes);
            let dt = end - at;
            for i in 0..residents {
                let a = sim.get(i);
                let town = home[i];
                people[i].observe(i, &sim, at, dt, cfg.stall_minutes, &mut folder);
                people[i].record_hour(a, &sim.state().data.people[i], at, dt, &mut routine[town]);
                if let Some(duration) = people[i].travel(a.act, at) {
                    legs.record(i, duration);
                }
                if !machine[i] {
                    needs[town].record(a, dt);
                }
                hunger.record(i, a, dt);
                if cfg.focus == Some(i) {
                    focus.record(a, dt);
                    if step > 0 && at.is_multiple_of(step) {
                        timeline.push(Moment {
                            minute: at,
                            doing: format!("{:?}", a.act),
                            room: a.room,
                            bound_for: a.target,
                            hunger: a.hunger,
                            fatigue: a.fatigue,
                            mood: a.mood,
                            emotion: a.emotion,
                        });
                    }
                }
            }
            sim.advance(end);
            folder.fold(&sim, cfg);
            if end.is_multiple_of(1440) || end == cfg.minutes {
                fabric.record(&sim, end)
            }
            if end.is_multiple_of(720) {
                audit(&sim, &mut invariants)
            }
            at = end;
        }
        audit(&sim, &mut invariants);
        Ok(clock.elapsed().as_millis() as u64)
    })?;
    let stats = &sim.state().stats;

    for i in 0..residents {
        if machine[i] {
            continue;
        }
        needs[home[i]].residents += 1;
        needs[home[i]].unmet_meals += sim.get(i).hungry - start_hungry[i];
        if cfg.minutes >= 2 * 1440 {
            let done = sim
                .get(i)
                .counts
                .iter()
                .map(|(&act, count)| {
                    (
                        act,
                        count - start_counts[i].get(&act).copied().unwrap_or_default(),
                    )
                })
                .collect();
            folder.check_activities(i, cfg.minutes, &done);
        }
    }
    let needs = needs
        .into_iter()
        .zip(&settlement)
        .map(|(need, name)| need.summary(name.clone()))
        .collect();
    let mut shapes: Vec<ResidentRoutine> = vec![];
    for i in 0..residents {
        if machine[i] {
            continue;
        }
        let (day, entropy, busiest, busiest_share) = profile(&people[i].hours);
        shapes.push(ResidentRoutine {
            resident: i,
            settlement: settlement[home[i]].clone(),
            day,
            entropy,
            busiest,
            busiest_share,
        });
    }
    shapes.sort_by(|a, b| {
        a.entropy
            .total_cmp(&b.entropy)
            .then(a.resident.cmp(&b.resident))
    });
    let routine_shapes = shapes;
    let mut activity_counts: Vec<u64> = vec![];
    let mut contact_counts: Vec<u64> = vec![];
    for i in 0..residents {
        if machine[i] {
            continue;
        }
        activity_counts.push(people[i].minutes.len() as u64);
        contact_counts.push(folder.partners[i].len() as u64);
    }
    let variety = variety(&routine_shapes, &activity_counts, &contact_counts);
    let shapes = if routine_shapes.len() > 3 {
        routine_shapes[..3].to_vec()
    } else {
        routine_shapes
    };
    let mut routine = routine
        .into_iter()
        .enumerate()
        .flat_map(|(town, hours)| {
            let name = settlement[town].clone();
            hours.into_iter().map(move |mut slot| {
                slot.settlement = name.clone();
                slot
            })
        })
        .collect::<Vec<_>>();
    for (index, slot) in routine.iter_mut().enumerate() {
        slot.hour = (index % 24) as u32;
    }
    let (bonds, focused_mutual) = social_graph(&sim, &folder, &machine);
    let mut activity_minutes = BTreeMap::new();
    let mut activity_share = BTreeMap::new();
    let mut spent = 0;
    for person in &people {
        for (act, spent_minutes) in &person.minutes {
            spent += spent_minutes;
            *activity_minutes.entry(format!("{act:?}")).or_default() += spent_minutes;
        }
    }
    for (act, minutes) in activity_minutes.iter() {
        activity_share.insert(act.clone(), *minutes as f64 / spent.max(1) as f64);
    }
    legs.summarize(cfg.chunk, &mut folder.travel);
    let resident_minutes = residents as u64 * cfg.minutes;
    let decisions = stats.decisions.max(1) as f64;
    let kernel = KernelCost {
        advance_ms,
        resident_minutes,
        actions_per_1k_resident_minutes: stats.completed as f64 * 1000. / resident_minutes as f64,
        evaluate_us_per_decision: sim.eval_ns as f64 / decisions / 1000.,
        commit_us_per_decision: sim.commit_ns as f64 / decisions / 1000.,
    };
    folder.social.trust_changes = stats.changes;
    folder.social.reroutes = stats.reroutes;
    folder.findings.sort();
    let state_hash = state_hash(&sim)?;
    let checks = replay::replay_checks(cfg, &state_hash)?;
    let focus = cfg.focus.map(|i| {
        let a = sim.get(i);
        let (day, entropy, _, _) = profile(&people[i].hours);
        let (home_room, job_room) = address[i];
        ResidentFocus {
            resident: i,
            settlement: settlement[home[i]].clone(),
            is_icon: machine[i],
            home_room,
            work_room: job_room,
            activity_minutes: people[i]
                .minutes
                .iter()
                .map(|(act, held)| (format!("{act:?}"), *held))
                .collect(),
            day,
            entropy,
            peak_hunger: focus.peak_hunger,
            mean_hunger: focus.mean_hunger(),
            peak_fatigue: focus.peak_fatigue,
            peak_strain: focus.peak_strain,
            peak_cold: focus.peak_cold,
            hunger_minutes: focus.hunger_minutes,
            unmet_meals: a.hungry - start_hungry[i],
            bonds: a.bonds.len(),
            mutual_bonds: focused_mutual,
            strongest_trust: a.bonds.values().map(|bond| bond.trust).max().unwrap_or(0),
            partners: folder.partners[i].len(),
            memories: a.memories.len(),
            observations: a.observations.len(),
            craft: {
                let trade = sim.trade_name(i);
                let leisure = sim.leisure_name(i);
                let mut lines = Vec::new();
                for domain in sim_core::Domain::ALL {
                    let minutes = sim.practice_minutes(i, domain);
                    if minutes > 0 {
                        lines.push(format!(
                            "{} {}m level {} belief {}",
                            domain.name(),
                            minutes,
                            sim.skill_level(i, domain),
                            sim.self_efficacy(i, domain)
                        ));
                    }
                }
                format!(
                    "trade {} | leisure {} | {}",
                    trade.unwrap_or("none"),
                    leisure.unwrap_or("none"),
                    lines.join(" | ")
                )
            },
            belief: a.belief.as_ref().map(|b| BeliefFocus {
                district: b.district,
                closed: b.closed,
                heard_from: b.source,
                by_hearsay: b.source != i,
                confidence: b.confidence,
                age_minutes: sim.state().clock.now.saturating_sub(b.time),
            }),
            ended_doing: format!("{:?}", a.act),
            ended_in: a.room,
            explanation: Explanation {
                began: a.start,
                ends: a.end,
                doing: format!("{:?}", a.act),
                bound_for: a.target,
                with: a.partner,
                scores: a.scores.clone(),
                cause: a.cause,
                cause_event: sim
                    .state()
                    .events
                    .iter()
                    .find(|e| e.id == a.cause)
                    .map(|e| {
                        format!(
                            "{} by {} at minute {}: {}",
                            e.kind, e.actor, e.time, e.detail
                        )
                    }),
            },
            timeline,
            watch_minutes: step,
            completed: folder.tally.completed,
            failed: folder.tally.failed,
            talks: folder.tally.talks,
            assists: folder.tally.assists,
            travelled: folder.tally.travelled,
            findings: folder
                .findings
                .iter()
                .filter(|finding| finding.resident == Some(i))
                .cloned()
                .collect(),
        }
    });
    Ok(Report {
        scenario: cfg.scenario.name().into(),
        scenario_summary: cfg.scenario.summary().into(),
        seed: cfg.seed,
        people: residents,
        minutes: cfg.minutes,
        settlements: settlement.len(),
        sample_minutes: cfg.chunk,
        state_hash,
        kernel,
        completions: stats.completed,
        decisions: stats.decisions,
        crossings: stats.crossings,
        activity_minutes,
        activity_share,
        routine,
        needs,
        travel: folder.travel,
        social: folder.social,
        bonds,
        spread: folder.spread.finish(),
        memory: folder.memory.finish(),
        shapes,
        variety,
        anomalies: folder.anomalies,
        failures: folder.failures,
        dropped_events: folder.dropped_events,
        findings: folder.findings,
        findings_truncated: folder.truncated,
        focus,
        checks,
        invariants,
        hunger: hunger.finish(&settlement, &home, cfg),
        fabric: fabric.finish(cfg),
    })
}

fn social_graph(sim: &Sim, folder: &Folder, machine: &[bool]) -> (SocialGraph, usize) {
    let residents = machine.len();
    let mut bonds = SocialGraph {
        strongest: i32::MIN,
        ..Default::default()
    };
    let mut focused_mutual = 0;
    let mut strength = 0i64;
    let mut partners = 0u64;
    for i in 0..residents {
        let a = sim.get(i);
        bonds.bonds += a.bonds.len() as u64;
        for (j, bond) in a.bonds.iter() {
            bonds.outstanding_favors += u64::from(bond.owed > 0);
            strength += bond.trust.max(0) as i64;
            bonds.strongest = bonds.strongest.max(bond.trust);
            if i < *j && bond.trust > 0 && sim.get(*j).bonds.get(&i).is_some_and(|b| b.trust > 0) {
                bonds.mutual_bonds += 1;
                if folder.focus == Some(i) || folder.focus == Some(*j) {
                    focused_mutual += 1;
                }
            }
        }
        if a.bonds.is_empty() {
            bonds.bondless += 1
        }
        if !machine[i] {
            partners += folder.partners[i].len() as u64
        }
    }
    let biological = machine.iter().filter(|&&m| !m).count();
    bonds.mean_strength = strength as f64 / bonds.bonds.max(1) as f64;
    bonds.mean_partners = partners as f64 / biological.max(1) as f64;
    if bonds.bonds == 0 {
        bonds.strongest = 0
    }

    (bonds, focused_mutual)
}
