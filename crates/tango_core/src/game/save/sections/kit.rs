// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::kit::{Ends, Layout};
use crate::loom::{Feed, Loom, MotorLead, Wire};
use crate::sense::{Input, Lead, Sense};
use crate::world::World;
use std::collections::BTreeMap;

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
        /// Written since the axles, the drive and the battery came off.
        #[serde(default)]
        frame_apart: bool,
        /// What is in the rover's own battery while it is off, Wh.
        #[serde(default)]
        own_wh: f32,
        /// What is in the generator's tank, ml.
        #[serde(default = "brimful")]
        fuel_ml: f32,
        /// Which terminal each wire of the loom ends on, by name.
        #[serde(default)]
        loom: BTreeMap<String, Option<String>>,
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

fn brimful() -> f32 {
    crate::engine::TANK_ML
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
    let mut loom: BTreeMap<_, _> = Wire::ALL.map(|w| (w.key().to_owned(), kit.loom.feed(w).map(|f| f.key().to_owned()))).into();
    loom.insert("motor".into(), Some(kit.loom.motor.key().into()));
    loom.extend(Input::ALL.map(|i| (i.key().to_owned(), kit.loom.lead(i).key().map(String::from))));
    Some(Bolted::Laid { fitted: kit.fitted.clone(), layout: Laid::Holes(kit.layout), pack_wh: kit.pack_wh, rear_apart: true, frame_apart: true, own_wh: kit.own_wh, fuel_ml: kit.fuel_ml, loom })
}

/// A wire or terminal this build does not know is passed over, and a wire
/// the save does not mention is where the depot puts it.
fn strung(saved: &BTreeMap<String, Option<String>>) -> Loom {
    let mut loom = Loom::default();
    for (wire, end) in saved {
        if wire == "motor" {
            loom.motor = MotorLead::ALL.into_iter().find(|m| Some(m.key()) == end.as_deref()).unwrap_or_default();
            continue;
        }
        if let Some(input) = Input::of(wire) {
            // A sensor this build does not know leaves the lead where the depot puts it.
            loom.connect(input, end.as_deref().map_or(Lead::Off, |key| Sense::of(key).map_or(Lead::Auto, Lead::On)));
            continue;
        }
        let feed = end.as_deref().map(Feed::of);
        if let (Some(wire), None | Some(Some(_))) = (Wire::of(wire), feed) {
            _ = loom.wire(wire, feed.flatten());
        }
    }
    loom
}

pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut kit = new(world, clock);
    let apart = matches!(saved, Some(Bolted::Laid { rear_apart: true, .. }));
    let whole = !matches!(saved, Some(Bolted::Laid { frame_apart: true, .. }));
    if let Some(saved) = saved {
        let fitted = match saved {
            Bolted::Laid { fitted, layout, pack_wh, own_wh, fuel_ml, loom, .. } => {
                kit.loom = strung(&loom);
                kit.own_wh = own_wh; // Rescaled and bounded with the fitted batteries in Game::load.
                kit.fuel_ml = fuel_ml.clamp(0.0, crate::engine::TANK_ML);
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
    if whole {
        // Nobody could take these off then.
        kit.fitted.retain(|t| !crate::kit::RUNNING.contains(&t.as_str()));
        kit.fitted.extend(crate::kit::RUNNING.map(String::from));
    }
    if !apart {
        // Every rover had all four wheels driven then.
        kit.fitted.push("kit-rear".into());
    }
    kit
}
