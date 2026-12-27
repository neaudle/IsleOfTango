//! A meal eaten on your feet.
//!
//! The island gives a chair to whoever it has one for. At the lunch rush
//! it has far fewer chairs than eaters, and the rest have their meal where
//! there is room to stand. Those people used to be drawn as if the chair
//! were there: sunk to sitting height with their knees up, bent over
//! nothing, hands empty.
//!
//! Here they stand, and they eat. The bowl is in the left hand at the
//! chest and the spoon in the right: down into the bowl, up to the mouth
//! with the head coming to meet it, a moment to chew. Every few mouthfuls
//! the spoon stays in the bowl and they look round at the room. A hot
//! bowl is blown on first. The last of it is drunk from the rim with both
//! hands, the bowl comes down and the mouth is wiped on the back of a paw.
//! Each resident keeps their own pace, so a room of them is never in step.
//!
//! Nothing here is stored or decided: who is eating, where and for how
//! long is the island's (`Act::Eat` with no seat), and this only says what
//! that looks like.
use crate::bridge::*;
use crate::labour::{self, Acted};
use bevy::prelude::*;
use sim_core::Act;
use std::collections::HashMap;

/// Seconds one spoonful takes at an ordinary pace.
const SPOONFUL: f64 = 3.4;
/// Every so many spoonfuls one is skipped to look about.
const LOOK_EVERY: u64 = 5;
/// The first part of the meal, when the bowl is too hot to hurry.
const HOT: f32 = 0.14;
/// From here the bowl is lifted and drunk from, and from here it is done.
const DRINK: f32 = 0.86;
const DONE: f32 = 0.955;

/// Places in arm lengths from the point between the shoulders: x toward
/// the right hand, y up, z forward (`labour`).
const BOWL: Vec3 = Vec3::new(-0.13, -0.5, 0.4);
const OVER_BOWL: Vec3 = Vec3::new(0.1, -0.36, 0.42);
const IN_BOWL: Vec3 = Vec3::new(0.06, -0.44, 0.41);
const AT_MOUTH: Vec3 = Vec3::new(0.11, 0.23, 0.4);
/// The bowl at the lips, and the right hand under its far side.
const BOWL_UP: Vec3 = Vec3::new(-0.09, 0.12, 0.4);
const UNDER_BOWL: Vec3 = Vec3::new(0.09, 0.08, 0.42);
/// The empty bowl let down, and the back of a paw across the mouth.
const BOWL_DOWN: Vec3 = Vec3::new(-0.2, -0.66, 0.3);
const WIPE: Vec3 = Vec3::new(0.02, 0.22, 0.38);

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Whether this resident is having a meal with nowhere to sit: on their
/// feet in a shop, a workroom or the lane, not at a table, a bench, a
/// camp fire or a desk.
pub fn on(feed: &Feed, i: usize) -> bool {
    let d = &feed.data;
    let Some(a) = feed.view.poses.get(i) else { return false };
    a.act == Act::Eat
        && d.people[i].machine.is_none()
        && a.voyage.is_none()
        && a.hall_chair.is_none()
        && !a.stove_rest
        && !a.roped
        && !crate::activity::at_table(d, a)
        && crate::camp::posture(feed, i).is_none()
        && !crate::school::seated(feed, i)
        && !crate::icon_places::seated(feed, i)
        && !crate::yard::seated(feed, i)
        && !crate::nook::seated(feed, i)
        && crate::occupancy::wash_house_seat(d, a).is_none()
        && crate::activity::seat(feed, i).is_none()
}

/// Where the two hands, the back and the bowl are at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub left: Vec3,
    pub right: Vec3,
    /// The back bent forward and the body turned, radians.
    pub stoop: f32,
    pub twist: f32,
    /// How far the bowl is tipped toward the mouth, radians.
    pub tip: f32,
    /// Whether the spoon is out (it is in the bowl while drinking).
    pub spoon: bool,
}

/// Each resident's own pace at table.
fn pace(id: usize) -> f64 {
    0.8 + ((id * 53 + 7) % 31) as f64 / 31. * 0.45
}

/// The meal at `now` real seconds, `through` of the way from its first
/// minute to its last, for resident `id`.
pub fn moment(id: usize, now: f64, through: f32) -> Moment {
    // A hot bowl is eaten slowly.
    let hot = 1. - ss(HOT * 0.6, HOT, through);
    let beats = now * pace(id) / (SPOONFUL * (1. + 0.4 * hot as f64)) + id as f64 * 0.41;
    let (mut t, mut n) = (beats.fract() as f32, beats as u64);
    let posed = PHASE.load(std::sync::atomic::Ordering::Relaxed);
    if posed > 0 {
        // A rehearsal's own moment of one spoonful.
        (t, n) = ((posed - 1) as f32 / 1000., 1 + id as u64 * (LOOK_EVERY - 1));
    }
    // A slow shift of weight from foot to foot.
    let sway = 0.035 * (now as f32 * 0.31 + id as f32 * 1.7).sin();
    let mut m = if (n + id as u64) % LOOK_EVERY == 0 {
        // Spoon left in the bowl, a look round the room: one way this
        // time, the other the next.
        let side = if (n / LOOK_EVERY + id as u64) % 2 == 0 { 1. } else { -1. };
        let turn = ss(0.08, 0.35, t) * (1. - ss(0.7, 0.95, t));
        let rest = ss(0., 0.1, t) * (1. - ss(0.9, 1., t));
        Moment { left: BOWL, right: OVER_BOWL.lerp(IN_BOWL, rest), stoop: 0.03 - 0.01 * rest, twist: sway + 0.42 * side * turn, tip: 0., spoon: true }
    } else {
        // Down into the bowl, up to the mouth, held there, back.
        let dip = ss(0., 0.14, t) * (1. - ss(0.16, 0.26, t));
        let up = ss(0.2, 0.46, t) * (1. - ss(0.62 + 0.1 * hot, 0.84 + 0.1 * hot, t));
        // Blowing on it: the spoon stops short and trembles.
        let blow = hot * ss(0.4, 0.5, t) * (1. - ss(0.62, 0.7, t));
        let lift = up * (1. - 0.22 * blow);
        let right = OVER_BOWL.lerp(IN_BOWL, dip).lerp(AT_MOUTH, lift) + Vec3::Y * 0.008 * blow * (now as f32 * 23.).sin();
        // The head goes to the spoon as much as the spoon to the head,
        // and the bowl comes up a little under it to catch the drips.
        Moment { left: BOWL + Vec3::new(0.02, 0.07, -0.02) * up, right, stoop: 0.03 + 0.11 * up, twist: sway, tip: 0., spoon: true }
    };
    let drink = ss(DRINK, DRINK + 0.025, through) * (1. - ss(DONE - 0.02, DONE, through));
    if drink > 0. {
        // Both hands, the rim to the mouth and the head going back with it.
        let back = ss(DRINK + 0.02, DONE - 0.03, through);
        m = Moment {
            left: m.left.lerp(BOWL_UP, drink),
            right: m.right.lerp(UNDER_BOWL, drink),
            stoop: m.stoop * (1. - drink) - 0.1 * back * drink,
            twist: m.twist * (1. - drink),
            tip: (0.35 + 0.6 * back) * drink,
            spoon: drink < 0.3,
        };
    }
    let done = ss(DONE, DONE + 0.012, through);
    if done > 0. {
        // Finished: the bowl let down and one wipe across the mouth.
        let wipe = ss(DONE + 0.004, DONE + 0.014, through) * (1. - ss(DONE + 0.024, DONE + 0.036, through));
        let across = Vec3::X * 0.1 * (ss(DONE + 0.01, DONE + 0.028, through) - 0.5);
        m = Moment {
            left: m.left.lerp(BOWL_DOWN, done),
            right: m.right.lerp(Vec3::new(0.36, -0.9, 0.04), done).lerp(WIPE + across, wipe),
            stoop: m.stoop * (1. - done),
            twist: m.twist * (1. - done) + sway * done,
            tip: 0.,
            spoon: false,
        };
    }
    m
}

/// A rehearsal's own moment of the meal, in thousandths; zero for none.
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

static PHASE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Show every such meal this far through (`rehearse`); a second figure
/// after the point picks the moment of the spoonful, so `0.5035` is
/// halfway through the bowl with the spoon 35 hundredths through its trip.
pub fn hold(through: f32) {
    let whole = (through.clamp(0.001, 1.) * 100.).floor();
    let rest = through * 100. - whole;
    HELD.store((whole * 10.) as u32, std::sync::atomic::Ordering::Relaxed);
    if rest > 0.005 {
        PHASE.store((rest * 1000.) as u32 + 1, std::sync::atomic::Ordering::Relaxed);
    }
}

fn through(feed: &Feed, a: &Pose) -> f32 {
    let held = HELD.load(std::sync::atomic::Ordering::Relaxed);
    if held > 0 {
        return held as f32 / 1000.;
    }
    ((feed.view.visual_time() - a.start as f64) / (a.end.saturating_sub(a.start)).max(1) as f64).clamp(0., 1.) as f32
}

fn now(feed: &Feed, i: usize) -> Option<Moment> {
    on(feed, i).then(|| moment(i, crate::tempo::seconds(), through(feed, &feed.view.poses[i])))
}

/// The body for `labour`: both arms solved to the bowl and the spoon. The
/// dragons keep the body of their own making and are only stood up.
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    let person = &feed.data.people[i];
    if crate::tumble::busy(feed, i) || crate::figure::resident_kind(&feed.data, person) == crate::figure::FigureKind::Dragon {
        return None;
    }
    let m = now(feed, i)?;
    Some(labour::posed(m.stoop, m.twist, m.left, m.right))
}

/// One eater's bowl and spoon.
#[derive(Component)]
pub struct Bowl(usize);
#[derive(Component)]
pub struct Spoon(usize);

const ENAMEL: [u32; 4] = [0xe9e2cf, 0x9fb6b0, 0xd9b36a, 0xc9cfd6];
const RIM: u32 = 0x2f4a43;
const STEW: [u32; 3] = [0xb7793f, 0xc9a25c, 0x8f6a3c];
const STEEL: u32 = 0xb9c0c4;
/// A bowl is an islander's portion: this wide across the rim, this deep.
const WIDE: f32 = 0.2;
const DEEP: f32 = 0.085;
/// The spoon from the hand to the end of its bowl.
const SPOON: f32 = 0.23;

fn paint(materials: &mut Assets<StandardMaterial>, c: u32, rough: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: crate::scene::color(c), perceptual_roughness: rough, ..default() })
}

/// Put a bowl in the left hand and a spoon in the right of everyone eating
/// on their feet, and take them away when the meal is over.
pub fn serve(
    mut commands: Commands,
    feed: Res<Feed>,
    mut bowls: Query<(Entity, &Bowl, &mut Transform, &mut Visibility), Without<Spoon>>,
    mut spoons: Query<(Entity, &Spoon, &mut Transform, &mut Visibility), Without<Bowl>>,
    right: Query<(&crate::activity::Grip, &GlobalTransform)>,
    left: Query<(&crate::household_goods::LeftHouseholdGrip, &GlobalTransform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut stock: Local<Option<(Handle<Mesh>, Handle<Mesh>, Handle<Mesh>)>>,
) {
    let mut eating: HashMap<usize, Moment> = HashMap::new();
    for i in 0..feed.view.poses.len() {
        if body(&feed, i).is_some()
            && let Some(m) = now(&feed, i)
        {
            eating.insert(i, m);
        }
    }
    if eating.is_empty() && bowls.is_empty() {
        return;
    }
    let hand = |i: usize| {
        let l = left.iter().find(|(g, _)| g.0 == i)?.1.translation();
        let r = right.iter().find(|(g, _)| g.0 == i)?.1.translation();
        Some((l, r))
    };
    let mut drawn = std::collections::HashSet::new();
    for (entity, Bowl(i), mut tr, mut vis) in &mut bowls {
        let (Some(m), Some((l, r))) = (eating.get(i), hand(*i)) else {
            if eating.contains_key(i) {
                drawn.insert(*i);
                vis.set_if_neq(Visibility::Hidden);
            } else {
                commands.entity(entity).despawn();
            }
            continue;
        };
        drawn.insert(*i);
        vis.set_if_neq(Visibility::Visible);
        // The body faces square across the line between its two hands; the
        // bowl tips toward it about that line.
        let across = Vec3::new(r.x - l.x, 0., r.z - l.z).normalize_or(Vec3::X);
        tr.translation = l + Vec3::Y * (DEEP * 0.5 + 0.015);
        tr.rotation = Quat::from_axis_angle(across, -m.tip);
    }
    for (entity, Spoon(i), mut tr, mut vis) in &mut spoons {
        let (Some(m), Some((l, r))) = (eating.get(i), hand(*i)) else {
            if !eating.contains_key(i) {
                commands.entity(entity).despawn();
            } else {
                vis.set_if_neq(Visibility::Hidden);
            }
            continue;
        };
        vis.set_if_neq(if m.spoon { Visibility::Visible } else { Visibility::Hidden });
        // The spoon lies from the hand toward the middle of the body, its
        // bowl a little lower than the fingers.
        let inward = Vec3::new(l.x - r.x, 0., l.z - r.z).normalize_or(Vec3::NEG_X);
        // Level once it is lifted, so nothing runs off it.
        let dip = 0.22 * (1. - ss(0.04, 0.22, r.y - l.y));
        let along = (inward - Vec3::Y * dip).normalize();
        tr.translation = r + along * SPOON * 0.36;
        tr.rotation = Quat::from_rotation_arc(Vec3::X, along);
    }
    for (&i, _) in eating.iter().filter(|(i, _)| !drawn.contains(*i)) {
        let (disc, cube, ball) = stock.get_or_insert_with(|| (meshes.add(Cylinder::new(0.5, 1.)), meshes.add(Cuboid::new(1., 1., 1.)), meshes.add(Sphere::new(0.5)))).clone();
        let enamel = paint(&mut materials, ENAMEL[i % ENAMEL.len()], 0.35);
        let rim = paint(&mut materials, RIM, 0.4);
        let stew = paint(&mut materials, STEW[i % STEW.len()], 0.8);
        let steel = paint(&mut materials, STEEL, 0.3);
        commands.spawn((Bowl(i), Transform::default(), Visibility::Hidden)).with_children(|c| {
            // A foot, a belly, a dark rim and what is in it.
            for (paint, y, wide, high) in [
                (enamel.clone(), -DEEP * 0.42, WIDE * 0.5, DEEP * 0.16),
                (enamel.clone(), -DEEP * 0.14, WIDE * 0.82, DEEP * 0.44),
                (enamel, DEEP * 0.24, WIDE, DEEP * 0.4),
                (rim, DEEP * 0.46, WIDE * 1.03, DEEP * 0.07),
                (stew, DEEP * 0.47, WIDE * 0.9, DEEP * 0.08),
            ] {
                c.spawn((Mesh3d(disc.clone()), MeshMaterial3d(paint), Transform::from_xyz(0., y, 0.).with_scale(Vec3::new(wide, high, wide))));
            }
        });
        commands.spawn((Spoon(i), Transform::default(), Visibility::Hidden)).with_children(|c| {
            c.spawn((Mesh3d(cube), MeshMaterial3d(steel.clone()), Transform::from_xyz(-0.02, 0., 0.).with_scale(Vec3::new(SPOON - 0.05, 0.012, 0.02))));
            c.spawn((Mesh3d(ball), MeshMaterial3d(steel), Transform::from_xyz(SPOON * 0.5 - 0.02, 0., 0.).with_scale(Vec3::new(0.075, 0.022, 0.052))));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spoon_goes_from_the_bowl_to_the_mouth_and_back() {
        // Mid-meal, over one resident's spoonfuls: the hand is in the bowl
        // at some moment, at the mouth at another, and never jumps.
        let (mut low, mut high, mut last): (f32, f32, Option<Vec3>) = (9., -9., None);
        for k in 0..3000 {
            let m = moment(7, k as f64 * 0.01, 0.5);
            low = low.min(m.right.y);
            high = high.max(m.right.y);
            if let Some(was) = last {
                assert!(was.distance(m.right) < 0.05, "hand jumped at {k}: {was} to {}", m.right);
            }
            last = Some(m.right);
            assert!(m.spoon && m.tip == 0.);
            // The bowl stays at the chest.
            assert!(m.left.distance(BOWL) < 0.09);
        }
        assert!(low < IN_BOWL.y + 0.02, "never reached the bowl: {low}");
        assert!(high > AT_MOUTH.y - 0.02, "never reached the mouth: {high}");
    }

    #[test]
    fn a_room_of_eaters_is_not_in_step() {
        let at = |id| moment(id, 100., 0.5).right.y;
        let heights: Vec<f32> = (0..12).map(at).collect();
        let spread = heights.iter().cloned().fold(f32::MIN, f32::max) - heights.iter().cloned().fold(f32::MAX, f32::min);
        assert!(spread > 0.3, "{heights:?}");
    }

    #[test]
    fn the_last_of_it_is_drunk_and_the_bowl_comes_down() {
        let drinking = moment(3, 50., 0.92);
        assert!(drinking.tip > 0.5 && !drinking.spoon);
        assert!(drinking.left.y > -0.1, "the bowl is at the mouth: {}", drinking.left);
        let done = moment(3, 50., 0.995);
        assert!(done.tip == 0. && !done.spoon);
        assert!(done.left.distance(BOWL_DOWN) < 0.01);
        // A hot bowl is eaten more slowly than a cooled one.
        let spoonfuls = |through: f32| {
            (1..4000).filter(|&k| {
                let (a, b) = (moment(4, (k - 1) as f64 * 0.02, through).right.y, moment(4, k as f64 * 0.02, through).right.y);
                a < -0.1 && b >= -0.1
            }).count()
        };
        assert!(spoonfuls(0.02) < spoonfuls(0.5));
    }
}
