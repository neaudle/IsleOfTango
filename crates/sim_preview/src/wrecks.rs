//! What is left out on the open ground round the ferry town: an aircraft
//! start cart sunk in the heather, the nose bogie of a transport with its
//! tyres stacked beside it by someone who never came back for them, and a
//! searchlight pit on the highest ground the bot can reach. Each still
//! holds one part worth having (`sim_core::bot_finds`), and nothing but
//! wheels and patience gets it home.
//!
//! Where they stand comes from the ground itself: every place the delivery
//! bot could drive to from the depot is found once, by the slopes its
//! wheels will hold, and the wrecks go where that ground is far from any
//! road or wall. So a wreck is always somewhere the bot can get to, and
//! never somewhere a road already goes.
use crate::infra::Soup;
use crate::{Feed, scene::color};
use bevy::prelude::*;
use rayon::prelude::*;
use sim_core::Fit;
use std::collections::BinaryHeap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::OnceLock;

const CELL: f32 = 4.;
/// How far from the depot the ground is searched, in cells each way.
const SPAN: i32 = 130;
/// The steepest pitch a laden stock bot holds, with a little in hand.
const GRADE: f32 = 0.27;
/// A wreck keeps this far from roads and from walls.
const QUIET: f32 = 28.;

const RUST: u32 = 0x6e4630;
const RUST_PALE: u32 = 0x8f6242;
const RUST_DARK: u32 = 0x4a3226;
const OLIVE: u32 = 0x5c6248;
const OLIVE_PALE: u32 = 0x7b8262;
const BRASS: u32 = 0xb08d4a;
const RUBBER: u32 = 0x25282a;
const RUBBER_GREY: u32 = 0x3b3d3c;
const ALLOY: u32 = 0xa9aba6;
const ALLOY_DARK: u32 = 0x7f837f;
const CONCRETE: u32 = 0x9a968c;
const STAINED: u32 = 0x7d7a72;
const GLASS: u32 = 0xcfe0dc;
const BAND: u32 = 0xc7a23c;
const HEATH: u32 = 0x4b5236;
const HEATH_DRY: u32 = 0x6f6a45;
const DIAL: u32 = 0xe9e3cf;
const SOCK: u32 = 0xd9773a;
const DRUM: u32 = 0x4f6f78;

fn rgb(c: u32) -> [f32; 4] {
    color(c).to_linear().to_f32_array()
}

fn jitter(k: u32) -> f32 {
    let x = k.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    let x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32
}

/// One wreck: the part it holds, where that part lies, which way the wreck
/// is turned and how far the bot has to drive to reach it.
#[derive(Clone, Copy, Debug)]
pub struct Wreck {
    pub fit: Fit,
    pub at: Vec3,
    pub yaw: f32,
    pub drive: f32,
}

/// The wrecks, and for each a way the bot's wheels can go from the depot.
static SITES: OnceLock<(Vec<Wreck>, Vec<Vec<Vec3>>)> = OnceLock::new();

fn ground(feed: &Feed, x: f32, z: f32) -> f32 {
    crate::roadbed::ground(feed, x as f64, z as f64)
}

/// Where the bot starts from.
fn depot(feed: &Feed) -> Option<Vec3> {
    let room = match feed.view.salt_stops.first() {
        Some(stop) => &feed.data.rooms[stop.depot],
        None => feed.data.rooms.iter().find(|r| r.key == "bay-ferry")?,
    };
    Some(crate::scene::center(room))
}

/// The wrecks of this island, nearest first.
pub fn sites(feed: &Feed) -> &'static [Wreck] {
    &SITES.get_or_init(|| survey(feed).unwrap_or_default()).0
}

/// One way over the ground from the depot to a wreck that the wheels will
/// hold all the way. Not the only way, and not the shortest.
pub fn way(feed: &Feed, fit: Fit) -> &'static [Vec3] {
    let (sites, ways) = SITES.get_or_init(|| survey(feed).unwrap_or_default());
    sites.iter().position(|w| w.fit == fit).map_or(&[], |k| &ways[k])
}

/// Whether a tree may stand here: the wrecks lie in the open.
pub fn open_ground(sites: &[Wreck], p: Vec2) -> bool {
    sites.iter().all(|w| w.at.xz().distance_squared(p) > 11. * 11.)
}

pub fn site(feed: &Feed, fit: Fit) -> Option<Wreck> {
    sites(feed).iter().copied().find(|w| w.fit == fit)
}

fn survey(feed: &Feed) -> Option<(Vec<Wreck>, Vec<Vec<Vec3>>)> {
    let home = depot(feed)?;
    let n = (SPAN * 2 + 1) as usize;
    let spot = |i: usize| {
        let (cx, cz) = ((i % n) as i32 - SPAN, (i / n) as i32 - SPAN);
        (home.x + cx as f32 * CELL, home.z + cz as f32 * CELL)
    };
    let walls = crate::scene::ground_footprints(&feed.data);
    let walled = |x: f32, z: f32, margin: f32| {
        walls.iter().any(|f| {
            let q = Quat::from_rotation_y(-f.yaw) * (Vec3::new(x, 0., z) - f.centre.with_y(0.));
            q.x.abs() < f.half.x + margin && q.z.abs() < f.half.y + margin
        })
    };
    let height: Vec<f32> = (0..n * n)
        .into_par_iter()
        .map(|i| {
            // The turf, not the road bed: a road is graded to the land it
            // crosses, and this is asked seventy thousand times.
            let (x, z) = spot(i);
            crate::terrain::surface(&feed.ground, x as f64, z as f64) as f32
        })
        .collect();
    let open: Vec<bool> = (0..n * n)
        .into_par_iter()
        .map(|i| {
            let (x, z) = spot(i);
            height[i] > crate::water::LEVEL + 0.4 && !walled(x, z, 1.2)
        })
        .collect();
    // Everywhere the wheels can get to, and how far round it is.
    let mut far = vec![f32::INFINITY; n * n];
    let mut came = vec![usize::MAX; n * n];
    let start = (SPAN as usize) * n + SPAN as usize;
    let mut heap = BinaryHeap::new();
    // The depot stands on made ground among walls: start from the nearest
    // open cell.
    let first = (0..n * n)
        .filter(|&i| open[i])
        .min_by_key(|&i| {
            let (dx, dz) = ((i % n) as i32 - SPAN, (i / n) as i32 - SPAN);
            dx * dx + dz * dz
        })
        .unwrap_or(start);
    far[first] = 0.;
    heap.push((std::cmp::Reverse(0u32), first));
    while let Some((std::cmp::Reverse(cost), i)) = heap.pop() {
        if cost as f32 / 100. > far[i] + 0.01 {
            continue;
        }
        let (ix, iz) = ((i % n) as i32, (i / n) as i32);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (jx, jz) = (ix + dx, iz + dz);
            if jx < 0 || jz < 0 || jx >= n as i32 || jz >= n as i32 {
                continue;
            }
            let j = jz as usize * n + jx as usize;
            let run = CELL * if dx != 0 && dz != 0 { std::f32::consts::SQRT_2 } else { 1. };
            if !open[j] || (height[j] - height[i]).abs() / run > GRADE {
                continue;
            }
            let next = far[i] + run;
            if next < far[j] {
                far[j] = next;
                came[j] = i;
                heap.push((std::cmp::Reverse((next * 100.) as u32), j));
            }
        }
    }
    // Quiet, level ground out of the way.
    let streets: Vec<(Vec2, Vec2)> = feed
        .data
        .streets()
        .iter()
        .map(|s| (crate::scene::world(s.a).xz(), crate::scene::world(s.b).xz()))
        .collect();
    let quiet = |i: usize| {
        let (x, z) = spot(i);
        let (ix, iz) = ((i % n) as i32, (i / n) as i32);
        // Every other cell each way is plenty to choose three places from.
        if ix < 2 || iz < 2 || ix >= n as i32 - 2 || iz >= n as i32 - 2 || ix % 2 != 0 || iz % 2 != 0 {
            return false;
        }
        let level = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|&(dx, dz)| {
            let j = (iz + dz) as usize * n + (ix + dx) as usize;
            far[j].is_finite() && (height[j] - height[i]).abs() / CELL < 0.12
        });
        if !level || height[i] < crate::water::LEVEL.max(0.) + 4. || walled(x, z, QUIET) {
            return false;
        }
        let p = Vec2::new(x, z);
        streets.iter().all(|&(a, b)| {
            let d = b - a;
            let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.);
            p.distance_squared(a + d * t) > (QUIET + 6.) * (QUIET + 6.)
        })
    };
    let field: Vec<usize> = (0..n * n).filter(|&i| far[i].is_finite() && far[i] > 150. && quiet(i)).collect();
    let apart = |i: usize, chosen: &[usize], least: f32| {
        let (x, z) = spot(i);
        chosen.iter().all(|&c| {
            let (cx, cz) = spot(c);
            (x - cx).hypot(z - cz) >= least
        })
    };
    let mut chosen: Vec<usize> = vec![];
    // The start cart is the near one, the bogie further out the other way,
    // and the searchlight stands on the highest ground wheels can reach.
    for wanted in [230., 360.] {
        let pick = field
            .iter()
            .copied()
            .filter(|&i| apart(i, &chosen, 220.))
            .min_by(|&a, &b| (far[a] - wanted).abs().total_cmp(&(far[b] - wanted).abs()))?;
        chosen.push(pick);
    }
    let high = field
        .iter()
        .copied()
        .filter(|&i| apart(i, &chosen, 180.))
        .max_by(|&a, &b| height[a].total_cmp(&height[b]))?;
    chosen.push(high);
    let ways = chosen
        .iter()
        .map(|&end| {
            let mut way = vec![];
            let mut i = end;
            while i != usize::MAX {
                let (x, z) = spot(i);
                way.push(Vec3::new(x, height[i], z));
                i = came[i];
            }
            way.reverse();
            way
        })
        .collect();
    let wrecks = chosen
        .into_iter()
        .zip(Fit::FOUND)
        .map(|(i, fit)| {
            let (x, z) = spot(i);
            Wreck { fit, at: Vec3::new(x, height[i], z), yaw: jitter(i as u32) * TAU, drive: far[i] }
        })
        .collect();
    Some((wrecks, ways))
}

/// The part itself, standing as it rides on the tray, its foot at the origin.
pub fn part(fit: Fit) -> Soup {
    let mut s = Soup::default();
    match fit {
        Fit::Bottle => {
            s.prism(Vec3::ZERO, 0.14, 0.03, 12, 0., rgb(RUST_DARK));
            s.prism(Vec3::Y * 0.03, 0.13, 0.5, 12, 0., rgb(OLIVE));
            s.prism(Vec3::Y * 0.36, 0.134, 0.05, 12, 0., rgb(BAND));
            s.prism(Vec3::Y * 0.53, 0.1, 0.05, 12, 0., rgb(OLIVE_PALE));
            s.prism(Vec3::Y * 0.58, 0.04, 0.09, 8, 0., rgb(BRASS));
            // Handwheel, outlet and the gauge that still reads.
            s.prism(Vec3::Y * 0.67, 0.08, 0.018, 8, 0., rgb(RUST));
            s.beam(Vec3::new(0., 0.62, 0.), Vec3::new(0.12, 0.62, 0.), 0.018, rgb(BRASS));
            s.boxed(Vec3::new(0.15, 0.62, 0.), Vec3::new(0.012, 0.05, 0.05), Quat::IDENTITY, rgb(DIAL));
            s.boxed(Vec3::new(0.14, 0.62, 0.), Vec3::new(0.012, 0.06, 0.06), Quat::IDENTITY, rgb(BRASS));
        }
        Fit::Balloons => {
            for k in 0..4 {
                let y = k as f32 * 0.2;
                let off = Vec3::new((jitter(k + 3) - 0.5) * 0.05, y, (jitter(k + 9) - 0.5) * 0.05);
                s.prism(off, 0.27, 0.185, 12, k as f32 * 0.3, rgb(if k % 2 == 0 { RUBBER } else { RUBBER_GREY }));
                s.prism(off + Vec3::Y * 0.006, 0.11, 0.185, 8, 0., rgb(ALLOY_DARK));
            }
        }
        _ => {
            // Drum, bezel, glass and the stub of its yoke.
            s.prism(Vec3::ZERO, 0.23, 0.3, 12, 0., rgb(OLIVE));
            s.prism(Vec3::Y * 0.3, 0.25, 0.035, 12, 0., rgb(RUST_DARK));
            s.prism(Vec3::Y * 0.335, 0.2, 0.012, 12, 0., rgb(GLASS));
            s.boxed(Vec3::new(0.25, 0.15, 0.), Vec3::new(0.02, 0.05, 0.05), Quat::IDENTITY, rgb(RUST));
            s.boxed(Vec3::new(-0.25, 0.15, 0.), Vec3::new(0.02, 0.05, 0.05), Quat::IDENTITY, rgb(RUST));
        }
    }
    s
}

/// How the part lies in its wreck: where, and turned how, from the wreck's
/// own middle and heading.
pub fn rest(feed: &Feed, w: &Wreck) -> (Vec3, Quat) {
    let turn = Quat::from_rotation_y(w.yaw);
    // On the ground as it is drawn, which the survey did not have.
    let at = w.at.with_y(ground(feed, w.at.x, w.at.z));
    match w.fit {
        // On its side across the cart's broken cradle.
        Fit::Bottle => (at + Vec3::Y * 0.15, turn * Quat::from_rotation_z(FRAC_PI_2 * 0.97)),
        // Stacked, with the grass grown up round the bottom one.
        Fit::Balloons => (at - Vec3::Y * 0.04, turn),
        // Face up beside its pedestal.
        _ => (at - Vec3::Y * 0.03, turn * Quat::from_rotation_x(0.12)),
    }
}

/// The marker on each part, so it can be shown, moved and hidden.
#[derive(Component, Clone, Copy)]
pub struct Relic(pub Fit);

/// A tuft of heath: a few leaning blades.
fn tuft(soup: &mut Soup, at: Vec3, k: u32) {
    for b in 0..5 {
        let a = jitter(k * 11 + b) * TAU;
        let lean = Vec3::new(a.cos(), 0., a.sin()) * (0.1 + jitter(k * 5 + b) * 0.16);
        let h = 0.28 + jitter(k * 3 + b) * 0.3;
        let tint = if jitter(k + b * 7) < 0.4 { HEATH_DRY } else { HEATH };
        soup.beam(at - Vec3::Y * 0.05, at + lean + Vec3::Y * h, 0.035, rgb(tint));
    }
}

fn wreck(feed: &Feed, w: &Wreck) -> Soup {
    let mut soup = Soup::default();
    let turn = Quat::from_rotation_y(w.yaw);
    // A point `x` to the wreck's right and `z` ahead of the part, on the turf.
    let on = |x: f32, z: f32| {
        let p = w.at + turn * Vec3::new(x, 0., z);
        p.with_y(ground(feed, p.x, p.z))
    };
    let w = &Wreck { at: on(0., 0.), ..*w };
    let seed = (w.at.x.abs() * 3.1 + w.at.z.abs() * 7.3) as u32;
    match w.fit {
        Fit::Bottle => {
            // The cart: a channel frame on two perished tyres, nose down
            // on its tow bar, a third of it under the turf.
            let c = on(1.15, 0.2);
            let tilt = turn * Quat::from_rotation_x(-0.14) * Quat::from_rotation_z(0.07);
            let at = |x: f32, y: f32, z: f32| c + tilt * Vec3::new(x, y, z);
            for x in [-0.42, 0.42] {
                soup.beam(at(x, 0.3, -0.95), at(x, 0.3, 0.95), 0.035, rgb(RUST));
                soup.beam(at(x, 0.3, 0.6), at(x, 0.78, 0.6), 0.03, rgb(RUST_DARK));
                soup.beam(at(x, 0.3, -0.2), at(x, 0.78, -0.2), 0.03, rgb(RUST_DARK));
                soup.beam(at(x, 0.78, -0.2), at(x, 0.78, 0.6), 0.025, rgb(RUST));
            }
            for z in [-0.95, 0., 0.95] {
                soup.beam(at(-0.42, 0.3, z), at(0.42, 0.3, z), 0.035, rgb(RUST_PALE));
            }
            // The compressor housing, lid sprung, olive gone chalky.
            soup.boxed(at(0., 0.55, 0.2), Vec3::new(0.36, 0.22, 0.36), tilt, rgb(OLIVE));
            soup.boxed(at(0., 0.8, 0.02), Vec3::new(0.37, 0.012, 0.3), tilt * Quat::from_rotation_x(0.5), rgb(OLIVE_PALE));
            soup.boxed(at(0.365, 0.58, 0.2), Vec3::new(0.004, 0.09, 0.14), tilt, rgb(BAND));
            // The empty cradle beside the housing, one strap rusted through.
            for z in [-0.75, -0.45] {
                soup.boxed(at(0., 0.36, z), Vec3::new(0.3, 0.05, 0.03), tilt, rgb(RUST_DARK));
            }
            soup.beam(at(-0.3, 0.38, -0.6), at(-0.52, 0.05, -0.75), 0.012, rgb(RUST_PALE));
            // Wheels: flat, sunk to the rim.
            for x in [-0.56f32, 0.56] {
                let mut tyre = Soup::default();
                tyre.prism(Vec3::ZERO, 0.3, 0.16, 10, 0., rgb(RUBBER_GREY));
                tyre.prism(Vec3::Y * 0.005, 0.13, 0.16, 8, 0., rgb(RUST));
                soup.append(tyre, at(x - 0.08 * x.signum(), 0.22, 0.25), tilt * Quat::from_rotation_z(FRAC_PI_2));
            }
            // Tow bar into the ground, and the air hose where it fell.
            soup.beam(at(0., 0.3, -0.95), at(0., -0.12, -2.1), 0.03, rgb(RUST));
            let hose = [on(0.7, -0.5), on(0.35, -0.9), on(-0.1, -0.85), on(-0.45, -0.4), on(-0.5, 0.2)];
            for pair in hose.windows(2) {
                soup.beam(pair[0] + Vec3::Y * 0.03, pair[1] + Vec3::Y * 0.03, 0.022, rgb(RUBBER));
            }
            soup.prism(hose[4], 0.035, 0.07, 6, 0., rgb(BRASS));
            // The dispersal pad it stood on: pierced steel mat laid on the
            // turf, planks missing where people have had a use for them.
            for k in 0..30u32 {
                if jitter(seed + k * 5) < 0.22 {
                    continue;
                }
                let z0 = -5.5 + k as f32 * 0.38;
                let shift = (jitter(seed + k * 7) - 0.5) * 0.3;
                let lift = Vec3::Y * 0.03;
                soup.quad(
                    [
                        on(-1.1 + shift, z0) + lift,
                        on(-1.1 + shift, z0 + 0.34) + lift,
                        on(3.4 + shift, z0 + 0.34) + lift,
                        on(3.4 + shift, z0) + lift,
                    ],
                    rgb(match (jitter(seed + k * 11) * 4.) as u32 {
                        0 => RUST_PALE,
                        1 => RUST_DARK,
                        _ => RUST,
                    }),
                );
            }
            // The wind pole, leaning, with what is left of its sock.
            let pole = on(-1.9, 3.2);
            let head = pole + turn * Vec3::new(-0.5, 4.6, 0.3);
            soup.beam(pole - Vec3::Y * 0.4, head, 0.055, rgb(STAINED));
            soup.beam(head, head + turn * Vec3::new(0.7, -0.05, 0.), 0.025, rgb(RUST));
            soup.boxed(head + turn * Vec3::new(0.5, -0.32, 0.), Vec3::new(0.22, 0.26, 0.012), turn, rgb(SOCK));
            soup.boxed(
                head + turn * Vec3::new(0.62, -0.7, 0.),
                Vec3::new(0.1, 0.16, 0.012),
                turn * Quat::from_rotation_z(0.4),
                rgb(SOCK),
            );
            // Drums: two standing, one down.
            soup.drum(on(3.9, 2.6) - Vec3::Y * 0.05, 0.29, 0.9, rgb(DRUM));
            soup.drum(on(4.5, 2.2) - Vec3::Y * 0.08, 0.29, 0.88, rgb(RUST));
            let mut down = Soup::default();
            down.drum(Vec3::ZERO, 0.29, 0.9, rgb(RUST_PALE));
            soup.append(down, on(4.2, 3.6) + Vec3::Y * 0.27, turn * Quat::from_rotation_z(FRAC_PI_2));
        }
        Fit::Balloons => {
            // The oleo leg, torn out at the top, lying over on its axle.
            let foot = on(1.3, 0.3);
            let lean = turn * Quat::from_rotation_z(-0.5) * Quat::from_rotation_x(0.2);
            let top = foot + lean * Vec3::Y * 1.9;
            soup.beam(foot - lean * Vec3::Y * 0.2, foot + lean * Vec3::Y * 1.05, 0.085, rgb(ALLOY_DARK));
            soup.beam(foot + lean * Vec3::Y * 1.0, top, 0.055, rgb(ALLOY));
            soup.boxed(top, Vec3::new(0.2, 0.05, 0.16), lean * Quat::from_rotation_y(0.4), rgb(RUST));
            // Torque links and the bare axle the tyres came off.
            soup.beam(foot + lean * Vec3::new(0.09, 0.5, 0.), foot + lean * Vec3::new(0.28, 0.8, 0.), 0.022, rgb(RUST_PALE));
            soup.beam(foot + lean * Vec3::new(0.28, 0.8, 0.), foot + lean * Vec3::new(0.07, 1.1, 0.), 0.022, rgb(RUST_PALE));
            let axle = turn * Vec3::Z;
            soup.beam(foot + Vec3::Y * 0.12 - axle * 0.75, foot + Vec3::Y * 0.12 + axle * 0.75, 0.05, rgb(RUST_DARK));
            for s in [-0.75, 0.75] {
                soup.prism(foot + Vec3::Y * 0.02 + axle * s, 0.1, 0.2, 8, 0., rgb(RUST));
            }
            // A length of belly skin: pale alloy over three ribs, one
            // corner curled up, the rest gone under.
            let skin = |x: f32, z: f32, lift: f32| on(x, z) + Vec3::Y * lift;
            for k in 0..4 {
                let (z0, z1) = (-2.6 + k as f32 * 0.85, -2.6 + (k + 1) as f32 * 0.85 - 0.03);
                let curl = if k == 3 { 0.55 } else { 0.08 + jitter(seed + k) * 0.1 };
                soup.quad(
                    [skin(-1.5, z0, 0.03), skin(0.5, z0, 0.06 + curl * 0.3), skin(0.6, z1, curl), skin(-1.4, z1, 0.03)],
                    rgb(if k % 2 == 0 { ALLOY } else { ALLOY_DARK }),
                );
            }
            for k in 0..3 {
                let z = -2.3 + k as f32 * 0.9;
                soup.beam(skin(-1.5, z, 0.02), skin(0.75, z, 0.3), 0.025, rgb(ALLOY_DARK));
            }
            // A panel of wing, one end in the ground and the other in the
            // air on its own spar: the thing to be seen from far off.
            let root = on(3.4, 0.6);
            let span = turn * Quat::from_rotation_y(0.5) * Quat::from_rotation_x(-0.55);
            let wing = |u: f32, v: f32| root + span * Vec3::new(u, 0., v) + Vec3::Y * 0.1;
            for k in 0..6 {
                let (v0, v1) = (k as f32 * 0.95, (k + 1) as f32 * 0.95 - 0.04);
                let chord = 1.25 - k as f32 * 0.09;
                let tint = if k == 2 { OLIVE_PALE } else if k % 2 == 0 { ALLOY } else { ALLOY_DARK };
                soup.boxed(
                    wing(0., (v0 + v1) * 0.5),
                    Vec3::new(chord, 0.045, (v1 - v0) * 0.5),
                    span,
                    rgb(tint),
                );
                soup.beam(wing(-chord, v0), wing(chord, v0), 0.03, rgb(RUST_DARK));
            }
            // The spar that holds it up, and a flap hanging by one hinge.
            let tip = wing(0., 5.4);
            soup.beam(tip, tip.with_y(ground(feed, tip.x, tip.z) - 0.3) + turn * Vec3::new(0.5, 0., 0.4), 0.05, rgb(ALLOY_DARK));
            soup.boxed(wing(-1.3, 2.4) - Vec3::Y * 0.35, Vec3::new(0.04, 0.4, 0.7), span * Quat::from_rotation_z(0.5), rgb(ALLOY));
            // The wheel brace somebody left on top of the stack's neighbour.
            soup.beam(on(-0.55, 0.5) + Vec3::Y * 0.04, on(-0.9, 0.9) + Vec3::Y * 0.04, 0.018, rgb(RUST_PALE));
            soup.beam(on(-0.72, 0.62) + Vec3::Y * 0.04, on(-0.8, 0.8) + Vec3::Y * 0.2, 0.018, rgb(RUST_PALE));
        }
        _ => {
            // The pit: a ring of cast concrete open on one side, with the
            // pedestal the lamp turned on and what is left of its yoke.
            let c = on(1.2, 0.);
            let ring = 2.3;
            for k in 0..12 {
                // The gap is the way the bot gets in.
                if k == 9 {
                    continue;
                }
                let a = k as f32 / 12. * TAU + w.yaw;
                let p = c + Vec3::new(a.cos(), 0., a.sin()) * ring;
                let base = ground(feed, p.x, p.z);
                let broken = jitter(seed + k * 3);
                let h = 0.34 + broken * 0.2;
                soup.boxed(
                    p.with_y(base + h - 0.2),
                    Vec3::new(0.2, h, 0.63),
                    Quat::from_rotation_y(-a),
                    rgb(if broken < 0.35 { STAINED } else { CONCRETE }),
                );
            }
            soup.prism(c - Vec3::Y * 0.1, 0.55, 0.5, 8, 0.3, rgb(CONCRETE));
            soup.prism(c + Vec3::Y * 0.4, 0.3, 0.07, 8, 0., rgb(RUST_DARK));
            // The yoke, one arm standing and one down.
            soup.beam(c + Vec3::new(0.22, 0.45, 0.), c + Vec3::new(0.34, 1.35, 0.05), 0.04, rgb(RUST));
            soup.beam(c + Vec3::new(-0.22, 0.45, 0.), c + Vec3::new(-0.95, 0.5, 0.4), 0.04, rgb(RUST_PALE));
            soup.boxed(c + Vec3::new(0.34, 1.35, 0.05), Vec3::new(0.06, 0.06, 0.06), Quat::IDENTITY, rgb(RUST_DARK));
            // Steps cast into the low side and a cable trench lid.
            for k in 0..2 {
                let p = on(-0.9, 1.6 + k as f32 * 0.4);
                soup.boxed(p + Vec3::Y * (0.05 + 0.1 * k as f32), Vec3::new(0.5, 0.06, 0.18), turn, rgb(STAINED));
            }
            soup.boxed(on(2.6, -1.4) + Vec3::Y * 0.03, Vec3::new(0.45, 0.03, 0.3), turn * Quat::from_rotation_y(0.3), rgb(RUST));
            // The generator hut: four cast walls, no roof, a doorway.
            let hut = on(6.2, 0.8);
            let wall = |x: f32, z: f32, hx: f32, hz: f32, h: f32, tint: u32| {
                (hut + turn * Vec3::new(x, h * 0.5 - 0.1, z), Vec3::new(hx, h * 0.5 + 0.1, hz), tint)
            };
            for (c, half, tint) in [
                wall(0., -1.3, 1.6, 0.14, 2.1, CONCRETE),
                wall(0., 1.3, 1.6, 0.14, 1.5, STAINED),
                wall(-1.6, 0., 0.14, 1.3, 1.9, STAINED),
                wall(1.6, -0.75, 0.14, 0.55, 2.1, CONCRETE),
                wall(1.6, 0.9, 0.14, 0.4, 1.2, CONCRETE),
            ] {
                soup.boxed(c, half, turn, rgb(tint));
            }
            soup.boxed(hut + turn * Vec3::new(0.2, 0.25, 0.1), Vec3::new(0.7, 0.3, 0.45), turn, rgb(RUST_DARK));
            // The mast that carried the cable, still up.
            let mast = on(4.2, -2.6);
            soup.beam(mast - Vec3::Y * 0.4, mast + Vec3::new(0.15, 5.2, 0.), 0.06, rgb(RUST));
            soup.beam(mast + Vec3::new(-0.5, 4.6, 0.), mast + Vec3::new(0.7, 4.6, 0.), 0.03, rgb(RUST_DARK));
        }
    }
    // The ground has had forty years to take it back.
    for k in 0..26 {
        let a = jitter(seed + k * 13) * TAU;
        let r = 0.7 + jitter(seed + k * 17) * 2.6;
        let p = w.at + turn * Vec3::new(1.1, 0., 0.) + Vec3::new(a.cos(), 0., a.sin()) * r;
        tuft(&mut soup, p.with_y(ground(feed, p.x, p.z)), seed + k);
    }
    soup
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.85,
        ..default()
    });
    for w in sites(&feed) {
        commands.spawn((
            Name::new(format!("Wreck: {}", w.fit.wreck())),
            Mesh3d(meshes.add(wreck(&feed, w).mesh())),
            MeshMaterial3d(material.clone()),
        ));
        let (at, turn) = rest(&feed, w);
        commands.spawn((
            Relic(w.fit),
            Name::new(w.fit.name()),
            Mesh3d(meshes.add(part(w.fit).mesh())),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at).with_rotation(turn),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "builds the island terrain"]
    fn three_wrecks_stand_where_wheels_can_reach_and_roads_do_not() {
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 0);
        let t = std::time::Instant::now();
        let found = sites(&feed);
        println!("surveyed in {:?}", t.elapsed());
        let home = depot(&feed).unwrap();
        for w in found {
            println!("{:?} at {:?}, {:.0} m by ground, {:.0} m as the gull flies", w.fit, w.at, w.drive, w.at.distance(home));
        }
        assert_eq!(found.iter().map(|w| w.fit).collect::<Vec<_>>(), Fit::FOUND.to_vec());
        for (k, w) in found.iter().enumerate() {
            assert!(w.at.y > 4., "{w:?}");
            let bed = crate::roadbed::RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
            assert!(bed.hit(w.at.x as f64, w.at.z as f64).is_none(), "{w:?} is on a road");
            assert!(way(&feed, w.fit).len() > 30);
            assert!((150. ..900.).contains(&w.drive), "{w:?}");
            for other in &found[k + 1..] {
                assert!(w.at.distance(other.at) > 170., "{w:?} {other:?}");
            }
        }
    }
}
