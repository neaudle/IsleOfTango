// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Obstacle numbers change when scenery is added. Keep the plot name across street
//! edits, and the doorstep for unnamed houses and saves made before names were kept.
use super::*;
use crate::world::Look;
use std::borrow::Cow;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
pub(super) struct Addresses {
    doors: BTreeMap<usize, Vec2>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    names: BTreeMap<usize, Cow<'static, str>>,
}

impl Addresses {
    pub(super) fn of(world: &World) -> Self {
        let mut doors = BTreeMap::new();
        let mut names = BTreeMap::new();
        for (h, ob) in world.obstacles.iter().enumerate().filter(|(_, o)| o.look == Look::House) {
            doors.insert(h, crate::homes::doorstep(ob));
            if let Some(plot) = world.plot_of(ob).filter(|p| !p.name.is_empty()) {
                names.insert(h, Cow::Borrowed(plot.name));
            }
        }
        Self { doors, names }
    }

    /// An old checkpoint with identical doors still qualifies for exact resume.
    pub(super) fn unchanged(&self, world: &World) -> bool {
        let current = Self::of(world);
        self.doors == current.doors && (self.names.is_empty() || self.names == current.names)
    }

    pub(super) fn now(&self, world: &World) -> BTreeMap<usize, usize> {
        let current = Self::of(world);
        let by_name: BTreeMap<_, _> = current.names.iter().map(|(&h, name)| (name, h)).collect();
        self.doors.iter().filter_map(|(&old, &door)| {
            let house = match self.names.get(&old) {
                // A replacement on the same site must not inherit the old house's past.
                Some(name) => *by_name.get(name)?,
                None => {
                    let h = crate::homes::house_at(world, door)?;
                    if !self.names.is_empty() && current.names.contains_key(&h) {
                        return None;
                    }
                    h
                }
            };
            Some((old, house))
        }).collect()
    }
}
