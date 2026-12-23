use super::*;

fn via_save(sim: &Sim) -> Sim {
    let (state, agents) = sim.snapshot();
    Sim::restore(state, agents).expect("a saved trend restores")
}

/// A talk event between two residents to hang a sighting on.
fn talk_event(sim: &mut Sim, i: Id, j: Id) -> u64 {
    sim.log(
        i,
        "social",
        "accepted",
        Some(j),
        "chat about the weather".into(),
        Payload::Failure,
        vec![],
    )
}

/// Grown, island-living residents of the cloth's settlement who could take
/// it up, with the given test on their authored taste.
fn locals(sim: &Sim, keep: impl Fn(&Person) -> bool) -> Vec<Id> {
    let (_, room) = sim.cloth().expect("the island has sailcloth and the item");
    let d = &sim.s.data;
    let bay = d.district(room);
    d.people
        .iter()
        .filter(|p| {
            p.is_active()
                && p.machine.is_none()
                && !p.tourist
                && p.age >= 18
                && d.district(p.home) == bay
                && keep(p)
        })
        .map(|p| p.id)
        .collect()
}

/// The first neckerchief is cut at the Pavilion from the island's store;
/// a sociable neighbour who talks with the wearer wants one, walks to the
/// cloth only when it is near, cuts their own and later folds it away when
/// nobody they meet still wears one. A neighbour who never met a wearer
/// never wants one; a reserved one who dislikes clutter passes and says why.
/// The record and every decision survive a save.
#[test]
fn a_neckerchief_travels_by_talk_is_declined_by_some_and_fades() {
    let mut sim = Sim::new(42, ISLAND);
    let (r, room) = sim.cloth().unwrap();
    sim.s.resources[r].stored = 1;
    let origin = locals(&sim, |p| p.social >= 40)[0];
    crate::tests::relocate(&mut sim, origin, room);
    sim.cut_neckerchief(origin, None, None);
    let started = sim.trend_take(origin, NECKERCHIEF_TREND).unwrap().clone();
    assert!(started.wearing() && started.from.is_none());
    assert!(sim.neckerchief_worn(origin).is_some());
    assert_eq!(sim.s.resources[r].stored, 0, "one kilogram cut into");
    assert_eq!(sim.s.trends.strips, STRIPS - 1);

    // A visitor from another settlement can take the fashion home.
    let fan = sim
        .s
        .data
        .people
        .iter()
        .find(|p| {
            sim.could_wear(p.id)
                && sim.s.data.district(p.home) != sim.s.data.district(room)
                && p.social >= 70
                && p.dislikes != "clutter"
                && p.favorite_fabric.is_empty()
        })
        .expect("a sociable visitor from another settlement")
        .id;
    sim.edit(fan).bonds.entry(origin).or_default().trust = 25;
    let control = locals(&sim, |_| true)
        .into_iter()
        .find(|&x| x != origin && x != fan)
        .unwrap();
    let now = sim.s.clock.now;
    let social = sim.s.data.people[fan].social;
    let regard = sim.regard(fan, origin).clamp(-30, 30);
    sim.s.seed = (0..1000)
        .find(|&s| social / 2 + regard + (draw(s, fan, now + 47) % 40) as i32 >= 45)
        .unwrap();
    let mut separated = via_save(&sim);
    separated.update_trends();
    assert!(separated.trend_take(fan, NECKERCHIEF_TREND).is_none());
    crate::tests::relocate(&mut sim, fan, room);
    let mut reloaded = via_save(&sim);
    let replayed = talk_event(&mut reloaded, origin, fan);
    reloaded.trend_talk(origin, fan, replayed);
    let seen = talk_event(&mut sim, origin, fan);
    sim.trend_talk(origin, fan, seen);
    assert_eq!(
        sim.s.trends, reloaded.s.trends,
        "the same uptake after reload"
    );
    let take = sim.trend_take(fan, NECKERCHIEF_TREND).unwrap().clone();
    assert_eq!(take.stage, Uptake::Wants, "{take:?}");
    assert_eq!(take.from, Some(origin));
    assert!(take.note.contains(&sim.s.data.people[origin].name));
    assert!(
        sim.trend_take(control, NECKERCHIEF_TREND).is_none(),
        "nobody who never met a wearer wants one"
    );

    // Wanting is not having: from the far side of the island the cloth is
    // out of reach; at the Pavilion it is the next thing to do.
    let far = (0..sim.s.data.rooms.len())
        .find(|&x| {
            sim.s.data.district(x) != sim.s.data.district(room)
                && sim.s.data.rooms[x].rule() == Entry::Public
                && sim.walk_estimate(fan, x, room).is_some_and(|w| w > REACH)
        })
        .unwrap();
    let free = (0..7 * 1440)
        .map(|m| m + now)
        .find(|&m| {
            sim.s.clock.now = m;
            let hour = m % 1440 / 60;
            (9..19).contains(&hour) && !sim.on_shift(fan)
        })
        .unwrap();
    // The days in between are skipped, not lived: settle everyone at the
    // free hour so the later save is a world that could exist then.
    crate::tests::jump_to(&mut sim, free);
    let hour = free % 1440 / 60;
    crate::tests::relocate(&mut sim, fan, far);
    sim.edit(fan).hunger = 0;
    sim.edit(fan).fatigue = 0;
    assert_eq!(sim.cut_option(fan, hour, false), None);
    crate::tests::relocate(&mut sim, fan, room);
    assert!(sim.cut_option(fan, hour, false).is_some());
    assert_eq!(sim.cut_option(control, hour, false), None);

    let k = sim.take_index(fan, NECKERCHIEF_TREND).unwrap();
    sim.cut_neckerchief(fan, Some(origin), Some(k));
    let took = sim
        .s
        .events
        .iter()
        .rev()
        .find(|e| e.system == "trend" && e.kind == "took up")
        .cloned()
        .unwrap();
    assert_eq!(took.parents, vec![seen], "the cut goes back to the talk");
    assert!(sim.neckerchief_worn(fan).is_some());
    assert_eq!(sim.s.trends.strips, STRIPS - 2, "same kilogram of cloth");
    assert_ne!(
        sim.worn_outerwear(fan),
        sim.neckerchief_worn(fan),
        "a neckerchief is not a coat"
    );

    // A reserved neighbour who can't abide clutter sees it on three people
    // and passes on it, saying why. Before the third sighting nothing is said.
    let third = locals(&sim, |p| p.social >= 40)
        .into_iter()
        .find(|&x| x != origin && x != fan && x != control)
        .unwrap();
    sim.s.trends.strips = STRIPS;
    let k3 = {
        let e = talk_event(&mut sim, origin, third);
        sim.trend_talk(origin, third, e);
        sim.take_index(third, NECKERCHIEF_TREND).unwrap()
    };
    sim.s.trends.takes[k3].stage = Uptake::Wants;
    sim.cut_neckerchief(third, Some(origin), Some(k3));
    let fussy = locals(&sim, |p| {
        p.social < 40 && p.dislikes == "clutter" && p.favorite_colour != COLOUR
    })
    .into_iter()
    .chain(locals(&sim, |p| {
        p.social < 40 && p.favorite_colour != COLOUR
    }))
    .find(|&x| ![origin, fan, third, control].contains(&x))
    .expect("a reserved Bay resident");
    sim.edit(fussy).bonds.clear();
    sim.s.data.people[fussy].dislikes = "clutter".into();
    for (n, w) in [origin, fan, third].into_iter().enumerate() {
        let e = talk_event(&mut sim, w, fussy);
        sim.trend_talk(w, fussy, e);
        let t = sim.trend_take(fussy, NECKERCHIEF_TREND).unwrap();
        if n < 2 {
            assert_eq!(t.stage, Uptake::Noticed, "not yet: {} sightings", n + 1);
        }
    }
    let t = sim.trend_take(fussy, NECKERCHIEF_TREND).unwrap().clone();
    assert!(
        matches!(t.stage, Uptake::Passed { .. }),
        "a reserved, tidy resident passes: {t:?}"
    );
    assert!(t.end_note.contains("clutter"), "{}", t.end_note);
    assert_eq!(t.seen_on.len(), 3);
    // Seeing it again soon does not reopen the question.
    let e = talk_event(&mut sim, origin, fussy);
    sim.trend_talk(origin, fussy, e);
    assert_eq!(sim.trend_take(fussy, NECKERCHIEF_TREND).unwrap(), &t);

    // Saved mid-trend, the copy reads the same and decides the same.
    let mut copy = via_save(&sim);
    assert_eq!(copy.s.trends, sim.s.trends);

    // Days later nobody has kept it up: at home, the fan folds theirs away.
    let home = sim.s.data.people[fan].home;
    for s in [&mut sim, &mut copy] {
        let take = s.trend_take(fan, NECKERCHIEF_TREND).unwrap().clone();
        let hold = s.hold_days(&take);
        s.s.clock.now = take.kept_up + (hold + 1) * 1440;
        crate::tests::relocate(s, fan, home);
        s.update_trends();
    }
    assert_eq!(copy.s.trends, sim.s.trends, "the same fold after a reload");
    let t = sim.trend_take(fan, NECKERCHIEF_TREND).unwrap();
    assert!(matches!(t.stage, Uptake::Folded { .. }), "{t:?}");
    assert!(t.end_note.contains("folded"), "{}", t.end_note);
    assert_eq!(sim.neckerchief_worn(fan), None);
    let kept_at_home = sim
        .things_at(Place::Room(home))
        .into_iter()
        .any(|x| sim.item_of(x).is_some_and(|item| item.key == NECKERCHIEF));
    assert!(kept_at_home, "folded away, not thrown away");
}

/// In ordinary play from a fresh island the first neckerchief is cut at the
/// Pavilion during a shift, and over the next days at least one resident
/// cuts their own after talking with a wearer, while someone else who saw it
/// passes. Long: for Validation.
#[test]
fn ordinary_days_spread_the_neckerchief_through_talk() {
    let mut sim = Sim::new(42, ISLAND);
    sim.advance(10 * 1440);
    let events: Vec<&Event> = sim
        .s
        .events
        .iter()
        .filter(|e| e.system == "trend")
        .collect();
    for e in &events {
        eprintln!("day {} {}: {}", e.time / 1440 + 1, e.kind, e.detail);
    }
    // The saved record, which outlives the bounded event log.
    let takes = sim.trend_takes();
    for t in takes {
        eprintln!(
            "{} {:?} from {:?}",
            sim.s.data.people[t.who].name, t.stage, t.from
        );
    }
    assert!(
        takes.iter().any(|t| t.from.is_none() && t.cut().is_some()),
        "nobody cut the first one"
    );
    let took: Vec<&Take> = takes
        .iter()
        .filter(|t| t.from.is_some() && t.cut().is_some())
        .collect();
    assert!(!took.is_empty(), "nobody took it up from a wearer");
    for t in &took {
        // The talk may have rolled out of the bounded log; when it is
        // there, it is an accepted talk with the wearer.
        if let Some(seen) = sim.s.event(t.seen) {
            assert_eq!(
                (seen.system.as_str(), seen.kind.as_str()),
                ("social", "accepted")
            );
        }
    }
    let reach = sim.trend_reach(NECKERCHIEF_TREND);
    let wearing: usize = reach.iter().map(|r| r.wearing).sum();
    let adults: usize = reach.iter().map(|r| r.adults).sum();
    assert!(
        wearing * 2 < adults,
        "not everyone at once: {wearing}/{adults}"
    );
}
