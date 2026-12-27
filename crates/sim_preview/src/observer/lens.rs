//! Where a story shot stands. Every shot of one resident is chosen here from
//! what that resident is actually doing: across a pair who are together,
//! over the shoulder at whatever they are looking at, ahead of someone
//! walking, or a three-quarter view of someone at their work. The lens is
//! low and close, so the person is most of the picture.
use crate::{
    View,
    bridge::Feed,
    location, panel, sample_pose,
    scene::{OVERHEAD_FOV, center, facing, overhead_distance, world},
    water, wildlife,
};
use bevy::prelude::*;
use sim_core::Act;

/// One camera placement in the orbit lens's own terms.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Framing {
    pub aim: Vec3,
    /// Metres of scene from top to bottom of the picture at the aim.
    pub span: f32,
    pub yaw: f32,
    pub tilt: f32,
}

/// How much wider than its framing a shot opens before it settles, so each
/// one says where it is and then who it is about.
const ESTABLISH: f32 = 2.2;

/// The orbit yaw whose eye looks along `out`.
fn yaw_along(out: Vec3) -> f32 {
    (-out.x).atan2(-out.z)
}

fn ahead(heading: f64) -> Vec3 {
    Vec3::new(heading.cos() as f32, 0., heading.sin() as f32)
}

/// How much stands between the eye and the aim from this angle: walls of
/// other rooms and people who are not in the shot.
fn blocked(feed: &Feed, room: usize, cast: &[usize], shot: &Framing) -> f32 {
    let d = &feed.data;
    let back = Quat::from_rotation_y(shot.yaw) * Vec3::new(0., shot.tilt.sin(), shot.tilt.cos());
    let reach = overhead_distance(shot.span, OVERHEAD_FOV);
    let own = &d.rooms[room];
    let mut score = 0.;
    for (j, r) in d.rooms.iter().enumerate() {
        if j == room || r.outdoor || r.building == "outside" || r.town != own.town {
            continue;
        }
        let middle = center(r);
        let half = Vec2::new(r.width as f32, r.depth as f32) / 2.;
        if middle.distance(shot.aim) > reach + half.length() + 2. {
            continue;
        }
        let turn = facing(d, j).inverse();
        let mut along = 0.6;
        while along < reach {
            let at = shot.aim + back * along;
            let local = turn * (at - middle);
            if local.x.abs() < half.x && local.z.abs() < half.y && (0.0..3.2).contains(&local.y) {
                // A room of the subject's own building is opened by the
                // cutaway far more often than a neighbour's wall is.
                score += if r.building == own.building { 0.5 } else { 1. };
            }
            along += 0.8;
        }
    }
    for (i, pose) in feed.view.poses.iter().enumerate() {
        if pose.room != room || cast.contains(&i) {
            continue;
        }
        let offset = location(feed, i) + Vec3::Y - shot.aim;
        let depth = offset.dot(back);
        if depth > 0.3 && depth < reach && (offset - back * depth).length() < 0.7 {
            score += 2.;
        }
    }
    score
}

/// Lift the lens until the thing being looked at shows over the ground
/// between: a beach drops out of sight behind its own crest from eye level.
fn raised_to_see(feed: &Feed, mut shot: Framing, sight: Vec3) -> Framing {
    let ground = crate::free_camera::floor(feed);
    let reach = overhead_distance(shot.span, OVERHEAD_FOV);
    let target = sight + Vec3::Y * 0.3;
    // Only a little: past this the horizon leaves the picture, and the
    // place is worth more to the shot than the thing itself.
    for _ in 0..3 {
        let back = Quat::from_rotation_y(shot.yaw) * Vec3::new(0., shot.tilt.sin(), shot.tilt.cos());
        let eye = shot.aim + back * reach;
        let clear = (1..32).all(|step| {
            let at = eye.lerp(target, step as f32 / 32.);
            ground(at.x, at.z) + 0.2 < at.y
        });
        if clear {
            break;
        }
        shot.tilt += 0.035;
    }
    shot
}

/// Try the wanted angle, then its mirror, then ever wider departures, and
/// keep the clearest. Earlier choices win ties. A face the lens cannot see
/// at all (`sight`) outweighs everything else; if no side at eye level
/// shows everyone, the lens climbs to look over what is in the way.
fn clearest(feed: &Feed, room: usize, cast: &[usize], shot: Framing, axis: f32, offsets: &[f32]) -> Framing {
    let mut best = (f32::MAX, shot);
    for (lift, climb) in [0., 0.28, 0.55].into_iter().enumerate() {
        for (rank, offset) in offsets.iter().flat_map(|o| [*o, -*o]).enumerate() {
            let trial = Framing { yaw: axis + offset, tilt: shot.tilt + climb, ..shot };
            let eye = super::sight::eye(trial.aim, trial.span, trial.yaw, trial.tilt);
            let score = blocked(feed, room, cast, &trial)
                + super::sight::lost(feed, room, cast, eye) as f32 * 3.
                + rank as f32 * 0.05
                + lift as f32 * 0.6;
            if score < best.0 {
                best = (score, trial);
            }
        }
        // Good enough from down here: stay with the people.
        if best.0 < 1. {
            break;
        }
    }
    best.1
}

/// Who a shot of `who` has to include: someone they are with, in the same
/// place and within a few steps.
pub(crate) fn company(feed: &Feed, who: usize) -> Option<usize> {
    let f = &feed.view;
    let pose = &f.poses[who];
    let at = location(feed, who);
    panel::social_partner(f, who)
        .map(|(_, other)| other)
        .or(pose.partner)
        .or(pose.family_care)
        .or(pose.visit_peer)
        .filter(|&other| {
            other != who
                && f.poses.get(other).is_some_and(|p| p.room == pose.room)
                && location(feed, other).distance(at) < 5.
        })
}

/// Across two people, both faces in profile: the shot for `who` and
/// someone they are with or speaking to. None when they stand on one spot.
pub(crate) fn pair(feed: &Feed, who: usize, other: usize) -> Option<Framing> {
    let pose = &feed.view.poses[who];
    let tall = feed.data.people[who].machine.is_some();
    let head = Vec3::Y * if tall { 3.2 } else { 1.05 };
    let scale = if tall { 2.4 } else { 1. };
    let tilt = if feed.data.rooms[pose.room].outdoor { 0.27 } else { 0.42 };
    let (at, there) = (sample_pose(feed, who).0, location(feed, other));
    let delta = (there - at).with_y(0.);
    (delta.length_squared() > 0.04).then(|| {
        let shot = Framing {
            aim: at.lerp(there, 0.5) + head * 1.15,
            span: (delta.length() * 0.95 + 2.2).max(3.8 * scale),
            yaw: 0.,
            tilt,
        };
        let broadside = (-delta.z).atan2(delta.x);
        clearest(feed, pose.room, &[who, other], shot, broadside, &[0., 0.45])
    })
}

/// Close on the face of `who` while they speak or listen to `other`: from
/// the other's side, where the face is turned, whatever their work has
/// them standing at. None when the two are not in one place.
pub(crate) fn toward(feed: &Feed, who: usize, other: usize) -> Option<Framing> {
    let pose = &feed.view.poses[who];
    if feed.view.poses.get(other)?.room != pose.room {
        return None;
    }
    let (at, there) = (sample_pose(feed, who).0, location(feed, other));
    let forward = (there - at).with_y(0.).try_normalize()?;
    let tall = feed.data.people[who].machine.is_some();
    let head = Vec3::Y * if tall { 3.2 } else { 1.05 };
    let indoors = !feed.data.rooms[pose.room].outdoor;
    let shot = Framing {
        aim: at + head * 1.3,
        span: 2.6 * if tall { 2.4 } else { 1. },
        yaw: 0.,
        tilt: if indoors { 0.3 } else { 0.1 },
    };
    Some(clearest(feed, pose.room, &[who], shot, yaw_along(-forward), &[0.5, 0.95]))
}

/// The shot for one resident, from what they are doing this minute.
///
/// `beat` counts the shots already spent on them in this scene. The first
/// shows what they are doing; the next comes round to their face, as a film
/// holds on a reaction after showing what is being looked at.
pub(crate) fn person(feed: &Feed, who: usize, beat: u8) -> Framing {
    let f = &feed.view;
    let pose = &f.poses[who];
    let (at, heading, walking) = sample_pose(feed, who);
    let tall = feed.data.people[who].machine.is_some();
    let head = Vec3::Y * if tall { 3.2 } else { 1.05 };
    let scale = if tall { 2.4 } else { 1. };
    let indoors = !feed.data.rooms[pose.room].outdoor;
    let tilt = if indoors { 0.42 } else { 0.27 };
    let room = pose.room;

    // At the rope: the whole circle and whoever is round it, from the
    // yard side, a little to one hand and then the other.
    if let Some((ring, _)) = crate::ring::at_rope(f, who) {
        let aim = crate::ring::middle(&feed.data, ring.room) + Vec3::Y * 0.95;
        let out = (aim - center(&feed.data.rooms[ring.room])).with_y(0.).normalize_or_zero();
        let shot = Framing { aim, span: 7.4, yaw: 0., tilt: 0.3 };
        let hand = if beat % 2 == 1 { 0.75 } else { -0.55 };
        let cast: Vec<usize> = ring.people.into_iter().flatten().collect();
        return clearest(feed, room, &cast, shot, yaw_along(out) + hand, &[0., 0.35]);
    }

    // With someone: across the pair, both faces in profile.
    if let Some(shot) = company(feed, who).and_then(|other| pair(feed, who, other)) {
        return shot;
    }

    // Looking at something far off: over the shoulder, the person large in
    // the near corner and what they came to see beyond them.
    let animals = wildlife::observed(f, who).and_then(|(site, seen)| {
        matches!(seen, sim_core::ecology::Visibility::Visible(_)).then(|| wildlife::center(site))
    });
    let sight = animals
        .or_else(|| {
            pose.angling
                .map(|g| world(g.spot.float).with_y(water::surface_height(f.minute)))
        });
    if let Some(sight) = sight.filter(|_| beat % 2 == 0) {
        let out = (sight - at).with_y(0.);
        if out.length() > 3. {
            let out_far = out.length();
            let out = out.normalize();
            // Animals are the picture: the watcher stands to one side of it.
            let (lead, span) = if animals.is_some() {
                ((out_far * 0.4).clamp(1.6, 5.5), 6.8)
            } else {
                ((out_far * 0.12).clamp(1.6, 3.5), 5.6)
            };
            let shot = Framing {
                aim: at + head * 1.1 + out * lead,
                span: span * scale,
                yaw: 0.,
                tilt: 0.2,
            };
            let shot = clearest(feed, room, &[who], shot, yaw_along(out), &[0.24, 0.5]);
            return raised_to_see(feed, shot, sight);
        }
    }

    // Someone looking out at something faces it, whatever else is known.
    let facing_out = sight
        .map(|sight| (sight - at).with_y(0.))
        .and_then(|out| out.try_normalize());
    let Some(forward) = heading.map(ahead).or(facing_out) else {
        // No facing to read (asleep, afloat): a plain close view.
        return Framing {
            aim: at + head * 0.6,
            span: 5. * scale,
            yaw: f32::NAN,
            tilt: tilt + 0.12,
        };
    };
    if beat % 2 == 1 && !walking && pose.act != Act::Travel {
        // The reaction: level with their eyes and close on the face.
        let shot = Framing {
            aim: at + head * 1.3,
            span: 2.6 * scale,
            yaw: 0.,
            tilt: if indoors { 0.3 } else { 0.1 },
        };
        return clearest(feed, room, &[who], shot, yaw_along(-forward), &[0.5, 0.95]);
    }
    if walking || pose.act == Act::Travel {
        // Ahead of a walker and to one side, so they come toward the lens
        // with the way they are going open in front of them.
        let shot = Framing {
            aim: at + head + forward * 1.2,
            span: 5.8 * scale,
            yaw: 0.,
            tilt,
        };
        return clearest(feed, room, &[who], shot, yaw_along(-forward), &[0.6, 1.1, 1.7]);
    }
    // At work or at rest: a three-quarter view with room in front of them
    // for whatever their hands are on.
    let shot = Framing {
        aim: at + head + forward * 0.45,
        span: 4.4 * scale,
        yaw: 0.,
        tilt,
    };
    // Someone at a bench or counter has it between them and any lens in
    // front: stand at their side, where the hands and the work both show.
    let offsets: &[f32] = if pose.bench.is_some() || pose.duty.is_some() {
        &[1.3, 1.75, 0.85, 2.2]
    } else {
        &[0.85, 1.4, 0.35, 2.2]
    };
    clearest(feed, room, &[who], shot, yaw_along(-forward), offsets)
}

impl Framing {
    /// Cut to this shot: open wide on the place, then let the lens close on
    /// the person by itself.
    pub(crate) fn cut(&self, view: &mut View, establish: bool) {
        view.aim = self.aim;
        view.focus = self.aim;
        view.zoom = self.span;
        view.span = self.span * if establish { ESTABLISH } else { 1. };
        if self.yaw.is_finite() {
            view.yaw = self.yaw;
        }
        view.tilt = self.tilt;
        view.clearance = default();
    }
}
