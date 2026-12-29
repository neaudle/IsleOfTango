// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::kit::{Ends, Layout};
use crate::world::World;

pub use crate::kit::Kit as State;
/// What is on the rover and where. A save from before fittings came off has
/// none of this, and its rover has everything on.
pub(super) type Saved = Option<Bolted>;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Bolted {
    Laid {
        fitted: Vec<String>,
        #[serde(default)]
        layout: Laid,
        /// What is in the second pack while it is off the rover, Wh.
        #[serde(default = "found")]
        pack_wh: f32,
        /// Written since the back wheels' drive has been a part of its own.
        #[serde(default)]
        rear_apart: bool,
    },
    /// From before the crane came off or anything could be moved.
    Tags(Vec<String>),
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Laid {
    Holes(Layout),
    /// From when there was one place at the nose and one at the tail.
    Ends(Ends),
}

fn found() -> f32 {
    crate::power::FOUND_WH
}

impl Default for Laid {
    fn default() -> Self {
        Laid::Holes(Layout::default())
    }
}

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::stock()
}

pub(super) fn save(kit: &State) -> Saved {
    Some(Bolted::Laid { fitted: kit.fitted.clone(), layout: Laid::Holes(kit.layout), pack_wh: kit.pack_wh, rear_apart: true })
}

pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut kit = new(world, clock);
    let apart = matches!(saved, Some(Bolted::Laid { rear_apart: true, .. }));
    if let Some(saved) = saved {
        let fitted = match saved {
            Bolted::Laid { fitted, layout, pack_wh, .. } => {
                kit.pack_wh = pack_wh.clamp(0.0, crate::power::PACK_WH);
                kit.layout = match layout {
                    Laid::Holes(layout) => layout,
                    Laid::Ends(ends) => ends.holes(&fitted),
                };
                fitted
            }
            Bolted::Tags(fitted) => fitted,
        };
        // A fitting this build no longer has drops out of the list.
        kit.fitted = fitted.into_iter().filter(|t| crate::kit::tag_fitting(t).is_some()).collect();
    }
    if !apart {
        // Every rover had all four wheels driven then.
        kit.fitted.push("kit-rear".into());
    }
    kit
}
