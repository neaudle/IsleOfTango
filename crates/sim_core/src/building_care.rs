//! Two parts of the house at Kelp that wear out and get looked after.
//!
//! The front door swells and drags with the household's own comings and
//! goings and with damp days, worse when an overflowing gutter soaks the
//! threshold. Someone at home eases it with tool oil and a honed plane
//! (`ease-door`). Left alone it sticks: the household stops popping home
//! between things until one of them frees it.
//!
//! The roof over the stove is worked loose by wind-driven rain, faster while
//! the gutter is blocked and spills down the eaves. Someone at home tars the
//! loose seam (`tar-roof`) to stop it. Left alone it leaks over the stove:
//! nobody cooks at home while it rains, and once a resident reports the drip
//! a workshop hand comes out from the street with tarred twine to patch it
//! (`patch-roof`).
//!
//! Wear is counted from real passages through the door and real weather
//! days, never rolled per building per minute.

use super::*;

/// Passages through the door before it starts to drag, and before it sticks.
pub const DOOR_DRAG: u16 = 60;
pub const DOOR_STICK: u16 = 140;
/// Swelling added by a day of rain, and by a day with water at the threshold.
const DOOR_DAMP: u16 = 10;
const DOOR_SOAKED: u16 = 25;
/// Wind-driven rain days before a roof seam is loose, and before it leaks.
pub const ROOF_LOOSE: u16 = 2;
pub const ROOF_LEAK: u16 = 4;

const CARE_KINDS: [&str; 3] = ["ease-door", "tar-roof", "patch-roof"];

pub(crate) fn is_care(kind: &str) -> bool {
    CARE_KINDS.contains(&kind) || crate::storm_rebuild::is_storm_work(kind)
}

impl Fixture {
    pub fn door_drags(self) -> bool {
        self.failed.is_none() && self.wear >= DOOR_DRAG
    }
    pub fn roof_loose(self) -> bool {
        self.failed.is_none() && self.wear >= ROOF_LOOSE
    }
    pub fn broken(self) -> bool {
        self.failed.is_some()
    }
}

impl Sim {
    /// The house whose door and roof are followed: the house with the gutter.
    pub fn care_room(&self) -> Option<Id> {
        let room = self.gutter_room()?;
        let data = &self.s.data;
        CARE_KINDS
            .iter()
            .all(|kind| data.chores.iter().any(|c| c.kind == *kind))
            .then_some(room)
    }

    /// Where a resident goes to do a care chore: the house itself, or the
    /// street outside it for a tradesperson working on the roof.
    pub(crate) fn care_site(&self, kind: &str) -> Option<Id> {
        if crate::storm_rebuild::is_storm_work(kind) {
            return self.storm_site(kind);
        }
        let room = self.care_room()?;
        Some(if kind == "patch-roof" {
            self.s.data.rooms[room].parent
        } else {
            room
        })
    }

    /// The stove at home is under a dripping roof right now.
    pub fn stove_dripping(&self, home: Id) -> bool {
        self.care_room() == Some(home) && self.upkeep(home).roof.broken() && self.rain_now()
    }

    /// The household's front door is stuck in its frame.
    pub fn door_stuck(&self, home: Id) -> bool {
        self.care_room() == Some(home) && self.upkeep(home).door.broken()
    }

    fn rain_now(&self) -> bool {
        let weather = self.weather();
        weather.precip && weather.celsius > 1
    }

    /// One step through the front door. The one who finds it stuck says so.
    pub(super) fn use_door(&mut self, i: Id, from: Id, to: Id) {
        let Some(room) = self.care_room() else {
            return;
        };
        if from != room && to != room {
            return;
        }
        let now = self.s.clock.now;
        let door = &mut self.s.upkeep.entry(room).or_default().door;
        door.wear = door.wear.saturating_add(1);
        if door.failed.is_none() && door.wear >= DOOR_STICK {
            door.failed = Some(now);
            door.failures = door.failures.saturating_add(1);
        }
        if door.failed.is_some() && door.report.is_none() && self.s.data.people[i].home == room {
            let name = self.s.data.people[i].name.clone();
            let report = self.log(
                i,
                "maintenance",
                "door stuck",
                None,
                format!(
                    "{name} had to shoulder the swollen front door at Kelp: it sticks in its frame."
                ),
                Payload::FixtureReport,
                vec![],
            );
            self.s.upkeep.entry(room).or_default().door.report = Some(report);
        }
    }

    /// The day's weather on the door and the roof. Runs before the gutter's
    /// own day so a gutter that was blocked all day counts against the eaves.
    pub(super) fn weather_fixtures(&mut self, day: u64) {
        let Some(room) = self.care_room() else {
            return;
        };
        let (mut wet, mut windblown) = (false, false);
        for hour in 0..24 {
            let weather = self.weather_at(day * 1440 + hour * 60);
            let rain = weather.precip && weather.celsius > 1;
            wet |= rain;
            windblown |= rain && weather.wind_kmh >= 20;
        }
        let at = (day + 1) * 1440;
        let up = self.s.upkeep.entry(room).or_default();
        if wet {
            let swell = if up.gutter.damp_entry() {
                DOOR_SOAKED
            } else {
                DOOR_DAMP
            };
            up.door.wear = up.door.wear.saturating_add(swell);
            if up.door.failed.is_none() && up.door.wear >= DOOR_STICK {
                up.door.failed = Some(at);
                up.door.failures = up.door.failures.saturating_add(1);
            }
        }
        if windblown {
            let spill = if up.gutter.blocked() { 2 } else { 1 };
            up.roof.wear = up.roof.wear.saturating_add(spill);
            if up.roof.failed.is_none() && up.roof.wear >= ROOF_LEAK {
                up.roof.failed = Some(at);
                up.roof.failures = up.roof.failures.saturating_add(1);
            }
        }
        if wet && up.roof.broken() {
            // Water through the roof lands on the floor by the stove.
            self.soil(room, 15, 0);
        }
    }

    /// A resident at home in the rain sees the drip over the stove.
    pub(super) fn notice_leak(&mut self, i: Id) {
        let Some(room) = self.care_room() else {
            return;
        };
        let roof = self.upkeep(room).roof;
        if !roof.broken()
            || roof.report.is_some()
            || self.s.data.people[i].home != room
            || self.get(i).room != room
            || !self.rain_now()
        {
            return;
        }
        let name = self.s.data.people[i].name.clone();
        let report = self.log(
            i,
            "maintenance",
            "roof leak reported",
            None,
            format!(
                "{name} set a pot under the drip over the stove at Kelp and asked the workshop to patch the roof."
            ),
            Payload::FixtureReport,
            vec![],
        );
        self.s.upkeep.entry(room).or_default().roof.report = Some(report);
    }

    /// Whether this resident has this care chore to do now, and nobody else
    /// is already at it.
    pub(crate) fn care_wanted(&self, i: Id, kind: &str) -> bool {
        let p = &self.s.data.people[i];
        let wanted = if crate::storm_rebuild::is_storm_work(kind) {
            self.storm_wanted(i, kind)
        } else {
            let Some(room) = self.care_room() else {
                return false;
            };
            let up = self.upkeep(room);
            match kind {
                "ease-door" => p.home == room && (up.door.door_drags() || up.door.broken()),
                "tar-roof" => p.home == room && up.roof.roof_loose(),
                "patch-roof" => {
                    up.roof.broken()
                        && up.roof.report.is_some()
                        && self.s.data.rooms[p.job].key == "reach-workshop"
                }
                _ => false,
            }
        };
        wanted
            && !self.active_residents().any(|q| {
                q.id != i
                    && self
                        .get(q.id)
                        .chore_run
                        .is_some_and(|k| self.s.data.chores[k].kind == kind)
            })
    }

    /// How much a care chore is worth to the planner: a fault already in the
    /// way of daily life comes before routine care.
    pub(crate) fn care_need(&self, kind: &str) -> i32 {
        // A household shut out of its own front room comes first of all,
        // at every stage of putting it right.
        if crate::storm_rebuild::is_storm_work(kind) {
            return 320;
        }
        let Some(room) = self.care_room() else {
            return 0;
        };
        let up = self.upkeep(room);
        match kind {
            "ease-door" if up.door.broken() => 300,
            "ease-door" => 170,
            "tar-roof" => 190,
            "patch-roof" => 260,
            _ => 0,
        }
    }

    /// The report a care chore answers, to link the work to its cause.
    pub(crate) fn care_report(&self, kind: &str) -> Option<u64> {
        if crate::storm_rebuild::is_storm_work(kind) {
            return self.upkeep(self.storm_house(kind)?).storm.report;
        }
        let up = self.upkeep(self.care_room()?);
        match kind {
            "ease-door" => up.door.report,
            "patch-roof" => up.roof.report,
            _ => None,
        }
    }

    /// Settle finished care work and say what it changed.
    pub(crate) fn settle_care(&mut self, i: Id, kind: &str) -> String {
        if crate::storm_rebuild::is_storm_work(kind) {
            return self.settle_storm_work(i, kind);
        }
        let Some(room) = self.care_room() else {
            return String::new();
        };
        let now = self.s.clock.now;
        let up = self.s.upkeep.entry(room).or_default();
        let fixture = if kind == "ease-door" {
            &mut up.door
        } else {
            &mut up.roof
        };
        let was_broken = fixture.broken();
        if !was_broken {
            fixture.saves = fixture.saves.saturating_add(1);
        }
        *fixture = Fixture {
            tended: Some(now),
            saves: fixture.saves,
            failures: fixture.failures,
            ..Fixture::default()
        };
        match (kind, was_broken) {
            ("ease-door", true) => {
                "freed the stuck front door at Kelp: planed the swollen edge and oiled the hinges, so the household can come and go again".into()
            }
            ("ease-door", false) => {
                "eased the dragging front door at Kelp with oil and a honed plane before it could stick".into()
            }
            ("tar-roof", _) => {
                "tarred the loose roof seam over the stove at Kelp before the next blow could open it".into()
            }
            _ => {
                "patched the leak over the stove at Kelp with tarred twine, so the household can cook through the rain again".into()
            }
        }
    }

    /// Plain lines for the house's panel: each part's state in words, worst
    /// first. The flag is true for a fault in the way of daily life.
    pub fn care_lines(&self, room: Id) -> Vec<(bool, String)> {
        if self.care_room() != Some(room) {
            return vec![];
        }
        let up = self.upkeep(room);
        let mut lines = vec![];
        let door = up.door;
        lines.push(if door.broken() {
            (
                true,
                format!(
                    "Front door: stuck in its frame{}; the household avoids coming home between things",
                    if door.report.is_some() { ", reported" } else { "" }
                ),
            )
        } else if door.door_drags() {
            (
                false,
                format!("Front door: drags ({}/{DOOR_STICK} wear); needs oil and a plane", door.wear),
            )
        } else {
            (
                false,
                format!("Front door: swings freely ({}/{DOOR_STICK} wear)", door.wear),
            )
        });
        let roof = up.roof;
        lines.push(if roof.broken() {
            (
                true,
                if roof.report.is_some() {
                    "Roof over the stove: leaking, reported to the workshop; no cooking at home in the rain".into()
                } else {
                    "Roof over the stove: leaking; no cooking at home in the rain".into()
                },
            )
        } else if roof.roof_loose() {
            (
                false,
                format!("Roof over the stove: seam loose ({}/{ROOF_LEAK}); needs tar", roof.wear),
            )
        } else {
            (
                false,
                format!("Roof over the stove: sound ({}/{ROOF_LEAK})", roof.wear),
            )
        });
        // Care that waits on a purchase says what it waits for.
        for (kind, due) in [
            ("ease-door", door.door_drags() || door.broken()),
            ("tar-roof", roof.roof_loose()),
        ] {
            let Some(c) = self.s.data.chores.iter().find(|c| c.kind == kind) else {
                continue;
            };
            if due && !self.can_supply(room, c) {
                let missing: Vec<_> = c
                    .consumes
                    .iter()
                    .map(|n| self.s.data.items[n.item_id].name.to_lowercase())
                    .collect();
                lines.push((
                    true,
                    format!(
                        "Waiting on {} from the shop before the work can start",
                        missing.join(" and ")
                    ),
                ));
            }
        }
        for (name, f) in [("door", door), ("roof", roof)] {
            if f.saves + f.failures > 0 {
                lines.push((
                    false,
                    format!(
                        "The {name} has been caught in time {} times and given out {} times",
                        f.saves, f.failures
                    ),
                ));
            }
        }
        lines
    }
}
