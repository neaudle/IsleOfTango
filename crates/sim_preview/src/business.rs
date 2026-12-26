//! What hands do when nothing asks for them.
//!
//! An actor calls it business: the small thing a body is busy with while
//! the scene is about something else. Someone listening, waiting for a
//! friend or standing about after supper does not hang their arms like a
//! coat on a peg. They fold them, plant their fists on their hips, push
//! both paws into the pouch of their jumper, hold one wrist in front of
//! them, prop their chin, and every so often rub a hand up over their
//! brow. Which of these a resident does is theirs: everyone has two habits
//! out of the set and goes back to them all their life, so a neighbour can
//! be told across a room by how they stand to listen.
//!
//! Nothing here is a clip. A habit is only where the two arms would like
//! to be; the arms are eased there by whatever poses them, and leave the
//! moment a line, a tool or a step asks for the hands.
use crate::activity::{self, Kind};
use crate::bridge::{Feed, Pose};
use crate::cast::acting::{Limb, Tone};
use sim_core::Act;

/// One way of standing with idle hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Habit {
    /// Arms folded across the chest.
    Folded,
    /// Both fists on the hips.
    Hips,
    /// Both paws in the jumper's front pouch.
    Pouch,
    /// One wrist held in the other hand, low in front.
    Clasped,
    /// One fist on a hip, the other arm hanging.
    Hip,
    /// Chin propped on one hand, that elbow in the other.
    Chin,
    /// A hand rubbed across the brow and up into the hair. Never held for long.
    Nape,
    /// Arms wrapped tight against the cold.
    Hug,
}

impl Habit {
    pub(crate) const ALL: [Habit; 8] = [
        Habit::Folded, Habit::Hips, Habit::Pouch, Habit::Clasped, Habit::Hip, Habit::Chin,
        Habit::Nape, Habit::Hug,
    ];

    /// The ones a resident can have as their own.
    pub(crate) const OWN: [Habit; 5] = [Habit::Folded, Habit::Hips, Habit::Pouch, Habit::Clasped, Habit::Hip];

    /// The leading arm and the other one, `t` real seconds into anything
    /// that moves.
    fn arms(self, t: f32) -> (Limb, Limb) {
        let breath = (t * 1.1).sin();
        match self {
            Habit::Folded => (
                Limb { raise: -0.5, out: 0.1, twist: 1.42, fold: -1.72 + 0.02 * breath },
                Limb { raise: -0.36, out: 0.12, twist: 1.42, fold: -1.62 },
            ),
            Habit::Hips => {
                let fist = Limb { raise: 0.3, out: 0.52, twist: 1.3, fold: -1.45 };
                (fist, fist)
            }
            Habit::Pouch => {
                let paw = Limb { raise: -0.2 + 0.015 * breath, out: 0.05, twist: 0.95, fold: -1.05 };
                (paw, paw)
            }
            Habit::Clasped => (
                Limb { raise: -0.2, out: 0.02, twist: 0.8, fold: -0.62 },
                Limb { raise: -0.17, out: 0.02, twist: 0.8, fold: -0.56 },
            ),
            Habit::Hip => (
                Limb { raise: 0.3, out: 0.52, twist: 1.3, fold: -1.45 },
                Limb { raise: 0.02 + 0.03 * breath, out: 0.03, twist: 0.1, fold: -0.2 },
            ),
            Habit::Chin => (
                Limb { raise: -0.82, out: 0.04, twist: 0.72, fold: -2.25 },
                Limb { raise: -0.36, out: 0.12, twist: 1.42, fold: -1.62 },
            ),
            Habit::Nape => {
                let scratch = (t * 9.).sin();
                (
                    Limb { raise: -2.2 + 0.05 * scratch, out: 0.85, twist: -0.25, fold: -2.3 + 0.12 * scratch },
                    Limb { raise: 0.02, out: 0.03, twist: 0.1, fold: -0.2 },
                )
            }
            Habit::Hug => {
                let shiver = (t * 17.).sin() * (0.5 + 0.5 * (t * 0.9).sin()).powi(3);
                (
                    Limb { raise: -0.52 + 0.02 * shiver, out: 0.02, twist: 1.5, fold: -1.95 },
                    Limb { raise: -0.4 - 0.02 * shiver, out: 0.02, twist: 1.5, fold: -1.85 },
                )
            }
        }
    }
}

/// A habit everyone is held in, for looking at one in a still (`rehearse`).
static FORCED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

pub(crate) fn force(name: &str) -> Result<(), String> {
    let at = Habit::ALL
        .iter()
        .position(|habit| format!("{habit:?}").eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("{name}: no such habit"))?;
    FORCED.store(at, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

fn forced() -> Option<Habit> {
    Habit::ALL.get(FORCED.load(std::sync::atomic::Ordering::Relaxed)).copied()
}

fn mix(id: usize, salt: u64) -> u64 {
    let mut x = (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^ (x >> 29)
}

/// The two habits resident `id` has: the one they stand in most, and
/// another. Always two different ones.
pub(crate) fn own(id: usize) -> [Habit; 2] {
    let n = Habit::OWN.len() as u64;
    let first = mix(id, 1) % n;
    let second = (first + 1 + mix(id, 2) % (n - 1)) % n;
    [Habit::OWN[first as usize], Habit::OWN[second as usize]]
}

/// How long resident `id` holds one stance before shifting, seconds.
fn spell(id: usize) -> f32 {
    9. + (mix(id, 3) % 80) as f32 * 0.1
}

/// What resident `id` is doing with idle hands at `clock` real seconds.
/// `None` is arms hanging loose. `cold` is standing out in the cold.
pub(crate) fn current(id: usize, clock: f32, cold: bool) -> Option<Habit> {
    let spell = spell(id);
    let at = clock + (mix(id, 4) % 1000) as f32 * 0.05;
    let (turn, into) = ((at / spell) as u64, at % spell);
    let roll = mix(id, 16 + turn) % 100;
    // A scratch part of the way through some spells, wherever the hands were.
    let itch = spell * 0.55;
    if roll % 3 == 0 && (itch..itch + 1.5).contains(&into) {
        return Some(Habit::Nape);
    }
    let [first, second] = own(id);
    if cold {
        // Out in the cold nobody lets their arms hang.
        return Some(if roll < 62 { Habit::Hug } else if first == Habit::Hips { Habit::Pouch } else { first });
    }
    match roll {
        0..48 => Some(first),
        48..72 => Some(second),
        _ => None,
    }
}

/// What a listener's hands do with the line they are hearing, when that is
/// something other than their habit: a question is weighed chin in hand.
fn heard(id: usize, tone: Tone, age: f32) -> Option<Habit> {
    (tone == Tone::Ask && age > 0.7 && mix(id, 5) % 2 == 0).then_some(Habit::Chin)
}

/// The arm on `side` of resident `id`, whose leading hand is on `hand`,
/// while their hands are idle. `hearing` is the line they are listening to.
/// The habit `id` stands in just now, if any: the rehearsed one, one that
/// answers what they hear, or their own.
pub(crate) fn chosen(id: usize, clock: f32, cold: bool, hearing: Option<(Tone, f32)>) -> Option<Habit> {
    forced()
        .or_else(|| hearing.and_then(|(tone, age)| heard(id, tone, age)))
        .or_else(|| current(id, clock, cold))
}

pub(crate) fn limb(
    id: usize,
    side: f32,
    hand: f32,
    clock: f32,
    cold: bool,
    hearing: Option<(Tone, f32)>,
    wanted: Option<Habit>,
) -> Option<Limb> {
    let habit = wanted.or_else(|| chosen(id, clock, cold, hearing))?;
    let (lead, off) = habit.arms(clock + id as f32 * 0.61);
    Some(if side * hand > 0. { lead } else { off })
}

/// Cold enough, out of doors, to hold oneself against it.
pub(crate) fn cold(feed: &Feed, a: &Pose) -> bool {
    let weather = &feed.view.weather;
    let room = &feed.data.rooms[a.room];
    (room.outdoor || room.building == "outside")
        && (weather.celsius <= 2 || (weather.celsius <= 7 && weather.wind_kmh >= 35))
}

/// Standing about with nothing in the hands and nothing asking for them.
pub(crate) fn idle(feed: &Feed, i: usize) -> bool {
    let (d, a) = (&feed.data, &feed.view.poses[i]);
    let person = &d.people[i];
    let acts = match a.act {
        Act::Wait | Act::Rest | Act::Talk => true,
        Act::Personal => activity::pastime(d, a).is_none(),
        _ => false,
    };
    acts && person.machine.is_none()
        && person.born_at.is_none()
        && !a.umbrella_open
        && a.hand_object.is_none()
        && a.load.is_none()
        && a.order.is_none()
        && a.work_tool.is_none()
        && a.bench.is_none()
        && a.chore.is_none()
        && a.carrying_for.is_none_or(|(_, held)| !held)
        && a.seat.is_none()
        && a.hall_chair.is_none()
        && !a.hall_warming
        && !a.stove_rest
        && !a.springs_soak
        && !a.warming_up
        && a.angling.is_none()
        && a.exercise.is_none()
        && a.road_patch.is_none()
        && a.chisel_lesson.is_none()
        && a.voyage.is_none()
        && a.clinic.is_none()
        && a.family_care.is_none()
        && a.wildwatch.is_none()
        && activity::held(d, a).is_none_or(|kind| kind == Kind::Cup && !activity::at_table(d, a))
        && !activity::at_table(d, a)
        && !crate::hall_yard::seat(d, a)
        && d.rooms[a.room].key != sim_core::table_game::VENUE
        && feed.view.household_hands[i].iter().all(Option::is_none)
        && activity::seat(feed, i).is_none()
        && crate::bedding::perch(feed, i).is_none()
        && crate::dice::seat(feed, i).is_none()
        && crate::table_game::seat(feed, i).is_none()
        && crate::icon_places::pose(feed, i).is_none()
        && crate::camp::pose(feed, i).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_has_two_different_habits_and_the_island_has_them_all() {
        let mut seen = std::collections::HashSet::new();
        for id in 0..300 {
            let [first, second] = own(id);
            assert_ne!(first, second, "resident {id}");
            seen.insert(first);
        }
        assert_eq!(seen.len(), Habit::OWN.len());
    }

    #[test]
    fn a_stance_is_held_for_a_while_and_hands_also_hang() {
        for id in [3, 40, 117] {
            let mut changes = 0;
            let mut loose = 0;
            let mut last = current(id, 0., false);
            for step in 1..6000 {
                let now = current(id, step as f32 * 0.1, false);
                changes += usize::from(now != last);
                loose += usize::from(now.is_none());
                last = now;
            }
            // Ten minutes: shifted often enough to be alive, never fidgeting.
            assert!((8..120).contains(&changes), "resident {id} changed {changes} times");
            assert!(loose > 300 && loose < 4000, "resident {id} hung loose {loose} of 6000");
        }
    }

    #[test]
    fn the_cold_keeps_arms_in() {
        for id in 0..60 {
            for step in 0..200 {
                let habit = current(id, step as f32 * 0.7, true);
                assert!(habit.is_some_and(|h| h != Habit::Hips), "resident {id}: {habit:?}");
            }
        }
    }

    #[test]
    fn the_two_arms_of_a_habit_are_told_apart_by_the_leading_hand() {
        let lead = limb(4, 1., 1., 2., false, None, Some(Habit::Chin)).unwrap();
        let off = limb(4, -1., 1., 2., false, None, Some(Habit::Chin)).unwrap();
        assert!(lead.fold < off.fold, "the chin hand folds further");
        let mirrored = limb(4, -1., -1., 2., false, None, Some(Habit::Chin)).unwrap();
        assert_eq!(lead, mirrored);
    }
}
