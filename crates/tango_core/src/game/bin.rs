// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tool bin: an open box on the lid that small things stand in, end up,
//! one beside the next. Chompy puts away what it is holding and takes out
//! what the driver asks for. A thing goes in if it is narrow enough to stand
//! there, there is room left beside the others and the bin can bear it. What
//! is in it is weighed where it stands, goes along with the bin when that is
//! taken off, and cannot slide out.
//!
//! The things stay things. They are drawn standing in it, and each one is
//! still itself to whoever is waiting for it.

use super::{Event, Game};
use crate::arm::Held;
use crate::cargo::{Item, ItemKind};
use crate::chompy::Task;
use crate::drift::AWAY;
use crate::game::events::BinEvent::{In, Out};
use crate::game::hammer::Mark;
use crate::inspect::{cap, thing};
use crate::kit::Fitting;
use crate::rover::{GRAVITY, STEP};
use glam::{Mat3, Quat, Vec3};

/// The room inside, along the bin and across it, m.
pub const LONG: f32 = 0.25;
pub const DEEP: f32 = 0.152;
/// How thick its floor is, and how much is left between two things, m.
const FLOOR: f32 = 0.008;
const GAP: f32 = 0.006;
/// The most it bears, kg.
pub const BEARS: f32 = 8.0;
/// How far under the top of a thing Chompy takes hold of it, m.
const BEAK: f32 = 0.03;
/// How far it can be from where it would like its beak and still manage, m.
const SHORT: f32 = 0.04;

/// Something standing in the bin, and where, from the middle of it. `None`
/// until it has been stood in its place.
#[derive(Clone, Copy, Debug)]
struct Stood {
    item: usize,
    at: Option<(Vec3, Quat)>,
}

#[derive(Clone, Debug, Default)]
pub struct Bin {
    /// What a save said was in it, until the things are there to be found.
    named: Vec<String>,
    tags: Vec<String>,
    inside: Vec<Stood>,
    /// Which of them comes out next.
    pub pick: usize,
    /// The bin and its hammer, in the island's list of things.
    it: Option<usize>,
    hammer: Option<usize>,
    /// On its way out in Chompy's beak, not yet clear of the sides.
    lifting: Option<usize>,
    /// Chompy is on its way down for this one.
    wanted: Option<usize>,
    /// What the hammer is to come down on (`game/hammer.rs`).
    pub mark: Option<Mark>,
}

/// How a thing stands in the bin: how much of its length it takes, half its
/// height, and which way it is turned. `None` if it is too fat to go in.
pub fn stands(kind: ItemKind) -> Option<(f32, f32, Quat)> {
    let half = kind.facts().half.to_array();
    let mut axes = [0, 1, 2];
    axes.sort_by(|&a, &b| half[a].total_cmp(&half[b]));
    let [mut wide, mut deep, tall] = axes;
    if half[deep] * 2.0 > DEEP {
        // The other way round, along the bin.
        (wide, deep) = (deep, wide);
    }
    if half[deep] * 2.0 > DEEP || half[wide] * 2.0 > LONG {
        return None;
    }
    let mut to = [Vec3::ZERO; 3];
    (to[wide], to[tall], to[deep]) = (Vec3::X, Vec3::Y, Vec3::Z);
    if Mat3::from_cols(to[0], to[1], to[2]).determinant() < 0.0 {
        to[deep] = -to[deep];
    }
    Some((half[wide] * 2.0, half[tall], Quat::from_mat3(&Mat3::from_cols(to[0], to[1], to[2]))))
}

impl Bin {
    pub(crate) fn holding(named: Vec<String>, pick: usize) -> Bin {
        Bin { named, pick, ..Default::default() }
    }

    pub(crate) fn tags(&self) -> Vec<String> {
        self.tags.clone()
    }

    /// Find what it holds among the island's things.
    pub(crate) fn restore(&mut self, items: &[Item]) {
        self.it = items.iter().position(|it| it.kind == ItemKind::ToolBin);
        self.hammer = items.iter().position(|it| it.kind == ItemKind::Hammer);
        self.inside.clear();
        if self.it.is_some() {
            for tag in std::mem::take(&mut self.named) {
                let found = items.iter().position(|it| it.tag == tag && Fitting::of(it.kind).is_none() && stands(it.kind).is_some());
                if let Some(item) = found.filter(|i| !self.has(*i)) {
                    self.inside.push(Stood { item, at: None });
                }
            }
        }
        self.relist(items);
    }

    fn relist(&mut self, items: &[Item]) {
        self.tags = self.inside.iter().map(|s| items[s.item].tag.to_string()).collect();
        self.pick = self.pick.min(self.inside.len().saturating_sub(1));
    }

    pub fn has(&self, item: usize) -> bool {
        self.inside.iter().any(|s| s.item == item)
    }

    /// What is in it, in order.
    pub fn things(&self) -> impl ExactSizeIterator<Item = usize> + '_ {
        self.inside.iter().map(|s| s.item)
    }

    /// The one that comes out next.
    pub fn next(&self) -> Option<usize> {
        self.inside.get(self.pick).map(|s| s.item)
    }

    /// How much of its length is taken, m, and what is in it weighs, kg.
    pub fn load(&self, items: &[Item]) -> (f32, f32) {
        self.things().fold((0.0, 0.0), |(long, kg), i| (long + stands(items[i].kind).map_or(0.0, |s| s.0) + GAP, kg + items[i].mass))
    }

    /// Where the `k`th thing in it stands, from the middle of the bin.
    fn slot(&self, items: &[Item], k: usize) -> (Vec3, Quat) {
        let wide = |i: usize| stands(items[i].kind).map_or(0.0, |s| s.0);
        let before: f32 = self.inside[..k.min(self.inside.len())].iter().map(|s| wide(s.item) + GAP).sum();
        let (width, tall, rot) = self.inside.get(k).and_then(|s| stands(items[s.item].kind)).unwrap_or((0.0, 0.0, Quat::IDENTITY));
        (Vec3::new(before + width * 0.5 - LONG * 0.5, FLOOR - ItemKind::ToolBin.facts().half.y + tall, 0.0), rot)
    }

    fn put(&mut self, items: &[Item], item: usize, at: Option<(Vec3, Quat)>) {
        self.inside.push(Stood { item, at });
        self.relist(items);
        self.pick = self.inside.len() - 1;
    }

    fn drop_out(&mut self, items: &[Item], item: usize) {
        self.inside.retain(|s| s.item != item);
        self.relist(items);
    }
}

/// What is in the bin, as a sentence.
pub fn contents(game: &Game) -> String {
    let (_, kg) = game.bin.load(&game.items);
    let things: Vec<String> = game.bin.things().map(|i| thing(game, i)).collect();
    if things.is_empty() { "Nothing in it.".into() } else { format!("In it: {}, {kg:.1} kg.", cap(&things.join(", "))) }
}

impl Game {
    /// This thing is in the tool bin, wherever that is, or half out of it.
    pub fn binned(&self, item: usize) -> bool {
        self.bin.has(item) || self.bin.lifting == Some(item)
    }

    /// Why this could not go in the bin, if it could not.
    pub fn no_room_for(&self, item: usize) -> Option<&'static str> {
        let it = &self.items[item];
        if Fitting::of(it.kind).is_some() {
            return Some("THAT BOLTS ON  it does not go in the bin");
        }
        let Some((width, ..)) = stands(it.kind) else {
            return Some("TOO BIG FOR THE BIN");
        };
        let (long, kg) = self.bin.load(&self.items);
        if long + width > LONG {
            Some("NO ROOM LEFT IN THE BIN")
        } else if kg + it.mass > BEARS {
            Some("TOO HEAVY FOR THE BIN  with what is in it")
        } else {
            None
        }
    }

    /// One button for all of it: Chompy puts away what it is holding, or
    /// takes out the thing that is picked.
    pub fn work_bin(&mut self) -> Result<(), &'static str> {
        const CLOSE: &str = "THE CRANE IS TOO CLOSE TO THE BIN  move one of them with the spanners";
        if !self.rover.spec.bin {
            return Err("NO TOOL BIN ON THE LID");
        }
        if self.arm.foot.is_none() {
            return Err("NO CHOMPY TO REACH INTO THE BIN  it wants the crane");
        }
        if !self.arm.chompy.on {
            return Err("YOU HAVE THE ARM  give it back to Chompy first");
        }
        if self.washer.out {
            return Err("CHOMPY HAS THE WAND  put that away first");
        }
        if self.arm.bite.is_some() || self.rover.tipped() || self.rover.flooded {
            return Err("NOT LIKE THIS");
        }
        if let Some(held) = self.arm.held {
            if self.bin.lifting.is_some() {
                return Ok(());
            }
            if let Some(why) = self.no_room_for(held.item) {
                return Err(why);
            }
            let over = self.over_bin(held).filter(|p| self.arm.solve(&self.rover, *p).is_some()).ok_or(CLOSE)?;
            self.arm.chompy.start(Task::Stow(over));
            return Ok(());
        }
        let item = self.bin.next().ok_or("THE BIN IS EMPTY")?;
        let at = self.beak_for(item).ok_or(CLOSE)?;
        self.bin.wanted = Some(item);
        self.arm.chompy.start(Task::Reach(at));
        Ok(())
    }

    /// Pick the next thing along, or the one before.
    pub fn turn_bin(&mut self, way: i32) {
        let n = self.bin.inside.len() as i32;
        if n > 0 {
            self.bin.pick = (self.bin.pick as i32 + way).rem_euclid(n) as usize;
        }
    }

    /// The middle of the bin, and how it is turned, in the world.
    fn bin_pose(&self) -> Option<(Vec3, Quat)> {
        let it = &self.items[self.bin.it?];
        Some((it.pos, it.rot))
    }

    /// As near to a point as the boom draws in, which over something close
    /// to the crane is a little above it.
    fn beak_at(&self, p: Vec3) -> Vec3 {
        let (arm, r) = (&self.arm, &self.rover);
        let pivot = r.pos + r.rot * (arm.spec.base - Vec3::Y * arm.spec.drop);
        let d = r.rot.inverse() * (p - pivot);
        let near = arm.spec.min_len + 0.004;
        if d.length() >= near {
            return p;
        }
        let up = (near * near - d.x * d.x - d.z * d.z).max(0.0).sqrt();
        pivot + r.rot * Vec3::new(d.x, up.max(d.y), d.z)
    }

    /// Where the beak goes to take this out of the bin.
    fn beak_for(&self, item: usize) -> Option<Vec3> {
        let it = &self.items[item];
        let (_, tall, _) = stands(it.kind)?;
        let top = it.pos + self.rover.up() * (tall - BEAK);
        let at = self.beak_at(top);
        (at.distance(top) < SHORT && self.arm.solve(&self.rover, at).is_some()).then_some(at)
    }

    /// Where the beak goes for what it holds to be just clear of the bin,
    /// over the place it is to have.
    fn over_bin(&self, held: Held) -> Option<Vec3> {
        let (mid, turn) = self.bin_pose()?;
        let it = &self.items[held.item];
        // How it hangs from the beak, and how far below that it reaches.
        let hangs = self.rover.rot.inverse() * it.rot;
        let hold = hangs * Vec3::from(held.anchor);
        let low = hold.y + (Mat3::from_quat(hangs).abs() * it.half).y;
        let (width, ..) = stands(it.kind)?;
        let slot = self.bin.slot(&self.items, self.bin.inside.len()).0;
        let rim = Vec3::new(slot.x + width * 0.5, ItemKind::ToolBin.facts().half.y, 0.0);
        Some(self.beak_at(mid + turn * rim + self.rover.rot * Vec3::new(hold.x, low + 0.012, hold.z)))
    }

    /// Chompy is over the bin with something: it goes in.
    pub(super) fn drop_in_bin(&mut self) {
        let (Some(held), Some((mid, turn))) = (self.arm.held, self.bin_pose()) else { return };
        if self.no_room_for(held.item).is_some() {
            return self.arm.chompy.start(Task::Draw);
        }
        self.arm.open();
        self.arm.chompy.start(Task::Rest);
        let it = &self.items[held.item];
        let at = (turn.inverse() * (it.pos - mid), (turn.inverse() * it.rot).normalize());
        self.bin.put(&self.items, held.item, Some(at));
        self.events.push(Event::Bin(In(held.item)));
    }

    /// Its beak is on the thing that is wanted: that comes up out of the bin.
    pub(super) fn draw_from_bin(&mut self) {
        let Some(item) = self.bin.wanted.take().filter(|i| self.bin.has(*i)) else {
            return self.arm.chompy.start(Task::Rest);
        };
        self.arm.take(&self.items[item], item, &self.rover);
        self.bin.drop_out(&self.items, item);
        self.bin.lifting = Some(item);
        self.arm.chompy.start(Task::Lift(self.arm.grip(&self.rover)));
        self.events.push(Event::Bin(Out(item)));
    }

    /// It is clear of the sides, and hangs in the claw like any load.
    pub(super) fn clear_of_bin(&mut self) {
        if let Some(i) = self.bin.lifting.take() {
            self.items[i].carried = false;
            self.items[i].wake();
        }
        self.arm.chompy.start(Task::Draw);
    }

    /// Last in a step: whatever is in the bin goes where that has gone.
    pub(super) fn step_bin(&mut self) {
        // It never leaves the island: lost in the sea, it is back in the bin.
        if let Some(h) = self.bin.hammer
            && !self.binned(h)
            && self.arm.held.is_none_or(|held| held.item != h)
            && self.items[h].pos.distance(AWAY) < 2.0
            && self.no_room_for(h).is_none()
        {
            self.bin.put(&self.items, h, None);
        }
        let on = self.rover.spec.bin;
        match (self.arm.chompy.task, self.arm.held) {
            (Task::Stow(_), Some(held)) => {
                let over = self.over_bin(held).filter(|_| on);
                self.arm.chompy.task = over.map_or(Task::Draw, Task::Stow);
            }
            (Task::Reach(_), None) => {
                let at = self.bin.wanted.filter(|i| on && self.bin.has(*i)).and_then(|i| self.beak_for(i));
                self.arm.chompy.task = at.map_or(Task::Rest, Task::Reach);
            }
            _ => {}
        }
        if let Some(i) = self.bin.lifting {
            match self.arm.held.filter(|h| h.item == i && on) {
                Some(held) => {
                    // Straight up between the others, whatever the rover does.
                    let grip = self.arm.grip(&self.rover);
                    let rot = (self.arm.claw_rot(&self.rover) * Quat::from_array(held.rel)).normalize();
                    let (vel, ang) = (self.rover.vel, self.rover.ang);
                    let it = &mut self.items[i];
                    (it.pos, it.rot, it.vel, it.ang, it.carried) = (grip - rot * Vec3::from(held.anchor), rot, vel, ang, true);
                    let tall = stands(it.kind).map_or(0.0, |s| s.1);
                    if let (Task::Lift(_), Some((mid, turn))) = (self.arm.chompy.task, self.bin_pose()) {
                        let local = turn.inverse() * (grip - mid);
                        let up = ItemKind::ToolBin.facts().half.y + tall * 2.0 - BEAK + 0.015;
                        self.arm.chompy.task = Task::Lift(mid + turn * Vec3::new(local.x, up, local.z));
                    }
                }
                None => {
                    // Let go of half way out: back down it goes.
                    self.bin.lifting = None;
                    self.bin.put(&self.items, i, None);
                }
            }
        }
        self.keep_bin();
    }

    /// Everything in the bin stands in its place there.
    pub(super) fn keep_bin(&mut self) {
        let Some(b) = self.bin.it else { return };
        let (_, kg) = self.bin.load(&self.items);
        self.items[b].mass = ItemKind::ToolBin.facts().kg + kg;
        let (pos, rot, vel) = (self.items[b].pos, self.items[b].rot, self.items[b].vel);
        for k in 0..self.bin.inside.len() {
            let to = self.bin.slot(&self.items, k);
            let s = &mut self.bin.inside[k];
            let ease = 1.0 - (-14.0 * STEP).exp();
            let (at, turn) = s.at.map_or(to, |(at, turn)| (at.lerp(to.0, ease), turn.slerp(to.1, ease)));
            s.at = Some((at, turn));
            let it = &mut self.items[s.item];
            (it.pos, it.rot, it.vel, it.ang, it.carried) = (pos + rot * at, (rot * turn).normalize(), vel, Vec3::ZERO, true);
        }
    }

    /// What is in it bears down on the lid where the bin stands.
    pub(super) fn weigh_bin(&mut self) {
        if self.rover.spec.bin && let Some((mid, _)) = self.bin_pose() {
            let (_, kg) = self.bin.load(&self.items);
            self.rover.shove(mid, Vec3::NEG_Y * kg * GRAVITY);
        }
    }
}
