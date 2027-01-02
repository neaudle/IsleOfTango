// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A house modelled inside and out in Blender (`house-gable.glb`,
//! `house-quonset.glb`), painted in its own colours. The boxes that
//! `tango_core::homes::layout` reads for walls, floors and furniture are in
//! the same export, imported into its companion layout. Its furniture comes from files of its own
//! (`prop-*.glb`), the pieces this house has, put where the house says. The
//! doors are hung on their own, and swing open for whoever comes up to them.

use super::houses::{Paint, Shop, name_board, porch};
use super::{Lived, NightLight, Skin};
use crate::models::{Model, model};
use crate::scene::srgb;
use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use bevy::scene::SceneInstanceReady;
use tango_core::homes::{self, Home, Kind, TALL};
use tango_core::world::{Obstacle, World};

/// The colour of each house's doors.
const DOORS: [u32; 5] = [0xe9e4d6, 0x243b53, 0xa63b30, 0x2c5a48, 0xdba628];
/// What the sofas and the quilts are covered in, from house to house.
const FABRIC: [u32; 5] = [0x5d7a6a, 0x8a4b3a, 0x4a5f7a, 0x7a6a4a, 0x6a4a6a];
const QUILTS: [u32; 5] = [0xd8a63c, 0xa34a3c, 0x3b8a5a, 0x6c8799, 0xc98f5a];
/// How far a door swings in, rad, and how near somebody has to be to have it open, m.
const SWUNG: f32 = 1.65;
const NEAR: f32 = 1.7;
/// How far the model's own skirt comes down below the floor, m.
const SKIRTED: f32 = 1.75;

macro_rules! houses {
    ($($kind:ident $stem:literal $style:tt),* $(,)?) => {
        fn file(kind: Kind) -> Model {
            match kind {
                $(Kind::$kind => Model {
                    name: kind.file(),
                    bytes: include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/models/", $stem, ".glb")),
                }),*
            }
        }
    };
}
include!("../../../../houses.rs");

macro_rules! props {
    ($($name:literal),* $(,)?) => {
        const PROPS: &[Model] = &[$(Model {
            name: concat!("prop-", $name, ".glb"),
            bytes: include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/models/prop-", $name, ".glb")),
        }),*];
    };
}
include!("../../../assets/models/props.rs");

/// A door on its hinge, in the house's frame: which way it hangs and how far open it is.
#[derive(Component)]
pub(super) struct Leaf {
    shut: Quat,
    open: f32,
}

/// Glass you can see in through: dark by day, warm when the lamp is lit.
pub(super) fn clear(lit: bool) -> StandardMaterial {
    // Lit, it glows from the street the way a lamp in a room does, and the room still shows
    // through. Blending takes the glow down with the glass, so it is turned up to make up for it.
    let (tint, emissive, alpha) = if lit { (0xffe0a0, LinearRgba::rgb(4.4, 2.5, 0.85), 0.34) } else { (0xb8ccd6, LinearRgba::BLACK, 0.22) };
    StandardMaterial { base_color: srgb(tint).with_alpha(alpha), emissive, perceptual_roughness: 0.08, reflectance: 0.6, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() }
}

/// Whether a node of the model is one of the boxes and markers only the simulation reads.
fn marker(name: &str) -> bool {
    // Blender numbers a name it has seen before: `Floor.Main.001` is still a marker, `Floor.001` is not.
    let name = match name.rsplit_once('.') {
        Some((stem, n)) if n.chars().all(|c| c.is_ascii_digit()) => stem,
        _ => name,
    };
    ["Solid.", "Vault.", "Floor.", "Stand.", "Sit.", "Lie.", "Pane.", "Door.", "Prop."].iter().any(|p| name.starts_with(p)) || name == "Flue"
}

pub(super) fn build(shop: &mut Shop, world: &World, root: Entity, ob: &Obstacle, kind: Kind) {
    let h = ob.half;
    let v = Vec3::new;
    let floor = h.y - TALL;
    let layout = kind.layout();
    let middle = layout.middle();
    let home = Home::of(world, ob);
    let r = |salt: u32| world.scatter(ob.centre.x as i32, ob.centre.z as i32, 500 + salt);
    let door = DOORS[(r(4) * DOORS.len() as f32) as usize % DOORS.len()];
    let glass = shop.materials.add(clear(false));
    let lamp = shop.materials.add(StandardMaterial { base_color: srgb(0xe8dcc0), ..default() });
    // The room's own light, which comes on with the lamps when somebody is in.
    let centre = v(0.0, floor + 2.3, 0.0);
    let light = shop
        .commands
        .spawn((PointLight { color: Color::srgb(1.0, 0.76, 0.45), intensity: 0.0, range: 11.0, shadows_enabled: false, ..default() }, Transform::from_translation(centre), ChildOf(root)))
        .id();
    let step = ob.centre.xz() + ob.dir_to_world(Vec3::Z).xz() * (h.z + 0.9);
    if let Some(house) = homes::house_at(world, step) {
        shop.commands.entity(root).insert(Lived { house, glass: glass.clone(), lit: false, inside: Some((lamp.clone(), light)) });
    }

    // The model has its floor at nought and its footprint about its middle.
    let at = Transform::from_xyz(-middle.x, floor, -middle.y);
    let dyes = [("Paint", home.paint), ("Trim", home.trim), ("Tin", home.tin), ("Door", door), ("Stencil", home.trim), ("Skirting", home.skirting)];
    let dyes = dyes.into_iter().chain([("Sofa", FABRIC[(r(5) * 5.0) as usize % 5]), ("Quilt", QUILTS[(r(6) * 5.0) as usize % 5])]).collect();
    let dress = Dress { dyes, glass: glass.clone(), lamp: lamp.clone() };
    shop.commands.spawn((file(kind), at, dress.clone(), ChildOf(root)));
    // Its furniture, each piece from its own file.
    for piece in kind.furniture(homes::furnishing(ob)) {
        let put = Transform::from_xyz(piece.at.x - middle.x, floor + piece.at.y, piece.at.z - middle.y).with_rotation(piece.turn);
        shop.commands.spawn((PROPS[piece.prop], put, dress.clone(), ChildOf(root)));
    }
    // The doors, each hung on its hinge and shut.
    for hinge in &layout.doors {
        let shut = Quat::IDENTITY;
        let hung = Transform::from_translation(v(hinge.x - middle.x, floor + hinge.y, hinge.z - middle.y));
        shop.commands.spawn((model!("house-door.glb"), hung, Leaf { shut, open: 0.0 }, ChildOf(root))).observe(
            move |ready: On<SceneInstanceReady>, mut commands: Commands, children: Query<&Children>, finishes: Query<&GltfMaterialName>, mut materials: ResMut<Assets<StandardMaterial>>, held: Query<&MeshMaterial3d<StandardMaterial>>| {
                for part in children.iter_descendants(ready.entity) {
                    if finishes.get(part).is_ok_and(|n| n.0 == "Door")
                        && let Ok(original) = held.get(part)
                        && let Some(mut finish) = materials.get(original).cloned()
                    {
                        finish.base_color = srgb(door);
                        commands.entity(part).insert(MeshMaterial3d(materials.add(finish)));
                    }
                }
            },
        );
    }

    let mut bag = super::Bag::default();
    let trim: Paint = shop.flat(home.trim);
    skirt(shop, &mut bag, world, ob, kind, floor);
    if let Some(plot) = world.plot_of(ob) {
        // The store's board is up over its awning, where the upstairs begins.
        let board = kind.architecture().board;
        if !plot.name.is_empty() {
            name_board(shop, root, plot.name, v(0.0, floor + board, h.z + 0.08));
        }
        porch(shop, &mut bag, plot, &home, h.z, floor);
    }
    // A lamp by the door, left on for whoever is still out.
    let lens = shop.kit.lens(shop.materials);
    bag.block(&lens, v(0.12, 0.16, 0.1), v(0.86, floor + 2.2, h.z + 0.06));
    bag.block(&trim, v(0.16, 0.04, 0.14), v(0.86, floor + 2.3, h.z + 0.07));
    shop.commands.spawn((NightLight(55_000.0), PointLight { color: Color::srgb(1.0, 0.78, 0.5), intensity: 0.0, range: 9.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.86, floor + 2.15, h.z + 0.5), ChildOf(root)));
    bag.spawn(shop.commands, shop.meshes, root);
}

/// How a house or a piece of its furniture is to be painted once it is loaded.
#[derive(Component, Clone)]
pub(super) struct Dress {
    dyes: Vec<(&'static str, u32)>,
    glass: Handle<StandardMaterial>,
    lamp: Handle<StandardMaterial>,
}

/// Hide the markers of a house or its furniture, paint it in the house's colours, and give
/// it the house's own glass and lamps, which light up when the house does.
pub(super) fn dress(
    ready: On<SceneInstanceReady>,
    dresses: Query<&Dress>,
    mut commands: Commands,
    children: Query<&Children>,
    names: Query<&Name>,
    finishes: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(dress) = dresses.get(ready.entity) else { return };
    let mut dyed: Vec<(&'static str, Handle<StandardMaterial>)> = Vec::new();
    for part in children.iter_descendants(ready.entity) {
        if names.get(part).is_ok_and(|n| marker(n.as_str())) {
            commands.entity(part).insert(Visibility::Hidden);
            continue;
        }
        let Ok((name, original)) = finishes.get(part) else { continue };
        let handle = match name.0.as_str() {
            "Glass" => dress.glass.clone(),
            "Lamp" => dress.lamp.clone(),
            other => {
                let Some(&(key, hex)) = dress.dyes.iter().find(|d| d.0 == other) else { continue };
                if let Some((_, h)) = dyed.iter().find(|d| d.0 == key) {
                    h.clone()
                } else {
                    let Some(mut finish) = materials.get(original).cloned() else { continue };
                    finish.base_color = srgb(hex);
                    let h = materials.add(finish);
                    dyed.push((key, h.clone()));
                    h
                }
            }
        };
        commands.entity(part).insert(MeshMaterial3d(handle));
    }
}

/// The model's skirt stops short of the ground where the hill falls away:
/// boards on down from it, under the room and under the entry.
fn skirt(shop: &mut Shop, bag: &mut super::Bag, world: &World, ob: &Obstacle, kind: Kind, floor: f32) {
    let layout = kind.layout();
    let middle = layout.middle();
    let home = Home::of(world, ob);
    let boards = shop.skin(Skin::Planks, home.skirting, 2);
    for &(lo, hi) in &layout.floors {
        let (lo, hi) = (lo - middle, hi - middle);
        // The lowest the ground gets along this part of the footprint.
        let ground = [(lo.x, lo.y), (hi.x, lo.y), (lo.x, hi.y), (hi.x, hi.y), ((lo.x + hi.x) * 0.5, lo.y), ((lo.x + hi.x) * 0.5, hi.y), (lo.x, (lo.y + hi.y) * 0.5), (hi.x, (lo.y + hi.y) * 0.5)]
            .into_iter()
            .map(|(x, z)| {
                let p = ob.centre + ob.dir_to_world(Vec3::new(x, 0.0, z));
                world.height(p.x, p.z) - ob.centre.y
            })
            .fold(f32::MAX, f32::min);
        let top = floor - SKIRTED + 0.05;
        if ground > top - 0.05 {
            continue;
        }
        let (half, mid) = ((hi - lo) * 0.5 - 0.03, (hi + lo) * 0.5);
        let mesh = super::shape::shell(half.x, half.y, ground - 0.4, top, 0.0, super::houses::UPRIGHT);
        bag.add(&boards, mesh, Transform::from_xyz(mid.x, 0.0, mid.y));
    }
}

/// Doors swing in for the rover or anybody who comes up to them, and fall to again after.
pub(super) fn swing(play: Res<crate::Play>, time: Res<Time>, mut doors: Query<(&mut Leaf, &mut Transform, &GlobalTransform)>) {
    let game = &play.game;
    let dt = if play.paused { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    for (mut leaf, mut at, seen) in &mut doors {
        // The middle of the doorway, from the hinge along the shut door.
        let shut = seen.rotation() * Quat::from_rotation_y(-leaf.open);
        let mid = seen.translation() + shut * Vec3::X * 0.55;
        let near = |p: Vec3| p.xz().distance(mid.xz()) < NEAR && (p.y - mid.y).abs() < 2.0;
        let someone = near(game.rover.pos) || game.people.iter().any(|p| near(p.pos));
        let want = if someone { SWUNG } else { 0.0 };
        // Pushed open quickly, and pulled to more slowly by its spring.
        let rate = if want > leaf.open { 4.0 } else { 1.6 };
        leaf.open += (want - leaf.open).clamp(-rate * dt, rate * dt);
        let turned = leaf.shut * Quat::from_rotation_y(leaf.open);
        if at.rotation != turned {
            at.rotation = turned;
        }
    }
}
