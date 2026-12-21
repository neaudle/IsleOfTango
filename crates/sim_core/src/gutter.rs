//! Rain and leaf debris at the occupied house in Reach.

use super::*;

impl Sim {
    pub fn gutter_room(&self) -> Option<Id> {
        // Older saves embed their original chore catalog.
        self.s
            .data
            .chores
            .iter()
            .any(|chore| chore.kind == "clear-gutter")
            .then(|| {
                self.s
                    .data
                    .rooms
                    .iter()
                    .position(|room| room.key == "reach-kelp")
            })
            .flatten()
    }

    pub(super) fn weather_gutter(&mut self, day: u64) {
        let Some(room) = self.gutter_room() else {
            return;
        };
        let mut wet = false;
        let mut windblown = false;
        for hour in 0..24 {
            let weather = self.weather_at(day * 1440 + hour * 60);
            let rain = weather.precip && weather.celsius > 1;
            wet |= rain;
            windblown |= rain && weather.wind_kmh >= 20;
        }
        let gutter = &mut self.s.upkeep.entry(room).or_default().gutter;
        if gutter.blocked() {
            if wet {
                gutter.wet_days = gutter.wet_days.saturating_add(1).min(2);
                if gutter.wet_days == 2 {
                    // Overflow at the threshold tracks mud onto the floor.
                    self.soil(room, 20, 0);
                }
            }
        } else {
            // The threshold dries once runoff is routed away from the door.
            gutter.wet_days = 0;
            if windblown {
                gutter.debris += 1;
            }
        }
    }

    pub(super) fn notice_gutter(&mut self, i: Id) {
        let person = &self.s.data.people[i];
        let room = person.home;
        let gutter = self.upkeep(room).gutter;
        if !gutter.blocked() || gutter.report.is_some() || self.get(i).room != room {
            return;
        }
        let weather = self.weather();
        if !weather.precip || weather.celsius <= 1 {
            return;
        }
        let report = self.log(
            i,
            "maintenance",
            "gutter reported",
            None,
            format!(
                "{} reported rain spilling over the door at Kelp.",
                person.name
            ),
            Payload::GutterReport,
            vec![],
        );
        self.s.upkeep.entry(room).or_default().gutter.report = Some(report);
    }

    pub(super) fn can_clear_gutter(&self, i: Id, room: Id) -> bool {
        let gutter = self.upkeep(room).gutter;
        self.s.data.people[i].home == room
            && gutter.blocked()
            && gutter.report.is_some()
            && !self.active_residents().any(|person| {
                person.id != i
                    && self.get(person.id).room == room
                    && self
                        .get(person.id)
                        .chore_run
                        .is_some_and(|chore| self.s.data.chores[chore].kind == "clear-gutter")
            })
    }
}

#[test]
fn blocked_gutter_reports_once_and_clears_after_resuming_work() {
    let seed = (0..100)
        .find(|&seed| draw(seed, 8804, 0) % 100 < 34)
        .unwrap();
    let mut sim = Sim::new(seed, ISLAND);
    let room = sim.gutter_room().unwrap();
    let resident = sim.household(room)[0];
    let chore = sim
        .s
        .data
        .chores
        .iter()
        .position(|c| c.kind == "clear-gutter")
        .unwrap();
    assert!(sim.weather().precip);
    sim.notice_gutter(resident);
    assert!(!sim.can_clear_gutter(resident, room));

    sim.s.upkeep.entry(room).or_default().gutter.debris = 2;
    let wet_days: Vec<_> = (0..30)
        .filter(|day| {
            (0..24).any(|hour| {
                let weather = sim.weather_at(day * 1440 + hour * 60);
                weather.precip && weather.celsius > 1
            })
        })
        .take(2)
        .collect();
    let dirt = sim.upkeep(room).dirt;
    sim.weather_gutter(wet_days[0]);
    assert!(!sim.upkeep(room).gutter.damp_entry());
    sim.weather_gutter(wet_days[1]);
    assert!(sim.upkeep(room).gutter.damp_entry());
    assert!(sim.upkeep(room).dirt > dirt);
    sim.notice_gutter(resident);
    assert!(sim.can_clear_gutter(resident, room));
    let report = sim.upkeep(room).gutter.report.unwrap();
    sim.begin_chore(
        resident,
        Plan {
            visit: None,
            packed: None,
            act: Personal,
            to: room,
            peer: None,
            score: 0,
            errand: None,
            chore: Some(chore),
            why: None,
        },
    );
    sim.advance(12);
    assert!(sim.upkeep(room).gutter.blocked());
    let bytes = serde_json::to_vec(&sim.save_view()).unwrap();
    let (state, agents) = serde_json::from_slice(&bytes).unwrap();
    let mut resumed = Sim::restore(state, agents).unwrap();
    let events = resumed.s.stats.events;
    resumed.notice_gutter(resident);
    assert_eq!(resumed.upkeep(room).gutter.report, Some(report));
    assert_eq!(resumed.s.stats.events, events);
    assert_eq!(resumed.upkeep(room), sim.upkeep(room));
    resumed.advance(25);
    assert!(resumed.weather().precip);
    assert!(!resumed.upkeep(room).gutter.blocked());
    assert_eq!(resumed.upkeep(room).gutter.report, None);
}
