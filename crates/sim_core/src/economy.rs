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
    pub fn wage_rate(&self, job: Id) -> u64 {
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
        if p.machine.is_some() {
            return;
        }
        // A shift hosted at a second trade pays at that trade's rate.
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
                "earned {amount} unit{} for {minutes} minutes at the {}",
                if amount == 1 { "" } else { "s" },
                self.s.data.rooms[room].name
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

    /// Every second evening a household lights its fire, and the first
    /// member home after five o'clock burns a stick of stove wood for it.
    /// That stick is the household's regular outlay: the shopping list
    /// keeps one for the fire as well as one for the pot (`reserve_of`),
    /// so every couple of days someone pays a unit at the shelf for it.
    /// The pot's stick is never burned, so a short spell goes without the
    /// fire rather than without supper.
    pub(super) fn evening_fire(&mut self, i: Id, home: Id) {
        let now = self.s.clock.now;
        let (day, clock) = (now / 1440, now % 1440);
        if self.s.data.people[i].machine.is_some()
            || !(1020..1380).contains(&clock)
            || (day + home as u64) % 2 != 0
            || self.upkeep(home).hearth == day + 1
            || self.larder(home).is_none()
            || !self.household(home).contains(&i)
        {
            return;
        }
        let Some(wood) = self.s.data.item_id("stove-wood") else {
            return;
        };
        self.s.upkeep.entry(home).or_default().hearth = day + 1;
        let stock = self.stores_of(home, wood);
        let me = &self.s.data.people[i].name;
        let place = &self.s.data.rooms[home].name;
        let (kind, note, used, mood) = if stock >= 2 {
            let note = format!(
                "{me} lit the evening fire at {place} with a stick of stove wood, keeping {} for the pot",
                stock - 1
            );
            ("hearth", note, true, 4)
        } else {
            let money = self.get(i).money;
            let note = if stock == 1 {
                format!(
                    "{me} kept the last stick of stove wood for the pot and let the fire at {place} go, with {money} in hand"
                )
            } else {
                format!("{me} found no stove wood for the fire at {place}, with {money} in hand")
            };
            ("cold-hearth", note, false, -6)
        };
        if used {
            assert!(self.use_stores(home, wood, 1));
        }
        let a = self.edit(i);
        a.emotion = (a.emotion + mood).clamp(-1000, 1000);
        self.log(
            i,
            "household",
            kind,
            None,
            note,
            Payload::Item {
                item: wood,
                container: self.larder(home),
                quantity: used as usize,
                used,
            },
            vec![],
        );
    }

    /// A willing seller parts with a spare carried meal; a buyer with no
    /// carried meal pays one unit. No remote inventories or forced debts.
    pub(super) fn peer_sale(&mut self, i: Id, j: Id) {
        // Each gives a spare portion for a kind they do not already carry.
        let spare = |owner: Id, other: Id| {
            self.get(owner)
                .inventory
                .iter()
                .enumerate()
                .find_map(|(id, slot)| {
                    (slot.count > 1
                        && self.s.data.items[id].category == "meal"
                        && self.get(other).inventory[id].count == 0)
                        .then_some(id)
                })
        };
        if let (Some(first_item), Some(second_item)) = (spare(i, j), spare(j, i)) {
            self.edit(i).inventory[first_item].count -= 1;
            self.edit(j).inventory[first_item].count += 1;
            self.edit(j).inventory[second_item].count -= 1;
            self.edit(i).inventory[second_item].count += 1;
            self.log(
                i,
                "economy",
                "barter",
                Some(j),
                "exchanged spare meals".into(),
                Payload::Barter {
                    first: i,
                    second: j,
                    first_item,
                    second_item,
                },
                vec![],
            );
            return;
        }
        for (seller, buyer) in [(i, j), (j, i)] {
            if self.get(buyer).money == 0 || self.carried_meal(buyer).is_some() {
                continue;
            }
            let item = self
                .get(seller)
                .inventory
                .iter()
                .enumerate()
                .find_map(|(id, stack)| {
                    (stack.count > 1
                        && self.s.data.items[id].category == "meal"
                        && self.get(buyer).inventory[id].count < self.s.data.items[id].stack)
                        .then_some(id)
                });
            let Some(item) = item else { continue };
            if self.personal_item_count(buyer) >= self.carried_capacity(buyer)
                || self.get(seller).money == u64::MAX
            {
                continue;
            }
            self.edit(seller).inventory[item].count -= 1;
            self.edit(buyer).inventory[item].count += 1;
            self.edit(buyer).money -= 1;
            self.edit(seller).money += 1;
            self.log(
                seller,
                "economy",
                "sale",
                Some(buyer),
                format!("sold {} for 1 unit", self.s.data.items[item].name),
                Payload::Trade {
                    seller,
                    buyer,
                    item,
                    quantity: 1,
                    price: 1,
                },
                vec![],
            );
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sale_and_barter_conserve_goods_and_money() {
        let mut sim = Sim::new(42, VILLAGE);
        let meals: Vec<_> = sim
            .s
            .data
            .items
            .iter()
            .enumerate()
            .filter_map(|(id, item)| (item.category == "meal" && item.stack >= 2).then_some(id))
            .take(2)
            .collect();
        assert_eq!(meals.len(), 2);
        let (a, b) = (meals[0], meals[1]);
        sim.edit(0).inventory.fill(ItemStack::default());
        sim.edit(1).inventory.fill(ItemStack::default());
        sim.edit(0).inventory[a].count = 2;
        sim.edit(1).inventory[b].count = 2;
        sim.peer_sale(0, 1);
        assert_eq!(
            (sim.get(0).inventory[a].count, sim.get(0).inventory[b].count),
            (1, 1)
        );
        assert_eq!(
            (sim.get(1).inventory[a].count, sim.get(1).inventory[b].count),
            (1, 1)
        );
        assert!(matches!(
            sim.s.events.back().unwrap().payload,
            Payload::Barter { .. }
        ));
        sim.edit(0).inventory[a].count = 2;
        sim.edit(1).inventory.fill(ItemStack::default());
        sim.edit(0).money = 0;
        sim.edit(1).money = 1;
        if sim.carried_capacity(1) > 0 {
            sim.peer_sale(0, 1);
            assert_eq!((sim.get(0).money, sim.get(1).money), (1, 0));
            assert_eq!(
                (sim.get(0).inventory[a].count, sim.get(1).inventory[a].count),
                (1, 1)
            );
            assert!(matches!(
                sim.s.events.back().unwrap().payload,
                Payload::Trade { .. }
            ));
        }
    }

    /// Pay follows the post and the hours: the same shift pays a skilled
    /// hand about twice a labourer, part of a unit carries to the next
    /// shift, and night hours pay a little more.
    #[test]
    fn shifts_pay_by_post_and_hours() {
        let mut sim = Sim::new(42, VILLAGE);
        let room = |sim: &Sim, key: &str| sim.s.data.rooms.iter().position(|r| r.key == key);
        let (Some(forge), Some(shed)) = (room(&sim, "bay-forge"), room(&sim, "bay-kelp-shed"))
        else {
            panic!("bay forge and kelp shed authored");
        };
        assert_eq!(sim.s.data.wage_rate(forge), 10);
        assert_eq!(sim.s.data.wage_rate(shed), 5);
        let i = sim
            .s
            .data
            .active_residents()
            .find(|p| p.machine.is_none())
            .unwrap()
            .id;
        let earn = |sim: &mut Sim, at: Id, minutes: Minute| {
            sim.edit(i).money = 0;
            sim.edit(i).pay_accrued = 0;
            sim.s.clock.now = 600;
            sim.pay_shift(i, at, minutes);
            (sim.get(i).money, sim.get(i).pay_accrued)
        };
        assert_eq!(earn(&mut sim, forge, 390), (6, 300));
        assert_eq!(earn(&mut sim, shed, 390), (3, 150));
        // Two short labouring duties add up to a unit between them.
        assert_eq!(earn(&mut sim, shed, 60), (0, 300));
        sim.pay_shift(i, shed, 60);
        assert_eq!((sim.get(i).money, sim.get(i).pay_accrued), (1, 0));
        // The same hour at the shed pays more at night.
        sim.edit(i).pay_accrued = 0;
        sim.s.clock.now = 1440 + 120;
        sim.pay_shift(i, shed, 60);
        assert_eq!(sim.get(i).pay_accrued, 480);
    }

    /// The evening fire takes a stick only when the pot keeps one, and only
    /// once an evening per household.
    #[test]
    fn the_evening_fire_never_takes_the_pots_stick() {
        let mut sim = Sim::new(42, VILLAGE);
        let p = sim
            .s
            .data
            .active_residents()
            .find(|p| p.machine.is_none() && sim.s.data.index.larders[p.home].is_some())
            .unwrap();
        let (i, home) = (p.id, p.home);
        let wood = sim.s.data.item_id("stove-wood").unwrap();
        let set = |sim: &mut Sim, n: usize| {
            for c in [sim.larder(home), sim.cupboard(home)].into_iter().flatten() {
                sim.s.container_inventory[c][wood].count = 0;
            }
            sim.stow_stores(home, wood, n);
        };
        // An evening the household lights its fire.
        let day = (0..2).find(|d| (d + home as u64) % 2 == 0).unwrap();
        sim.s.clock.now = day * 1440 + 1100;
        set(&mut sim, 2);
        sim.evening_fire(i, home);
        assert_eq!(sim.stores_of(home, wood), 1);
        assert_eq!(sim.s.events.back().unwrap().kind, "hearth");
        // Once lit, a second arrival that evening does not burn another.
        set(&mut sim, 3);
        sim.evening_fire(i, home);
        assert_eq!(sim.stores_of(home, wood), 3);
        // Two evenings on, one stick left: it stays for the pot.
        sim.s.clock.now += 2 * 1440;
        set(&mut sim, 1);
        sim.evening_fire(i, home);
        assert_eq!(sim.stores_of(home, wood), 1);
        assert_eq!(sim.s.events.back().unwrap().kind, "cold-hearth");
        // And the list asks for the fire's stick.
        assert!(
            sim.shopping_list(i)
                .contains(&crate::chores::Wanted::Item(wood))
        );
    }

    /// The ordinary island over a week, unforced. Three households on
    /// different pay are compared day by day; at least one runner falls
    /// cash-tight, swaps at a neighbour's door and is later seen with the
    /// cash for the household list again from work; nobody's purse or
    /// stores run away. Long; Validation runs it on the pushed commit and
    /// reads the printed table.
    #[test]
    fn a_week_of_household_cash_and_stores() {
        const KEPT: [&str; 5] = [
            "smoked-fish",
            "dried-kelp",
            "berry-preserve",
            "rye-flour",
            "stove-wood",
        ];
        let mut sim = Sim::new(42, VILLAGE);
        sim.event_capture = Some(crate::events::EventCapture {
            filter: |e| {
                matches!(
                    (e.system.as_str(), e.kind.as_str()),
                    ("economy", "barter") | ("household", "hearth" | "cold-hearth")
                )
            },
            captured: Vec::new(),
            last: sim.s.stats.events,
        });
        // Households by what their earners are paid: lowest, middle, highest.
        let mut homes: Vec<(u64, Id)> = {
            let d = &sim.s.data;
            let mut homes: Vec<Id> = d
                .active_residents()
                .filter(|p| p.machine.is_none() && d.index.larders[p.home].is_some())
                .map(|p| p.home)
                .collect();
            homes.sort();
            homes.dedup();
            homes
                .into_iter()
                .map(|h| {
                    let members = sim.household(h);
                    let rate = members
                        .iter()
                        .map(|&m| d.wage_rate(d.people[m].job))
                        .sum::<u64>()
                        / members.len().max(1) as u64;
                    (rate, h)
                })
                .collect()
        };
        homes.sort();
        let picked = [
            homes[0].1,
            homes[homes.len() / 2].1,
            homes[homes.len() - 1].1,
        ];
        let stores = |sim: &Sim, h: Id| -> Vec<usize> {
            KEPT.iter()
                .map(|k| sim.stores_of(h, sim.s.data.item_id(k).unwrap()))
                .collect()
        };
        eprintln!("stores are {KEPT:?}");
        // Residents who swapped short of cash and have not yet been seen
        // able to pay for their list again, and those who have.
        let mut waiting: BTreeMap<Id, u64> = BTreeMap::new();
        let mut recovered: Vec<String> = Vec::new();
        let mut seen = 0;
        let mut most = 0;
        let mut blockers = BTreeMap::new();
        let mut tight_residents = std::collections::BTreeSet::new();
        for day in 1..=7u64 {
            for quarter in 1..=4 {
                sim.advance((day - 1) * 1440 + quarter * 360);
                sim.tally_cash_tight_blockers(&mut blockers, &mut tight_residents);
                let events = &sim.event_capture.as_ref().unwrap().captured;
                for e in &events[seen..] {
                    if e.kind == "barter" && e.detail.contains("short of cash") {
                        waiting.entry(e.actor).or_insert(e.time);
                    }
                }
                seen = events.len();
                waiting.retain(|&i, since| {
                    let back = !sim.cash_tight(i);
                    if back {
                        recovered.push(format!(
                            "{} (tight on day {}, paid up by day {})",
                            sim.s.data.people[i].name,
                            *since / 1440 + 1,
                            day
                        ));
                    }
                    !back
                });
            }
            eprintln!("day {day}");
            for &h in &picked {
                let members: Vec<_> = sim
                    .household(h)
                    .iter()
                    .map(|&m| {
                        let p = &sim.s.data.people[m];
                        format!(
                            "{} at {} ({})",
                            p.name,
                            sim.s.data.rooms[p.job].key,
                            sim.get(m).money
                        )
                    })
                    .collect();
                let cash: u64 = sim.household(h).iter().map(|&m| sim.get(m).money).sum();
                eprintln!(
                    "  {:<24} cash {:>3}  stores {:?}  {}",
                    sim.s.data.rooms[h].name,
                    cash,
                    stores(&sim, h),
                    members.join(", ")
                );
            }
            for p in sim.s.data.active_residents() {
                most = most.max(sim.get(p.id).money);
                for &n in &stores(&sim, p.home) {
                    assert!(
                        n <= 12,
                        "{} stores ran away: {n}",
                        sim.s.data.rooms[p.home].name
                    );
                }
            }
        }
        let events = &sim.event_capture.as_ref().unwrap().captured;
        let tight: Vec<_> = events
            .iter()
            .filter(|e| e.kind == "barter" && e.detail.contains("short of cash"))
            .collect();
        let fires = events.iter().filter(|e| e.kind == "hearth").count();
        let cold = events.iter().filter(|e| e.kind == "cold-hearth").count();
        eprintln!(
            "{} cash-tight swaps, {fires} fires lit, {cold} evenings without",
            tight.len()
        );
        for e in &tight {
            eprintln!("  day {}: {}", e.time / 1440 + 1, e.detail);
        }
        eprintln!("recovered through work: {recovered:?}");
        eprintln!("still tight: {:?}; most cash held: {most}", waiting.keys());
        assert!(
            !tight.is_empty(),
            "no household swapped short of cash in a week; {} cash-tight residents; \
             quarter-day swap gates {blockers:?}",
            tight_residents.len()
        );
        assert!(!recovered.is_empty(), "no cash-tight household recovered");
        assert!(fires > 0, "no household lit an evening fire");
        assert!(most < 120, "a purse ran away to {most}");
    }
}
