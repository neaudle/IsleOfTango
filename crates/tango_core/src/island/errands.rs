// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What people are waiting for, and the lost things that are somebody's.
//!
//! Every file in `errands/` is one of them and is found by the build; there
//! is no list to add it to. `paint.rs` gives `thing`, the loose thing it is
//! about and where that starts out, `TAG`, what a save calls the thing, and
//! `errand`, who it is for and what comes of it. A save knows an errand by
//! that tag, so the file can be renamed but the tag is for good.
//!
//! The file's name in capitals (`PAINT_ERRAND`) is its place in the game's
//! list of errands. They stand in name order, so that place moves when a
//! new one is written: use the name, never the number.

use super::residents::{BRAM, IBUKI, KAEDE, MARO, RENN, TOVE, bram, tove};
use super::{FLOAT_AT, FOLD_ALONG, GREENS_AT, LAMP_AT, PADDLE_AT, crate_top, laid, on};
use crate::cargo::{Item, ItemKind};
use crate::people::{Errand, Stage};
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};

macro_rules! errands {
    ($($name:ident $NAME:ident $file:literal,)*) => {
        $(
            #[path = $file]
            mod $name;
        )*

        #[allow(non_camel_case_types)]
        enum Order { $($name,)* }
        $(pub const $NAME: usize = Order::$name as usize;)*

        /// The thing each errand is about, where it lies at the start.
        pub(super) fn things(world: &World) -> Vec<Item> {
            vec![$($name::thing(world).tagged($name::TAG),)*]
        }

        pub(super) fn errands(world: &World) -> Vec<Errand> {
            let stock = super::stock(world);
            let thing = |tag: &str| super::tagged(&stock, tag).expect("an errand is about a thing in stock");
            vec![$($name::errand(world, thing($name::TAG)),)*]
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/errands.rs"));

/// What a save calls Tove's paddle: her skiff goes nowhere without it.
pub const PADDLE_TAG: &str = paddle::TAG;

/// Something somebody is waiting on: it is set down on `bench`, and they
/// stand at `stand` to do `work` seconds of whatever it was wanted for.
/// The notes are how it reads while it is awaited, in hand and done.
#[allow(clippy::too_many_arguments)]
fn parcel(who: usize, item: usize, what: &'static str, place: &'static str, notes: [&'static str; 3], bench: Vec3, stand: Vec2, work: f32) -> Errand {
    Errand {
        who,
        item,
        what,
        place,
        notes,
        collection: None,
        bench,
        bench_yaw: 0.0,
        stand,
        work,
        find: false,
        sign: None,
        trip: Default::default(),
        known: true,
        sender: None,
        stage: Stage::Waiting,
        progress: 0.0,
        delivered: None,
        finished: None,
        told: None,
    }
}

/// A lost thing: nobody is waiting on it, but its owner knows it on sight.
#[allow(clippy::too_many_arguments)]
fn find(who: usize, item: usize, what: &'static str, place: &'static str, notes: [&'static str; 3], bench: Vec3, bench_yaw: f32, stand: Vec2) -> Errand {
    Errand { bench_yaw, find: true, known: false, ..parcel(who, item, what, place, notes, bench, stand, 0.0) }
}
