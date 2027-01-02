// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Layouts imported from the same Blender exports the renderer draws.
//! See docs/MODELS.md for the update and verification commands.
//!
//! Besides the meshes that are drawn, the file has:
//! - `Solid.*` boxes, a wall or a piece of furniture, and `Vault.*` boxes,
//!   which have an underneath: the loft, the roof and the arch.
//! - `Floor.*` boxes, whose tops are the floor to stand and drive on.
//! - `Door.*` empties on the hinges of the doors, outer one first.
//! - `Stand.*`, `Sit.*` and `Lie.*` empties where somebody at home can be,
//!   facing along the empty's own +Y.
//! - `Pane.*` empties in the glass of each window, +Y out of the house,
//!   scaled to the glass.
//! - `Flue`, the top of the stovepipe.
//! - `Prop.*` empties where a piece of furniture goes, turned the way it
//!   stands: `Prop.Sofa|Settle` is a sofa in some houses and a settle in others,
//!   and `none` among them leaves the spot empty in some.
//!
//! What a house is furnished with comes from files of its own, one for each
//! thing (`prop-sofa.glb`), with its own `Solid.*` boxes and places to sit or
//! lie. Each house picks from each `Prop.*` spot for itself (`furnished`).
//!
//! The model's own frame has its floor at height 0 and its front door
//! towards +z, as the house's own frame does.

use crate::world::Look;
use glam::{Quat, Vec2, Vec3};
use std::sync::OnceLock;

#[path = "../../../house_markers.rs"]
mod markers;
use markers::Marker;
use super::{Roof, HARBOUR_TIN, ROUND_TIN};

pub struct Architecture {
    pub roof: Roof,
    pub rise: f32,
    pub paint: Option<u32>,
    pub tin: &'static [u32],
    pub furnished: bool,
    pub board: f32,
    pub boardwalk: bool,
}

macro_rules! houses {
    ($($kind:ident $stem:literal { $($fields:tt)* }),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        pub enum Kind { $($kind),* }
        pub const KINDS: &[Kind] = &[$(Kind::$kind),*];

        impl Kind {
            pub fn file(self) -> &'static str {
                match self { $(Self::$kind => concat!($stem, ".glb")),* }
            }

            pub fn architecture(self) -> &'static Architecture {
                match self { $(Self::$kind => &Architecture { $($fields)* }),* }
            }

            pub fn layout(self) -> &'static Layout {
                match self { $(Self::$kind => {
                    static DATA: OnceLock<Layout> = OnceLock::new();
                    DATA.get_or_init(|| Layout::read(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../tango_game/assets/models/", $stem, ".layout.ron"))))
                }),* }
            }
        }
    };
}
include!("../../../houses.rs");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pose {
    Stand,
    Sit,
    Lie,
}

/// Somewhere to be at home.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub pose: Pose,
    /// Where their feet are, or what they sit or lie on, in the model's frame.
    pub at: Vec3,
    /// Which way they face, in the model's frame.
    pub face: Vec2,
}

/// A box that is there to be run into, in the model's frame.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub look: Look,
    pub centre: Vec3,
    pub half: Vec3,
    /// Part of the entry built on the front, not of the house itself.
    pub entry: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Glass {
    pub centre: Vec3,
    pub out: Vec3,
    pub size: Vec2,
}

/// Where a piece of furniture goes, and what it can be: one of `PROPS`, or nothing.
#[derive(Clone, Debug)]
pub struct Slot {
    pub at: Vec3,
    pub turn: Quat,
    pub of: Vec<Option<usize>>,
}

/// A piece of furniture in its place in a house, in the model's frame.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub prop: usize,
    pub at: Vec3,
    pub turn: Quat,
}

macro_rules! props {
    ($($name:literal),* $(,)?) => {
        pub const PROPS: &[(&str, &str)] = &[$(($name, include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../tango_game/assets/models/prop-", $name, ".layout.ron")))),*];
    };
}
include!("../../../tango_game/assets/models/props.rs");

/// What is solid about a piece of furniture and where to sit or lie on it, in its own frame.
pub fn prop(i: usize) -> &'static Layout {
    static ALL: [OnceLock<Layout>; PROPS.len()] = [const { OnceLock::new() }; PROPS.len()];
    ALL[i].get_or_init(|| Layout::read(PROPS[i].1))
}

/// Which of `PROPS` a `Prop.*` means by this, or none.
fn prop_called(name: &str) -> Option<usize> {
    if name == "none" {
        return None;
    }
    Some(PROPS.binary_search_by_key(&name, |p| p.0).unwrap_or_else(|_| panic!("missing prop-{name}.glb")))
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub pieces: Vec<Piece>,
    /// The floor, as rectangles across and front to back: least and most corner.
    pub floors: Vec<(Vec2, Vec2)>,
    pub places: Vec<Place>,
    pub doors: Vec<Vec3>,
    pub panes: Vec<Glass>,
    pub flue: Vec3,
    /// Where furniture goes, not yet chosen.
    pub slots: Vec<Slot>,
    /// The least and most corner of all the floor.
    pub lo: Vec2,
    pub hi: Vec2,
}

impl Kind {
    /// The furniture one house of this kind has, by its `pick`: something from each spot.
    pub fn furniture(self, pick: u32) -> Vec<Placed> {
        if !self.architecture().furnished {
            return Vec::new();
        }
        self.layout().furniture(|slot, n| (mix(mix(pick).wrapping_add((slot as u32 + 1).wrapping_mul(0x9e37_79b9))) % n as u32) as usize)
    }

    /// The house with that furniture in it: what is solid and where to be.
    pub fn furnished(self, pick: u32) -> Layout {
        self.layout().with(&self.furniture(pick))
    }
}

/// Stir the bits of a number up.
fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ x >> 16
}

impl Layout {
    /// The furniture that `choose` picks, out of how many there are, for each spot.
    pub fn furniture(&self, choose: impl Fn(usize, usize) -> usize) -> Vec<Placed> {
        let pick = |(i, slot): (usize, &Slot)| slot.of[choose(i, slot.of.len()) % slot.of.len()].map(|prop| Placed { prop, at: slot.at, turn: slot.turn });
        self.slots.iter().enumerate().filter_map(pick).collect()
    }

    /// This, with the furniture in: its boxes and its places to sit and lie.
    pub fn with(&self, furniture: &[Placed]) -> Layout {
        let mut out = self.clone();
        for f in furniture {
            let own = prop(f.prop);
            let turned = glam::Mat3::from_quat(f.turn);
            let spread = glam::Mat3::from_cols(turned.x_axis.abs(), turned.y_axis.abs(), turned.z_axis.abs());
            for p in &own.pieces {
                let (centre, half) = (f.at + f.turn * p.centre, spread * p.half);
                // Up on a loft floor it has a way under it, as anything that stands clear does.
                let look = if centre.y - half.y > 0.3 { Look::Vault } else { p.look };
                out.pieces.push(Piece { look, centre, half, entry: false });
            }
            for p in &own.places {
                let face = f.turn * Vec3::new(p.face.x, 0.0, p.face.y);
                out.places.push(Place { pose: p.pose, at: f.at + f.turn * p.at, face: face.xz().normalize_or_zero() });
            }
        }
        out
    }

    /// Half the footprint, across and front to back, and where its middle is in the model's frame.
    pub fn half(&self) -> Vec2 {
        (self.hi - self.lo) * 0.5
    }

    pub fn middle(&self) -> Vec2 {
        (self.hi + self.lo) * 0.5
    }

    /// Where a lean-to could go against this side of the house (`side` is -1 or 1
    /// across it), in the model's frame: its middle across the floor, and half its
    /// depth along the wall. Against the room's own wall, not the entry's, and
    /// along the longest stretch of it with no window to shut out.
    pub fn lean_to(&self, side: f32, wide: f32) -> Option<(Vec2, f32)> {
        let walls = || self.pieces.iter().filter(|p| p.look == Look::Wall && !p.entry);
        // How far out the cladding is on this side.
        let face = walls().map(|p| (p.centre.x + side * p.half.x) * side).fold(f32::MIN, f32::max) + 0.06;
        // The length of the room's wall on this side: as long as its floor, the biggest there is.
        let area = |f: &&(Vec2, Vec2)| (f.1 - f.0).x * (f.1 - f.0).y;
        let (lo, hi) = self.floors.iter().max_by(|a, b| area(a).total_cmp(&area(b))).map(|f| (f.0.y, f.1.y))?;
        // The windows in it, as stretches to keep clear of, with a little over.
        let mut shut: Vec<(f32, f32)> = self.panes.iter().filter(|g| g.out.x * side > 0.7).map(|g| (g.centre.z - g.size.x * 0.5 - 0.15, g.centre.z + g.size.x * 0.5 + 0.15)).collect();
        shut.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best = (0.0, 0.0);
        let mut from = lo + 0.1;
        for (a, b) in shut.into_iter().chain([(hi - 0.1, hi)]) {
            // A window in the entry is beyond the end of the room.
            let a = a.min(hi - 0.1);
            if a - from > best.1 - best.0 {
                best = (from, a);
            }
            from = from.max(b);
        }
        let deep = (best.1 - best.0) * 0.5;
        (deep > 1.1).then(|| (Vec2::new(side * (face + wide), (best.0 + best.1) * 0.5), deep.min(2.6)))
    }

    /// Whether this spot in the model's frame has floor under it.
    pub fn on_floor(&self, p: Vec2) -> bool {
        self.floors.iter().any(|(lo, hi)| p.cmpge(*lo).all() && p.cmple(*hi).all())
    }

    fn read(text: &str) -> Layout {
        let mut layout = Layout::default();
        for marker in ron::from_str::<Vec<Marker>>(text).expect("generated house layout") {
            match marker {
                Marker::Wall(centre, half, entry) => layout.pieces.push(Piece { look: Look::Wall, centre, half, entry }),
                Marker::Furniture(centre, half) => layout.pieces.push(Piece { look: Look::Furniture, centre, half, entry: false }),
                Marker::Vault(centre, half, entry) => layout.pieces.push(Piece { look: Look::Vault, centre, half, entry }),
                Marker::Floor(lo, hi) => layout.floors.push((lo, hi)),
                Marker::Door(at) => layout.doors.push(at),
                Marker::Stand(at, face) => layout.places.push(Place { pose: Pose::Stand, at, face }),
                Marker::Sit(at, face) => layout.places.push(Place { pose: Pose::Sit, at, face }),
                Marker::Lie(at, face) => layout.places.push(Place { pose: Pose::Lie, at, face }),
                Marker::Pane(centre, out, size) => layout.panes.push(Glass { centre, out, size }),
                Marker::Flue(at) => layout.flue = at,
                Marker::Prop(at, turn, names) => layout.slots.push(Slot { at, turn, of: names.iter().map(|name| prop_called(name)).collect() }),
            }
        }
        layout.lo = layout.floors.iter().fold(Vec2::MAX, |m, f| m.min(f.0));
        layout.hi = layout.floors.iter().fold(Vec2::MIN, |m, f| m.max(f.1));
        layout
    }
}

trait Xz {
    fn xz(self) -> Vec2;
}

impl Xz for Vec3 {
    fn xz(self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn homes() -> impl Iterator<Item = Kind> {
        KINDS.iter().copied().filter(|kind| kind.architecture().furnished)
    }

    /// Every way a house of this kind can be furnished that matters on its own: each spot
    /// with each thing it can have, the rest as they first come; and a few whole houses.
    fn every_way(kind: Kind) -> Vec<(String, Layout)> {
        let l = kind.layout();
        let mut out = Vec::new();
        for (i, slot) in l.slots.iter().enumerate() {
            for j in 0..slot.of.len() {
                let name = slot.of[j].map_or("none", |p| PROPS[p].0);
                out.push((format!("{kind:?} with {name} in spot {i}"), l.with(&l.furniture(|s, _| if s == i { j } else { 0 }))));
            }
        }
        out.extend((0..16).map(|pick| (format!("{kind:?} furnished by {pick}"), kind.furnished(pick))));
        out
    }

    #[test]
    fn catalog_matches_furnishing_slots() {
        for &kind in KINDS {
            assert_eq!(kind.architecture().furnished, !kind.layout().slots.is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn homes_read_with_a_floor_doors_and_places() {
        for kind in homes() {
            let l = kind.layout();
            assert!(l.floors.len() >= 2, "{kind:?} has its room and its entry");
            assert_eq!(l.doors.len(), 2, "{kind:?} has an outer and an inner door");
            assert!(l.doors[0].z > l.doors[1].z, "the outer door is the one further out");
            assert!(l.places.iter().any(|p| p.pose == Pose::Stand), "{kind:?} has somewhere to stand and work");
            assert!(l.pieces.iter().filter(|p| p.look == Look::Wall).count() > 10);
            assert!(l.panes.len() >= 5 && l.panes.iter().all(|p| p.out.y.abs() < 0.1));
            // The footprint takes in the entry, so the front door is at its front.
            assert!(l.half().x > 2.9 && (l.hi.y - l.doors[0].z).abs() < 0.2);
            assert!(l.slots.len() > 10, "{kind:?} has its furniture to choose");
            for (what, l) in every_way(kind) {
                assert!(l.places.iter().any(|p| p.pose == Pose::Sit) && l.places.iter().any(|p| p.pose == Pose::Lie), "{what} has a seat and a bed");
            }
        }
    }

    #[test]
    fn the_store_reads_as_a_shop_and_a_back_room() {
        let l = Kind::Store.layout();
        assert!(l.floors.len() >= 2, "the shop and the back room");
        assert_eq!(l.doors.len(), 1, "the shop door, and an open doorway to the back");
        assert!(l.slots.is_empty(), "its fittings are built in");
        assert!(l.places.len() == 1 && l.places[0].pose == Pose::Stand, "somewhere behind the counter for whoever keeps shop");
        assert!(l.pieces.iter().filter(|p| p.look == Look::Wall).count() > 10);
        assert!(l.panes.len() >= 8 && l.panes.iter().all(|p| p.out.y.abs() < 0.1));
        assert!((l.hi.y - l.doors[0].z).abs() < 0.2, "the shop door is at its front");
        // Walls high enough for the upstairs, and the upstairs overhead, out of the way of the shop.
        assert!(l.pieces.iter().any(|p| p.look == Look::Wall && p.centre.y + p.half.y > 5.0));
        // A clear way from the shop door through to the back wall, and room to stand behind the counter.
        let low = || l.pieces.iter().filter(|p| p.look != Look::Vault && p.look != Look::Wall);
        let door = l.doors[0].z;
        for z in (0..=((door - l.lo.y) * 10.0) as usize).map(|k| door - k as f32 * 0.1) {
            for x in [-0.6, 0.0, 0.6] {
                assert!(low().all(|p| (Vec2::new(x, z) - p.centre.xz()).abs().cmpgt(p.half.xz() + 0.05).any()), "something in the way at {x}, {z}");
            }
        }
        let keeper = l.places[0].at.xz();
        assert!(l.on_floor(keeper) && low().all(|p| ((keeper - p.centre.xz()).abs() - p.half.xz()).max(Vec2::ZERO).length() > 0.3), "the keeper's spot is clear");
        assert!(low().filter(|p| p.look == Look::Furniture).count() > 12, "it is fitted out");
    }

    #[test]
    fn every_prop_is_in_some_house_and_reads() {
        for (i, (name, ..)) in PROPS.iter().enumerate() {
            assert!(KINDS.iter().any(|k| k.layout().slots.iter().any(|s| s.of.contains(&Some(i)))), "nothing has prop-{name}.glb in it");
            let own = prop(i);
            // Drawn about its own middle, on the floor or on its wall.
            assert!(own.pieces.iter().all(|p| p.centre.xz().length() < 0.3 && p.centre.y - p.half.y > -0.01), "{name} is drawn about its own origin");
        }
    }

    #[test]
    fn houses_differ_in_their_furniture() {
        for kind in homes() {
            let ways: std::collections::HashSet<Vec<usize>> = (0..40).map(|pick| kind.furniture(pick).iter().map(|f| f.prop).collect()).collect();
            assert!(ways.len() > 8, "{kind:?} is furnished only {} ways", ways.len());
        }
    }

    /// How far a spot is from the nearest edge of a box, across the floor; nought inside it.
    fn clear_of(p: &Piece, at: Vec2) -> f32 {
        ((at - p.centre.xz()).abs() - p.half.xz()).max(Vec2::ZERO).length()
    }

    #[test]
    fn furniture_stands_indoors_clear_of_the_walls_and_of_itself() {
        let mut bad = Vec::new();
        for kind in homes() {
            let walls = kind.layout().pieces.len();
            for (what, l) in every_way(kind) {
                let (built, added) = l.pieces.split_at(walls);
                for (n, f) in added.iter().enumerate() {
                    if !l.on_floor(f.centre.xz()) {
                        bad.push(format!("{what}: furniture at {} off the floor", f.centre));
                    }
                    // How far two boxes go into each other, the least way.
                    let into = |o: &Piece| ((f.half + o.half) - (f.centre - o.centre).abs()).min_element();
                    // Not what is overhead: the boxes under the Quonset's arch only roughly follow it.
                    for o in built.iter().filter(|o| o.look != Look::Vault && into(o) > 0.03) {
                        bad.push(format!("{what}: furniture at {} goes {:.2} into what is built at {}", f.centre, into(o), o.centre));
                    }
                    for o in added[n + 1..].iter().filter(|o| into(o) > 0.03) {
                        bad.push(format!("{what}: furniture at {} goes {:.2} into more at {}", f.centre, into(o), o.centre));
                    }
                }
            }
        }
        bad.dedup();
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn whoever_is_at_home_stands_clear_of_the_furniture() {
        let mut bad = Vec::new();
        for kind in homes() {
            for (what, l) in every_way(kind) {
                for place in l.places.iter().filter(|p| p.pose == Pose::Stand) {
                    let at = place.at.xz();
                    assert!(l.on_floor(at), "{what} has a stand at {at} off the floor");
                    // Anything they would be stood in: not the loft overhead.
                    let hits: Vec<_> = l.pieces.iter().filter(|p| p.centre.y - p.half.y < 1.2).filter(|p| clear_of(p, at) < 0.45).map(|p| (p.look, p.centre, p.half)).collect();
                    if !hits.is_empty() {
                        bad.push(format!("{what}: stand at {at} in {hits:?}"));
                    }
                }
            }
        }
        bad.dedup();
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn there_is_room_for_knees_in_front_of_every_seat() {
        let mut bad = Vec::new();
        for kind in homes() {
            for (what, l) in every_way(kind) {
                for place in l.places.iter().filter(|p| p.pose == Pose::Sit) {
                    let (seat, knees) = (place.at.xz(), place.at.xz() + place.face * 0.45);
                    // Anything low their legs would go into, other than what they are sat on.
                    // A table or a bench to work at they put their knees under.
                    let low = |p: &&Piece| p.centre.y - p.half.y < 0.3 && p.centre.y + p.half.y < 0.7;
                    let hits: Vec<_> = l.pieces.iter().filter(low).filter(|p| clear_of(p, seat) > 0.0 && clear_of(p, knees) < 0.05).map(|p| (p.centre, p.half)).collect();
                    if !hits.is_empty() {
                        bad.push(format!("{what}: seat at {seat} has {hits:?} where its knees go"));
                    }
                }
            }
        }
        bad.dedup();
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
