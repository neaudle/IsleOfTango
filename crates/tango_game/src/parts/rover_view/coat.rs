// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The paint a machine has been splashed with (`tango_core::paint`), over its own.

use super::Piece;
use crate::scene::srgb;
use bevy::asset::uuid_handle;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use tango_core::paint::{BLOTS, COLOURS, Daub};

const SHADER: Handle<Shader> = uuid_handle!("5b0c0f3e-7d1a-4e7b-9a44-2f1f0c6b9a17");

#[derive(ShaderType, Reflect, Debug, Clone, Default, PartialEq)]
struct Splashed {
    at: [Vec4; BLOTS],
    colour: [Vec4; BLOTS],
    tread: Vec4,
    many: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(crate) struct Coat {
    #[uniform(100)]
    on: Splashed,
}

impl MaterialExtension for Coat {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub(super) type Coated = ExtendedMaterial<StandardMaterial, Coat>;

/// A piece that takes paint, and whose it is: the rover's, 0, or the trailer's, 1.
#[derive(Component)]
pub(super) struct Takes(pub usize);

/// Something of a machine's, in its own paint and ready to have more on it.
pub(super) fn finish(coats: &mut Assets<Coated>, rough: f32, metal: f32) -> MeshMaterial3d<Coated> {
    MeshMaterial3d(coats.add(Coated { base: StandardMaterial { perceptual_roughness: rough, metallic: metal, ..default() }, extension: default() }))
}

pub(crate) fn linear(hue: u8) -> Vec4 {
    let colour = srgb(COLOURS[(hue as usize).clamp(1, COLOURS.len()) - 1]).to_linear();
    Vec4::new(colour.red, colour.green, colour.blue, 1.0)
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Coated>::default());
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(SHADER.id(), Shader::from_wgsl(include_str!("coat.wgsl"), "coat.wgsl"));
    app.add_systems(Update, wear.in_set(crate::Stage::Show));
}

fn wear(play: Res<crate::Play>, pieces: Query<(&Piece, &Takes, &MeshMaterial3d<Coated>)>, mut coats: ResMut<Assets<Coated>>) {
    let game = &play.game;
    for (piece, takes, handle) in &pieces {
        let Some(body) = (if takes.0 == 0 { Some(&game.rover) } else { game.trailer.as_ref().map(|t| &t.body) }) else { continue };
        let mut on = Splashed::default();
        match *piece {
            Piece::Body => {
                let blots = &game.paint.blots[takes.0];
                for (k, b) in blots.iter().take(BLOTS).enumerate() {
                    on.at[k] = b.at.extend(b.r);
                    on.colour[k] = linear(b.hue);
                }
                on.many.x = blots.len().min(BLOTS) as f32;
            }
            Piece::Wheel(i) | Piece::Twin(i) => {
                let Daub { hue, much } = game.paint.on_wheel(takes.0, i);
                if much > 0.0 {
                    // Steps nobody can see, so as not to send it again every frame.
                    on.tread = linear(hue).truncate().extend((much * 24.0).ceil() / 24.0);
                }
                let spec = play.workshop.as_ref().filter(|_| takes.0 == 0).map_or(&body.spec, |b| &b.view(game).spec);
                let Some(wheel) = spec.wheels.get(i) else { continue };
                on.many.y = wheel.radius() * 0.86;
            }
            Piece::Link(_) | Piece::Coil(_) | Piece::Key => continue,
        }
        if coats.get(&handle.0).is_some_and(|c| c.extension.on != on)
            && let Some(coat) = coats.get_mut(&handle.0)
        {
            coat.extension.on = on;
        }
    }
}
