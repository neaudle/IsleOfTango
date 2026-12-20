//! Resolve the fictional rules of inheritance in the saved resident roster.

use super::*;
use std::cmp::Reverse;

impl Content {
    pub(super) fn resolve_family(&mut self) -> Result<(), String> {
        // Saves written before body keys were retained used this catalog order.
        const LEGACY_KEYS: [&str; 8] = [
            "human",
            "engineered-otter",
            "engineered-wolf",
            "engineered-fox",
            "engineered-seal",
            "engineered-bear",
            "engineered-lynx",
            "icon",
        ];
        for (body, key) in self.bodies.iter_mut().zip(LEGACY_KEYS) {
            if body.key.is_empty() {
                body.key = key.into();
            }
        }

        for (id, p) in self.people.iter().enumerate() {
            let parents = &p.family.parents;
            let caregivers = &p.family.caregivers;
            let valid_links = |links: &[Id]| {
                links.iter().enumerate().all(|(at, &relative)| {
                    relative < self.people.len()
                        && relative != id
                        && !links[..at].contains(&relative)
                })
            };
            if parents.len() > 2
                || !valid_links(parents)
                || !valid_links(caregivers)
                || (!parents.is_empty() && p.machine.is_some())
                || parents.iter().any(|&parent| {
                    let parent = &self.people[parent];
                    // The age ordering also rules out ancestry cycles.
                    parent.age <= p.age || parent.machine.is_some()
                })
            {
                return Err(format!("invalid family links for resident {id}"));
            }
        }

        let mut by_age: Vec<Id> = (0..self.people.len()).collect();
        by_age.sort_unstable_by_key(|&id| Reverse(self.people[id].age));
        for id in by_age {
            let parents = &self.people[id].family.parents;
            if parents.is_empty() {
                self.people[id].inherited_from = None;
            } else {
                if parents
                    .iter()
                    .any(|&parent| self.bodies[self.people[parent].body].key == "icon")
                {
                    return Err(format!("Icon body cannot be inherited by resident {id}"));
                }
                // A body plan and its compatible tone travel together. The
                // resident ID picks a line once, independent of time, save
                // order, parent listing order, and the simulation RNG.
                let parent = if parents.len() == 1 || id % 2 == 0 {
                    *parents.iter().min().unwrap()
                } else {
                    *parents.iter().max().unwrap()
                };
                let source = &self.people[parent];
                let body = source.body;
                let founder = source.body_tone_source();
                self.people[id].body = body;
                self.people[id].inherited_from = Some((parent, founder));
            }
            let p = &self.people[id];
            if p.body >= self.bodies.len() {
                return Err(format!("missing or invalid body for resident {id}"));
            }
        }
        Ok(())
    }
}
