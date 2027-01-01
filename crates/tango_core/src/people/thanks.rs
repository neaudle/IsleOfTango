// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Thanking the rover. A thing it has carried, or stopped from rolling away,
//! remembers that (`Item::favour`). Whoever then gets their hands on it
//! thanks the rover, if it is still about, whatever the thing is and whatever
//! they want it for. If it goes straight to where it was wanted and nobody has to
//! touch it, whoever is near enough to have seen does.
//!
//! So nothing that people do with things needs a wave of its own.

use super::*;
use crate::game::Game;

/// Something the rover only touched is still its doing for this long, s.
const LATELY: f32 = 12.0;
/// How far off a rover still gets thanked, m.
const SIGHT: f32 = 20.0;
/// Seconds of waving.
const WAVE: f32 = 2.0;

/// Up against the side of a rover, or one of its wheels.
fn against(rover: &Rover, it: &Item) -> bool {
    let q = rover.rot.inverse() * (it.pos - rover.pos) - rover.spec.body_offset;
    let half = rover.spec.body_half + Vec3::new(0.08, 0.15, 0.03);
    (q.abs() - half).max(Vec3::ZERO).length() < it.half.y + 0.04
}

/// Remember what the rover has to do with, this step. `aboard` is whether it has
/// hold of a thing.
pub(crate) fn credit(items: &mut [Item], rover: &Rover, aboard: impl Fn(&[Item], usize) -> bool, dt: f32) {
    for i in 0..items.len() {
        let it = &items[i];
        if it.carried {
            continue;
        }
        let near = it.pos.distance_squared(rover.pos) < 9.0;
        let favour = if near && aboard(items, i) {
            f32::MAX
        } else if near && (it.favour > 0.0 || it.vel.length().max(rover.vel.length()) > 0.3) && against(rover, it) {
            it.favour.max(LATELY)
        } else {
            (it.favour - dt).max(0.0)
        };
        items[i].favour = favour;
    }
}

pub(super) fn wave(p: &mut Resident) {
    p.wave = p.wave.max(WAVE);
}

/// Thank it, and remember it (`news`).
pub(super) fn say(p: &mut Resident) {
    wave(p);
    (p.news.thankful, p.news.word) = (true, true);
}

/// Whatever they have in their hands now, was that the rover's doing?
pub(super) fn receive(p: &mut Resident, items: &mut [Item], rover: &Rover) {
    let Some(it) = p.carrying.and_then(|k| items.get_mut(k)) else { return };
    // Carried here, and not only nudged on its way.
    it.brought |= it.favour > LATELY;
    if std::mem::take(&mut it.favour) > 0.0 && rover.pos.distance(p.pos) < SIGHT {
        say(p);
    }
}

impl Game {
    /// Whether the rover has this with it or has had it, and nobody has made use of it since. What it
    /// knocked off a wall does not count until Chompy has taken it up.
    pub(crate) fn brought(&self, item: usize) -> bool {
        let it = &self.items[item];
        !self.siding.wrong(item) && (it.brought || it.favour > LATELY || self.aboard(item))
    }

    /// This thing has got to where it was wanted without anybody's hands on it.
    pub(crate) fn good_turn(&mut self, item: usize) {
        let it = &mut self.items[item];
        let at = it.pos;
        if std::mem::take(&mut it.favour) == 0.0 || self.rover.pos.distance(at) > SIGHT {
            return;
        }
        let gap = |p: &Resident| p.pos.distance(at);
        let saw = self.people.iter_mut().filter(|p| p.outdoors() && p.free() && p.carrying.is_none() && gap(p) < SIGHT);
        if let Some(p) = saw.min_by(|a, b| gap(a).total_cmp(&gap(b))) {
            say(p);
        }
    }
}
