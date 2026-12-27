//! The work a shift's own line names, done with the whole body.
//!
//! A duty says what was done in its line: "kneaded and shaped the morning
//! dough", "split dry boards down to stove length", "raked clams on the
//! flats". That line is the only script. Its verbs are read for a motion,
//! the motion says where the two hands are and how far the back is bent at
//! each moment of a stroke, and both arms are solved to those hands, so a
//! broom is held by two hands on one shaft and its head stays on the floor.
//! A household chore and a few pastimes are read the same way.
//!
//! Nobody works like a machine: each resident keeps their own tempo, and
//! every so often straightens up, leans on the handle and wipes their brow
//! or puts a hand to the small of their back.
use crate::bridge::*;
use bevy::prelude::*;
use sim_core::{Act, Content};
use std::f32::consts::{PI, TAU};

/// One kind of bodily work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    Knead,
    Hammer,
    Split,
    File,
    Stir,
    Wipe,
    Sweep,
    Rake,
    Sort,
    Chop,
    Haul,
    Paint,
    Tinker,
    Water,
    /// Clay coming up between two hands on a wheel.
    Throw,
    /// Small tiles set one at a time into a tray.
    Tile,
    /// A roller taken from the ink to the sheet.
    Print,
    /// A rasp at a figure.
    Carve,
    /// A brush at a small canvas propped on the table.
    Easel,
}

/// What is in the working hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Implement {
    Hammer,
    Axe,
    File,
    Ladle,
    Rag,
    Broom,
    Rake,
    Knife,
    Brush,
    Spanner,
    Can,
    Roller,
}

impl Motion {
    /// Seconds one stroke takes at an ordinary pace.
    fn period(self) -> f32 {
        match self {
            Motion::Knead => 1.3,
            Motion::Hammer => 1.25,
            Motion::Split => 2.4,
            Motion::File => 0.85,
            Motion::Stir => 1.5,
            Motion::Wipe => 1.7,
            Motion::Sweep => 1.6,
            Motion::Rake => 2.0,
            Motion::Sort => 2.2,
            Motion::Chop => 0.36,
            Motion::Haul => 0.9,
            Motion::Paint => 1.9,
            Motion::Tinker => 1.0,
            Motion::Water => 3.2,
            Motion::Throw => 2.6,
            Motion::Tile => 2.2,
            Motion::Print => 1.7,
            Motion::Carve => 0.85,
            Motion::Easel => 1.9,
        }
    }

    pub fn implement(self) -> Option<Implement> {
        Some(match self {
            Motion::Hammer => Implement::Hammer,
            Motion::Split => Implement::Axe,
            Motion::File => Implement::File,
            Motion::Stir => Implement::Ladle,
            Motion::Wipe => Implement::Rag,
            Motion::Sweep => Implement::Broom,
            Motion::Rake => Implement::Rake,
            Motion::Chop => Implement::Knife,
            Motion::Paint => Implement::Brush,
            Motion::Tinker => Implement::Spanner,
            Motion::Water => Implement::Can,
            Motion::Print => Implement::Roller,
            Motion::Carve => Implement::File,
            Motion::Easel => Implement::Brush,
            Motion::Knead | Motion::Sort | Motion::Haul | Motion::Throw | Motion::Tile => {
                return None;
            }
        })
    }
}

/// The start of a clause, and the work it names.
const VERBS: [(&str, Motion); 64] = [
    // What is made sitting at a spare table in the shop.
    ("at the wheel", Motion::Throw),
    ("mosaics", Motion::Tile),
    ("printing", Motion::Print),
    ("sculpture", Motion::Carve),
    ("at the easel", Motion::Easel),
    ("cooking", Motion::Chop),
    ("knead", Motion::Knead),
    ("rolled", Motion::Knead),
    ("potted", Motion::Knead),
    ("ground", Motion::Knead),
    ("hammered", Motion::Hammer),
    ("caulked", Motion::Hammer),
    ("split", Motion::Split),
    ("filed", Motion::File),
    ("scraped", Motion::File),
    ("cooked", Motion::Stir),
    ("roasted", Motion::Stir),
    ("boiled", Motion::Stir),
    ("kept the stew", Motion::Stir),
    ("kept the broth", Motion::Stir),
    ("kept the pot", Motion::Stir),
    ("wiped", Motion::Wipe),
    ("washed", Motion::Wipe),
    ("cleaned", Motion::Wipe),
    ("brushed", Motion::Wipe),
    ("swept", Motion::Sweep),
    ("raked", Motion::Rake),
    ("forked", Motion::Rake),
    ("weeded", Motion::Rake),
    ("sorted", Motion::Sort),
    ("graded", Motion::Sort),
    ("sampled", Motion::Sort),
    ("iced", Motion::Sort),
    ("boxed", Motion::Sort),
    ("unpacked", Motion::Sort),
    ("restocked", Motion::Sort),
    ("shelved", Motion::Sort),
    ("stacked", Motion::Sort),
    ("repacked", Motion::Sort),
    ("set out", Motion::Sort),
    ("cleared", Motion::Sort),
    ("prepped", Motion::Chop),
    ("prepared", Motion::Chop),
    ("cut ", Motion::Chop),
    ("trimmed", Motion::Chop),
    ("hauled a", Motion::Haul),
    ("rigged", Motion::Haul),
    ("handled lines", Motion::Haul),
    ("painted", Motion::Paint),
    ("chalked", Motion::Paint),
    ("tuned", Motion::Tinker),
    ("tested", Motion::Tinker),
    ("wired", Motion::Tinker),
    ("welded", Motion::Tinker),
    ("turned a part", Motion::Tinker),
    ("greased", Motion::Tinker),
    ("bled", Motion::Tinker),
    ("recalibrated", Motion::Tinker),
    ("mended a handcart", Motion::Tinker),
    ("watered", Motion::Water),
    // Pastimes and chores, by their own names.
    ("baking", Motion::Knead),
    ("pottery", Motion::Knead),
    ("gardening", Motion::Rake),
    ("sweep", Motion::Sweep),
];

/// The work a line names, in the order it names it: at most two kinds.
pub fn read(line: &str) -> [Option<Motion>; 2] {
    let mut found = [None; 2];
    let mut n = 0;
    for clause in line.split(" and ") {
        let hit = VERBS.iter().find(|(word, _)| clause.starts_with(word)).map(|v| v.1).or_else(|| {
            clause.contains("with a spanner").then_some(Motion::Tinker)
        });
        if let Some(motion) = hit
            && n < 2
            && found[0] != Some(motion)
        {
            found[n] = Some(motion);
            n += 1;
        }
    }
    found
}

/// The line that says what this resident is doing with their hands, if
/// their hands are free to do it.
fn script<'a>(
    d: &'a Content,
    a: &Pose,
    job: Option<crate::activity::CounterJob>,
) -> Option<&'a str> {
    if a.seat.is_some()
        || a.hand_object.is_some()
        || a.bench.is_some()
        || a.load.is_some()
        || a.order.is_some()
        || a.chisel_lesson.is_some()
        || a.road_patch.is_some()
        || a.exercise.is_some()
        || a.umbrella_open
        || a.partner.is_some()
        || a.work_tool.is_some()
    {
        return None;
    }
    if a.nook.is_some() {
        return crate::nook::script(a);
    }
    if let Some(task) = a.yard.filter(|_| crate::yard::outdoors(d, a)) {
        return crate::yard::script(a.room, task);
    }
    if let Some(chore) = a.chore {
        return match d.chores[chore].kind.as_str() {
            "sweep" => Some("sweep"),
            "mend" => Some("mended a handcart"),
            "maintain" => Some("filed"),
            "tidy" | "straighten" | "store" => Some("sorted"),
            _ => None,
        };
    }
    match a.act {
        Act::Work => {
            if let Some(job) = job {
                return job.line();
            }
            let duty = &d.duties[a.duty?];
            // Paper is filed at a desk with a pen, not a rasp.
            (matches!(duty.stance.as_str(), "bench" | "rounds")
                && !crate::activity::cafe_server(d, a))
            .then_some(duty.line.as_str())
        }
        Act::Personal => {
            let key = d.hobby(a.hobby?).key.as_str();
            // Sat at a table there is room for the wheel, the tray or the
            // canvas; standing somewhere else the hands only knead.
            if crate::occupancy::crafting(a) {
                return match key {
                    "pottery" => Some("at the wheel"),
                    "painting" | "sketching" => Some("at the easel"),
                    "baking" | "mosaics" | "printing" | "sculpture" | "cooking" => Some(key),
                    _ => None,
                };
            }
            matches!(key, "baking" | "pottery" | "gardening").then_some(key)
        }
        _ => None,
    }
}

/// The bodily work this resident is at, once they have stopped walking.
#[cfg(test)]
pub fn of(d: &Content, a: &Pose, now: f64, id: usize) -> Option<Motion> {
    at_job(d, a, now, id, None)
}

/// The same, for someone a shop's counter has given a place of their own.
fn at_job(
    d: &Content,
    a: &Pose,
    now: f64,
    id: usize,
    job: Option<crate::activity::CounterJob>,
) -> Option<Motion> {
    let found = read(script(d, a, job)?);
    // Someone with two things to do goes from one to the other and back.
    let turn = ((now / 26.) as usize + id) % 2;
    found[turn].or(found[0])
}

/// How much higher and further out the hands work for someone sat at a
/// dining table than for someone stood at a bench, in arm lengths: the
/// shoulders have come down and the boards are a reach away.
fn seated(arm: f32, hip: f32) -> Vec3 {
    use crate::furniture::{CHAIR_CUSHION, DINING_TOP, DRAWN_IN};
    let shoulders = CHAIR_CUSHION - hip + STANDS * arm;
    Vec3::new(
        0.,
        ((DINING_TOP - shoulders) / arm - BENCH + SEAT_TUNE.y).clamp(-0.2, 0.9),
        ((0.63 - DRAWN_IN) / arm - SEAT_TUNE.z).clamp(0., 0.5),
    )
}
/// The hands a little over the boards, and how far in front of the body a
/// bench's edge is taken to be.
const SEAT_TUNE: Vec3 = Vec3::new(0., 0.1, 0.28);

/// A shop counter is higher than a bench: where its top is for someone
/// with an arm this long.
fn at_counter(arm: f32) -> Vec3 {
    Vec3::new(
        0.,
        ((crate::furniture::COUNTER_TOP - STANDS * arm) / arm - BENCH + 0.06).clamp(0., 0.9),
        0.1,
    )
}

/// The length of each resident's arm as it is drawn, in metres, learned
/// from the hand when their work is first set out.
static ARMS: std::sync::Mutex<Option<std::collections::HashMap<usize, f32>>> =
    std::sync::Mutex::new(None);

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Where the body is at one moment of a stroke. Places are in arm lengths
/// from the point between the shoulders of someone standing straight: x
/// toward the working hand, y up, z forward. The cast's arms are short: a
/// bench top is near -0.7 and the ground near -2.4.
#[derive(Clone, Copy, Debug)]
struct Shape {
    /// How far the back is bent forward, radians.
    stoop: f32,
    /// Turn of the whole body toward the working hand, radians.
    twist: f32,
    /// The working hand and the other one.
    hand: Vec3,
    other: Vec3,
    /// Which way the implement's shaft and its face point.
    axis: Vec3,
    face: Vec3,
}

const GROUND: f32 = -2.4;
const BENCH: f32 = -0.7;
/// Half the width of the shoulders, and the waist the back bends at.
const SHOULDER: f32 = 0.33;
const WAIST: Vec3 = Vec3::new(0., -0.7, 0.);
/// From the working hand down the shaft to a broom's or a rake's head.
const SHAFT: f32 = 1.7;
const HIP: Vec3 = Vec3::new(-0.4, -0.74, 0.02);

/// A long handle with its head at `ground`, leaning toward `top`: the
/// working hand low on the shaft and the other above it.
fn shafted(ground: Vec3, top: Vec3) -> (Vec3, Vec3, Vec3) {
    let axis = (top - ground).normalize();
    let hand = ground + axis * SHAFT;
    (hand, hand + axis * 0.46, axis)
}

fn shape(motion: Motion, t: f32, n: u64) -> Shape {
    let wave = (t * TAU).sin();
    let half = 0.5 - 0.5 * (t * TAU).cos();
    let up = Vec3::Y;
    match motion {
        Motion::Knead => {
            let lag = 0.5 - 0.5 * ((t - 0.12) * TAU).cos();
            Shape {
                stoop: 0.2 + 0.14 * half,
                twist: 0.05 * wave * if n % 2 == 0 { 1. } else { -1. },
                hand: Vec3::new(0.16, BENCH - 0.03 * half, 0.42 + 0.22 * half),
                other: Vec3::new(-0.16, BENCH - 0.03 * lag, 0.40 + 0.22 * lag),
                axis: up,
                face: Vec3::Z,
            }
        }
        Motion::Hammer => {
            // Up slowly, down in a tenth of the stroke, and a small bounce.
            let lift = if t < 0.55 {
                ss(0., 0.55, t)
            } else if t < 0.67 {
                1. - ((t - 0.55) / 0.12).powi(2)
            } else {
                0.07 * (1. - (t - 0.67) / 0.33) * ((t - 0.67) * 28.).sin().abs()
            };
            let lean = 1.75 - 1.6 * lift;
            Shape {
                stoop: 0.3 - 0.24 * lift,
                twist: 0.12 * lift,
                hand: Vec3::new(0.22, -0.62, 0.5).lerp(Vec3::new(0.3, 0.48, 0.14), lift),
                other: Vec3::new(-0.18, BENCH, 0.5),
                axis: Vec3::new(0., lean.cos(), lean.sin()),
                face: Vec3::new(0., -0.6, 0.8),
            }
        }
        Motion::Split => {
            // Both hands over the head, down through the billet, and a tug
            // to free the blade.
            let lift = if t < 0.45 {
                ss(0., 0.45, t)
            } else if t < 0.55 {
                1.
            } else if t < 0.67 {
                1. - ((t - 0.55) / 0.12).powi(2)
            } else {
                0.05 * ss(0.78, 0.86, t) * (1. - ss(0.9, 1., t))
            };
            let lean = 2.0 - 2.35 * lift;
            let axis = Vec3::new(0., lean.cos(), lean.sin());
            let hand = Vec3::new(0.1, -0.8, 0.55).lerp(Vec3::new(0.12, 0.72, 0.1), lift);
            Shape {
                stoop: 0.5 - 0.47 * lift,
                twist: 0.,
                hand,
                other: hand - axis * 0.28 - Vec3::X * 0.12,
                axis,
                face: Vec3::new(0., -0.5, 1.),
            }
        }
        Motion::File => Shape {
            stoop: 0.26 + 0.04 * wave,
            twist: 0.04 * wave,
            hand: Vec3::new(0.2, -0.64, 0.5 + 0.14 * wave),
            other: Vec3::new(-0.14, -0.66, 0.52),
            axis: Vec3::new(-0.25, -0.05, 1.).normalize(),
            face: up,
        },
        Motion::Stir => {
            let round = Vec3::new(0.1 + 0.11 * (t * TAU).cos(), -0.42, 0.6 + 0.11 * wave);
            // Every fifth turn of the spoon is a taste.
            let taste = if n % 5 == 4 { ss(0., 0.3, t) * (1. - ss(0.75, 1., t)) } else { 0. };
            Shape {
                stoop: 0.14 - 0.1 * taste,
                twist: 0.,
                hand: round.lerp(Vec3::new(0.16, 0.3, 0.42), taste),
                other: HIP,
                axis: Vec3::new(0., 1., 0.1).lerp(Vec3::new(0.3, 0.45, 0.75), taste).normalize(),
                face: Vec3::Z,
            }
        }
        Motion::Wipe => Shape {
            stoop: 0.3 + 0.05 * wave.abs(),
            twist: 0.12 * wave,
            hand: Vec3::new(0.08 + 0.34 * wave, BENCH - 0.01, 0.5 + 0.07 * (t * 2. * TAU).sin()),
            other: Vec3::new(-0.32, BENCH - 0.01, 0.38),
            axis: up,
            face: Vec3::Z,
        },
        Motion::Sweep => {
            // Across the floor on the bristles, and back with the head up.
            let (across, lift) = if t < 0.65 {
                (ss(0., 0.65, t), 0.)
            } else {
                (1. - ss(0.65, 1., t), 0.12 * ((t - 0.65) / 0.35 * PI).sin())
            };
            let (hand, other, axis) = shafted(
                Vec3::new(0.45 - 0.75 * across, GROUND + lift, 0.62),
                Vec3::new(-0.1, -0.22, 0.3),
            );
            Shape { stoop: 0.2, twist: 0.22 * (0.5 - across), hand, other, axis, face: Vec3::X }
        }
        Motion::Rake => {
            let (pull, lift) = if t < 0.6 {
                (ss(0., 0.6, t), 0.)
            } else {
                (1. - ss(0.6, 1., t), 0.14 * ((t - 0.6) / 0.4 * PI).sin())
            };
            let (hand, other, axis) = shafted(
                Vec3::new(0.12, GROUND + lift, 1.05 - 0.45 * pull),
                Vec3::new(-0.08, -0.3, 0.25),
            );
            Shape {
                stoop: 0.34 - 0.14 * pull,
                twist: 0.05 * wave,
                hand,
                other,
                axis,
                face: Vec3::new(0., -1., -0.3),
            }
        }
        Motion::Sort => {
            // One hand at a time: to the pile, up and over to the side,
            // and back. Every sixth piece is held up and looked at.
            let side = if n % 2 == 0 { 1. } else { -1. };
            let rest = |s: f32| Vec3::new(s * 0.2, BENCH, 0.42);
            let pile = Vec3::new(side * 0.14, BENCH - 0.01, 0.56);
            let look = n % 6 == 5;
            let aside = if look {
                Vec3::new(side * 0.1, -0.08, 0.36)
            } else {
                Vec3::new(side * 0.5, -0.64, 0.3)
            };
            let over = ss(0.2, 0.65, t);
            let busy = if t < 0.2 {
                rest(side).lerp(pile, ss(0., 0.2, t))
            } else if t < 0.75 {
                pile.lerp(aside, over) + up * 0.14 * (over * PI).sin()
            } else {
                aside.lerp(rest(side), ss(0.75, 1., t))
            };
            let back = over * (1. - ss(0.75, 1., t));
            let (hand, other) = if side > 0. { (busy, rest(-1.)) } else { (rest(1.), busy) };
            Shape {
                stoop: 0.2 - if look { 0.14 } else { 0.06 } * back,
                twist: if look { 0. } else { side * 0.16 * back },
                hand,
                other,
                axis: up,
                face: Vec3::Z,
            }
        }
        Motion::Chop => {
            // Seven cuts along the board, then the knife scrapes them aside.
            let cut = n % 8;
            let (x, y) = if cut == 7 {
                (0.05 + 0.33 * ss(0.1, 0.9, t), -0.64)
            } else {
                (0.27 - 0.03 * cut as f32, -0.56 - 0.1 * half.powf(0.6))
            };
            Shape {
                stoop: 0.27,
                twist: 0.,
                hand: Vec3::new(x, y, 0.5),
                other: Vec3::new(x - 0.22, BENCH - 0.01, 0.5),
                axis: Vec3::new(-0.3, -0.12, 1.).normalize(),
                face: Vec3::NEG_Y,
            }
        }
        Motion::Haul => {
            // Hand over hand: each reaches out as the other comes in.
            let pull = |phase: f32, side: f32| {
                let phase = phase.fract();
                let out = Vec3::new(side * 0.1, -0.3, 0.72);
                let home = Vec3::new(side * 0.2, -0.72, 0.12);
                if phase < 0.5 {
                    out.lerp(home, ss(0., 0.5, phase))
                } else {
                    let reach = ss(0.5, 1., phase);
                    home.lerp(out, reach) + up * 0.1 * (reach * PI).sin()
                }
            };
            let phase = ((n % 2) as f32 + t) / 2.;
            Shape {
                stoop: 0.1 + 0.07 * (phase * 2. * TAU).cos(),
                twist: 0.18 * (phase * TAU).sin(),
                hand: pull(phase, 1.),
                other: pull(phase + 0.5, -1.),
                axis: up,
                face: Vec3::Z,
            }
        }
        Motion::Paint => {
            // Three strokes down the work, and the fourth goes to the pot.
            let dip = if n % 4 == 3 { ss(0., 0.35, t) * (1. - ss(0.65, 1., t)) } else { 0. };
            Shape {
                stoop: 0.04 + 0.1 * half + 0.16 * dip,
                twist: -0.2 * dip,
                hand: Vec3::new(0.22, 0.28 - 0.62 * half, 0.62).lerp(Vec3::new(-0.2, -0.56, 0.3), dip),
                other: Vec3::new(-0.3, -0.62, 0.2),
                axis: Vec3::new(0., 0.45, 1.).lerp(Vec3::new(-0.2, -1., 0.2), dip).normalize(),
                face: up,
            }
        }
        Motion::Tinker => {
            // Close over the work with the spanner going; now and then
            // back off it for a look.
            let look = if n % 7 == 6 { ss(0., 0.3, t) * (1. - ss(0.7, 1., t)) } else { 0. };
            let turn = 0.7 * wave * (1. - look);
            Shape {
                stoop: 0.36 + 0.02 * wave - 0.22 * look,
                twist: 0.,
                hand: Vec3::new(0.14, -0.6 - 0.12 * look, 0.5 - 0.1 * look),
                other: Vec3::new(-0.14, -0.64, 0.5),
                axis: Vec3::new(turn.sin(), turn.cos(), 0.25).normalize(),
                face: Vec3::Z,
            }
        }
        Motion::Throw => {
            // Both hands round the clay, drawn slowly up the wall of the
            // pot and let down again; every fourth pull is a wet thumb
            // pressed into the rim.
            let rim = if n % 4 == 3 { ss(0.1, 0.4, t) * (1. - ss(0.7, 0.95, t)) } else { 0. };
            let up_wall = 0.05 + 0.2 * half;
            Shape {
                stoop: 0.3 + 0.05 * half,
                twist: 0.,
                hand: Vec3::new(0.14 - 0.08 * rim, BENCH + up_wall + 0.1 * rim, 0.52),
                other: Vec3::new(-0.14, BENCH + up_wall, 0.52),
                axis: up,
                face: Vec3::Z,
            }
        }
        Motion::Tile => shape(Motion::Sort, t, n),
        Motion::Print => shape(Motion::Wipe, t, n),
        Motion::Carve => {
            let mut s = shape(Motion::File, t, n);
            // Turned in the other hand every few strokes, and blown on.
            let look = if n % 9 == 8 { ss(0., 0.3, t) * (1. - ss(0.7, 1., t)) } else { 0. };
            s.hand = s.hand.lerp(Vec3::new(0.3, -0.5, 0.3), look) + up * 0.2;
            s.other += up * 0.14;
            s.stoop -= 0.1 * look;
            s
        }
        Motion::Easel => {
            let mut s = shape(Motion::Paint, t, n);
            // A small canvas: shorter strokes than a wall wants, and now
            // and then sat back from it to look.
            s.hand.y = s.hand.y * 0.55 - 0.3;
            if n % 7 == 6 {
                let back = ss(0., 0.3, t) * (1. - ss(0.7, 1., t));
                s.stoop -= 0.12 * back;
                s.hand = s.hand.lerp(Vec3::new(0.3, -0.6, 0.3), back);
            }
            s
        }
        Motion::Water => Shape {
            stoop: 0.1,
            twist: 0.35 * wave,
            hand: Vec3::new(0.3, -0.62, 0.58),
            other: HIP,
            axis: Vec3::new(0., 0.88, 0.48),
            face: Vec3::new(0., -0.48, 0.88),
        },
    }
}

/// Straightened up for a moment: the implement let down, a long handle
/// leant on, and the free hand to the brow or the small of the back.
fn breather(motion: Motion, id: usize) -> Shape {
    let other = if id % 2 == 0 {
        Vec3::new(-0.1, 0.3, 0.2)
    } else {
        Vec3::new(-0.26, -0.72, -0.1)
    };
    let (hand, axis) = match motion {
        Motion::Sweep | Motion::Rake => (Vec3::new(0.32, GROUND + SHAFT, 0.3), Vec3::Y),
        Motion::Split => (Vec3::new(0.34, -0.9, 0.12), Vec3::new(0., -1., 0.25).normalize()),
        Motion::Knead | Motion::Sort | Motion::Haul | Motion::Throw | Motion::Tile => {
            (Vec3::new(0.36, -0.74, 0.02), Vec3::Y)
        }
        _ => (Vec3::new(0.34, -0.92, 0.06), Vec3::new(0., 0.3, 1.).normalize()),
    };
    Shape { stoop: 0.03, twist: 0., hand, other, axis, face: Vec3::Z }
}

/// One arm: the turn at the shoulder and the fold of the elbow.
#[derive(Clone, Copy, Debug)]
pub struct Limb {
    pub shoulder: Quat,
    pub fold: f32,
}

/// The arm whose hand is at `to` from its own shoulder, in arm lengths
/// (x to the side, y up, z forward). The upper arm and forearm are each
/// half an arm long and the elbow folds one way, so the hand's plane is
/// turned at the shoulder and the reach is solved in that plane.
pub fn limb(to: Vec3) -> Limb {
    let sweep = to.x.atan2(to.z.max(0.3));
    // Never behind the shoulder's own plane: an arm raised overhead stays
    // a little forward of straight up.
    let out = (to.x * sweep.sin() + to.z * sweep.cos()).max(0.03);
    let reach = out.hypot(to.y).clamp(0.2, 0.999);
    // The angle of the line to the hand, forward of straight down, and
    // how far each half stands off that line.
    let line = out.atan2(-to.y);
    let off = reach.acos();
    Limb {
        shoulder: Quat::from_rotation_y(sweep) * Quat::from_rotation_x(off - line),
        fold: -2. * off,
    }
}

impl Limb {
    /// Where the hand comes to, for checking the solution.
    #[cfg(test)]
    fn hand(&self) -> Vec3 {
        let half = Vec3::NEG_Y * 0.5;
        self.shoulder * (half + Quat::from_rotation_x(self.fold) * half)
    }

    fn forearm(&self) -> Quat {
        self.shoulder * Quat::from_rotation_x(self.fold)
    }
}

/// What one resident's body is doing for their work this frame.
#[derive(Clone, Copy, Debug)]
pub struct Acted {
    pub motion: Motion,
    pub stoop: f32,
    pub twist: f32,
    /// The other arm and the working arm.
    pub arms: [Limb; 2],
    /// The implement's turn in the working hand's own frame.
    pub held: Quat,
    /// Where the work is from where a bench would have it, in arm lengths.
    pub lift: Vec3,
}

/// Each resident's own pace, a little slower or faster than the next.
fn tempo(id: usize) -> f32 {
    0.86 + ((id * 37 + 11) % 29) as f32 / 29. * 0.3
}

/// The body at `now` seconds for resident `id`.
#[cfg(test)]
pub fn acted(motion: Motion, id: usize, now: f64) -> Acted {
    acted_at(motion, id, now, Vec3::ZERO)
}

/// The same, with the work `lift` away from where a bench would have it.
pub fn acted_at(motion: Motion, id: usize, now: f64, lift: Vec3) -> Acted {
    let beats = now * tempo(id) as f64 / motion.period() as f64 + id as f64 * 0.37;
    let (t, n) = (beats.fract() as f32, beats as u64);
    let mut s = shape(motion, t, n);
    s.hand += lift;
    s.other += lift;
    // Sat down, the back is bent from the seat and not from the heels.
    if lift != Vec3::ZERO {
        s.stoop *= 0.8;
    }
    // A breather every twenty seconds or so, at their own moment.
    let every = 17. + (id % 9) as f64;
    let since = (now + id as f64 * 5.3) % every;
    let rest = ss(0., 0.6, since as f32) * (1. - ss(2.4, 3.1, since as f32));
    if rest > 0. {
        let b = breather(motion, id);
        s = Shape {
            stoop: s.stoop + (b.stoop - s.stoop) * rest,
            twist: s.twist * (1. - rest),
            hand: s.hand.lerp(b.hand, rest),
            other: s.other.lerp(b.other, rest),
            axis: s.axis.lerp(b.axis, rest).normalize_or(Vec3::Y),
            face: s.face.lerp(b.face, rest),
        };
    }
    // The chest leans with the back, so a place in the room is somewhere
    // else for the shoulders.
    let lean = Quat::from_rotation_x(-s.stoop);
    let chest = |p: Vec3| lean * (p - WAIST) + WAIST;
    let arm = |p: Vec3, side: f32| limb(chest(p) - Vec3::X * side * SHOULDER);
    let arms = [arm(s.other, -1.), arm(s.hand, 1.)];
    let y = lean * s.axis;
    let z = lean * s.face;
    let z = (z - y * z.dot(y)).normalize_or(y.any_orthonormal_vector());
    let turned = Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z));
    Acted {
        motion,
        stoop: s.stoop,
        twist: s.twist,
        arms,
        held: arms[1].forearm().inverse() * turned,
        lift,
    }
}

/// A body put where something other than a stroke wants it (`haul`): the
/// back bent by `stoop`, turned by `twist`, and a hand at each place.
pub fn posed(stoop: f32, twist: f32, left: Vec3, right: Vec3) -> Acted {
    let lean = Quat::from_rotation_x(-stoop);
    let chest = |p: Vec3| lean * (p - WAIST) + WAIST;
    let arm = |p: Vec3, side: f32| limb(chest(p) - Vec3::X * side * SHOULDER);
    Acted {
        motion: Motion::Haul,
        stoop,
        twist,
        arms: [arm(left, -1.), arm(right, 1.)],
        held: Quat::IDENTITY,
        lift: Vec3::ZERO,
    }
}

/// The work each resident's body is doing, for the systems that pose it.
#[derive(Resource, Default)]
pub struct Labours(pub Vec<Option<Acted>>);

impl Labours {
    pub fn get(&self, id: usize) -> Option<&Acted> {
        self.0.get(id)?.as_ref()
    }
}

pub fn act(
    feed: Res<Feed>,
    view: Res<crate::View>,
    walking: Res<crate::activity::Walking>,
    cast: Option<Res<crate::cast::Scales>>,
    mut labours: ResMut<Labours>,
) {
    let d = &feed.data;
    let now = crate::tempo::seconds();
    labours.0.clear();
    labours.0.extend(feed.view.poses.iter().enumerate().map(|(i, a)| {
        let person = &d.people[i];
        // Bent for what a fall shook out of the hand.
        if let Some(bent) = crate::dropped::body(&feed, i) {
            return Some(bent);
        }
        // A crate carried between two people has their arms, walking or not.
        if let Some(carrying) = crate::haul::body(&feed, i) {
            return Some(carrying);
        }
        // So has a blanket folded between two.
        if let Some(folding) = crate::fold::body(&feed, i) {
            return Some(folding);
        }
        // And a long board with one of them at each end.
        if let Some(carrying) = crate::plank::body(&feed, i) {
            return Some(carrying);
        }
        // A load from work on the shoulder, or the cart it is in.
        if let Some(carrying) = crate::portage::body(&feed, i) {
            return Some(carrying);
        }
        // So has an armful of shopping, and picking one up off the road.
        if let Some(carrying) = crate::spill::body(&feed, i) {
            return Some(carrying);
        }
        // An arm at a gull, or both of them round the bowl.
        if let Some(shooing) = crate::snatch::body(&feed, i) {
            return Some(shooing);
        }
        // A paw down to somebody a tail has put on the ground.
        if let Some(tending) = crate::sweep::body(&feed, i) {
            return Some(tending);
        }
        // Arms out over the water at a landing, or hauling on the line.
        if let Some(astride) = crate::gangway::body(&feed, i) {
            return Some(astride);
        }
        // On the fall of a whip, or with a basket of fish in hand.
        if let Some(landing) = crate::landing::body(&feed, i) {
            return Some(landing);
        }
        // Arms out on the ice, or down to the ash on it.
        if let Some(sliding) = crate::ice::body(&feed, i) {
            return Some(sliding);
        }
        // A hand up for somebody met on the lane.
        if let Some(waving) = crate::passing::body(&feed, i) {
            return Some(waving);
        }
        // A bowl in one hand and a spoon in the other, with no chair to be had.
        if let Some(eating) = crate::standing_meal::body(&feed, i) {
            return Some(eating);
        }
        let job = crate::activity::counter_job(d, &feed.view.poses, i);
        if walking.0.get(i).copied().unwrap_or(false)
            // The Icons and the dragons have bodies of their own making.
            || person.machine.is_some()
            || crate::figure::resident_kind(d, person) == crate::figure::FigureKind::Dragon
        {
            return None;
        }
        // Whatever else has the body or the hands keeps them.
        if crate::tumble::busy(&feed, i)
            || view.rover.holding(i).is_some()
            || view.rover.stooping(i).is_some()
            || view.rover.wave_back(i).is_some()
            || crate::hydroponics::tending(&feed, i).is_some()
            || crate::laundry::washing(&feed.view, i).is_some()
            || crate::snow::arm(&feed, i, 1., now as f32).is_some()
            || crate::cords::arm(&feed, i, 1., now as f32).is_some()
            || crate::hall_yard::seat(d, a)
        {
            return None;
        }
        // In metres: the arm as drawn, and the hip the seat takes off.
        let size = cast.as_ref().and_then(|c| c.0.get(i).copied().flatten()).unwrap_or(1.);
        let arm = size
            * ARMS
                .lock()
                .ok()
                .and_then(|arms| arms.as_ref()?.get(&i).copied())
                .unwrap_or(0.62);
        let hip = size * cast.as_ref().and_then(|c| c.1.get(i).copied()).unwrap_or(0.7);
        let lift = if crate::occupancy::crafting(a) {
            seated(arm, hip)
        } else if job == Some(crate::activity::CounterJob::Wipe) {
            at_counter(arm)
        } else {
            Vec3::ZERO
        };
        Some(acted_at(at_job(d, a, now, i, job)?, i, now, lift))
    }));
}

type Piece = (u32, Vec3, Vec3, bool);

/// An implement's pieces in arm lengths, with the working hand at the
/// origin, the shaft along y and the face along z; `true` is a round one.
fn pieces(implement: Implement) -> Vec<Piece> {
    const WOOD: u32 = 0x8a6a44;
    const DARK: u32 = 0x4f3b2c;
    const STEEL: u32 = 0x8c979c;
    let p = |c: u32, at: [f32; 3], size: [f32; 3], round: bool| (c, Vec3::from(at), Vec3::from(size), round);
    match implement {
        Implement::Hammer => vec![
            p(WOOD, [0., 0.14, 0.], [0.05, 0.52, 0.05], true),
            p(STEEL, [0., 0.38, 0.01], [0.1, 0.1, 0.26], false),
        ],
        Implement::Axe => vec![
            p(WOOD, [0., 0.2, 0.], [0.075, 1.0, 0.075], true),
            p(STEEL, [0., 0.62, 0.13], [0.06, 0.26, 0.34], false),
            p(0xc9d0d2, [0., 0.62, 0.31], [0.03, 0.3, 0.04], false),
        ],
        Implement::File => vec![
            p(DARK, [0., -0.01, 0.], [0.065, 0.16, 0.065], true),
            p(0x5b6468, [0., 0.27, 0.], [0.055, 0.42, 0.018], false),
        ],
        Implement::Ladle => vec![
            p(STEEL, [0., -0.2, 0.], [0.03, 0.5, 0.03], true),
            p(STEEL, [0., -0.46, 0.04], [0.13, 0.07, 0.13], true),
        ],
        Implement::Rag => vec![p(0xd9cfb4, [0., -0.04, 0.03], [0.22, 0.045, 0.17], false)],
        Implement::Broom => vec![
            p(WOOD, [0., (0.62 - SHAFT) / 2., 0.], [0.07, SHAFT + 0.62, 0.07], true),
            p(DARK, [0., -SHAFT + 0.24, 0.], [0.6, 0.08, 0.13], false),
            p(0xc9a45c, [0., -SHAFT + 0.1, 0.], [0.66, 0.22, 0.11], false),
        ],
        Implement::Rake => {
            let mut all = vec![
                p(WOOD, [0., (0.62 - SHAFT) / 2., 0.], [0.07, SHAFT + 0.62, 0.07], true),
                p(STEEL, [0., -SHAFT + 0.05, 0.], [0.62, 0.06, 0.06], false),
            ];
            all.extend((0..6).map(|k| {
                p(STEEL, [k as f32 * 0.11 - 0.275, -SHAFT + 0.02, 0.08], [0.035, 0.04, 0.17], false)
            }));
            all
        }
        Implement::Knife => vec![
            p(DARK, [0., -0.02, 0.], [0.04, 0.15, 0.055], false),
            p(0xb9c2c6, [0., 0.2, 0.015], [0.012, 0.3, 0.08], false),
        ],
        Implement::Brush => vec![
            p(WOOD, [0., 0.08, 0.], [0.04, 0.32, 0.04], true),
            p(STEEL, [0., 0.25, 0.], [0.11, 0.04, 0.045], false),
            p(0x2f3b40, [0., 0.32, 0.], [0.11, 0.11, 0.04], false),
        ],
        Implement::Spanner => vec![
            p(STEEL, [0., 0.13, 0.], [0.045, 0.42, 0.02], false),
            p(STEEL, [0., 0.36, 0.], [0.11, 0.09, 0.025], false),
        ],
        Implement::Roller => vec![
            p(WOOD, [0., 0.02, 0.], [0.045, 0.2, 0.045], true),
            p(STEEL, [0., -0.1, 0.03], [0.02, 0.06, 0.02], false),
            p(0x1f2427, [0., -0.14, 0.03], [0.26, 0.075, 0.075], false),
        ],
        Implement::Can => vec![
            p(0x5f7f6a, [0., -0.16, 0.06], [0.24, 0.26, 0.24], true),
            p(0x5f7f6a, [0., -0.08, 0.3], [0.05, 0.05, 0.36], false),
            p(0x4b6654, [0., -0.07, 0.49], [0.1, 0.1, 0.03], false),
            p(0x4b6654, [0., 0.0, 0.02], [0.03, 0.03, 0.2], false),
        ],
    }
}

/// An implement in somebody's working hand.
#[derive(Component)]
pub struct Held(usize);

/// What is being worked on, standing in front of whoever works it.
#[derive(Component)]
pub struct Worked(usize);

/// The thing a stroke is done to, where it would otherwise be done to
/// thin air: the pot under the spoon, the dough, the board under the knife.
/// Places are in arm lengths from between the shoulders, as for a `Shape`,
/// and each thing is deep enough to stand in a counter top a little lower
/// than the hands expect.
fn worked(motion: Motion) -> Vec<Piece> {
    let p = |c: u32, at: [f32; 3], size: [f32; 3], round: bool| (c, Vec3::from(at), Vec3::from(size), round);
    match motion {
        Motion::Stir => vec![
            p(0x3d4347, [0.1, -0.72, 0.6], [0.56, 0.44, 0.56], true),
            p(0x596167, [0.1, -0.5, 0.6], [0.62, 0.04, 0.62], true),
            p(0x9a6a3a, [0.1, -0.495, 0.6], [0.5, 0.035, 0.5], true),
        ],
        Motion::Knead => vec![p(0xe9dcbd, [0., BENCH - 0.04, 0.52], [0.48, 0.16, 0.36], true)],
        Motion::Chop => vec![
            p(0xb98a58, [0.1, BENCH - 0.08, 0.5], [0.66, 0.08, 0.42], false),
            p(0x6f9a55, [0.0, BENCH - 0.02, 0.5], [0.2, 0.06, 0.1], false),
            p(0x8fb56a, [0.34, BENCH - 0.03, 0.52], [0.16, 0.04, 0.14], false),
        ],
        // A kick wheel's head, the pot on it and a bowl of slip.
        Motion::Throw => vec![
            p(0x5d6165, [0., BENCH - 0.07, 0.52], [0.52, 0.06, 0.52], true),
            p(0xa3613f, [0., BENCH + 0.07, 0.52], [0.25, 0.24, 0.25], true),
            p(0xb9744c, [0., BENCH + 0.2, 0.52], [0.3, 0.03, 0.3], true),
            p(0x6e3f2a, [0., BENCH + 0.212, 0.52], [0.2, 0.012, 0.2], true),
            p(0xd8d2c2, [-0.44, BENCH - 0.04, 0.6], [0.2, 0.1, 0.2], true),
        ],
        // A tray half filled, and the cup the loose tiles are in.
        Motion::Tile => {
            let mut all = vec![
                p(0x6b5138, [0., BENCH - 0.085, 0.58], [0.62, 0.04, 0.46], false),
                p(0xcfc6b0, [0., BENCH - 0.068, 0.58], [0.56, 0.02, 0.4], false),
                p(0x596167, [0.5, BENCH - 0.04, 0.34], [0.16, 0.1, 0.16], true),
            ];
            const TILES: [u32; 5] = [0x2f8c86, 0xe2b04e, 0xb5523a, 0x2f8c86, 0x3d5f8a];
            for k in 0..17 {
                let (col, row) = (k % 6, k / 6);
                all.push(p(
                    TILES[(k * 3 + row) % TILES.len()],
                    [col as f32 * 0.086 - 0.215, BENCH - 0.054, 0.44 + row as f32 * 0.086],
                    [0.074, 0.012, 0.074],
                    false,
                ));
            }
            all
        }
        // The ink slab, the sheet and what has come off the block so far.
        Motion::Print => vec![
            p(0x23292c, [-0.36, BENCH - 0.075, 0.5], [0.26, 0.03, 0.22], false),
            p(0xf1e9d4, [0.1, BENCH - 0.082, 0.54], [0.52, 0.014, 0.38], false),
            p(0x2c5b66, [0.1, BENCH - 0.073, 0.54], [0.34, 0.006, 0.24], false),
            p(0xf1e9d4, [0.1, BENCH - 0.069, 0.54], [0.2, 0.004, 0.1], false),
            p(0xf1e9d4, [0.52, BENCH - 0.08, 0.66], [0.3, 0.03, 0.26], false),
        ],
        // A figure on its block, and what has come off it.
        Motion::Carve => vec![
            p(0x5f5142, [0., BENCH - 0.06, 0.56], [0.3, 0.07, 0.26], false),
            p(0xd3cab4, [0., BENCH + 0.1, 0.56], [0.19, 0.28, 0.17], true),
            p(0xd3cab4, [0., BENCH + 0.29, 0.56], [0.15, 0.13, 0.14], true),
            p(0xd3cab4, [0.05, BENCH + 0.38, 0.56], [0.04, 0.09, 0.03], false),
            p(0xd3cab4, [-0.05, BENCH + 0.38, 0.56], [0.04, 0.09, 0.03], false),
            p(0xe4ddca, [0.24, BENCH - 0.085, 0.44], [0.07, 0.012, 0.05], false),
            p(0xe4ddca, [-0.2, BENCH - 0.085, 0.48], [0.05, 0.012, 0.06], false),
        ],
        // A canvas on a table easel, with a sea and a hill begun on it,
        // and the water jar.
        Motion::Easel => vec![
            p(0x8a6a44, [0.22, BENCH + 0.22, 0.78], [0.05, 0.66, 0.04], false),
            p(0x8a6a44, [0.22, BENCH - 0.06, 0.72], [0.56, 0.035, 0.1], false),
            p(0xf3eee0, [0.22, BENCH + 0.24, 0.73], [0.52, 0.56, 0.025], false),
            p(0x9fc3cf, [0.22, BENCH + 0.38, 0.715], [0.46, 0.2, 0.006], false),
            p(0x3f7f93, [0.22, BENCH + 0.17, 0.715], [0.46, 0.2, 0.006], false),
            p(0x6f8a4e, [0.12, BENCH + 0.3, 0.711], [0.2, 0.1, 0.006], false),
            p(0x596167, [-0.2, BENCH - 0.03, 0.3], [0.13, 0.12, 0.13], true),
        ],
        _ => vec![],
    }
}

/// How high the shoulders of the cast stand, in arm lengths.
const STANDS: f32 = 2.39;

/// Put the implement the work wants into the working hand, turn it with
/// the stroke, and take it away when the work is over.
pub fn equip(
    mut commands: Commands,
    labours: Res<Labours>,
    grips: Query<(Entity, &crate::activity::Grip, &Transform), Without<Held>>,
    mut held: Query<(Entity, &Held, &mut Transform)>,
    mut out: Local<std::collections::HashMap<usize, Implement>>,
    roots: Query<(Entity, &crate::scene::Figure)>,
    pieces_out: Query<(Entity, &Worked)>,
    mut set: Local<std::collections::HashMap<usize, Motion>>,
    mut stock: Local<Option<(Handle<Mesh>, Handle<Mesh>)>>,
    mut paints: Local<std::collections::HashMap<u32, Handle<StandardMaterial>>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let wanted = |id: usize| labours.get(id).and_then(|l| Some((l.motion.implement()?, l.held)));
    for (entity, Held(id), mut tr) in &mut held {
        match wanted(*id) {
            Some((implement, turn)) if out.get(id) == Some(&implement) => tr.rotation = turn,
            _ => {
                commands.entity(entity).despawn();
                out.remove(id);
            }
        }
    }
    for (entity, Worked(id)) in &pieces_out {
        if labours.get(*id).map(|l| l.motion) != set.get(id).copied() {
            commands.entity(entity).despawn();
            set.remove(id);
        }
    }
    if labours.0.iter().all(Option::is_none) {
        return;
    }
    let (cube, rod) = stock
        .get_or_insert_with(|| {
            (meshes.add(Cuboid::new(1., 1., 1.)), meshes.add(Cylinder::new(0.5, 1.)))
        })
        .clone();
    let mut paint = |colour: u32| {
        paints
            .entry(colour)
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: Color::srgb_u8((colour >> 16) as u8, (colour >> 8) as u8, colour as u8),
                    perceptual_roughness: 0.75,
                    metallic: if colour == 0x8c979c { 0.5 } else { 0. },
                    ..default()
                })
            })
            .clone()
    };
    for (grip, crate::activity::Grip(id), at) in &grips {
        let Some(work) = labours.get(*id) else { continue };
        let reach = at.translation.y.abs().max(0.3);
        if let Ok(mut arms) = ARMS.lock() {
            arms.get_or_insert_with(Default::default).insert(*id, reach);
        }
        // The thing worked on stands in front of the feet.
        let parts = worked(work.motion);
        if !parts.is_empty()
            && !set.contains_key(id)
            && let Some((root, _)) = roots.iter().find(|(_, figure)| figure.0 == *id)
        {
            set.insert(*id, work.motion);
            commands.entity(root).with_children(|body| {
                body.spawn((
                    Worked(*id),
                    Transform::from_translation((Vec3::Y * STANDS + work.lift) * reach)
                        .with_scale(Vec3::splat(reach)),
                    Visibility::Inherited,
                ))
                .with_children(|thing| {
                    for (colour, at, size, round) in parts {
                        thing.spawn((
                            Mesh3d(if round { rod.clone() } else { cube.clone() }),
                            MeshMaterial3d(paint(colour)),
                            Transform::from_translation(at).with_scale(size),
                        ));
                    }
                });
            });
        }
        let Some((implement, turn)) = wanted(*id) else { continue };
        if out.contains_key(id) {
            continue;
        }
        out.insert(*id, implement);
        // The hand hangs an arm's length below the shoulder. Something
        // held in one hand is drawn large enough to tell what it is from
        // across the yard; a long handle is as long as the stroke needs.
        let arm = at.translation.y.abs().max(0.3)
            * match implement {
                Implement::Broom | Implement::Rake | Implement::Axe => 1.,
                _ => 1.55,
            };
        commands.entity(grip).with_children(|hand| {
            hand.spawn((
                Held(*id),
                Transform::from_rotation(turn).with_scale(Vec3::splat(arm)),
                Visibility::Inherited,
            ))
            .with_children(|tool| {
                for (colour, at, size, round) in pieces(implement) {
                    tool.spawn((
                        Mesh3d(if round { rod.clone() } else { cube.clone() }),
                        MeshMaterial3d(paint(colour)),
                        Transform::from_translation(at).with_scale(size),
                    ));
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_read_for_the_work_it_names() {
        for (line, want) in [
            ("kneaded and shaped the morning dough", [Some(Motion::Knead), None]),
            ("hammered a bent part back true", [Some(Motion::Hammer), None]),
            ("split dry boards down to stove length", [Some(Motion::Split), None]),
            // The wood was split by someone else.
            ("turned the split wood on the drying racks", [None, None]),
            ("scraped and painted the tower ironwork", [Some(Motion::File), Some(Motion::Paint)]),
            ("watered and weeded the beds in the old gun ring", [Some(Motion::Water), Some(Motion::Rake)]),
            ("fetched stock from the rack and swept up the scale", [Some(Motion::Sweep), None]),
            ("raked clams on the flats below the quay", [Some(Motion::Rake), None]),
            ("kept the broth pot simmering for the wood carriers", [Some(Motion::Stir), None]),
            ("kept the listening watch", [None, None]),
            ("went round the mast stays with a spanner", [Some(Motion::Tinker), None]),
            ("sorted and trimmed the kelp on the tables", [Some(Motion::Sort), Some(Motion::Chop)]),
            ("wrote up patient notes", [None, None]),
            ("iced and boxed the fish", [Some(Motion::Sort), None]),
        ] {
            assert_eq!(read(line), want, "{line}");
        }
    }

    #[test]
    fn the_shipped_duties_give_many_kinds_of_work() {
        let mut kinds = std::collections::HashSet::new();
        let mut physical = 0;
        for file in std::fs::read_dir("../../content/craft/duties").unwrap() {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            let line = text.lines().find_map(|l| l.strip_prefix("line = \"")).unwrap();
            let found = read(line.trim_end_matches('"'));
            physical += found[0].is_some() as usize;
            kinds.extend(found.into_iter().flatten());
        }
        assert!(kinds.len() >= 13, "{kinds:?}");
        assert!(physical >= 50, "{physical}");
    }

    /// Who is at bodily work at one minute of the shipped island, and where.
    fn census(minute: u64) -> Vec<(usize, Motion, String, Vec3)> {
        let feed = Feed::at(42, minute);
        let d = &feed.data;
        let now = feed.view.visual_time();
        feed.view
            .poses
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let motion = of(d, a, now, i)?;
                let room = &d.rooms[a.room];
                let (at, _, walking) = crate::sample_pose(&feed, i);
                let person = &d.people[i];
                let why = [
                    (walking, "walking"),
                    (person.machine.is_some(), "machine"),
                    (crate::figure::resident_kind(d, person) == crate::figure::FigureKind::Dragon, "dragon"),
                    (crate::tumble::busy(&feed, i), "tumble"),
                    (crate::hydroponics::tending(&feed, i).is_some(), "hydroponics"),
                    (crate::laundry::washing(&feed.view, i).is_some(), "laundry"),
                    (crate::hall_yard::seat(d, a), "yard seat"),
                ]
                .iter()
                .filter(|w| w.0)
                .map(|w| w.1)
                .collect::<Vec<_>>()
                .join("+");
                Some((i, motion, format!("{} {} [{why}] {:?}", person.name, room.key, a.act), at))
            })
            .collect()
    }

    /// Day 6, 11:40: some twenty people have come to the co-op shop to
    /// make something. They sit at tables no meal is served to, apart,
    /// with the work in front of them, and nobody is ranked up behind the
    /// counter.
    #[test]
    fn people_making_things_in_the_shop_sit_down_to_it() {
        let feed = Feed::at(42, 7900);
        let d = &feed.data;
        let now = feed.view.visual_time();
        let shop = d.rooms.iter().position(|r| r.key == "reach-co-op-shop").unwrap();
        let size = Vec2::new(d.rooms[shop].width as f32, d.rooms[shop].depth as f32);
        let counter = crate::furniture::counter_at(size);
        let (mut sat, mut kinds, mut places) = (0, std::collections::HashSet::new(), Vec::new());
        let mut report = String::new();
        for (i, a) in feed.view.poses.iter().enumerate() {
            if a.room != shop || a.act != Act::Personal || a.hobby.is_none() {
                continue;
            }
            let (at, _, _) = crate::sample_pose(&feed, i);
            let local = crate::scene::facing(d, shop).inverse() * (at - crate::scene::center(&d.rooms[shop]));
            let motion = of(d, a, now, i);
            report += &format!(
                "{} {} crafting={} {motion:?} hand={:?} ({:.1}, {:.1})\n",
                d.people[i].name,
                d.hobby(a.hobby.unwrap()).key,
                crate::occupancy::crafting(a),
                a.hand_object,
                local.x,
                local.z
            );
            if crate::occupancy::crafting(a) {
                sat += 1;
                kinds.extend(motion);
                places.push(local);
                // Behind the counter is its end of the room, not a table
                // by the far wall that happens to stand level with it.
                assert!(local.z < counter.y - 1. || local.x < counter.x - 3., "{report}");
            }
        }
        let _ = std::fs::write("../../target/craft-tables-7900.txt", &report);
        assert!(sat >= 5, "{report}");
        assert!(kinds.len() >= 3, "{kinds:?}\n{report}");
        for (k, a) in places.iter().enumerate() {
            for b in &places[..k] {
                assert!(a.distance(*b) > 1.2, "{report}");
            }
        }
    }

    /// Five people were once ranked behind one till. The first keeps it and
    /// whoever else is on has the counter top, the shelf or the pot.
    #[test]
    fn one_till_and_the_rest_of_a_counter_to_keep() {
        // Who is on the counter at one minute moves with the island's
        // history: take the first of a few working hours that has it staffed.
        let (_, jobs) = [5060, 4980, 5160, 6420, 7900]
            .into_iter()
            .map(|minute| {
                let feed = Feed::at(42, minute);
                let d = &feed.data;
                let shop = d.rooms.iter().position(|r| r.key == "reach-co-op-shop").unwrap();
                let jobs: Vec<_> = (0..feed.view.poses.len())
                    .filter(|&i| feed.view.poses[i].room == shop)
                    .filter_map(|i| {
                        Some((crate::activity::counter_job(d, &feed.view.poses, i)?, crate::sample_pose(&feed, i).0))
                    })
                    .collect();
                (feed, jobs)
            })
            .find(|(_, jobs)| jobs.len() >= 2)
            .expect("the co-op counter is staffed at some working hour");
        use crate::activity::CounterJob::*;
        assert_eq!(jobs.iter().filter(|j| j.0 == Till).count(), 1, "{jobs:?}");
        for job in [Wipe, Shelf, Pot, Stock] {
            assert!(jobs.iter().filter(|j| j.0 == job).count() <= 1, "{jobs:?}");
        }
        for (k, a) in jobs.iter().enumerate() {
            for b in &jobs[..k] {
                assert!(a.1.distance(b.1) > 1.4, "{jobs:?}");
            }
        }
    }

    #[test]
    fn at_midday_the_island_is_at_many_kinds_of_work() {
        let all = census(4980);
        for minute in [5060, 5160] {
            let text: String = census(minute)
                .iter()
                .map(|(i, motion, what, at)| format!("{i} {motion:?} {what} ({:.1}, {:.1})\n", at.x, at.z))
                .collect();
            let _ = std::fs::write(format!("../../target/labour-census-{minute}.txt"), &text);
        }
        let text: String = all
            .iter()
            .map(|(i, motion, what, at)| format!("{i} {motion:?} {what} ({:.1}, {:.1})\n", at.x, at.z))
            .collect();
        let _ = std::fs::write("../../target/labour-census.txt", &text);
        let kinds: std::collections::HashSet<_> = all.iter().map(|w| w.1).collect();
        // The count moves by one or two with the island's history. It is
        // taken at eleven: at 12:20 those back from lunch are first out on
        // the lanes with the morning's loads, and walking is not counted.
        assert!(all.len() >= 10, "{text}");
        assert!(kinds.len() >= 5, "{text}");
    }

    #[test]
    fn an_arm_puts_its_hand_where_it_is_asked() {
        for to in [
            Vec3::new(0., -0.6, 0.5),
            Vec3::new(0.2, 0.4, 0.3),
            Vec3::new(-0.3, -0.5, 0.45),
            Vec3::new(0.05, -0.9, 0.1),
            Vec3::new(0.1, 0.1, 0.8),
        ] {
            let arm = limb(to);
            assert!(arm.hand().distance(to) < 0.05, "{to} {}", arm.hand());
            // The elbow only folds the one way.
            assert!(arm.fold <= 0.);
        }
        // Out of reach, the arm goes straight toward it.
        let far = limb(Vec3::new(0., -1., 2.));
        assert!(far.fold.abs() < 0.1);
        assert!(far.hand().normalize().dot(Vec3::new(0., -1., 2.).normalize()) > 0.99);
    }

    #[test]
    fn two_hands_stay_on_one_handle_and_the_head_on_the_ground() {
        for motion in [Motion::Sweep, Motion::Rake] {
            for k in 0..40 {
                let t = k as f32 / 40.;
                let s = shape(motion, t, 0);
                // Both hands lie on the shaft's own line.
                let along = (s.other - s.hand).normalize();
                assert!(along.dot(s.axis) > 0.999, "{motion:?} {t}");
                // The head, a shaft's length down from the working hand,
                // is on the ground or lifted a little on the way back.
                let head = s.hand - s.axis * SHAFT;
                assert!((GROUND - 0.001..GROUND + 0.15).contains(&head.y), "{motion:?} {t} {head}");
                // And both hands are within an arm's reach of their shoulders.
                for (hand, side) in [(s.hand, 1.), (s.other, -1.)] {
                    let lean = Quat::from_rotation_x(-s.stoop);
                    let from = lean * (hand - WAIST) + WAIST - Vec3::X * side * SHOULDER;
                    assert!(from.length() < 1.03, "{motion:?} {t} {}", from.length());
                }
            }
        }
    }

    #[test]
    fn every_stroke_is_whole_and_keeps_the_back_bent_the_right_way() {
        let all = [
            Motion::Knead, Motion::Hammer, Motion::Split, Motion::File, Motion::Stir,
            Motion::Wipe, Motion::Sweep, Motion::Rake, Motion::Sort, Motion::Chop, Motion::Haul,
            Motion::Paint, Motion::Tinker, Motion::Water,
        ];
        for motion in all {
            for id in [0, 7, 30] {
                let mut last: Option<Acted> = None;
                for k in 0..2400 {
                    let now = 5000. + k as f64 / 60.;
                    let a = acted(motion, id, now);
                    assert!((0.02..0.7).contains(&a.stoop), "{motion:?} {}", a.stoop);
                    assert!(a.held.is_finite() && a.arms.iter().all(|l| l.shoulder.is_finite()));
                    if let Some(was) = last {
                        // Nothing jumps between two frames, the fastest
                        // blow included.
                        for (now, before) in a.arms.iter().zip(&was.arms) {
                            let turned = now.shoulder.angle_between(before.shoulder);
                            assert!(turned < 0.9, "{motion:?} {id} {k} {turned}");
                        }
                        assert!((a.stoop - was.stoop).abs() < 0.12, "{motion:?} {k}");
                    }
                    last = Some(a);
                }
            }
        }
    }

    #[test]
    fn a_hammer_comes_down_faster_than_it_goes_up() {
        let height = |t: f32| shape(Motion::Hammer, t, 0).hand.y;
        assert!(height(0.55) > 0.25);
        assert!(height(0.68) < -0.5);
        // Half the stroke to raise it, an eighth to bring it down.
        assert!(height(0.3) < height(0.55) && height(0.3) > height(0.0));
    }

    #[test]
    fn nobody_works_in_step() {
        let a = acted(Motion::Knead, 3, 6000.);
        let b = acted(Motion::Knead, 4, 6000.);
        assert!((a.stoop - b.stoop).abs() > 1e-3 || a.arms[1].fold != b.arms[1].fold);
        assert!(tempo(3) != tempo(4));
    }
}
