// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loose things the island starts with that are nobody's errand: the
//! jetty's battery, the timber stacks, the dinner tins.
//!
//! Every file in `stock/` is found by the build; there is no list to add it
//! to. Each gives `things`, the things it sets down and where. Give every
//! one a tag of its own with `tagged`: that is how a save finds it again,
//! so a tag is never changed and a retired one never used twice. The thing
//! an errand is about lives in that errand's own file instead.
//!
//! Things stand in the game's list in no order anybody should rely on.
//! Find one with `island::tagged`, never by number.

use super::{TINS, on, tin_shelf};
use crate::cargo::{Item, ItemKind};
use crate::world::World;

macro_rules! stock {
    ($($name:ident $file:literal,)*) => {
        $(
            #[path = $file]
            mod $name;
        )*

        pub(super) fn things(world: &World) -> Vec<Item> {
            let mut all = Vec::new();
            $(all.extend($name::things(world));)*
            all
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/stock.rs"));
