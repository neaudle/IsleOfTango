//! One grounded-skiff story, told from the kernel's own event IDs: the fault
//! the witness saw, the conversation in which they told a friend, the report
//! itself, the listener's choice that names the report as its reason, and the
//! repair that cites it. Nothing is matched by name, time or place.
use sim_core::{Act, Content, Event, Payload};

/// The steps of the story in the order they happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Fault,
    Talk,
    Report,
    Choice,
    Begun,
    Mended,
}

impl Step {
    pub(crate) const ALL: [Step; 6] = [
        Step::Fault,
        Step::Talk,
        Step::Report,
        Step::Choice,
        Step::Begun,
        Step::Mended,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Step::Fault => "Fault",
            Step::Talk => "Talk",
            Step::Report => "Report",
            Step::Choice => "Choice",
            Step::Begun => "Repair",
            Step::Mended => "Mended",
        }
    }

    fn missing(self) -> &'static str {
        match self {
            Step::Fault => "The fault is older than anything kept for this story.",
            Step::Talk => "The conversation is older than anything kept for this story.",
            Step::Report => "The report is no longer in the recent log.",
            Step::Choice => "No one has chosen to act on the report yet.",
            Step::Begun => "No repair has started yet.",
            Step::Mended => "The skiff has not been mended yet.",
        }
    }
}

/// The report event's own links: the fault it describes and the conversation
/// in which it was told.
fn links(report: &Event) -> Option<(u64, u64)> {
    match report.payload {
        Payload::HarborAccount {
            incident,
            conversation,
            ..
        } => Some((incident, conversation)),
        _ => None,
    }
}

/// Whether `e` belongs to the story of `report`, given the report event if it
/// is known. The report's parents are the fault and conversation; the choice,
/// the start of the repair and the mend all name the report as a parent.
fn belongs(e: &Event, report: u64, known: Option<&Event>) -> bool {
    e.id == report
        || known
            .and_then(links)
            .is_some_and(|(fault, talk)| e.id == fault || e.id == talk)
        || (e.parents.contains(&report)
            && (matches!(&e.payload, Payload::Decision(plan) if plan.act == Act::MendBoat)
                || (e.system == "vessel" && matches!(e.kind.as_str(), "repair begun" | "mend"))))
}

/// Add any events of this story found in `events` to `kept`, oldest first.
/// The kept copy outlives the 384-row recent log the frame carries.
pub(crate) fn remember(kept: &mut Vec<Event>, events: &[Event], report: u64) {
    let mut known = kept.iter().find(|e| e.id == report).cloned();
    if known.is_none() {
        known = events.iter().find(|e| e.id == report).cloned();
    }
    for e in events {
        if belongs(e, report, known.as_ref()) && !kept.iter().any(|old| old.id == e.id) {
            kept.push(e.clone());
        }
    }
    kept.sort_by_key(|e| e.id);
}

/// The event for one step of the story, if it is known.
pub(crate) fn find(story: &[Event], report: u64, step: Step) -> Option<&Event> {
    let told = story.iter().find(|e| e.id == report);
    let (fault, talk) = told.and_then(links).unzip();
    let cites = |e: &&Event| e.parents.contains(&report);
    match step {
        Step::Fault => story.iter().find(|e| Some(e.id) == fault),
        Step::Talk => story.iter().find(|e| Some(e.id) == talk),
        Step::Report => told,
        Step::Choice => story
            .iter()
            .filter(cites)
            .find(|e| matches!(&e.payload, Payload::Decision(plan) if plan.act == Act::MendBoat)),
        Step::Begun => story
            .iter()
            .filter(cites)
            .find(|e| e.system == "vessel" && e.kind == "repair begun"),
        Step::Mended => story
            .iter()
            .filter(cites)
            .find(|e| e.system == "vessel" && e.kind == "mend"),
    }
}

/// One step as a plain sentence, or why it is not shown.
pub(crate) fn line(d: &Content, story: &[Event], report: u64, step: Step) -> String {
    let Some(e) = find(story, report, step) else {
        return step.missing().into();
    };
    let name = |i: usize| d.people.get(i).map_or("Someone", |p| p.name.as_str());
    let room = |r: usize| d.rooms.get(r).map_or("somewhere", |r| r.name.as_str());
    let witness = find(story, report, Step::Report).map(|r| name(r.actor));
    match step {
        Step::Fault => format!("{} saw it happen: {}.", name(e.actor), e.detail),
        Step::Talk => match e.peer {
            Some(j) => format!(
                "{} and {} got talking at {}.",
                name(e.actor),
                name(j),
                room(e.room)
            ),
            None => format!("{} got talking at {}.", name(e.actor), room(e.room)),
        },
        Step::Report => format!("{}.", e.detail),
        Step::Choice => {
            let to = match &e.payload {
                Payload::Decision(plan) => room(plan.to),
                _ => room(e.room),
            };
            match witness {
                Some(w) => format!(
                    "{} chose to go and mend the skiff at {to}, because {w} had told them.",
                    name(e.actor)
                ),
                None => format!("{} chose to go and mend the skiff at {to}.", name(e.actor)),
            }
        }
        Step::Begun | Step::Mended => format!("{}.", e.detail),
    }
}

/// The report event a selected log event belongs to, if it is part of a
/// harbor story: the report itself, or an event that cites a report.
pub(crate) fn report_of(e: &Event, events: &[Event]) -> Option<u64> {
    if links(e).is_some() {
        return Some(e.id);
    }
    if let Some(report) = e
        .parents
        .iter()
        .find(|&&p| events.iter().any(|r| r.id == p && links(r).is_some()))
    {
        return Some(*report);
    }
    // The fault or conversation: find the newest report that cites it.
    events
        .iter()
        .find(|r| links(r).is_some_and(|(fault, talk)| fault == e.id || talk == e.id))
        .map(|r| r.id)
}

#[test]
fn seed_13_harbor_story_runs_from_the_report_to_the_repair_and_back_to_the_fault() {
    // The grounded-skiff report the kernel test tells (harbor_news.rs). Boat
    // assists and harbor crews clear most breakdowns before anyone tells a
    // friend, so stage the report, then keep following the same IDs until
    // the listener mends the skiff.
    let mut base = sim_core::Sim::new(13, sim_core::VILLAGE);
    base.advance(1440 + 9 * 60);
    let (state, agents) = base.snapshot();
    let told = (0..24).find_map(|nth| {
        let mut sim = sim_core::Sim::restore(state.clone(), agents.clone()).unwrap();
        sim.stage_harbor_account(nth)?;
        let mut kept = vec![];
        let mut report = None;
        let deadline = sim.state().clock.now + 1440;
        let mut circles = crate::bridge::CircleCache::default();
        while sim.state().clock.now < deadline {
            // Read the frame as the preview does, so the fault must reach the
            // story through the frame's own events, not the full history.
            let frame = crate::bridge::Frame::read_cached(&sim, 0, &mut circles);
            if report.is_none() {
                report = frame
                    .events
                    .iter()
                    .find(|e| links(e).is_some())
                    .map(|e| e.id);
            }
            let Some(report) = report else { return None };
            remember(&mut kept, &frame.events, report);
            if find(&kept, report, Step::Mended).is_some() {
                return Some((sim, kept, report));
            }
            let now = sim.state().clock.now;
            sim.advance(now + 15);
        }
        None
    });
    let (sim, kept, report) = told.expect("no staged report was told and mended within a day");
    let d = &sim.state().data;
    let told = find(&kept, report, Step::Report).unwrap();
    let (fault, talk) = links(told).unwrap();
    // Every step is the exact recorded event, joined by ID.
    assert_eq!(find(&kept, report, Step::Fault).unwrap().id, fault);
    assert_eq!(find(&kept, report, Step::Talk).unwrap().id, talk);
    let choice = find(&kept, report, Step::Choice).unwrap();
    assert_eq!(Some(choice.actor), told.peer);
    for step in [Step::Choice, Step::Begun, Step::Mended] {
        assert!(find(&kept, report, step).unwrap().parents.contains(&report));
    }
    // From any step, the story leads back to the same report.
    for step in Step::ALL {
        assert_eq!(
            report_of(find(&kept, report, step).unwrap(), &kept),
            Some(report),
            "{step:?}"
        );
    }
    let lines: Vec<_> = Step::ALL
        .iter()
        .map(|&s| format!("{}: {}", s.label(), line(d, &kept, report, s)))
        .collect();
    let witness = &d.people[told.actor].name;
    let listener = &d.people[told.peer.unwrap()].name;
    assert!(lines[0].starts_with(&format!("Fault: {witness} saw it happen")));
    assert!(lines[2].contains(&format!("{witness} told {listener}")));
    assert!(lines[3].contains(&format!("{listener} chose to go and mend")));
    assert!(lines[3].contains(&format!("because {witness} had told them")));
    assert!(lines[5].contains(&format!("{listener} put ")), "{lines:?}");
    eprintln!("{}", lines.join("\n"));
}
