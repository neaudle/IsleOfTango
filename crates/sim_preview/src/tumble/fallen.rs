//! Whoever is on the ground has a jointed body (`rag`), and their figure is
//! drawn from it: trunk, head, thighs, knees, arms and elbows, each turned
//! to where that body's weights are.
use super::rag::{Dims, Posed, Rag};
use super::{State, Store};
use crate::activity::Arm;
use crate::bridge::Feed;
use crate::cast::skin::spine::Spine;
use crate::cast::skin::{Elbow, Knee};
use crate::cast::{Design, Role};
use crate::scene::{Figure, Limb};
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use std::collections::HashMap;

/// The modelled design someone is drawn as, if its joints can be turned.
fn jointed(feed: &Feed, who: usize) -> Option<(&'static Design, f32)> {
    let person = &feed.data.people[who];
    let kind = crate::figure::resident_kind(&feed.data, person);
    crate::cast::design_for(person, kind).filter(|(design, _)| crate::cast::skin::applies(design.key))
}

fn dims(feed: &Feed, who: usize) -> Dims {
    match jointed(feed, who) {
        Some((design, scale)) => Dims::design(design, scale, crate::cast::skin::knee_at(design.key)),
        None => Dims::of(super::build(feed, who).tall),
    }
}

/// One frame for everyone on the ground, after `super::step` has said who
/// is falling, down or getting up.
pub(super) fn step(feed: &Feed, dt: f32) {
    let Ok(mut store) = feed.tumbles.lock() else { return };
    if store.bodies.is_empty() {
        store.rags.clear();
        return;
    }
    let walls = super::walls(feed, &mut store);
    let Store { bodies, rags, .. } = &mut *store;
    rags.retain(|who, _| bodies.contains_key(who));
    for (&who, b) in bodies.iter_mut() {
        if !b.floored() {
            if let Some(rag) = rags.remove(&who) {
                // On their feet again, where getting up left them.
                let spot = rag.stand();
                b.feet = spot.xz();
                b.com = b.feet;
                b.y = spot.y;
                b.yaw = rag.heading();
            }
            continue;
        }
        let rag = rags.entry(who).or_insert_with(|| {
            let (dir, angle) = b.tilt();
            let rate = match b.state {
                State::Falling { rate, .. } => rate,
                _ => 0.,
            };
            let feet = Vec3::new(b.feet.x, b.y, b.feet.y);
            Rag::toppling(dims(feed, who), feet, Vec2::new(b.yaw.sin(), b.yaw.cos()), dir, angle, rate)
        });
        // Nobody starts getting up while they are still rolling.
        if let State::Down { left, .. } = &mut b.state
            && !rag.asleep()
            && rag.age() < 6.
        {
            *left = left.max(0.4);
        }
        let rising = match b.state {
            State::Rising { t, .. } => Some(t),
            _ => None,
        };
        let (y, from) = (b.y, b.feet);
        let floor = |p: Vec3| crate::roadbed::stand(feed, crate::ground_walker(feed, p.with_y(y))).y;
        rag.step(dt.min(0.1), rising, &floor, &|p| super::open_from(feed, &walls, y, from, p));
    }
}

/// Turns the figure of everyone on the ground to their jointed body. Runs
/// after everything else that poses a figure.
pub fn apply(
    feed: Res<Feed>,
    mut roots: Query<
        (&Figure, &mut Transform, Option<&Spine>),
        (Without<Limb>, Without<Knee>, Without<Arm>, Without<Elbow>),
    >,
    mut limbs: Query<(&Limb, &mut Transform), (Without<Figure>, Without<Knee>, Without<Arm>, Without<Elbow>)>,
    mut knees: Query<(&Knee, &mut Transform), (Without<Figure>, Without<Limb>, Without<Arm>, Without<Elbow>)>,
    mut arms: Query<(&Arm, &mut Transform), (Without<Figure>, Without<Limb>, Without<Knee>, Without<Elbow>)>,
    mut elbows: Query<
        (&ChildOf, &mut Transform),
        (With<Elbow>, Without<Figure>, Without<Limb>, Without<Knee>, Without<Arm>),
    >,
    mut joints: Query<
        &mut Transform,
        (Without<Figure>, Without<Limb>, Without<Knee>, Without<Arm>, Without<Elbow>),
    >,
) {
    let lain: HashMap<usize, (Posed, Dims, f32)> = {
        let Ok(store) = feed.tumbles.lock() else { return };
        store.rags.iter().map(|(&who, rag)| (who, (rag.posed(), rag.dims, rag.at().y))).collect()
    };
    if lain.is_empty() {
        return;
    }
    let side = |side: f32| usize::from(side > 0.);
    for (&Figure(who), mut tr, spine) in &mut roots {
        let Some((posed, dims, ground)) = lain.get(&who) else { continue };
        let design = jointed(&feed, who);
        // The middle of the hips in the figure's own space, and how much
        // larger than life the view draws it.
        let (hips, grown) = match design {
            Some((design, scale)) => {
                let hip = design.parts.iter().find(|p| p.role == Role::Leg(1.)).map_or([0., 0.9, 0.], |p| p.pivot);
                (Vec3::new(0., hip[1], hip[2]) * tr.scale.y, tr.scale.y / scale)
            }
            None => (Vec3::Y * dims.leg, 1.),
        };
        let pelvis = posed.pelvis.with_y(ground + (posed.pelvis.y - ground) * grown);
        tr.rotation = posed.trunk;
        tr.translation = pelvis - posed.trunk * hips;
        if design.is_some()
            && let Some(spine) = spine
            && let Ok([mut chest, mut head]) = joints.get_many_mut(spine.joints())
        {
            chest.rotation = Quat::IDENTITY;
            chest.translation = Vec3::ZERO;
            head.rotation = posed.head;
        }
    }
    let hip_x = |who: usize| {
        let (design, _) = jointed(&feed, who)?;
        design.parts.iter().find(|p| p.role == Role::Leg(1.)).map(|p| p.pivot[0])
    };
    for (&Limb(who, s), mut tr) in &mut limbs {
        let (Some((posed, ..)), Some(x)) = (lain.get(&who), hip_x(who)) else { continue };
        let turn = posed.thigh[side(s)];
        tr.rotation = turn;
        tr.translation = Vec3::new(x * s.signum(), crate::cast::LIMB_HIP, 0.) + turn * Vec3::NEG_Y * crate::cast::LIMB_REACH;
    }
    for (&Knee(who, s), mut tr) in &mut knees {
        if let Some((posed, ..)) = lain.get(&who) {
            tr.rotation = Quat::from_rotation_x(posed.knee[side(s)]);
        }
    }
    for (&Arm(who, s), mut tr) in &mut arms {
        let (Some((posed, ..)), Some((design, _))) = (lain.get(&who), jointed(&feed, who)) else { continue };
        // The arm hangs along the design's own line from shoulder to grip.
        let hang = Vec3::from_array(design.hand).normalize_or(Vec3::NEG_Y);
        tr.rotation = posed.arm[side(s)] * Quat::from_rotation_arc(hang, Vec3::NEG_Y);
        tr.scale.y = 1.;
    }
    for (parent, mut tr) in &mut elbows {
        if let Ok((&Arm(who, s), _)) = arms.get(parent.parent())
            && let Some((posed, ..)) = lain.get(&who)
            && jointed(&feed, who).is_some()
        {
            tr.rotation = Quat::from_rotation_x(posed.elbow[side(s)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both halves of a frame, as `tumble::run` does them.
    fn frame(feed: &Feed) {
        crate::tumble::step(feed, 0.02);
        step(feed, 0.02);
    }

    #[test]
    fn someone_floored_lies_where_they_fell_and_gets_up_there() {
        let feed = Feed::at(42, 5060);
        let walls = {
            let mut store = feed.tumbles.lock().unwrap();
            crate::tumble::walls(&feed, &mut store)
        };
        // Someone out of doors with room to fall in.
        let who = (0..feed.data.people.len())
            .filter(|&i| crate::tumble::meetable(&feed, i))
            .find(|&i| {
                let at = crate::base_pose(&feed, i).0;
                let room = &feed.data.rooms[feed.view.poses[i].room];
                (room.outdoor || room.building == "outside")
                    && (0..8).all(|k| crate::tumble::open(&feed, &walls, at.y, at.xz() + Vec2::X * (k as f32 * 0.4)))
            })
            .expect("someone in the open");
        let stood = crate::location(&feed, who);
        crate::tumble::push(&feed, who, Vec3::X * 3.6, stood - Vec3::X * 2.);
        // Two seconds on: over and lying, and not yet getting up.
        for _ in 0..105 {
            frame(&feed);
        }
        // Down: found where they lie, not where their feet were, and the
        // bot is told the length of them.
        assert!(crate::tumble::floored(&feed, who));
        let at = crate::location(&feed, who);
        assert!(at.x > stood.x + 0.4, "{at} {stood}");
        let [feet, middle, head] = crate::tumble::lying(&feed, who).unwrap();
        assert!(feet.distance(head) > 0.5 && middle.distance(at) < 0.2, "{feet} {middle} {head}");
        let lay = {
            let store = feed.tumbles.lock().unwrap();
            let rag = &store.rags[&who];
            assert!(rag.p.iter().all(|p| p.y < 0.6), "all of them is down");
            rag.at()
        };
        // Left alone they get up where they lay, and then walk back.
        let mut up = None;
        for _ in 0..600 {
            frame(&feed);
            if up.is_none() && !crate::tumble::floored(&feed, who) {
                up = Some(crate::location(&feed, who));
                // Their own body is whole again; someone they fell against
                // may still be down.
                assert!(!feed.tumbles.lock().unwrap().rags.contains_key(&who));
            }
        }
        let up = up.expect("they got up");
        assert!(up.distance(lay) < 0.8, "{up} {lay}");
        for _ in 0..900 {
            frame(&feed);
        }
        assert!(!crate::tumble::busy(&feed, who));
        assert_eq!(crate::location(&feed, who), stood);
    }
}
