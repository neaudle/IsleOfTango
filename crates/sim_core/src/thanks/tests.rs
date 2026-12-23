use super::*;
use crate::boat_assist::find_resident;

/// Run the staged boat rescue until the helper has mended Tess's skiff at
/// sea and the thanks is on record. The breakdown is staged; the rescue,
/// the record and everything after it come from the ordinary sim.
fn rescued() -> (Sim, Thanks) {
    let mut sim = Sim::boat_assist_scene(false);
    let start = sim.s.clock.now;
    for minute in start..start + 1440 {
        sim.advance(minute);
        if let Some(t) = sim.thanks().first() {
            return (sim.clone_via_save(), t.clone());
        }
    }
    panic!("the harbor hand never mended Tess's boat");
}

impl Sim {
    fn clone_via_save(&self) -> Sim {
        let (state, agents) = self.snapshot();
        Sim::restore(state, agents).expect("a saved rescue restores")
    }
}

/// An evening bonfire called for this rescue's helper. Any event can carry
/// its actor's last cause as a parent, so the peer and wording say which
/// invitation was the thanks.
fn thanks_invitation(e: &Event, t: &Thanks) -> bool {
    e.system == "potluck"
        && e.kind == "invited"
        && e.peer == Some(t.helper)
        && e.parents.contains(&t.act)
        && e.detail.contains(" to thank ")
}

#[test]
fn a_mended_boat_is_owed_thanks_once_and_survives_a_save() {
    let (mut sim, t) = rescued();
    assert_eq!(t.rescue, Rescue::Boat);
    assert_eq!(t.rescued, find_resident(&sim.s, "Tess Pike"));
    assert_eq!(t.witnesses.first(), Some(&t.rescued));
    assert_eq!(t.stage, ThanksStage::Owed);
    let act = sim.s.event(t.act).expect("the mend is in the log");
    assert_eq!(
        (act.system.as_str(), act.kind.as_str()),
        ("boat-assist", "repaired")
    );
    // The responder is chosen by the sim, so credit whoever did the mend.
    assert_ne!(t.helper, t.rescued);
    assert_eq!(act.actor, t.helper);
    assert_eq!(act.peer, Some(t.rescued));
    assert_eq!(act.room, t.place);

    // The same mend never makes a second record, before or after a reload.
    sim.owe_thanks(Rescue::Boat, t.helper, t.rescued, t.place, t.act);
    let mut sim = sim.clone_via_save();
    sim.owe_thanks(Rescue::Boat, t.helper, t.rescued, t.place, t.act);
    assert_eq!(sim.thanks().len(), 1);
    assert_eq!(sim.thanks()[0], t);
}

/// The same island from the moment of the mend, with and without the
/// thanks it earned. Only the arm that keeps it may call a bonfire for the
/// helper, at most once, and whatever comes of it is told from the rescue.
#[test]
fn only_a_recorded_rescue_calls_a_bonfire_for_its_helper() {
    let (sim, t) = rescued();
    let mut with = sim.clone_via_save();
    let mut without = sim.clone_via_save();
    without.s.thanks.rescues.clear();
    let end = sim.s.clock.now + (WAIT_DAYS + 1) * 1440;
    let mut steps = vec![];
    let mut invited = 0;
    let mut last = sim.s.stats.events;
    let mut control_last = last;
    for minute in sim.s.clock.now..end {
        with.advance(minute);
        without.advance(minute);
        let fresh: Vec<_> = with
            .s
            .events
            .iter()
            .rev()
            .take_while(|e| e.id > last)
            .cloned()
            .collect();
        for e in fresh.iter().rev() {
            if e.system == "thanks" {
                steps.push(e.clone());
            }
            if thanks_invitation(e, &t) {
                invited += 1;
            }
        }
        last = with.s.stats.events;
        // Save and resume halfway: nothing is told twice after a reload.
        if minute == sim.s.clock.now + 2 * 1440 {
            with = with.clone_via_save();
        }
        assert!(
            !without
                .s
                .events
                .iter()
                .rev()
                .take_while(|e| e.id > control_last)
                .any(
                    |e| e.system == "thanks" || e.system == "potluck" && e.parents.contains(&t.act)
                ),
            "no bonfire names a rescue nobody recorded"
        );
        control_last = without.s.stats.events;
    }
    let record = &with.thanks()[0];
    eprintln!(
        "thanks for #{}: {:?}; {}",
        t.act,
        record.stage,
        steps
            .iter()
            .map(|e| e.detail.as_str())
            .collect::<Vec<_>>()
            .join(" / ")
    );
    assert!(invited <= 1, "one bonfire per rescue");
    assert!(steps.len() <= 1, "one outcome per rescue");
    match record.stage {
        ThanksStage::Owed => panic!("the thanks neither happened nor lapsed in {WAIT_DAYS} days"),
        ThanksStage::Invited { .. } => panic!("a bonfire was left without an outcome"),
        ThanksStage::Honored { host, event } => {
            assert_eq!(invited, 1);
            let cup = &steps[0];
            assert_eq!(
                (cup.id, cup.kind.as_str(), cup.actor),
                (event, "raised a cup", host)
            );
            assert!(cup.parents.contains(&t.act));
            assert!(t.witnesses.contains(&host));
            // The cup is what the host's bond with the helper last turned on,
            // unless a later meeting between them has already moved it on.
            assert!(with.get(host).bonds[&t.helper].trust >= TRUST);
        }
        ThanksStage::Missed { event, .. } => {
            assert_eq!(invited, 1);
            assert_eq!((steps[0].id, steps[0].kind.as_str()), (event, "missed"));
        }
        ThanksStage::Lapsed { event } => {
            assert_eq!(invited, 0);
            assert_eq!((steps[0].id, steps[0].kind.as_str()), (event, "lapsed"));
        }
    }
}

#[test]
fn a_rescue_nobody_can_host_for_lapses_once() {
    let mut sim = Sim::new(42, VILLAGE);
    let now = sim.s.clock.now;
    let (helper, rescued) = (0, 1);
    sim.s.thanks.rescues.push(Thanks {
        act: 1,
        rescue: Rescue::Swimmer,
        helper,
        rescued,
        place: sim.get(rescued).room,
        at: now,
        witnesses: vec![rescued],
        stage: ThanksStage::Owed,
    });
    // Not yet: the rescue is fresh.
    sim.lapse_thanks();
    assert!(sim.thanks_waiting());
    // Five days on, nobody has hosted. Only the check moves the clock here.
    sim.s.clock.now = now + WAIT_DAYS * 1440;
    sim.lapse_thanks();
    sim.lapse_thanks();
    let ThanksStage::Lapsed { event } = sim.thanks()[0].stage else {
        panic!("the thanks should have lapsed");
    };
    let lapsed: Vec<_> = sim
        .s
        .events
        .iter()
        .filter(|e| e.system == "thanks")
        .collect();
    assert_eq!(lapsed.len(), 1);
    assert_eq!(lapsed[0].id, event);
    assert!(lapsed[0].detail.contains(&sim.s.data.people[helper].name));
    assert!(!sim.thanks_waiting());
}
