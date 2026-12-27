//! The picture of `sim_core::tideline`: what somebody set down on the sand,
//! the water coming up to it, the thing going out on the tide and whoever
//! goes in after it.
//!
//! Everything here is a plain function of the island's clock and the record
//! the island wrote: where the thing stands, where it has floated to, where
//! the wader is and how deep. Nothing is stepped or remembered, so a scene
//! come upon late, shown again or run fast is the same scene. Presentation
//! only: it decides nothing.
use bevy::prelude::*;
use sim_core::geography::ground::{SEA_LEVEL, Strand};
use sim_core::tideline::{Depth, End, SetDown, What};

use crate::Feed;

/// Drawn a little over life size, as the armfuls are: these are small
/// things seen from across a beach.
const SIZE: f32 = 1.9;
/// Minutes a thing given up goes on floating in sight.
const LINGER: f64 = 4.;

#[derive(Component)]
pub struct Thing(u32);

fn strand<'a>(feed: &'a Feed, t: &SetDown) -> Option<&'a Strand> {
    feed.ground.kernel.strand(t.room)
}

fn ground(feed: &Feed, x: f64, z: f64) -> f32 {
    feed.ground.kernel.height(x, z) as f32
}

/// Where it was set down, on the sand.
fn rest(feed: &Feed, s: &Strand, t: &SetDown) -> Vec3 {
    let out = Strand::out_at(SEA_LEVEL + f64::from(t.level));
    let [x, z] = s.point(out, f64::from(t.along));
    Vec3::new(x as f32, ground(feed, x, z), z as f32)
}

/// Where it has floated to, `minutes` after the water lifted it.
fn adrift(feed: &Feed, s: &Strand, t: &SetDown, minutes: f64) -> Vec3 {
    let out = Strand::out_at(SEA_LEVEL + f64::from(t.level)) + f64::from(t.drift[0]) * minutes;
    let along = f64::from(t.along) + f64::from(t.drift[1]) * minutes;
    let [x, z] = s.point(out, along);
    let water = SEA_LEVEL as f32 + sim_core::tide_height(feed.view.minute) as f32;
    // It rides the water, and bumps the sand where the water is thin.
    Vec3::new(x as f32, water.max(ground(feed, x, z)), z as f32)
}

/// Where it is put down again, well up the sand.
fn dry(feed: &Feed, s: &Strand, t: &SetDown) -> Vec3 {
    let out = (Strand::out_at(SEA_LEVEL + f64::from(t.level)) - 5.).max(0.);
    let [x, z] = s.point(out, f64::from(t.along));
    Vec3::new(x as f32, ground(feed, x, z), z as f32)
}

fn ease(x: f64) -> f32 {
    let x = x.clamp(0., 1.) as f32;
    x * x * (3. - 2. * x)
}

/// The wader, and the minutes after it floated at which they set off, have
/// hold of it (or stop), and are back up the sand.
fn wading(t: &SetDown) -> Option<(usize, f64, f64, f64)> {
    let who = t.wader()?;
    let over = t.over as f64;
    Some((who, over - 1., over, over + 1.))
}

/// How far out the wader stops: at the thing, or where the water is too deep.
fn reach(feed: &Feed, s: &Strand, t: &SetDown) -> Vec3 {
    let at = adrift(feed, s, t, t.over as f64);
    match t.end {
        Some(End::Lost(_)) => {
            let water = SEA_LEVEL + sim_core::tide_height(feed.view.minute);
            let out = Strand::out_at(water - f64::from(sim_core::tideline::WADE) * 0.9);
            let along = f64::from(t.along) + f64::from(t.drift[1]) * t.over as f64 * 0.6;
            let [x, z] = s.point(out, along);
            Vec3::new(x as f32, ground(feed, x, z), z as f32)
        }
        _ => at,
    }
}

/// Where the thing is and whether it is to be seen, at the clock's `now`.
fn thing(feed: &Feed, t: &SetDown, now: f64) -> Option<(Vec3, f32)> {
    let s = strand(feed, t)?;
    if now < t.at as f64 {
        return None;
    }
    let Some((floated, _)) = t.afloat else {
        return (now < t.until as f64).then(|| (rest(feed, s, t), 0.));
    };
    let minutes = now - floated as f64;
    if minutes < 0. {
        return Some((rest(feed, s, t), 0.));
    }
    let over = t.over as f64;
    let bob = (now * 9.).sin() as f32 * 0.03;
    let tilt = (now * 7.).sin() as f32 * 0.18;
    match t.end? {
        End::Saved(..) => {
            if minutes < over {
                let p = adrift(feed, s, t, minutes);
                Some((p + Vec3::Y * bob, tilt))
            } else if minutes < over + 1. {
                // In the wader's arms, coming back up the sand.
                let k = ease(minutes - over);
                let (from, to) = (adrift(feed, s, t, over), dry(feed, s, t));
                let at = from.lerp(to, k);
                let y = ground(feed, f64::from(at.x), f64::from(at.z)).max(from.y) + 0.95;
                Some((Vec3::new(at.x, y, at.z), 0.))
            } else if now < t.until as f64 {
                Some((dry(feed, s, t), 0.))
            } else {
                None
            }
        }
        End::Lost(_) | End::Unseen => {
            (minutes < over + LINGER).then(|| (adrift(feed, s, t, minutes) + Vec3::Y * bob, tilt))
        }
    }
}

/// Where the owner's storm lantern stands after dark (`evening.rs`): a
/// stride up the sand from where the things were set down, for as long as
/// the owner means to be on the strand. It stays if the things float off.
pub fn lantern(feed: &Feed, t: &SetDown, now: f64) -> Option<Vec3> {
    let s = strand(feed, t)?;
    if feed.view.speed > 20 || now < t.at as f64 || now >= t.until as f64 {
        return None;
    }
    let out = (Strand::out_at(SEA_LEVEL + f64::from(t.level)) - 1.4).max(0.);
    let [x, z] = s.point(out, f64::from(t.along) + 0.6);
    Some(Vec3::new(x as f32, ground(feed, x, z) + 0.33, z as f32))
}

/// Where someone going in after a thing is, the way they face (the
/// island's convention) and whether they are walking; `base_pose` asks.
pub fn pose(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    if feed.view.speed > 20 {
        return None;
    }
    let now = feed.view.visual_time();
    feed.view.tidelines.iter().find_map(|t| {
        let (who, start, hold, back) = wading(t)?;
        if who != i {
            return None;
        }
        let (floated, _) = t.afloat?;
        let minutes = now - floated as f64;
        if minutes < start || minutes > back {
            return None;
        }
        let s = strand(feed, t)?;
        let home = crate::island_base(feed, i).0;
        let far = reach(feed, s, t);
        let (at, toward) = if minutes < hold {
            (home.lerp(far, ease(minutes - start)), far - home)
        } else {
            let to = match t.end {
                Some(End::Saved(..)) => dry(feed, s, t),
                _ => home,
            };
            // A breath standing in it before turning for the shore.
            let k = ease((minutes - hold - 0.12) / 0.88);
            (far.lerp(to, k), if k > 0. { to - far } else { far - home })
        };
        let floor = ground(feed, f64::from(at.x), f64::from(at.z));
        let water = SEA_LEVEL as f32 + sim_core::tide_height(feed.view.minute) as f32;
        // A swimmer's feet leave the bottom: the water carries them.
        let y = if matches!(t.end, Some(End::Saved(_, Depth::Swam))) {
            floor.max(water - 1.25)
        } else {
            floor
        };
        let heading = f64::from(toward.z).atan2(f64::from(toward.x));
        Some((Vec3::new(at.x, y, at.z), Some(heading), true))
    })
}

/// Where someone with a thing set down on the strand spends their hour:
/// the swimmer out in the water off their clothes, the one at the pools
/// ankle-deep at the edge, the comber walking the wrack, the watcher sat
/// well up the sand. Each keeps their back to what they put down.
pub fn standing(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let now = feed.view.visual_time();
    let t = feed
        .view
        .tidelines
        .iter()
        .rev()
        .find(|t| t.who == i && now >= t.at as f64 && now < t.until as f64)?;
    if feed.view.poses.get(i).is_none_or(|a| a.room != t.room) {
        return None;
    }
    let s = strand(feed, t)?;
    let water = SEA_LEVEL + sim_core::tide_height(feed.view.minute);
    let edge = Strand::out_at(water);
    let set = Strand::out_at(SEA_LEVEL + f64::from(t.level));
    let turn = f64::from(t.serial) * 2.4;
    let sea = f64::from(s.seaward[1] as f32).atan2(f64::from(s.seaward[0] as f32));
    let along_shore = sea + std::f64::consts::FRAC_PI_2;
    let (out, along, heading, walking, afloat) = match t.what {
        What::Clothes => {
            // Up and down off the beach, chest deep, the feet off the bottom.
            let sway = (now * 0.9 + turn).sin();
            let way = if (now * 0.9 + turn).cos() >= 0. { along_shore } else { along_shore + std::f64::consts::PI };
            (edge + 9. + 2. * (turn.sin()), f64::from(t.along) + 7. * sway, way, false, true)
        }
        What::Pail => (edge - 0.6, f64::from(t.along) + 3.5 + 1.5 * (now * 0.5 + turn).sin(), sea, false, false),
        What::Basket => (edge - 0.3, f64::from(t.along) - 3., sea, false, false),
        What::Sack => {
            // Along the wrack at the top of the tide, eyes down.
            let line = Strand::out_at(SEA_LEVEL + 0.8) - 1.;
            let phase = now * 0.35 + turn;
            let way = if phase.cos() >= 0. { along_shore } else { along_shore + std::f64::consts::PI };
            (line.max(1.), f64::from(t.along) + 11. * phase.sin(), way, phase.cos().abs() > 0.25, false)
        }
        What::Bag => ((set - 8.).max(1.5), f64::from(t.along) + 1.6, sea, false, false),
    };
    // Whoever has seen their thing go turns to it.
    let seen = t.afloat.is_some_and(|(floated, _)| {
        let minutes = now - floated as f64;
        minutes >= 0. && t.seen.is_some_and(|(_, after)| minutes >= after as f64)
    });
    let [x, z] = s.point(out, along);
    let floor = ground(feed, x, z);
    let y = if afloat { floor.max(water as f32 - 1.25) } else { floor };
    let at = Vec3::new(x as f32, y, z as f32);
    let heading = if seen {
        let to = thing(feed, t, now).map_or(at, |(p, _)| p) - at;
        f64::from(to.z).atan2(f64::from(to.x))
    } else {
        heading
    };
    Some((at, Some(heading), walking && !seen))
}

/// A thing afloat off a strand, until it is in somebody's hands
/// or past anyone's reach.
pub(crate) fn story_subject(frame: &crate::bridge::Frame, event: &sim_core::Event, serial: u32) -> Option<usize> {
    let open = frame.tidelines.iter()
        .any(|t| t.serial == serial && t.afloat.is_some_and(|(_, e)| e == event.id) && t.closed.is_none());
    open.then_some(event.actor)
}

/// What the story camera says while it is under way.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let now = feed.view.visual_time();
    let d = &feed.data;
    let first = |i: usize| d.people[i].name.split(' ').next().unwrap_or("Someone").to_string();
    feed.view.tidelines.iter().filter(|t| t.who == i).find_map(|t| {
        let (floated, _) = t.afloat?;
        let minutes = now - floated as f64;
        if minutes < 0. || minutes > t.over as f64 + 1.5 {
            return None;
        }
        let noun = t.what.noun();
        let owner = first(t.who);
        let goes = if t.what == What::Clothes { "are" } else { "is" };
        Some(match wading(t) {
            Some((who, start, hold, _)) if minutes >= start && minutes < hold => {
                if who == t.who {
                    format!("{owner} goes in after the {noun}")
                } else {
                    format!("{} goes in after {owner}'s {noun}", first(who))
                }
            }
            Some((who, _, hold, _)) if minutes >= hold => match t.end {
                Some(End::Saved(..)) if who == t.who => format!("{owner} has the {noun}"),
                Some(End::Saved(..)) => format!("{} has {owner}'s {noun}", first(who)),
                _ => format!("{owner}'s {noun} {goes} out of reach"),
            },
            _ => format!("{owner}'s {noun} {goes} afloat"),
        })
    })
}

fn build(
    what: What,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    serial: u32,
) {
    let mut paint = |rgb: u32, rough: f32, metal: f32| {
        materials.add(StandardMaterial {
            base_color: crate::scene::color(rgb),
            perceptual_roughness: rough,
            metallic: metal,
            ..default()
        })
    };
    let mut parts: Vec<(Mesh, Handle<StandardMaterial>, Transform)> = vec![];
    match what {
        What::Pail => {
            // A galvanised pail, wider at the lip, with its bail stood up.
            let zinc = paint(0x9aa4a6, 0.45, 0.6);
            let dark = paint(0x2f3a3c, 0.8, 0.);
            parts.push((
                ConicalFrustum { radius_top: 0.17, radius_bottom: 0.12, height: 0.3 }.into(),
                zinc.clone(),
                Transform::from_xyz(0., 0.15, 0.),
            ));
            parts.push((Cylinder::new(0.155, 0.02).into(), dark, Transform::from_xyz(0., 0.285, 0.)));
            parts.push((
                Torus { minor_radius: 0.012, major_radius: 0.17 }.into(),
                zinc,
                Transform::from_xyz(0., 0.3, 0.).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 * 0.82)),
            ));
        }
        What::Sack => {
            // A tied sack slumped on its side, the neck sticking up.
            let jute = paint(0xa58a5c, 0.95, 0.);
            let tie = paint(0x5b4632, 0.9, 0.);
            parts.push((
                Sphere::new(0.2).into(),
                jute.clone(),
                Transform::from_xyz(0., 0.15, 0.).with_scale(Vec3::new(1.25, 0.8, 1.)),
            ));
            parts.push((
                ConicalFrustum { radius_top: 0.07, radius_bottom: 0.04, height: 0.14 }.into(),
                jute,
                Transform::from_xyz(0.16, 0.32, 0.).with_rotation(Quat::from_rotation_z(-0.5)),
            ));
            parts.push((
                Torus { minor_radius: 0.014, major_radius: 0.045 }.into(),
                tie,
                Transform::from_xyz(0.13, 0.27, 0.).with_rotation(Quat::from_rotation_z(-0.5)),
            ));
        }
        What::Basket => {
            // A lidded creel, squarish, with a strap over the top.
            let cane = paint(0x8a6a3d, 0.9, 0.);
            let strap = paint(0x3f2f24, 0.8, 0.);
            parts.push((Cuboid::new(0.36, 0.22, 0.24).into(), cane.clone(), Transform::from_xyz(0., 0.11, 0.)));
            parts.push((Cuboid::new(0.39, 0.035, 0.27).into(), strap.clone(), Transform::from_xyz(0., 0.235, 0.)));
            parts.push((
                Torus { minor_radius: 0.014, major_radius: 0.15 }.into(),
                strap,
                Transform::from_xyz(0., 0.25, 0.).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            ));
            let _ = cane;
        }
        What::Clothes => {
            // Folded things in a heap, and a pair of boots stood beside it.
            for (k, rgb) in [0x7a4b3a_u32, 0x4f6b77, 0xd8cfb8].into_iter().enumerate() {
                let k = k as f32;
                parts.push((
                    Cuboid::new(0.36 - 0.04 * k, 0.06, 0.28 - 0.03 * k).into(),
                    paint(rgb, 0.95, 0.),
                    Transform::from_xyz(0.01 * k, 0.03 + 0.062 * k, 0.).with_rotation(Quat::from_rotation_y(0.12 * k)),
                ));
            }
            let hide = paint(0x33291f, 0.7, 0.);
            for side in [-1., 1.] {
                parts.push((Cuboid::new(0.1, 0.26, 0.11).into(), hide.clone(), Transform::from_xyz(0.3, 0.13, 0.07 * side)));
                parts.push((Cuboid::new(0.2, 0.08, 0.11).into(), hide.clone(), Transform::from_xyz(0.35, 0.04, 0.07 * side)));
            }
        }
        What::Bag => {
            // A canvas shoulder bag with its flap down, and the flask out.
            let canvas = paint(0x6f7450, 0.95, 0.);
            let flap = paint(0x596040, 0.95, 0.);
            let steel = paint(0xb9bfc2, 0.35, 0.8);
            parts.push((Cuboid::new(0.36, 0.26, 0.14).into(), canvas, Transform::from_xyz(0., 0.13, 0.)));
            parts.push((Cuboid::new(0.38, 0.14, 0.16).into(), flap.clone(), Transform::from_xyz(0., 0.2, 0.)));
            parts.push((
                Torus { minor_radius: 0.012, major_radius: 0.2 }.into(),
                flap,
                Transform::from_xyz(0., 0.24, 0.).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            ));
            parts.push((Cylinder::new(0.045, 0.24).into(), steel, Transform::from_xyz(0.28, 0.12, 0.05)));
        }
    }
    commands
        .spawn((Thing(serial), Transform::default(), Visibility::Hidden))
        .with_children(|at| {
            for (mesh, material, place) in parts {
                at.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), place));
            }
        });
}

/// Draw every thing the island has set down on a strand where it is now.
pub fn show(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut things: Query<(Entity, &Thing, &mut Transform, &mut Visibility)>,
) {
    let now = feed.view.visual_time();
    let records = &feed.view.tidelines;
    let mut drawn = vec![];
    for (entity, thing_of, mut place, mut seen) in &mut things {
        let Some(t) = records.iter().find(|t| t.serial == thing_of.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        drawn.push(t.serial);
        match thing(&feed, t, now).filter(|_| feed.view.speed <= 20) {
            Some((at, tilt)) => {
                *seen = Visibility::Visible;
                // Each lies a little differently, as it was put down.
                let turn = t.serial as f32 * 1.7;
                *place = Transform {
                    translation: at,
                    rotation: Quat::from_rotation_y(turn) * Quat::from_rotation_z(tilt),
                    scale: Vec3::splat(SIZE),
                };
            }
            None => *seen = Visibility::Hidden,
        }
    }
    for t in records.iter().filter(|t| !drawn.contains(&t.serial)) {
        if strand(&feed, t).is_some() {
            build(t.what, &mut commands, &mut meshes, &mut materials, t.serial);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wader_sets_off_a_minute_before_they_have_it() {
        let t = SetDown {
            serial: 0,
            who: 1,
            room: 0,
            what: What::Pail,
            at: 100,
            until: 160,
            level: 0.1,
            along: 0.,
            afloat: Some((120, 1)),
            drift: [1.5, 0.5],
            seen: Some((2, 2)),
            over: 3,
            end: Some(End::Saved(2, Depth::Knees)),
            closed: None,
            found: None,
            returned: None,
        };
        assert_eq!(wading(&t), Some((2, 2., 3., 4.)));
        let unseen = SetDown { end: Some(End::Unseen), seen: None, ..t };
        assert_eq!(wading(&unseen), None);
    }
}
