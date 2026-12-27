//! A backpack stood on the floor beside its owner.
//!
//! Away from home a pack is worn (`keepsakes`). Indoors, once its owner
//! has stopped somewhere (a shop table, a bench at work, a seat in the
//! hall), it comes off and stands by their feet, and it stays where it was
//! put while they move about the room: a hand lent, a blanket folded. It
//! goes back on as they set off. Outdoors it stays on, but for a yard
//! bench (`keepsakes::show`).
//!
//! Nothing here is stored in the island. A pack is only ever in one place:
//! while one stands on the floor, `keepsakes::show` hides the worn one.
use std::f32::consts::PI;

use bevy::prelude::*;
use sim_core::Content;

use crate::{
    Feed,
    keepsakes::{Bag, bag_of},
};

#[derive(Component)]
pub struct SetDown {
    owner: usize,
}

/// Where one resident's pack is between their back and the floor.
#[derive(Clone, Copy, Debug)]
pub struct Rest {
    /// 0 on the back, 1 on the floor.
    down: f32,
    /// The room it was put down in, the spot on that floor and how it is
    /// turned.
    at: Option<(usize, Vec3, f32)>,
    /// When its owner was last seen walking, in real seconds.
    moved: f64,
    /// Where its owner last stood and for how many frames they have.
    last: Vec3,
    still: u8,
}

impl Default for Rest {
    fn default() -> Self {
        Rest { down: 0., at: None, moved: f64::NEG_INFINITY, last: Vec3::ZERO, still: 0 }
    }
}

/// Real seconds to slip a pack off, and to swing it back on.
const OFF: f32 = 0.7;
const ON: f32 = 0.5;
/// Somebody seen walking in this long ago is watched taking it off;
/// anyone else already had it off when the player looked.
const WATCHED: f64 = 3.;
/// Farther than this from a pack when they leave, nobody saw the reach.
const REACH: f32 = 1.8;
/// Frames somebody has to have stood in one place before the pack goes
/// down there: a figure is drawn where it stands a frame or two after the
/// island says where that is.
const STILL: u8 = 3;

impl Rest {
    /// One frame. `stay` is the room the owner is stopped in, if it is one
    /// where a pack comes off; `here` is where they stand, on its floor,
    /// and which way they face.
    fn step(&mut self, stay: Option<usize>, walking: bool, here: (Vec3, f32), side: f32, now: f64, dt: f32) {
        if walking {
            self.moved = now;
        }
        self.still = if here.0.distance(self.last) < 0.03 { self.still.saturating_add(1) } else { 0 };
        self.last = here.0;
        let stay = stay.filter(|&room| self.at.is_none_or(|(put, ..)| put == room));
        match (stay, self.at) {
            (Some(room), None) if !walking && self.still >= STILL => {
                let (at, yaw) = here;
                // Beside the foot, a little behind it and clear of the tail.
                let spot = at + Quat::from_rotation_y(yaw) * Vec3::new(side * 0.46, 0., -0.12);
                self.at = Some((room, spot, yaw + PI + side * 0.35));
                self.down = if now - self.moved > WATCHED { 1. } else { 0. };
            }
            (Some(_), Some(_)) => self.down = (self.down + dt / OFF).min(1.),
            (None, Some((_, spot, _))) => {
                let near = here.0.xz().distance(spot.xz()) < REACH;
                self.down = if near { (self.down - dt / ON).max(0.) } else { 0. };
                if self.down == 0. {
                    self.at = None;
                }
            }
            _ => {}
        }
    }
}

/// Every resident's pack, by resident.
#[derive(Resource, Default)]
pub struct Rests(Vec<Rest>);

impl Rests {
    /// Whether this resident's pack is off their back.
    pub fn off(&self, who: usize) -> bool {
        self.0.get(who).is_some_and(|rest| rest.at.is_some())
    }
}

/// The room this resident has stopped in, if it is one where a pack comes
/// off: indoors, somewhere other than home (where it goes under the coats).
pub(crate) fn stopped_indoors(data: &Content, pose: &crate::bridge::Pose, home: usize) -> Option<usize> {
    let room = data.rooms.get(pose.room)?;
    (!room.outdoor && pose.room != home && pose.act != sim_core::Act::Travel && pose.voyage.is_none())
        .then_some(pose.room)
}

/// One floor pack for everyone who owns a backpack.
pub fn build(mut commands: Commands, server: Res<AssetServer>, feed: Res<Feed>) {
    for person in &feed.data.people {
        if let Some((path, false)) = bag_of(&feed.data, person.id) {
            commands.spawn((
                SceneRoot(server.load(path)),
                Transform::IDENTITY,
                Visibility::Hidden,
                SetDown { owner: person.id },
            ));
        }
    }
}

/// Take packs off indoors and put them back on at the door.
pub fn show(
    time: Res<Time>,
    feed: Res<Feed>,
    walk: Res<crate::activity::Walking>,
    mut rests: ResMut<Rests>,
    figures: Query<(&crate::scene::Figure, &GlobalTransform, &InheritedVisibility)>,
    worn: Query<(&Bag, &GlobalTransform), Without<SetDown>>,
    mut packs: Query<(&SetDown, &mut Transform, &mut Visibility)>,
) {
    let data = &feed.data;
    let people = data.people.len();
    rests.0.resize(people, Rest::default());
    let mut stood = vec![None; people];
    for (&crate::scene::Figure(i), pose, seen) in &figures {
        if let Some(slot) = stood.get_mut(i) {
            *slot = Some((pose.translation(), pose.rotation().to_euler(EulerRot::YXZ).0, seen.get()));
        }
    }
    let mut back = vec![None; people];
    for (bag, pose) in &worn {
        if let Some(owner) = bag.worn_pack().filter(|&owner| owner < people) {
            back[owner] = Some(pose.to_scale_rotation_translation());
        }
    }
    let now = time.elapsed_secs_f64();
    let dt = time.delta_secs();
    for (pack, mut tr, mut vis) in &mut packs {
        let i = pack.owner;
        let (Some(pose), Some((at, yaw, seen))) = (feed.view.poses.get(i), stood[i]) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let stay = stopped_indoors(data, pose, data.people[i].home);
        // The floor under their feet, whatever seat has lowered the figure.
        let floor = at.y - walk.2.get(i).map_or(0., |sit| sit.lowered());
        let walking = walk.0.get(i).copied().unwrap_or(false);
        let side = if i % 2 == 0 { 1. } else { -1. };
        let rest = &mut rests.0[i];
        rest.step(stay, walking, (Vec3::new(at.x, floor, at.z), yaw), side, now, dt);
        let Some((_, spot, turned)) = rest.at.filter(|_| seen) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        let k = rest.down * rest.down * (3. - 2. * rest.down);
        let stands = Transform::from_translation(spot).with_rotation(Quat::from_rotation_y(turned));
        *tr = match back[i] {
            Some((scale, rotation, translation)) if k < 1. => Transform {
                // Off the shoulder and out to the side before it goes down.
                translation: translation.lerp(spot, k) + Vec3::Y * 0.12 * (k * PI).sin(),
                rotation: rotation.slerp(stands.rotation, k),
                scale: scale.lerp(Vec3::ONE, k),
            },
            _ => stands,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: (Vec3, f32) = (Vec3::new(4., 0.2, 7.), 0.);

    #[test]
    fn a_pack_comes_off_when_its_owner_stops_indoors_and_goes_back_on_as_they_leave() {
        let mut rest = Rest::default();
        // Walking in: still worn.
        rest.step(Some(3), true, HERE, 1., 10., 0.1);
        assert!(rest.at.is_none() && rest.down == 0.);
        // Stopped: it starts down and takes most of a second about it.
        for _ in 0..STILL {
            rest.step(Some(3), false, HERE, 1., 10.1, 0.02);
        }
        let (room, spot, _) = rest.at.unwrap();
        assert_eq!(room, 3);
        assert!(rest.down < 0.2);
        // On the floor beside them, not under them.
        assert!((spot.y - 0.2).abs() < 1e-6 && (0.3..0.7).contains(&spot.xz().distance(HERE.0.xz())));
        for n in 0..10 {
            rest.step(Some(3), false, HERE, 1., 10.2 + n as f64 * 0.1, 0.1);
        }
        assert_eq!(rest.down, 1.);
        // It stays where it was put while they move about the room.
        let across = (HERE.0 + Vec3::X * 3., 1.);
        rest.step(Some(3), true, across, 1., 12., 0.1);
        assert_eq!(rest.at.unwrap().1, spot);
        // Setting off from beside it, it is swung back on.
        rest.step(None, true, HERE, 1., 13., 0.1);
        assert!(rest.at.is_some() && rest.down < 1. && rest.down > 0.5);
        for n in 0..6 {
            rest.step(None, true, HERE, 1., 13.1 + n as f64 * 0.1, 0.1);
        }
        assert!(rest.at.is_none() && rest.down == 0.);
    }

    #[test]
    fn nobody_watched_arriving_already_has_theirs_off() {
        let mut rest = Rest::default();
        // Not on the first frame, before anyone has been stood anywhere.
        rest.step(Some(3), false, HERE, -1., 0.02, 0.02);
        assert!(rest.at.is_none());
        for _ in 0..STILL {
            rest.step(Some(3), false, HERE, -1., 0.04, 0.02);
        }
        assert_eq!(rest.down, 1.);
        // Left from the far side of the room, or to another room at a
        // skip: it is simply on their back again.
        rest.step(None, true, (HERE.0 + Vec3::X * 6., 0.), -1., 5., 0.02);
        assert!(rest.at.is_none() && rest.down == 0.);
    }
}
