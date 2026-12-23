//! Kittiwake's wash-house line and the hall's separate spring reserve.

use super::*;

pub(crate) const FETCH: &str = "fetch wash water";
pub(crate) const DELIVER: &str = "carry wash water";
const TANK_CAPACITY: u8 = 6;
pub(super) const COPPER_DRAW: u8 = 2;
const CAN_LOAD: u8 = 3;
const FETCH_UNTIL: Minute = 19 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Water {
    pub(super) tank: u8,
    // The spring at the hall fills one reserve load each day.
    drawn_on: Option<u64>,
    carrying: bool,
    delivered_at: Option<Minute>,
}

impl Default for Water {
    fn default() -> Self {
        Self {
            tank: TANK_CAPACITY,
            drawn_on: None,
            carrying: false,
            delivered_at: None,
        }
    }
}

impl Water {
    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub(super) fn valid(&self) -> bool {
        self.tank <= TANK_CAPACITY && (!self.carrying || self.drawn_on.is_some())
    }

    fn add(&mut self, units: u8) -> u8 {
        let added = units.min(TANK_CAPACITY - self.tank);
        self.tank += added;
        added
    }
}

/// What Preview can show at the tank and its backup source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaterView {
    pub source: Id,
    pub keeper: Option<Id>,
    pub reserve_available: bool,
    pub needs_water: bool,
    pub delivered_at: Option<Minute>,
    pub fetching: bool,
    pub carrying: bool,
}

impl Sim {
    pub(crate) fn can_draw_household_pail(&self) -> bool {
        // Leave enough to light the copper for its scheduled service.
        i32::from(self.s.wash_house.water.tank) >= crate::PAIL + i32::from(COPPER_DRAW)
    }

    pub(crate) fn draw_household_pail(&mut self) -> bool {
        if !self.can_draw_household_pail() {
            return false;
        }
        self.s.wash_house.water.tank -= crate::PAIL as u8;
        true
    }

    fn spring_room(&self) -> Option<Id> {
        self.s.data.rooms.iter().position(|r| r.key == KEEPER_JOB)
    }

    pub(super) fn water_view(&self) -> Option<WaterView> {
        let source = self.spring_room()?;
        let keeper = self.copper_keeper();
        let water = &self.s.wash_house.water;
        let fetching = keeper.is_some_and(|i| {
            let a = self.get(i);
            a.plan
                .as_ref()
                .and_then(|p| p.why.as_ref())
                .or_else(|| {
                    a.activity_reason
                        .as_ref()
                        .filter(|r| r.act == a.act && r.start == a.start)
                        .map(|r| &r.reason)
                })
                .is_some_and(|r| r.provider == FETCH)
        });
        Some(WaterView {
            source,
            keeper,
            reserve_available: water.drawn_on != Some(self.s.clock.now / 1440),
            needs_water: water.tank < if self.copper_hot() { 1 } else { COPPER_DRAW },
            delivered_at: water.delivered_at,
            fetching,
            carrying: water.carrying,
        })
    }

    /// Credit the rain that actually fell during the completed day, once.
    pub(crate) fn collect_wash_rain(&mut self, day: u64) {
        if self.wash_house_room().is_none() || self.s.wash_house.water.tank == TANK_CAPACITY {
            return;
        }
        let wet = (0..1440)
            .step_by(240)
            .filter(|m| self.weather_at(day * 1440 + m + 239).precip)
            .count();
        self.s.wash_house.water.add((wet / 2) as u8);
    }

    pub(crate) fn wash_water_offer(&self, i: Id) -> Option<(Id, &'static str)> {
        let wash = self.wash_house_room()?;
        let source = self.spring_room()?;
        let water = &self.s.wash_house.water;
        let a = self.get(i);
        let now = self.s.clock.now;
        if !self.wastewater_room_open(wash)
            || self.copper_keeper() != Some(i)
            || self.s.data.district(a.room) != self.s.data.district(wash)
            || a.hunger >= 300
            || a.fatigue >= 900
        {
            return None;
        }
        let (to, provider) = if water.carrying {
            (wash, DELIVER)
        } else if (STOKE_FROM..FETCH_UNTIL).contains(&(now % 1440))
            && water.tank < COPPER_DRAW
            && water.drawn_on != Some(now / 1440)
        {
            (source, FETCH)
        } else {
            return None;
        };
        (a.room == to || self.s.data.route_for(i, a.room, to).is_some()).then_some((to, provider))
    }

    pub(crate) fn arrive_for_wash_water(&mut self, i: Id, plan: &Plan) -> bool {
        let Some(provider) = plan.why.as_ref().map(|why| why.provider.as_str()) else {
            return false;
        };
        if !matches!(provider, FETCH | DELIVER)
            || self.wash_water_offer(i) != Some((plan.to, provider))
        {
            return false;
        }
        self.start(i, Personal, plan.to, 5);
        let a = self.edit(i);
        a.activity_reason = plan.why.clone().map(|reason| ActivityReason {
            hall_chair: None,
            act: a.act,
            start: a.start,
            reason,
        });
        true
    }

    pub(crate) fn finish_wash_water(&mut self, i: Id, act: Act, to: Id) {
        if act != Personal || self.copper_keeper() != Some(i) {
            return;
        }
        let Some(active) = self.get(i).activity_reason.as_ref() else {
            return;
        };
        if active.start != self.get(i).start || active.act != act {
            return;
        }
        let fetching = active.reason.provider == FETCH;
        let delivering = active.reason.provider == DELIVER;
        let day = self.s.clock.now / 1440;
        let name = &self.s.data.people[i].name;
        let water = &mut self.s.wash_house.water;
        let (kind, detail) = match (fetching, delivering) {
            (true, _) if water.drawn_on != Some(day) && !water.carrying => {
                water.drawn_on = Some(day);
                water.carrying = true;
                (
                    "reserve drawn",
                    format!(
                        "{name} filled cans from the hall's spring reserve for the wash house."
                    ),
                )
            }
            (_, true) if water.carrying => {
                water.carrying = false;
                if water.add(CAN_LOAD) == 0 {
                    return;
                }
                water.delivered_at = Some(self.s.clock.now);
                (
                    "tank replenished",
                    format!(
                        "{name} carried spring water to the wash-house tank. The tubs have water again."
                    ),
                )
            }
            _ => return,
        };
        debug_assert_eq!(self.get(i).room, to);
        self.log(
            i,
            "wash house",
            kind,
            None,
            detail,
            Payload::WashHouse { tubs: 0 },
            vec![],
        );
    }
}
