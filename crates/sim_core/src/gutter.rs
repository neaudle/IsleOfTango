//! Rain and leaf debris at the occupied house in Reach.

use super::*;

// A ladder needs firm footing at the door before anyone can reach the gutter.
const GUTTER_LADDER_SNOW_CM: f64 = 4.5;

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
        let rain = weather.precip && weather.celsius > 1;
        if !rain && !self.gutter_ladder_snowed_in(room) {
            return;
        }
        let detail = if rain {
            "reported rain spilling over the door at Kelp"
        } else {
            "noticed the blocked gutter at Kelp while snow covered the doorstep"
        };
        let report = self.log(
            i,
            "maintenance",
            "gutter reported",
            None,
            format!("{} {detail}.", person.name),
            Payload::GutterReport,
            vec![],
        );
        self.s.upkeep.entry(room).or_default().gutter.report = Some(report);
    }

    /// Waiting gutter work at this resident's home during deep snow.
    pub fn gutter_waiting_for_thaw(&self, i: Id) -> bool {
        let home = self.s.data.people[i].home;
        let gutter = self.upkeep(home).gutter;
        gutter.blocked() && gutter.report.is_some() && self.gutter_ladder_snowed_in(home)
    }

    pub(super) fn gutter_ladder_snowed_in(&self, room: Id) -> bool {
        self.snow_cm(self.s.data.rooms[room].z) >= GUTTER_LADDER_SNOW_CM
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
            && !self.gutter_ladder_snowed_in(room)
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

#[test]
fn deep_snow_defers_the_ordinary_kelp_gutter_chore() {
    let mut sim = Sim::new(26, ISLAND);
    let room = sim.gutter_room().unwrap();
    // The chore window is an ordinary weekday evening, so the household
    // member who clears the gutter is one whose shift is over by then (the
    // beer hall keeper works evenings and has no chore hour at seven).
    sim.s.clock.now = 1440 + 19 * 60;
    let resident = sim
        .household(room)
        .into_iter()
        .find(|&i| sim.leisure_hour(i).is_some_and(|h| h <= 19 * 60))
        .expect("someone at home has the evening free");
    sim.edit(resident).room = room;
    sim.edit(resident).hunger = 0;
    sim.edit(resident).fatigue = 0;
    let chore = sim
        .s
        .data
        .chores
        .iter()
        .position(|c| c.kind == "clear-gutter")
        .unwrap();
    sim.s.upkeep.entry(room).or_default().gutter.debris = 2;

    // Both arms use the same chore window and the same household. Only
    // the weather seed differs, and neither arm injects snow.
    sim.s.clock.now = 1440 + 19 * 60;
    sim.notice_gutter(resident);
    assert!(sim.gutter_waiting_for_thaw(resident));
    assert!(
        !sim.chore_offers(resident)
            .iter()
            .any(|offer| offer.chore == chore)
    );
    assert!(sim.upkeep(room).gutter.blocked());

    sim.s.seed = 0;
    let thin_snow = sim.snow_cm(sim.s.data.rooms[room].z);
    assert!(thin_snow > 0.0 && thin_snow < GUTTER_LADDER_SNOW_CM);
    assert!(!sim.gutter_waiting_for_thaw(resident));
    assert!(
        sim.chore_offers(resident)
            .iter()
            .any(|offer| offer.chore == chore)
    );
}
