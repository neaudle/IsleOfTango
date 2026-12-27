//! Whether the lens can actually see who it is filming. A close shot stands
//! ten metres back at eye level in a village, so a house, a cupboard, a rise
//! in the ground or the corner someone has just walked round can fill the
//! picture instead of them. `clear` answers for one line of sight; `Guard`
//! watches a held shot and comes round to a clear side when its subject is
//! lost or has started doing something else.
use super::lens::{self, Framing};
use crate::{
    View,
    bridge::Feed,
    location,
    scene::{OVERHEAD_FOV, center, facing, overhead_distance},
};
use bevy::prelude::*;

/// How high a closed ground-floor room stands as something to see past.
const WALL: f32 = 3.2;

/// Where a framing puts the eye.
pub(crate) fn eye(aim: Vec3, span: f32, yaw: f32, tilt: f32) -> Vec3 {
    let back = Quat::from_rotation_y(yaw) * Vec3::new(0., tilt.sin(), tilt.cos());
    aim + back * overhead_distance(span, OVERHEAD_FOV)
}

/// The point on someone a shot has to show: their face.
pub(crate) fn head(feed: &Feed, who: usize) -> Vec3 {
    let tall = feed.data.people[who].machine.is_some();
    location(feed, who) + Vec3::Y * if tall { 4.2 } else { 1.15 }
}

fn inside(p: Vec3, half: Vec2, height: f32) -> bool {
    p.x.abs() < half.x && p.z.abs() < half.y && (0.0..height).contains(&p.y)
}

/// Does the segment pass through the box (local frame, `half` each way in x
/// and z, `0..height` in y)? An end inside the box does not count: someone
/// leaning on a wall or sitting on a settle is not behind it.
fn through(a: Vec3, b: Vec3, half: Vec2, height: f32) -> bool {
    if inside(a, half, height) || inside(b, half, height) {
        return false;
    }
    let d = b - a;
    let (mut t0, mut t1) = (0_f32, 1_f32);
    for (p, d, lo, hi) in [(a.x, d.x, -half.x, half.x), (a.y, d.y, 0., height), (a.z, d.z, -half.y, half.y)] {
        if d.abs() < 1e-6 {
            if p < lo || p > hi {
                return false;
            }
            continue;
        }
        let (near, far) = ((lo - p) / d, (hi - p) / d);
        t0 = t0.max(near.min(far));
        t1 = t1.min(near.max(far));
    }
    t0 <= t1
}

type Solids = std::sync::Arc<Vec<(Vec2, Vec2, f32)>>;

/// The furniture of a room that is tall enough to hide a face, as centre,
/// half size and height in the room's frame. Laid out once per room.
fn furniture(d: &sim_core::Content, room: usize) -> Solids {
    use std::{cell::RefCell, collections::HashMap};
    thread_local!(static SEEN: RefCell<HashMap<(usize, usize), Solids>> = RefCell::default());
    // More than one island can be loaded in a test run; key by its size too.
    let key = (d.rooms.len(), room);
    SEEN.with_borrow_mut(|seen| {
        seen.entry(key)
            .or_insert_with(|| {
                Solids::new(
                    crate::furniture::solids(d, room)
                        .into_iter()
                        .filter(|(_, top)| *top > 0.95)
                        .map(|(foot, top)| (foot.center(), foot.half_size(), top))
                        .collect(),
                )
            })
            .clone()
    })
}

/// Can `eye` see `target`, a point on someone in `room`? Closed buildings,
/// tall furniture in the room and the ground are in the way; the walls of
/// the subject's own building are not, since the cutaway opens them toward
/// the lens.
pub(crate) fn clear(feed: &Feed, room: usize, eye: Vec3, target: Vec3) -> bool {
    let d = &feed.data;
    let own = &d.rooms[room];
    let indoors = !own.outdoor && own.building != "outside";
    let reach = eye.distance(target);
    for (j, r) in d.rooms.iter().enumerate() {
        if j == room || r.outdoor || r.building == "outside" || r.z != 0. || r.town != own.town {
            continue;
        }
        if indoors && r.building == own.building {
            continue;
        }
        let middle = center(r);
        let half = Vec2::new(r.width as f32, r.depth as f32) / 2.;
        if middle.distance(target) > reach + half.length() + 1. {
            continue;
        }
        let turn = facing(d, j).inverse();
        let (a, b) = (turn * (eye - middle), turn * (target - middle));
        // Someone passing through a doorway is inside walls that are shut.
        if inside(b, half - Vec2::splat(0.4), WALL) || through(a, b, half, WALL) {
            return false;
        }
    }
    if indoors {
        let middle = center(own);
        let turn = facing(d, room).inverse();
        let (a, b) = (turn * (eye - middle), turn * (target - middle));
        for &(at, half, top) in furniture(d, room).iter() {
            let at = Vec3::new(at.x, 0., at.y);
            if through(a - at, b - at, half, top) {
                return false;
            }
        }
    }
    let ground = crate::free_camera::floor(feed);
    (1..16).all(|step| {
        let at = eye.lerp(target, step as f32 / 17.);
        ground(at.x, at.z) + 0.15 < at.y
    })
}

/// How many of the faces in a shot its eye cannot see.
pub(crate) fn lost(feed: &Feed, room: usize, cast: &[usize], eye: Vec3) -> usize {
    cast.iter().filter(|&&i| !clear(feed, room, eye, head(feed, i))).count()
}

/// What a shot was chosen for. When it changes, the shot is out of date.
type Action = (usize, sim_core::Act, bool, Option<usize>);

/// Watches a held close shot. The angle of a film shot is chosen at the cut
/// and then only travels with its subject, who may walk behind a house, sit
/// down behind a cupboard or go indoors and start something else.
#[derive(Default)]
pub(super) struct Guard {
    /// The angle last seen, to tell when someone else moved the lens.
    seen: Option<(f32, f32)>,
    quiet_until: f64,
    next: f64,
    lost_since: Option<f64>,
    /// What the subject was doing when the angle was last chosen, and since
    /// when they have been doing something else.
    action: Option<Action>,
    changed_since: Option<f64>,
}

/// Wall seconds a face may be out of sight before the lens moves: long
/// enough to let someone pass behind a post or a corner and come out again.
const PATIENCE: f64 = 0.7;
/// How long a new angle is left alone, whoever chose it.
const SETTLE: f64 = 2.5;
/// How long the lens stays where the player put it by hand.
const PLAYERS: f64 = 12.;

impl Guard {
    /// `who` is the resident a close shot is on, if there is one; `film`
    /// says the director chose the angle (rather than the player's follow).
    pub(super) fn watch(&mut self, now: f64, feed: &Feed, view: &mut View, who: Option<usize>, film: bool, beat: u8) {
        let angle = (view.yaw, view.tilt);
        let Some(who) = who.filter(|_| view.zoom <= 14.) else {
            *self = default();
            return;
        };
        let pose = &feed.view.poses[who];
        let room = pose.room;
        let company = lens::company(feed, who);
        let moving = crate::sample_pose(feed, who).2 || pose.act == sim_core::Act::Travel;
        let action: Action = (room, pose.act, moving, company);
        if self.seen != Some(angle) {
            // A cut, or the player's hand on the lens. The player's choice
            // is theirs to keep for a good while.
            let first = self.seen.is_none();
            self.seen = Some(angle);
            self.quiet_until = now + if film || first { SETTLE } else { PLAYERS };
            self.lost_since = None;
            self.changed_since = None;
            self.action = Some(action);
            return;
        }
        if now < self.quiet_until || now < self.next {
            return;
        }
        self.next = now + 0.25;
        let mut cast = vec![who];
        cast.extend(company);
        // The director cuts its own shots on a change of action. A follow
        // has nobody to do that: the angle picked for someone walking home
        // is still up an hour later when they are at the stove.
        if !film && self.action != Some(action) {
            self.changed_since.get_or_insert(now);
        } else {
            self.changed_since = None;
        }
        let at = eye(view.aim, view.zoom, view.yaw, view.tilt);
        let hidden = lost(feed, room, &cast, at) > 0;
        if hidden {
            self.lost_since.get_or_insert(now);
        } else {
            self.lost_since = None;
        }
        // Let the new action begin, or the face come out again, first.
        let due = |since: Option<f64>, wait: f64| since.is_some_and(|since| now - since >= wait);
        if !due(self.lost_since, PATIENCE) && !due(self.changed_since, 0.5) {
            return;
        }
        self.lost_since = None;
        self.changed_since = None;
        self.action = Some(action);
        self.quiet_until = now + SETTLE;
        // Come round to wherever the lens would stand if the shot were
        // chosen now, unless that is no better than this.
        let shot: Framing = lens::person(feed, who, beat);
        if !shot.yaw.is_finite() {
            return;
        }
        let there = eye(view.aim, view.zoom, shot.yaw, shot.tilt);
        if hidden && lost(feed, room, &cast, there) > 0 {
            return;
        }
        view.yaw = shot.yaw;
        view.tilt = shot.tilt;
        view.clearance = default();
        self.seen = Some((view.yaw, view.tilt));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_is_in_the_way_only_between_the_ends() {
        let half = Vec2::new(2., 3.);
        // Straight through, over the top, beside it, and from against the wall.
        assert!(through(Vec3::new(-5., 1., 0.), Vec3::new(5., 1., 0.), half, 3.));
        assert!(!through(Vec3::new(-5., 4., 0.), Vec3::new(5., 3.5, 0.), half, 3.));
        assert!(!through(Vec3::new(-5., 1., 4.), Vec3::new(5., 1., 4.), half, 3.));
        assert!(!through(Vec3::new(-5., 1., 0.), Vec3::new(-1.9, 1., 0.), half, 3.));
        // A lens high enough looks down over the eaves at someone beyond.
        assert!(!through(Vec3::new(-9., 9., 0.), Vec3::new(6., 1.3, 0.), half, 3.));
        assert!(through(Vec3::new(-9., 4., 0.), Vec3::new(6., 1.3, 0.), half, 3.));
    }

    /// Everyone on the island, morning, noon and evening: the shot chosen
    /// for each can see the faces it is of.
    #[test]
    fn chosen_shots_see_their_subjects() {
        let (mut shots, mut hidden, mut raised) = (0, 0, 0);
        let mut turned = 0;
        for minute in [8 * 60 + 10, 12 * 60 + 20, 17 * 60 + 40] {
            let feed = Feed::at(42, 1440 + minute);
            turned += usize::from(a_follow_comes_round(&feed));
            for who in 0..feed.data.people.len() {
                let pose = &feed.view.poses[who];
                if pose.voyage.is_some() || feed.fleet.passenger(who).is_some() {
                    continue;
                }
                for beat in 0..2 {
                    let shot = lens::person(&feed, who, beat);
                    if !shot.yaw.is_finite() {
                        continue;
                    }
                    let mut cast = vec![who];
                    cast.extend(lens::company(&feed, who));
                    shots += 1;
                    let outdoors = feed.data.rooms[pose.room].outdoor;
                    raised += usize::from(shot.tilt > if outdoors { 0.3 } else { 0.45 });
                    let at = eye(shot.aim, shot.span, shot.yaw, shot.tilt);
                    hidden += usize::from(lost(&feed, pose.room, &cast, at) > 0);
                }
            }
        }
        assert!(shots > 100, "only {shots} shots to judge");
        // One in twenty: who is where at these three minutes moves with
        // everything else the island does, and a couple of shots with it.
        assert!(hidden * 20 <= shots, "{hidden} of {shots} shots cannot see who they are of");
        // Some of them had to climb to do it, and that stays the exception.
        assert!(raised * 8 <= shots, "{raised} of {shots} shots look down from above");
        assert!(turned > 0, "nobody could be found hidden from one side and clear from another");
    }

    /// Find someone a follow has lost (the lens left where it was, on the
    /// wrong side of something), and watch the guard: it waits, comes round
    /// to where they show, and leaves an angle the player sets alone.
    fn a_follow_comes_round(feed: &Feed) -> bool {
        for who in 0..feed.data.people.len() {
            let pose = &feed.view.poses[who];
            if pose.voyage.is_some() || feed.fleet.passenger(who).is_some() {
                continue;
            }
            let shot = lens::person(feed, who, 0);
            let mut cast = vec![who];
            cast.extend(lens::company(feed, who));
            let sees = |yaw: f32, tilt: f32| lost(feed, pose.room, &cast, eye(shot.aim, shot.span, yaw, tilt)) == 0;
            if !shot.yaw.is_finite() || !sees(shot.yaw, shot.tilt) {
                continue;
            }
            let Some(wrong) = (1..12).map(|k| shot.yaw + k as f32 * 0.5).find(|&yaw| !sees(yaw, 0.27)) else {
                continue;
            };
            let mut view = View { follow: true, selected: who, ..default() };
            (view.aim, view.zoom, view.yaw, view.tilt) = (shot.aim, shot.span, wrong, 0.27);
            let mut guard = Guard::default();
            let mut at = 0.;
            while at < 3.1 {
                guard.watch(at, feed, &mut view, Some(who), false, 0);
                assert_eq!(view.yaw, wrong, "the lens moved before a face had time to come back");
                at += 0.1;
            }
            while at < 4.5 {
                guard.watch(at, feed, &mut view, Some(who), false, 0);
                at += 0.1;
            }
            assert_eq!((view.yaw, view.tilt), (shot.yaw, shot.tilt), "the lens stayed behind something");
            // The player turns it back: theirs for the next twelve seconds.
            view.yaw = wrong;
            while at < 15. {
                guard.watch(at, feed, &mut view, Some(who), false, 0);
                at += 0.1;
            }
            assert_eq!(view.yaw, wrong, "the lens was taken out of the player's hand");
            return true;
        }
        false
    }
}
