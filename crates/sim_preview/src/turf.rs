//! The ground's close-up surface. `terrain.rs` decides what covers the land
//! and paints it per vertex; `turf.wgsl` draws the tundra itself on top of
//! that colour: drifts of straw and moss, tussocks, wind-combed blades,
//! summer flowers, and veined, lichened rock where nothing grows.
use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Turf {
    /// x: bloom, 0 (no flowers) to 1 (midsummer).
    #[uniform(100)]
    pub v: Vec4,
}
impl MaterialExtension for Turf {
    fn fragment_shader() -> ShaderRef {
        "embedded://sim_preview/turf.wgsl".into()
    }
}
pub type TurfMaterial = ExtendedMaterial<StandardMaterial, Turf>;

/// The one ground material, kept so the season can reach it.
#[derive(Resource)]
pub struct TurfHandle(pub Handle<TurfMaterial>);

/// How much of the flower cover is out on a day of the year: nothing before
/// May or after September, everything around the second week of July.
pub fn bloom(day_of_year: u32) -> f32 {
    let from_peak = (day_of_year as f32 - 192.).abs();
    (1.25 - from_peak / 56.).clamp(0., 1.)
}

fn flower(
    feed: Res<crate::Feed>,
    handle: Option<Res<TurfHandle>>,
    mut materials: ResMut<Assets<TurfMaterial>>,
    mut seen: Local<Option<u64>>,
) {
    let day = feed.view.minute / 1440;
    let Some(handle) = handle else { return };
    if *seen == Some(day) {
        return;
    }
    *seen = Some(day);
    if let Some(material) = materials.get_mut(&handle.0) {
        material.extension.v.x = bloom((day % 365) as u32);
    }
}

pub struct TurfPlugin;
impl Plugin for TurfPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "turf.wgsl");
        app.add_plugins(MaterialPlugin::<TurfMaterial>::default())
            .add_systems(Update, flower);
    }
}

#[cfg(test)]
mod tests {
    use super::bloom;

    #[test]
    fn flowers_belong_to_summer() {
        assert_eq!(bloom(0), 0.);
        assert_eq!(bloom(110), 0.);
        assert_eq!(bloom(192), 1.);
        assert!(bloom(150) > 0.4 && bloom(150) < 1.);
        assert_eq!(bloom(290), 0.);
    }
}
