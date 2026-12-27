//! People out of doors at home.
//!
//! The simulation says who has taken what outside (`sim_core::Doorstep`);
//! this says where in their own plot that puts them. `plot` marks the
//! places as it plans each home (the bench by the door or the box by the
//! step, the path before it, the washing line, the fish rack, the skiff,
//! the pots, the shed, the fuel) and `scene::setup` records them here in
//! the world. Someone sweeping is on the path, the washing goes on the
//! line the plot really has, whoever is mending or knitting sits on the
//! seat by the door, and an idle hour is spent at whatever stands in that
//! yard. A home whose plot has no such place keeps its people by the door.
use crate::bridge::*;
use crate::plot::Use;
use bevy::prelude::*;
use sim_core::{Content, Doorstep};
use std::sync::RwLock;

/// A marked place in a home's plot, in the world. A seat's `at` is the top
/// of the seat; a standing place is on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub what: Use,
    pub at: Vec3,
    pub face: Vec3,
    pub seat: bool,
}

static SPOTS: RwLock<Vec<(usize, Spot)>> = RwLock::new(Vec::new());

/// Replace what is known of one home's plot.
pub fn record(room: usize, spots: impl Iterator<Item = Spot>) {
    let mut all = SPOTS.write().unwrap();
    all.retain(|(r, _)| *r != room);
    all.extend(spots.map(|spot| (room, spot)));
}

fn spots(room: usize) -> Vec<Spot> {
    SPOTS.read().unwrap().iter().filter(|(r, _)| *r == room).map(|(_, s)| *s).collect()
}

/// Where the task is done, in order of preference.
fn wanted(task: Doorstep, room: usize) -> &'static [Use] {
    const YARD: [&[Use]; 5] = [
        &[Use::Rack, Use::Skiff, Use::Pots, Use::Drums, Use::Shed],
        &[Use::Skiff, Use::Pots, Use::Shed, Use::Rack, Use::Drums],
        &[Use::Pots, Use::Drums, Use::Rack, Use::Shed, Use::Skiff],
        &[Use::Shed, Use::Rack, Use::Skiff, Use::Drums, Use::Pots],
        &[Use::Drums, Use::Shed, Use::Pots, Use::Skiff, Use::Rack],
    ];
    match task {
        Doorstep::Sweep => &[Use::Path],
        // Wherever the gap is: `place` asks `shed`.
        Doorstep::Patch => &[Use::Shed],
        Doorstep::PegOut => &[Use::Line, Use::Path],
        Doorstep::Potter => YARD[room % YARD.len()],
        Doorstep::Mend
        | Doorstep::Tools
        | Doorstep::Handwork(_)
        | Doorstep::Air
        | Doorstep::Word => &[Use::Bench, Use::Box],
    }
}

/// Where a resident who is out of doors at home is, and what they are at.
pub fn place(feed: &Feed, i: usize) -> Option<Spot> {
    let (d, poses) = (&feed.data, &feed.view.poses);
    let a = poses.get(i)?;
    let task = a.yard?;
    if !outdoors(d, a) {
        return None;
    }
    if task == Doorstep::Patch
        && let Some((at, face)) = crate::shed::mender_spot(feed, a.room)
    {
        return Some(Spot { what: Use::Shed, at, face, seat: false });
    }
    let all = spots(a.room);
    let uses = wanted(task, a.room);
    let found: Vec<Spot> = uses
        .iter()
        .find_map(|what| {
            let of: Vec<Spot> = all.iter().copied().filter(|s| s.what == *what).collect();
            (!of.is_empty()).then_some(of)
        })
        .unwrap_or_default();
    // Others of the household already out at the same kind of place.
    let rank = poses[..i]
        .iter()
        .filter(|b| b.room == a.room && b.yard.is_some_and(|other| wanted(other, a.room) == uses))
        .count();
    if let Some(spot) = found.get(rank) {
        return Some(*spot);
    }
    if let Some(spot) = found.first() {
        let aside = Vec3::new(spot.face.z, 0., -spot.face.x);
        if task == Doorstep::Word {
            // The seat is taken by whoever they are talking to: stand in
            // front of them, a little to one side, and face them.
            let mut at = spot.at + spot.face * 1.25 + aside * 0.5;
            at.y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.z));
            let face = (spot.at - at).with_y(0.).normalize_or_zero();
            return Some(Spot { at, face, seat: false, ..*spot });
        }
        // The seat is taken: stand beside whoever has it.
        let mut at = spot.at + aside * (0.9 * rank as f32) + spot.face * 0.5;
        at.y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.z));
        return Some(Spot { at, seat: false, ..*spot });
    }
    // Nothing of the kind in this plot: by the door, looking out.
    let (step, out) = crate::snow::doorstep(feed, a.room);
    let side = Vec3::new(out.z, 0., -out.x);
    let mut at = step + side * (1.1 + 0.9 * rank as f32) - out * 0.6;
    at.y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.z));
    Some(Spot { what: Use::Path, at, face: out, seat: false })
}

/// Whether the Preview can show this resident outside: their home has a
/// door of its own onto the ground.
pub fn outdoors(d: &Content, a: &Pose) -> bool {
    a.yard.is_some() && crate::interior::home_door(d, a.room)
}

/// The place, the heading (kernel convention) and whether moving, for
/// `activity::station`.
pub fn stand(feed: &Feed, i: usize) -> Option<(Vec3, f64, bool)> {
    let spot = place(feed, i)?;
    if let Some((at, toward)) = coming_out(feed, i, &spot) {
        let heading = f64::from(std::f32::consts::FRAC_PI_2 - toward.x.atan2(toward.z));
        return Some((at, heading, true));
    }
    let mut at = spot.at;
    if spot.seat {
        // The figure is lowered onto a bench of the hall yard's height
        // above its own origin: put that origin where this seat's top
        // comes out right.
        at.y -= crate::interior::FLOOR + crate::hall_yard::BENCH;
    }
    let heading = f64::from(std::f32::consts::FRAC_PI_2 - spot.face.x.atan2(spot.face.z));
    Some((at, heading, false))
}

/// Metres walked in an island minute, as elsewhere about the house.
const PACE: f32 = 60.;

/// The minute the task took its doer out of the door: the start of the
/// hour, or the point in a sweep or a wash where it moves outside
/// (`sim_core::doorstep`).
fn began(a: &Pose) -> f64 {
    match a.yard {
        Some(Doorstep::Sweep | Doorstep::PegOut) => {
            a.start as f64 + (a.end - a.start) as f64 * 0.62
        }
        _ => a.start as f64,
    }
}

/// Still on the way from the door to the place: where they are on the
/// ground and which way they are walking.
fn coming_out(feed: &Feed, i: usize, spot: &Spot) -> Option<(Vec3, Vec3)> {
    let a = &feed.view.poses[i];
    let walked = (feed.view.visual_time() - began(a)) as f32 * PACE;
    let (step, out) = crate::snow::doorstep(feed, a.room);
    let path = [step - out * 1.2, step, spot.at.with_y(step.y)];
    let mut left = walked.max(0.);
    for leg in path.windows(2) {
        let run = leg[1] - leg[0];
        let length = run.with_y(0.).length();
        if left < length {
            let mut at = leg[0] + run * (left / length);
            at.y = crate::roadbed::ground(feed, f64::from(at.x), f64::from(at.z));
            return Some((at, run.with_y(0.).normalize_or_zero()));
        }
        left -= length;
    }
    None
}

/// Sitting on the seat by their door.
pub fn seated(feed: &Feed, i: usize) -> bool {
    feed.view.poses.get(i).is_some_and(|a| a.yard.is_some())
        && place(feed, i).is_some_and(|s| s.seat && coming_out(feed, i, &s).is_none())
}

/// The arm of someone sitting out: hands in the lap, or busy in it.
pub fn arm(a: &Pose, phase: f32, side: f32) -> Option<f32> {
    match a.yard? {
        Doorstep::Air => Some(-0.35),
        // Needles, a knife, a rag: small work held up in front.
        Doorstep::Handwork(_) | Doorstep::Mend | Doorstep::Tools => {
            Some(-0.78 + 0.07 * (phase * 4.6 + side * 1.7).sin() + 0.03 * (phase * 1.1).sin())
        }
        _ => None,
    }
}

/// The line `labour` reads for the work of someone on their feet in the yard.
pub fn script(room: usize, task: Doorstep) -> Option<&'static str> {
    match task {
        Doorstep::Sweep => Some("sweep"),
        // The hammer swings while the bot holds a board still.
        Doorstep::Patch => crate::shed::hammering(room).then_some("hammered"),
        Doorstep::PegOut => Some("sorted"),
        Doorstep::Potter => {
            let all = spots(room);
            let what = wanted(task, room).iter().find(|what| all.iter().any(|s| s.what == **what))?;
            Some(match what {
                Use::Skiff => "scraped",
                Use::Pots => "mended a handcart",
                _ => "sorted",
            })
        }
        _ => None,
    }
}

/// What they are doing, for captions: "is ...".
pub fn doing(d: &Content, a: &Pose) -> Option<String> {
    if !outdoors(d, a) {
        return None;
    }
    let all = spots(a.room);
    let seat = if all.iter().any(|s| s.what == Use::Bench) { "bench by the door" } else { "step" };
    Some(match a.yard? {
        // A talk says what it is about itself.
        Doorstep::Word => return None,
        Doorstep::Sweep => "is sweeping the dust out over the step".into(),
        Doorstep::PegOut => "is pegging out the washing".into(),
        Doorstep::Mend => format!("is mending on the {seat}"),
        Doorstep::Tools => format!("is oiling and whetting tools on the {seat}"),
        Doorstep::Handwork(h) => {
            let hobby = d.hobby(h);
            if hobby.key == "comics" {
                format!("is reading a comic on the {seat}")
            } else {
                format!("has taken the {} out to the {seat}", hobby.name)
            }
        }
        Doorstep::Air => format!("is sitting out on the {seat}, watching the lane"),
        Doorstep::Patch => "is boarding up the hole in the shed".into(),
        Doorstep::Potter => {
            match wanted(Doorstep::Potter, a.room).iter().find(|what| all.iter().any(|s| s.what == **what)) {
                Some(Use::Rack) => "is turning the fish on the drying rack",
                Some(Use::Skiff) => "is scraping down the skiff in the yard",
                Some(Use::Pots) => "is seeing to the pots and line in the yard",
                Some(Use::Drums) => "is restacking boards in the yard",
                Some(Use::Shed) => "is sorting out the shed",
                _ => "is out in the yard",
            }
            .into()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_task_has_somewhere_to_be_done_and_seats_are_for_sitting() {
        for task in [Doorstep::Mend, Doorstep::Tools, Doorstep::Handwork(0), Doorstep::Air, Doorstep::Word] {
            assert!(wanted(task, 3).iter().all(|u| matches!(u, Use::Bench | Use::Box)));
            assert!(script(3, task).is_none(), "{task:?} is done sitting");
        }
        for task in [Doorstep::Sweep, Doorstep::PegOut, Doorstep::Potter] {
            assert!(!task.seated());
            assert!(!wanted(task, 3).is_empty());
        }
        // Sweeping reads as sweeping for `labour`.
        assert_eq!(crate::labour::read(script(0, Doorstep::Sweep).unwrap())[0], Some(crate::labour::Motion::Sweep));
    }

    #[test]
    fn a_plot_marks_a_seat_and_a_path_at_every_planned_door() {
        use crate::plot::{Lot, plan};
        for key in ["reach-tern", "reach-glass", "reach-reed", "reach-east", "reach-west", "bay-a", "bay-b"] {
            let lot = Lot {
                key,
                w: 20.,
                l: 14.,
                h: 3.8,
                door_x: 0.,
                paint: 0xa5372b,
                roofing: crate::exterior::TAR,
                walling: crate::cladding::Finish::Lapped,
                wear: 0.4,
                pitch: 35_f32.to_radians(),
                sunny: 1.,
                pitched: true,
                entry: false,
            };
            let (_, marks) = plan(&lot, &mut |_, _, _| true);
            let seats = marks.iter().filter(|m| matches!(m.what, Use::Bench | Use::Box)).count();
            assert!(seats >= 1, "{key} has nowhere to sit out");
            assert!(marks.iter().any(|m| m.what == Use::Path));
            for m in &marks {
                // Seats are out in front of the wall; nobody stands inside the house.
                assert!(m.at.z > 7. || m.at.z < -7. || m.at.x.abs() > 10., "{key} {m:?}");
                assert!((m.face.length() - 1.).abs() < 1e-3);
            }
        }
    }
}
