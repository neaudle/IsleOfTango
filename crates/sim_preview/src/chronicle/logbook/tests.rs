use super::*;
use sim_core::{Outcome, Plan, VILLAGE};

fn event(id: u64, actor: Id, room: Id, system: &str, kind: &str, payload: Payload) -> Event {
    Event {
        id,
        time: 1440 + id,
        actor,
        room,
        peer: None,
        system: system.into(),
        kind: kind.into(),
        payload,
        detail: kind.into(),
        parents: vec![],
        links: vec![],
        outcome: Outcome::of(system, kind),
    }
}

#[test]
fn island_logbook_keeps_overlapping_and_incomplete_journeys_separate() {
    let sim = Sim::new(42, VILLAGE);
    let mut reader = Reader::default();
    let launch = |id, actor, boat| {
        event(
            id,
            actor,
            0,
            "vessel",
            "voyage",
            Payload::Voyage {
                thing: boat,
                from: 0,
                to: 1,
                minutes: 10,
            },
        )
    };
    let arrive = |id, actor, room| {
        event(
            id,
            actor,
            room,
            "activity",
            "complete",
            Payload::Activity {
                act: Act::Travel,
                object: None,
                hobby: None,
                precip: false,
            },
        )
    };
    let mut book = std::sync::Arc::new(Logbook::default());
    for e in [
        launch(1, 0, 101),
        launch(2, 1, 102),
        arrive(3, 1, 1),
        arrive(4, 0, 1),
        arrive(5, 1, 0),
        launch(6, 1, 102),
        arrive(7, 1, 1),
    ] {
        reader.observe(&mut book, &sim, &e);
    }
    let stages = |id| {
        book.entries(Category::Sea)
            .filter(move |e| e.story == Some(Story::Voyage(id)))
    };
    assert_eq!(stages(1).map(|e| e.event).collect::<Vec<_>>(), [1, 4]);
    assert_eq!(stages(2).map(|e| e.event).collect::<Vec<_>>(), [2, 3, 5]);
    assert_eq!(stages(6).map(|e| e.event).collect::<Vec<_>>(), [6, 7]);
    assert!(stages(2).any(|e| e.closes_story(Story::Voyage(2))));
    assert!(!stages(1).any(|e| e.closes_story(Story::Voyage(1))));
    assert!(book.entries(Category::Repairs).next().is_none());
}

#[test]
fn island_logbook_shipment_and_errand_outcomes_use_recorded_identities() {
    let sim = Sim::new(42, VILLAGE);
    let mut reader = Reader::default();
    let shipment = |id, actor, order, stage| {
        event(
            id,
            actor,
            1,
            "supply",
            "stage",
            Payload::Supply {
                order,
                part: 0,
                from: 0,
                to: 1,
                stage,
            },
        )
    };
    let mut book = std::sync::Arc::new(Logbook::default());
    for e in [
        shipment(1, 0, 20, Supply::Asked),
        shipment(2, 0, 21, Supply::Asked),
        shipment(3, 1, 20, Supply::Deferred),
        shipment(4, 2, 20, Supply::Delivered),
    ] {
        reader.observe(&mut book, &sim, &e);
    }
    let story = Story::Shipment(20);
    let stages: Vec<_> = book
        .entries(Category::Goods)
        .filter(|e| e.story == Some(story))
        .collect();
    assert_eq!(
        stages.iter().map(|e| e.event).collect::<Vec<_>>(),
        [1, 3, 4]
    );
    assert!(stages[1].setback && !stages[1].closes_story(story));
    assert!(stages[2].closes_story(story));

    let choice = |id, actor| {
        event(
            id,
            actor,
            0,
            "utility",
            "choose",
            Payload::Decision(Plan {
                act: Act::Personal,
                to: 1,
                errand: Some(0),
                peer: None,
                packed: None,
                score: 0,
                chore: None,
                visit: None,
                why: None,
            }),
        )
    };
    let mut thin = event(
        7,
        0,
        1,
        "errand",
        "thin",
        Payload::Errand {
            errand: 0,
            minutes: 45,
            good: false,
        },
    );
    thin.parents.push(5);
    for e in [choice(5, 0), choice(6, 1), thin] {
        reader.observe(&mut book, &sim, &e);
    }
    let rows: Vec<_> = book.entries(Category::Errands).collect();
    assert_eq!(rows[2].story, Some(Story::Errand(5)));
    assert!(rows[2].setback && rows[2].closes_story(Story::Errand(5)));
    assert_ne!(rows[1].story, rows[2].story);
}

/// Same seed, roster and interval as the CLI's logbook test. Read the
/// original records while they are still available, as both frontends do.
#[test]
fn island_logbook_matches_recorded_physical_accounts() {
    let mut sim = Sim::new(42, VILLAGE);
    let mut cache = super::super::stories::TaleCache::new(&sim);
    let mut categories = BTreeMap::new();
    let mut last = 0;
    for step in 1..=60 {
        sim.advance(step * 360);
        let state = sim.state();
        assert!(state.stats.events - last <= state.events.len() as u64);
        for e in state.events.iter().filter(|e| e.id > last) {
            let category = match &e.payload {
                Payload::Voyage { .. } => Category::Sea,
                Payload::Mend { thing, .. }
                    if sim.things().iter().any(|t| {
                        t.serial == *thing && state.data.thing_kinds[t.kind].class == "vessel"
                    }) =>
                {
                    Category::Repairs
                }
                Payload::Heed { .. } => Category::Weather,
                Payload::Craft { .. } => Category::Goods,
                Payload::Errand { .. } => Category::Errands,
                _ => continue,
            };
            categories.insert(category, (e.id, e.time));
        }
        last = state.stats.events;
        cache.absorb(&sim);
    }
    let snapshot = cache.get(&sim, false);
    for category in [
        Category::Sea,
        Category::Repairs,
        Category::Weather,
        Category::Goods,
        Category::Errands,
    ] {
        let (id, time) = categories[&category];
        let row = snapshot
            .logbook
            .entries(category)
            .find(|e| e.event == id)
            .unwrap();
        assert_eq!(row.time, time);
        assert!(!row.text.is_empty());
    }
    assert!(
        snapshot
            .logbook
            .entries(Category::Sea)
            .any(|row| row.text.contains("Fulmar"))
    );
}

#[test]
fn ferry_episode_requires_a_recorded_stop_and_matching_cause() {
    let sim = Sim::new(42, VILLAGE);
    let mut reader = Reader::default();
    let step = |id, kind, parents| {
        let mut row = event(
            id,
            0,
            0,
            "ferry",
            kind,
            Payload::FerryService {
                ferry: 1,
                part: None,
            },
        );
        row.parents = parents;
        row
    };
    assert!(
        reader
            .entry(&sim, &step(1, "went around", vec![]))
            .is_none()
    );
    let (_, opening) = reader
        .entry(&sim, &step(2, "out of service", vec![]))
        .unwrap();
    let story = Story::FerryStop(2);
    assert_eq!(opening.story, Some(story));
    assert!(!opening.closes_story(story));
    assert!(reader.entry(&sim, &step(3, "restored", vec![1])).is_none());
    let (_, detour) = reader
        .entry(&sim, &step(4, "went around", vec![2]))
        .unwrap();
    assert_eq!(detour.story, Some(story));
    assert!(!detour.closes_story(story));
    let (_, ending) = reader.entry(&sim, &step(5, "restored", vec![2])).unwrap();
    assert!(ending.closes_story(story));
    assert!(
        reader
            .entry(&sim, &step(6, "went around", vec![2]))
            .is_none()
    );
}
