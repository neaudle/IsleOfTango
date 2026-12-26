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
    /// y: chart, 0 (the ground itself) to 1 (the island map's drawn sheet).
    /// z: the height of the sea's datum.
    /// w: the tide, metres above it.
    #[uniform(100)]
    pub v: Vec4,
    /// Centimetres of lying snow at every 100 m of height (`snow.rs`).
    #[uniform(101)]
    pub snow: [Vec4; 4],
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

/// How far the land and sea are drawn as the island map's sheet instead of
/// as themselves: 1 over the whole island, 0 once the map is zoomed down to a
/// town, where the real ground is the better map.
#[derive(Resource, Default)]
pub struct Sheet(pub f32);

/// The sheet for a view: only the map has one, and it gives way to the ground
/// between a district's width and a town's.
pub fn sheet(atlas: bool, span: f32) -> f32 {
    if !atlas {
        return 0.;
    }
    let t = ((span - 1200.) / (4200. - 1200.)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn draw_sheet(
    view: Res<crate::View>,
    handle: Option<Res<TurfHandle>>,
    mut sheet_now: ResMut<Sheet>,
    mut materials: ResMut<Assets<TurfMaterial>>,
) {
    // Opening the map is a cut, so the sheet is too; zooming blends it.
    let want = sheet(view.atlas, view.span);
    if let Some(handle) = handle
        && let Some(material) = materials.get_mut(&handle.0)
        && material.extension.v.y != want
    {
        material.extension.v.y = want;
    }
    if sheet_now.0 != want {
        sheet_now.0 = want;
    }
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
        material.extension.v.x = bloom(crate::style::year_day(feed.view.minute));
    }
}

/// The tide wets the foreshore as far as the water has come.
fn tide(
    feed: Res<crate::Feed>,
    handle: Option<Res<TurfHandle>>,
    mut materials: ResMut<Assets<TurfMaterial>>,
    mut seen: Local<Option<i32>>,
) {
    let cm = (sim_core::tide_height(feed.view.minute) * 50.).round() as i32;
    let Some(handle) = handle else { return };
    if *seen == Some(cm) {
        return;
    }
    if let Some(material) = materials.get_mut(&handle.0) {
        *seen = Some(cm);
        material.extension.v.w = cm as f32 / 50.;
    }
}

pub struct TurfPlugin;
impl Plugin for TurfPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "turf.wgsl");
        app.add_plugins(MaterialPlugin::<TurfMaterial>::default())
            .init_resource::<Sheet>()
            .add_systems(Update, (flower, draw_sheet, tide));
    }
}

#[cfg(test)]
mod tests {
    use super::bloom;

    #[test]
    fn only_the_wide_map_is_a_drawn_sheet() {
        use super::sheet;
        assert_eq!(sheet(false, 40_000.), 0.);
        assert_eq!(sheet(true, 40_000.), 1.);
        assert_eq!(sheet(true, 600.), 0.);
        assert!(sheet(true, 2500.) > 0. && sheet(true, 2500.) < 1.);
    }

    #[test]
    fn flowers_belong_to_summer() {
        assert_eq!(bloom(0), 0.);
        assert_eq!(bloom(110), 0.);
        assert_eq!(bloom(192), 1.);
        assert!(bloom(150) > 0.4 && bloom(150) < 1.);
        assert_eq!(bloom(290), 0.);
    }
}
