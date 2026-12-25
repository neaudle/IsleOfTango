//! What the island's buildings are made of, as seen from outside: lapped
//! boards on houses, board and batten on sheds, corrugated sheet on roofs and
//! on the wartime huts. `cladding.wgsl` draws the courses, ribs, salt fade,
//! peeling paint and rust from world position, so the scene keeps building
//! with plain boxes and only says which finish a box wears.
use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Finish {
    Plain = 0,
    /// Horizontal lapped boards, painted.
    Lapped = 1,
    /// Corrugated metal sheet, ribs running down the fall of the face.
    Sheet = 2,
    /// Upright boards with battens over the gaps.
    Batten = 3,
    /// Tarred roofing felt in lapped strips.
    Felt = 4,
}

impl Finish {
    /// Vertex colour alpha that tags a face of a mixed mesh with this finish.
    pub fn tag(self) -> f32 {
        1. - self as u8 as f32 / 8.
    }
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Clad {
    /// x: finish, y: wear 0..1.
    #[uniform(100)]
    pub v: Vec4,
}
impl MaterialExtension for Clad {
    fn fragment_shader() -> ShaderRef {
        "embedded://sim_preview/cladding.wgsl".into()
    }
}
pub type CladMaterial = ExtendedMaterial<StandardMaterial, Clad>;

pub fn material(base_color: Color, finish: Finish, wear: f32) -> CladMaterial {
    ExtendedMaterial {
        base: StandardMaterial {
            base_color,
            perceptual_roughness: 0.87,
            ..default()
        },
        extension: Clad {
            v: Vec4::new(finish as u8 as f32, wear.clamp(0., 1.), 0., 0.),
        },
    }
}

pub struct CladdingPlugin;
impl Plugin for CladdingPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "cladding.wgsl");
        app.add_plugins(MaterialPlugin::<CladMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_survive_the_round_trip_the_shader_makes() {
        for finish in [
            Finish::Plain,
            Finish::Lapped,
            Finish::Sheet,
            Finish::Batten,
            Finish::Felt,
        ] {
            let kind = ((1. - finish.tag()) * 8.).round();
            assert_eq!(kind, finish as u8 as f32);
        }
    }
}
