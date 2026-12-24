//! Kittiwake's wash house: a copper the hall keeper stokes each afternoon and
//! two tubs beside it.
//!
//! The hall keeper walks over after midday to light the copper; it stays hot
//! until nine at night. A resident with a shift's ache in them walks there
//! for a soak instead of going home to rest, but only while the copper is hot
//! and a tub is free. One who finds the copper cold on arrival goes home
//! after all; one who finds both tubs taken waits once on the bench. A day
//! the keeper is away or busy is a day without hot water.

use super::*;

pub(crate) mod laundry;
pub use laundry::{Laundry, Soil};
pub(crate) mod water;
use water::COPPER_DRAW;

/// The provider and reason for a soak at the wash house.
pub const BATH: &str = "wash house";
/// The provider and reason for the keeper's walk to light the copper.
pub const STOKE: &str = "copper";

const ROOM: &str = "kitt-wash-house";
/// The workplace whose keeper also keeps the copper.
const KEEPER_JOB: &str = "kitt-hall";
/// Two tubs; a third bather waits or goes home.
pub const TUBS: usize = 2;
/// The keeper lights the copper from one o'clock until five.
const STOKE_FROM: Minute = 13 * 60;
const STOKE_UNTIL: Minute = 17 * 60;
/// The copper is banked for the night at nine.
pub const CLOSES: Minute = 21 * 60;
const STOKING: Minute = 20;
const SOAK: Minute = 40;
const BENCH: Minute = 15;
/// A shift's worth of ache: enough to want hot water over a chair at home.
const ACHE: i32 = 90;
/// What hot water is worth over resting at home.
const HOT_WATER: i32 = 28;

/// The copper and who has used it today.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WashHouse {
    /// The day the copper was last lit, and by whom.
    #[serde(default)]
    pub lit: Option<(u64, Id)>,
    /// The day the two lists below are for.
    #[serde(default)]
    pub day: u64,
    /// Residents who have had their soak today.
    #[serde(default)]
    pub bathed: Vec<Id>,
    /// Residents who have waited on the bench for a tub today.
    #[serde(default)]
    pub waited: Vec<Id>,
    #[serde(default, skip_serializing_if = "water::Water::is_default")]
    water: water::Water,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    postponed: Vec<Id>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    soil: BTreeMap<u32, laundry::Soil>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    laundry: BTreeMap<Id, laundry::Laundry>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    laundry_postponed: BTreeMap<Id, u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    personal_odour: BTreeMap<Id, u8>,
    /// The day each resident last had a quiet word about washing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    word_had: BTreeMap<Id, u64>,
}

impl WashHouse {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub(super) fn valid(&self, residents: usize) -> bool {
        self.water.valid()
            && self
                .laundry
                .iter()
                .all(|(&i, load)| i < residents && load.owner == i && load.washed_at < load.dry_at)
            && self.personal_odour.keys().all(|&i| i < residents)
            && self.word_had.keys().all(|&i| i < residents)
            && self.lit.is_none_or(|(_, i)| i < residents)
            && self
                .bathed
                .iter()
                .chain(&self.waited)
                .chain(&self.postponed)
                .all(|&i| i < residents)
    }

    fn today(&mut self, day: u64) {
        if self.day != day {
            self.day = day;
            self.bathed.clear();
            self.waited.clear();
            self.postponed.clear();
        }
    }
    fn has(&self, day: u64, list: &[Id], i: Id) -> bool {
        self.day == day && list.contains(&i)
    }
}

/// What an observer can read off the wash house right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WashHouseView {
    pub room: Id,
    /// Smoke from the chimney: the copper is hot.
    pub hot: bool,
    pub keeper: Option<Id>,
    pub temperature: i32,
    pub tubs_spoken: usize,
    pub outflow_closed: bool,
    /// The keeper is in, lighting it.
    pub stoking: Option<Id>,
    /// Tubs in use, of `TUBS`.
    pub tubs: usize,
    /// Bathers waiting on the bench.
    pub waiting: usize,
    /// Who lit it today.
    pub lit_by: Option<Id>,
    pub water: Option<water::WaterView>,
    pub postponed: Option<Id>,
}

impl Sim {
    pub fn wash_house_room(&self) -> Option<Id> {
        self.s.data.rooms.iter().position(|r| r.key == ROOM)
    }

    pub(super) fn copper_keeper(&self) -> Option<Id> {
        let d = &self.s.data;
        let job = d.rooms.iter().position(|r| r.key == KEEPER_JOB)?;
        d.active_residents()
            .find(|p| p.job == job && p.machine.is_none())
            .map(|p| p.id)
    }

    /// Whether the copper is hot now.
    pub fn copper_hot(&self) -> bool {
        let now = self.s.clock.now;
        self.s
            .wash_house
            .lit
            .is_some_and(|(day, _)| day == now / 1440)
            && now % 1440 < CLOSES
    }

    fn soaking(&self, room: Id) -> impl Iterator<Item = Id> + '_ {
        self.present[room].iter().copied().filter(|&j| {
            let a = self.get(j);
            a.act == Rest
                && a.activity_reason
                    .as_ref()
                    .is_some_and(|r| r.reason.provider == BATH)
        })
    }

    /// Tubs in use or spoken for by a bather already on the way.
    fn tubs_spoken(&self, room: Id) -> usize {
        let walking = self
            .agents
            .iter()
            .filter(|a| {
                a.act == Travel
                    && a.plan.as_ref().is_some_and(|p| {
                        p.to == room && p.why.as_ref().is_some_and(|w| w.provider == BATH)
                    })
            })
            .count();
        self.soaking(room).count() + walking
    }

    pub fn wash_house_view(&self) -> Option<WashHouseView> {
        let room = self.wash_house_room()?;
        let now = self.s.clock.now;
        let lit_by = self
            .s
            .wash_house
            .lit
            .filter(|&(day, _)| day == now / 1440)
            .map(|(_, who)| who);
        let waiting = self.present[room]
            .iter()
            .filter(|&&j| self.get(j).act == Wait)
            .count();
        let stoking = self.present[room].iter().copied().find(|&j| {
            let a = self.get(j);
            a.act == Personal
                && a.activity_reason
                    .as_ref()
                    .is_some_and(|r| r.reason.provider == STOKE)
        });
        Some(WashHouseView {
            room,
            hot: self.copper_hot(),
            keeper: self.copper_keeper(),
            temperature: self.temperature(room),
            tubs_spoken: self.tubs_spoken(room),
            outflow_closed: !self.wastewater_room_open(room),
            stoking,
            tubs: self.soaking(room).count(),
            waiting,
            lit_by,
            water: self.water_view(),
            postponed: (self.s.wash_house.day == now / 1440)
                .then(|| self.s.wash_house.postponed.last().copied())
                .flatten(),
        })
    }

    /// The keeper's walk to light the copper, if it is theirs to light now.
    pub(crate) fn stoke_offer(&self, i: Id) -> Option<Id> {
        let room = self.wash_house_room()?;
        let now = self.s.clock.now;
        let a = self.get(i);
        if !self.wastewater_room_open(room)
            || self.copper_keeper() != Some(i)
            || self.s.wash_house.water.tank < COPPER_DRAW
            || self
                .s
                .wash_house
                .lit
                .is_some_and(|(day, _)| day == now / 1440)
            || !(STOKE_FROM..STOKE_UNTIL).contains(&(now % 1440))
            || self.s.data.district(a.room) != self.s.data.district(room)
            || a.hunger >= 300
            || a.fatigue >= 900
        {
            return None;
        }
        (a.room == room || self.s.data.route_for(i, a.room, room).is_some()).then_some(room)
    }

    /// Record why a resident with a reason to soak rested at home
    /// while the service was unavailable.
    pub(super) fn note_wash_postponement(&mut self, i: Id, plan: &Plan) {
        if plan.act != Rest
            || plan.to != self.s.data.people[i].home
            || !plan.why.as_ref().is_some_and(|why| why.provider == "rest")
        {
            return;
        }
        if let Some(room) = self.wash_house_room()
            && !self.wastewater_room_open(room)
        {
            if self.bath_opportunity(i, room).is_some() {
                self.note_wastewater_detour(i);
            }
            return;
        }
        let now = self.s.clock.now;
        let a = self.get(i);
        let Some(room) = self.wash_house_room() else {
            return;
        };
        if !(STOKE_FROM..CLOSES - SOAK).contains(&(now % 1440))
            || !self.wants_soak(i)
            || a.hunger >= 330
            || self.s.data.district(a.room) != self.s.data.district(room)
            || (a.room != room && self.s.data.route_for(i, a.room, room).is_none())
        {
            return;
        }
        let reason = if self.water_view().is_some_and(|w| w.needs_water) {
            "the wash-house tank was too low"
        } else if !self.copper_hot() {
            "the copper was cold"
        } else if self.tubs_spoken(room) >= TUBS {
            "both tubs were in use or reserved"
        } else {
            return;
        };
        self.s.wash_house.today(now / 1440);
        if self.s.wash_house.bathed.contains(&i) || self.s.wash_house.postponed.contains(&i) {
            return;
        }
        self.s.wash_house.postponed.push(i);
        let name = &self.s.data.people[i].name;
        self.log(
            i,
            "wash house",
            "soak postponed",
            None,
            format!("{name} chose to rest at home while {reason}."),
            Payload::WashHouse { tubs: 0 },
            vec![],
        );
    }

    /// A soak at the wash house and the walk to it in minutes, if the copper
    /// is hot, a tub is free, and the resident has the ache to want it.
    pub(crate) fn bath_offer(&self, i: Id) -> Option<(Id, i32)> {
        let room = self.wash_house_room()?;
        self.wastewater_room_open(room).then_some(())?;
        self.bath_opportunity(i, room)
    }

    fn bath_opportunity(&self, i: Id, room: Id) -> Option<(Id, i32)> {
        let d = &self.s.data;
        let now = self.s.clock.now;
        let a = self.get(i);
        let wash = &self.s.wash_house;
        if d.people[i].machine.is_some()
            || d.district(a.room) != d.district(room)
            || !self.copper_hot()
            || wash.water.tank == 0
            || wash.has(now / 1440, &wash.bathed, i)
            || !self.wants_soak(i)
            || a.hunger >= 330
        {
            return None;
        }
        let walk = if a.room == room {
            0
        } else {
            d.route_for(i, a.room, room)?;
            self.travel_minutes(i, a.room, room)
        };
        if now % 1440 + walk + SOAK > CLOSES {
            return None;
        }
        // A full house is worth the walk only to one already on the bench.
        let spoken = self.tubs_spoken(room);
        if spoken >= TUBS && a.room != room {
            return None;
        }
        if a.room == room && spoken >= TUBS && wash.has(now / 1440, &wash.waited, i) {
            return None;
        }
        Some((room, walk as i32))
    }

    /// Score the rest, warmth and hygiene a soak offers this resident.
    pub(crate) fn bath_worth(&self, i: Id) -> i32 {
        let a = self.get(i);
        a.strain / 3 + a.cold + a.fatigue / 23 + HOT_WATER + self.wash_need(i)
    }

    fn wash_need(&self, i: Id) -> i32 {
        i32::from(
            self.s
                .wash_house
                .personal_odour
                .get(&i)
                .copied()
                .unwrap_or(0),
        )
    }

    fn wants_soak(&self, i: Id) -> bool {
        let a = self.get(i);
        a.strain / 3 + a.cold + self.wash_need(i) >= ACHE / 3
    }

    /// Arrived at the wash house for one of its two reasons.
    pub(crate) fn arrive_at_wash_house(&mut self, i: Id, plan: Plan) -> bool {
        let Some(provider) = plan.why.as_ref().map(|w| w.provider.clone()) else {
            return false;
        };
        let Some(room) = self.wash_house_room().filter(|&r| r == plan.to) else {
            return false;
        };
        let day = self.s.clock.now / 1440;
        let name = self.s.data.people[i].name.clone();
        if provider == STOKE {
            self.start(i, Personal, room, STOKING);
        } else if provider == BATH {
            self.s.wash_house.today(day);
            if self.s.wash_house.water.tank == 0 {
                self.log(
                    i,
                    "wash house",
                    "soak postponed",
                    None,
                    format!("{name} found the tank empty and left the soak for later."),
                    Payload::WashHouse { tubs: 0 },
                    vec![],
                );
                self.start(i, Wait, room, 5);
                return true;
            }
            if !self.copper_hot() || self.s.clock.now % 1440 + SOAK > CLOSES {
                self.log(
                    i,
                    "wash house",
                    "cold copper",
                    None,
                    format!("{name} arrived too late for a hot soak."),
                    Payload::WashHouse { tubs: 0 },
                    vec![],
                );
                // Nobody stands about in a cold wash house twice in a day.
                self.s.wash_house.bathed.push(i);
                self.start(i, Wait, room, 5);
                return true;
            }
            let used = self.soaking(room).count();
            if used >= TUBS {
                if self.s.wash_house.waited.contains(&i) {
                    self.s.wash_house.bathed.push(i);
                    self.start(i, Wait, room, 5);
                    return true;
                }
                self.s.wash_house.waited.push(i);
                self.log(
                    i,
                    "wash house",
                    "waited",
                    None,
                    format!("Both tubs were taken, so {name} sat on the wash-house bench to wait."),
                    Payload::WashHouse { tubs: used as u8 },
                    vec![],
                );
                self.start(i, Wait, room, BENCH);
                return true;
            }
            self.s.wash_house.water.tank -= 1;
            self.s.wash_house.bathed.push(i);
            self.start(i, Rest, room, SOAK);
            self.log(
                i,
                "wash house",
                "soak started",
                None,
                format!("{name} arrived at the wash house and took a free tub."),
                Payload::WashHouse {
                    tubs: (used + 1) as u8,
                },
                vec![],
            );
        } else {
            return false;
        }
        let a = self.edit(i);
        a.session = None;
        a.activity_reason = plan.why.map(|reason| ActivityReason {
            hall_chair: None,
            act: a.act,
            start: a.start,
            reason,
        });
        true
    }

    /// What a finished stoking or soak leaves behind.
    pub(crate) fn finish_at_wash_house(&mut self, i: Id, act: Act, to: Id) {
        if self.wash_house_room() != Some(to) {
            return;
        }
        let provider = match self.get(i).activity_reason.as_ref() {
            Some(r) if r.start == self.get(i).start && r.act == act => r.reason.provider.clone(),
            _ => return,
        };
        let now = self.s.clock.now;
        let name = self.s.data.people[i].name.clone();
        if act == Personal && provider == STOKE {
            if self
                .s
                .wash_house
                .lit
                .is_some_and(|(day, _)| day == now / 1440)
            {
                return;
            }
            if self.s.wash_house.water.tank < COPPER_DRAW {
                return;
            }
            self.s.wash_house.water.tank -= COPPER_DRAW;
            self.s.wash_house.lit = Some((now / 1440, i));
            self.log(
                i,
                "wash house",
                "copper lit",
                None,
                format!("{name} lit the wash-house copper; there is hot water until nine."),
                Payload::WashHouse { tubs: 0 },
                vec![],
            );
        } else if act == Rest && provider == BATH {
            self.wash_discharge();
            self.s.wash_house.personal_odour.remove(&i);
            let job = self.s.data.people[i].job;
            let from = if job < self.s.data.rooms.len() {
                format!(" after the {}", self.s.data.rooms[job].name.to_lowercase())
            } else {
                String::new()
            };
            let a = self.edit(i);
            a.strain = 0;
            a.cold = 0;
            a.emotion = (a.emotion + 10).min(1000);
            let tubs = self.soaking(to).count() as u8;
            self.log(
                i,
                "wash house",
                "soaked",
                None,
                format!("{name} washed and warmed up{from} at the wash house."),
                Payload::WashHouse { tubs },
                vec![],
            );
        }
    }
}
