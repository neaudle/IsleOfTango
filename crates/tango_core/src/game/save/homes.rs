// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Obstacle numbers change when scenery is inserted. Keep the address of
//! each referenced house, including empty houses somebody might be visiting.
use super::*;
use crate::world::Look;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
pub(super) struct Addresses {
    doors: BTreeMap<usize, Vec2>,
    kitchens: Vec<usize>,
}

impl Addresses {
    pub(super) fn of(game: &Game) -> Result<Self, String> {
        let mut addresses = Self {
            doors: BTreeMap::new(),
            kitchens: game.supper.kitchens.iter().map(|k| k.house).collect(),
        };
        let houses = game.people.iter().flat_map(|p| [p.house, p.guest]).flatten()
            .chain(game.umbrellas.all.iter().map(|u| u.house))
            .chain(game.lit.iter().copied())
            .chain(game.supper.homes())
            .chain(game.berries.homes())
            .chain(game.slates.homes())
            .chain(game.pasts.homes());
        for h in houses {
            let ob = game.world.obstacles.get(h).filter(|o| o.look == Look::House)
                .ok_or("invalid house in island save")?;
            addresses.doors.insert(h, crate::homes::doorstep(ob));
        }
        Ok(addresses)
    }

    pub(super) fn bind(self, game: &mut Game, people: &[Resident]) -> Result<(), String> {
        let mut moved = BTreeMap::new();
        for (old, door) in &self.doors {
            let house = crate::homes::house_at(&game.world, *door).ok_or("saved house is missing")?;
            moved.insert(*old, house);
        }
        let house = |old| moved.get(&old).copied().ok_or("unknown house in island save");
        for (p, original) in game.people.iter_mut().zip(people) {
            p.house = p.house.map(house).transpose()?;
            p.guest = p.guest.map(house).transpose()?;
            if p.house != original.house {
                return Err("resident's home has changed".into());
            }
        }
        for u in &mut game.umbrellas.all {
            u.house = house(u.house)?;
        }
        game.lit = game.lit.iter().copied().map(house).collect::<Result<_, _>>()?;

        let old = self.kitchens.into_iter().map(house).collect::<Result<Vec<_>, _>>()?;
        game.supper.rehouse(&game.world, &old, house)?;
        game.berries.rehouse(house)?;
        game.slates.rehouse(house)?;
        game.pasts.rehouse(house)
    }
}
