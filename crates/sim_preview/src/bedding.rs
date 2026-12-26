//! Residents in and on their beds: a sleeper lies with the head on the pillow
//! under a blanket of their own, and someone resting at home sits on the foot
//! of their bed instead of on the air beside it.
use super::*;

/// Top of the quilt above the room's floor level (the `Bed` blocks in
/// `furniture.rs`).
pub const TOP: f32 = interior::FLOOR + 0.79;
/// Where `sim_core` ends the walk to a bed, measured from the bed's centre
/// towards its foot.
const ARRIVAL: f32 = 1.3;
/// Centre of the pillow, measured the same way.
const PILLOW: f32 = -1.0;

/// The resident has a bed of their own, or a guest bed for the night, in the
/// room they are in.
pub fn at_bed(feed: &Feed, i: usize) -> bool {
    let a = &feed.view.poses[i];
    feed.data
        .bed_location(i)
        .is_some_and(|(room, _)| room == a.room)
        || a.act == Act::Sleep && feed.view.inn_beds[i].is_some_and(|(room, _)| room == a.room)
}

/// Lying in bed, asleep or just waking, rather than walking to or from it.
pub fn lying(feed: &Feed, i: usize, walking: bool) -> bool {
    let (a, p) = (&feed.view.poses[i], &feed.data.people[i]);
    !walking
        && matches!(a.act, Act::Sleep | Act::Wake)
        && a.family_care.is_none()
        && p.born_at.is_none()
        && p.machine.is_none()
        && at_bed(feed, i)
}

/// How far a lying figure of this drawn size slides from the arrival point
/// towards the headboard so that the head rests on the pillow.
pub fn to_pillow(scale: f32) -> f32 {
    (ARRIVAL - PILLOW - 1.55 * scale).clamp(-0.3, 1.2)
}

/// How high a lying figure's spine is above the floor level: sunk a little
/// into the quilt so the blanket covers it.
pub fn lie_height(scale: f32) -> f32 {
    TOP + SINK * scale
}
/// The spine's height over the quilt, in figure units.
const SINK: f32 = 0.24;

/// A sleeper's small turn on the mattress, so a row of beds is not a row of
/// planks.
pub fn turn(i: usize) -> f32 {
    ((i as f32 * 2.399).sin()) * 0.14
}

/// Resting at home in the room of their own bed, and free to sit down: the
/// room and the bed's slot.
fn resting(feed: &Feed, i: usize) -> Option<(usize, usize)> {
    let (d, a) = (&feed.data, &feed.view.poses[i]);
    let p = &d.people[i];
    if a.act != Act::Rest
        || a.stove_rest
        || a.hall_chair.is_some()
        || a.seat.is_some()
        || a.family_care.is_some()
        || a.partner.is_some()
        || p.born_at.is_some()
        || p.machine.is_some()
        || figure::resident_kind(d, p) == figure::FigureKind::Dragon
    {
        return None;
    }
    d.bed_location(i).filter(|&(room, _)| room == a.room)
}

/// Free to sit down for a talk: on their feet, not held by a chair, a stove,
/// a child or a table, and of a build the settle fits.
fn may_sit(feed: &Feed, i: usize) -> bool {
    let (d, a) = (&feed.data, &feed.view.poses[i]);
    let p = &d.people[i];
    a.act == Act::Talk
        && !a.stove_rest
        && a.hall_chair.is_none()
        && a.seat.is_none()
        && a.family_care.is_none()
        && a.activity_spot.is_none()
        && p.born_at.is_none()
        && p.machine.is_none()
        && figure::resident_kind(d, p) != figure::FigureKind::Dragon
}

/// The one this resident is talking with, when both could sit down for it.
fn talk_partner(feed: &Feed, i: usize) -> Option<usize> {
    let a = &feed.view.poses[i];
    let j = a.partner?;
    let b = feed.view.poses.get(j)?;
    (j < feed.data.people.len()
        && b.partner == Some(i)
        && b.room == a.room
        && may_sit(feed, i)
        && may_sit(feed, j))
    .then_some(j)
}

/// The two who have the settle of this home for a talk: the first pair, by
/// number, talking to each other in a room where one of them lives.
fn talkers(feed: &Feed, room: usize) -> Option<(usize, usize)> {
    let d = &feed.data;
    furniture::home_settle(d, room)?;
    let lives = |i: usize| d.bed_location(i).is_some_and(|(r, _)| r == room);
    feed.view
        .poses
        .iter()
        .enumerate()
        .take(d.people.len())
        .filter(|(_, a)| a.room == room && a.act == Act::Talk)
        .find_map(|(i, _)| {
            let j = talk_partner(feed, i)?;
            (lives(i) || lives(j)).then_some((i.min(j), i.max(j)))
        })
}

/// The place on the home's settle this resident takes, in the room's frame,
/// with the way they face. Two who are talking to each other have it first,
/// half turned to one another; otherwise the first two of the household to
/// rest sit there side by side, and the others keep to their beds.
fn settle_place(feed: &Feed, i: usize) -> Option<(Vec2, Vec2)> {
    let room = feed.view.poses[i].room;
    let (at, front) = furniture::home_settle(&feed.data, room)?;
    let along = Vec2::new(front.y, -front.x);
    let place = |side: f32| at + along * side + front * 0.2;
    if let Some((a, b)) = talkers(feed, room) {
        let side = SETTLE_PLACES[usize::from(i == b)];
        return (i == a || i == b)
            .then(|| (place(side), (front - along * side.signum() * LEAN_IN).normalize()));
    }
    resting(feed, i)?;
    let rank = (0..i)
        .filter(|&j| resting(feed, j).is_some_and(|(r, _)| r == room))
        .count();
    Some((place(*SETTLE_PLACES.get(rank)?), front))
}

/// The two places on a settle, measured along it from its middle.
const SETTLE_PLACES: [f32; 2] = [-0.55, 0.55];
/// How far two talkers on a settle turn to each other: the sideways part of
/// the way they face, against one part straight out into the room.
const LEAN_IN: f32 = 0.7;

/// Whether the resident sits on the home's settle rather than on a bed.
pub fn on_settle(feed: &Feed, i: usize) -> bool {
    settle_place(feed, i).is_some()
}

/// The seat a resident takes at home: a place on the settle when the home
/// has one free (to rest, or for a talk), otherwise, resting, the foot of
/// their own bed. Gives the world position of the hips and the heading.
pub fn perch(feed: &Feed, i: usize) -> Option<(Vec3, f64)> {
    let d = &feed.data;
    let room = feed.view.poses[i].room;
    let r = &d.rooms[room];
    let yaw = d.yaw(room);
    let (s, c) = yaw.sin_cos();
    let world = |x: f64, y: f64| {
        Vec3::new(
            (r.x + x * c + y * s) as f32,
            r.z as f32,
            (r.y - x * s + y * c) as f32,
        )
    };
    if let Some((at, front)) = settle_place(feed, i) {
        let turn = f64::from(front.x.atan2(front.y));
        return Some((
            world(at.x.into(), at.y.into()),
            std::f64::consts::FRAC_PI_2 - yaw - turn,
        ));
    }
    let (_, slot) = resting(feed, i)?;
    let &[x, y] = r.beds.get(slot)?;
    // 0.3 m in from the foot edge, so the thighs lie on the quilt and the
    // shins hang over the end.
    Some((world(x, y + FOOT_SEAT), std::f64::consts::FRAC_PI_2 - yaw))
}

/// Where someone sits on the foot of a bed, from the bed spot.
const FOOT_SEAT: f64 = furniture::BED_FOOT as f64 - 0.3;

/// A sleeper's own blanket, drawn only while they lie in bed.
#[derive(Component)]
pub struct Blanket(usize, Vec3);

const QUILTS: [u32; 6] = [0x8a5a52, 0x4f6f78, 0xb39a62, 0x6d7f5a, 0x7a6a8a, 0x9a7b5c];
const SHEET: u32 = 0xe2d8c4;

type Kit = (Handle<Mesh>, Vec<Handle<StandardMaterial>>, Handle<StandardMaterial>);

/// Give every new figure a folded-back blanket, show it while its owner lies in
/// bed, and hide the activity ring of anyone lying down: the ring belongs
/// under standing feet, and on a sleeper it stood upright at the foot of the
/// bed.
#[allow(clippy::too_many_arguments)]
pub fn tuck(
    mut commands: Commands,
    feed: Res<Feed>,
    walk: Res<activity::Walking>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut kit: Local<Option<Kit>>,
    new: Query<(Entity, &Figure), Added<Figure>>,
    mut blankets: Query<(&Blanket, &mut Visibility, &mut Transform), Without<scene::Base>>,
    mut rings: Query<(&scene::Base, &mut Visibility), Without<Blanket>>,
) {
    let d = &feed.data;
    let (mesh, quilts, sheet) = kit.get_or_insert_with(|| {
        let mut ink = |c: u32| {
            materials.add(StandardMaterial {
                base_color: color(c),
                perceptual_roughness: 0.95,
                ..default()
            })
        };
        (
            meshes.add(Cuboid::new(1., 1., 1.)),
            QUILTS.iter().map(|&c| ink(c)).collect(),
            ink(SHEET),
        )
    });
    for (entity, &Figure(i)) in &new {
        let Some(p) = d.people.get(i) else { continue };
        if p.machine.is_some() {
            continue;
        }
        // Figure space: feet at the origin, head up +Y, chest towards +Z. Lying
        // on the back, +Z is up and the quilt's top is `SINK` below the spine.
        // A thin cover spread on the bed, a mound over the body, a rise over
        // the feet and the sheet turned down at the chest.
        let quilt = &quilts[(i * 7 + p.home) % quilts.len()];
        let pieces = [
            (quilt, Vec3::new(0., 0.62, -SINK + 0.05), Vec3::new(1.3, 1.3, 0.1)),
            (quilt, Vec3::new(0., 0.6, -0.02), Vec3::new(0.62, 1.3, 0.4)),
            (quilt, Vec3::new(0., 0.08, 0.1), Vec3::new(0.5, 0.38, 0.54)),
            (&*sheet, Vec3::new(0., 1.3, -0.01), Vec3::new(0.66, 0.15, 0.43)),
            (&*sheet, Vec3::new(0., 1.3, -SINK + 0.055), Vec3::new(1.32, 0.15, 0.11)),
        ];
        commands.entity(entity).with_children(|c| {
            for (ink, at, size) in pieces {
                c.spawn((
                    Blanket(i, size),
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(ink.clone()),
                    Transform::from_translation(at).with_scale(size),
                    Visibility::Hidden,
                ));
            }
        });
    }
    let now = feed.view.visual_time() as f32;
    let lies = |i: usize| {
        i < feed.view.poses.len()
            && i < d.people.len()
            && lying(&feed, i, walk.0.get(i).copied().unwrap_or(false))
    };
    for (&Blanket(i, size), mut vis, mut tr) in &mut blankets {
        let shown = lies(i);
        vis.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if shown {
            // Slow breathing under the covers.
            if size.x < 1. && size.y > 1. {
                tr.scale.z = size.z * (1. + 0.035 * (now * 0.9 + i as f32 * 1.7).sin());
            }
        }
    }
    for (&scene::Base(i), mut vis) in &mut rings {
        // Feet hanging off the end of a bed are not on the floor either.
        let perched = i < feed.view.poses.len()
            && i < d.people.len()
            && !walk.0.get(i).copied().unwrap_or(false)
            && perch(&feed, i).is_some();
        let down = lies(i)
            || perched
            || feed.view.poses.get(i).is_some_and(|a| {
                a.act == Act::Sleep && d.people.get(i).is_some_and(|p| p.born_at.is_some())
            });
        vis.set_if_neq(if down {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heads_reach_the_pillow_and_feet_stay_on_the_bed() {
        for scale in [1., 1.24] {
            let feet = ARRIVAL - to_pillow(scale);
            let head = feet - 1.55 * scale;
            assert!((-1.45..=-0.8).contains(&head), "head at {head}");
            assert!(feet < furniture::BED_FOOT, "feet at {feet}");
        }
    }

    #[test]
    fn a_resting_resident_sits_on_their_own_bed_and_a_sleeper_lies_in_it() {
        let (mut sat, mut lay, mut settled) = (0, 0, 0);
        for minute in [1140, 1200, 1260, 1320, 1380, 1620] {
            let feed = Feed::at(42, minute);
            for i in 0..feed.view.poses.len() {
                if let Some((at, _)) = perch(&feed, i) {
                    sat += 1;
                    let r = &feed.data.rooms[feed.view.poses[i].room];
                    let away = Vec2::new(at.x - r.x as f32, at.z - r.y as f32).length();
                    let want = match settle_place(&feed, i) {
                        Some((place, _)) => {
                            settled += 1;
                            place.length()
                        }
                        None => {
                            let (_, slot) = feed.data.bed_location(i).unwrap();
                            let [x, y] = r.beds[slot];
                            Vec2::new(x as f32, y as f32 + FOOT_SEAT as f32).length()
                        }
                    };
                    assert!((away - want).abs() < 0.01, "{away} against {want}");
                    assert!(!lying(&feed, i, false));
                }
                lay += usize::from(lying(&feed, i, false));
            }
        }
        assert!(sat > 0, "nobody rested on a bed all evening");
        assert!(lay > 0, "nobody lay in bed at night");
        assert!(settled > 0, "nobody rested on a settle all evening");
        // With a settle short enough for most homes, a third rester sitting
        // on a bed foot is rare on this small island; the place is still
        // checked above whenever it happens.
        assert!(sat >= settled);
    }

    #[test]
    fn two_talking_at_home_share_the_settle_and_turn_to_each_other() {
        // The assertions only read the current content and posed frame. Advance
        // one village through the day, with fresh placement claims at each sample
        // just like a newly opened Preview. Never poll the live simulation thread.
        let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let mut feed = Feed::at(42, 0);
        let mut pairs = 0;
        for minute in (460..1380).step_by(60) {
            sim.advance(minute);
            let mut frame = crate::bridge::Frame::read_cached(&sim, 0, &mut Default::default());
            crate::occupancy::Claims::default().assign(&sim.state().data, &mut frame.poses);
            feed.data = sim.state().data.clone().into();
            feed.view = frame.into();
            for i in 0..feed.view.poses.len().min(feed.data.people.len()) {
                let room = feed.view.poses[i].room;
                let Some((a, b)) = talkers(&feed, room) else { continue };
                if i != a {
                    assert!(i == b || !on_settle(&feed, i));
                    continue;
                }
                pairs += 1;
                let (pa, fa) = settle_place(&feed, a).unwrap();
                let (pb, fb) = settle_place(&feed, b).unwrap();
                assert!((pa.distance(pb) - 1.1).abs() < 0.01);
                // Each faces partly towards the other and partly into the room.
                assert!(fa.dot(pb - pa) > 0.3 && fb.dot(pa - pb) > 0.3);
                assert!(fa.dot(fb) > 0.);
                assert!(perch(&feed, a).is_some() && perch(&feed, b).is_some());
            }
        }
        assert!(pairs > 0, "nobody sat down at home for a talk all day");
    }
}
