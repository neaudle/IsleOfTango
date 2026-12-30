// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Swaps. A household with a rover part it has no use for stands it on a crate
//! by the road, with a slate behind saying in chalk what the house is short of.
//! Whatever turns up by the crate, somebody there comes out for, stacks beside
//! it and rubs off the slate. When the slate is clean the part is there for the
//! taking.
//!
//! What was brought gets used: wood goes back round by the sea, and cabbages by
//! the patch. Every load a swap asks for is something the island has loose, so
//! the way to get one is to know where things are and be able to carry them.
//!
//! To add one: a line in `SWAPS`. Its part is put on the crate by
//! `island/stock/parts.rs` and the slate is drawn by `parts/swap_view.rs` in the
//! game, both from that line.

use crate::cargo::{Item, ItemKind};
use crate::errand::{Errand, Errands};
use crate::game::Game;
use crate::island::{self, saltgrass::FAR_HOUSE};
use crate::people::Put;
use crate::world::{Look, Obstacle, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;

/// One thing somebody would part with.
pub struct Offer {
    /// Whose it is, by the name of the house.
    pub house: &'static str,
    pub part: ItemKind,
    pub tag: &'static str,
    pub wants: &'static [ItemKind],
}

use ItemKind::{Cabbage, Driftwood, Plank};

/// The first is over the road from the depot, for what is on the trailer
/// already. Each after that is further to go or worse to carry. Cabbages are
/// asked for sparingly: of a day only one or two come ripe that the stall has
/// no room for, unless somebody has been bringing the patch kelp.
pub const SWAPS: [Offer; 4] = [
    Offer { house: "Bay Corner", part: ItemKind::TorqueMotor, tag: "torque-motor", wants: &[Driftwood, Driftwood] },
    Offer { house: "Post House", part: ItemKind::GravelTyres, tag: "gravel-tyres", wants: &[Cabbage] },
    Offer { house: "Top Step", part: ItemKind::LeadBoards, tag: "lead-boards", wants: &[Plank, Plank, Plank] },
    Offer { house: FAR_HOUSE, part: ItemKind::RallySprings, tag: "rally-springs", wants: &[Cabbage, Cabbage] },
];

/// Half the size of the crate, m.
const CRATE: Vec3 = Vec3::new(0.34, 0.16, 0.26);
/// Whatever is this near it has been brought to it, m.
const HERE: f32 = 5.0;
/// From how far off a neighbour comes to help, if the house is empty, m.
const NEIGHBOURS: f32 = 60.0;
/// Minutes of the day anybody comes out to see.
const AWAKE: std::ops::Range<f32> = 390.0..1350.0;
/// How long the household takes to get through one of what it was brought,
/// island seconds.
const LASTS: f64 = 5.0 * 3600.0;
/// Nobody sees a thing go from the stack if the rover is this far off, m.
const UNSEEN: f32 = 40.0;

/// Where to stand the crates, on this island as furnished so far: on level
/// ground between the house and its road, clear of the way in.
pub(crate) fn crates(world: &World, about: &[Obstacle]) -> Vec<Obstacle> {
    SWAPS.iter().enumerate().filter_map(|(n, offer)| {
        let plot = world.plot_named(offer.house)?;
        let clear = |p: Vec2, room: f32| {
            world.off_road(p.x, p.y, room)
                && world.ground(p.x, p.y).water.is_none()
                && about.iter().all(|o| {
                    let q = o.to_local(Vec3::new(p.x, o.centre.y, p.y)).abs();
                    q.x > o.half.x + room || q.z > o.half.z + room
                })
        };
        // Beside the way in, on either side, and the stack on the far side of it.
        let spots = (0..14).flat_map(|k| (0..8).flat_map(move |j| [1.0, -1.0].map(|side| (side, 1.7 + k as f32 * 0.25, 1.4 + j as f32 * 0.4))));
        let fit = |&(side, x, z): &(f32, f32, f32)| {
            let at = |dx: f32, dz: f32| plot.out(Vec2::new(side * (x + dx), plot.half.y + z + dz));
            let all = [at(0.0, 0.0), at(0.75, 0.0), at(0.4, 0.75), at(0.4, -0.75)];
            let level = all.map(|p| world.height(p.x, p.y));
            let fall = level.iter().fold(f32::MIN, |a, &b| a.max(b)) - level.iter().fold(f32::MAX, |a, &b| a.min(b));
            all.iter().all(|&p| clear(p, 0.42)) && fall < 0.45
        };
        // The nearer the road the better.
        let road = |&(side, x, z): &(f32, f32, f32)| {
            let p = plot.out(Vec2::new(side * x, plot.half.y + z));
            world.roads.iter().flat_map(|r| r.pts.iter().map(move |q| q.xz().distance(p) - r.half_width)).fold(f32::MAX, f32::min)
        };
        let (side, x, z) = spots.filter(fit).min_by(|a, b| road(a).total_cmp(&road(b)))?;
        let at = plot.out(Vec2::new(side * x, plot.half.y + z));
        // Its feet are let in on the uphill side.
        let ground = world.height(at.x, at.y);
        let half = CRATE + Vec3::Y * 0.15;
        Some(Obstacle { look: Look::Swap, centre: Vec3::new(at.x, ground + CRATE.y * 2.0 - half.y, at.y), half, yaw: plot.yaw, tint: n as u8 })
    }).collect()
}

/// The part on its crate, before anybody has it.
pub(crate) fn on_offer(world: &World) -> Vec<Item> {
    sites(world).iter().map(|site| {
        let offer = &SWAPS[site.offer];
        let mut it = Item::at(offer.part, site.top + Vec3::Y * offer.part.build().0.y, site.turn).tagged(offer.tag);
        it.carried = true;
        it
    }).collect()
}

/// A crate that has been stood somewhere.
#[derive(Clone, Debug)]
pub struct Site {
    /// Which of `SWAPS`.
    pub offer: usize,
    /// Which house, of the world's obstacles.
    house: Option<usize>,
    /// The middle of the top of the crate, and how it is turned.
    pub top: Vec3,
    pub turn: Quat,
    /// Which side of it things are stacked: 1 or -1.
    side: f32,
    /// How high the ground is where they are, and where to stand to do it.
    floor: f32,
    stand: Vec2,
}

fn sites(world: &World) -> Vec<Site> {
    world.obstacles.iter().filter(|o| o.look == Look::Swap).map(|ob| {
        let offer = ob.tint as usize;
        let plot = world.plot_named(SWAPS[offer].house);
        let side = plot.map_or(1.0, |p| p.local(ob.centre.xz()).x.signum());
        let turn = Quat::from_rotation_y(ob.yaw);
        let out = |x: f32, z: f32| (ob.centre + turn * Vec3::new(side * x, 0.0, z)).xz();
        let level = |p: Vec2| world.height(p.x, p.y);
        let stand = [out(0.65, 0.95), out(0.65, -0.95), out(0.9, 0.95), out(1.5, 0.0)];
        Site {
            offer,
            house: world.obstacles.iter().position(|o| o.look == Look::House && plot.is_some_and(|p| p.centre.distance(o.centre.xz()) < 0.5)),
            top: ob.centre + Vec3::Y * (ob.half.y + 0.002),
            turn,
            side,
            floor: [0.45, 0.6, 0.85].map(|x| level(out(x, 0.0))).into_iter().fold(f32::MIN, f32::max),
            stand: stand.into_iter().find(|&p| island::clear_of_things(world, p, 0.32)).unwrap_or(stand[0]),
        }
    }).collect()
}

impl Site {
    pub fn offer(&self) -> &'static Offer {
        &SWAPS[self.offer]
    }

    /// Where the k-th thing brought goes: in a row beside the crate, or one on
    /// another if they are flat.
    fn place(&self, k: usize, it: &Item) -> Put {
        let h = it.half;
        let (row, up) = if it.kind == Plank { (0, k) } else { (k % 3, k / 3) };
        let x = CRATE.x + 0.1 + h.x + row as f32 * (h.x * 2.0 + 0.02);
        let at = self.top + self.turn * (Vec3::X * self.side * x);
        Put { at: at.with_y(self.floor + h.y * (1 + 2 * up) as f32 + 0.004), stand: self.stand, lie: self.turn, fix: 0.0 }
    }
}

/// How one of them stands.
#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Swap {
    /// What is for each thing on the slate, in the same order: which, once
    /// somebody is seeing to it, and whether it is there and rubbed off.
    slots: Vec<(Option<usize>, bool)>,
    /// When the slate came clean, island seconds.
    pub done: Option<f64>,
}

impl Swap {
    /// Whether the slate still asks for the k-th thing.
    pub fn wants(&self, k: usize) -> bool {
        self.done.is_none() && self.slots.get(k).is_some_and(|s| !s.1)
    }

    /// How much is still to come.
    pub fn left(&self) -> usize {
        (0..self.slots.len()).filter(|&k| self.wants(k)).count()
    }
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Swaps {
    /// One to a site, in the same order.
    pub all: Vec<Swap>,
    pub(crate) errands: Errands,
    #[serde(skip)]
    pub sites: Arc<Vec<Site>>,
}

impl Swaps {
    pub fn new(world: &World) -> Swaps {
        let sites = sites(world);
        let fresh = |s: &Site| Swap { slots: vec![(None, false); s.offer().wants.len()], done: None };
        Swaps { all: sites.iter().map(fresh).collect(), errands: Errands::default(), sites: sites.into() }
    }

    /// Whether this thing has been brought to one, or somebody is seeing to it.
    pub fn minds(&self, item: usize) -> bool {
        self.all.iter().any(|s| s.slots.iter().any(|slot| slot.0 == Some(item)))
    }

    /// Whether this is what a slate it is lying by is still asking for, and so
    /// nobody else's to take.
    pub fn asks_for(&self, it: &Item) -> bool {
        self.sites.iter().zip(&self.all).any(|(site, swap)| {
            site.top.distance(it.pos) < HERE && site.offer().wants.iter().zip(&swap.slots).any(|(&kind, slot)| kind == it.kind && slot.0.is_none()) && swap.done.is_none()
        })
    }

    /// Either of those.
    pub(crate) fn bespoke(&self, item: usize, items: &[Item]) -> bool {
        self.minds(item) || self.asks_for(&items[item])
    }
}

impl Game {
    /// Ten times a second, before anybody else has their pick (`works.rs`).
    pub(crate) fn step_swaps(&mut self, dt: f32) {
        let sites = self.swaps.sites.clone();
        let mut swaps = std::mem::take(&mut self.swaps);
        let held = |i: usize| self.people.iter().any(|p| p.carrying == Some(i));
        let mut cleaned = Vec::new();
        for (site, swap) in sites.iter().zip(&mut swaps.all).filter(|(_, swap)| swap.done.is_none()) {
            for (k, slot) in swap.slots.iter_mut().enumerate() {
                let Some(i) = slot.0.filter(|_| !slot.1) else { continue };
                let it = &self.items[i];
                slot.1 = it.carried && !held(i) && it.pos.distance(site.place(k, it).at) < 0.02;
            }
            if swap.slots.iter().all(|s| s.1) {
                swap.done = Some(self.clock);
                cleaned.push(site.offer().tag);
            }
        }
        let still = self.rover.vel.length() < 0.3;
        swaps.errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item) && !still);
        let mut dropped = Vec::new();
        for slot in swaps.all.iter_mut().flat_map(|s| &mut s.slots) {
            // Driven off with, or let go of on the way there.
            if let Some(i) = slot.0.filter(|&i| !slot.1 && !swaps.errands.all.iter().any(|e| e.item == i)) {
                slot.0 = None;
                if self.items[i].carried && !held(i) {
                    dropped.push(i);
                }
            }
        }
        if AWAKE.contains(&self.minute_of_day()) {
            for (site, swap) in sites.iter().zip(&mut swaps.all).filter(|(_, swap)| swap.done.is_none()) {
                self.come_out_for(site, swap, &mut swaps.errands, still);
            }
        } else {
            swaps.errands.try_again();
        }
        self.chores.extend(swaps.errands.all.iter().map(Errand::chore));
        self.swaps = swaps;
        for i in dropped {
            self.items[i].carried = false;
            self.items[i].wake();
        }
        for tag in cleaned {
            let Some(i) = island::tagged(&self.items, tag) else { continue };
            self.items[i].carried = false;
            self.items[i].wake();
            // Whoever is by thanks the rover for the lot, if it is there.
            self.items[i].favour = 1.0;
            self.good_turn(i);
        }
        self.use_up();
    }

    /// Whether there is anything by this crate that is on its slate, and
    /// somebody to see to it.
    fn come_out_for(&self, site: &Site, swap: &mut Swap, errands: &mut Errands, still: bool) {
        for i in 0..self.items.len() {
            let it = &self.items[i];
            let lies = !it.carried && it.vel.length() < 0.3 && it.pos.distance(site.top) < HERE && (still || !self.aboard(i));
            if !lies || errands.spoken(i) || self.put_by(i) || self.shopping.minds(i) || self.engaged_with(i) {
                continue;
            }
            let Some(k) = site.offer().wants.iter().zip(&swap.slots).position(|(&kind, slot)| kind == it.kind && slot.0.is_none()) else { continue };
            let household = site.house.and_then(|h| self.spare_hands(errands, h, |p| p.at().distance(site.top.xz()) < NEIGHBOURS));
            let neighbour = || self.nearest_hands(site.top.xz(), NEIGHBOURS, true).filter(|&who| !errands.busy(who));
            let Some(who) = household.or_else(neighbour) else { return };
            swap.slots[k].0 = Some(i);
            errands.all.push(Errand::new(who, i, site.place(k, it), true));
        }
    }

    /// What was brought goes on the stove and into the pot, a piece at a time.
    /// Boards are kept for the next thing that wants mending.
    fn use_up(&mut self) {
        let mut gone = Vec::new();
        for (site, swap) in self.swaps.sites.iter().zip(&mut self.swaps.all) {
            let Some(since) = swap.done else { continue };
            if self.clock - since < LASTS || self.rover.pos.distance(site.top) < UNSEEN {
                continue;
            }
            if let Some(slot) = swap.slots.iter_mut().rev().find(|s| s.0.is_some_and(|i| self.items[i].kind != Plank)) {
                gone.extend(slot.0.take());
                swap.done = Some(self.clock);
            }
        }
        for i in gone {
            if self.items[i].kind == Driftwood {
                self.hearth.spend(&mut self.items, i);
            } else {
                self.shopping.eaten.push(i);
            }
        }
    }
}
