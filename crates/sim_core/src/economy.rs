use super::*;

pub const BAY_MARKET_HOURS: std::ops::Range<Minute> = 420..1140;

/// Pay is counted in tenths of a unit per hour worked, so 600 accrued
/// (tenths times minutes) is one whole unit in the purse.
const UNIT: u64 = 600;
/// Hours on the clock between these minutes of the day pay a little more:
/// the night watch, the fog house and the early tide are hard hours.
const NIGHT: [std::ops::Range<Minute>; 2] = [0..300, 1320..1440];
const NIGHT_PREMIUM: u64 = 3;

// Provisional local accounting units. Public services remain communal: the
// counter meal at a hall or café is never charged, so an empty purse means a
// thinner larder and a swap at a neighbour's door, never an empty stomach.
impl Content {
    /// What a workplace pays an hour, in tenths of a unit. Skilled posts pay
    /// most, labouring sheds least; everything else is between. A labourer
    /// on a full tide shift brings home about three units, a forge hand or
    /// clinic nurse about six, so households on the same street keep
    /// different purses.
    fn wage_rate(&self, job: Id) -> u64 {
        let key = self.rooms[job].key.as_str();
        const SKILLED: [&str; 14] = [
            "workshop",
            "clinic",
            "infirmary",
            "forge",
            "radio",
            "relay-yard",
            "office",
            "council",
            "boatshed",
            "airstrip",
            "fog-house",
            "tower",
            "weather-hut",
            "lookout",
        ];
        const LABOUR: [&str; 8] = [
            "kelp-shed",
            "sorting-shed",
            "grader-shed",
            "fuel-shed",
            "meadow",
            "hall-yard",
            "smokehouse",
            "pavilion",
        ];
        if SKILLED.iter().any(|s| key.ends_with(s)) {
            10
        } else if LABOUR.iter().any(|s| key.ends_with(s)) {
            5
        } else {
            7
        }
    }

    /// The proprietors of the Bay's three public counters.
    pub fn specialty_proprietor(&self, room: Id) -> Option<Id> {
        let name = match self.rooms[room].key.as_str() {
            "bay-bakery" => "Mona Lim",
            "bay-market" => "Lin Oka",
            "bay-forge" => "Pia Vale",
            _ => return None,
        };
        self.active_residents()
            .find(|p| p.job == room && p.name == name)
            .map(|p| p.id)
    }
}

impl Sim {
    /// The market has a self-service till. The bakery and forge take
    /// customers only while a regular worker is at the counter.
    pub fn specialty_shop_open(&self, room: Id) -> Option<bool> {
        self.s.data.specialty_proprietor(room)?;
        Some(if self.s.data.rooms[room].key == "bay-market" {
            BAY_MARKET_HOURS.contains(&(self.s.clock.now % 1440))
        } else {
            self.shop_worker(room).is_some()
        })
    }

    /// Staffed retail and reserve meals have separate availability rules.
    pub fn retail_open(&self, room: Id) -> Option<bool> {
        if matches!(
            self.s.data.rooms[room].key.as_str(),
            "reach-co-op-shop" | supply::ISLAND_STORE
        ) {
            return Some(self.shop_worker(room).is_some());
        }
        self.specialty_shop_open(room)
    }

    pub fn shop_worker(&self, room: Id) -> Option<Id> {
        self.present[room]
            .iter()
            .copied()
            .filter(|&i| self.staffing_shop(i, room))
            .min_by_key(|&i| (self.get(i).act != Work, i))
    }

    /// The last unit on the market shelf costs one more than the usual price.
    pub(crate) fn shelf_price(&self, room: Id, shelf: Id, item: Id) -> u64 {
        let base = self.s.data.items[item].price.max(1);
        if self.s.data.rooms[room].key == "bay-market"
            && self.s.container_inventory[shelf][item].count == 1
        {
            base.saturating_add(1)
        } else {
            base
        }
    }

    pub(super) fn staffing_shop(&self, i: Id, room: Id) -> bool {
        let p = &self.s.data.people[i];
        let a = self.get(i);
        p.job == room
            && p.machine.is_none()
            && a.room == room
            && matches!(a.act, Work | Assist)
            && (self.s.data.rooms[room].key != supply::ISLAND_STORE
                || (a.act == Work
                    && a.duty
                        .is_some_and(|duty| self.s.data.duties[duty].key == "kitt-store-counter")))
    }

    /// A flat unit for piece work: a hauled drum, a patched road.
    pub(super) fn pay_work(&mut self, i: Id) {
        self.pay(i, 1, "earned 1 unit".into());
    }

    /// Pay for a shift of `minutes` at `room`, at the post's hourly rate
    /// with a premium for night hours. Part of a unit carries over to the
    /// next shift, so short duties add up and part-timers earn less.
    pub(super) fn pay_shift(&mut self, i: Id, room: Id, minutes: Minute) {
        let p = &self.s.data.people[i];
        if p.machine.is_some() || p.is_child() {
            return;
        }
        let mut rate = self.s.data.wage_rate(room);
        let clock = self.s.clock.now % 1440;
        if NIGHT.iter().any(|r| r.contains(&clock)) {
            rate += NIGHT_PREMIUM;
        }
        let owed = self.get(i).pay_accrued + rate * minutes;
        let (amount, rest) = (owed / UNIT, owed % UNIT);
        self.edit(i).pay_accrued = rest;
        if amount > 0 {
            let note = format!(
                "earned {amount} unit{} for {minutes} minutes at {}",
                if amount == 1 { "" } else { "s" },
                self.s.data.rooms[room].spoken()
            );
            self.pay(i, amount, note);
        }
    }

    fn pay(&mut self, i: Id, amount: u64, note: String) {
        if let Some(balance) = self.get(i).money.checked_add(amount) {
            self.edit(i).money = balance;
            self.log(
                i,
                "economy",
                "wage",
                None,
                note,
                Payload::Wage { amount },
                vec![],
            );
        }
    }
}
