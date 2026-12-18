//! Sparse evidence for an observer. No report feeds back into planning.
use sim_core::*;
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Default)]
pub(super) struct Stories {
    packed: BTreeMap<(Id, Id), Event>,
    disagreements: BTreeMap<(Id, Id), Event>,
    prior: BTreeMap<u64, Event>,
    reports: BTreeMap<u64, Event>,
    taught: BTreeMap<(Id, Id), u64>,
    threads: BTreeMap<u64, Vec<Event>>,
    /// A delivery awaiting a later craft using the same material and store: the
    /// delivery, the material it is made of, the room whose store holds it and
    /// the minute it came in.
    loads: BTreeMap<u64, Load>,
}

/// A delivery associated with a later craft by material, room and time.
/// The stock does not record which delivered kilograms a craft consumed.
#[derive(Clone)]
struct Load {
    /// The delivery itself, which carries the choice that asked for the load.
    delivered: Event,
    /// The material that came in.
    material: Id,
    /// The room whose store holds it.
    room: Id,
    /// The minute it came in.
    at: Minute,
}

impl Stories {
    pub fn observe(&mut self, e: &Event) {
        // A change in both people's trust is observable. We cannot infer
        // forgiveness, or that the argument caused a later offer.
        if let Payload::Exchange {
            intent,
            trust_delta,
            aid,
        } = &e.payload
        {
            let peer = e.peer.unwrap();
            let pair = (e.actor.min(peer), e.actor.max(peer));
            if intent == "disagree" && trust_delta.iter().all(|&v| v < 0) {
                self.disagreements.insert(pair, e.clone());
            } else if aid.is_some()
                && let Some(prior) = self.disagreements.remove(&pair)
                && prior.time / 1440 < e.time / 1440
            {
                self.prior.insert(e.id, prior);
            }
        }
        let root = match &e.payload {
            Payload::Service { closed: true, .. } if e.kind == "share" => {
                self.reports.insert(e.id, e.clone());
                return;
            }
            // A lone parent can just be the previous action. Require explicit
            // evidence in addition to the resident's ordinary timeline.
            Payload::Decision(p)
                if p.act == Act::Eat && p.packed.is_none() && e.parents.len() > 1 =>
            {
                let Some(report) = self.reports.get(&e.parents[0]) else {
                    return;
                };
                if report.peer != Some(e.actor) {
                    return;
                }
                self.threads.insert(e.id, vec![report.clone()]);
                e.id
            }
            Payload::Pastime { trial, .. } => trial.root,
            Payload::Exchange { aid: Some(a), .. } => a.origin.unwrap_or(e.id),
            Payload::Revisit { origin, .. } => *origin,
            Payload::Learned { specialty } => {
                if let Some(&lesson) = self.taught.get(&(e.peer.unwrap(), *specialty)) {
                    let prior = self.threads[&lesson].last().unwrap().clone();
                    self.threads.insert(e.id, vec![prior]);
                }
                self.taught.insert((e.actor, *specialty), e.id);
                e.id
            }
            Payload::Item { .. } if e.kind == "handover" => e.id,
            Payload::Item { item, .. } => {
                let key = (e.actor, *item);
                match e.kind.as_str() {
                    "packed" => {
                        self.packed.insert(key, e.clone());
                        return;
                    }
                    "use" => {
                        let Some(origin) = self.packed.remove(&key) else {
                            return;
                        };
                        self.threads.insert(e.id, vec![origin]);
                        e.id
                    }
                    // A holder change breaks provenance. A serving eaten
                    // straight from a counter does not touch carried stock.
                    "take" | "place" => {
                        self.packed.remove(&key);
                        return;
                    }
                    _ => return,
                }
            }
            // Why a resident is not where their work is. The choice that asked
            // for a material, the load lifted for it and the load put in the
            // store are one walk, joined by the event id of the choice the
            // kernel wrote into the load itself and by the hands that carried
            // it - not by two events that fell at a like minute.
            Payload::Decision(p) if p.act == Act::Fetch => e.id,
            Payload::Fetch { request, .. } => *request,
            Payload::Deliver {
                resource,
                to,
                request,
                ..
            } => {
                self.loads.insert(
                    *request,
                    Load {
                        delivered: e.clone(),
                        material: *resource,
                        room: *to,
                        at: e.time,
                    },
                );
                *request
            }
            // Associate a delivery with a later craft at the same store that
            // consumes the same material; this does not prove lot identity.
            Payload::Craft { inputs, .. } => {
                let asked = self
                    .loads
                    .iter()
                    .find(|(_, load)| {
                        load.room == e.room
                            && load.at <= e.time
                            && inputs.iter().any(|(j, _)| *j == load.material)
                    })
                    .map(|(asked, _)| *asked);
                match asked.and_then(|asked| self.loads.remove(&asked)) {
                    Some(load) => {
                        self.threads.insert(e.id, vec![load.delivered]);
                        e.id
                    }
                    // No store was waiting on this job: an ordinary craft.
                    None => return,
                }
            }
            _ => return,
        };
        self.threads.entry(root).or_default().push(e.clone());
    }

    pub fn render(&self, sim: &Sim, follow: Option<&str>, limit: usize) -> String {
        let d = &sim.state().data;
        let name = |i: Id| d.people[i].name.as_str();
        let place = |e: &Event| {
            format!(
                "{}, {}",
                d.rooms[e.room].name,
                d.settlements[d.district(e.room)].name
            )
        };
        let needle = follow.unwrap_or("").to_lowercase();
        let mut selected = BTreeMap::new();
        for (&root, chain) in &self.threads {
            let first = &chain[0];
            let e = chain.last().unwrap();
            let day = e.time / 1440;
            let who = name(e.actor);
            let at = place(e);
            let (mut category, mut rank, mut story) = match &e.payload {
                Payload::Decision(p) if p.act != Act::Fetch => {
                    let source = name(first.actor);
                    let destination = &d.rooms[p.to].name;
                    (
                        "Word of mouth",
                        e.time - first.time,
                        format!(
                            "At {}, {source} told {who} the cafe was closed. Later, {who} chose {destination} for a meal, taking that report into account.",
                            place(first)
                        ),
                    )
                }
                Payload::Pastime {
                    trial: t, hobby, ..
                } => {
                    let old = &d.hobby(t.previous).name;
                    let new = &d.hobby(*hobby).name;
                    let source = name(t.source);
                    let start = t.started / 1440;
                    let mut story = format!("On day {start}, {source} suggested {new} to {who}");
                    if first.kind == "suggested" {
                        write!(story, " at {}", place(first)).unwrap();
                    }
                    story.push('.');
                    let visit = chain
                        .iter()
                        .find(|x| matches!(x.kind.as_str(), "practised" | "adopted" | "resumed"));
                    if let Some(v) = visit {
                        if v.room == first.room
                            && first.kind == "suggested"
                            && v.time / 1440 == start
                        {
                            story.push_str(" The first practice was there that same day.");
                        } else {
                            write!(
                                story,
                                " {who} tried it at {} on day {}.",
                                place(v),
                                v.time / 1440
                            )
                            .unwrap();
                        }
                    }
                    let ending = match e.kind.as_str() {
                        "adopted" => {
                            format!("After three days of practice, {who} chose {new} over {old}.")
                        }
                        "resumed" => format!(
                            "Three days of {new} were enough for {who}, who went back to {old}."
                        ),
                        "lapsed" => format!(
                            "Ten days passed without three practice days. {who} returned to {old}."
                        ),
                        _ => format!(
                            "The choice between {old} and {new} is still open ({} of 3 days).",
                            t.visits
                        ),
                    };
                    let open = matches!(e.kind.as_str(), "suggested" | "practised");
                    (
                        if open { "Open plans" } else { "After hours" },
                        if e.kind == "adopted" && day / 7 % 3 == 0 {
                            6
                        } else if e.kind == "resumed" {
                            5
                        } else if e.kind == "lapsed" {
                            4
                        } else {
                            t.visits as u64
                        },
                        format!("{story} {ending}"),
                    )
                }
                Payload::Exchange {
                    aid: Some(a),
                    intent,
                    trust_delta,
                } => {
                    let giver = name(a.helper);
                    let taker = name(a.recipient);
                    if a.repayment && a.origin.is_some() && first.id == a.origin.unwrap() {
                        let then = first.time / 1440;
                        let task = &d.people[a.helper].task;
                        let next = &d.people[a.recipient].task;
                        let asked = matches!(&first.payload,Payload::Exchange{intent,..} if intent=="request help");
                        let start = if asked {
                            format!("{giver} asked {taker} for help")
                        } else {
                            format!("{taker} offered {giver} a hand")
                        };
                        let mut detour = String::new();
                        let mut found = false;
                        for v in chain {
                            if let Payload::Revisit { available, .. } = v.payload {
                                let when = v.time / 1440;
                                if available {
                                    found = true;
                                    write!(detour," On day {when}, {giver} went back and found {taker} available.").unwrap();
                                } else {
                                    write!(detour," On day {when}, {giver} went back looking for {taker}, without success.").unwrap();
                                }
                            }
                        }
                        let immediate = found
                            && chain
                                .iter()
                                .any(|v| v.kind == "revisit" && v.time == e.time);
                        let end = if immediate {
                            format!("{giver} returned the favor there")
                        } else if intent == "request help" {
                            format!(
                                "When {taker} asked for help at {at}, {giver} returned the favor"
                            )
                        } else {
                            format!("At {at}, {giver} returned the favor")
                        };
                        let reactions = match trust_delta.map(i32::signum) {
                            [1, -1] => format!(
                                " {} came away more trusting, {} less so.",
                                who,
                                name(e.peer.unwrap())
                            ),
                            [-1, 1] => format!(
                                " {} came away more trusting, {} less so.",
                                name(e.peer.unwrap()),
                                who
                            ),
                            [-1, -1] => " Both came away with less trust in each other.".to_owned(),
                            _ => String::new(),
                        };
                        let timing = if immediate {
                            String::new()
                        } else {
                            format!(" on day {day}")
                        };
                        (
                            "Favors",
                            (day - then).min(364)
                                + if found {
                                    730
                                } else if detour.is_empty() {
                                    0
                                } else {
                                    365
                                },
                            format!(
                                "On day {then} at {}, {start}. {giver} had to {task}.{detour} {end}{timing}. This time the job was to {next}.{reactions}",
                                place(first)
                            ),
                        )
                    } else if a.repayment && follow.is_some() {
                        (
                            "Earlier debts",
                            0,
                            format!("{giver} returned a favor to {taker} at {at}."),
                        )
                    } else if intent == "request help"
                        && sim.get(a.recipient).bonds[&a.helper].favor_event == Some(e.id)
                    {
                        (
                            "Still owed",
                            a.strain_before as u64,
                            format!(
                                "Under strain at {at}, {taker} asked {giver} for help. {giver} agreed. {taker} still owes a favor."
                            ),
                        )
                    } else {
                        continue;
                    }
                }
                Payload::Revisit { available, .. } => {
                    let other = name(e.peer.unwrap());
                    let result = if *available {
                        "was available, but the favor went unpaid"
                    } else {
                        "was unavailable"
                    };
                    let context = if first.id != e.id {
                        format!("On day {}, {other} helped {who}. ", first.time / 1440)
                    } else {
                        String::new()
                    };
                    (
                        "Unfinished business",
                        day - first.time / 1440,
                        format!(
                            "{context}{who} went back to {at} to repay {other}. {other} {result}."
                        ),
                    )
                }
                Payload::Learned { specialty } if first.id != e.id => {
                    let teacher = name(first.actor);
                    (
                        "Apprentices",
                        2,
                        format!(
                            "On day {}, {teacher} learned {} from {} at {}. By day {day}, {teacher} had passed it on to {who} at {at}.",
                            first.time / 1440,
                            d.specialties[*specialty].name,
                            name(first.peer.unwrap()),
                            place(first)
                        ),
                    )
                }
                Payload::Learned { specialty } => (
                    "Apprentices",
                    1,
                    format!(
                        "{who} learned {} from {} at {at}.",
                        d.specialties[*specialty].name,
                        name(e.peer.unwrap())
                    ),
                ),
                // Why a resident walked out of their own work: the load in
                // their hands, the job that could not be worked without it,
                // and a later job using the same material from the store.
                Payload::Craft {
                    recipe,
                    inputs,
                    item,
                    container,
                    ..
                } if first.id != e.id => {
                    let Payload::Deliver {
                        resource,
                        kg,
                        from,
                        to,
                        recipe: job,
                        ..
                    } = &first.payload
                    else {
                        continue;
                    };
                    // The room the load arrived in is read out of the load, and
                    // the room it was lifted from out of the lift. The room an
                    // arrival is recorded in is the room the carrier left, not
                    // the room they reached: the kernel puts the load in the
                    // store before it writes the carrier into their new room.
                    let carrier = name(first.actor);
                    let material = &d.resources[*resource].name;
                    let source = &d.rooms[*from].name;
                    let bench = &d.rooms[*to].name;
                    let wanted = &d.recipes[*job].key;
                    let worked = &d.recipes[*recipe].key;
                    let made = &d.items[*item].name;
                    let shelf = &d.containers[*container].name;
                    let spent = inputs
                        .iter()
                        .find(|(j, _)| *j == *resource)
                        .map_or(0, |(_, kg)| *kg);
                    let clock = format!("{:02}:{:02}", e.time / 60 % 24, e.time % 60);
                    (
                        "On errand",
                        (e.time - first.time) / 60,
                        format!(
                            "{carrier} carried {kg} kg of {material} from {source} to {bench} for the {wanted}. At {clock} on day {day}, at {bench}, {who} worked the {worked} using {spent} kg of {material} from the store, and the {made} went to the {shelf}."
                        ),
                    )
                }
                Payload::Item { item, .. } if e.kind == "use" => {
                    let crossed = d.district(first.room) != d.district(e.room);
                    if follow.is_none() && !crossed {
                        continue;
                    }
                    let meal = &d.items[*item].name;
                    let clock = |t: Minute| format!("{:02}:{:02}", t / 60 % 24, t % 60);
                    let when = if day != first.time / 1440 {
                        format!(" on day {}", first.time / 1440)
                    } else {
                        String::new()
                    };
                    (
                        "Packed lunch",
                        u64::from(crossed),
                        format!(
                            "At {}{when}, {who} packed {meal} at {}. At {}, {who} ate it at {at}.",
                            clock(first.time),
                            place(first),
                            clock(e.time)
                        ),
                    )
                }
                Payload::Item { item, .. } => (
                    "Changing hands",
                    1,
                    format!(
                        "At {at}, {} passed the {} to {who}.",
                        name(e.peer.unwrap()),
                        d.items[*item].name
                    ),
                ),
                _ => continue,
            };
            let context = self.prior.get(&first.id);
            if let Some(argument) = context {
                let x = name(argument.actor);
                let y = name(argument.peer.unwrap());
                story = format!(
                    "On day {} at {}, {x} and {y} disagreed. Each lost some trust in the other. {story}",
                    argument.time / 1440,
                    place(argument)
                );
                category = "After a disagreement";
                rank = chain.len() as u64;
            }
            if !story.to_lowercase().contains(&needle)
                && !chain
                    .iter()
                    .any(|e| place(e).to_lowercase().contains(&needle))
            {
                continue;
            }
            let key = (day / 7, category, if follow.is_some() { root } else { 0 });
            let ids = context
                .into_iter()
                .chain(chain.iter())
                .map(|x| format!("#{}", x.id))
                .collect::<Vec<_>>()
                .join(", ");
            let entry = selected.entry(key).or_insert((0, 0, String::new()));
            if (rank, e.id) > (entry.0, entry.1) {
                *entry = (
                    rank,
                    e.id,
                    format!("**Day {day} | {category}**  {story}  ({ids})"),
                )
            }
        }
        let mut rows: Vec<_> = selected.into_values().collect();
        rows.sort_by_key(|r| r.1);
        let mut out = String::new();
        for (_, _, row) in rows.iter().skip(rows.len().saturating_sub(limit)) {
            writeln!(out, "\n{row}").unwrap();
        }
        if out.is_empty() {
            out.push_str("No matching stories in this interval.\n");
        }
        out
    }
}

#[test]
fn stories_survive_ring_eviction_and_ignore_sampling_frequency() {
    fn read(chunk: Minute) -> (String, String) {
        // Needs a pastime trial to reach a verdict in the first week, which
        // any one seed does or does not by chance: seed 42 stopped doing so
        // once errands took some evenings (513 verdicts in 90 days over six
        // seeds with errands, 529 without), so the test reads seed 7.
        let mut sim = Sim::new(7, VILLAGE);
        let mut stories = Stories::default();
        while sim.state().clock.now < 1440 * 7 {
            let prior = sim.state().stats.events;
            sim.advance((sim.state().clock.now + chunk).min(1440 * 7));
            assert!(sim.state().stats.events - prior <= sim.state().events.len() as u64);
            for e in sim.state().events.iter().filter(|e| e.id > prior) {
                stories.observe(e);
            }
        }
        let mut visits = 0;
        for (&root, chain) in &stories.threads {
            for v in chain
                .iter()
                .filter(|e| matches!(e.payload, Payload::Revisit { .. }))
            {
                visits += 1;
                assert_eq!(root, chain[0].id);
                assert_eq!(v.room, chain[0].room);
                assert!(v.parents.contains(&root));
                assert!(v.time >= chain[0].time + 1440);
            }
        }
        assert!(visits > 0);
        let text = stories.render(&sim, None, 30);
        assert!(text.contains("Favors"));
        assert!(
            stories
                .render(&sim, Some("unmatched-place"), 30)
                .starts_with("No matching")
        );
        (text, stories.render(&sim, Some("kettle reach"), 30))
    }
    let pair = read(360);
    assert!(pair.1.contains("Kettle Reach"));
    assert_eq!(pair, read(60));
}

/// The chronicle says why a resident walked out of their own work: the load in
/// their hands, the bench that wanted it, and a later job using the same material,
/// joined by the event id the kernel wrote into the load - not by two events at
/// a like minute.
#[test]
fn a_walk_for_a_material_is_told_as_the_reason_a_resident_was_away() {
    let mut sim = Sim::new(42, VILLAGE);
    let mut stories = Stories::default();
    // Every load the island put in a store, with the room its arrival is
    // recorded in and the room the load itself names.
    let mut loads: Vec<(String, String)> = vec![];
    let mut prior = 0;
    while sim.state().clock.now < 1440 * 3 {
        sim.advance((sim.state().clock.now + 60).min(1440 * 3));
        assert!(sim.state().stats.events - prior <= sim.state().events.len() as u64);
        for e in sim.state().events.iter().filter(|e| e.id > prior) {
            if let Payload::Deliver { to, .. } = &e.payload {
                let d = &sim.state().data;
                loads.push((d.rooms[e.room].name.clone(), d.rooms[*to].name.clone()));
            }
            stories.observe(e);
        }
        prior = sim.state().stats.events;
    }
    assert!(!loads.is_empty(), "the island sends somebody walking");
    // The kernel writes a delivery before it writes the carrier into the room
    // they reached, so a story that named the event's own room would send the
    // load to the room the carrier left.
    let left_behind = loads
        .iter()
        .filter(|(recorded, arrived)| recorded == arrived)
        .count();
    assert_eq!(
        left_behind, 0,
        "an arrival is recorded in the room the carrier left: {loads:?}"
    );
    // The reader joins a walk to its job only where the job spent the very
    // material that was carried for it, at the room it arrived in.
    let mut bench = String::new();
    for chain in stories.threads.values() {
        let (Payload::Deliver { to, .. }, last) =
            (&chain.first().unwrap().payload, chain.last().unwrap())
        else {
            continue;
        };
        if matches!(&last.payload, Payload::Craft { .. }) {
            bench = sim.state().data.rooms[*to].name.clone();
            break;
        }
    }
    assert!(
        !bench.is_empty(),
        "a delivery is associated with a later same-material job"
    );
    let text = stories.render(&sim, None, 40);
    assert!(
        text.contains("Lee Kwon carried 3 kg of driftwood"),
        "{text}"
    );
    assert!(
        text.contains("using 5 kg of driftwood from the store"),
        "{text}"
    );
    assert!(!text.contains("kg of it"), "{text}");
    let told = stories.render(&sim, Some(&bench), 40);
    assert!(told.contains("On errand"), "{told}");
    assert!(told.contains(&bench), "the store the load came to: {told}");
}

#[test]
fn resolved_hobby_trial_is_told_after_practice() {
    let mut sim = Sim::new(1, VILLAGE);
    let mut stories = Stories::default();
    while sim.state().clock.now < 1440 * 7 {
        let prior = sim.state().stats.events;
        sim.advance((sim.state().clock.now + 60).min(1440 * 7));
        assert!(sim.state().stats.events - prior <= sim.state().events.len() as u64);
        for event in sim.state().events.iter().filter(|e| e.id > prior) {
            stories.observe(event);
        }
    }
    let text = stories.render(&sim, None, 500);
    assert!(text.contains("After hours"), "{text}");
    assert!(
        text.contains("Min Wu tried it")
            && text.contains("Min Wu chose birding over laying mosaics"),
        "{text}"
    );
}
