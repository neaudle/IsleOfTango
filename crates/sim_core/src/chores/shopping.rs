//! What a household is short of, what it costs, and buying it off the
//! shelf. Split from `chores.rs`; the chore mechanism calls in.

use super::*;

impl Sim {
    /// Alder's regular pantry does not carry the coarse salt used in pottage.
    pub(crate) fn alder_salt_needed(&self, i: Id) -> Option<Id> {
        let home = self.s.data.people[i].home;
        if self.s.data.rooms[home].town != "alder-cut" {
            return None;
        }
        let salt = self.s.data.item_id("coarse-salt")?;
        (self.stores_of(home, salt) == 0 && self.carried_count(i, salt) == 0).then_some(salt)
    }

    pub(crate) fn alder_salt_shop(&self, i: Id, local_shop: Id, minutes: Minute) -> Option<Id> {
        let salt = Wanted::Item(self.alder_salt_needed(i)?);
        if self.market_has_wanted(local_shop, std::slice::from_ref(&salt))
            || self.get(i).money < self.price_of(&salt)
            || self.personal_item_count(i) >= self.carried_capacity(i).max(4)
        {
            return None;
        }
        let data = &self.s.data;
        let home_town = data.district(self.s.data.people[i].home);
        let bay = data.index.towns[home_town].visit;
        let market = data.objects[data.index.towns[bay].backup].room;
        if self.specialty_shop_open(market) != Some(true)
            || !self.market_has_wanted(market, &[salt])
        {
            return None;
        }
        let walk = self.walk_estimate(i, self.get(i).room, market)?;
        let finish = self.s.clock.now % 1440 + walk + minutes;
        economy::BAY_MARKET_HOURS
            .contains(&finish)
            .then_some(market)
    }

    pub(crate) fn sill_pottage(&self, i: Id) -> Option<&Chore> {
        let home = self.s.data.people[i].home;
        (self.s.data.rooms[home].key == "alder-sill-house")
            .then(|| {
                self.s
                    .data
                    .chores
                    .iter()
                    .find(|c| c.key == "cook-kelp-pottage")
            })
            .flatten()
    }

    /// The empty counter is relevant only if salt is the ingredient missing
    /// from this household's pottage.
    pub(crate) fn sill_supper_delay(&self, i: Id) -> Option<u64> {
        let pottage = self.sill_pottage(i)?;
        let salt = self.alder_salt_needed(i)?;
        let home = self.s.data.people[i].home;
        let counter = self.salt_counter()?;
        let miss = self.s.missed_freight.as_ref()?;
        if miss.delivery.is_some()
            || miss.supper.is_some()
            || counter.bags != 0
            || pottage
                .consumes
                .iter()
                .any(|c| c.item_id != salt && self.stores_of(home, c.item_id) < c.count)
        {
            return None;
        }
        Some(miss.delay.id)
    }

    /// What the household would buy: whatever it found missing, then a staple
    /// or a store that has run out. Private to the household: it is what the
    /// kitchen says, not what the shelf holds.
    pub(crate) fn shopping_list(&self, i: Id) -> Vec<Wanted> {
        let home = self.s.data.people[i].home;
        let mut list = vec![];
        if let Some((lack, since)) = &self.get(i).lacks
            && self.s.clock.now < since + 3 * 1440
        {
            list.push(match lack {
                Lack::Function(f) => Wanted::Function(f.clone()),
                Lack::Item(k) => Wanted::Item(*k),
            });
        }
        // A larger household keeps two of each cooking staple in reserve, so
        // a pot cooked tonight does not leave tomorrow's kitchen bare.
        // Spoiled fish does not count (`freshness.rs`).
        let members = self.household(home).len();
        for key in [
            "smoked-fish",
            "dried-kelp",
            "berry-preserve",
            "rye-flour",
            "stove-wood",
            "lye-soap",
            "tarred-twine",
            "tool-oil",
            "coarse-salt",
        ] {
            let reserve = match key {
                "smoked-fish" | "dried-kelp" | "berry-preserve" | "rye-flour" if members >= 3 => 2,
                _ => 1,
            };
            if let Some(k) = self.s.data.item_id(key)
                && self.stores_of(home, k) + self.carried_count(i, k) < reserve
            {
                list.push(Wanted::Item(k));
            }
        }
        // Parts for building care this resident is wanted for and can't yet
        // supply, such as twine for a storm re-roof, even when some is left.
        for k in self.care_shortfall(i) {
            if !list.contains(&Wanted::Item(k)) {
                list.push(Wanted::Item(k));
            }
        }
        list
    }

    /// Goods short for a care chore this resident is wanted for now.
    pub(crate) fn care_shortfall(&self, i: Id) -> Vec<Id> {
        let home = self.s.data.people[i].home;
        let mut short = vec![];
        for c in &self.s.data.chores {
            // Only the storm re-roof for now: the Kelp care chores keep their
            // older buy-when-empty habit.
            if c.kind != crate::storm_damage::REROOF || !self.care_wanted(i, &c.kind) {
                continue;
            }
            for n in &c.consumes {
                if self.stores_of(home, n.item_id) + self.carried_count(i, n.item_id) < n.count
                    && !short.contains(&n.item_id)
                {
                    short.push(n.item_id);
                }
            }
        }
        short
    }

    pub(crate) fn price_of(&self, w: &Wanted) -> u64 {
        match w {
            Wanted::Item(k) => self.s.data.items[*k].price.max(1),
            Wanted::Function(f) => self
                .s
                .data
                .items
                .iter()
                .filter(|item| item.can(f))
                .map(|item| item.price.max(1))
                .min()
                .unwrap_or(1),
        }
    }

    pub(crate) fn market_has_wanted(&self, room: Id, list: &[Wanted]) -> bool {
        let Some(shelf) = self.shelf(room) else {
            return false;
        };
        list.iter().any(|wanted| match wanted {
            Wanted::Item(k) => self.s.container_inventory[shelf][*k].count > 0,
            Wanted::Function(f) => self
                .things_at(Place::Stored(shelf))
                .into_iter()
                .any(|thing| self.can_do(thing, f)),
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
    pub(super) fn shop(&mut self, i: Id, chore: &Chore) -> String {
        let here = self.get(i).room;
        let Some(shelf) = self.shelf(here) else {
            return "found the shop shut".into();
        };
        if self.specialty_shop_open(here) == Some(false) {
            return format!("found {} shut", self.s.data.rooms[here].name);
        }
        let mut list = self.shopping_list(i);
        if self.s.data.rooms[here].key == "bay-market"
            && let Some(salt) = self.alder_salt_needed(i)
        {
            list.retain(|want| !matches!(want, Wanted::Item(item) if *item == salt));
            list.insert(0, Wanted::Item(salt));
        }
        let mut bought = vec![];
        let mut missed = vec![];
        for w in list {
            let price = self.price_of(&w);
            if self.get(i).money < price {
                missed.push("could not pay".to_string());
                break;
            }
            match w {
                Wanted::Item(k) => {
                    if self.s.container_inventory[shelf][k].count == 0 {
                        missed.push(format!(
                            "no {} on the shelf",
                            self.s.data.items[k].name.to_lowercase()
                        ));
                        continue;
                    }
                    if self.personal_item_count(i) >= self.carried_capacity(i).max(4)
                        || self.get(i).inventory[k].count >= self.s.data.items[k].stack
                        || !self.pay_shop(i, here, price)
                    {
                        break;
                    }
                    self.s.container_inventory[shelf][k].count -= 1;
                    self.edit(i).inventory[k].count += 1;
                    self.s.stats.bought += 1;
                    bought.push(self.s.data.items[k].name.to_lowercase());
                    let note = format!(
                        "{} bought {} for {price}",
                        self.s.data.people[i].name, self.s.data.items[k].name
                    );
                    self.log(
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
                }
                Wanted::Function(f) => {
                    let found = self
                        .things_at(Place::Stored(shelf))
                        .into_iter()
                        .filter(|&t| self.can_do(t, &f))
                        .min_by_key(|&t| {
                            (self.price_of(&Wanted::Item(self.thing_item(t).unwrap())), t)
                        });
                    let Some(t) = found else {
                        missed.push(format!("nothing to {f} with on the shelf"));
                        continue;
                    };
                    if !self.can_hold(i, t) {
                        break;
                    }
                    let item = self.thing_item(t).unwrap();
                    let price = self.s.data.items[item].price.max(1);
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
        let _ = chore;
        let shop = &self.s.data.rooms[here].name;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nessa_walks_to_bay_for_salt() {
        let mut sim = Sim::new(42, VILLAGE);
        let data = &sim.s.data;
        let nessa = data
            .people
            .iter()
            .position(|p| p.name == "Nessa Sill")
            .unwrap();
        let home = data.people[nessa].home;
        let room = |key| data.rooms.iter().position(|r| r.key == key).unwrap();
        let yard = room("alder-road-yard");
        let pantry = room("alder-pantry");
        let market = room("bay-market");
        let salt = data.item_id("coarse-salt").unwrap();
        let shelf = sim.shelf(market).unwrap();
        let shop = data.chores.iter().position(|c| c.kind == "shop").unwrap();

        let route = data.route_for(nessa, home, market).unwrap();
        assert!(route.contains(&yard));
        assert!(
            data.rooms[yard].trail.len() > 2,
            "expected the regional road"
        );
        assert_eq!(sim.stores_of(home, salt), 0);
        assert!(!sim.market_has_wanted(pantry, &[Wanted::Item(salt)]));

        let mut bought = false;
        let mut trace = Vec::new();
        for now in (30..=7 * 1440).step_by(30) {
            sim.advance(now);
            bought |= sim.s.events.iter().any(|e| {
                e.actor == nessa
                    && e.room == market
                    && e.kind == "bought"
                    && matches!(e.payload, Payload::Item { item, container: Some(c), .. }
                        if item == salt && c == shelf)
            });
            if bought && sim.stores_of(home, salt) > 0 {
                break;
            }
            let a = sim.get(nessa);
            let data = &sim.s.data;
            let shop = &data.chores[shop];
            let local_shop = shop.venue_room.get(data.district(a.room)).copied();
            let salt_trip =
                local_shop.and_then(|room| sim.alder_salt_shop(nessa, room, shop.minutes));
            let offers: Vec<_> = sim
                .chore_offers(nessa)
                .into_iter()
                .filter(|offer| offer.room == market || data.chores[offer.chore].kind == "store")
                .map(|offer| (&data.chores[offer.chore].kind, offer.room, offer.score))
                .collect();
            trace.push(format!(
                "m{now} {} {:?} plan={:?} task={:?} hunger={} fatigue={} money={} load={}/{} salt(shelf/carried/home)={}/{}/{} local={:?} market_open={} walk={:?}/{:?} workday={:?} leisure={:?} free_day={} salt_trip={salt_trip:?} chores={offers:?}",
                data.rooms[a.room].key,
                a.act,
                a.plan.as_ref().map(|p| (p.act, p.to, p.chore)),
                a.task.as_ref().map(|task| task.chore),
                a.hunger,
                a.fatigue,
                a.money,
                sim.personal_item_count(nessa),
                sim.carried_capacity(nessa).max(4),
                sim.s.container_inventory[shelf][salt].count,
                sim.carried_count(nessa, salt),
                sim.stores_of(home, salt),
                local_shop.map(|room| &data.rooms[room].key),
                sim.specialty_shop_open(market) == Some(true),
                sim.walk_estimate(nessa, a.room, market),
                sim.walk_estimate(nessa, market, home),
                sim.workday(nessa),
                sim.leisure_hour(nessa),
                sim.free_day(),
            ));
        }
        if !bought || sim.stores_of(home, salt) == 0 {
            eprintln!("{}", trace.join("\n"));
        }
        assert!(bought, "Nessa never bought salt at Lantern Bay Market");
        assert!(
            sim.stores_of(home, salt) > 0,
            "the salt did not reach Sill House"
        );

        let mut control = Sim::new(42, VILLAGE);
        control.edit(nessa).money = 10;
        control.s.clock.now = 1140;
        assert_eq!(control.alder_salt_shop(nessa, pantry, 20), None);
        control.s.clock.now = 1020;
        assert_eq!(control.alder_salt_shop(nessa, pantry, 20), Some(market));
        control.s.container_inventory[shelf][salt].count = 0;
        assert_eq!(control.alder_salt_shop(nessa, pantry, 20), None);
    }
}
