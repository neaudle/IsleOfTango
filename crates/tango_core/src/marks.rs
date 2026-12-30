// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What has gone over the ground and left its mark: tyre tracks, footprints,
//! hoofprints. One number to every 6 cm of soft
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
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Maker {
    Rover,
    Person(usize),
}

/// Somebody or something came by.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pass {
    pub who: Maker,
    /// Island time, s.
    pub t: f64,
    /// Which way it was going, radians clockwise from north.
    pub way: f32,
}

struct Chunk {
    press: Box<[u8]>,
    tended: u32,
    passes: Vec<Pass>,
    soil: Option<[Surface; 64]>,
}

// A cheap negative lookup for terrain sampling. Keep the revision across
// removal so a new track cannot reuse an in-flight painting of an old one.
#[derive(Default)]
struct Slot {
    turn: AtomicU32, // odd while occupied
    chunk: Mutex<Option<Box<Chunk>>>,
}

impl Slot {
    fn active(&self) -> bool {
        self.turn.load(Relaxed) & 1 != 0
    }

    fn remove(&self) {
        *self.chunk.lock().unwrap() = None;
        self.turn.fetch_add(1, Relaxed);
    }
}

pub struct Marks {
    chunks: Box<[Slot]>,
    /// Exactly the occupied slots, next to mend first. Lock before a slot
    /// when changing membership. Readers only lock one slot at a time.
    marked: Mutex<VecDeque<u32>>,
    /// Island minute, as of the last look round.
    now: AtomicU32,
}

impl Default for Marks {
    fn default() -> Self {
        Marks { chunks: (0..CW * CD).map(|_| Slot::default()).collect(), marked: Mutex::default(), now: AtomicU32::new(0) }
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
    fn slot(&self, cx: i32, cz: i32) -> Option<&Slot> {
        let slot = &self.chunks[place(cx, cz)?];
        slot.active().then_some(slot)
    }

    /// One cell, counted from the corner of the world.
    pub fn cell(&self, ix: i32, iz: i32) -> u8 {
        let n = N as i32;
        let Some(slot) = self.slot(ix.div_euclid(n), iz.div_euclid(n)) else { return 0 };
        slot.chunk.lock().unwrap().as_ref().map_or(0, |c| c.press[(iz.rem_euclid(n) * n + ix.rem_euclid(n)) as usize])
    }

    /// How hard the ground at a point has been pressed, 0..1.
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let (gx, gz) = (x / CELL - 0.5, z / CELL - 0.5);
        let (ix, iz) = (gx.floor() as i32, gz.floor() as i32);
        let n = N as i32;
        // Nearly all the ground there is has never been touched.
        let inside = ix.rem_euclid(n) < n - 1 && iz.rem_euclid(n) < n - 1;
        let (fx, fz) = (gx - ix as f32, gz - iz as f32);
        if inside {
            let Some(slot) = self.slot(ix.div_euclid(n), iz.div_euclid(n)) else { return 0.0 };
            let guard = slot.chunk.lock().unwrap();
            let Some(chunk) = guard.as_ref() else { return 0.0 };
            let i = (iz.rem_euclid(n) * n + ix.rem_euclid(n)) as usize;
            let v = |j: usize| chunk.press[j] as f32 / 255.0;
            return mix(mix(v(i), v(i + 1), fx), mix(v(i + N), v(i + N + 1), fx), fz);
        }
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
        let turn = self.chunks[place(cx, cz)?].turn.load(Relaxed);
        (turn & 1 != 0).then_some(turn)
    }

    /// Whoever has been through a chunk lately, the latest last.
    pub fn passes(&self, cx: i32, cz: i32) -> Vec<Pass> {
        let Some(slot) = self.slot(cx, cz) else { return Vec::new() };
        slot.chunk.lock().unwrap().as_ref().map_or(Vec::new(), |c| c.passes.clone())
    }

    /// Press every cell in a box around `mid` by however much of `gain` the
    /// shape has there, towards `most` and never beyond it.
    fn press(&self, mid: Vec2, reach: f32, gain: f32, most: f32, shape: impl Fn(Vec2) -> f32) {
        let lo = ((mid - reach) / CELL).floor().as_ivec2();
        let hi = ((mid + reach) / CELL).ceil().as_ivec2();
        let n = N as i32;
        let mut marked = self.marked.lock().unwrap();
        for iz in lo.y..=hi.y {
            for ix in lo.x..=hi.x {
                let share = shape(Vec2::new(ix as f32 + 0.5, iz as f32 + 0.5) * CELL);
                if share <= 0.0 {
                    continue;
                }
                let Some(k) = place(ix.div_euclid(n), iz.div_euclid(n)) else { continue };
                let slot = &self.chunks[k];
                let i = (iz.rem_euclid(n) * n + ix.rem_euclid(n)) as usize;
                let mut entry = slot.chunk.lock().unwrap();
                let was = entry.as_ref().map_or(0, |c| c.press[i]);
                let level = was as f32 / 255.0;
                let now = ((level + gain * share * (1.0 - level / most).max(0.0)) * 255.0).round() as u8;
                if now <= was {
                    continue;
                }
                let chunk = entry.get_or_insert_with(|| {
                    marked.push_back(k as u32);
                    slot.turn.fetch_add(1, Relaxed);
                    Box::new(Chunk { press: vec![0; N * N].into_boxed_slice(), tended: self.now.load(Relaxed), passes: Vec::new(), soil: None })
                });
                chunk.press[i] = now;
                slot.turn.fetch_add(2, Relaxed);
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
        let Some(slot) = self.slot(cx, cz) else { return };
        let mut entry = slot.chunk.lock().unwrap();
        let Some(chunk) = entry.as_mut() else { return };
        let passes = &mut chunk.passes;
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
        let mut marked = self.marked.lock().unwrap();
        let take = marked.len().div_ceil(60).max(4).min(marked.len());
        for _ in 0..take {
            let k = marked.pop_front().unwrap();
            let slot = &self.chunks[k as usize];
            let mut entry = slot.chunk.lock().unwrap();
            let chunk = entry.as_mut().unwrap();
            chunk.tended = chunk.tended.min(now);
            let hours = (now - chunk.tended) as f32 / 60.0;
            if hours < 1.0 {
                marked.push_back(k);
                continue;
            }
            // Land samples can read this very slot.
            let soil = chunk.soil;
            drop(entry);
            let corner = Vec2::new((k as usize % CW) as f32, (k as usize / CW) as f32) * CHUNK;
            let soil = soil.unwrap_or_else(|| {
                std::array::from_fn(|i| {
                    let p = corner + Vec2::new((i % 8) as f32 + 0.5, (i / 8) as f32 + 0.5);
                    world.ground(p.x, p.y).surface
                })
            });
            let middle = corner + CHUNK * 0.5;
            let wet = wet(middle);
            // Low sand is under the sea twice a day.
            let tide = world.landform(middle.x, middle.y) < 1.0;
            let mut entry = slot.chunk.lock().unwrap();
            let chunk = entry.as_mut().unwrap();
            chunk.soil = Some(soil);
            chunk.tended = now;
            let mut changed = false;
            let mut any = false;
            for (i, cell) in chunk.press.iter_mut().enumerate() {
                let was = *cell;
                if was == 0 {
                    continue;
                }
                let (ix, iz) = (i % N, i / N);
                let on = soil[iz * 8 / N * 8 + ix * 8 / N];
                let gone = hours * mends(on, was as f32 / 255.0, wet, tide) * 255.0;
                // Slower than a level an hour: some cells go now, some next time.
                let spread = ((ix * 7 + iz * 13 + now as usize) % 16) as f32 / 16.0;
                let left = was.saturating_sub((gone + spread).min(255.0) as u8);
                any |= left > 0;
                if left != was {
                    *cell = left;
                    changed = true;
                }
            }
            if any {
                marked.push_back(k);
                if changed {
                    slot.turn.fetch_add(2, Relaxed);
                }
            } else {
                *entry = None;
                slot.turn.fetch_add(1, Relaxed);
            }
        }
    }

    /// All of it in few enough bytes to keep: for every marked chunk where it
    /// is, when it was last tended and how many bytes follow, then its cells,
    /// with a run of untouched ones as a 0 and how many. Who came by is not
    /// kept.
    pub fn pack(&self) -> Vec<u8> {
        let marked: Vec<u32> = self.marked.lock().unwrap().iter().copied().collect();
        let mut out = Vec::new();
        for k in marked {
            let entry = self.chunks[k as usize].chunk.lock().unwrap();
            let Some(chunk) = entry.as_ref() else { continue };
            out.extend((k % CW as u32).to_le_bytes());
            out.extend((k / CW as u32).to_le_bytes());
            out.extend(chunk.tended.to_le_bytes());
            let size = out.len();
            out.extend([0; 4]);
            let mut cells = &chunk.press[..];
            while let Some(&v) = cells.first() {
                let run = if v == 0 { cells.iter().take(255).take_while(|v| **v == 0).count() } else { 1 };
                out.push(v);
                if v == 0 {
                    out.push(run as u8);
                }
                cells = &cells[run..];
            }
            let wrote = (out.len() - size - 4) as u32;
            out[size..size + 4].copy_from_slice(&wrote.to_le_bytes());
        }
        out
    }

    /// The ground as it was packed, in place of whatever is on it now. If any
    /// of it does not make sense, nothing is changed.
    pub fn unpack(&self, mut from: &[u8]) -> Result<(), &'static str> {
        const BAD: &str = "the tracks on it are garbled";
        let mut all = Vec::new();
        while !from.is_empty() {
            let (head, rest) = from.split_first_chunk::<16>().ok_or(BAD)?;
            let n = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
            let (cells, rest) = rest.split_at_checked(n(12) as usize).ok_or(BAD)?;
            from = rest;
            let mut press = Vec::with_capacity(N * N);
            let mut cells = cells.iter();
            while let Some(&v) = cells.next() {
                let run = if v == 0 { *cells.next().ok_or(BAD)? as usize } else { 1 };
                press.resize(press.len() + run, v);
            }
            if press.len() != N * N {
                return Err(BAD);
            }
            // Land that is no longer on the map is no loss.
            if let (Ok(cx), Ok(cz)) = (i32::try_from(n(0)), i32::try_from(n(4)))
                && let Some(k) = place(cx, cz)
            {
                all.push((k as u32, Box::new(Chunk { press: press.into_boxed_slice(), tended: n(8), passes: Vec::new(), soil: None })));
            }
        }
        self.clear();
        let mut marked = self.marked.lock().unwrap();
        for (k, chunk) in all {
            let slot = &self.chunks[k as usize];
            if slot.chunk.lock().unwrap().replace(chunk).is_none() {
                slot.turn.fetch_add(1, Relaxed);
                marked.push_back(k);
            }
        }
        Ok(())
    }

    /// Untouched ground everywhere.
    pub fn clear(&self) {
        let mut marked = self.marked.lock().unwrap();
        for k in marked.drain(..) {
            self.chunks[k as usize].remove();
        }
        self.now.store(0, Relaxed);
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
    fn a_faint_track_heals_then_gives_way_to_a_new_visitor() {
        let world = World::bench(Surface::Grass, 0.0, 0.0);
        let marks = &world.marks;
        let p = Vec2::splat(20.0);
        let visit = |who| {
            marks.dab(p, Vec2::Y, Vec2::splat(0.2), 0.02, 1.0);
            marks.sign(p, Pass { who, t: 0.0, way: 0.0 });
            marks.turn(2, 2).unwrap()
        };
        let first = visit(Maker::Person(0));
        let depth = marks.at(p.x, p.y);
        assert!(depth > 0.0);
        assert_eq!(marks.passes(2, 2)[0].who, Maker::Person(0));
        marks.tend(&world, 10800.0, |_| 0.0);
        assert_eq!(marks.turn(2, 2), None);
        assert!(marks.marked.lock().unwrap().is_empty());
        assert_ne!(visit(Maker::Rover), first);
        assert_eq!(marks.passes(2, 2).len(), 1);
        assert_eq!(marks.passes(2, 2)[0].who, Maker::Rover);
        marks.clear();
        assert_eq!(marks.turn(2, 2), None);
    }
}
