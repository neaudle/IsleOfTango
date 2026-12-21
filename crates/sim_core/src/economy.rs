use super::*;

pub(crate) const BAY_MARKET_HOURS: std::ops::Range<Minute> = 420..1140;

// Provisional local accounting units. Public services remain communal.
impl Content {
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
            self.present[room]
                .iter()
                .any(|&i| self.staffing_shop(i, room))
        })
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
        p.job == room && p.machine.is_none() && a.room == room && matches!(a.act, Work | Assist)
    }

    pub(super) fn pay_work(&mut self, i: Id) {
        let amount = 1;
        if let Some(balance) = self.get(i).money.checked_add(amount) {
            self.edit(i).money = balance;
            self.log(
                i,
                "economy",
                "wage",
                None,
                "earned 1 unit".into(),
                Payload::Wage { amount },
                vec![],
            );
        }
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
}
