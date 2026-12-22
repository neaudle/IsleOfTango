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

/// Run the staged report through the listener's normal choices and repair.
pub(crate) fn mended_scene() -> Option<(sim_core::Sim, u64)> {
    let (mut sim, report) = sim_core::Sim::harbor_news_scene();
    let deadline = sim.state().clock.now + 1440;
    while sim.state().clock.now < deadline {
        let now = sim.state().clock.now;
        sim.advance(now + 1);
        if sim
            .state()
            .events
            .iter()
            .rev()
            .take_while(|e| e.time >= now)
            .any(|e| e.system == "vessel" && e.kind == "mend" && e.parents.contains(&report))
        {
            return Some((sim, report));
        }
    }
    None
}

/// Keep the report and exact steps behind the latest mend in the frame.
pub(crate) fn keep_recent_mend(events: &mut Vec<Event>, log: &std::collections::VecDeque<Event>) {
    let Some(report) = events
        .iter()
        .filter(|e| e.system == "vessel" && e.kind == "mend" && !e.parents.is_empty())
        .flat_map(|e| &e.parents)
        .find_map(|id| log.iter().rev().find(|e| e.id == *id && links(e).is_some()))
    else {
        return;
    };
    let Some((fault, talk)) = links(report) else {
        return;
    };
    let first = fault.min(talk).min(report.id);
    for e in log.iter().rev().take_while(|e| e.id >= first) {
        if belongs(e, report.id, Some(report)) && !events.iter().any(|old| old.id == e.id) {
            events.push(e.clone());
        }
    }
}

#[test]
fn harbor_news_scene_runs_from_the_report_to_the_repair_and_back_to_the_fault() {
    let (sim, report) = mended_scene().expect("the told report was not mended within a day");
    let frame =
        crate::bridge::Frame::read_cached(&sim, 0, &mut crate::bridge::FrameCache::default());
    let mut view = crate::View::default();
    let inspected = crate::observer::open_mended_harbor_news(&mut view, &frame).unwrap();
    assert_eq!(view.event, Some(report));
    view.visit_event(inspected);
    let kept = &view.story_events;
    let d = &sim.state().data;
    let told = find(kept, report, Step::Report).unwrap();
    let (fault, talk) = links(told).unwrap();
    assert_eq!(view.event, Some(fault));
    assert_eq!(view.event_back.last(), Some(&report));
    // Every step is the exact recorded event, joined by ID.
    assert_eq!(find(kept, report, Step::Fault).unwrap().id, fault);
    assert_eq!(find(kept, report, Step::Talk).unwrap().id, talk);
    let choice = find(kept, report, Step::Choice).unwrap();
    assert_eq!(Some(choice.actor), told.peer);
    for step in [Step::Choice, Step::Begun, Step::Mended] {
        assert!(find(kept, report, step).unwrap().parents.contains(&report));
    }
    // From any step, the story leads back to the same report.
    for step in Step::ALL {
        assert_eq!(
            report_of(find(kept, report, step).unwrap(), kept),
            Some(report),
            "{step:?}"
        );
    }
    let lines: Vec<_> = Step::ALL
        .iter()
        .map(|&s| format!("{}: {}", s.label(), line(d, kept, report, s)))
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

#[test]
fn ordinary_harbor_news_reaches_the_observer_after_a_listener_mends() {
    for seed in 42..50 {
        let mut sim = sim_core::Sim::new(seed, sim_core::ISLAND);
        let start = sim.state().clock.now;
        let mut cache = crate::bridge::FrameCache::default();
        for minute in (start + 10..=start + 4 * 1440).step_by(10) {
            sim.advance(minute);
            if !sim
                .state()
                .events
                .iter()
                .rev()
                .take_while(|e| e.time >= minute - 10)
                .any(|e| e.system == "vessel" && e.kind == "mend" && !e.parents.is_empty())
            {
                continue;
            }
            let frame = crate::bridge::Frame::read_cached(&sim, 0, &mut cache);
            let mut view = crate::View::default();
            if crate::observer::open_mended_harbor_news(&mut view, &frame).is_none() {
                continue;
            }
            let report = view.event.unwrap();
            let told = find(&view.story_events, report, Step::Report).unwrap();
            let mend = find(&view.story_events, report, Step::Mended).unwrap();
            assert_eq!(Some(mend.actor), told.peer);
            eprintln!("Ordinary harbor story on seed {seed}, minute {minute}, report {report}");
            return;
        }
    }
    panic!("No ordinary harbor story reached News within four days on seeds 42–49");
}
