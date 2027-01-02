// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover workshop: the rover itself up on the lift with the shelf of spares in front of
//! it, and one hand that carries parts between the two. There are no pages. Whatever
//! the player does is a change to a `Build`, which the game fits or refuses, so a wheel
//! dragged across and a saved setup go the same way.
//!
//! `hands` is the mouse, keys and controller, `glass` the words over the picture,
//! `show` what stands in the scene, and `lens` the camera.

mod glass;
mod hands;
mod lens;
mod show;
#[cfg(test)]
mod sketch;
#[cfg(test)]
mod tests;

pub use hands::Hands;
pub use lens::Lens;

use crate::rover_view::bench::{Grip, View};
use bevy::prelude::*;
use tango_core::arm::Socket;
use tango_core::cargo::ItemKind;
use tango_core::game::{Exchange, Game};
use tango_core::rover::parts::{Slot, fitted, in_slot};
use tango_core::rover::{Ride, build::Build};

pub fn plugin(app: &mut App) {
    show::plugin(app);
    glass::plugin(app);
}

/// How long the hand takes to bring a part to a mount, s. It is drawn as fitted from then on.
const SNAP: f32 = 0.11;
/// And for one to fly to the shelf.
const FLIGHT: f32 = 0.32;

/// What the player is at, by pointer or by key.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Shelf(usize),
    On(Grip),
    Build(usize),
    Pack(usize),
    Forget(usize),
    Save,
    Mirror,
    Ride,
    Undo,
}

/// A place on the shelf, for one kind of part. It stays where it is as they come and go.
#[derive(Clone, Debug)]
struct Cell {
    kind: ItemKind,
    spare: usize,
    /// How far off the nearest one the player has left behind is, m.
    away: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum From {
    Shelf,
    Mount(Slot),
    Load(usize),
    Chompy,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum To {
    Mount(Slot),
    Rack(Vec3),
    Socket(Socket),
}

struct Hand {
    /// Nothing when it has Chompy by the scruff.
    kind: Option<ItemKind>,
    from: From,
    to: Option<To>,
    /// Everywhere it could go, in the rover's frame.
    targets: Vec<(To, Transform)>,
    /// Where it is now, in the camera's.
    pose: Transform,
    /// How long it has been making for where it is going, s.
    since: f32,
    /// Why it will not go there.
    refused: Option<String>,
    dragging: bool,
}

/// A part on its way to the shelf.
struct Flight {
    kind: ItemKind,
    from: Transform,
    cell: usize,
    t: f32,
}

pub struct Workshop {
    roadside: bool,
    lens: Lens,
    /// The rover as it is drawn: as it stands, or as it would be.
    pub(crate) view: View,
    shown: Build,
    /// Something lies differently on the rack.
    stale: bool,
    shelf: Vec<Cell>,
    /// Browsing follows hover or navigation. Selection locks this spot through a move.
    spot: Option<Spot>,
    selected: bool,
    /// Mouse down on a part, before the drag threshold.
    pending: Option<Vec2>,
    stick_held: bool,
    last_rover: Option<Grip>,
    last_shelf: usize,
    hand: Option<Hand>,
    /// Where the pointer is, each way from the middle, if it is a pointer.
    pointer: Option<Vec2>,
    turning: bool,
    /// Both sides at once.
    mirror: bool,
    flights: Vec<Flight>,
    history: Vec<Exchange>,
    /// A build that will be forgotten if that is pressed again.
    doubt: Option<usize>,
    message: String,
}

impl Workshop {
    pub fn open(game: &mut Game, glass: Vec2) -> Self {
        let roadside = !game.at_workshop();
        let gathered = game.gather_parts();
        let shown = game.current_build();
        let view = look(game, &shown);
        let mut it = Self {
            roadside, lens: Lens::new(glass, &view.spec), view, shown, stale: false, shelf: Vec::new(), spot: None, selected: false,
            pending: None, stick_held: false, last_rover: None, last_shelf: 0, hand: None, pointer: None, turning: false,
            mirror: true, flights: Vec::new(), history: Vec::new(), doubt: None, message: String::new(),
        };
        it.stock(game);
        let (at, back) = (game.rover.pos, game.rover.rot.inverse());
        for (kind, pos, rot) in gathered {
            let from = it.lens.local(Transform::from_translation(back * (pos - at)).with_rotation(back * rot));
            it.fly(kind, from);
        }
        it.spot = it.shelf.iter().position(|c| c.spare > 0).map(Spot::Shelf)
            .or_else(|| it.view.grips().into_iter().next().map(Spot::On));
        if roadside {
            it.message = "On the road there is only what the rover has with it.".into();
            it.spot = (!game.builds.is_empty()).then_some(Spot::Build(0)).or(it.spot);
        }
        it
    }

    pub fn lens(&self) -> &Lens { &self.lens }

    /// This one is in the player's hand, and not where it was lying.
    pub fn holds(&self, item: usize) -> bool {
        self.hand.as_ref().is_some_and(|h| h.from == From::Load(item))
    }

    fn stock(&mut self, game: &Game) {
        let spares: Vec<usize> = if self.roadside {
            game.nearby_parts().filter(|&i| game.on_rover(i)).collect()
        } else {
            game.stored_parts().collect()
        };
        let away: Vec<usize> = if self.roadside { Vec::new() } else { game.away_parts().collect() };
        let one = |kind: ItemKind| {
            let of = |i: &&usize| game.items[**i].kind == kind;
            let spare = spares.iter().filter(of).count();
            let away = away.iter().filter(of).map(|&i| game.items[i].pos.distance(game.rover.pos)).min_by(f32::total_cmp);
            let known = self.shelf.iter().any(|c| c.kind == kind) || fitted(&game.items).any(|(_, _, k)| k == kind)
                || game.nearby_parts().any(|i| game.items[i].kind == kind);
            (spare > 0 || away.is_some() || known).then_some(Cell { kind, spare, away })
        };
        let cells = ItemKind::ALL.iter().filter(|k| k.comes_off()).filter_map(|&k| one(k)).collect();
        self.shelf = cells;
    }

    fn cell(&self, kind: ItemKind) -> Option<usize> {
        self.shelf.iter().position(|c| c.kind == kind)
    }

    fn fly(&mut self, kind: ItemKind, from: Transform) {
        if let Some(cell) = self.cell(kind) {
            self.flights.push(Flight { kind, from, cell, t: 0. });
        }
    }

    /// The other of the pair, if both go together.
    fn mate(&self, now: &Build, slot: Slot) -> Option<Slot> {
        slot.across().filter(|other| self.mirror && now.at(*other) == now.at(slot))
    }

    /// The rover without what is in the hand.
    fn without(&self, game: &Game, from: From) -> Build {
        let mut build = game.current_build();
        if let From::Mount(slot) = from {
            let mate = self.mate(&build, slot);
            build.take(slot);
            mate.map(|slot| build.take(slot));
        }
        build
    }

    /// The rover with what is in the hand let go of here.
    fn proposed(&self, game: &Game) -> Build {
        let mut build = game.current_build();
        let Some(Hand { kind, from, to, .. }) = &self.hand else { return build };
        match (*from, *to) {
            (From::Mount(slot), None) => return self.without(game, From::Mount(slot)),
            (From::Mount(slot), Some(To::Rack(_))) => _ = build.take(slot),
            (From::Mount(slot), Some(To::Mount(to))) => {
                let mates = self.mate(&build, slot).zip(to.across()).filter(|(a, _)| *a != to);
                build.shift(slot, to);
                if let Some((a, b)) = mates { build.shift(a, b); }
            }
            (From::Shelf | From::Load(_), Some(To::Mount(to))) => {
                let kind = kind.unwrap();
                build.put(to, kind);
                let spares = |kind| game.stored_parts().chain(game.nearby_parts()).filter(|&i| game.items[i].kind == kind).count();
                if let Some(mate) = to.across().filter(|_| self.mirror && spares(kind) > 1)
                    && build.mounts(kind).any(|s| s == mate) {
                    build.put(mate, kind);
                }
                // A frame is no use on bare hubs. Put a pair on with it.
                if kind == ItemKind::LadderFrame {
                    const PAIRS: [ItemKind; 4] = [ItemKind::RoadWheel, ItemKind::SwivelWheel, ItemKind::BushWheel, ItemKind::PaddleWheel];
                    if let Some(wheel) = PAIRS.into_iter().find(|&k| spares(k) > 1) {
                        build.put(Slot::Wheel(4), wheel);
                        build.put(Slot::Wheel(5), wheel);
                    }
                }
            }
            (From::Chompy, Some(To::Socket(socket))) => build.socket = socket,
            _ => {}
        }
        build
    }

    /// Pick it up. Nothing happens to the rover until it is let go.
    fn grab(&mut self, game: &mut Game, spot: Spot, dragging: bool) -> bool {
        self.message.clear();
        self.doubt = None;
        let (from, kind) = match spot {
            Spot::On(Grip::Chompy) => (From::Chompy, None),
            Spot::On(Grip::Part(slot)) => match game.current_build().at(slot) {
                Some(kind) => (From::Mount(slot), Some(kind)),
                None => return false,
            },
            Spot::On(Grip::Load(i)) => (From::Load(i), Some(game.items[i].kind)),
            Spot::Shelf(n) => {
                let Cell { kind, spare, away } = self.shelf[n].clone();
                if spare == 0 && !self.fetch(game, kind, away) { return false; }
                (From::Shelf, Some(kind))
            }
            _ => return false,
        };
        let base = self.without(game, from);
        if base != self.shown { self.set(game, base.clone()); }
        let mut targets: Vec<(To, Transform)> = Vec::new();
        match kind {
            None => targets.extend(Socket::ALL.map(|s| (To::Socket(s), Transform::from_translation(self.view.arm.spec.base.with_x(s.x()))))),
            Some(kind) => {
                targets.extend(base.mounts(kind).map(|slot| (To::Mount(slot), self.view.mount(slot, kind))));
                let item = match from {
                    From::Load(i) => Some(i),
                    From::Mount(slot) => in_slot(&game.items, slot).filter(|_| !matches!(slot, Slot::Bed | Slot::Frame)),
                    _ => game.stored_parts().find(|&i| game.items[i].kind == kind),
                };
                if let Some(i) = item.filter(|_| !self.roadside) {
                    targets.extend(game.packing_places(i).unwrap_or_default().into_iter().map(|p| (To::Rack(p), Transform::from_translation(p))));
                }
            }
        }
        if targets.is_empty() && from == From::Shelf {
            self.message = format!("No free mount for the {}.", kind.map_or("", |k| k.name()).to_lowercase());
            return false;
        }
        let pose = match (from, kind) {
            (From::Mount(slot), Some(kind)) => self.lens.local(self.view.mount(slot, kind)),
            (From::Load(i), _) => self.lens.local(lies(game, i)),
            (From::Shelf, Some(kind)) => self.lens.cell(self.cell(kind).unwrap_or(0), self.shelf.len(), kind),
            _ => Transform::IDENTITY,
        };
        let to = match from {
            From::Mount(slot) => Some(To::Mount(slot)),
            From::Chompy => Some(To::Socket(game.rover.socket)),
            From::Load(_) => None,
            // By key it goes straight to the first mount with nothing on it.
            From::Shelf if dragging => None,
            From::Shelf => targets.iter().find(|(to, _)| matches!(to, To::Mount(s) if base.at(*s).is_none() && !matches!(s, Slot::Twin(_)))).or(targets.first()).map(|(to, _)| *to),
        };
        self.hand = Some(Hand { kind, from, to: None, targets, pose, since: 0., refused: None, dragging });
        self.aim(game, to);
        true
    }

    /// One that was left behind, brought back to be used.
    fn fetch(&mut self, game: &mut Game, kind: ItemKind, away: Option<f32>) -> bool {
        let near = |i: &usize| game.items[*i].pos.distance(game.rover.pos);
        let left = game.away_parts().filter(|&i| game.items[i].kind == kind).min_by(|a, b| near(a).total_cmp(&near(b)));
        let Some(exchange) = left.and_then(|i| game.recover_part(i).ok()) else {
            self.message = format!("No spare {} on the shelf.", kind.name().to_lowercase());
            return false;
        };
        self.history.push(exchange);
        self.stock(game);
        self.message = format!("Fetched from {:.0} m away.", away.unwrap_or(0.));
        true
    }

    fn aim(&mut self, game: &Game, to: Option<To>) {
        let Some(hand) = &mut self.hand else { return };
        if hand.to == to && hand.since > 0. { return; }
        (hand.to, hand.since, hand.refused) = (to, 1e-3, None);
        let first = if let From::Load(i) = hand.from { Some(i) } else { None };
        if matches!(to, Some(To::Mount(_))) {
            let build = self.proposed(game);
            let refused = game.build_order(&build, first).err();
            self.hand.as_mut().unwrap().refused = refused;
        }
    }

    /// Let go. Over nothing at all it goes on the shelf.
    fn drop_it(&mut self, game: &mut Game) {
        let build = self.proposed(game);
        let before = game.current_build();
        let Some(hand) = self.hand.take() else { return };
        self.selected = false;
        if let Some(why) = hand.refused {
            self.message = why;
            return self.back(hand.kind, hand.from, hand.pose);
        }
        let first = if let From::Load(i) = hand.from { Some(i) } else { None };
        let name = hand.kind.map_or(String::new(), |k| k.name().to_lowercase());
        let mut said = String::new();
        let done = match (hand.from, hand.to) {
            (From::Shelf, None) => { self.back(hand.kind, hand.from, hand.pose); Ok(None) }
            (From::Load(_), None) if self.roadside => Ok(None),
            (From::Load(i), None) => { said = format!("Put the {name} on the shelf."); game.workshop_cargo(i, None).map(Some).map_err(String::from) }
            (from, Some(To::Rack(at))) => {
                said = format!("Packed the {name} for the road.");
                let item = match from {
                    From::Load(i) => Some(i),
                    From::Mount(slot) => in_slot(&game.items, slot),
                    _ => game.stored_parts().find(|&i| game.items[i].kind == hand.kind.unwrap()),
                };
                let off = if matches!(from, From::Mount(_)) { game.fit_build(&build) } else { Ok(None) };
                off.and_then(|off| {
                    let laid = game.workshop_cargo(item.ok_or("Part out of reach.")?, Some(at));
                    match (off, laid) {
                        (Some(off), Ok(laid)) => Ok(Some(off.and(laid))),
                        (Some(off), Err(why)) => { off.undo(game); Err(why.into()) }
                        (None, laid) => laid.map(Some).map_err(String::from),
                    }
                })
            }
            _ => {
                let new = build.parts.iter().filter(|(s, k)| before.at(*s) != Some(*k)).count();
                said = match hand.to {
                    None if self.roadside => format!("The {name} is on the rack."),
                    None => format!("Put the {name} on the shelf."),
                    Some(To::Socket(_)) => "Chompy has moved over.".into(),
                    _ if new > 1 && hand.kind != Some(ItemKind::LadderFrame) => format!("Fitted {new} x {name}."),
                    _ => format!("Fitted the {name}."),
                };
                game.fit_build_using(&build, first)
            }
        };
        match done {
            Ok(Some(exchange)) => {
                self.history.push(exchange);
                self.stock(game);
                self.message = said;
                self.stale = true;
                if let Some(To::Mount(slot)) = hand.to {
                    self.last_rover = Some(Grip::Part(slot));
                    if matches!(self.spot, Some(Spot::On(_))) { self.spot = Some(Spot::On(Grip::Part(slot))); }
                }
                self.put_aside(&before, &game.current_build(), hand.kind.filter(|_| hand.to.is_none()).map(|k| (k, hand.pose)));
            }
            Ok(None) => {}
            Err(why) => {
                self.message = why;
                self.back(hand.kind, hand.from, hand.pose);
            }
        }
    }

    /// What came off in the change goes to the shelf where it can be seen to go.
    fn put_aside(&mut self, before: &Build, after: &Build, in_hand: Option<(ItemKind, Transform)>) {
        if self.roadside { return; }
        let mut in_hand = in_hand;
        let mut left: Vec<_> = after.parts.iter().map(|(_, k)| *k).collect();
        let (stay, go): (Vec<_>, Vec<_>) = before.parts.iter().copied().partition(|&(s, k)| after.at(s) == Some(k));
        for (_, k) in stay {
            if let Some(n) = left.iter().position(|l| *l == k) { left.swap_remove(n); }
        }
        for (slot, kind) in go {
            if let Some(n) = left.iter().position(|k| *k == kind) {
                left.swap_remove(n);
                continue;
            }
            let from = in_hand.take_if(|(k, _)| *k == kind).map(|(_, pose)| pose)
                .unwrap_or_else(|| self.lens.local(self.view.mount(slot, kind)));
            self.fly(kind, from);
        }
    }

    /// Back where it was, having come to nothing.
    fn back(&mut self, kind: Option<ItemKind>, from: From, pose: Transform) {
        if let (Some(kind), From::Shelf) = (kind, from) { self.fly(kind, pose); }
    }

    fn cancel(&mut self) {
        if let Some(hand) = self.hand.take() { self.back(hand.kind, hand.from, hand.pose); }
    }

    /// Press whatever this is. Parts are for `grab`.
    fn press(&mut self, game: &mut Game, spot: Spot) {
        self.message.clear();
        let doubt = self.doubt.take();
        match spot {
            Spot::Build(n) => {
                let Some(build) = game.builds.get(n).cloned() else { return };
                self.change(game, &build, format!("Fitted the {}.", build.nickname()));
            }
            Spot::Pack(n) => {
                let Some(build) = game.builds.get(n).cloned() else { return };
                match game.pack_build(&build) {
                    Ok(exchange) => {
                        self.history.push(exchange);
                        self.stock(game);
                        self.stale = true;
                        self.message = format!("Everything for the {} is aboard.", build.nickname());
                    }
                    Err(why) => self.message = why,
                }
            }
            Spot::Forget(n) if doubt == Some(n) => {
                let build = game.builds.remove(n);
                self.message = format!("Forgot the {}. Its parts are where they were.", build.nickname());
                self.spot = None;
            }
            Spot::Forget(n) => self.doubt = Some(n),
            Spot::Save => {
                let build = game.current_build();
                self.message = format!("Saved the {}.", build.nickname());
                if !game.builds.contains(&build) { game.builds.push(build); }
                self.spot = game.builds.len().checked_sub(1).map(Spot::Build);
            }
            Spot::Mirror => self.mirror = !self.mirror,
            Spot::Ride => {
                let mut build = game.current_build();
                build.ride = match build.ride { Ride::Low => Ride::Stock, Ride::Stock => Ride::High, Ride::High => Ride::Low };
                self.change(game, &build, String::new());
            }
            Spot::Undo => if let Some(exchange) = self.history.pop() {
                exchange.undo(game);
                self.stock(game);
                self.stale = true;
                self.flights.clear();
                self.message = "Undid the last change.".into();
            },
            Spot::Shelf(_) | Spot::On(_) => {}
        }
    }

    fn change(&mut self, game: &mut Game, build: &Build, said: String) {
        let before = game.current_build();
        match game.fit_build(build) {
            Ok(Some(exchange)) => {
                self.history.push(exchange);
                self.stock(game);
                self.stale = true;
                self.put_aside(&before, build, None);
                self.message = said;
            }
            Ok(None) => self.message = "That is how it stands.".into(),
            Err(why) => self.message = why,
        }
    }

    /// Time goes by, and the picture follows what has been done.
    fn settle(&mut self, game: &Game, dt: f32) {
        self.flights.retain_mut(|f| { f.t += dt / FLIGHT; f.t < 1. });
        let over = self.pointer.filter(|p| self.lens.over_shelf(*p));
        let free = self.hand.as_ref().map(|h| match (over, h.kind.and_then(|k| Some((self.cell(k)?, k)))) {
            (Some(_), Some((cell, kind))) if h.to.is_none() => self.lens.cell(cell, self.shelf.len(), kind),
            (_, Some((_, kind))) => self.lens.in_hand(self.pointer.unwrap_or(Vec2::ZERO), self.facing(kind)),
            _ => Transform::IDENTITY,
        });
        if let (Some(hand), Some(free)) = (&mut self.hand, free) {
            hand.since += dt;
            let target = hand.to.and_then(|to| hand.targets.iter().find(|(t, _)| *t == to)).map_or(free, |(_, at)| self.lens.local(*at));
            let k = 1. - (-dt * 24.).exp();
            hand.pose.translation = hand.pose.translation.lerp(target.translation, k);
            hand.pose.rotation = hand.pose.rotation.slerp(target.rotation, k);
            hand.pose.scale = hand.pose.scale.lerp(target.scale, k);
        }
        let build = match &self.hand {
            Some(h) if h.kind.is_none() || self.fitted() => self.proposed(game),
            Some(h) => self.without(game, h.from),
            None => match self.spot {
                Some(Spot::Build(n) | Spot::Forget(n) | Spot::Pack(n)) => game.builds.get(n).cloned().unwrap_or_else(|| game.current_build()),
                _ => game.current_build(),
            },
        };
        if build != self.shown || self.stale { self.set(game, build); }
        let mounts = self.hand.iter().flat_map(|h| h.targets.iter().map(|(_, at)| at.translation));
        self.lens.follow(&self.view.spec, mounts, dt);
    }

    /// Turned as it would be on whichever side of the rover is towards us.
    fn facing(&self, kind: ItemKind) -> Quat {
        let eye = self.lens.eye().translation.x;
        let pose = |slot: &Slot| self.view.mount(*slot, kind);
        kind.slots().iter().map(pose).find(|at| at.translation.x * eye >= 0.).unwrap_or_else(|| pose(&kind.slots()[0])).rotation
    }

    /// What is in the hand has gone home, and the rover is drawn with it on.
    fn fitted(&self) -> bool {
        self.hand.as_ref().is_some_and(|h| matches!(h.to, Some(To::Mount(_))) && h.refused.is_none() && h.since > SNAP)
    }

    fn set(&mut self, game: &Game, build: Build) {
        self.view = look(game, &build);
        self.shown = build;
        self.stale = false;
    }

    /// What is lit up, and whether it is as a warning.
    fn lit(&self, game: &Game) -> (Vec<Grip>, bool) {
        let now = game.current_build();
        let new = || self.shown.parts.iter().filter(|(s, k)| now.at(*s) != Some(*k)).map(|(s, _)| Grip::Part(*s)).collect::<Vec<_>>();
        if let Some(hand) = &self.hand {
            return match hand.from {
                From::Chompy => (vec![Grip::Chompy], false),
                _ if self.fitted() => {
                    let mut all = new();
                    // Put back where it was, it is still the one in the hand.
                    if let Some(To::Mount(slot)) = hand.to && all.is_empty() { all.push(Grip::Part(slot)); }
                    (all, false)
                }
                _ => (Vec::new(), false),
            };
        }
        match self.spot {
            // Browsing must distinguish opposite wheels even with pair fitting enabled.
            Some(Spot::On(grip)) => (vec![grip], false),
            Some(Spot::Build(_) | Spot::Pack(_)) => (new(), false),
            Some(Spot::Forget(_)) => (new(), true),
            _ => (Vec::new(), false),
        }
    }

    /// Everything there is to go to, and where it is on the picture.
    fn spots(&self, game: &Game) -> Vec<(Spot, Vec2)> {
        let middle = |(spot, r): (Spot, glass::Slip)| (spot, self.lens.from_dots(Vec2::new((r.x.start + r.x.end) as f32, (r.y.start + r.y.end) as f32) * 0.5));
        let mut all: Vec<_> = glass::slips(self, game).into_iter().map(middle).collect();
        all.extend((0..self.shelf.len()).map(|n| (Spot::Shelf(n), self.lens.cell_at(n, self.shelf.len()))));
        all.extend(self.view.grips().into_iter().filter_map(|g| Some((Spot::On(g), self.lens.see(self.view.middle(g)?)))));
        all
    }

    /// For whoever plays by letter: what is where, as percentages of the picture.
    pub fn report(&self, game: &Game) -> serde_json::Value {
        let part = |at: Vec2| [((at.x + 1.) * 50.).round(), ((1. - at.y) * 50.).round()];
        let name = |spot: &Spot| match spot {
            Spot::Shelf(n) => format!("shelf {} x{}", self.shelf[*n].kind.name(), self.shelf[*n].spare),
            Spot::On(Grip::Part(slot)) => format!("fitted {}", slot.name()),
            other => format!("{other:?}"),
        };
        serde_json::json!({
            "mode": if self.hand.is_some() { "moving" } else if self.selected { "selected" } else { "browsing" },
            "at": self.spot.as_ref().map(name),
            "holding": self.hand.as_ref().map(|h| format!("{:?} from {:?} to {:?}", h.kind, h.from, h.to)),
            "mounts": self.hand.as_ref().map(|h| h.targets.iter().map(|(to, at)| (format!("{to:?}"), part(self.lens.see(at.translation)))).collect::<Vec<_>>()),
            "spots": self.spots(game).iter().map(|(spot, at)| (name(spot), part(*at))).collect::<Vec<_>>(),
            "says": self.message,
        })
    }
}

/// How a spare on the rack lies, in the rover's frame.
fn lies(game: &Game, i: usize) -> Transform {
    let (r, it) = (&game.rover, &game.items[i]);
    let back = r.rot.inverse();
    Transform::from_translation(back * (it.pos - r.pos)).with_rotation(back * it.rot)
}

fn look(game: &Game, build: &Build) -> View {
    let hat = in_slot(&game.items, Slot::Hat).map(|i| game.items[i].kind);
    let load = game.nearby_parts().filter(|&i| game.on_rover(i)).map(|i| (i, game.items[i].kind, lies(game, i)));
    View::new(build, hat, game.arm.clone(), load)
}
