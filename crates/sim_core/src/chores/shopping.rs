//! What a household is short of, what it costs, and buying it off the
//! shelf. Split from `chores.rs`; the chore mechanism calls in.

use super::*;

impl Sim {
    /// Replace worn coats, cover a recent shortage or supply a kitchen
    /// that cannot make any meal from the stores it has left.
    pub(crate) fn shopping_list(&self, i: Id, room: Id) -> Vec<Wanted> {
        let home = self.s.data.people[i].home;
        let mut list = vec![];
        for key in [RAINCOAT, wardrobe::PARKA] {
            if self.replacement_outerwear(i, key)
                && let Some(item) = self.s.data.item_id(key)
            {
                list.push(Wanted::Garment(item));
            }
        }
        if let Some((lack, since)) = &self.get(i).lacks
            && self.s.clock.now < since + 3 * 1440
        {
            list.push(match lack {
                Lack::Function(f) => Wanted::Function(f.clone()),
                Lack::Item(k) => Wanted::Item(*k),
            });
        }
        // Only restock for one dish, and only when this shelf can cover it.
        if list.is_empty() && self.kitchen_short(home) && let Some(shelf) = self.shelf(room) {
            let space = self.carried_capacity(i).max(4).saturating_sub(self.personal_item_count(i));
            'dish: for dish in &self.s.data.chores {
                if dish.kind != "cook" || dish.assigned_only {
                    continue;
                }
                let mut money = self.get(i).money;
                let mut groceries = Vec::new();
                for ingredient in &dish.consumes {
                    let k = ingredient.item_id;
                    let have = self.stores_of(home, k) + self.carried_count(i, k);
                    let missing = ingredient.count.saturating_sub(have);
                    if missing == 0 {
                        continue;
                    }
                    let price = self.shelf_price(room, shelf, k);
                    if missing > 1 || groceries.len() >= space || money < price
                        || !self.market_can_buy(i, room, &Wanted::Item(k))
                    {
                        continue 'dish;
                    }
                    money -= price;
                    groceries.push(Wanted::Item(k));
                }
                return groceries;
            }
        }
        list
    }

    fn item_price(&self, item: Id) -> u64 {
        self.s.data.items[item].price.max(1)
    }

    pub(crate) fn market_can_buy(&self, i: Id, room: Id, wanted: &Wanted) -> bool {
        let Some(shelf) = self.shelf(room) else {
            return false;
        };
        let can_pay = |price| {
            self.get(i).money >= price
                && self.s.data.specialty_proprietor(room).is_none_or(|owner| {
                    owner == i || self.get(owner).money.checked_add(price).is_some()
                })
        };
        match wanted {
            Wanted::Item(k) => {
                self.s.container_inventory[shelf][*k].count > 0
                    && self.personal_item_count(i) < self.carried_capacity(i).max(4)
                    && self.get(i).inventory[*k].count < self.s.data.items[*k].stack
                    && can_pay(self.shelf_price(room, shelf, *k))
            }
            Wanted::Garment(item) => self.garment_stock(shelf, *item, Some(i)).any(|thing| {
                self.can_hold(i, thing)
                    && can_pay(self.item_price(self.thing_item(thing).unwrap()))
            }),
            Wanted::Function(f) => self
                .things_at(Place::Stored(shelf))
                .into_iter()
                .any(|thing| {
                    self.can_do(thing, f)
                        && self.can_hold(i, thing)
                        && can_pay(self.item_price(self.thing_item(thing).unwrap()))
                }),
        }
    }

    /// Shelf garments for the same weather as `item`; with a `buyer`, only
    /// those cut to fit them.
    pub(crate) fn garment_stock(
        &self,
        shelf: Id,
        item: Id,
        buyer: Option<Id>,
    ) -> impl Iterator<Item = u32> + '_ {
        let need = wardrobe::shelter(&self.s.data.items[item]);
        self.things.at(Place::Stored(shelf)).filter(move |&serial| {
            self.thing(serial).is_some_and(|coat| {
                coat.item.is_some_and(|k| {
                    let stock = &self.s.data.items[k];
                    if need.is_none() {
                        return k == item;
                    }
                    wardrobe::shelter(stock) == need
                        && buyer.is_none_or(|b| self.garment_misfit(b, stock).is_none())
                }) && coat.left > 0
                    && coat.loan.is_none()
                    && coat.user.is_none()
                    && self.s.data.containers[shelf]
                        .room
                        .is_some_and(|room| coat.owner == Owner::Workplace(room))
            }) && !self.spoken_for(serial)
        })
    }

    fn pay_shop(&mut self, i: Id, room: Id, price: u64) -> bool {
        if let Some(owner) = self.s.data.specialty_proprietor(room) {
            if i == owner {
                return true;
            }
            let Some(balance) = self.get(owner).money.checked_add(price) else {
                return false;
            };
            self.edit(owner).money = balance;
        }
        self.edit(i).money -= price;
        true
    }

    /// Buy what the household is short of from the shelf, as far as the
    /// purse and the hands allow.
    pub(super) fn shop(&mut self, i: Id) -> String {
        let here = self.get(i).room;
        let Some(shelf) = self.shelf(here) else {
            return "found the shop shut".into();
        };
        if self.retail_open(here) == Some(false) {
            return format!("found {} shut", self.s.data.rooms[here].spoken());
        }
        let list = self.shopping_list(i, here);
        let mut bought = vec![];
        let mut missed = vec![];
        let bay_market = self.s.data.rooms[here].key == "bay-market";
        for w in list {
            match w {
                Wanted::Item(k) => {
                    if self.s.container_inventory[shelf][k].count == 0 {
                        missed.push(format!(
                            "no {} on the shelf",
                            self.s.data.items[k].name.to_lowercase()
                        ));
                        continue;
                    }
                    let price = self.shelf_price(here, shelf, k);
                    if self.get(i).money < price {
                        missed.push(format!(
                            "could not pay {price} for {}",
                            self.s.data.items[k].name
                        ));
                        continue;
                    }
                    if self.personal_item_count(i) >= self.carried_capacity(i).max(4)
                        || self.get(i).inventory[k].count >= self.s.data.items[k].stack
                        || !self.pay_shop(i, here, price)
                    {
                        continue;
                    }
                    self.s.container_inventory[shelf][k].count -= 1;
                    self.edit(i).inventory[k].count += 1;
                    if matches!(self.get(i).lacks, Some((Lack::Item(item), _)) if item == k) {
                        self.edit(i).lacks = None;
                    }
                    self.s.stats.bought += 1;
                    bought.push(self.s.data.items[k].name.to_lowercase());
                    let note = format!(
                        "{} bought {} for {price}",
                        self.s.data.people[i].name, self.s.data.items[k].name
                    );
                    let stock_event = self.log(
                        i,
                        "items",
                        "bought",
                        None,
                        note,
                        Payload::Item {
                            item: k,
                            container: Some(shelf),
                            quantity: 1,
                            used: false,
                        },
                        vec![],
                    );
                    if bay_market
                        && let Some(seller) = self.s.data.specialty_proprietor(here)
                        && seller != i
                    {
                        let detail = format!(
                            "{} paid {} {price} for {} at {}",
                            self.s.data.people[i].name,
                            self.s.data.people[seller].name,
                            self.s.data.items[k].name,
                            self.s.data.rooms[here].spoken(),
                        );
                        *bought.last_mut().unwrap() = format!(
                            "{} from {} for {price}",
                            self.s.data.items[k].name, self.s.data.people[seller].name
                        );
                        self.log(
                            i,
                            "economy",
                            "sale",
                            Some(seller),
                            detail,
                            Payload::Trade {
                                seller,
                                buyer: i,
                                item: k,
                                quantity: 1,
                                price,
                            },
                            vec![stock_event],
                        );
                    }
                }
                Wanted::Garment(item) => {
                    let money = self.get(i).money;
                    let stock: Vec<u32> = self
                        .garment_stock(shelf, item, Some(i))
                        .filter(|&t| {
                            self.can_hold(i, t)
                                && self
                                    .thing_item(t)
                                    .is_some_and(|k| self.item_price(k) <= money)
                        })
                        .collect();
                    let Some((t, why)) = self.garment_by_taste(i, &stock, Some(money)) else {
                        let weather = wardrobe::shelter(&self.s.data.items[item]).unwrap_or("");
                        if let Some(passed) = self.garment_stock(shelf, item, None).next() {
                            let stock = &self.s.data.items[self.thing_item(passed).unwrap()];
                            match self.garment_misfit(i, stock) {
                                Some(misfit) => {
                                    missed.push(format!("the {} on the rail: {misfit}", stock.name))
                                }
                                None => missed.push(format!(
                                    "could not afford or carry a {weather} coat that fits"
                                )),
                            }
                        } else {
                            missed.push(format!("no {weather} coat left on the rail"));
                        }
                        continue;
                    };
                    let price = self.item_price(self.thing_item(t).unwrap());
                    // What fit but lost out, so the choice reads as a choice.
                    let passed_over: Vec<String> = self
                        .garment_stock(shelf, item, None)
                        .filter(|&other| other != t && self.thing_item(other) != self.thing_item(t))
                        .filter_map(|other| {
                            let stock = &self.s.data.items[self.thing_item(other)?];
                            Some(match self.garment_misfit(i, stock) {
                                Some(misfit) => format!("passed over the {}: {misfit}", stock.name),
                                None => format!("passed over the {}", stock.name),
                            })
                        })
                        .collect();
                    if !self.pay_shop(i, here, price) {
                        continue;
                    }
                    self.set_owner(t, Owner::Person(i));
                    self.set_place(t, Place::Carried(i));
                    self.handle(t, i);
                    self.s.stats.bought += 1;
                    let name = self.things.name(t);
                    bought.push(name.clone());
                    let mut reasons = why;
                    reasons.extend(passed_over);
                    let because = if reasons.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", reasons.join("; "))
                    };
                    let note = format!(
                        "{} bought a {name} that fits for {price} at {}{because}.",
                        self.s.data.people[i].name, self.s.data.rooms[here].spoken()
                    );
                    let event = self.log_object(
                        i,
                        None,
                        "bought",
                        t,
                        Place::Stored(shelf),
                        ObjectAct::Bought,
                        note.clone(),
                    );
                    self.remember(i, event, note);
                    // A paid sale: the shopkeeper's till takes the price.
                    if let Some(seller) = self.s.data.specialty_proprietor(here)
                        && seller != i
                    {
                        let item = self.thing_item(t).unwrap();
                        let detail = format!(
                            "{} paid {} {price} for a {name} off the {} rail",
                            self.s.data.people[i].name,
                            self.s.data.people[seller].name,
                            self.s.data.rooms[here].name,
                        );
                        self.log(
                            i,
                            "economy",
                            "sale",
                            Some(seller),
                            detail,
                            Payload::Trade {
                                seller,
                                buyer: i,
                                item,
                                quantity: 1,
                                price,
                            },
                            vec![event],
                        );
                    }
                }
                Wanted::Function(f) => {
                    let found = self
                        .things_at(Place::Stored(shelf))
                        .into_iter()
                        .filter(|&t| self.can_do(t, &f) && self.can_hold(i, t))
                        .min_by_key(|&t| {
                            (self.item_price(self.thing_item(t).unwrap()), t)
                        });
                    let Some(t) = found else {
                        missed.push(format!("nothing to {f} with on the shelf"));
                        continue;
                    };
                    let item = self.thing_item(t).unwrap();
                    let price = self.item_price(item);
                    if self.get(i).money < price || !self.pay_shop(i, here, price) {
                        missed.push("could not pay".to_string());
                        continue;
                    }
                    let home = self.s.data.people[i].home;
                    self.set_owner(t, Owner::Household(home));
                    self.set_place(t, Place::Carried(i));
                    self.handle(t, i);
                    self.s.stats.bought += 1;
                    bought.push(self.things.name(t).to_lowercase());
                    self.edit(i).lacks = None;
                    let note = format!(
                        "{} bought {} for {price}",
                        self.s.data.people[i].name,
                        self.things.name(t)
                    );
                    let id = self.log(
                        i,
                        "objects",
                        "bought",
                        None,
                        note.clone(),
                        Payload::Object {
                            thing: t,
                            item: Some(item),
                            from: Place::Stored(shelf),
                            to: Place::Carried(i),
                            owner: Owner::Household(home),
                            act: ObjectAct::Bought,
                        },
                        vec![],
                    );
                    self.remember(i, id, note);
                }
            }
        }
        let shop = &self.s.data.rooms[here].spoken();
        if bought.is_empty() {
            format!(
                "went to {shop} and came away empty-handed ({})",
                missed.join("; ")
            )
        } else if missed.is_empty() {
            format!("bought {} at {shop}", bought.join(", "))
        } else {
            format!(
                "bought {} at {shop} ({})",
                bought.join(", "),
                missed.join("; ")
            )
        }
    }
}

#[test]
fn a_stocked_kitchen_only_shops_for_an_actual_shortage() {
    let mut sim = Sim::new(42, EVERYONE);
    let i = (0..sim.s.data.people.len())
        .find(|&i| !sim.kitchen_short(sim.s.data.people[i].home))
        .unwrap();
    let oil = sim.s.data.item_id("tool-oil").unwrap();
    sim.edit(i).lacks = None;
    assert!(!sim.shopping_list(i, sim.get(i).room).iter().any(|w| matches!(w, Wanted::Item(_))));
    sim.edit(i).lacks = Some((Lack::Item(oil), sim.s.clock.now));
    assert!(sim.shopping_list(i, sim.get(i).room).contains(&Wanted::Item(oil)));
}
