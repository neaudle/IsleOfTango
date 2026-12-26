//! Snow that lies. How deep is the kernel's (`sim_core::conditions`); who dug
//! which door and who built which figure is `sim_core::snow`. This draws it:
//!
//! - the ground and the roads take the depth as a uniform and lay the snow
//!   per pixel (`turf.wgsl`, `road.wgsl`), so it comes and goes in patches;
//! - every piece of roofing carries a slab as thick as the fall, less on a
//!   steep pitch, none on a wall;
//! - low plants go under: their batches sink by the depth of the snow;
//! - a buried door has a drift against it, a dug one a trench with the
//!   spoil banked either side;
//! - whoever is digging has a shovel, and a figure somebody built stands by
//!   their door wearing its builder's ears until the thaw takes it.
//!
//! Nothing here is state. Every frame it is read off the feed.

use crate::scene::{center, color, facing};
use crate::Feed;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use sim_core::snow::{DIG_FROM_CM, SnowFigure};
use std::collections::HashMap;

/// Roofing that snow lies on.
#[derive(Component)]
pub struct Holds;
/// Low plants that lying snow buries.
#[derive(Component)]
pub struct Sinks;

/// The slab on one piece of roofing: the roofing's own thickness and how
/// much of a fall its pitch keeps.
#[derive(Component)]
struct Cap {
    under: f32,
    keeps: f32,
}

#[derive(Component)]
struct Drift;
#[derive(Component)]
struct Trench;
#[derive(Component)]
struct FigureBody(usize);
#[derive(Component)]
struct Shovel;
#[derive(Component)]
struct Clod;

#[derive(Resource)]
struct Kit {
    cube: Handle<Mesh>,
    ball: Handle<Mesh>,
    cone: Handle<Mesh>,
    snow: Handle<StandardMaterial>,
    earth: Handle<StandardMaterial>,
    coal: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    steel: Handle<StandardMaterial>,
    wool: [Handle<StandardMaterial>; 4],
}

/// What is standing in the snow now, by home.
#[derive(Resource, Default)]
struct Drawn {
    doors: HashMap<usize, Entity>,
    figures: HashMap<usize, Entity>,
    /// What the doors were last drawn for.
    seen: Option<(i32, Vec<(usize, bool)>)>,
    shovels: Vec<Entity>,
}

pub struct SnowPlugin;
impl Plugin for SnowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drawn>()
            .add_systems(Startup, kit)
            .add_systems(Update, (lie.after(crate::ambient::tint), caps, doors, figures, shovels));
    }
}

fn kit(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |c: u32, rough: f32| {
        materials.add(StandardMaterial {
            base_color: color(c),
            perceptual_roughness: rough,
            reflectance: 0.3,
            ..default()
        })
    };
    commands.insert_resource(Kit {
        cube: meshes.add(Cuboid::default()),
        ball: meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap()),
        cone: meshes.add(Cone::new(0.5, 1.)),
        snow: paint(0xe6eef4, 0.85),
        earth: paint(0x56544d, 0.95),
        coal: paint(0x1c1d20, 0.8),
        wood: paint(0x8a6a44, 0.9),
        steel: paint(0x8d979c, 0.5),
        wool: [0xb5402f, 0x2f6f8a, 0xd0a23a, 0x4b7d4e].map(|c| paint(c, 0.95)),
    });
}

/// Centimetres lying in the towns.
pub fn town_cm(feed: &Feed) -> f32 {
    feed.view.snow_scene.cm
}

/// What lying snow leaves of a bot's speed off the dug roads: nothing lost
/// under a hand's depth, half gone at a foot, a crawl in the deepest.
pub fn wheel_drag(cm: f32, dug_road: bool) -> f32 {
    if dug_road {
        return 1.;
    }
    1. - 0.72 * ((cm - 4.) / 36.).clamp(0., 1.)
}

/// What is left of a bot's speed where it stands (`rover.rs`).
pub fn rover_drag(feed: &Feed, at: Vec3) -> f32 {
    let cm = town_cm(feed);
    if cm <= 4. {
        return 1.;
    }
    let d = &feed.data;
    let on_road = !crate::roadbed::soft(feed, at);
    let dug = on_road && nearest_town(d, at).is_some_and(|t| feed.view.snow_scene.roads_dug(d, t) > 0.5);
    wheel_drag(cm, dug)
}

/// The settlement whose centre is nearest a point, as a district.
pub(crate) fn nearest_town(d: &sim_core::Content, at: Vec3) -> Option<usize> {
    (0..d.settlements.len())
        .map(|t| (t, center(&d.rooms[d.center(t)]).distance_squared(at)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(t, _)| d.district(d.center(t)))
}

/// Hands the depth to the ground and the roads, and sinks the low plants.
fn lie(
    feed: Res<Feed>,
    view: Res<crate::View>,
    turf: Option<Res<crate::turf::TurfHandle>>,
    road: Option<Res<crate::roadbed::RoadHandle>>,
    mut turfs: ResMut<Assets<crate::turf::TurfMaterial>>,
    mut roads: ResMut<Assets<crate::roadbed::RoadMaterial>>,
    mut plants: Query<&mut Transform, With<Sinks>>,
    heath: Option<Res<crate::terrain::HeathMaterials>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
    mut seen: Local<Option<([f32; crate::bridge::SNOW_LEVELS], i32, u32)>>,
) {
    let levels = if view.atmosphere {
        feed.view.snow
    } else {
        [0.; crate::bridge::SNOW_LEVELS]
    };
    let d = &feed.data;
    let dug = nearest_town(d, view.focus).map_or(0., |t| feed.view.snow_scene.roads_dug(d, t));
    let day = if view.atmosphere {
        crate::style::year_day(feed.view.minute)
    } else {
        172
    };
    let key = (levels, (dug * 40.) as i32, day);
    if *seen == Some(key) {
        return;
    }
    *seen = Some(key);
    if let Some(m) = turf.and_then(|h| turfs.get_mut(&h.0)) {
        m.extension.snow = std::array::from_fn(|k| Vec4::from_slice(&levels[k * 4..k * 4 + 4]));
    }
    if let Some(m) = road.and_then(|h| roads.get_mut(&h.0)) {
        m.extension.v.x = levels[0];
        // Roads keep to the low ground, so the first hundred metres' slope
        // is the one that agrees with the turf beside them: a longer chord
        // leaves a white road across a hillside that has already thawed.
        m.extension.v.y = levels[1] - levels[0];
        m.extension.v.z = dug;
    }
    // The heath's mounds and fans stand higher than most falls: they wear
    // the snow instead, over the season's colour (`ambient::tint`).
    if let Some(heath) = heath {
        let white = LinearRgba::new(0.84, 0.9, 0.96, 1.);
        let cover = ((levels[0] - 2.) / 12.).clamp(0., 1.);
        let shrub = crate::terrain::shrub(day) * 1.05;
        let grass = crate::terrain::grass(day) * 1.2;
        if let Some(m) = plain.get_mut(&heath.shrub) {
            m.base_color = shrub.mix(&white, cover).with_alpha(1.).into();
        }
        if let Some(m) = plain.get_mut(&heath.blade) {
            m.base_color = grass.mix(&white, cover * 0.7).with_alpha(1.).into();
        }
    }
    let down = -(levels[0] / 100. * 0.9).min(0.75);
    for mut tr in &mut plants {
        tr.translation.y = down;
    }
}

/// How thick the slab on a roof is for a fall, in metres: roofs shed and
/// the wind takes some, and nothing much stays past a foot.
fn roof_m(cm: f32) -> f32 {
    if cm < 1.5 {
        0.
    } else {
        0.03 + (cm * 0.7).min(34.) / 100.
    }
}

fn caps(
    mut commands: Commands,
    feed: Res<Feed>,
    view: Res<crate::View>,
    kit: Res<Kit>,
    fresh: Query<(Entity, &Transform), Added<Holds>>,
    mut slabs: Query<(&Cap, &mut Transform), Without<Holds>>,
    mut seen: Local<Option<f32>>,
) {
    let mut added = false;
    for (roofing, tr) in &fresh {
        added = true;
        // A pitch steeper than about fifty degrees sheds what falls on it.
        let up = (tr.rotation * Vec3::Y).y;
        let keeps = ((up - 0.55) / 0.3).clamp(0., 1.);
        commands.spawn((
            ChildOf(roofing),
            Cap {
                under: tr.scale.y.max(0.01),
                keeps,
            },
            Mesh3d(kit.cube.clone()),
            MeshMaterial3d(kit.snow.clone()),
            Transform::from_scale(Vec3::ZERO),
        ));
    }
    let cm = if view.atmosphere { town_cm(&feed) } else { 0. };
    if !added && *seen == Some(cm) {
        return;
    }
    // Slabs spawned this frame are not in the query until the next.
    *seen = if added { None } else { Some(cm) };
    let thick = roof_m(cm);
    for (cap, mut tr) in &mut slabs {
        let t = thick * cap.keeps / cap.under;
        if t < 0.02 {
            tr.scale = Vec3::ZERO;
            continue;
        }
        tr.scale = Vec3::new(1.006, t, 1.006);
        tr.translation = Vec3::Y * (0.5 + t / 2.);
    }
}

/// Where a home's door meets the ground outside, and the way out from it.
pub fn doorstep(feed: &Feed, home: usize) -> (Vec3, Vec3) {
    let d = &feed.data;
    let r = &d.rooms[home];
    let q = facing(d, home);
    let out = q * Vec3::Z;
    // Past the porch and its steps, where the path meets the ground.
    let porch = crate::exterior::door_canopy(d, home).map_or(1.9, |(_, out)| out);
    let mut at = center(r) + q * Vec3::new(r.door_x as f32, 0., r.depth as f32 / 2. + porch + 1.5);
    at.y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.z));
    (at, out)
}

/// Where someone with a shovel, or rolling a figure, stands outside a home:
/// the place, the heading (kernel convention) and whether they are moving.
pub fn stand(feed: &Feed, i: usize) -> Option<(Vec3, f64, bool)> {
    let a = &feed.view.poses[i];
    let kind = feed.data.chores[a.chore?].kind.as_str();
    let (step, out) = doorstep(feed, a.room);
    let side = Vec3::new(out.z, 0., -out.x);
    let (mut at, toward) = match kind {
        // Working down the trench from the door, a pace or two at a time.
        sim_core::snow::DIG_KIND => {
            let along = (feed.view.visual_time() as f32 * 0.02 + i as f32 * 0.37).fract();
            (step + out * (-0.9 + 2.4 * along) + side * 0.25, out)
        }
        sim_core::snow::FIGURE_KIND => {
            let (figure, _) = figure_at(feed, a.room);
            (figure - side * 0.75 + out * 0.1, side)
        }
        _ => return None,
    };
    at.y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.z));
    let heading = f64::from(std::f32::consts::FRAC_PI_2 - toward.x.atan2(toward.z));
    Some((at, heading, false))
}

/// Both arms of someone at snow work: down to the shovel and up with the
/// load, or flat on a ball being patted round.
pub fn arm(feed: &Feed, i: usize, side: f32, now: f32) -> Option<f32> {
    let a = &feed.view.poses[i];
    match feed.data.chores[a.chore?].kind.as_str() {
        sim_core::snow::DIG_KIND => {
            let swing = dig(now, i);
            Some(-0.55 - 0.75 * swing + side * 0.08)
        }
        sim_core::snow::FIGURE_KIND => Some(-0.95 + 0.2 * (now * 3.1 + side * 1.6 + i as f32).sin()),
        _ => None,
    }
}

/// Where a digger is in the stroke: 0 with the blade in the snow, 1 at the
/// top of the throw.
fn dig(now: f32, i: usize) -> f32 {
    let t = (now * 0.42 + i as f32 * 0.31).fract();
    // Push in, lever, lift, throw, come back.
    if t < 0.35 {
        0.
    } else if t < 0.6 {
        (t - 0.35) / 0.25
    } else if t < 0.72 {
        1.
    } else {
        1. - (t - 0.72) / 0.28
    }
}

/// Where a home's snow figure stands, and which way it looks.
fn figure_at(feed: &Feed, home: usize) -> (Vec3, Vec3) {
    let (step, out) = doorstep(feed, home);
    let side = Vec3::new(out.z, 0., -out.x);
    // Left or right of the door, by the house.
    let hand = if home % 2 == 0 { 1. } else { -1. };
    let mut at = step + side * (2.6 * hand) + out * 0.4;
    at.y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.z));
    (at, out)
}

fn doors(
    mut commands: Commands,
    feed: Res<Feed>,
    view: Res<crate::View>,
    kit: Res<Kit>,
    mut drawn: ResMut<Drawn>,
) {
    let scene = &feed.view.snow_scene;
    let cm = if view.atmosphere { scene.cm } else { 0. };
    let key = (
        cm.round() as i32,
        scene.doors.iter().map(|d| (d.home, d.dug.is_some())).collect::<Vec<_>>(),
    );
    if drawn.seen.as_ref() == Some(&key) {
        return;
    }
    drawn.seen = Some(key);
    for (_, e) in drawn.doors.drain() {
        commands.entity(e).despawn();
    }
    if cm < 5. {
        return;
    }
    let deep = cm / 100.;
    for door in &scene.doors {
        if !crate::interior::home_door(&feed.data, door.home) {
            continue;
        }
        let (step, out) = doorstep(&feed, door.home);
        let turn = Quat::from_rotation_y(out.x.atan2(out.z));
        let root = commands
            .spawn((Transform::from_translation(step).with_rotation(turn), Visibility::Inherited))
            .id();
        drawn.doors.insert(door.home, root);
        if door.dug.is_none() {
            if cm < DIG_FROM_CM as f32 {
                continue;
            }
            // A drift banked up the door, highest against the wall.
            for (x, z, w, h, l) in [
                (0., -1.0, 3.0, 0.7 + deep * 1.6, 1.8),
                (0.5, 0.2, 2.2, 0.35 + deep * 1.2, 2.0),
                (-0.7, 0.6, 1.7, 0.25 + deep * 0.9, 1.5),
            ] {
                commands.spawn((
                    ChildOf(root),
                    Drift,
                    Mesh3d(kit.ball.clone()),
                    MeshMaterial3d(kit.snow.clone()),
                    Transform::from_translation(Vec3::new(x, 0.02, z)).with_scale(Vec3::new(w, h, l)),
                ));
            }
            continue;
        }
        // Dug: a trench down to the ground and the spoil banked either side.
        let length = 3.4;
        commands.spawn((
            ChildOf(root),
            Trench,
            Mesh3d(kit.cube.clone()),
            MeshMaterial3d(kit.earth.clone()),
            Transform::from_translation(Vec3::new(0., 0.03, length / 2. - 1.4))
                .with_scale(Vec3::new(1.05, 0.05, length)),
            bevy::light::NotShadowCaster,
        ));
        for hand in [-1., 1.] {
            for k in 0..3 {
                let z = -0.4 + k as f32 * 1.15 + hand * 0.2;
                let bulk = 0.8 + 0.25 * ((door.home * 7 + k) % 3) as f32;
                commands.spawn((
                    ChildOf(root),
                    Trench,
                    Mesh3d(kit.ball.clone()),
                    MeshMaterial3d(kit.snow.clone()),
                    Transform::from_translation(Vec3::new(hand * 1.05, 0.02, z)).with_scale(
                        Vec3::new(1.2 * bulk, (0.3 + deep * 1.5) * bulk, 1.7),
                    ),
                ));
            }
        }
    }
}

/// What a figure's maker gave it for ears.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ears {
    Pointed,
    Tufted,
    Round,
    Horns,
    None,
}

fn ears_of(body: &str) -> Ears {
    match body {
        b if b.contains("wolf") || b.contains("fox") => Ears::Pointed,
        b if b.contains("lynx") => Ears::Tufted,
        b if b.contains("otter") || b.contains("seal") => Ears::Round,
        b if b.contains("dragon") => Ears::Horns,
        _ => Ears::None,
    }
}

/// A figure is its maker's own shape: three balls, their ears, a tail if
/// they have one, coal for eyes.
fn build_figure(commands: &mut Commands, kit: &Kit, root: Entity, f: &SnowFigure, ears: Ears, grown: bool) {
    let s = if grown { 1.5 } else { 1.2 };
    let mut put = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, at: Vec3, size: Vec3, rot: Quat| {
        commands.spawn((
            ChildOf(root),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(at * s).with_scale(size * s).with_rotation(rot),
        ));
    };
    let id = Quat::IDENTITY;
    put(&kit.ball, &kit.snow, Vec3::new(0., 0.3, 0.), Vec3::new(0.78, 0.66, 0.78), id);
    put(&kit.ball, &kit.snow, Vec3::new(0., 0.74, 0.), Vec3::splat(0.54), id);
    put(&kit.ball, &kit.snow, Vec3::new(0., 1.08, 0.02), Vec3::splat(0.4), id);
    // A muzzle, because everybody here has one.
    if ears != Ears::None {
        put(&kit.ball, &kit.snow, Vec3::new(0., 1.04, 0.2), Vec3::new(0.2, 0.17, 0.26), id);
    }
    put(&kit.ball, &kit.coal, Vec3::new(0., 1.06, 0.335), Vec3::splat(0.05), id);
    for hand in [-1., 1.] {
        put(&kit.ball, &kit.coal, Vec3::new(hand * 0.085, 1.15, 0.165), Vec3::splat(0.045), id);
        let lean = Quat::from_rotation_z(-hand * 0.22);
        match ears {
            Ears::Pointed => put(&kit.cone, &kit.snow, Vec3::new(hand * 0.12, 1.33, 0.), Vec3::new(0.13, 0.24, 0.09), lean),
            Ears::Tufted => {
                put(&kit.cone, &kit.snow, Vec3::new(hand * 0.12, 1.31, 0.), Vec3::new(0.12, 0.2, 0.09), lean);
                put(&kit.cube, &kit.coal, Vec3::new(hand * 0.15, 1.45, 0.), Vec3::new(0.015, 0.09, 0.015), lean);
            }
            Ears::Round => put(&kit.ball, &kit.snow, Vec3::new(hand * 0.16, 1.24, 0.), Vec3::new(0.1, 0.1, 0.06), id),
            Ears::Horns => put(
                &kit.cube,
                &kit.wood,
                Vec3::new(hand * 0.12, 1.36, -0.06),
                Vec3::new(0.025, 0.3, 0.025),
                Quat::from_rotation_z(-hand * 0.3) * Quat::from_rotation_x(-0.5),
            ),
            Ears::None => {}
        }
        // Driftwood arms.
        put(
            &kit.cube,
            &kit.wood,
            Vec3::new(hand * 0.42, 0.82, 0.),
            Vec3::new(0.5, 0.03, 0.03),
            Quat::from_rotation_z(hand * 0.45),
        );
    }
    if !matches!(ears, Ears::None | Ears::Round) {
        // A tail laid out behind, thick where it leaves the body.
        put(&kit.ball, &kit.snow, Vec3::new(0.12, 0.2, -0.5), Vec3::new(0.3, 0.3, 0.75), Quat::from_rotation_y(0.3));
    }
    for (k, _) in f.helpers.iter().enumerate().take(2) {
        let wool = &kit.wool[(f.home + k * 3) % kit.wool.len()];
        if k == 0 {
            // A scarf, with one end hanging.
            put(&kit.ball, wool, Vec3::new(0., 0.93, 0.01), Vec3::new(0.46, 0.09, 0.46), id);
            put(&kit.cube, wool, Vec3::new(0.14, 0.78, 0.22), Vec3::new(0.09, 0.3, 0.03), Quat::from_rotation_z(0.15));
        } else {
            // A knitted cap.
            put(&kit.ball, wool, Vec3::new(0., 1.24, 0.), Vec3::new(0.36, 0.2, 0.36), id);
        }
    }
}

fn figures(
    mut commands: Commands,
    feed: Res<Feed>,
    kit: Res<Kit>,
    mut drawn: ResMut<Drawn>,
    mut bodies: Query<(&FigureBody, &mut Transform)>,
    mut built: Local<HashMap<usize, usize>>,
) {
    let scene = &feed.view.snow_scene;
    let d = &feed.data;
    let gone: Vec<usize> = drawn
        .figures
        .keys()
        .copied()
        .filter(|home| {
            !scene
                .figures
                .iter()
                .any(|f| f.home == *home && built.get(home) == Some(&f.helpers.len()))
        })
        .collect();
    for home in gone {
        if let Some(e) = drawn.figures.remove(&home) {
            commands.entity(e).despawn();
        }
    }
    for f in &scene.figures {
        if drawn.figures.contains_key(&f.home) {
            continue;
        }
        let (at, out) = figure_at(&feed, f.home);
        let root = commands
            .spawn((
                FigureBody(f.home),
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(out.x.atan2(out.z))),
                Visibility::Inherited,
            ))
            .id();
        let maker = &d.people[f.by];
        build_figure(&mut commands, &kit, root, f, ears_of(&d.bodies[maker.body].key), !d.is_child(f.by));
        drawn.figures.insert(f.home, root);
        built.insert(f.home, f.helpers.len());
    }
    // With the snow gone from round it a figure slumps where it stands.
    for (body, mut tr) in &mut bodies {
        let Some(f) = scene.figures.iter().find(|f| f.home == body.0) else { continue };
        let since = feed.view.minute.saturating_sub(f.snow_until) as f32 / 1440.;
        let slump = since.clamp(0., 1.);
        tr.scale = Vec3::new(1. + 0.25 * slump, 1. - 0.6 * slump, 1. + 0.25 * slump);
    }
}

/// A shovel in the hands of everyone digging, and the clod it throws.
fn shovels(
    mut commands: Commands,
    feed: Res<Feed>,
    time: Res<Time>,
    kit: Res<Kit>,
    mut drawn: ResMut<Drawn>,
    people: Query<(&crate::scene::Figure, &Transform), (Without<Shovel>, Without<Clod>)>,
    mut tools: Query<(&mut Transform, &mut Visibility, &Children), With<Shovel>>,
    mut clods: Query<&mut Transform, (With<Clod>, Without<Shovel>)>,
) {
    let d = &feed.data;
    let now = time.elapsed_secs();
    let mut at_work = vec![];
    if town_cm(&feed) >= 1. {
        for (crate::scene::Figure(i), tr) in &people {
            let Some(a) = feed.view.poses.get(*i) else { continue };
            if a.chore.is_some_and(|k| d.chores[k].kind == sim_core::snow::DIG_KIND)
                && a.act == sim_core::Act::Personal
            {
                at_work.push((*i, *tr));
            }
        }
    }
    while drawn.shovels.len() < at_work.len() {
        let root = commands.spawn((Shovel, Transform::default(), Visibility::Hidden)).id();
        commands.spawn((
            ChildOf(root),
            Mesh3d(kit.cube.clone()),
            MeshMaterial3d(kit.wood.clone()),
            Transform::from_translation(Vec3::Y * 0.6).with_scale(Vec3::new(0.035, 1.1, 0.035)),
        ));
        commands.spawn((
            ChildOf(root),
            Mesh3d(kit.cube.clone()),
            MeshMaterial3d(kit.steel.clone()),
            Transform::from_translation(Vec3::new(0., -0.05, 0.02)).with_scale(Vec3::new(0.26, 0.3, 0.03)),
        ));
        commands.spawn((
            ChildOf(root),
            Clod,
            Mesh3d(kit.ball.clone()),
            MeshMaterial3d(kit.snow.clone()),
            Transform::from_scale(Vec3::ZERO),
        ));
        drawn.shovels.push(root);
    }
    for (k, &root) in drawn.shovels.iter().enumerate() {
        let Ok((mut tr, mut vis, children)) = tools.get_mut(root) else { continue };
        let Some((i, body)) = at_work.get(k) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        let lift = dig(now, *i);
        let t = (now * 0.42 + *i as f32 * 0.31).fract();
        let forward = body.rotation * Vec3::NEG_Z;
        let side = body.rotation * Vec3::X;
        // Blade in the snow ahead, then up and across to the bank.
        let at = body.translation + forward * (0.62 - 0.2 * lift) + side * (0.12 + 0.3 * lift)
            + Vec3::Y * (0.16 + 0.75 * lift);
        tr.translation = at;
        tr.rotation = body.rotation
            * Quat::from_rotation_z(-0.5 * lift)
            * Quat::from_rotation_x(-0.75 + 0.55 * lift);
        for child in children.iter() {
            let Ok(mut clod) = clods.get_mut(child) else { continue };
            // On the blade while it lifts; thrown at the top of the stroke.
            if (0.35..0.6).contains(&t) {
                clod.translation = Vec3::new(0., -0.02, 0.1);
                clod.scale = Vec3::new(0.26, 0.16, 0.24);
            } else if (0.6..0.9).contains(&t) {
                let fly = (t - 0.6) / 0.3;
                clod.translation = Vec3::new(1.3 * fly, 0.5 * fly * (1. - fly) * 4. - 0.5 * fly, 0.1);
                clod.scale = Vec3::splat(0.2 * (1. - 0.5 * fly));
            } else {
                clod.scale = Vec3::ZERO;
            }
        }
    }
}

/// A small tag over a snow figure near the camera: whose it is.
pub fn labels(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    view: Res<crate::View>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::scene::MainCam>>,
) -> Result {
    let scene = &feed.view.snow_scene;
    if scene.figures.is_empty() || view.atlas {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let (cam, transform) = *camera;
    let eye = transform.translation();
    let area = ctx.available_rect();
    let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(area);
    let d = &feed.data;
    for f in &scene.figures {
        let (at, _) = figure_at(&feed, f.home);
        if at.distance(eye) > 45. {
            continue;
        }
        let Ok(p) = cam.world_to_viewport(transform, at + Vec3::Y * 2.3) else { continue };
        let p = egui::pos2(p.x, p.y);
        if !area.contains(p) {
            continue;
        }
        let text = caption(d, f, feed.view.minute);
        let galley = painter.layout(text, egui::FontId::proportional(13.), crate::theme::PARCHMENT, 320.);
        let rect = egui::Rect::from_center_size(
            p - egui::vec2(0., galley.size().y / 2. + 6.),
            galley.size() + egui::vec2(14., 8.),
        );
        painter.rect_filled(rect, 6., crate::theme::NIGHT.gamma_multiply(0.82));
        painter.galley(rect.min + egui::vec2(7., 4.), galley, crate::theme::PARCHMENT);
    }
    Ok(())
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// Whose figure it is, who added to it and how long it has stood.
fn caption(d: &sim_core::Content, f: &SnowFigure, now: u64) -> String {
    let maker = first(&d.people[f.by].name);
    let days = now.saturating_sub(f.built) / 1440;
    let stood = match days {
        0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        n => format!("{n} days ago"),
    };
    let mut text = format!("{maker}'s snow figure · built {stood}");
    if !f.helpers.is_empty() {
        let names: Vec<&str> = f.helpers.iter().map(|&j| first(&d.people[j].name)).collect();
        text += &format!(" · dressed by {}", names.join(" and "));
    }
    if now > f.snow_until + 60 {
        text += " · going with the thaw";
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_roof_keeps_some_of_a_fall_and_never_much_past_a_foot() {
        assert_eq!(roof_m(0.), 0.);
        assert_eq!(roof_m(1.), 0.);
        assert!(roof_m(10.) > 0.08 && roof_m(10.) < 0.12);
        assert!(roof_m(100.) <= 0.38);
        assert!(roof_m(30.) > roof_m(15.));
    }

    #[test]
    fn deep_snow_drags_wheels_except_on_a_dug_road() {
        assert_eq!(wheel_drag(3., false), 1.);
        assert!(wheel_drag(20., false) < 0.75);
        assert!(wheel_drag(60., false) < 0.3);
        assert!(wheel_drag(60., false) > 0.2);
        assert_eq!(wheel_drag(60., true), 1.);
    }

    #[test]
    fn a_figure_wears_its_makers_ears() {
        assert_eq!(ears_of("engineered-wolf"), Ears::Pointed);
        assert_eq!(ears_of("engineered-lynx"), Ears::Tufted);
        assert_eq!(ears_of("engineered-otter"), Ears::Round);
        assert_eq!(ears_of("engineered-dragon"), Ears::Horns);
        assert_eq!(ears_of("human"), Ears::None);
    }

    #[test]
    fn a_digging_stroke_starts_in_the_snow_and_tops_out() {
        let strokes: Vec<f32> = (0..200).map(|k| dig(k as f32 * 0.05, 3)).collect();
        assert!(strokes.iter().any(|&s| s == 0.));
        assert!(strokes.iter().any(|&s| s == 1.));
        assert!(strokes.iter().all(|s| (0. ..=1.).contains(s)));
    }
}
