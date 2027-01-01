// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An umbrella: eight panels of waxed cloth on eight ribs, a wooden shaft
//! and a crook to hang it up by. The cloth goes up, comes down, and in the wrong wind goes
//! inside out (see `tango_core::canopy`).

use super::*;
use bevy::{gltf::GltfMaterialName, mesh::morph::MorphWeights, scene::SceneInstanceReady};
use tango_core::canopy;
use tango_core::people::brolly::RIM;

pub struct View;

#[derive(Component)]
struct Canopy(usize);

#[derive(Component)]
struct Sheer {
    item: usize,
    colours: Option<[u32; 3]>,
    cloth: Vec<Handle<StandardMaterial>>,
    shows: f32,
}

const SHEER: f32 = 0.22;

impl Drawn for View {
    fn build(commands: &mut Commands, _: &mut Assets<Mesh>, _: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let colours = tango_core::people::brolly::TAGS.iter().position(|&tag| tag == thing.tag).map(|i| {
            const FABRICS: [[u32; 3]; 6] = [
                [0x247975, 0xd9e0c8, 0xd98a4a],
                [0xba4156, 0xf6c5a2, 0x367977],
                [0xd09a3a, 0xfce69d, 0x8a4b3a],
                [0x4a4568, 0x9892bf, 0xd4b45c],
                [0x36618a, 0xc3dedf, 0xd45a38],
                [0x517540, 0xa6bd76, 0xd9c79a],
            ];
            let mut cloth = FABRICS[i % FABRICS.len()];
            if i >= FABRICS.len() {
                cloth.swap(0, 1);
            }
            cloth
        });
        let sheer = Sheer { item: thing.index, colours, cloth: Vec::new(), shows: 1.0 };
        commands.spawn((crate::models::model!("umbrella.glb"), sheer, Transform::IDENTITY, ChildOf(root))).observe(bind);
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, (open, see_through).in_set(crate::Stage::Show));
    }
}

// Only the fabric fades. Keep the shaft and metalwork visible while driving.
fn bind(
    ready: On<SceneInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    mut umbrellas: Query<&mut Sheer>,
    shapes: Query<(), With<MorphWeights>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    finishes: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
) {
    let mut umbrella = umbrellas.get_mut(ready.entity).unwrap();
    for part in children.iter_descendants(ready.entity) {
        if shapes.contains(part) {
            commands.entity(part).insert(Canopy(umbrella.item));
        }
        if let Ok((name, material)) = finishes.get(part)
            && name.0.starts_with("Wax ")
        {
            // glTF shares the originals. Fading the driver's canopy must
            // leave every other umbrella opaque, even one in the same colours.
            let Some(mut fabric) = materials.get(material).cloned() else { continue };
            if let Some([main, alternate, patch]) = umbrella.colours {
                fabric.base_color = match name.0.as_str() {
                    "Wax Tangerine" => srgb(main),
                    "Wax Cream" => srgb(alternate),
                    "Wax Patch" => srgb(patch),
                    _ => fabric.base_color,
                };
            }
            let finish = materials.add(fabric);
            commands.entity(part).insert(MeshMaterial3d(finish.clone()));
            umbrella.cloth.push(finish);
        }
    }
}

/// The one in Chompy's mouth streams back between the driver and the road, so they
/// can see through it from there while going along. Nobody else can.
fn see_through(play: Res<crate::Play>, time: Res<Time>, mut all: Query<&mut Sheer>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let game = &play.game;
    let hides = game.has_umbrella().filter(|&i| game.cloth(i).0 > 0.3).filter(|&i| {
        let (eye, forward) = play.view;
        let to = game.items[i].pos + game.items[i].rot * Vec3::Y * RIM - eye;
        play.at_the_wheel() && play.shot.is_none() && game.rover.speed().abs() > 1.0 && to.length() < 6.0 && to.angle_between(forward) < 0.6
    });
    for mut s in &mut all {
        let want = if hides == Some(s.item) { SHEER } else { 1.0 };
        if s.shows == want {
            continue;
        }
        let by = 2.5 * time.delta_secs();
        s.shows += (want - s.shows).clamp(-by, by);
        for cloth in &s.cloth {
            if let Some(m) = materials.get_mut(cloth) {
                m.base_color.set_alpha(s.shows);
                m.alpha_mode = if s.shows < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque };
            }
        }
    }
}

// The intermediate pose keeps the rib tips swinging in an arc. Fold even
// a blown-out canopy into the same bundle before the simulation clears flip.
fn pose(up: f32, flip: f32) -> [f32; 3] {
    let closed = (1.0 - 2.0 * up).max(0.0);
    let spread = (2.0 * up - 1.0).max(0.0);
    [closed * (1.0 - flip) + (1.0 - up) * flip, (1.0 - closed - spread) * (1.0 - flip), up * flip]
}

fn open(play: Res<crate::Play>, meshes: Res<Assets<Mesh>>, mut umbrellas: Query<(&Sheer, &mut Transform)>, mut shapes: Query<(&Canopy, &mut MorphWeights)>) {
    let game = &play.game;
    for (umbrella, mut t) in &mut umbrellas {
        t.settle(if game.items.get(umbrella.item).is_some_and(canopy::furled) {
            Transform::from_translation(canopy::SLID).with_rotation(canopy::laid())
        } else {
            Transform::IDENTITY
        });
    }
    for (canopy, shape) in &mut shapes {
        let (up, flip) = game.cloth(canopy.0);
        let [furled, opening, inverted] = pose(up, flip);
        crate::models::shape_keys(&meshes, shape, &[("Furled", furled), ("Opening", opening), ("Inverted", inverted)]);
    }
}
