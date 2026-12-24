//! A hungry passenger turned back by wind can get a packed meal from a
//! neighbor at the landing, if someone there speaks up for them.
use super::*;

impl Sim {
    pub(super) fn recruit_meal_at_landing(&mut self, stranded: Id) -> Option<Id> {
        let passenger = self.get(stranded);
        if self.s.data.people[stranded].machine.is_some()
            || passenger.hunger < 360
            || self.carried_meal(stranded).is_some()
        {
            return None;
        }
        let room = passenger.room;
        let origin = passenger.cause;
        let local = |i: Id| i != stranded && self.s.data.people[i].machine.is_none();
        let witness = self.present[room]
            .iter()
            .copied()
            .filter(|&i| {
                local(i)
                    && self.get(i).act != Work
                    && self.available(i)
                    && self.carried_meal(i).is_none()
            })
            .max_by_key(|&i| {
                let trust = self.get(i).bonds.get(&stranded).map_or(0, |b| b.trust);
                (trust, self.s.data.people[i].community, std::cmp::Reverse(i))
            })?;

        // Ask relatives and acquaintances first. Someone occupied at the
        // landing can answer without interrupting their work or meal.
        let mut neighbors: Vec<_> = self.present[room]
            .iter()
            .copied()
            .filter(|&i| {
                local(i) && i != witness && !matches!(self.get(i).act, Travel | Sleep | Wake)
            })
            .filter_map(|i| self.carried_meal(i).map(|item| (i, item)))
            .collect();
        neighbors.sort_by_key(|&(i, _)| {
            let trust = self.get(witness).bonds.get(&i).map_or(0, |b| b.trust);
            let kin = self.s.data.people[witness].home == self.s.data.people[i].home;
            (std::cmp::Reverse((kin, trust)), i)
        });

        let mut previous = origin;
        for (helper, item) in neighbors.into_iter().take(2) {
            self.edit(witness).last_chat = self.s.clock.now;
            let names = &self.s.data.people;
            let ask = self.log(
                witness,
                "harbor-help",
                "asked",
                Some(helper),
                format!(
                    "{} asked {} to share lunch with {} after the ferry was suspended.",
                    names[witness].name, names[helper].name, names[stranded].name,
                ),
                Payload::HarborHelp { stranded, item },
                vec![previous],
            );
            let neighbor = self.get(helper);
            let reason = if neighbor.act == Work {
                Some("still on shift")
            } else if !self.available(helper) || neighbor.packed.is_some() {
                Some("busy")
            } else if neighbor.hunger >= 300 {
                Some("saving lunch for themself")
            } else if neighbor
                .bonds
                .get(&stranded)
                .is_some_and(|b| b.rift.is_some())
            {
                Some("still upset with them")
            } else {
                None
            };
            if let Some(reason) = reason {
                self.s.stats.help_declined += 1;
                previous = self.log(
                    helper,
                    "harbor-help",
                    "refused",
                    Some(witness),
                    format!(
                        "{} declined to share lunch ({reason}).",
                        self.s.data.people[helper].name
                    ),
                    Payload::HarborHelp { stranded, item },
                    vec![ask],
                );
                continue;
            }

            if self.get(helper).inventory[item].count > 0 {
                self.edit(helper).inventory[item].count -= 1;
            } else {
                let bag = self
                    .bag_with(helper, item)
                    .expect("the neighbor carries this meal");
                self.s.container_inventory[bag][item].count -= 1;
            }
            self.edit(stranded).inventory[item].count += 1;
            self.s.stats.help_outcomes += 1;
            let event = self.log(
                helper,
                "harbor-help",
                "handoff",
                Some(stranded),
                format!(
                    "{} gave {} a packed {} at the landing.",
                    self.s.data.people[helper].name,
                    self.s.data.people[stranded].name,
                    self.s.data.items[item].name,
                ),
                Payload::HarborHelp { stranded, item },
                vec![ask],
            );
            self.edit(stranded).cause = event;
            let bond = self.edit(stranded).bonds.entry(helper).or_default();
            bond.trust = (bond.trust + 3).min(40);
            bond.familiar += 1;
            bond.cause = event;
            self.s.stats.changes += 1;
            return Some(item);
        }
        None
    }

}
