//! What a household is short of, what it costs, and buying it off the
//! shelf. Split from `chores.rs`; the chore mechanism calls in.

use super::*;

impl Sim {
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
            if let Some(k) = self.s.data.item_id(key)
                && self.stores_of(home, k) == 0
                && self.carried_count(i, k) == 0
            {
                list.push(Wanted::Item(k));
            }
        }
        list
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
        let list = self.shopping_list(i);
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
        if bought.is_empty() {
            format!(
                "went to the shop and came away empty-handed ({})",
                missed.join("; ")
            )
        } else if missed.is_empty() {
            format!("bought {} at the shop", bought.join(", "))
        } else {
            format!(
                "bought {} at the shop ({})",
                bought.join(", "),
                missed.join("; ")
            )
        }
    }
}
