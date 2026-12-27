//! What rides in the back of a pickup, and what leaves it
//! (`sim_core::lifts::shed`).
//!
//! A driver who is fetching something has it in the bed behind them:
//! two lashed bundles against the tailgate while there is enough for
//! two, one after half of it has gone. The island says when a bundle
//! goes over the tailgate and where it stops; this throws it out over
//! the back, bounces it once and leaves it lying there. Whoever walks
//! back for it bends, takes it up and carries it to the truck in both
//! arms. A thing nobody saw go lies in the road until a truck stops for
//! it or the delivery bot lifts it (`rover::stray`).
//!
//! Nothing here decides anything.
use super::{bridge::Feed, scene::world};
use bevy::prelude::*;
use sim_core::lifts::{Fallen, Run, Taker};
use std::collections::HashMap;

const DRIFT: &str = "models/tango/loads/load_driftwood.glb#Scene0";
const SACK: &str = "models/tango/loads/load_sack.glb#Scene0";
const BARS: &str = "models/tango/loads/load_bars.glb#Scene0";
const COIL: &str = "models/tango/loads/load_coil.glb#Scene0";
const BOLT: &str = "models/tango/loads/load_bolt.glb#Scene0";

/// How long a bundle is in the air and rolling, island minutes.
const FALL: f64 = 0.028;
/// The boards of the bed above the road, and where the two bundles lie
/// on them, forward of the truck's origin.
const BOARDS: f32 = 0.78;
const LOOSE: Vec3 = Vec3::new(0.06, BOARDS, -2.28);
const STAYS: Vec3 = Vec3::new(-0.05, BOARDS, -1.86);
const FOUND: Vec3 = Vec3::new(0.3, BOARDS + 0.2, -2.05);

fn model(feed: &Feed, resource: usize) -> &'static str {
    let key = feed.data.resources[resource].key.as_str();
    if key.contains("driftwood") {
        DRIFT
    } else if key.contains("steel") {
        BARS
    } else if key.contains("rope") || key.contains("cable") {
        COIL
    } else if key.contains("cloth") || key.contains("linen") {
        BOLT
    } else {
        SACK
    }
}

/// Which bundle a drawn thing is: one of the two in a truck's bed, or a
/// thing that has been in the road.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Which {
    Loose(usize),
    Stays(usize),
    Fell(u32),
}

#[derive(Component)]
pub(crate) struct Bundle(Which, &'static str);

fn ground(feed: &Feed, at: Vec3) -> Vec3 {
    let walked = crate::roadbed::stand(feed, crate::ground_walker(feed, at));
    walked.with_y(walked.y.max(crate::roadbed::ground(feed, at.x as f64, at.z as f64)))
}

/// Lying on its side on the road.
fn lain(feed: &Feed, at: Vec3, turn: f32) -> Transform {
    Transform::from_translation(ground(feed, at)).with_rotation(Quat::from_rotation_y(turn))
}

/// The drive each truck is on.
fn runs(feed: &Feed) -> Vec<(usize, &Run)> {
    let f = &feed.view;
    let t = f.visual_time();
    (0..f.trucks.len())
        .filter_map(|slot| {
            let driver = f.trucks[slot].driver?;
            let run = f.lift_runs.iter().rev().find(|r| r.truck == slot && r.driver == driver && r.planned && t >= r.start as f64 && t <= r.end as f64 + 0.01)?;
            Some((slot, run))
        })
        .collect()
}

/// A thing in the road nobody has hold of this instant: what the bot
/// could stop beside and lift.
pub(crate) fn lying(feed: &Feed) -> Vec<(u32, Vec3)> {
    let t = feed.view.visual_time();
    let runs = runs(feed);
    feed.view
        .fallen
        .iter()
        .filter(|f| f.taken.is_none() && settled(&runs, f, t))
        .map(|f| (f.serial, ground(feed, world(f.at))))
        .collect()
}

/// It has stopped rolling, and nobody from a truck is bending over it.
fn settled(runs: &[(usize, &Run)], f: &Fallen, t: f64) -> bool {
    runs.iter().all(|(_, r)| {
        let falling = r.shed.as_ref().is_some_and(|s| s.lies == Some(f.serial) && t < s.at + FALL);
        let reached = r.fetch.as_ref().is_some_and(|x| x.found == Some(f.serial) && x.at <= t + 0.05);
        !falling && !reached
    })
}

#[allow(clippy::type_complexity)]
pub(crate) fn update(
    mut commands: Commands,
    server: Res<AssetServer>,
    feed: Res<Feed>,
    v: Res<crate::View>,
    trucks: Query<(&crate::lifts::Pickup, &Transform), Without<Bundle>>,
    figures: Query<(&crate::scene::Figure, &GlobalTransform)>,
    mut bundles: Query<(Entity, &Bundle, &mut Transform), Without<crate::lifts::Pickup>>,
) {
    let f = &feed.view;
    if f.fallen.is_empty() && bundles.is_empty() && f.trucks.iter().all(|t| t.driver.is_none()) {
        return;
    }
    let t = f.visual_time();
    let bed = |slot: usize, at: Vec3, turn: f32| {
        trucks.iter().find(|(p, _)| p.slot() == slot).map(|(_, tr)| Transform::from_translation(tr.transform_point(at)).with_rotation(tr.rotation * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 + turn)))
    };
    // In both arms, against the chest of whoever walked back for it.
    let arms = |who: usize| {
        figures.iter().find(|(fig, _)| fig.0 == who).map(|(_, g)| {
            let body = g.compute_transform();
            let ahead = (body.rotation * Vec3::Z).with_y(0.).normalize_or(Vec3::Z);
            let size = body.scale.y.max(0.4);
            Transform::from_translation(body.translation + Vec3::Y * 0.92 * size + ahead * 0.3).with_rotation(Quat::from_rotation_y(ahead.x.atan2(ahead.z) + std::f32::consts::FRAC_PI_2))
        })
    };
    // Bent over it, it comes up off the road into the arms.
    let taken_up = |x: &sim_core::lifts::Retrieve, lies: Transform| -> Option<Transform> {
        let [stoop, rise] = sim_core::lifts::Retrieve::STOOP;
        let u = (t - x.at) / x.hold;
        if u < (stoop + rise) / 2. {
            return Some(lies);
        }
        let held = arms(x.who)?;
        let c = (((u - (stoop + rise) / 2.) / ((rise - stoop) / 2.)).clamp(0., 1.)) as f32;
        Some(Transform::from_translation(lies.translation.lerp(held.translation, c)).with_rotation(lies.rotation.slerp(held.rotation, c)))
    };
    let mut wanted: HashMap<Which, (&'static str, Transform)> = HashMap::new();
    let runs = runs(&feed);
    for &(slot, run) in &runs {
        let Some(pose) = f.poses.get(run.driver) else { continue };
        if let Some(resource) = pose.load {
            let look = model(&feed, resource);
            if let Some(at) = bed(slot, STAYS, 0.08) {
                wanted.insert(Which::Stays(slot), (look, at));
            }
            // The half that can go: where it is this instant.
            let shed = run.shed.as_ref().filter(|s| t >= s.at);
            let place = match shed {
                None => (pose.load_kg >= 2 || run.shed.as_ref().is_some_and(|s| s.lies.is_some())).then(|| bed(slot, LOOSE, -0.06)).flatten(),
                Some(s) => {
                    let spot = lain(&feed, world(s.spot), 0.9 + run.serial as f32);
                    if t < s.at + FALL {
                        // Over the tailgate, down, one bounce, and a roll.
                        let u = ((t - s.at) / FALL) as f32;
                        let (from, way) = run.truck(&feed.data, s.at);
                        let from = ground(&feed, world(from)) + Vec3::new(way.cos() as f32, 0., way.sin() as f32) * -2.5 + Vec3::Y * (BOARDS + 0.25);
                        let flat = from.lerp(spot.translation, u * (2. - u));
                        let hop = if u < 0.55 { 0.5 * (std::f32::consts::PI * u / 0.55).sin() } else { 0.16 * (std::f32::consts::PI * (u - 0.55) / 0.45).sin() };
                        let drop = (from.y - spot.translation.y) * (1. - (u / 0.55).min(1.).powi(2));
                        let spin = Quat::from_rotation_y(0.9 + run.serial as f32) * Quat::from_rotation_z((1. - u) * 5.);
                        Some(Transform::from_translation(flat.with_y(spot.translation.y + drop + hop)).with_rotation(spin))
                    } else if let Some(x) = run.fetch.as_ref().filter(|x| x.found.is_none()) {
                        if x.stowed(t) { bed(slot, LOOSE, -0.06) } else if t >= x.at { taken_up(x, spot) } else { Some(spot) }
                    } else if s.lies.is_none() && !s.told {
                        Some(spot)
                    } else {
                        // Nobody saw: it is a thing in the road now.
                        None
                    }
                }
            };
            if let Some(at) = place {
                wanted.insert(Which::Loose(slot), (look, at));
            }
        }
    }
    let mine = v.rover.stray_at();
    for fell in &f.fallen {
        let look = model(&feed, fell.resource);
        let lies = lain(&feed, world(fell.at), 0.9 + fell.run as f32);
        let place = if let Some((_, at, turn)) = mine.filter(|m| m.0 == fell.serial) {
            Some(Transform::from_translation(at).with_rotation(turn))
        } else if fell.taken == Some(Taker::Bot) {
            None
        } else if let Some((slot, x)) = runs.iter().find_map(|(slot, r)| Some((*slot, r.fetch.as_ref().filter(|x| x.found == Some(fell.serial))?))) {
            if x.stowed(t) { bed(slot, FOUND, 0.3) } else if t >= x.at { taken_up(x, lies) } else { Some(lies) }
        } else if let Some(Taker::Truck(serial)) = fell.taken {
            runs.iter().find(|(_, r)| r.serial == serial).and_then(|(slot, _)| bed(*slot, FOUND, 0.3))
        } else if runs.iter().any(|(_, r)| r.shed.as_ref().is_some_and(|s| s.lies == Some(fell.serial) && t < s.at + FALL)) {
            // Still in the back of the truck, or in the air.
            None
        } else {
            Some(lies)
        };
        if let Some(at) = place {
            wanted.insert(Which::Fell(fell.serial), (look, at));
        }
    }
    // Drawn stouter than life, to read from the far side of a road.
    for (_, at) in wanted.values_mut() {
        at.scale = Vec3::splat(1.35);
    }
    for (entity, bundle, mut tr) in &mut bundles {
        match wanted.remove(&bundle.0).filter(|w| w.0 == bundle.1) {
            Some((_, at)) => *tr = at,
            None => commands.entity(entity).despawn(),
        }
    }
    for (which, (look, at)) in wanted {
        commands.spawn((Bundle(which, look), SceneRoot(server.load(look)), at, Visibility::Visible));
    }
}

/// How far someone bent over a thing in the road is down, nought to one.
pub(crate) fn stoop(feed: &Feed, i: usize) -> Option<f32> {
    let t = feed.view.visual_time();
    let (_, run) = runs(feed).into_iter().find(|(_, r)| r.fetching(t).is_some_and(|x| x.who == i))?;
    let x = run.fetching(t)?;
    let [stoop, rise] = sim_core::lifts::Retrieve::STOOP;
    let u = ((t - x.at) / x.hold - stoop) / (rise - stoop);
    (0. ..=1.).contains(&u).then(|| (std::f64::consts::PI * u).sin() as f32)
}

/// Whether someone is walking back to the truck with it in their arms.
pub(crate) fn carrying(feed: &Feed, i: usize) -> bool {
    let t = feed.view.visual_time();
    runs(feed).into_iter().any(|(_, r)| r.fetching(t).is_some_and(|x| x.who == i && x.lifted(t) && !x.stowed(t)))
}
