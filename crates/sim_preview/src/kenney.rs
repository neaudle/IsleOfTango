//! CC0 models from Kenney's Nature Kit and Pirate Kit (see
//! `assets/LICENSES.md`), under `assets/models/kenney/`, plus the project's own
//! rowing skiff from `assets/models/tango/`. A model stands in for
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

/// Days of the year (0-based) on which the kit flowers show: roughly the
/// short tundra summer, day 150 up to but not including day 240.
pub(crate) const FLOWER_DAYS: std::ops::Range<u64> = 150..240;

/// Marks a flower model, shown only while `FLOWER_DAYS` holds.
#[derive(Component)]
struct Flower;

/// True when the flowers are out on the given simulation minute.
pub(crate) fn flowers_out(minute: u64) -> bool {
    FLOWER_DAYS.contains(&(minute / 1440 % 365))
}

/// Shows or hides the flowers by the preview's current minute.
fn seasonal_flowers(feed: Res<Feed>, mut flowers: Query<&mut Visibility, With<Flower>>) {
    let want = if flowers_out(feed.view.minute) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut flowers {
        if *v != want {
            *v = want;
        }
    }
}

/// Bushes and rocks on the crowberry heath, stumps, logs and (in summer only)
/// flowers among the flowering tufts. The island has no trees. `--no-models`
/// skips it.
fn flora(mut commands: Commands, server: Res<AssetServer>, scatter: Option<Res<Scatter>>) {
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
            // Kit units to metres: about a metre each. Form 0 was trees: none.
            let (set, scale): (&[&str], f32) = match form {
                0 => continue,
                1 => (&HEATH, 5.0),
                _ => (&BLOOM, 3.5),
            };
            let name = pick(set, n, form);
            let mut e = commands.spawn((
                SceneRoot(scene(&server, &format!("nature/{name}"))),
                Transform::from_translation(p)
                    .with_rotation(Quat::from_rotation_y(n as f32 * 0.37))
                    .with_scale(Vec3::splat(scale * size)),
            ));
            if name.starts_with("flower_") {
                e.insert((Flower, Visibility::Hidden));
            }
        }
    }
    commands.remove_resource::<Scatter>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flowers_show_only_in_summer() {
        assert!(!flowers_out(149 * 1440 + 1439));
        assert!(flowers_out(150 * 1440));
        assert!(flowers_out(239 * 1440 + 1439));
        assert!(!flowers_out(240 * 1440));
        assert!(flowers_out((365 + 200) * 1440));
        assert!(!flowers_out(10 * 1440));
    }
}

pub struct KenneyPlugin;

impl Plugin for KenneyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, harbour).add_systems(
            Update,
            (
                swap,
                flora,
                seasonal_flowers,
                rack_stock,
                float_harbour_props,
            ),
        );
    }
}

fn swap(mut commands: Commands, server: Res<AssetServer>, stands: Query<(Entity, &Stand)>) {
    for (e, stand) in &stands {
        if server.is_loaded_with_dependencies(&stand.0) {
            commands.entity(e).despawn();
        }
    }
}

/// Where the rowing skiffs lie along one pier, in ones and twos with gaps
/// (docs/visual/style/harbour.md): distance from the first berth and the side
/// of the pier, three or four boats in all. Bows point along the pier, so a
/// pair lies end to end with a short gap between the 5.2 m hulls.
fn skiff_berths(t: usize) -> Vec<(f32, f32)> {
    const PAIR: f32 = 6.4;
    let side = if t % 2 == 0 { 1. } else { -1. };
    if t % 2 == 0 {
        vec![(6., side), (6. + PAIR, side), (44., -side), (80., side)]
    } else {
        // The second pier gets the pair further out and one fewer boat.
        vec![(10., side), (52., -side), (52. + PAIR, -side)]
    }
}

#[derive(Component)]
struct HarbourProp {
    slot: Vec3,
    phase: u32,
    heading: f32,
}

fn float_harbour_props(
    feed: Res<Feed>,
    time: Res<Time>,
    mut props: Query<(&HarbourProp, &mut Transform)>,
) {
    for (prop, mut transform) in &mut props {
        *transform = crate::boat::moored_pose(
            &feed,
            prop.slot,
            prop.phase,
            time.elapsed_secs(),
            prop.heading,
        );
    }
}

/// Moored skiffs and deck cargo along the two harbour piers (the pier line
/// used by `props.rs`). Additive decor: if a file fails to load nothing is
/// drawn and the procedural clutter stands alone.
fn harbour(mut commands: Commands, server: Res<AssetServer>, feed: Res<Feed>) {
    const CARGO: [&str; 2] = ["pirate/barrel", "pirate/crate"];
    let skiff: Handle<Scene> = server.load("models/tango/skiff.glb#Scene0");

    for (t, town) in feed
        .data
        .settlements
        .iter()
        .filter(|t| matches!(t.key.as_str(), "reach" | "bay"))
        .enumerate()
    {
        let ox = town.origin_x as f32;
        let Some(port) = feed.fleet.piers.origin(ox) else {
            continue;
        };
        let reach = town.key == "reach";
        let deck = crate::props::prop_height(reach);
        let first = ox - if reach { 82. } else { 98. };
        if reach && let Some(room) = feed.data.rooms.iter().position(|r| r.key == "reach-harbor") {
            loading_rack(
                &mut commands,
                &server,
                room,
                crate::props::rack_base(ox),
                port,
            );
        }
        // The project's skiff, the same boat a resident takes to sea in
        // `boat.rs`. It is authored in metres with the bow on +Z, so it needs
        // no scale.
        for (k, (along, side)) in skiff_berths(t).into_iter().enumerate() {
            let slot = port.at(Vec3::new(first + along, 0., 370. + side * 8.6));
            let heading = std::f32::consts::FRAC_PI_2 + 1.5 + k as f32 * 0.05;
            let phase = (t * 10 + k) as u32;
            commands.spawn((
                SceneRoot(skiff.clone()),
                crate::boat::moored_pose(&feed, slot, phase, 0., heading),
                HarbourProp {
                    slot,
                    phase,
                    heading,
                },
            ));
        }
        for k in 0..10 {
            let x = first + k as f32 * 12.;
            let n = k + t * 31;
            // A couple of cargo pieces on the deck, clear of the centre line.
            for j in 0..2 {
                // The rack and its provisions replace the loose box at this berth.
                if reach && k == 5 && j == 1 {
                    continue;
                }
                let m = n * 2 + j;
                commands.spawn((
                    SceneRoot(scene(&server, pick(&CARGO, m, 2))),
                    Transform::from_translation(port.at(Vec3::new(
                        x + 3.5 + j as f32 * 1.3,
                        deck,
                        370. + if m % 2 == 0 { 1.9 } else { -1.9 },
                    )))
                    .with_rotation(port.rotation() * Quat::from_rotation_y(m as f32 * 0.9))
                    .with_scale(Vec3::splat(0.75)),
                ));
            }
        }
    }
}

// Six paddle slots for Reach's work skiffs. The shovel and provisions stay
// ashore. Empty slots show boats away or in use, not missing inventory.
#[derive(Component)]
struct Paddle {
    room: usize,
    slot: usize,
}

fn loading_rack(
    commands: &mut Commands,
    server: &AssetServer,
    room: usize,
    base: Vec3,
    port: crate::ports::Pier,
) {
    for slot in 0..7 {
        let shovel = slot == 6;
        let model = if shovel {
            "pirate/tool-shovel"
        } else {
            "pirate/tool-paddle"
        };
        let mut tool = commands.spawn((
            SceneRoot(scene(server, model)),
            Transform::from_translation(port.at(base + Vec3::X * (slot as f32 - 3.) * 0.8))
                .with_scale(Vec3::splat(if shovel { 0.8 } else { 1. })),
        ));
        if !shovel {
            tool.insert((Paddle { room, slot }, Visibility::Hidden));
        }
    }
    commands.spawn((
        SceneRoot(scene(server, "pirate/crate-bottles")),
        Transform::from_translation(base + Vec3::new(4., 0., 0.1)).with_scale(Vec3::splat(0.85)),
    ));
}

fn moored_skiffs(
    data: &sim_core::Content,
    vessels: &[sim_core::ThingRecord],
    room: usize,
) -> usize {
    vessels
        .iter()
        .filter(|boat| {
            boat.place == sim_core::Place::Room(room)
                && boat.user.is_none()
                && data.thing_kinds[boat.kind].key == "work-skiff"
        })
        .count()
}

fn rack_stock(feed: Res<Feed>, mut paddles: Query<(&Paddle, &mut Visibility)>) {
    for (paddle, mut vis) in &mut paddles {
        let count = moored_skiffs(&feed.data, &feed.view.vessels, paddle.room);
        vis.set_if_neq(if paddle.slot < count {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[test]
fn skiffs_moor_in_ones_and_twos() {
    for t in 0..2 {
        let berths = skiff_berths(t);
        assert!((3..=4).contains(&berths.len()));
        // Group boats that lie end to end on the same side.
        let mut group = 1;
        for w in berths.windows(2) {
            let ((a, sa), (b, sb)) = (w[0], w[1]);
            assert!(b > a, "berths run outward along the pier");
            if sa == sb && b - a < 8. {
                assert!(b - a > 5.2, "skiffs in a pair must not overlap");
                group += 1;
                assert!(group <= 2, "no more than two skiffs together");
            } else {
                group = 1;
            }
        }
    }
}

#[test]
fn reach_rack_tracks_only_idle_local_skiffs() {
    let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
    let data = &sim.state().data;
    let room = data
        .rooms
        .iter()
        .position(|r| r.key == "reach-harbor")
        .unwrap();
    let mut boats = crate::bridge::Frame::read(&sim, 0).vessels;
    assert_eq!(moored_skiffs(data, &boats, room), 6);
    let i = boats
        .iter()
        .position(|b| {
            b.place == sim_core::Place::Room(room) && data.thing_kinds[b.kind].key == "work-skiff"
        })
        .unwrap();
    boats[i].user = Some(0);
    assert_eq!(moored_skiffs(data, &boats, room), 5);
    boats[i].user = None;
    boats[i].place = sim_core::Place::Room(room + 1);
    assert_eq!(moored_skiffs(data, &boats, room), 5);
    boats[i].place = sim_core::Place::Room(room);
    assert_eq!(moored_skiffs(data, &boats, room), 6);
}
