// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;

pub use crate::kit::Kit as State;
/// What is on the rover and at which end. A save from before fittings came
/// off has none of this, and its rover has everything on.
pub(super) type Saved = Option<Bolted>;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Bolted {
    Laid {
        fitted: Vec<String>,
        #[serde(default)]
        layout: crate::kit::Layout,
    },
    /// From before the crane came off or anything changed ends.
    Tags(Vec<String>),
}

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::stock()
}

pub(super) fn save(kit: &State) -> Saved {
    Some(Bolted::Laid { fitted: kit.fitted.clone(), layout: kit.layout })
}

pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut kit = new(world, clock);
    if let Some(saved) = saved {
        let fitted = match saved {
            Bolted::Laid { fitted, layout } => {
                kit.layout = layout;
                fitted
            }
            Bolted::Tags(fitted) => fitted,
        };
        // A fitting this build no longer has drops out of the list.
        kit.fitted = fitted.into_iter().filter(|t| crate::kit::tag_fitting(t).is_some()).collect();
    }
    kit
}
