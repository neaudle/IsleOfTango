//! The wash-house outflow has its own branch and a service hatch at the landing.
use super::*;

mod repair;

pub(super) const PART: &str = "wash-outflow-insert";
pub(super) const SPARES: &str = "kitt-outflow-spares";
const HATCH: &str = "kitt-outflow-hatch";
const ROOM: &str = "kitt-wash-house";
const DRAIN: Minute = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Phase {
    #[default]
    Ready,
    Due {
        at: Minute,
        storm: bool,
    },
    Blocked,
    Carrying {
        fitter: Id,
        part: u32,
    },
    Clearing {
        fitter: Id,
        part: u32,
        since: Minute,
    },
    Draining {
        fitter: Id,
    },
    Restored,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Branch {
    phase: Phase,
    loads: u8,
    wear: u8,
    drain_at: Option<Minute>,
    disabled: bool,
    outage: u64,
    event: u64,
    redirected: Vec<Id>,
}

impl Branch {
    pub fn room_available(&self, key: &str) -> bool {
        key != ROOM
            || matches!(
                self.phase,
                Phase::Ready | Phase::Due { .. } | Phase::Restored
            )
    }

    pub fn repair_activity(&self, person: Id) -> Option<&'static str> {
        match self.phase {
            Phase::Carrying { fitter, .. } if fitter == person => {
                Some("carrying a spare insert to the wash-house hatch")
            }
            Phase::Clearing { fitter, .. } if fitter == person => {
                Some("clearing the wash-house outflow")
            }
            _ => None,
        }
    }

    pub(super) fn valid(&self, s: &State) -> bool {
        let active = |i: Id| s.data.people.get(i).is_some_and(Person::is_active);
        let part_exists = |part| {
            s.things
                .iter()
                .any(|t| t.serial == part && t.item == s.data.item_id(PART) && t.item.is_some())
        };
        self.loads <= wash_house::TUBS as u8
            && self.wear <= 3
            && self.redirected.iter().copied().all(active)
            && self.drain_at.is_none_or(|at| at > s.clock.now)
            && match self.phase {
                Phase::Ready | Phase::Restored => self.drain_at.is_some() == (self.loads > 0),
                Phase::Due { at, .. } => at > s.clock.now && self.loads > 0,
                Phase::Blocked => self.loads > 0 && self.drain_at.is_none(),
                Phase::Carrying { fitter, part } | Phase::Clearing { fitter, part, .. } => {
                    active(fitter) && part_exists(part) && self.loads > 0 && self.drain_at.is_none()
                }
                Phase::Draining { fitter } => {
                    active(fitter) && self.loads > 0 && self.drain_at.is_some()
                }
            }
    }
}

impl Sim {
    /// Control arm for a matched run. An existing closure still has to be repaired.
    pub fn suppress_wastewater_faults(&mut self) {
        let branch = &mut self.s.wastewater;
        branch.disabled = true;
        if matches!(branch.phase, Phase::Due { .. }) {
            branch.phase = Phase::Ready;
        }
    }

    pub(crate) fn wastewater_room_open(&self, room: Id) -> bool {
        self.s
            .data
            .rooms
            .get(room)
            .is_none_or(|r| self.s.wastewater.room_available(&r.key))
    }

    pub(super) fn wash_discharge(&mut self) {
        // Embedded content in older saves can lack the branch's service hatch.
        if self.s.data.item_id(PART).is_none()
            || !self.s.data.containers.iter().any(|c| c.key == HATCH)
        {
            return;
        }
        let now = self.s.clock.now;
        let severe_gale = self
            .spell()
            .is_some_and(|s| s.kind == storms::SpellKind::Gale && s.severity == 3);
        let branch = &mut self.s.wastewater;
        let busy = branch.loads > 0;
        branch.loads = (branch.loads + 1).min(wash_house::TUBS as u8);
        branch.drain_at.get_or_insert(now + DRAIN);
        if branch.disabled || branch.phase != Phase::Ready {
            return;
        }
        branch.wear += 1;
        // Only a severe gale meeting an already busy branch causes storm backup.
        // Otherwise ordinary use eventually wears out the insert.
        let storm = severe_gale && busy;
        let wear_limit = 2 + (draw(self.s.seed, 8910, 0) % 2) as u8;
        if storm || branch.wear >= wear_limit {
            branch.phase = Phase::Due { at: now + 1, storm };
        }
    }

    pub(super) fn wastewater_deadline(&self) -> Minute {
        let branch = &self.s.wastewater;
        let due = match branch.phase {
            Phase::Due { at, .. } => at,
            _ => Minute::MAX,
        };
        due.min(branch.drain_at.unwrap_or(Minute::MAX))
    }

    pub(super) fn settle_wastewater(&mut self) {
        let now = self.s.clock.now;
        if let Phase::Due { at, storm } = self.s.wastewater.phase
            && at == now
        {
            self.close_wash_house(storm);
        }
        let branch = &mut self.s.wastewater;
        if branch.drain_at != Some(now) {
            return;
        }
        branch.loads -= 1;
        branch.drain_at = (branch.loads > 0).then_some(now + DRAIN);
        if let Phase::Draining { fitter } = branch.phase
            && branch.loads == 0
        {
            branch.phase = Phase::Restored;
            self.wastewater_news(
                fitter,
                "reopened",
                "The outflow has cleared. Kittiwake Wash house has reopened.".into(),
            );
        }
    }

    fn close_wash_house(&mut self, storm: bool) {
        let Some((room, keeper)) = self.wash_house_room().zip(self.copper_keeper()) else {
            self.s.wastewater.phase = Phase::Restored;
            return;
        };
        let branch = &mut self.s.wastewater;
        branch.phase = Phase::Blocked;
        branch.drain_at = None;
        let cause = if storm {
            "A heavy storm backed up the outflow."
        } else {
            "A worn insert blocked the outflow."
        };
        self.wastewater_news(
            keeper,
            "closed",
            format!("{cause} Kittiwake Wash house is closed. The boatshed crew will check the hatch at the landing."),
        );
        self.s.wastewater.outage = self.s.wastewater.event;

        // A walker already crossing this doorstep turns around before entry.
        // Other trips to the tubs are redirected at their next decision.
        for i in 0..self.agents.len() {
            let a = self.get(i);
            if a.end > self.s.clock.now && a.act == Travel && a.target == room {
                self.reserved[room] -= 1;
                self.wash_turnaway(i);
            } else if a.room == room && a.act != Travel && a.end > self.s.clock.now {
                self.wash_turnaway(i);
            }
        }
    }

    pub(super) fn wash_turnaway(&mut self, i: Id) {
        self.note_wastewater_detour(i);
        self.edit(i).plan = None;
        let home = self.s.data.people[i].home;
        self.run_activity_plan(
            i,
            Plan {
                act: Rest,
                to: home,
                why: None,
                packed: None,
                peer: None,
                score: 0,
                chore: None,
                visit: None,
                errand: None,
            },
        );
    }

    pub(super) fn note_wastewater_detour(&mut self, i: Id) {
        if self.s.wastewater.redirected.contains(&i) {
            return;
        }
        let Some(room) = self.wash_house_room() else {
            return;
        };
        self.s.wastewater.redirected.push(i);
        let person = &self.s.data.people[i];
        self.log_caused(
            i,
            "wastewater",
            "changed plans",
            None,
            format!(
                "{} is heading to {} to rest while Kittiwake Wash house is closed.",
                person.name, self.s.data.rooms[person.home].name
            ),
            Payload::Wastewater { room },
            vec![Cause::new(self.s.wastewater.outage, Why::Disrupted).place(room)],
        );
    }

    fn wastewater_news(&mut self, i: Id, kind: &str, detail: String) {
        let Some(room) = self.wash_house_room() else {
            return;
        };
        let event = self.log_caused(
            i,
            "wastewater",
            kind,
            None,
            detail,
            Payload::Wastewater { room },
            vec![Cause::new(self.s.wastewater.event, Why::Follows).place(room)],
        );
        self.s.wastewater.event = event;
    }
}

#[cfg(test)]
mod tests;
