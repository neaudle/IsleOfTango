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
use serde::{Deserialize, Serialize};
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

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Maker {
    Rover,
    Bot,
    Wagon,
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

/// One chunk in a save: its cells as sixteen levels, `a` untouched to `p`
/// dug out, each after how many of it follow each other if more than one.
/// A..H preserve faint impressions that would otherwise round to untouched.
/// Older readers decode those as untouched, as before.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChunkSave {
    pub at: [u16; 2],
    pub press: String,
    pub tended: u32,
    #[serde(default, deserialize_with = "read_passes")]
    pub passes: Vec<Pass>,
}

/// Leaves out the marks of things the island no longer has.
fn read_passes<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Vec<Pass>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Known(Pass),
        Retired(serde::de::IgnoredAny),
    }
    let passes = Vec::<Saved>::deserialize(input)?;
    Ok(passes.into_iter().filter_map(|p| if let Saved::Known(p) = p { Some(p) } else { None }).collect())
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
                    world.land(p.x, p.y).surface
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

    /// Untouched ground everywhere.
    pub fn clear(&self) {
        let mut marked = self.marked.lock().unwrap();
        for k in marked.drain(..) {
            self.chunks[k as usize].remove();
        }
        self.now.store(0, Relaxed);
    }

    pub fn save(&self) -> Vec<ChunkSave> {
        let mut marked: Vec<_> = self.marked.lock().unwrap().iter().copied().collect();
        marked.sort_unstable();
        marked
            .into_iter()
            .filter_map(|k| {
                let entry = self.chunks[k as usize].chunk.lock().unwrap();
                let chunk = entry.as_ref()?;
                let press = pack(&chunk.press);
                let at = [(k as usize % CW) as u16, (k as usize / CW) as u16];
                Some(ChunkSave { at, press, tended: chunk.tended, passes: chunk.passes.clone() })
            })
            .collect()
    }

    pub fn load(&self, clock: f64, saved: &[ChunkSave]) {
        self.clear();
        self.now.store((clock / 60.0).max(0.0) as u32, Relaxed);
        let mut marked = self.marked.lock().unwrap();
        for s in saved {
            let Some(k) = place(s.at[0] as i32, s.at[1] as i32) else { continue };
            if let Some(press) = unpack(&s.press) {
                let slot = &self.chunks[k];
                let mut entry = slot.chunk.lock().unwrap();
                if entry.is_none() {
                    marked.push_back(k as u32);
                    slot.turn.fetch_add(1, Relaxed);
                } else {
                    slot.turn.fetch_add(2, Relaxed);
                }
                *entry = Some(Box::new(Chunk { press, tended: s.tended, passes: s.passes.clone(), soil: None }));
            }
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

fn pack(cells: &[u8]) -> String {
    let mut out = String::new();
    let mut run = (b'a', 0usize);
    let mut put = |symbol: u8, count: usize| {
        if count > 1 {
            out += &count.to_string();
        }
        if count > 0 {
            out.push(symbol as char);
        }
    };
    // Most of a marked square is still untouched, even along a busy track.
    for block in cells.chunks(32) {
        if run.0 == b'a' && block == [0; 32] {
            run.1 += 32;
            continue;
        }
        for &v in block {
            let symbol = match v {
                1..=8 => b'A' + v - 1,
                _ => b'a' + ((v as u16 + 8) / 17) as u8,
            };
            if symbol == run.0 {
                run.1 += 1;
            } else {
                put(run.0, run.1);
                run = (symbol, 1);
            }
        }
    }
    put(run.0, run.1);
    out
}

fn unpack(text: &str) -> Option<Box<[u8]>> {
    let mut cells = vec![0; N * N].into_boxed_slice();
    let mut any = false;
    let mut start = 0;
    let mut count = 0usize;
    for b in text.bytes() {
        let value = match b {
            b'0'..=b'9' => {
                count = (count * 10 + (b - b'0') as usize).min(cells.len());
                continue;
            }
            b'A'..=b'H' => b - b'A' + 1,
            _ => b.saturating_sub(b'a').min(15) * 17,
        };
        let end = (start + count.max(1)).min(cells.len());
        if value > 0 {
            cells[start..end].fill(value);
            any = true;
        }
        if end == cells.len() {
            break;
        }
        start = end;
        count = 0;
    }
    any.then_some(cells)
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
    fn a_faint_track_survives_reload_then_gives_way_to_a_new_visitor() {
        let world = World::bench(Surface::Grass, 0.0, 0.0);
        let marks = &world.marks;
        let p = Vec2::splat(20.0);
        let visit = |who| {
            marks.dab(p, Vec2::Y, Vec2::splat(0.2), 0.02, 1.0);
            marks.sign(p, Pass { who, t: 0.0, way: 0.0 });
            marks.turn(2, 2).unwrap()
        };
        let first = visit(Maker::Sheep);
        let depth = marks.at(p.x, p.y);
        assert!(depth > 0.0);
        marks.load(0.0, &marks.save());
        assert_eq!(marks.at(p.x, p.y), depth);
        assert_eq!(marks.passes(2, 2)[0].who, Maker::Sheep);
        marks.tend(&world, 10800.0, |_| 0.0);
        assert_eq!(marks.turn(2, 2), None);
        assert!(marks.marked.lock().unwrap().is_empty());
        assert!(marks.save().is_empty());
        assert_ne!(visit(Maker::Rover), first);
        assert_eq!(marks.passes(2, 2).len(), 1);
        assert_eq!(marks.passes(2, 2)[0].who, Maker::Rover);
        marks.clear();
        assert_eq!(marks.turn(2, 2), None);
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
        assert_eq!(unpack("999999999999999999999p").unwrap().len(), N * N);
        assert!(unpack("16384a").is_none());
        assert_eq!(&unpack("2abp").unwrap()[..4], &[0, 0, 17, 255]);
    }
}

#[cfg(test)]
mod endurance {
    use super::*;
    use std::time::Instant;

    // cargo test --lib long_routes -- --ignored --nocapture
    #[test]
    #[ignore = "track storage and timing probe"]
    fn long_routes() {
        let world = World::bench(Surface::Grass, 0.0, 0.0);
        let marks = &world.marks;
        let sample = |phase: &str| {
            let start = Instant::now();
            let saved = marks.save();
            let bytes = serde_json::to_vec(&saved).unwrap().len();
            let elapsed = start.elapsed();
            let queued = marks.marked.lock().unwrap().len();
            let allocated = marks.chunks.iter().filter(|slot| slot.chunk.lock().unwrap().is_some()).count();
            assert_eq!(allocated, queued);
            assert_eq!(queued, saved.len());
            eprintln!("{phase}: {queued} queued, {} KiB cells, {} saved, {bytes} bytes in {elapsed:?}", queued * N * N / 1024, saved.len());
            saved
        };
        for lap in 0..3 {
            let start = Instant::now();
            for row in 0..4 {
                let z = 1004.0 + (lap * 4 + row) as f32 * CHUNK;
                for x in 0..4096 {
                    for offset in [-0.25, 0.25] {
                        let p = Vec2::new(x as f32, z + offset);
                        marks.stroke(p, p + Vec2::X, 0.07, 0.16, 1.0);
                    }
                }
            }
            eprintln!("16 km {:?}", start.elapsed());
            let saved = sample("travel");
            assert_eq!(saved.len(), 2048);
            let clock = lap as f64 * 86400.0 * 3.0;
            let start = Instant::now();
            marks.load(clock, &saved);
            eprintln!("reload {:?}", start.elapsed());
            assert_eq!(sample("reload"), saved);
            let start = Instant::now();
            for _ in 0..360 {
                marks.tend(&world, clock + 86400.0 * 3.0, |_| 0.0);
            }
            eprintln!("heal and idle {:?}", start.elapsed());
            assert!(sample("healed").is_empty());
            marks.dab(Vec2::new(4.0, 1004.0), Vec2::Y, Vec2::splat(0.2), 0.7, 1.0);
            assert_eq!(sample("revisit").len(), 1);
            let start = Instant::now();
            marks.clear();
            eprintln!("restart {:?}", start.elapsed());
            assert!(sample("restart").is_empty());
        }
    }
}
