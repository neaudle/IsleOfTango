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
