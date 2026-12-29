// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::panel::{CLICKS, Lead, Relay};
use crate::world::World;

pub use crate::panel::Panel as State;

/// Leads by name, so one this build has never heard of is only a loose wire.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Wired {
    holes: Vec<Vec<String>>,
    #[serde(default)]
    blower: bool,
    #[serde(default)]
    lock: bool,
    #[serde(default)]
    no_dusk: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    relays: Vec<Coil>,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Coil {
    sense: Option<String>,
    works: Vec<String>,
    dial: u8,
    below: bool,
    off: bool,
    shut: bool,
}

impl Default for Coil {
    fn default() -> Self {
        Coil { sense: None, works: Vec::new(), dial: CLICKS / 2, below: false, off: false, shut: false }
    }
}

pub(super) type Saved = Option<Wired>;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(panel: &State) -> Saved {
    let named = |hole: &Vec<Lead>| hole.iter().map(|l| l.key().to_string()).collect();
    let coil = |r: &Relay| Coil { sense: r.sense.map(|l| l.key().into()), works: named(&r.works), dial: r.dial, below: r.below, off: r.off, shut: r.shut };
    let relays = panel.relays.iter().map(coil).collect();
    Some(Wired { relays, holes: panel.holes.iter().map(named).collect(), blower: panel.blower, lock: panel.lock, no_dusk: panel.no_dusk })
}

pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut panel = new(world, clock);
    let Some(saved) = saved else { return panel };
    panel.holes.iter_mut().for_each(Vec::clear);
    (panel.blower, panel.lock, panel.no_dusk) = (saved.blower, saved.lock, saved.no_dusk);
    panel.fit(saved.holes.len() > crate::panel::HOLES);
    for (k, hole) in saved.holes.iter().enumerate() {
        for lead in hole.iter().filter_map(|key| Lead::of(key)) {
            // One that no longer goes there is left off.
            _ = panel.wire(lead, Some(k));
        }
    }
    panel.fit_relays(!saved.relays.is_empty());
    for (k, coil) in saved.relays.iter().enumerate().take(panel.relays.len()) {
        let sense = coil.sense.as_deref().and_then(Lead::of).filter(|l| !l.switched());
        panel.relays[k] = Relay { sense, dial: coil.dial.min(CLICKS), below: coil.below, off: coil.off, shut: coil.shut, ..Relay::default() };
        for lead in coil.works.iter().filter_map(|key| Lead::of(key)) {
            _ = panel.wire_relay(lead, k);
        }
    }
    panel
}
