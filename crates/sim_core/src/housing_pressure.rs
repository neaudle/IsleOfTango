//! Evidence from ordinary sleep decisions for future housing commissions.

use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct BedShortage {
    home: Id,
    last_night: u64,
    persistent: bool,
}

// Sleep before and after midnight belongs to the same night.
fn night(minute: Minute) -> u64 {
    minute / 1440 + u64::from(minute % 1440 >= 720)
}

impl State {
    pub(super) fn validate_bed_shortages(&self) -> Result<(), String> {
        if self.bed_shortages.iter().any(|(&i, shortage)| {
            i >= self.data.people.len()
                || shortage.home >= self.data.rooms.len()
                || shortage.last_night > night(self.clock.now)
        }) {
            return Err("invalid bed shortage record".into());
        }
        Ok(())
    }
}

impl Sim {
    fn missing_home_bed(&self, i: Id) -> Option<Id> {
        let p = self.active_resident(i)?;
        let d = &self.s.data;
        let home = &d.rooms[p.home];
        (p.machine.is_none()
            && !p.is_tourist()
            && !home.outdoor
            && home.rule() == Entry::Household
            && d.bed_location(i).is_none())
        .then_some(p.home)
    }

    /// Recent pressure at the resident's current home, confirmed by sleep on
    /// consecutive nights. A move or an available bed invalidates it immediately.
    pub fn sustained_bed_shortage(&self, i: Id) -> Option<Id> {
        let home = self.missing_home_bed(i)?;
        self.s
            .bed_shortages
            .get(&i)
            .filter(|s| {
                s.home == home && s.persistent && night(self.s.clock.now) - s.last_night <= 1
            })
            .map(|_| home)
    }

    pub(super) fn note_bed_shortage(&mut self, i: Id) {
        let Some(home) = self.missing_home_bed(i) else {
            self.s.bed_shortages.remove(&i);
            return;
        };
        let d = &self.s.data;
        if self.get(i).room != home {
            return;
        }
        let last_night = night(self.s.clock.now);
        let previous = self.s.bed_shortages.get(&i).filter(|s| s.home == home);
        if previous.is_some_and(|s| s.last_night == last_night) {
            return;
        }
        let consecutive = previous.is_some_and(|s| s.last_night + 1 == last_night);
        let newly_persistent = consecutive && previous.is_some_and(|s| !s.persistent);
        self.s.bed_shortages.insert(
            i,
            BedShortage {
                home,
                last_night,
                persistent: consecutive,
            },
        );
        if newly_persistent {
            let detail = format!(
                "{} went to sleep without an assigned bed at {} for a second night in a row.",
                d.people[i].name, d.rooms[home].name
            );
            self.log(
                i,
                "housing",
                "bed shortage",
                None,
                detail,
                Payload::Activity {
                    act: Sleep,
                    object: None,
                    hobby: None,
                    precip: self.weather().precip,
                },
                vec![],
            );
        }
    }
}
