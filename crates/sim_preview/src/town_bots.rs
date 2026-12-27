//! The island's own delivery bots, drawn where the island has them
//! (`sim_core::town_bots`). They weave a little as they go, sit rocking,
//! spinning or circling where they stuck, and whoever comes to push one
//! free is drawn walking over to it and back.
use crate::bridge::{Cmd, Feed};
use crate::scene::world;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use sim_core::{PUSH, Snagged, TownBot, Trim, town_bot_pose};

mod body;
pub use body::{Bodies, strike};

/// Bots the scene has bodies for.
const BODIES: usize = 4;
/// Minutes someone stands to watch the bot go before turning away.
const WATCH: f32 = 0.2;
/// Metres a minute they make afterwards, catching up with their own errand.
const BRISK: f32 = 190.;
/// Further behind than this, they are simply where the island has them.
const LOST: f32 = 500.;
/// The part of a rescue spent walking over; the rest is spent at the bot.
const AT_IT: f32 = 0.3;
/// Further than this from where the island has them, nobody is drawn coming.
const FAR: f32 = 90.;
/// How close the camera must be for a bot to be named.
const NAMED: f32 = 70.;

#[derive(Component)]
pub struct Body(usize);
#[derive(Component)]
pub struct Wheel(usize);
#[derive(Component)]
pub struct Trimmed(usize, Trim);
#[derive(Component)]
pub struct Dish(usize);

#[derive(Clone, Copy, Default)]
pub struct Seen {
    live: bool,
    at: Vec3,
}

/// Where each bot was drawn last, for its label.
#[derive(Resource, Default)]
pub struct Shown([Seen; BODIES]);

fn ground(feed: &Feed, at: Vec3) -> Vec3 {
    crate::roadbed::stand(feed, crate::ground_walker(feed, at))
}

fn ahead(heading: f64) -> Vec3 {
    Vec3::new(heading.cos() as f32, 0., heading.sin() as f32)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Body, lid and flag colours of each bot: none of them the visitor's teal.
const LIVERY: [[[u8; 3]; 3]; BODIES] = [
    [[214, 164, 62], [247, 236, 205], [176, 70, 48]],
    [[150, 62, 48], [226, 222, 208], [238, 200, 96]],
    [[92, 148, 128], [196, 200, 194], [240, 232, 214]],
    [[108, 124, 150], [168, 104, 72], [228, 150, 60]],
];

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.init_resource::<Shown>();
    let cube = meshes.add(Cuboid::default());
    let wheel = meshes.add(Cylinder::new(0.5, 1.));
    let ball = meshes.add(Sphere::new(0.5));
    let mut paint = |rgb: [u8; 3]| {
        materials.add(StandardMaterial {
            base_color: Color::srgb_u8(rgb[0], rgb[1], rgb[2]),
            perceptual_roughness: 0.8,
            ..default()
        })
    };
    let rubber = paint([30, 36, 46]);
    let hub = paint([206, 200, 184]);
    let lamp = paint([250, 240, 200]);
    let red = paint([190, 44, 40]);
    let gold = paint([242, 204, 78]);
    let leaf = paint([96, 142, 84]);
    let lupin = paint([112, 96, 196]);
    let wool = paint([52, 120, 132]);
    let white = paint([240, 238, 230]);
    let steel = paint([120, 126, 132]);
    let rust = paint([150, 84, 52]);
    for (k, livery) in LIVERY.iter().enumerate() {
        let body = paint(livery[0]);
        let lid = paint(livery[1]);
        let flag = paint(livery[2]);
        commands
            .spawn((Body(k), Transform::default(), Visibility::Hidden))
            .with_children(|b| {
                let mut part = |mesh: &Handle<Mesh>, color: &Handle<StandardMaterial>, at: Vec3, size: Vec3| {
                    b.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(color.clone()),
                        Transform::from_translation(at).with_scale(size),
                    ));
                };
                part(&cube, &body, Vec3::new(0., 0.36, 0.), Vec3::new(0.69, 0.4, 0.96));
                part(&cube, &lid, Vec3::new(0., 0.59, 0.), Vec3::new(0.74, 0.09, 1.01));
                // Bumper, two lamps, a carrying handle and a number plate.
                part(&cube, &rubber, Vec3::new(0., 0.24, -0.5), Vec3::new(0.7, 0.1, 0.07));
                for side in [-1., 1.] {
                    part(&ball, &lamp, Vec3::new(side * 0.2, 0.44, -0.49), Vec3::splat(0.11));
                    part(&cube, &steel, Vec3::new(side * 0.3, 0.68, 0.), Vec3::new(0.03, 0.1, 0.03));
                }
                part(&cube, &steel, Vec3::new(0., 0.73, 0.), Vec3::new(0.63, 0.03, 0.04));
                part(&cube, &white, Vec3::new(0., 0.38, 0.485), Vec3::new(0.3, 0.16, 0.012));
                part(&cube, &flag, Vec3::new(0., 0.38, 0.492), Vec3::new(0.2, 0.05, 0.012));
                // Each has been mended by somebody different.
                match k {
                    0 => part(&cube, &white, Vec3::new(0.348, 0.4, 0.2), Vec3::new(0.012, 0.2, 0.26)),
                    1 => {
                        part(&cube, &steel, Vec3::new(-0.3, 1.05, 0.42), Vec3::new(0.015, 0.85, 0.015));
                        part(&ball, &flag, Vec3::new(-0.3, 1.48, 0.42), Vec3::splat(0.07));
                    }
                    2 => {
                        for z in [-0.3, 0.3] {
                            part(&cube, &steel, Vec3::new(0., 0.66, z), Vec3::new(0.7, 0.04, 0.03));
                        }
                        part(&cube, &rust, Vec3::new(-0.348, 0.34, -0.1), Vec3::new(0.012, 0.16, 0.3));
                    }
                    _ => {
                        part(&cube, &rust, Vec3::new(0.1, 0.637, 0.25), Vec3::new(0.3, 0.012, 0.24));
                        part(&cube, &white, Vec3::new(-0.348, 0.42, 0.25), Vec3::new(0.012, 0.12, 0.2));
                    }
                }
                for side in [-1., 1.] {
                    for z in [-0.33, 0.33] {
                        // One of Old Pim's wheels came off something else.
                        let odd = k == 3 && side > 0. && z > 0.;
                        b.spawn((
                            Wheel(k),
                            Transform::from_xyz(side * 0.41, 0.19, z),
                            Visibility::Inherited,
                        ))
                        .with_children(|w| {
                            let turned = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
                            w.spawn((
                                Mesh3d(wheel.clone()),
                                MeshMaterial3d(rubber.clone()),
                                Transform::from_rotation(turned).with_scale(Vec3::new(0.38, 0.15, 0.38)),
                            ));
                            w.spawn((
                                Mesh3d(wheel.clone()),
                                MeshMaterial3d(if odd { flag.clone() } else { hub.clone() }),
                                Transform::from_xyz(side * 0.08, 0., 0.)
                                    .with_rotation(turned)
                                    .with_scale(Vec3::new(0.2, 0.02, 0.2)),
                            ));
                            w.spawn((
                                Mesh3d(cube.clone()),
                                MeshMaterial3d(rubber.clone()),
                                Transform::from_xyz(side * 0.095, 0., 0.).with_scale(Vec3::new(0.012, 0.05, 0.3)),
                            ));
                        });
                    }
                }
                // The covered plate it carries.
                b.spawn((Dish(k), Transform::from_xyz(0., 0.66, -0.12), Visibility::Hidden))
                    .with_children(|d| {
                        d.spawn((
                            Mesh3d(wheel.clone()),
                            MeshMaterial3d(white.clone()),
                            Transform::from_scale(Vec3::new(0.44, 0.03, 0.44)),
                        ));
                        d.spawn((
                            Mesh3d(ball.clone()),
                            MeshMaterial3d(steel.clone()),
                            Transform::from_xyz(0., 0.03, 0.).with_scale(Vec3::new(0.36, 0.24, 0.36)),
                        ));
                        d.spawn((
                            Mesh3d(ball.clone()),
                            MeshMaterial3d(rubber.clone()),
                            Transform::from_xyz(0., 0.16, 0.).with_scale(Vec3::splat(0.05)),
                        ));
                    });
                // What people have left on it.
                let mut trim = |kind: Trim, pieces: &[(&Handle<Mesh>, &Handle<StandardMaterial>, Vec3, Vec3, f32)]| {
                    b.spawn((Trimmed(k, kind), Transform::default(), Visibility::Hidden))
                        .with_children(|t| {
                            for &(mesh, color, at, size, lean) in pieces {
                                t.spawn((
                                    Mesh3d(mesh.clone()),
                                    MeshMaterial3d(color.clone()),
                                    Transform::from_translation(at)
                                        .with_rotation(Quat::from_rotation_z(lean))
                                        .with_scale(size),
                                ));
                            }
                        });
                };
                trim(
                    Trim::Ribbon,
                    &[
                        (&ball, &red, Vec3::new(0.2, 0.74, 0.), Vec3::new(0.09, 0.07, 0.07), 0.),
                        (&cube, &red, Vec3::new(0.15, 0.74, 0.03), Vec3::new(0.1, 0.07, 0.02), 0.5),
                        (&cube, &red, Vec3::new(0.25, 0.74, 0.03), Vec3::new(0.1, 0.07, 0.02), -0.5),
                        (&cube, &red, Vec3::new(0.17, 0.66, 0.035), Vec3::new(0.03, 0.14, 0.012), 0.25),
                        (&cube, &red, Vec3::new(0.23, 0.66, 0.035), Vec3::new(0.03, 0.14, 0.012), -0.25),
                    ],
                );
                trim(
                    Trim::Star,
                    &[
                        (&cube, &gold, Vec3::new(-0.18, 0.638, 0.3), Vec3::new(0.17, 0.008, 0.06), 0.),
                        (&cube, &gold, Vec3::new(-0.18, 0.639, 0.3), Vec3::new(0.06, 0.008, 0.17), 0.),
                        (&wheel, &gold, Vec3::new(-0.18, 0.64, 0.3), Vec3::new(0.11, 0.006, 0.11), 0.),
                    ],
                );
                trim(
                    Trim::Sprig,
                    &[
                        (&cube, &leaf, Vec3::new(0.24, 0.7, -0.3), Vec3::new(0.014, 0.2, 0.014), -0.5),
                        (&ball, &lupin, Vec3::new(0.3, 0.76, -0.3), Vec3::new(0.06, 0.07, 0.06), 0.),
                        (&ball, &lupin, Vec3::new(0.325, 0.8, -0.3), Vec3::new(0.05, 0.06, 0.05), 0.),
                        (&ball, &lupin, Vec3::new(0.345, 0.835, -0.3), Vec3::new(0.035, 0.05, 0.035), 0.),
                        (&ball, &leaf, Vec3::new(0.22, 0.665, -0.27), Vec3::new(0.1, 0.012, 0.05), 0.),
                    ],
                );
                trim(
                    Trim::Cap,
                    &[
                        (&ball, &wool, Vec3::new(-0.2, 0.49, -0.5), Vec3::new(0.17, 0.15, 0.15), 0.),
                        (&wheel, &white, Vec3::new(-0.2, 0.455, -0.5), Vec3::new(0.18, 0.035, 0.16), 0.),
                        (&ball, &white, Vec3::new(-0.2, 0.575, -0.5), Vec3::splat(0.055), 0.),
                    ],
                );
                trim(
                    Trim::Bell,
                    &[
                        (&cube, &steel, Vec3::new(-0.14, 0.705, 0.), Vec3::new(0.012, 0.04, 0.012), 0.),
                        (&ball, &gold, Vec3::new(-0.14, 0.665, 0.), Vec3::new(0.085, 0.075, 0.085), 0.),
                        (&ball, &rubber, Vec3::new(-0.14, 0.628, 0.), Vec3::splat(0.03), 0.),
                    ],
                );
                trim(
                    Trim::Pennant,
                    &[
                        (&cube, &steel, Vec3::new(0.3, 0.98, 0.44), Vec3::new(0.012, 0.7, 0.012), 0.),
                        (&cube, &gold, Vec3::new(0.3, 1.27, 0.52), Vec3::new(0.012, 0.11, 0.16), 0.),
                        (&cube, &red, Vec3::new(0.3, 1.27, 0.63), Vec3::new(0.012, 0.06, 0.08), 0.),
                    ],
                );
            });
    }
}

/// Where a bot means to be: its place on the island, weaving as it rolls
/// and fidgeting where it stuck. Its body (`body.rs`) drives after this.
fn stance(feed: &Feed, k: usize, bot: &TownBot, odometer: f32, seconds: f32) -> (Vec3, f32, f32, f32, f32) {
    let now = feed.view.visual_time();
    let pose = town_bot_pose(&feed.data, bot, now);
    let dir = ahead(pose.heading);
    let side = dir.cross(Vec3::Y);
    let mut at = world(pose.xyz);
    let mut yaw = (-dir.x).atan2(-dir.z);
    let (mut pitch, mut roll, mut spin) = (0., 0., 0.);
    let t = seconds + k as f32 * 1.7;
    if pose.rolling {
        // Nobody is steering: it corrects late, and too much.
        let swing = odometer * 0.33 + k as f32;
        at += side * (0.3 * swing.sin() + 0.12 * (swing * 2.3).sin());
        yaw += 0.2 * swing.cos();
        roll = 0.03 * (swing * 2.3).cos();
    }
    let pushed = pose
        .helper
        .is_some_and(|(_, since)| (now - since as f64) / PUSH as f64 > f64::from(AT_IT) + 0.25);
    match pose.stuck {
        Some(Snagged::Step) => {
            let try_it = (t * 2.2).sin().max(0.);
            pitch = 0.16 * try_it;
            at -= dir * 0.1 * try_it;
            spin = 9.;
        }
        Some(Snagged::Mud) => {
            at.y -= 0.07;
            roll = 0.09 + 0.02 * (t * 7.).sin();
            yaw += 0.06 * (t * 5.).sin();
            spin = 16.;
        }
        Some(Snagged::Slope) => {
            let cycle = (t * 0.5).fract();
            let up = if cycle < 0.6 { cycle / 0.6 } else { (1. - cycle) / 0.4 };
            at += dir * (up - 0.5) * 0.9;
            spin = if cycle < 0.6 { 5. } else { -7. };
        }
        Some(Snagged::Rut) => {
            yaw += 0.42 * (t * 2.1).sin();
            roll = 0.13;
            spin = 4.;
        }
        Some(Snagged::Lost) => {
            yaw += 1.1 * (t * 0.7).sin() * (0.6 + 0.4 * (t * 0.23).sin());
        }
        // On its side: nothing it does with its wheels moves it.
        Some(Snagged::Tipped) | None => {}
    }
    if pushed && pose.stuck != Some(Snagged::Tipped) {
        at += dir * 0.08 * (t * 6.).sin().abs();
        pitch -= 0.05;
    }
    (ground(feed, at), yaw, pitch, roll, spin)
}

pub fn update(
    feed: Res<Feed>,
    view: Res<crate::View>,
    time: Res<Time>,
    mut shown: ResMut<Shown>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut bodies: Query<(&Body, &mut Transform, &mut Visibility), (Without<Wheel>, Without<Dish>, Without<Trimmed>)>,
    mut wheels: Query<(&Wheel, &mut Transform), (Without<Body>, Without<Dish>, Without<Trimmed>)>,
    mut dishes: Query<(&Dish, &mut Visibility), (Without<Body>, Without<Trimmed>)>,
    mut trims: Query<(&Trimmed, &mut Visibility), (Without<Body>, Without<Dish>)>,
) {
    let bots = &feed.view.town_bots;
    let eyes: Vec<Vec3> = cameras.iter().map(|c| c.translation()).chain([view.aim]).collect();
    body::step(&feed, &eyes, time.delta_secs(), time.elapsed_secs());
    let mut spins = [0f32; BODIES];
    let mut over = [false; BODIES];
    for (body, mut transform, mut vis) in &mut bodies {
        let Some(p) = body::seen(&feed, body.0) else {
            *vis = Visibility::Hidden;
            shown.0[body.0].live = false;
            continue;
        };
        shown.0[body.0] = Seen { live: true, at: p.at };
        spins[body.0] = p.turned;
        over[body.0] = p.over();
        transform.translation = p.origin();
        transform.rotation = p.rotation();
        *vis = Visibility::Inherited;
    }
    for (wheel, mut transform) in &mut wheels {
        transform.rotate_local_x(-spins[wheel.0]);
    }
    for (dish, mut vis) in &mut dishes {
        let carrying = bots.get(dish.0).is_some_and(|b| b.plate.is_some()) && !over[dish.0];
        *vis = if carrying { Visibility::Inherited } else { Visibility::Hidden };
    }
    for (trim, mut vis) in &mut trims {
        let worn = bots.get(trim.0).is_some_and(|b| b.trims.iter().any(|t| t.kind == trim.1));
        *vis = if worn { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// Someone on their way to a stuck bot, shoving it, or walking back, in
/// place of where the island has them. The island's own account of them
/// is not changed: this is only where they are drawn and met.
pub fn helper_pose(
    feed: &Feed,
    who: usize,
    sim: (Vec3, Option<f64>, bool),
) -> Option<(Vec3, Option<f64>, bool)> {
    use sim_core::Act;
    let now = feed.view.visual_time();
    // Nobody is drawn away from company, a meal or their bed.
    let pose = feed.view.poses.get(who)?;
    if pose.partner.is_some() || matches!(pose.act, Act::Talk | Act::Eat | Act::Sleep) {
        return None;
    }
    let toward = |from: Vec3, to: Vec3| {
        let gap = to - from;
        (gap.length_squared() > 1e-4).then(|| f64::from(gap.z.atan2(gap.x)))
    };
    let spot = |xyz: sim_core::Waypoint, heading: f64| ground(feed, world(xyz) - ahead(heading) * 1.0);
    // The kitchens' bots, and the driver's own while it is out by itself.
    let town = feed.view.town_bots.iter().map(|b| (b.trip.as_ref(), b.pushed, None));
    let own = feed.view.rover_shift.iter().filter(|s| s.placed()).map(|s| (s.trip.as_ref(), s.pushed, Some(s)));
    for (trip, pushed, own) in town.chain(own) {
        // On the way over, and at it.
        if let Some(snag) = trip.and_then(|t| t.snag)
            && snag.freed.is_none()
            && let Some((helper, since)) = snag.helper
            && helper == who
            && now >= since as f64
        {
            let at = match own {
                Some(shift) => sim_core::shift_pose(&feed.data, shift, now),
                None => sim_core::trip_pose(&feed.data, 0, trip, now),
            };
            let behind = spot(at.xyz, at.heading);
            if behind.distance(sim.0) > FAR {
                return None;
            }
            let u = ((now - since as f64) / PUSH as f64) as f32;
            return if u < AT_IT {
                let on = sim.0.lerp(behind, smooth(u / AT_IT));
                Some((ground(feed, on), toward(on, behind).or(sim.1), true))
            } else {
                Some((behind, Some(at.heading), false))
            };
        }
        // Done: a moment to watch it go, then after their own errand at a
        // brisk pace until they are where the island has them.
        if let Some(p) = pushed.filter(|p| p.by == who && now >= p.freed as f64) {
            let behind = spot(p.at, p.heading);
            let since = (now - p.freed as f64) as f32;
            let gap = sim.0 - behind;
            let length = gap.length();
            let walked = (since - WATCH).max(0.) * BRISK;
            if walked >= length || length > LOST || since > 8. {
                continue;
            }
            if since < WATCH {
                return Some((behind, Some(p.heading), false));
            }
            let on = behind + gap / length * walked;
            return Some((ground(feed, on), toward(behind, sim.0), true));
        }
    }
    None
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// A driver can take a detour until somebody comes to help. Use the
/// actual box where it was thrown, even if it is off its planned route.
pub(crate) fn stranded(feed: &Feed, k: usize) -> Option<(sim_core::Snag, Vec3)> {
    let bot = feed.view.town_bots.get(k)?;
    let snag = bot.trip.as_ref()?.stuck(feed.view.minute).filter(|s| s.helper.is_none())?;
    let at = body::seen(feed, k).map_or_else(
        || world(town_bot_pose(&feed.data, bot, feed.view.visual_time()).xyz),
        |p| p.centre(),
    );
    Some((snag, at))
}

pub(crate) fn cargo(feed: &Feed, bot: &TownBot) -> Option<String> {
    let meal = bot.plate?;
    let sim_core::BotErrand::Deliver { to } = bot.trip.as_ref()?.errand else { return None };
    let who = first(&feed.data.people[to].name);
    Some(format!("{} for {who}", sim_core::kitchen::dish_name(&feed.data, meal.dish)))
}

/// What a bot is about, in a few words for whoever is looking at it.
fn caption(feed: &Feed, bot: &TownBot, driving: bool) -> (String, bool) {
    let now = feed.view.minute;
    let names = |who: usize| first(&feed.data.people[who].name).to_string();
    let Some(trip) = &bot.trip else {
        return (bot.name.clone(), false);
    };
    if let Some(snag) = trip.stuck(now) {
        let how = match snag.cause {
            Snagged::Step => "stuck on the step",
            Snagged::Mud => "stuck in the wet",
            Snagged::Slope => "can’t get up the slope",
            Snagged::Rut => "wheel in a rut",
            Snagged::Lost => "lost",
            Snagged::Tipped => "knocked over",
        };
        let waited = now.saturating_sub(snag.at);
        let tail = match snag.helper {
            Some((who, since)) if now >= since + 2 => format!("{} has got it", names(who)),
            Some((who, _)) => format!("{} is coming", names(who)),
            None if driving && snag.cause == Snagged::Tipped => "push against the lid".to_string(),
            None if driving => "push from behind".to_string(),
            None if waited >= 2 => format!("{waited} min"),
            None => String::new(),
        };
        let text = if tail.is_empty() {
            format!("{} · {how}", bot.name)
        } else {
            format!("{} · {how} · {tail}", bot.name)
        };
        return (text, true);
    }
    let text = match trip.errand {
        sim_core::BotErrand::Deliver { to } => match bot.plate {
            Some(meal) => format!(
                "{} · {} for {}",
                bot.name,
                sim_core::kitchen::dish_name(&feed.data, meal.dish),
                names(to)
            ),
            None => bot.name.clone(),
        },
        sim_core::BotErrand::Fetch { .. } => format!("{} · fetching a plate", bot.name),
        sim_core::BotErrand::Home => format!("{} · going home", bot.name),
        _ => bot.name.clone(),
    };
    (text, false)
}

/// A name over each bot near the camera, and what the rescuer says.
pub fn labels(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    view: Res<crate::View>,
    shown: Res<Shown>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::scene::MainCam>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let (cam, transform) = *camera;
    let eye = transform.translation();
    let area = ctx.available_rect();
    let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(area);
    let now = feed.view.minute;
    for (k, bot) in feed.view.town_bots.iter().enumerate().take(BODIES) {
        let seen = shown.0[k];
        let stuck = bot.trip.as_ref().is_some_and(|t| t.stuck(now).is_some());
        let range = if stuck { NAMED * 2. } else { NAMED };
        if !seen.live || seen.at.distance(eye) > range || view.atlas {
            continue;
        }
        // Clear of whoever is standing over it.
        let attended = bot
            .trip
            .as_ref()
            .and_then(|t| t.stuck(now))
            .is_some_and(|s| s.helper.is_some());
        let lift = if attended { 2.6 } else { 1.15 };
        let Ok(p) = cam.world_to_viewport(transform, seen.at + Vec3::Y * lift) else { continue };
        let at = egui::pos2(p.x, p.y);
        if !area.contains(at) {
            continue;
        }
        let (mut text, trouble) = caption(&feed, bot, view.rover.active);
        if view.rover.active && let Some(body) = body::seen(&feed, k) {
            if let Some(snag) = bot.trip.as_ref().and_then(|t| t.stuck(now)).filter(|s| s.helper.is_none()) {
                let way = body.push_way(snag.cause);
                let centre = body.centre();
                let pushing = body.purchase > 0.05;
                if pushing {
                    text = format!("{} · keep pushing", bot.name);
                }
                if let Some(load) = cargo(&feed, bot) {
                    text.push('\n');
                    text.push_str(&load);
                }
                // Put the approach on the road, where the driver has to aim.
                let side = way.cross(Vec3::Y);
                let project = |v| cam.world_to_viewport(transform, v).ok().map(|q| egui::pos2(q.x, q.y));
                for j in 0..3 {
                    let point = centre - way * (0.56 + j as f32 * 0.42);
                    let heel = point - way * 0.26;
                    let visible = |v| project(ground(&feed, v) + Vec3::Y * 0.09);
                    if let (Some(a), Some(b), Some(c)) =
                        (visible(heel - side * 0.32), visible(point), visible(heel + side * 0.32))
                    {
                        for line in [[a, b], [b, c]] {
                            painter.line_segment(line, (5., crate::theme::NIGHT));
                            painter.line_segment(line, (2.5, crate::theme::LAMP));
                        }
                    }
                }
            } else if body.just_freed() {
                text = format!("Free!  {text}");
            }
        }
        let color = if trouble { crate::theme::TROUBLE } else { crate::theme::BRIGHT };
        let mut top = tag(&painter, at, &text, color, 13.);
        // Whoever has just freed it, or is at it now, says their piece here.
        // So does whoever it has just run into.
        let said = feed.view.events.iter().rev().find(|e| {
            let fresh = match e.kind.as_str() {
                "pushed the bot free" => PUSH,
                "town bot bumped" => 1,
                _ => return false,
            };
            now.saturating_sub(e.time) <= fresh && e.detail.contains(&bot.name)
        });
        if let Some(line) = said.and_then(|e| e.said.first()) {
            let who = first(&feed.data.people[line.who].name);
            top = tag(&painter, top, &format!("{who}: “{}”", line.text), crate::theme::PARCHMENT, 14.);
        }
        let _ = top;
    }
    // The driver's own bot, out by itself.
    if let Some((bot, text, trouble)) = view.rover.alone_label(&feed)
        && bot.distance(eye) < if trouble { NAMED * 3. } else { NAMED * 2. }
        && !view.atlas
        && let Ok(p) = cam.world_to_viewport(transform, bot + Vec3::Y * 1.5)
        && area.contains(egui::pos2(p.x, p.y))
    {
        let color = if trouble { crate::theme::TROUBLE } else { crate::theme::LAMP };
        let top = tag(&painter, egui::pos2(p.x, p.y), &text, color, 13.);
        let said = feed.view.events.iter().rev().find(|e| {
            matches!(e.kind.as_str(), "pushed the bot free" | "wheeled the bot home")
                && now.saturating_sub(e.time) <= PUSH
                && e.detail.contains("visiting delivery bot")
        });
        if let Some(line) = said.and_then(|e| e.said.first()) {
            let who = first(&feed.data.people[line.who].name);
            tag(&painter, top, &format!("{who}: “{}”", line.text), crate::theme::PARCHMENT, 14.);
        }
    }
    Ok(())
}

/// A small dark plate with text, centred above `at`. Returns the point
/// above it, for another to stack on.
fn tag(painter: &egui::Painter, at: egui::Pos2, text: &str, color: egui::Color32, size: f32) -> egui::Pos2 {
    let galley = painter.layout(text.to_owned(), egui::FontId::proportional(size), color, 360.);
    let rect = egui::Rect::from_center_size(
        at - egui::vec2(0., galley.size().y / 2. + 6.),
        galley.size() + egui::vec2(14., 8.),
    );
    painter.rect_filled(rect, 6., crate::theme::NIGHT.gamma_multiply(0.82));
    painter.galley(rect.min + egui::vec2(7., 4.), galley, color);
    egui::pos2(at.x, rect.top() - 4.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::Cmd;

    /// On the village fixture a bot leaves its door, and whoever the island
    /// sends to push a stuck one is drawn going to it and coming back.
    #[test]
    #[ignore = "runs the island for up to three days"]
    fn a_rescuer_is_drawn_walking_to_the_stuck_bot() {
        let mut feed = Feed::at(42, 400);
        let step = |feed: &mut Feed| {
            let minute = feed.view.minute;
            let _ = feed.input.try_send(Cmd::Step);
            let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while feed.view.minute == minute {
                assert!(std::time::Instant::now() < end, "the island never stepped");
                std::thread::sleep(std::time::Duration::from_millis(2));
                feed.refresh();
            }
        };
        let mut rolled = false;
        for _ in 0..3 * 1440 {
            step(&mut feed);
            let now = feed.view.minute;
            rolled |= feed
                .view
                .town_bots
                .iter()
                .any(|b| town_bot_pose(&feed.data, b, now as f64).rolling);
            let coming = feed.view.town_bots.iter().find_map(|b| {
                let snag = b.trip.as_ref()?.stuck(now)?;
                Some((b.clone(), snag.helper?))
            });
            let Some((bot, (who, since))) = coming else { continue };
            assert!(rolled);
            let island = crate::island_pose(&feed, who);
            let spot = ground(&feed, world(town_bot_pose(&feed.data, &bot, now as f64).xyz));
            if island.0.distance(spot) > FAR {
                continue;
            }
            // Someone who has since fallen into company stays with it.
            if helper_pose(&feed, who, island).is_none() {
                assert!(feed.view.poses[who].partner.is_some() || feed.view.poses[who].act != sim_core::Act::Travel);
                continue;
            }
            let drawn = crate::sample_pose(&feed, who);
            let u =(feed.view.visual_time() - since as f64) / PUSH as f64;
            if u >= f64::from(AT_IT) {
                assert!(drawn.0.distance(spot) < 1.4, "{:?} {spot:?}", drawn.0);
                assert!(!drawn.2);
            } else {
                assert!(drawn.0.distance(spot) <= island.0.distance(spot) + 0.5);
            }
            return;
        }
        panic!("no bot was stuck with someone coming in three days");
    }
}
