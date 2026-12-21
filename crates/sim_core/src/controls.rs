//! Matched single-change controls for the behavioural failures left after the
//! beer hall, home-room sleep and tourist landings (see
//! `docs/GAME-INTEGRATION-TRIAGE.md`).
//!
//! Each arm starts from the same seed and roster as the unchanged run and
//! changes exactly one input:
//!
//! - `OliCafe` puts Oli Watt back on the café's day shifts as a cook, the
//!   posting they had before the beer hall opened.
//! - `HomeSleep` sends residents to bed in their home room instead of the
//!   room that holds their bed. Both the bedtime offer and its execution read
//!   `home_sleep_room`, so this one switch covers both.
//! - `NoTourists` skips the midnight tourist booking and leaves every other
//!   daily system in place.
//!
//! An arm is read once when a `Sim` is built (`Sim::restore`) and kept on it,
//! so parallel scoring threads and resumed saves see the same arm. The content
//! patch happens in `Sim::initial_state`, before opening bonds are drawn from
//! the roster, exactly as if Oli's authored file had changed.
//!
//! The tests below run the unchanged sim and one arm side by side, day by day,
//! and print the first event where the two runs part. That event is the first
//! divergent step to trace when an arm flips an original assertion.

use super::*;
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Arm {
    #[default]
    Baseline,
    OliCafe,
    HomeSleep,
    NoTourists,
}

thread_local! {
    static ARM: Cell<Arm> = const { Cell::new(Arm::Baseline) };
}

impl Arm {
    /// The arm a sim built on this thread starts in.
    pub(crate) fn current() -> Self {
        ARM.with(Cell::get)
    }

    /// The content edit this arm makes, applied to freshly parsed content.
    pub(crate) fn patch_content(self, data: &mut Content) {
        if self != Arm::OliCafe {
            return;
        }
        let hour = |key: &str| {
            data.hours
                .iter()
                .position(|h| h.key == key)
                .unwrap_or_else(|| panic!("no {key} hour"))
        };
        let hours = [hour("day"), hour("day"), hour("off")];
        let cafe = data
            .rooms
            .iter()
            .position(|r| r.key == "reach-cafe")
            .expect("Reach café");
        let oli = data
            .people
            .iter_mut()
            .find(|p| p.name == "Oli Watt")
            .expect("Oli Watt");
        oli.job = cafe;
        oli.role = "cook".into();
        oli.task = "prepare broth".into();
        oli.hours = hours;
    }
}

/// Run `f` with every sim it builds on this thread in `arm`.
pub(crate) fn with_arm<R>(arm: Arm, f: impl FnOnce() -> R) -> R {
    struct Reset(Arm);
    impl Drop for Reset {
        fn drop(&mut self) {
            ARM.with(|a| a.set(self.0));
        }
    }
    let _reset = Reset(ARM.with(|a| a.replace(arm)));
    f()
}

fn capture_all(sim: &mut Sim) {
    sim.event_capture = Some(events::EventCapture {
        filter: |_| true,
        captured: Vec::new(),
        last: sim.s.stats.events,
    });
}

fn same(a: &Event, b: &Event) -> bool {
    (a.time, a.actor, a.room, a.peer, &a.kind, &a.detail)
        == (b.time, b.actor, b.room, b.peer, &b.kind, &b.detail)
}

fn describe(sim: &Sim, e: &Event) -> String {
    let d = &sim.s.data;
    let who = d.people.get(e.actor).map_or("?", |p| p.name.as_str());
    let room = d.rooms.get(e.room).map_or("?", |r| r.key.as_str());
    format!(
        "minute {} (day {} {:02}:{:02}) {who} [{}/{}] at {room}: {}",
        e.time,
        e.time / 1440,
        e.time % 1440 / 60,
        e.time % 60,
        e.system,
        e.kind,
        e.detail
    )
}

/// Where the two runs first part, as printed lines.
pub(crate) struct Divergence {
    pub day: u64,
    pub lines: Vec<String>,
}

/// Advance the unchanged sim and `arm` together one day at a time, for at
/// most `days`, and stop at the first day whose events differ.
pub(crate) fn first_divergence(arm: Arm, days: u64) -> (Sim, Sim, Option<Divergence>) {
    let mut base = with_arm(Arm::Baseline, || Sim::new(42, VILLAGE));
    let mut test = with_arm(arm, || Sim::new(42, VILLAGE));
    assert_eq!(base.control, Arm::Baseline);
    assert_eq!(test.control, arm);
    capture_all(&mut base);
    capture_all(&mut test);
    for day in 1..=days {
        base.advance(day * 1440);
        test.advance(day * 1440);
        let a = &base.event_capture.as_ref().unwrap().captured;
        let b = &test.event_capture.as_ref().unwrap().captured;
        let Some(at) = (0..a.len().max(b.len()))
            .find(|&k| !matches!((a.get(k), b.get(k)), (Some(x), Some(y)) if same(x, y)))
        else {
            continue;
        };
        let mut lines = vec![format!(
            "{arm:?}: first divergent step after {at} shared events"
        )];
        if let Some(prev) = at.checked_sub(1).and_then(|k| a.get(k)) {
            lines.push(format!("  last shared: {}", describe(&base, prev)));
        }
        for (label, sim, list) in [("baseline", &base, a), ("arm", &test, b)] {
            match list.get(at) {
                Some(e) => lines.push(format!("  {label}: {}", describe(sim, e))),
                None => lines.push(format!("  {label}: no further event that day")),
            }
            // The next few events show what the changed step led to.
            for e in list.iter().skip(at + 1).take(4) {
                lines.push(format!("  {label} then: {}", describe(sim, e)));
            }
        }
        return (base, test, Some(Divergence { day, lines }));
    }
    (base, test, None)
}

/// Every resident whose eating, sleeping or working counts differ between
/// the two runs, as printed lines.
fn count_changes(base: &Sim, test: &Sim) -> Vec<String> {
    let mut lines = vec![];
    for p in base.s.data.people.iter().filter(|p| !p.is_tourist()) {
        let (a, b) = (base.get(p.id), test.get(p.id));
        let n = |agent: &Agent, act: Act| agent.counts.get(&act).copied().unwrap_or(0);
        let pick = |agent: &Agent| [Act::Eat, Act::Sleep, Act::Work].map(|act| n(agent, act));
        if pick(a) != pick(b) {
            lines.push(format!(
                "  {} eat/sleep/work {:?} -> {:?}",
                p.name,
                pick(a),
                pick(b)
            ));
        }
    }
    lines
}

fn report(arm: Arm, days: u64) -> (Sim, Sim, Divergence) {
    let (base, test, found) = first_divergence(arm, days);
    let found =
        found.unwrap_or_else(|| panic!("{arm:?} matched the unchanged run for {days} days"));
    for line in &found.lines {
        println!("{line}");
    }
    println!("{arm:?}: counts changed by day {}:", found.day);
    for line in count_changes(&base, &test) {
        println!("{line}");
    }
    (base, test, found)
}

/// Oli's café posting changes the island on their first shift: the café
/// gains a cook, the beer hall loses its keeper.
#[test]
fn oli_cafe_arm_names_its_first_divergent_step() {
    let (base, test, found) = report(Arm::OliCafe, 2);
    let oli = |sim: &Sim| {
        let d = &sim.s.data;
        let p = d.people.iter().find(|p| p.name == "Oli Watt").unwrap();
        d.rooms[p.job].key.clone()
    };
    assert_eq!(oli(&base), "reach-beer-hall");
    assert_eq!(oli(&test), "reach-cafe");
    assert!(found.day <= 2);
}

/// The old sleeping destination matters only for residents whose bed lies
/// outside their home room; the first bedtime shows it.
#[test]
fn home_sleep_arm_names_its_first_divergent_step() {
    let base = Sim::new(42, VILLAGE);
    let d = &base.s.data;
    let moved = d
        .active_residents()
        .filter(|p| d.bed_location(p.id).is_some_and(|(room, _)| room != p.home))
        .count();
    assert!(moved > 0, "no resident's bed is outside their home room");
    let (_, test, found) = report(Arm::HomeSleep, 2);
    let i = test
        .s
        .data
        .active_residents()
        .find(|p| {
            test.s
                .data
                .bed_location(p.id)
                .is_some_and(|(r, _)| r != p.home)
        })
        .unwrap()
        .id;
    assert_eq!(test.home_sleep_room(i), test.s.data.people[i].home);
    assert!(found.day <= 2);
}

/// Without scheduled visitors the island is the same until the first party
/// would have been booked or landed.
#[test]
fn no_tourists_arm_names_its_first_divergent_step() {
    let (_, test, found) = report(Arm::NoTourists, 12);
    assert!(test.s.tourists.due.is_none(), "a party was booked");
    assert!(found.day <= 12);
}

#[test]
fn three_arms_report_first_divergences() {
    use std::io::{self, Write};

    for (arm, days) in [
        (Arm::OliCafe, 2),
        (Arm::HomeSleep, 2),
        (Arm::NoTourists, 12),
    ] {
        let (_, _, found) = first_divergence(arm, days);
        let found =
            found.unwrap_or_else(|| panic!("{arm:?} matched the unchanged run for {days} days"));
        // Named Validation scenarios use --exact with libtest capture on.
        writeln!(io::stdout().lock(), "{}", found.lines.join("\n")).unwrap();
    }
}

/// The original assertions under each arm. They are as long as the tests they
/// wrap, so they run on request:
/// `cargo test -p sim_core --lib controls:: -- --ignored --nocapture`.
macro_rules! under_arms {
    ($($name:ident: $arm:expr => $test:path;)*) => {$(
        #[test]
        #[ignore = "matched control: as long as the wrapped test"]
        fn $name() {
            with_arm($arm, $test);
        }
    )*};
}

under_arms! {
    roster_with_oli_at_the_cafe: Arm::OliCafe => crate::tests::island_roster;
    roster_with_home_room_sleep: Arm::HomeSleep => crate::tests::island_roster;
    roster_without_tourists: Arm::NoTourists => crate::tests::island_roster;
    invariants_with_oli_at_the_cafe: Arm::OliCafe => crate::invariants::tests::a_week_of_the_island_breaks_no_invariant;
    invariants_with_home_room_sleep: Arm::HomeSleep => crate::invariants::tests::a_week_of_the_island_breaks_no_invariant;
    invariants_without_tourists: Arm::NoTourists => crate::invariants::tests::a_week_of_the_island_breaks_no_invariant;
    visitors_with_oli_at_the_cafe: Arm::OliCafe => crate::tourists::tests::residents_notice_visitors_in_an_ordinary_run;
    visitors_with_home_room_sleep: Arm::HomeSleep => crate::tourists::tests::residents_notice_visitors_in_an_ordinary_run;
}

macro_rules! compare_originals {
    ($($test:path => $cafe:ident, $sleep:ident, $tourists:ident;)*) => {
        under_arms! {
            $(
                $cafe: Arm::OliCafe => $test;
                $sleep: Arm::HomeSleep => $test;
                $tourists: Arm::NoTourists => $test;
            )*
        }
    };
}

compare_originals! {
    crate::supply::tests::a_light_that_runs_out_again_is_asked_for_again =>
        repeat_lamp_with_oli_at_the_cafe, repeat_lamp_with_home_room_sleep, repeat_lamp_without_tourists;
    crate::supply::tests::missed_market_load_changes_a_shift_and_reopens_from_the_same_order =>
        missed_load_with_oli_at_the_cafe, missed_load_with_home_room_sleep, missed_load_without_tourists;
    crate::supply::tests::the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape =>
        cape_lamp_with_oli_at_the_cafe, cape_lamp_with_home_room_sleep, cape_lamp_without_tourists;
    crate::production::tests::a_shortage_at_the_bench_is_asked_for_by_name_and_carried_back_by_hand =>
        bench_shortage_with_oli_at_the_cafe, bench_shortage_with_home_room_sleep, bench_shortage_without_tourists;
    crate::second_trade::tests::an_occupied_bench_or_mended_gear_gets_no_second_hand =>
        second_trade_with_oli_at_the_cafe, second_trade_with_home_room_sleep, second_trade_without_tourists;
    crate::workshop::tests::broken_tool_asks_a_repairer =>
        broken_tool_with_oli_at_the_cafe, broken_tool_with_home_room_sleep, broken_tool_without_tourists;
    crate::surge::tests::jetty_surveys_the_hinge_and_the_crew_reopens_the_crossing_sooner =>
        surge_survey_with_oli_at_the_cafe, surge_survey_with_home_room_sleep, surge_survey_without_tourists;
    crate::surge::tests::spindle_lifts_the_ramp_or_the_fitter_uses_the_shore_jack =>
        surge_lift_with_oli_at_the_cafe, surge_lift_with_home_room_sleep, surge_lift_without_tourists;
    crate::affairs::tests::a_quarrel_keeps_two_apart_until_it_is_made_up =>
        quarrel_with_oli_at_the_cafe, quarrel_with_home_room_sleep, quarrel_without_tourists;
    crate::affairs::tests::temperament_shapes_who_tells_and_who_forgives =>
        temperament_with_oli_at_the_cafe, temperament_with_home_room_sleep, temperament_without_tourists;
}
