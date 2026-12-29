// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Towing: a short rope from the hook under the rover's tail to the ring
//! on a sled's nose. A rope only pulls. It does nothing while it is slack,
//! so a sled runs up behind a rover that brakes, trails round a bend,
//! slides down a bank sideways and has to be shoved, not steered, when the
//! rover backs up. What rides on the sled is loose and stays loose.
//!
//! Hitching is done by driving: back the hook up to the ring and it takes.
//! Letting go is the driver's to ask for (`Game::cast_off`), and a rope
//! hauled far past its length slips the hook by itself.

use crate::cargo::{Item, ItemKind};
use crate::rover::Rover;
use glam::Vec3;

/// Length of the rope, hook to ring, m. Keep the pull near level at
/// this short reach so taking up slack does not lift the runners.
pub const ROPE: f32 = 0.28;
/// How near the hook has to come to the ring to take it, m.
pub const CATCH: f32 = 0.17;
/// The ring has to come this far clear of the hook before it can catch again.
const CLEAR: f32 = 0.30;
/// The rope as a spring, N/m, and what it loses to stretching, N s/m.
const STIFF: f32 = 3200.0;
const DAMP: f32 = 170.0;
/// Stretched this far past its length the ring slips the hook, m.
const SLIPS: f32 = 0.45;
/// Farther apart than this the two were not pulled apart, they were moved.
const GONE: f32 = 3.0;

/// What has just happened to the hitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Hitched(usize),
    /// The rope was hauled off the hook.
    Slipped(usize),
}

/// The hook under the tail, and what is on it.
#[derive(Clone, Debug, Default)]
pub struct Tow {
    /// What a save calls the thing on the hook.
    pub(crate) tag: Option<String>,
    /// Where that thing is in the game's list, once it has been looked up.
    item: Option<usize>,
    /// The ring was just let go and has not come clear of the hook yet.
    pub(crate) spent: bool,
    /// How hard the rope is pulling right now, N.
    pub tension: f32,
}

/// Can this kind of thing be towed?
pub fn towable(kind: ItemKind) -> bool {
    kind == ItemKind::Sled
}

/// The hook under the rover's tail, in the world.
pub fn hook(rover: &Rover) -> Vec3 {
    rover.pos + rover.rot * hook_local(rover)
}

/// The same in the rover's own frame.
pub fn hook_local(rover: &Rover) -> Vec3 {
    let (h, o) = (rover.spec.body_half, rover.spec.body_offset);
    o + Vec3::new(0.0, -h.y + 0.025, rover.spec.end(crate::kit::End::Tail) + 0.035)
}

/// The ring on the nose of a towable thing, in its own frame.
pub fn ring_local(item: &Item) -> Vec3 {
    Vec3::new(0.0, 0.09, -item.half.z - 0.02)
}

/// The ring in the world.
pub fn ring(item: &Item) -> Vec3 {
    item.pos + item.rot * ring_local(item)
}

impl Tow {
    /// Resolve the saved ring before the player can inspect or release it.
    pub(crate) fn restore_ring(&mut self, items: &[Item]) {
        if let Some(tag) = &self.tag {
            self.item = items.iter().position(|it| it.tag == tag.as_str() && towable(it.kind));
            if self.item.is_none() {
                self.tag = None;
            }
        }
    }

    /// The thing on the hook.
    pub fn item(&self) -> Option<usize> {
        self.item
    }

    /// Take the ring off the hook. Returns what was on it.
    pub fn let_go(&mut self) -> Option<usize> {
        let was = self.item();
        self.tag = None;
        self.item = None;
        self.tension = 0.0;
        self.spent = true;
        was
    }

    /// One step of the rope: pull the two together if it is taut, catch a
    /// ring the hook has been backed up to, and let go of one that has been
    /// carried off. `held` is what the claw has hold of.
    pub fn step(&mut self, rover: &mut Rover, items: &mut [Item], held: Option<usize>) -> Option<Change> {
        self.tension = 0.0;
        let at = hook(rover);
        let Some(i) = self.item() else {
            return self.catch(rover, items, held, at);
        };
        let it = &mut items[i];
        let to = ring(it) - at;
        let len = to.length();
        // Lifted away in somebody's hands or the claw, or moved outright.
        if it.carried || held == Some(i) || !len.is_finite() || len > ROPE + GONE {
            self.let_go();
            return None;
        }
        let stretch = len - ROPE;
        if stretch > SLIPS {
            self.let_go();
            return Some(Change::Slipped(i));
        }
        if stretch > 0.0 {
            let n = to / len;
            let p = at + to;
            let parting = (it.point_vel(p) - rover.point_vel(at)).dot(n);
            let pull = (STIFF * stretch + DAMP * parting).clamp(0.0, 1500.0);
            self.tension = pull;
            rover.shove(at, n * pull);
            it.shove(p, -n * pull);
        }
        None
    }

    fn catch(&mut self, rover: &Rover, items: &[Item], held: Option<usize>, at: Vec3) -> Option<Change> {
        let nearest = items
            .iter()
            .enumerate()
            .filter(|(i, it)| towable(it.kind) && !it.carried && held != Some(*i))
            .map(|(i, it)| (i, ring(it).distance(at)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, away)) = nearest else {
            self.spent = false;
            return None;
        };
        if self.spent {
            self.spent = away < CLEAR;
            return None;
        }
        let it = &items[i];
        // Backed up to it, or stood there while it was pushed up: not driven past.
        // Met too fast the ring jumps past, but shoved along by the tail it
        // is as good as still, however fast the two of them are going.
        let passing = (rover.point_vel(at) - it.point_vel(ring(it))).length();
        let steady = rover.up().y > 0.7 && (it.rot * Vec3::Y).y > 0.7 && rover.speed() < 0.3 && passing < 3.0 && !rover.flooded;
        if away < CATCH && steady {
            self.tag = Some(it.tag.to_string());
            self.item = Some(i);
            return Some(Change::Hitched(i));
        }
        None
    }
}
