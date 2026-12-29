// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What has gone over the ground and left its mark: tyre tracks, footprints,
//! hoofprints, the grooves of a sled. One number to every 6 cm of soft
//! ground says how hard it has been pressed, from untouched to dug out.
//!
//! The marks belong to the `World`, so the wheels, the renderer and anybody
//! asking read the same ones. Pressed ground lies lower, rolls and grips
//! differently (`Surface::worn`) and shows (`marks_view.rs` in the window).
//! What presses it is `game/tracks.rs`. Left alone it mends: turf springs
//! back in a day or two, a worn line takes weeks, rain and tide are quicker.

use crate::noise::{mix, smoothstep};
use crate::world::{Surface, WORLD_D, WORLD_W, World};
use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

/// One pressed or unpressed bit of ground, m.
pub const CELL: f32 = 1.0 / 16.0;
/// Ground is kept a square this wide at a time, and only once marked, m.
pub const CHUNK: f32 = 8.0;
/// Cells along a chunk's side.
pub const N: usize = (CHUNK / CELL) as usize;
const CW: usize = (WORLD_W / CHUNK) as usize;
const CD: usize = (WORLD_D / CHUNK) as usize;
/// Pressed harder than this, ground is dug out and not just flattened.
pub const DUG: f32 = 0.6;
/// How many of the last to come by a chunk remembers.
const REMEMBERS: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Maker {
    Rover,
    Bot,
    Sled,
    Person(usize),
    Sheep,
}

/// Somebody or something came by.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Pass {
    pub who: Maker,
    /// Island time, s.
    pub t: f64,
    /// Which way it was going, radians clockwise from north.
    pub way: f32,
}

struct Chunk {
    press: Box<[AtomicU8]>,
    /// Goes up whenever anything here changes.
    turn: AtomicU32,
    /// Island minute up to which the ground has been given its time to mend.
    tended: AtomicU32,
    passes: Mutex<Vec<Pass>>,
    /// What the ground is, to the metre, for how it mends.
    soil: OnceLock<[Surface; 64]>,
}

pub struct Marks {
    chunks: Box<[OnceLock<Chunk>]>,
    /// Every chunk that has been marked since the start of the session.
    marked: Mutex<Vec<u32>>,
    /// Which of those is looked at next for mending.
    round: AtomicUsize,
    /// Island minute, as of the last look round.
    now: AtomicU32,
}

/// One chunk in a save: its cells as sixteen levels, `a` untouched to `p`
/// dug out, each after how many of it follow each other if more than one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChunkSave {
    pub at: [u16; 2],
    pub press: String,
    pub tended: u32,
    #[serde(default)]
    pub passes: Vec<Pass>,
}

impl Default for Marks {
    fn default() -> Self {
        Marks { chunks: (0..CW * CD).map(|_| OnceLock::new()).collect(), marked: Mutex::default(), round: AtomicUsize::new(0), now: AtomicU32::new(0) }
    }
}

fn place(cx: i32, cz: i32) -> Option<usize> {
    ((0..CW as i32).contains(&cx) && (0..CD as i32).contains(&cz)).then(|| cz as usize * CW + cx as usize)
}

/// The chunk a point is in.
pub fn chunk_of(p: Vec2) -> (i32, i32) {
    ((p.x / CHUNK).floor() as i32, (p.y / CHUNK).floor() as i32)
}

impl Marks {
    fn chunk(&self, cx: i32, cz: i32) -> Option<&Chunk> {
        self.chunks[place(cx, cz)?].get()
    }

    /// One cell, counted from the corner of the world.
    pub fn cell(&self, ix: i32, iz: i32) -> u8 {
        let n = N as i32;
        self.chunk(ix.div_euclid(n), iz.div_euclid(n)).map_or(0, |c| c.press[(iz.rem_euclid(n) * n + ix.rem_euclid(n)) as usize].load(Relaxed))
    }

    /// How hard the ground at a point has been pressed, 0..1.
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let (gx, gz) = (x / CELL - 0.5, z / CELL - 0.5);
        let (ix, iz) = (gx.floor() as i32, gz.floor() as i32);
        let n = N as i32;
        // Nearly all the ground there is has never been touched.
        let inside = ix.rem_euclid(n) < n - 1 && iz.rem_euclid(n) < n - 1;
        if inside && self.chunk(ix.div_euclid(n), iz.div_euclid(n)).is_none() {
            return 0.0;
        }
        let (fx, fz) = (gx - ix as f32, gz - iz as f32);
        let v = |dx: i32, dz: i32| self.cell(ix + dx, iz + dz) as f32 / 255.0;
        mix(mix(v(0, 0), v(1, 0), fx), mix(v(0, 1), v(1, 1), fx), fz)
    }

    /// The most pressed bit of ground within `reach` of a point: where, how hard.
    pub fn near(&self, p: Vec2, reach: f32) -> Option<(Vec2, f32)> {
        let k = (reach / CELL).ceil() as i32;
        let (cx, cz) = ((p.x / CELL) as i32, (p.y / CELL) as i32);
        let (x, z, v) = (-k..=k).flat_map(|dz| (-k..=k).map(move |dx| (cx + dx, cz + dz))).map(|(x, z)| (x, z, self.cell(x, z))).max_by_key(|&(_, _, v)| v)?;
        (v > 0).then(|| (Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * CELL, v as f32 / 255.0))
    }

    /// Changes whenever the marks in a chunk do. `None` while there are none.
    pub fn turn(&self, cx: i32, cz: i32) -> Option<u32> {
        self.chunk(cx, cz).map(|c| c.turn.load(Relaxed))
    }

    /// Whoever has been through a chunk lately, the latest last.
    pub fn passes(&self, cx: i32, cz: i32) -> Vec<Pass> {
        self.chunk(cx, cz).map_or(Vec::new(), |c| c.passes.lock().unwrap().clone())
    }

    fn open(&self, k: usize) -> &Chunk {
        self.chunks[k].get_or_init(|| {
            self.marked.lock().unwrap().push(k as u32);
            Chunk {
                press: (0..N * N).map(|_| AtomicU8::new(0)).collect(),
                turn: AtomicU32::new(1),
                tended: AtomicU32::new(self.now.load(Relaxed)),
                passes: Mutex::default(),
                soil: OnceLock::new(),
            }
        })
    }

    /// Press every cell in a box around `mid` by however much of `gain` the
    /// shape has there, towards `most` and never beyond it.
    fn press(&self, mid: Vec2, reach: f32, gain: f32, most: f32, shape: impl Fn(Vec2) -> f32) {
        let lo = ((mid - reach) / CELL).floor().as_ivec2();
        let hi = ((mid + reach) / CELL).ceil().as_ivec2();
        let n = N as i32;
        for iz in lo.y..=hi.y {
            for ix in lo.x..=hi.x {
                let share = shape(Vec2::new(ix as f32 + 0.5, iz as f32 + 0.5) * CELL);
                if share <= 0.0 {
                    continue;
                }
                let Some(k) = place(ix.div_euclid(n), iz.div_euclid(n)) else { continue };
                let chunk = self.open(k);
                let cell = &chunk.press[(iz.rem_euclid(n) * n + ix.rem_euclid(n)) as usize];
                let was = cell.load(Relaxed);
                let level = was as f32 / 255.0;
                let now = ((level + gain * share * (1.0 - level / most).max(0.0)) * 255.0).round() as u8;
                if now > was {
                    cell.store(now, Relaxed);
                    chunk.turn.fetch_add(1, Relaxed);
                }
            }
        }
    }

    /// Something `half` wide each side rolls or slides from one point to
    /// the next. Strokes laid end to end press each cell once.
    pub fn stroke(&self, from: Vec2, to: Vec2, half: f32, gain: f32, most: f32) {
        let len = from.distance(to);
        if len < 1e-4 {
            return;
        }
        let dir = (to - from) / len;
        self.press((from + to) * 0.5, len * 0.5 + half + CELL, gain, most, |p| {
            let d = p - from;
            if !(0.0..len).contains(&d.dot(dir)) {
                return 0.0;
            }
            ((half - d.perp_dot(dir).abs()) / CELL + 0.5).clamp(0.0, 1.0)
        });
    }

    /// Something is set down once: an oval, `half` across and along `way`.
    pub fn dab(&self, at: Vec2, way: Vec2, half: Vec2, gain: f32, most: f32) {
        self.press(at, half.max_element() + CELL, gain, most, |p| {
            let d = p - at;
            let out = (Vec2::new(d.perp_dot(way), d.dot(way)) / half).length();
            ((1.0 - out) * half.min_element() / CELL + 0.5).clamp(0.0, 1.0)
        });
    }

    /// Remember who came by. The same one again within the hour is one visit.
    pub fn sign(&self, at: Vec2, pass: Pass) {
        let (cx, cz) = chunk_of(at);
        let Some(chunk) = self.chunk(cx, cz) else { return };
        let mut passes = chunk.passes.lock().unwrap();
        if let Some(k) = passes.iter().position(|p| p.who == pass.who && (0.0..3600.0).contains(&(pass.t - p.t))) {
            passes.remove(k);
        }
        passes.push(pass);
        let over = passes.len().saturating_sub(REMEMBERS);
        passes.drain(..over);
    }

    /// Give a few chunks the time that has gone by since they last had it.
    /// Called about once a second; everything gets its turn.
    pub fn tend(&self, world: &World, clock: f64, wet: impl Fn(Vec2) -> f32) {
        let now = (clock / 60.0).max(0.0) as u32;
        self.now.store(now, Relaxed);
        let list: Vec<u32> = {
            let marked = self.marked.lock().unwrap();
            if marked.is_empty() {
                return;
            }
            let take = marked.len().div_ceil(60).max(4).min(marked.len());
            let from = self.round.fetch_add(take, Relaxed);
            (0..take).map(|i| marked[(from + i) % marked.len()]).collect()
        };
        for k in list {
            let Some(chunk) = self.chunks[k as usize].get() else { continue };
            let since = chunk.tended.load(Relaxed);
            if now < since {
                chunk.tended.store(now, Relaxed);
            }
            // An hour at a time at least, so slow mending is not rounded away.
            let hours = now.saturating_sub(since) as f32 / 60.0;
            if hours < 1.0 {
                continue;
            }
            chunk.tended.store(now, Relaxed);
            let corner = Vec2::new((k as usize % CW) as f32, (k as usize / CW) as f32) * CHUNK;
            let soil = chunk.soil.get_or_init(|| {
                std::array::from_fn(|i| {
                    let p = corner + Vec2::new((i % 8) as f32 + 0.5, (i / 8) as f32 + 0.5);
                    world.land(p.x, p.y).surface
                })
            });
            let middle = corner + CHUNK * 0.5;
            let wet = wet(middle);
            // Low sand is under the sea twice a day.
            let tide = world.landform(middle.x, middle.y) < 1.0;
            let mut changed = false;
            for (i, cell) in chunk.press.iter().enumerate() {
                let was = cell.load(Relaxed);
                if was == 0 {
                    continue;
                }
                let (ix, iz) = (i % N, i / N);
                let on = soil[iz * 8 / N * 8 + ix * 8 / N];
                let gone = hours * mends(on, was as f32 / 255.0, wet, tide) * 255.0;
                // Slower than a level an hour: some cells go now, some next time.
                let spread = ((ix * 7 + iz * 13 + now as usize) % 16) as f32 / 16.0;
                let left = was.saturating_sub((gone + spread).min(255.0) as u8);
                if left != was {
                    cell.store(left, Relaxed);
                    changed = true;
                }
            }
            if changed {
                chunk.turn.fetch_add(1, Relaxed);
            }
        }
    }

    /// Untouched ground everywhere.
    pub fn clear(&self) {
        for &k in self.marked.lock().unwrap().iter() {
            if let Some(chunk) = self.chunks[k as usize].get() {
                chunk.press.iter().for_each(|c| c.store(0, Relaxed));
                chunk.passes.lock().unwrap().clear();
                chunk.turn.fetch_add(1, Relaxed);
            }
        }
    }

    pub fn save(&self) -> Vec<ChunkSave> {
        let mut marked = self.marked.lock().unwrap().clone();
        marked.sort_unstable();
        marked
            .into_iter()
            .filter_map(|k| {
                let chunk = self.chunks[k as usize].get()?;
                let press = pack(chunk.press.iter().map(|c| c.load(Relaxed)))?;
                let at = [(k as usize % CW) as u16, (k as usize / CW) as u16];
                Some(ChunkSave { at, press, tended: chunk.tended.load(Relaxed), passes: chunk.passes.lock().unwrap().clone() })
            })
            .collect()
    }

    pub fn load(&self, clock: f64, saved: &[ChunkSave]) {
        self.clear();
        self.now.store((clock / 60.0).max(0.0) as u32, Relaxed);
        for s in saved {
            let Some(k) = place(s.at[0] as i32, s.at[1] as i32) else { continue };
            let chunk = self.open(k);
            for (cell, v) in chunk.press.iter().zip(unpack(&s.press)) {
                cell.store(v, Relaxed);
            }
            chunk.tended.store(s.tended, Relaxed);
            *chunk.passes.lock().unwrap() = s.passes.clone();
            chunk.turn.fetch_add(1, Relaxed);
        }
    }
}

/// The share of a full mark that goes in an hour.
fn mends(on: Surface, pressed: f32, wet: f32, tide: bool) -> f32 {
    match on {
        // Bent turf stands up again. Where it is worn to the earth it has to grow.
        Surface::Grass => mix(0.012, 0.0022, smoothstep(0.25, 0.45, pressed)),
        Surface::Sand if tide => 0.2,
        Surface::Sand => 0.022 * (1.0 + wet),
        Surface::Snow => 0.014,
        Surface::Mud => 0.012 * (1.0 + 2.0 * wet),
        Surface::Dirt | Surface::Gravel => 0.005 * (1.0 + 4.0 * wet),
        _ => 1.0,
    }
}

fn pack(cells: impl Iterator<Item = u8>) -> Option<String> {
    let mut out = String::new();
    let mut run = (0u8, 0usize);
    let mut any = false;
    let mut put = |level: u8, count: usize| {
        if count > 1 {
            out += &count.to_string();
        }
        if count > 0 {
            out.push((b'a' + level) as char);
        }
    };
    for v in cells {
        let level = ((v as u16 + 8) / 17) as u8;
        any |= level > 0;
        if level == run.0 {
            run.1 += 1;
        } else {
            put(run.0, run.1);
            run = (level, 1);
        }
    }
    put(run.0, run.1);
    any.then_some(out)
}

fn unpack(text: &str) -> impl Iterator<Item = u8> {
    let mut count = 0usize;
    text.bytes()
        .flat_map(move |b| {
            let run = match b {
                b'0'..=b'9' => {
                    count = (count * 10 + (b - b'0') as usize).min(N * N);
                    0
                }
                _ => std::mem::take(&mut count).max(1),
            };
            std::iter::repeat_n(b.saturating_sub(b'a').min(15) * 17, run)
        })
        .take(N * N)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strokes_end_to_end_press_the_ground_once() {
        let marks = Marks::default();
        let p = |i: i32| Vec2::new(100.0 + i as f32 * 0.043, 100.0);
        for i in 0..40 {
            marks.stroke(p(i), p(i + 1), 0.07, 0.3, 1.0);
        }
        for i in 4..36 {
            let v = marks.cell((p(i).x / CELL) as i32, (100.0 / CELL) as i32) as f32 / 255.0;
            assert!((v - 0.3).abs() < 0.01, "{v}");
        }
        assert_eq!(marks.at(101.0, 100.4), 0.0);
        assert_eq!(marks.at(4000.0, 2000.0), 0.0);
        assert_eq!(marks.at(-5.0, 9000.0), 0.0);
    }

    #[test]
    fn a_packed_chunk_opens_as_it_was() {
        let marks = Marks::default();
        marks.dab(Vec2::new(200.0, 304.0), Vec2::Y, Vec2::new(0.3, 0.6), 0.8, 1.0);
        let saved = marks.save();
        assert_eq!(saved.len(), 4, "it lies over the corner of four chunks");
        let again = Marks::default();
        again.load(0.0, &saved);
        assert_eq!(again.save(), saved);
        assert!((again.at(200.0, 304.0) - marks.at(200.0, 304.0)).abs() < 0.04);
        assert!(unpack("999999999999999999999p").count() <= N * N);
    }
}
