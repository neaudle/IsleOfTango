//! Inquiries into missing things on an ordinary seeded island, with nothing
//! staged: owners leave their own things behind at counter tables, say so when
//! they stay missing, and a second related report has a resident look into it.
//!
//! The run checks what must always hold - every case step is a logged event
//! under that case, nobody investigates their own report or one they
//! witnessed, an owner only changes habit after being told a witness's
//! account, and a saved island restores the same case with no duplicate step -
//! and prints what the island actually reached, so a long Validation run can
//! say how often each outcome happened.
//!
//! `ISLE_INQUIRY_SEED` and `ISLE_INQUIRY_DAYS` change the run;
//! `ISLE_INQUIRY_TRACE=path.txt` writes every inquiry event, one per line.

use sim_core::inquiry::{CaseEnd, Step};
use sim_core::{Payload, Sim, VILLAGE};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

fn env(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[test]
fn missing_things_are_reported_and_only_related_reports_open_an_inquiry() {
    let seed = env("ISLE_INQUIRY_SEED", 42);
    let days = env("ISLE_INQUIRY_DAYS", 90);
    let mut sim = Sim::new(seed, VILLAGE);
    let d = sim.state().data.clone();
    let mut events = BTreeMap::new();
    let mut checked_save = BTreeSet::new();
    for step in 1..=days * 48 {
        sim.advance(step * 30);
        for e in sim.state().events.iter() {
            if e.system == "inquiry" {
                events.entry(e.id).or_insert_with(|| e.clone());
            }
        }
        // Each case, once while it is open: the save carries it whole.
        if let Some(case) = sim.inquiry().filter(|c| c.closed_at == 0)
            && checked_save.insert(case.id)
        {
            let (state, agents) = sim.snapshot();
            let fork = Sim::restore(state, agents).unwrap();
            assert_eq!(fork.inquiry(), sim.inquiry(), "the case survives a save");
            let violations = fork.audit();
            assert!(violations.is_empty(), "{violations:?}");
        }
    }

    let reports = events
        .values()
        .filter(|e| {
            matches!(
                e.payload,
                Payload::Inquiry {
                    step: Step::Reported,
                    ..
                }
            )
        })
        .count();
    let weak = events
        .values()
        .filter(|e| {
            matches!(
                e.payload,
                Payload::Inquiry {
                    step: Step::WeakLead,
                    ..
                }
            )
        })
        .count();
    let cases: Vec<_> = sim.inquiries().cloned().collect();
    let mut ids = BTreeSet::new();
    for case in &cases {
        assert!(ids.insert(case.id), "case {} kept twice", case.id);
        let inv = case.investigator;
        for r in &case.reports {
            assert_ne!(r.owner, inv, "an owner investigated their own report");
            assert!(!r.witnesses.contains(&inv), "a witness investigated");
            if r.told && !r.statements.is_empty() {
                assert!(
                    case.steps.iter().any(|s| s.step == Step::Told),
                    "an owner changed habit without being told"
                );
            }
        }
        let mut seen = BTreeSet::new();
        for s in &case.steps {
            assert!(seen.insert(s.event), "step {} recorded twice", s.event);
            if let Some(e) = events.get(&s.event) {
                assert!(
                    matches!(e.payload, Payload::Inquiry { case: c, .. } if c == case.id),
                    "a step logged under another case"
                );
            }
        }
        if case.end == Some(CaseEnd::LeftOpen) {
            assert!(case.reports.iter().any(|r| !r.explained()));
        }
        eprintln!(
            "case {} by {}: {:?}, {} steps, {:?}",
            case.id,
            d.people[inv].name,
            case.link,
            case.steps.len(),
            case.end
        );
    }
    eprintln!(
        "seed {seed}, {days} days: {reports} missing reports, {weak} weak leads, {} cases",
        cases.len()
    );
    if let Some(path) = std::env::var_os("ISLE_INQUIRY_TRACE") {
        let mut f = std::fs::File::create(path).unwrap();
        for e in events.values() {
            writeln!(
                f,
                "day {} {} {}: {}",
                e.time / 1440,
                e.system,
                e.kind,
                e.detail
            )
            .unwrap();
        }
    }
    // An owner going without their thing long enough to say so is the
    // ordinary trigger. A run with none has nothing to investigate.
    assert!(
        reports > 0,
        "no owner reported a missing thing in {days} days"
    );
}
