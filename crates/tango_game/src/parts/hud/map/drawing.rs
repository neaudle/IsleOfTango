// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The chart as somebody at the depot drew it: washes of colour on heavy
//! paper, the coast in ink with water lines off it, and the hills in
//! hachures, short pen strokes that run the way a stone would roll and
//! crowd together where the ground is steep.
//!
//! One survey of the island is drawn at several sizes. Pen widths and the
//! spacing of strokes are in pixels, so each size is a drawing of its own
//! and not an enlargement.

use bevy::prelude::*;
use bevy_egui::egui;
use tango_core::noise::{fbm, mix, noise, rand01, smoothstep};
use tango_core::world::{Look, Road, Surface, WORLD_D, WORLD_W, World};

type Rgb = [f32; 3];

const PAPER: Rgb = [0.925, 0.878, 0.776];
const INK: Rgb = [0.17, 0.15, 0.14];
const SEPIA: Rgb = [0.36, 0.25, 0.17];
const BLUE: Rgb = [0.2, 0.37, 0.45];
/// A roof nobody has painted.
const TIN: u32 = 0x857f75;

/// Metres between soundings.
const STEP: f32 = 4.0;
const SW: usize = (WORLD_W / STEP) as usize + 1;
const SD: usize = (WORLD_D / STEP) as usize + 1;
/// The wash is taken at every other one.
const WW: usize = SW / 2 + 1;
const WD: usize = SD / 2 + 1;

/// What the land is like, measured once.
pub struct Survey {
    /// Height above whatever water lies nearest: the coast is where it is 0.
    rise: Vec<f32>,
    /// Out on the water, metres to the nearest shore.
    off: Vec<f32>,
    /// The wash laid over dry ground, and what is drawn on it.
    wash: Vec<(Rgb, Sort)>,
}

/// The sorts of country that have a sign of their own.
#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Open,
    Bog,
    Wood,
}

/// Fill a picture a band of rows to a thread.
fn by_rows<T: Clone + Send>(w: usize, d: usize, blank: T, fill: impl Fn(usize, usize) -> T + Sync) -> Vec<T> {
    let mut out = vec![blank; w * d];
    let bands = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let deep = d.div_ceil(bands);
    std::thread::scope(|s| {
        for (b, band) in out.chunks_mut(w * deep).enumerate() {
            let fill = &fill;
            s.spawn(move || {
                for (i, v) in band.iter_mut().enumerate() {
                    *v = fill(i % w, b * deep + i / w);
                }
            });
        }
    });
    out
}

impl Survey {
    pub fn new(world: &World) -> Survey {
        let rise = by_rows(SW, SD, 0.0, |i, k| {
            let (x, z) = (i as f32 * STEP, k as f32 * STEP);
            world.untrodden(x, z) - world.high_water(x, z)
        });
        // Out from the shore and back again: near enough to a ruler.
        let mut off: Vec<f32> = rise.iter().map(|h| if *h > 0.0 { 0.0 } else { 1e6 }).collect();
        let slant = STEP * std::f32::consts::SQRT_2;
        let mut relax = |i: usize, k: usize, from: [(i32, i32, f32); 4]| {
            for (di, dk, far) in from {
                let (a, b) = (i as i32 + di, k as i32 + dk);
                if (0..SW as i32).contains(&a) && (0..SD as i32).contains(&b) {
                    off[k * SW + i] = off[k * SW + i].min(off[b as usize * SW + a as usize] + far);
                }
            }
        };
        for k in 0..SD {
            for i in 0..SW {
                relax(i, k, [(-1, 0, STEP), (0, -1, STEP), (-1, -1, slant), (1, -1, slant)]);
            }
        }
        for k in (0..SD).rev() {
            for i in (0..SW).rev() {
                relax(i, k, [(1, 0, STEP), (0, 1, STEP), (1, 1, slant), (-1, 1, slant)]);
            }
        }
        let wash = by_rows(WW, WD, (PAPER, Sort::Open), |i, k| {
            let (x, z) = (i as f32 * STEP * 2.0, k as f32 * STEP * 2.0);
            let g = world.land(x, z);
            let here = world.habitat(x, z);
            let wash = match g.beside {
                Surface::Snow => [1.05, 1.08, 1.12],
                Surface::Rock => [0.8, 0.76, 0.75],
                Surface::Sand => [0.86, 0.8, 0.7],
                Surface::Mud => [0.76, 0.82, 0.72],
                // Green where it is fed, brown on the heath, bare on the tops.
                _ => [([0.76, 0.88, 0.66], here.meadow), ([0.9, 0.82, 0.68], here.heath), ([0.95, 0.91, 0.8], here.fell), ([0.68, 0.79, 0.62], here.wood)]
                    .into_iter()
                    .fold([0.89, 0.91, 0.7], |c, (tone, share)| blend(c, tone, share)),
            };
            let sort = match g.beside {
                Surface::Mud => Sort::Bog,
                Surface::Grass if here.wood > 0.5 => Sort::Wood,
                _ => Sort::Open,
            };
            (wash, sort)
        });
        Survey { rise, off, wash }
    }

    fn read(of: &[f32], x: f32, z: f32) -> f32 {
        let (gx, gz) = ((x / STEP).clamp(0.0, SW as f32 - 1.001), (z / STEP).clamp(0.0, SD as f32 - 1.001));
        let (i, k) = (gx as usize, gz as usize);
        let (fx, fz) = (gx - i as f32, gz - k as f32);
        let at = |i: usize, k: usize| of[k * SW + i];
        mix(mix(at(i, k), at(i + 1, k), fx), mix(at(i, k + 1), at(i + 1, k + 1), fx), fz)
    }

    fn rise(&self, x: f32, z: f32) -> f32 {
        Self::read(&self.rise, x, z)
    }

    /// Uphill, rise over run, taken `over` metres either way.
    fn slope(&self, x: f32, z: f32, over: f32) -> Vec2 {
        Vec2::new(self.rise(x + over, z) - self.rise(x - over, z), self.rise(x, z + over) - self.rise(x, z - over)) / (2.0 * over)
    }

    fn wash(&self, x: f32, z: f32) -> (Rgb, Sort) {
        let of = |v: f32, n: usize| ((v / (STEP * 2.0)).round().max(0.0) as usize).min(n - 1);
        self.wash[of(z, WD) * WW + of(x, WW)]
    }
}

/// A piece of the island on a piece of paper.
#[derive(Clone, Copy)]
pub struct Frame {
    /// The north-west corner, m.
    pub from: Vec2,
    /// Pixels to a metre.
    pub scale: f32,
    pub size: [usize; 2],
    /// Folded in eight, carried about and had a mug stood on it.
    pub carried: bool,
}

impl Frame {
    pub fn of(from: Vec2, span: Vec2, scale: f32, carried: bool) -> Frame {
        Frame { from, scale, size: [(span.x * scale).round() as usize, (span.y * scale).round() as usize], carried }
    }

    fn px(&self, p: Vec2) -> Vec2 {
        (p - self.from) * self.scale
    }
}

/// How much ink one pass has left on each pixel. Strokes that cross in the
/// same pass are no darker where they do.
struct Pen {
    w: usize,
    h: usize,
    ink: Vec<f32>,
}

impl Pen {
    fn new(f: &Frame) -> Pen {
        Pen { w: f.size[0], h: f.size[1], ink: vec![0.0; f.size[0] * f.size[1]] }
    }

    fn wet(&mut self, lo: Vec2, hi: Vec2, on: impl Fn(Vec2) -> f32) {
        if hi.x < 0.0 || hi.y < 0.0 || lo.x >= self.w as f32 || lo.y >= self.h as f32 {
            return;
        }
        for y in lo.y.max(0.0) as usize..=(hi.y as usize).min(self.h - 1) {
            for x in lo.x.max(0.0) as usize..=(hi.x as usize).min(self.w - 1) {
                let ink = &mut self.ink[y * self.w + x];
                *ink = ink.max(on(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)));
            }
        }
    }

    fn stroke(&mut self, a: Vec2, b: Vec2, half: f32, dark: f32) {
        let along = b - a;
        let long = along.length_squared().max(1e-6);
        // A line thinner than a pixel is a paler one.
        let dark = dark * (half * 2.0).min(1.0);
        self.wet(a.min(b) - half - 1.0, a.max(b) + half + 1.0, |p| {
            let near = a + along * ((p - a).dot(along) / long).clamp(0.0, 1.0);
            (half.max(0.5) + 0.5 - p.distance(near)).clamp(0.0, 1.0) * dark
        });
    }

    fn line(&mut self, pts: &[Vec2], half: f32, dark: f32) {
        for w in pts.windows(2) {
            self.stroke(w[0], w[1], half, dark);
        }
    }

    /// Solid inside a box lying along `long`.
    fn block(&mut self, at: Vec2, half: Vec2, long: Vec2) {
        let reach = half.length() + 1.0;
        self.wet(at - reach, at + reach, |p| {
            let local = Vec2::new((p - at).dot(long), (p - at).dot(long.perp())).abs();
            let on = (half + 0.5 - local).clamp(Vec2::ZERO, Vec2::ONE);
            on.x * on.y
        });
    }

    /// Blot it onto the paper and start clean.
    fn blot(&mut self, sheet: &mut [Rgb], colour: Rgb) {
        for (on, to) in self.ink.iter_mut().zip(sheet) {
            if *on > 0.0 {
                *to = blend(*to, colour, *on);
                *on = 0.0;
            }
        }
    }
}

fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

/// From the south-east, where every chart puts the shade.
const LEE: Vec2 = Vec2::splat(std::f32::consts::FRAC_1_SQRT_2);

fn paint(f: &Frame, s: &Survey, px: f32, py: f32) -> Rgb {
    // A steady hand, but a hand.
    let shake = Vec2::new(noise(px / 23.0, py / 23.0, 11), noise(px / 23.0, py / 23.0, 12)) * 1.1;
    let at = f.from + (Vec2::new(px, py) + shake) / f.scale;
    let fibre = 0.012 * noise(px / 1.7, py / 5.0, 21) + 0.016 * fbm(px / 60.0, py / 60.0, 3, 22);
    let mut c = PAPER.map(|v| v + fibre);
    let rise = s.rise(at.x, at.y);
    let grain = fbm(px / 34.0, py / 34.0, 3, 23);
    if rise > 0.0 {
        // The edge of one wash runs into the next.
        let run = Vec2::new(noise(px / 9.0, py / 9.0, 24), noise(px / 9.0, py / 9.0, 25)) * 14.0;
        let (wash, _) = s.wash(at.x + run.x, at.y + run.y);
        let lee = (-s.slope(at.x, at.y, 12.0).dot(LEE)).clamp(-0.6, 0.6);
        let shade = 1.0 - 0.3 * lee.max(0.0) - 0.08 * lee.min(0.0);
        for (v, wash) in c.iter_mut().zip(wash) {
            *v *= mix(1.0, wash, 0.82 + 0.5 * grain) * shade;
        }
    } else {
        let off = Survey::read(&s.off, at.x, at.y);
        let wash = (0.3 + 0.7 * (-off / 170.0).exp() + 0.35 * grain).clamp(0.0, 1.0);
        for (v, tint) in c.iter_mut().zip([0.72, 0.87, 0.88]) {
            *v *= mix(1.0, tint, wash);
        }
        // Water lines: close and firm by the shore, then wider and fainter.
        let far = off * f.scale;
        for (n, (out, dark)) in [(3.6, 0.55), (8.0, 0.38), (14.0, 0.26), (22.0, 0.15)].into_iter().enumerate() {
            let wander = 1.2 * noise(px / 19.0, py / 19.0, 26) * (out / 14.0);
            let on = (0.95 - (far - out - wander).abs()).clamp(0.0, 1.0);
            let lifted = smoothstep(-0.55, -0.15, noise(px / 27.0, py / 27.0, 27 + n as u32));
            c = blend(c, BLUE, on * dark * lifted);
        }
    }
    // The coast itself, with the weight of the nib coming and going.
    let steep = s.slope(at.x, at.y, 3.0).length().max(0.02);
    let nib = 1.25 + 0.35 * noise(px / 15.0, py / 15.0, 31);
    blend(c, INK, (nib - rise.abs() / steep * f.scale).clamp(0.0, 1.0) * 0.92)
}

/// What a pocket and a mess table do to it: creases, a ring off a mug and
/// edges gone brown.
fn worn(f: &Frame, px: f32, py: f32, c: Rgb) -> Rgb {
    let (w, h) = (f.size[0] as f32, f.size[1] as f32);
    let mut light = 0.0f32;
    let mut down = 0.0f32;
    for k in 1..4 {
        let d = px - w * k as f32 / 4.0 - 1.5 * noise(py / 90.0, k as f32 + 0.5, 41);
        let way = if k % 2 == 0 { 1.0 } else { -1.0 };
        light += way * 0.05 * (-d.abs() / 16.0).exp() * d.signum();
        down = down.max((1.4 - d.abs()).clamp(0.0, 1.0));
    }
    let d = py - h * 0.5 - 1.5 * noise(px / 90.0, 7.5, 42);
    light += 0.045 * (-d.abs() / 16.0).exp() * d.signum();
    let across = (1.4 - d.abs()).clamp(0.0, 1.0);
    // The ink has gone from the creases, and most of all where they cross.
    let bare = ((down.max(across) * 0.35 + down * across) * (0.6 + 0.5 * noise(px / 11.0, py / 11.0, 43))).clamp(0.0, 0.8);
    let ring = Vec2::new(px, py).distance(Vec2::new(w * 0.905, h * 0.235)) - h * 0.062;
    let tea = 0.13 * (1.0 - ring.abs() / 3.0).max(0.0) * (0.7 + 0.8 * noise(px / 21.0, py / 21.0, 44)).max(0.0) + 0.035 * smoothstep(3.0, -6.0, ring);
    let edge = px.min(py).min(w - px).min(h - py) + 6.0 * noise(px / 40.0, py / 40.0, 45);
    let brown = 0.17 * (-edge.max(0.0) / 22.0).exp() + tea;
    let c = blend(c.map(|v| v + light), PAPER.map(|v| v + 0.03), bare);
    [c[0] * (1.0 - 0.45 * brown), c[1] * (1.0 - 0.8 * brown), c[2] * (1.0 - 1.25 * brown)]
}

/// The hills, and the small signs that mean bog and wood.
fn hills(f: &Frame, s: &Survey, pen: &mut Pen, sheet: &mut [Rgb]) {
    let gap = if f.scale < 0.4 { 5.6 } else { 7.5 };
    let (mut reeds, mut trees) = (Vec::new(), Vec::new());
    for k in 0..=(f.size[1] as f32 / gap) as i32 {
        for i in 0..=(f.size[0] as f32 / gap) as i32 {
            let r = |salt: u32| rand01(i, k, 40 + salt);
            let mut p = Vec2::new(i as f32 + r(0), k as f32 + r(1)) * gap;
            let at = f.from + p / f.scale;
            if s.rise(at.x, at.y) < 1.0 {
                continue;
            }
            let up = s.slope(at.x, at.y, 14.0);
            let steep = up.length();
            let sort = s.wash(at.x, at.y).1;
            // Trees go in place of the strokes that shade a hill.
            if sort == Sort::Wood {
                if r(2) < 0.5 {
                    trees.push(p);
                }
                continue;
            }
            if steep < 0.17 {
                if r(2) < 0.22 && sort == Sort::Bog {
                    reeds.push(p);
                }
                continue;
            }
            let lee = (-up / steep).dot(LEE).max(-0.4);
            let press = smoothstep(0.17, 0.75, steep);
            let half = 0.24 + 0.42 * press + 0.14 * lee.max(0.0);
            let dark = 0.26 + 0.3 * press + 0.24 * lee;
            let long = (3.0 + 6.5 * press) * (0.75 + 0.5 * r(3));
            for bit in 0..3 {
                let at = f.from + p / f.scale;
                let next = p - s.slope(at.x, at.y, 14.0).normalize_or_zero() * long / 3.0;
                // The nib lifts as it goes down the hill.
                pen.stroke(p, next, half * (1.0 - 0.27 * bit as f32), dark);
                p = next;
            }
        }
    }
    pen.blot(sheet, SEPIA);
    // A little fir, the ones nearer the foot of the sheet standing in front.
    for p in trees {
        for (wide, y) in [(1.1, -4.6), (1.9, -2.6), (2.6, -0.4)] {
            pen.stroke(p + Vec2::new(0.0, y - 1.6), p + Vec2::new(-wide, y), 0.42, 0.75);
            pen.stroke(p + Vec2::new(0.0, y - 1.6), p + Vec2::new(wide, y), 0.42, 0.75);
        }
        pen.stroke(p + Vec2::Y * -0.8, p + Vec2::Y * 1.0, 0.4, 0.75);
    }
    pen.blot(sheet, [0.25, 0.33, 0.22]);
    for p in reeds {
        pen.stroke(p - Vec2::X * 2.6, p + Vec2::X * 2.6, 0.4, 0.6);
        for lean in [-1.3, 0.0, 1.3] {
            pen.stroke(p + Vec2::X * lean * 0.7, p + Vec2::new(lean * 1.5, -2.8), 0.35, 0.6);
        }
    }
}

/// Two lines with colour between them for the made road, a thinner pair for
/// gravel and a broken line for anything worse.
fn roads(f: &Frame, world: &World, pen: &mut Pen, sheet: &mut [Rgb]) {
    let wide = if f.scale > 0.8 { 2.6 } else { 1.0 + f.scale };
    let course = |r: &Road| r.pts.iter().map(|p| f.px(Vec2::new(p.x, p.z))).collect::<Vec<_>>();
    let of = |kind: Surface| world.roads.iter().filter(move |r| r.kind == kind);
    for r in of(Surface::Asphalt) {
        pen.line(&course(r), wide + 0.95, 0.95);
    }
    for r in of(Surface::Gravel) {
        pen.line(&course(r), wide * 0.62 + 0.55, 0.9);
    }
    pen.blot(sheet, INK);
    for r in of(Surface::Gravel) {
        pen.line(&course(r), wide * 0.62 - 0.3, 1.0);
    }
    pen.blot(sheet, [0.95, 0.88, 0.7]);
    for r in of(Surface::Asphalt) {
        pen.line(&course(r), wide, 1.0);
    }
    pen.blot(sheet, [0.87, 0.6, 0.33]);
    for r in world.roads.iter().filter(|r| !matches!(r.kind, Surface::Asphalt | Surface::Gravel)) {
        let mut gone = 0.0;
        for pair in course(r).windows(2) {
            if gone % 9.0 < 5.6 {
                pen.stroke(pair[0], pair[1], 0.75, 0.9);
            }
            gone += pair[0].distance(pair[1]);
        }
    }
    pen.blot(sheet, INK);
}

/// What people have built: a block of colour for each roof.
fn roofs(f: &Frame, world: &World, pen: &mut Pen, sheet: &mut [Rgb]) {
    let close = f.scale > 0.8;
    let built: Vec<_> = world.obstacles.iter().filter_map(|ob| {
        let (least, tin) = match ob.look {
            Look::House => (1.5, tango_core::homes::Home::of(world, ob).tin),
            Look::Depot => (2.0, 0x8c3a2d),
            Look::Hut | Look::Bunker => (1.6, TIN),
            Look::Pier => (0.7, TIN),
            Look::Light => (1.8, 0xb03a2c),
            Look::Shed | Look::Leanto if close => (0.8, TIN),
            _ => return None,
        };
        let half = (Vec2::new(ob.half.x, ob.half.z) * f.scale).max(Vec2::splat(least));
        Some((f.px(Vec2::new(ob.centre.x, ob.centre.z)), half, Vec2::from_angle(-ob.yaw), tin))
    }).collect();
    for &(at, half, long, _) in &built {
        pen.block(at, half + 0.8, long);
    }
    pen.blot(sheet, INK);
    // One pass of the pen for each colour there is.
    let mut tins: Vec<u32> = built.iter().map(|b| b.3).collect();
    tins.sort_unstable();
    tins.dedup();
    for tin in tins {
        for &(at, half, long, _) in built.iter().filter(|b| b.3 == tin) {
            pen.block(at, half, long);
        }
        // Printed a shade warmer and paler than it is, like the rest of the sheet.
        let ink = [(16, 0.12), (8, 0.09), (0, 0.05)].map(|(shift, warm)| (tin >> shift & 255) as f32 / 255.0 * 0.85 + warm);
        pen.blot(sheet, ink);
    }
}

pub fn draw(world: &World, s: &Survey, f: Frame) -> egui::ColorImage {
    let [w, h] = f.size;
    let mut sheet = by_rows(w, h, PAPER, |x, y| paint(&f, s, x as f32 + 0.5, y as f32 + 0.5));
    let mut pen = Pen::new(&f);
    hills(&f, s, &mut pen, &mut sheet);
    for burn in &world.burns {
        let pts: Vec<Vec2> = burn.pts.iter().map(|p| f.px(Vec2::new(p.x, p.z))).collect();
        for (i, pair) in pts.windows(2).enumerate() {
            // It gathers as it goes.
            let along = i as f32 / pts.len() as f32;
            pen.stroke(pair[0], pair[1], (0.7 + 0.8 * along) * f.scale.sqrt(), 0.9);
        }
    }
    if let Some(spring) = &world.spring {
        for pair in spring.runnel.windows(2).chain(spring.runoff.windows(2)) {
            let [a, b] = [pair[0], pair[1]].map(|p| f.px(Vec2::new(p.x, p.z)));
            pen.stroke(a, b, 0.6 * f.scale.sqrt(), 0.9);
        }
        let pool = f.px(spring.plan.pool);
        pen.stroke(pool, pool + Vec2::X * 0.1, (3.6 * f.scale).max(1.8), 0.9);
    }
    pen.blot(&mut sheet, BLUE);
    roads(&f, world, &mut pen, &mut sheet);
    roofs(&f, world, &mut pen, &mut sheet);
    if f.carried {
        sheet = by_rows(w, h, PAPER, |x, y| worn(&f, x as f32 + 0.5, y as f32 + 0.5, sheet[y * w + x]));
    }
    let bytes: Vec<u8> = sheet.iter().flatten().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8).collect();
    egui::ColorImage::from_rgb([w, h], &bytes)
}
