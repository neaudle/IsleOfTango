// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Each .deeds file supplies variants of the same flat saved enum.
//! Keep the tuple layout and tag stable. A field marked => people (etc.)
//! follows that roster on load. Each deed gives its subjects and its line.

use super::Entry;
use crate::game::Game;
use crate::inspect::{Subject, cap, thing, whereabouts, who};
use crate::roster::Remap;
use crate::world::Look;
use glam::{Vec2, Vec3Swizzles};
use serde::{Deserialize, Serialize};

macro_rules! moved {
    ($now:ident, $field:ident => $table:ident) => { $now.$table.get($field)? };
    ($now:ident, $field:ident) => { $field };
}

macro_rules! deeds {
    ($(
        |$game:ident, $about:ident, $it:ident, $name:ident, $near:ident| {
            $(
                $(#[$doc:meta])*
                $kind:ident $( ( $($field:ident : $ty:ty $(=> $table:ident)?),+ ) )?
                => $subjects:expr, $line:expr;
            )+
        },
    )*) => {
        #[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
        pub enum Deed {
            $($( $(#[$doc])* $kind $( ( $($ty),+ ) )?, )+)*
        }

        impl Deed {
            /// The same deed as an island that counts its lists differently
            /// would write it, if everything it is about is still there.
            pub fn moved(self, now: &Remap) -> Option<Self> {
                Some(match self {
                    $($( Self::$kind $( ( $($field),+ ) )? =>
                        Self::$kind $( ( $(moved!(now, $field $(=> $table)?)),+ ) )?, )+)*
                })
            }

            pub(super) fn known(tag: &str) -> bool {
                matches!(tag, $($(stringify!($kind))|+)|*)
            }
        }

        impl Entry {
            #[allow(unused_variables)]
            pub(crate) fn concerns(&self, game: &Game, about: Subject) -> bool {
                let near = || nearby(game, about, self.at, true);
                let direct = match self.deed {
                    $($( Deed::$kind $( ( $($field),+ ) )? => {
                        let ($game, $about, $near) = (game, about, near);
                        $subjects
                    }, )+)*
                };
                direct || nearby(game, about, self.at, false)
            }

            #[allow(unused_variables)]
            pub(crate) fn tell(&self, game: &Game, about: Subject) -> String {
                let it = |i| if about == Subject::Item(i) { "it".to_string() } else { thing(game, i) };
                let name = |p| who(game, p);
                let line: String = match self.deed {
                    $($( Deed::$kind $( ( $($field),+ ) )? => {
                        let ($game, $about, $it, $name) = (game, about, it, name);
                        $line
                    }, )+)*
                };
                format!("{}, {}.", cap(&line), whereabouts(game, Vec2::from(self.at)))
            }
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/deeds.rs"));

// Buildings also remember what happened on their doorstep.
fn nearby(game: &Game, about: Subject, at: [f32; 2], any_fixture: bool) -> bool {
    let Subject::Fixture(k) = about else { return false };
    let ob = &game.world.obstacles[k];
    (any_fixture || matches!(ob.look, Look::House | Look::Depot | Look::Bunker | Look::Hut | Look::Skiff | Look::Relay | Look::Dish | Look::Engine | Look::Mast))
        && ob.centre.xz().distance(Vec2::from(at)) < ob.half.x.max(ob.half.z) + 5.0
}

fn hole_name(game: &Game, h: usize) -> String {
    game.holes.get(h).map_or("a wall".into(), |hole| crate::walls::name(game, hole.ob))
}
