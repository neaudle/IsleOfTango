// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the islands run out of: the loads that go round again and again.
//!
//! Every file in `runs/` is one of them and is found by the build; there is
//! no list to add it to. Each gives `route`: who packs the load, who is
//! waiting for it, where it is set out and where it goes, and how long it
//! lasts them. The container is a loose thing with the route's tag, which
//! is for good, and it goes back and forth full and empty. What happens to
//! it on the way is in `crate::runs`.

use super::residents::{BRAM, IBUKI, MARO, MILLA, RENN, SORREL, TORGNY, bram};
use super::{BELT_ERRAND, FOLD_ALONG, FOLD_SOUTH, PEN, PEN_HALF, laid, stavewick};
use crate::cargo::{Item, ItemKind};
use crate::runs::{Icon, Route, Spot};
use crate::world::World;
use glam::{Quat, Vec2, Vec3Swizzles};

macro_rules! runs {
    ($($name:ident $NAME:ident $file:literal,)*) => {
        $(
            #[path = $file]
            mod $name;
        )*

        #[allow(non_camel_case_types)]
        enum Order { $($name,)* }
        $(pub const $NAME: usize = Order::$name as usize;)*

        pub fn routes(world: &World) -> Vec<Route> {
            vec![$($name::route(world),)*]
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/runs.rs"));

/// The containers, each where it is packed.
pub(super) fn things(world: &World) -> Vec<Item> {
    routes(world).into_iter().map(|r| Item::at(r.kind, r.out.at, Quat::IDENTITY).tagged(r.tag)).collect()
}

/// A thing of this kind on the ground at `at`, reached from `stand`.
fn spot(world: &World, kind: ItemKind, at: Vec2, stand: Vec2) -> Spot {
    Spot { at: laid(world, kind, at), stand }
}
