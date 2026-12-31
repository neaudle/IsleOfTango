// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loose things the island starts with.
//!
//! Every file in `stock/` is found by the build; there is no list to add it
//! to. Each gives `things`, the things it sets down and where.
//!
//! Item list order can change; `island::tagged` looks up items by tag.

use super::on;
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
