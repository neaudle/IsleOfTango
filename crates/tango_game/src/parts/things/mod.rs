// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loose things: whatever can be picked up, carried and dropped, each
//! drawn to its real size where the game has it.
//!
//! Every file in `things/kinds/` draws the kind of the same name in
//! `tango_core/src/cargo/kinds/` (`plank.rs` for `ItemKind::Plank`) and is
//! found by the build; there is no list to add it to. A kind with no file
//! here yet is a plain box of the right size, so the two halves of a new
//! thing can be written by different people on different days. A file
//! gives `View` and says how it is `Drawn`: `build` hangs the pieces on the
//! thing's root, and `plugin` adds whatever systems the kind needs to keep
//! itself up to date (most need none).

use crate::scene::{paint, part, srgb};
use crate::rest::Settle;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::cargo::ItemKind;

/// One loose thing, by its place in the game's list.
#[derive(Component)]
pub struct ItemView(usize);

/// What a kind's file is told about the one it is drawing.
pub struct Thing<'a> {
    /// Its place in the game's list of things.
    pub index: usize,
    /// Half size (x across, y up, z along), m.
    pub half: Vec3,
    /// Its tag: some kinds come in more than one colour.
    pub tag: &'a str,
}

pub trait Drawn {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing);
    fn plugin(_app: &mut App) {}
}

fn block(x: f32, y: f32, z: f32) -> Mesh {
    Mesh::from(Cuboid::new(x, y, z))
}

/// Turned on a wheel: `(out, up)` from the middle of the bottom, round and back.
pub(crate) fn turned(line: &[(f32, f32)], about: u32) -> Mesh {
    let (mut at, mut order) = (Vec::new(), Vec::new());
    for &(r, y) in line {
        at.extend((0..about).map(|k| {
            let a = k as f32 * TAU / about as f32;
            [r * a.cos(), y, r * a.sin()]
        }));
    }
    for i in 1..line.len() as u32 {
        for k in 0..about {
            let next = (k + 1) % about;
            let [a, b, c, d] = [(i - 1) * about + k, (i - 1) * about + next, i * about + k, i * about + next];
            order.extend([a, c, b, b, c, d]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_indices(Indices::U32(order))
        .with_computed_smooth_normals()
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
    app.add_systems(Startup, setup).add_systems(Update, follow.in_set(crate::Stage::Show));
    behaviours(app);
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut finish = None;
    for (index, item) in play.game.items.iter().enumerate() {
        let root = commands.spawn((ItemView(index), Transform::from_translation(item.pos).with_rotation(item.rot), Visibility::Visible)).id();
        // What goes on the rover is drawn there, lying about or not.
        if let Some(mesh) = crate::rover_view::fittings::lying(item.kind, item.half) {
            let finish = finish.get_or_insert_with(|| materials.add(StandardMaterial { perceptual_roughness: 0.65, ..default() })).clone();
            part(&mut commands, &mut meshes, root, mesh, finish, Transform::IDENTITY);
            continue;
        }
        draw(item.kind, &mut commands, &mut meshes, &mut materials, root, &Thing { index, half: item.half, tag: &item.tag });
    }
}

/// Each thing is drawn where the game has it this frame.
fn follow(play: Res<crate::Play>, mut views: Query<(&ItemView, &mut Transform, &mut Visibility)>) {
    for (view, mut t, mut seen) in &mut views {
        if let Some(item) = play.game.items.get(view.0) {
            // On the rover it is the rover's to draw.
            seen.set_if_neq(if item.fitted.is_some() { Visibility::Hidden } else { Visibility::Visible });
            // Something held or lying still is where the last step left it.
            let (translation, rotation) = if item.carried || item.asleep {
                // What is part of a boat goes as fast as the boat.
                let going = if item.carried { play.game.boats.takes_along(view.0) } else { None };
                (play.game.shown(item.pos, going.unwrap_or(Vec3::ZERO)), item.rot)
            } else {
                play.game.shown_pose(item.pos, item.rot, item.vel, item.ang)
            };
            // No two fish are the same size, and the same one is another the next time.
            let scale = if item.kind == ItemKind::Fish { item.half / ItemKind::Fish.build().0 } else { Vec3::ONE };
            t.settle(Transform { translation, rotation, scale });
        }
    }
}
