//! CC0 models from Kenney's Nature Kit and Pirate Kit (see
//! `assets/LICENSES.md`), under `assets/models/kenney/`. A model stands in for
//! a primitive only once its file has loaded: the primitive carries `Stand`
//! and is removed then, so a missing or unreadable file leaves it in place.
use crate::Feed;
use bevy::prelude::*;

/// A primitive stand-in, removed once the model it stands for has loaded.
#[derive(Component)]
pub(crate) struct Stand(pub Handle<Scene>);

pub(crate) fn scene(server: &AssetServer, path: &str) -> Handle<Scene> {
    server.load(format!("models/kenney/{path}.glb#Scene0"))
}

/// Deterministic pick per placement.
fn pick<'a>(set: &[&'a str], k: usize, salt: usize) -> &'a str {
    set[(k * 7919 + salt * 104729) % set.len()]
}

/// Placements handed over by `flora.rs`: position, heath form, a seeded
/// number for the variant, and the plant's size factor.
#[derive(Resource)]
pub(crate) struct Scatter(pub Vec<(Vec3, usize, usize, f32)>);

/// Trees and pines on the wet grass, bushes and rocks on the crowberry heath,
/// stumps, logs and flowers among the flowering tufts. `--no-models` skips it.
fn flora(mut commands: Commands, server: Res<AssetServer>, scatter: Option<Res<Scatter>>) {
    const TREES: [&str; 10] = [
        "tree_pineTallA",
        "tree_pineTallB",
        "tree_pineRoundA",
        "tree_pineRoundC",
        "tree_pineDefaultA",
        "tree_pineDefaultB",
        "tree_pineSmallA",
        "tree_oak",
        "tree_oak_dark",
        "tree_detailed",
    ];
    const HEATH: [&str; 9] = [
        "plant_bush",
        "plant_bushLarge",
        "plant_bushSmall",
        "plant_bushDetailed",
        "rock_largeA",
        "rock_largeB",
        "rock_smallA",
        "rock_smallB",
        "rock_tallA",
    ];
    const BLOOM: [&str; 7] = [
        "stump_old",
        "stump_round",
        "log",
        "log_large",
        "flower_purpleA",
        "flower_yellowA",
        "flower_redA",
    ];
    let Some(scatter) = scatter else { return };
    if !std::env::args().any(|a| a == "--no-models") {
        for &(p, form, n, size) in &scatter.0 {
            // Kit units to metres: trees stand 5-10 m, the rest about a metre.
            let (set, scale): (&[&str], f32) = match form {
                0 => (&TREES, 4.8),
                1 => (&HEATH, 5.0),
                _ => (&BLOOM, 3.5),
            };
            commands.spawn((
                SceneRoot(scene(&server, &format!("nature/{}", pick(set, n, form)))),
                Transform::from_translation(p)
                    .with_rotation(Quat::from_rotation_y(n as f32 * 0.37))
                    .with_scale(Vec3::splat(scale * size)),
            ));
        }
    }
    commands.remove_resource::<Scatter>();
}

pub struct KenneyPlugin;

impl Plugin for KenneyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, harbour)
            .add_systems(Update, (swap, flora));
    }
}

fn swap(mut commands: Commands, server: Res<AssetServer>, stands: Query<(Entity, &Stand)>) {
    for (e, stand) in &stands {
        if server.is_loaded_with_dependencies(&stand.0) {
            commands.entity(e).despawn();
        }
    }
}

/// Moored boats and deck cargo along the two harbour piers (the pier line
/// used by `props.rs`). Additive decor: if a file fails to load nothing is
/// drawn and the procedural clutter stands alone.
fn harbour(mut commands: Commands, server: Res<AssetServer>, feed: Res<Feed>) {
    const BOATS: [&str; 3] = [
        "pirate/boat-row-large",
        "pirate/boat-row-small",
        "nature/canoe",
    ];
    const CARGO: [&str; 4] = [
        "pirate/barrel",
        "pirate/crate",
        "pirate/crate-bottles",
        "pirate/chest",
    ];
    let sea = crate::water::LEVEL;
    let deck = 0.55;
    for (t, town) in feed
        .data
        .settlements
        .iter()
        .filter(|t| matches!(t.key.as_str(), "reach" | "bay"))
        .enumerate()
    {
        let ox = town.origin_x as f32;
        for k in 0..10 {
            let x = ox - 98. + k as f32 * 14.;
            let n = k + t * 31;
            // A row boat tied up on alternating sides of the pier.
            if n % 3 != 2 {
                let side = if n % 2 == 0 { 1. } else { -1. };
                commands.spawn((
                    SceneRoot(scene(&server, pick(&BOATS, n, 1))),
                    Transform::from_xyz(x, sea - 0.12, 370. + side * 8.6)
                        .with_rotation(Quat::from_rotation_y(1.45 + (n % 5) as f32 * 0.07))
                        .with_scale(Vec3::splat(1.7)),
                ));
            }
            // A couple of cargo pieces on the deck, clear of the centre line.
            for j in 0..2 {
                let m = n * 2 + j;
                commands.spawn((
                    SceneRoot(scene(&server, pick(&CARGO, m, 2))),
                    Transform::from_xyz(
                        x + 3.5 + j as f32 * 1.3,
                        deck,
                        370. + if m % 2 == 0 { 4.6 } else { -4.6 },
                    )
                    .with_rotation(Quat::from_rotation_y(m as f32 * 0.9))
                    .with_scale(Vec3::splat(0.75)),
                ));
            }
        }
    }
}
