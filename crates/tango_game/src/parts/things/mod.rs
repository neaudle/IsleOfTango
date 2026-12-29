// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loose things: whatever can be picked up, carried and dropped, each
//! drawn to its real size where the game has it.
//!
//! Every file in `things/kinds/` draws the kind of the same name in
//! `tango_core/src/cargo/kinds/` (`tote.rs` for `ItemKind::Tote`) and is
//! found by the build; there is no list to add it to. A kind with no file
//! here yet is a plain box of the right size, so the two halves of a new
//! thing can be written by different people on different days. A file
//! gives `View` and says how it is `Drawn`: `build` hangs the pieces on the
//! thing's root, and `plugin` adds whatever systems the kind needs to keep
//! itself up to date (most need none).

use crate::scene::{paint, part, srgb};
use crate::rest::Settle;
use bevy::prelude::*;
use tango_core::cargo::ItemKind;

/// One loose thing, by its place in the game's list.
#[derive(Component)]
pub struct ItemView(usize);

/// What a kind's file is told about the one it is drawing.
pub struct Thing {
    /// Its place in the game's list of things.
    pub index: usize,
    /// Half size (x across, y up, z along), m.
    pub half: Vec3,
    /// The colour of whoever it is for, if it is anybody's errand.
    pub tape: Option<u32>,
    /// The name saves know it by: some kinds come in more than one colour.
    pub tag: &'static str,
}

pub trait Drawn {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing);
    fn plugin(_app: &mut App) {}
}

fn block(x: f32, y: f32, z: f32) -> Mesh {
    Mesh::from(Cuboid::new(x, y, z))
}

pub use haul_motors::motor as motor_can;
pub use air_gauge::sender as air_gauge;
pub use meter_box::case as meter_case;
pub use relay_box::case as relay_case;

/// The buff label on a part the depot has for sale, gone once it is paid for.
#[derive(Component)]
struct ForSale(usize);

fn tag(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing, at: Vec3) {
    let label = commands.spawn((ForSale(thing.index), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.35)), Visibility::Inherited)).id();
    commands.entity(root).add_child(label);
    part(commands, meshes, label, block(0.05, 0.003, 0.028), paint(materials, 0xe8d28a, 0.95), Transform::from_xyz(0.0, 0.002, 0.0));
    part(commands, meshes, label, block(0.022, 0.001, 0.004), paint(materials, 0xb8372b, 0.9), Transform::from_xyz(0.004, 0.004, 0.0));
    part(commands, meshes, label, block(0.005, 0.001, 0.005), paint(materials, 0x3a3428, 0.9), Transform::from_xyz(-0.019, 0.004, 0.0));
}

fn sold(play: Res<crate::Play>, mut tags: Query<(&ForSale, &mut Visibility)>) {
    for (tag, mut visibility) in &mut tags {
        let unpaid = tag.0 < play.game.items.len() && play.game.owing(tag.0).is_some();
        visibility.set_if_neq(if unpaid { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// A kind nobody has drawn yet: bare board the size of the real thing.
fn plain(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
    let h = thing.half;
    part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, 0xc9c2b0, 0.9), Transform::IDENTITY);
}

macro_rules! things {
    ($($name:ident $Kind:ident $file:literal,)*) => {
        $(
            #[path = $file]
            mod $name;
        )*

        fn draw(kind: ItemKind, commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
            #[allow(unreachable_patterns)]
            match kind {
                $(ItemKind::$Kind => <$name::View as Drawn>::build(commands, meshes, materials, root, thing),)*
                _ => plain(commands, meshes, materials, root, thing),
            }
        }

        fn behaviours(app: &mut App) {
            $(<$name::View as Drawn>::plugin(app);)*
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/things.rs"));

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (follow, sold).in_set(crate::Stage::Show));
    behaviours(app);
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for (index, item) in play.game.items.iter().enumerate() {
        let tape = play.game.errands.iter().find(|e| e.item == index).and_then(|e| play.game.people.get(e.who)).map(|p| p.build.top);
        let root = commands.spawn((ItemView(index), Transform::from_translation(item.pos).with_rotation(item.rot), Visibility::Visible)).id();
        draw(item.kind, &mut commands, &mut meshes, &mut materials, root, &Thing { index, half: item.half, tape, tag: item.tag });
    }
}

/// Each thing is drawn where the game has it this frame.
/// A fitting that is on the rover is drawn as part of the rover instead.
fn follow(play: Res<crate::Play>, mut views: Query<(&ItemView, &mut Transform, &mut Visibility)>) {
    for (view, mut t, mut visibility) in &mut views {
        if let Some(item) = play.game.items.get(view.0) {
            let flying = item.kind == ItemKind::Drone && play.game.drone.out() && play.game.kit.wears(item.tag);
            // Something held or lying still only moves if the ferry under it does.
            let (translation, rotation) = if flying {
                (play.game.shown(item.pos, play.game.drone.vel), item.rot)
            } else if item.carried || item.asleep {
                (play.game.shown(item.pos, Vec3::ZERO), item.rot)
            } else {
                play.game.shown_pose(item.pos, item.rot, item.vel, item.ang)
            };
            let scale = t.scale;
            t.settle(Transform { translation, rotation, scale });
            // These look the same on it as off it.
            let itself = matches!(item.kind, ItemKind::Winch | ItemKind::SparePack | ItemKind::ManualBox | ItemKind::AutoBox | ItemKind::FieldControl | ItemKind::RaceControl | ItemKind::Drone);
            visibility.set_if_neq(if !itself && play.game.kit.wears(item.tag) { Visibility::Hidden } else { Visibility::Visible });
        }
    }
}
