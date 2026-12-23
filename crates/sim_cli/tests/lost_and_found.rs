//! One seeded lost-and-found story from start to finish, with nothing staged:
//! a resident sets their reading spectacles down at a counter table, leaves
//! without them once everyone who saw has gone, another resident finds them,
//! someone who saw them set down names the owner in conversation, and the
//! spectacles go back to their owner by hand or by a counter shelf. The same
//! serial moves through every hand, and nobody else can have it.
//!
//! `ISLE_LOST_FOUND_TRACE=path.jsonl` writes the story's events (its `lost`
//! stages and every custody move of the thing), one JSON object per line.

use sim_core::{FindEnd, FindStage, ObjectAct, Owner, Payload, Place, Sim, VILLAGE};
use std::collections::BTreeMap;
use std::io::Write;

const SEED: u64 = 42;
/// Observe ordinary play for at most forty days.
const LAST_DAY: u64 = 40;

#[test]
fn a_witness_names_the_owner_and_only_the_owner_gets_the_spectacles_back() {
    let mut sim = Sim::new(SEED, VILLAGE);
    let d = sim.state().data.clone();
    let mut events = BTreeMap::new();
    let mut refused_unnamed = None;
    let mut refused_named = None;
    let mut first_event = None;
    let mut story = None;
    while sim.state().clock.now < LAST_DAY * 1440 {
        let step = if sim.lost_find().is_some_and(|f| f.stage == FindStage::Found) {
            1
        } else {
            30
        };
        sim.advance((sim.state().clock.now + step).min(LAST_DAY * 1440));
        let last_seen = events.last_key_value().map_or(0, |(&id, _)| id);
        for e in sim
            .state()
            .events
            .iter()
            .rev()
            .take_while(|e| e.id > last_seen)
        {
            if matches!(e.system.as_str(), "lost" | "objects" | "social") {
                events.insert(e.id, e.clone());
            }
        }
        let Some(f) = sim.lost_find() else {
            continue;
        };
        if first_event != f.events.first().copied() {
            first_event = f.events.first().copied();
            refused_unnamed = None;
            refused_named = None;
        }
        // Someone with no part in the story, standing by the finder, asks
        // for the thing - in a copy of the island, so the run goes on as it was.
        if f.stage == FindStage::Found
            && let Some(finder) = f.finder
            && (f.named_by.is_none() && refused_unnamed.is_none()
                || f.named_by.is_some() && refused_named.is_none())
        {
            let room = sim.get(finder).room;
            let stranger = (0..d.people.len()).find(|&j| {
                d.people[j].machine.is_none()
                    && sim.get(j).room == room
                    && j != finder
                    && j != f.owner
                    && !f.seen.contains(&j)
            });
            if let Some(x) = stranger {
                let (state, agents) = sim.snapshot();
                // The save carries the story: a restored island has it too.
                let mut fork = Sim::restore(state, agents).unwrap();
                assert_eq!(fork.lost_find(), sim.lost_find());
                let violations = fork.audit();
                assert!(violations.is_empty(), "{violations:?}");
                assert!(!fork.claim_find(x), "a stranger was handed the find");
                let r = fork.thing(f.thing).unwrap();
                assert_eq!(r.place, Place::Carried(finder));
                assert_eq!(r.owner, Owner::Person(f.owner));
                let refusal = fork.state().events.back().unwrap().clone();
                assert_eq!(
                    (refusal.system.as_str(), refusal.kind.as_str()),
                    ("lost", "refused")
                );
                assert_eq!(refusal.peer, Some(x));
                if f.named_by.is_none() {
                    refused_unnamed = Some(refusal);
                } else {
                    refused_named = Some(refusal);
                }
            }
        }
        if matches!(
            f.stage,
            FindStage::Closed(FindEnd::Returned | FindEnd::Collected)
        ) && f
            .named_by
            .is_some_and(|w| w != f.owner && Some(w) != f.finder)
        {
            story = Some(f.clone());
            break;
        }
    }
    if story.is_none() {
        // The event ring can drop the find or the first question before the
        // deadline. Report the retained stages so controls can be compared.
        for event in events.values().filter(|event| event.system == "lost") {
            eprintln!("minute {} [{}] {}", event.time, event.kind, event.detail);
        }
    }
    let f = story.expect("a witnessed lost-and-found story closes by day 40");
    let (owner, finder, witness) = (f.owner, f.finder.unwrap(), f.named_by.unwrap());
    println!(
        "{} lost {} at the {}; {} found it; {} named the owner; ended {:?}",
        d.people[owner].name,
        sim.thing(f.thing).unwrap().name,
        d.rooms[f.venue].name,
        d.people[finder].name,
        d.people[witness].name,
        f.stage
    );
    assert!(owner != finder && finder != witness && witness != owner);
    // The witness is someone who was at the venue and saw it set down.
    assert!(f.seen.contains(&witness));
    assert!(!f.seen.contains(&finder));

    // The story's stages, in order, each the child of the one before.
    let stages: Vec<_> = f.events.iter().map(|id| &events[id]).collect();
    let kinds: Vec<_> = stages.iter().map(|e| e.kind.as_str()).collect();
    println!("{kinds:?}");
    assert_eq!(&kinds[..3], ["set down", "left behind", "noticed"]);
    assert!(kinds.contains(&"named"));
    assert!(matches!(*kinds.last().unwrap(), "returned" | "collected"));
    for pair in stages.windows(2) {
        assert!(pair[1].parents.contains(&pair[0].id), "{:?}", pair[1]);
    }
    for e in &stages {
        let Payload::LostFound {
            thing,
            owner: o,
            venue,
            ..
        } = e.payload
        else {
            panic!("{e:?}");
        };
        assert_eq!((thing, o, venue), (f.thing, owner, f.venue));
    }
    assert_eq!(stages[0].actor, owner);
    assert_eq!(stages[0].room, f.venue);
    assert_eq!(stages[2].actor, finder);
    // The naming came out of a real conversation between witness and finder.
    let named = stages.iter().find(|e| e.kind == "named").unwrap();
    assert_eq!((named.actor, named.peer), (witness, Some(finder)));
    let talk = named
        .parents
        .iter()
        .filter_map(|id| events.get(id))
        .find(|e| matches!(e.payload, Payload::Exchange { .. }))
        .expect("the naming's conversation");
    assert!([talk.actor, talk.peer.unwrap()].contains(&witness));
    assert!([talk.actor, talk.peer.unwrap()].contains(&finder));

    // One custody chain: the same serial, its owner never changed, moving
    // owner -> table -> finder -> (shelf ->) owner.
    let first = f.events[0];
    let last = *f.events.last().unwrap();
    let moves: Vec<_> = events
        .values()
        .filter(|e| e.id <= last && e.id + 1 >= first)
        .filter_map(|e| match e.payload {
            Payload::Object {
                thing,
                from,
                to,
                owner: o,
                act,
                ..
            } if thing == f.thing => Some((e.clone(), from, to, o, act)),
            _ => None,
        })
        .collect();
    let path: Vec<Place> = std::iter::once(moves[0].1)
        .chain(moves.iter().map(|m| m.2))
        .collect();
    println!("{path:?}");
    assert!(moves.iter().all(|m| m.3 == Owner::Person(owner)));
    assert_eq!(path[0], Place::Carried(owner));
    assert_eq!(path[1], Place::Room(f.venue));
    assert_eq!(path[2], Place::Carried(finder));
    match f.stage {
        FindStage::Closed(FindEnd::Collected) => {
            let shelf = f.shelf.unwrap();
            assert_eq!(&path[3..], [Place::Stored(shelf), Place::Carried(owner)]);
            assert_eq!(moves[3].0.actor, owner);
        }
        _ => {
            assert_eq!(&path[3..], [Place::Carried(owner)]);
            assert_eq!(moves[2].4, ObjectAct::Returned);
        }
    }
    let violations = sim.audit();
    assert!(violations.is_empty(), "{violations:?}");
    let now = sim.thing(f.thing).unwrap();
    assert_eq!(now.place, Place::Carried(owner));
    assert_eq!(now.handler, Some(owner));

    // A stranger was turned away while the finder still held these spectacles.
    let refusals: Vec<_> = [refused_unnamed, refused_named]
        .into_iter()
        .flatten()
        .collect();
    assert!(
        !refusals.is_empty(),
        "no stranger stood by the finder to ask"
    );
    for r in &refusals {
        println!("{}", r.detail);
    }

    if let Some(path) = std::env::var_os("ISLE_LOST_FOUND_TRACE") {
        let mut out = std::fs::File::create(path).unwrap();
        let ids: std::collections::BTreeSet<u64> = f
            .events
            .iter()
            .copied()
            .chain(moves.iter().map(|m| m.0.id))
            .collect();
        for id in ids {
            writeln!(out, "{}", serde_json::to_string(&events[&id]).unwrap()).unwrap();
        }
        for r in &refusals {
            writeln!(out, "{}", serde_json::to_string(r).unwrap()).unwrap();
        }
    }
}
