// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ground of the map: height tints, shaded relief, contours, shoals,
//! bogs, bare rock and trees, drawn from the island itself. It comes in
//! square sheets at five scales, each made on a thread of its own the first
//! time it is looked at. Until a fine one is ready the coarser one under it
//! shows, so nothing ever waits for the map.

use super::*;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, OnceLock};
use tango_core::homes::Home;
use tango_core::noise::smoothstep;
use tango_core::tide::RANGE;
use tango_core::world::{Look, Obstacle};

/// Pixels along a sheet's edge, and the edge it shares with its neighbours.
const SIDE: usize = 256;
const RIM: usize = 1;
/// Metres to a pixel at each scale, and the metres between contours and
/// between the heavier ones.
const SCALES: [(f32, f32, f32); 5] = [(8.0, 40.0, 200.0), (4.0, 20.0, 100.0), (2.0, 10.0, 50.0), (1.0, 5.0, 25.0), (0.5, 5.0, 25.0)];
/// How many sheets are kept when no more than this are on show.
const KEPT: usize = 220;

type Rgb = [f32; 3];
/// The sea by its depth at high water: what dries out at low tide is drawn as sand.
const SHOALS: [(f32, Rgb); 3] = [(5.0, [176.0, 211.0, 214.0]), (13.0, [156.0, 197.0, 206.0]), (f32::MAX, [138.0, 184.0, 197.0])];
pub(super) const SEA: Color32 = Color32::from_rgb(138, 184, 197);
const LAKE: Rgb = [128.0, 176.0, 194.0];
/// The land by its height.
const TINTS: [(f32, Rgb); 6] = [
    (0.0, [184.0, 200.0, 142.0]),
    (55.0, [203.0, 208.0, 152.0]),
    (140.0, [216.0, 201.0, 152.0]),
    (260.0, [199.0, 169.0, 127.0]),
    (390.0, [180.0, 154.0, 134.0]),
    (520.0, [206.0, 198.0, 192.0]),
];

/// Which scale, and which sheet of it east and south.
type Key = (usize, i32, i32);

/// Something built, as it stands on the ground.
pub struct Block {
    pub corners: [Vec2; 4],
    pub paint: Color32,
}

#[derive(Default)]
pub struct Sheets {
    island: Option<Island>,
    look: u64,
}

struct Island {
    seed: u32,
    made: HashMap<Key, (egui::TextureHandle, u64)>,
    coming: HashSet<Key>,
    post: (Sender<(Key, egui::ColorImage)>, Receiver<(Key, egui::ColorImage)>),
    tops: Arc<OnceLock<Vec<Vec3>>>,
    blocks: Vec<Block>,
    fences: Vec<[Vec2; 2]>,
}

fn hands() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6)
}

impl Sheets {
    /// Get the whole of both islands ready at the coarsest scale.
    pub fn start(&mut self, world: &Arc<World>) {
        if self.island.as_ref().is_some_and(|i| i.seed == world.seed) {
            return;
        }
        let tops = Arc::new(OnceLock::new());
        let (theirs, ground) = (tops.clone(), world.clone());
        std::thread::spawn(move || theirs.set(ground.summits()));
        let mut island = Island {
            seed: world.seed,
            made: HashMap::new(),
            coming: HashSet::new(),
            post: channel(),
            tops,
            blocks: world.obstacles.iter().filter_map(|o| Some(Block { corners: corners(o), paint: paint(world, o)? })).collect(),
            fences: world.obstacles.iter().filter(|o| o.look == Look::Fence).map(|o| {
                let along = o.dir_to_world(if o.half.x > o.half.z { Vec3::X * o.half.x } else { Vec3::Z * o.half.z });
                [(o.centre - along).xz(), (o.centre + along).xz()]
            }).collect(),
        };
        let whole = Rect::from_min_size(Pos2::ZERO, V2::new(WORLD_W, WORLD_D));
        for key in within(0, whole) {
            island.ask(world, key);
        }
        self.island = Some(island);
    }

    pub fn tops(&self) -> &[Vec3] {
        self.island.as_ref().and_then(|i| i.tops.get()).map_or(&[], |t| t)
    }

    pub fn blocks(&self) -> &[Block] {
        self.island.as_ref().map_or(&[], |i| &i.blocks)
    }

    pub fn fences(&self) -> &[[Vec2; 2]] {
        self.island.as_ref().map_or(&[], |i| &i.fences)
    }

    /// How many sheets are still being drawn.
    pub fn owed(&self) -> usize {
        self.island.as_ref().map_or(0, |i| i.coming.len())
    }

    /// Lay out the ground under a piece of the screen. `origin` is where the
    /// island's north-west corner would be, and `scale` points to a metre.
    pub fn paint(&mut self, painter: &egui::Painter, world: &Arc<World>, origin: Pos2, scale: f32) {
        self.start(world);
        self.look += 1;
        let Some(island) = &mut self.island else { return };
        let ctx = painter.ctx();
        while let Ok((key, image)) = island.post.1.try_recv() {
            island.coming.remove(&key);
            island.made.insert(key, (ctx.load_texture("map", image, egui::TextureOptions::LINEAR), self.look));
        }
        let clip = painter.clip_rect();
        let seen = Rect::from_min_max(((clip.min - origin) / scale).to_pos2(), ((clip.max - origin) / scale).to_pos2());
        let pixel = 1.0 / (scale * ctx.pixels_per_point());
        let best = SCALES.iter().position(|s| s.0 <= pixel * 1.4).unwrap_or(SCALES.len() - 1);
        for level in 0..=best {
            for key in within(level, seen) {
                let Some((sheet, used)) = island.made.get_mut(&key) else { continue };
                *used = self.look;
                let side = SIDE as f32 * SCALES[level].0;
                let at = Rect::from_min_size(origin + V2::new(key.1 as f32, key.2 as f32) * side * scale, V2::splat(side * scale));
                let edge = RIM as f32 / (SIDE + 2 * RIM) as f32;
                painter.image(sheet.id(), at, Rect::from_min_max(Pos2::new(edge, edge), Pos2::new(1.0 - edge, 1.0 - edge)), Color32::WHITE);
            }
        }
        // The middle of the picture first, and never more than a few at once.
        let mut wanted: Vec<Key> = within(best, seen).filter(|k| !island.made.contains_key(k) && !island.coming.contains(k)).collect();
        let middle = seen.center() / (SIDE as f32 * SCALES[best].0);
        wanted.sort_by(|a, b| {
            let far = |k: &Key| (k.1 as f32 + 0.5 - middle.x).hypot(k.2 as f32 + 0.5 - middle.y);
            far(a).total_cmp(&far(b))
        });
        for key in wanted.into_iter().take(hands().saturating_sub(island.coming.len())) {
            island.ask(world, key);
        }
        let shown = island.made.values().filter(|(_, used)| *used == self.look).count();
        let room = KEPT.max(shown * 2);
        if island.made.len() > room {
            let mut ages: Vec<(u64, Key)> = island.made.iter().filter(|(k, _)| k.0 > 0).map(|(k, (_, used))| (*used, *k)).collect();
            ages.sort_unstable();
            for (_, key) in ages.into_iter().take(island.made.len() - room) {
                island.made.remove(&key);
            }
        }
    }
}

impl Island {
    fn ask(&mut self, world: &Arc<World>, key: Key) {
        self.coming.insert(key);
        let (world, post) = (world.clone(), self.post.0.clone());
        // Nobody minds if the game has gone by the time it is drawn.
        std::thread::spawn(move || _ = post.send((key, draw(&world, key))));
    }
}

/// The sheets of a scale that a piece of the island lies on.
fn within(level: usize, seen: Rect) -> impl Iterator<Item = Key> {
    let side = SIDE as f32 * SCALES[level].0;
    let range = |from: f32, to: f32, all: f32| ((from / side).floor() as i32).max(0)..((to / side).ceil() as i32).min((all / side).ceil() as i32);
    let across = range(seen.min.x, seen.max.x, WORLD_W);
    range(seen.min.y, seen.max.y, WORLD_D).flat_map(move |j| across.clone().map(move |i| (level, i, j)))
}

fn corners(o: &Obstacle) -> [Vec2; 4] {
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| (o.centre + o.dir_to_world(Vec3::new(o.half.x * x, 0.0, o.half.z * z))).xz())
}

/// What colour a building is on the map: its own, as near as ink comes to it.
fn paint(world: &World, o: &Obstacle) -> Option<Color32> {
    let hex = match o.look {
        Look::House => Home::of(world, o).paint,
        Look::Depot => match o.tint {
            1 => 0x8c3a2d,
            tango_core::island::STAVEWICK_MILL => 0xa98a5e,
            _ => 0x4a5a63,
        },
        Look::Bunker => 0x77756f,
        Look::Hut => 0xd26a2c,
        Look::Light => 0xe9e4d6,
        Look::Shed | Look::Leanto | Look::Shelter | Look::Mast | Look::Relay => 0x5b5046,
        _ => return None,
    };
    Some(Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8))
}

fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

fn tint(h: f32) -> Rgb {
    let k = TINTS.iter().rposition(|t| t.0 <= h).unwrap_or(0);
    let Some(next) = TINTS.get(k + 1) else { return TINTS[k].1 };
    blend(TINTS[k].1, next.1, ((h - TINTS[k].0) / (next.0 - TINTS[k].0)).clamp(0.0, 1.0))
}

/// How much of a pixel a line `wide` pixels across covers, `off` metres of
/// height away from it on ground that rises `rise` metres to a pixel.
fn line(off: f32, rise: f32, wide: f32) -> f32 {
    (wide * 0.5 + 0.5 - off.abs() / rise.max(0.004)).clamp(0.0, 1.0)
}

fn draw(world: &World, (level, east, south): Key) -> egui::ColorImage {
    let (grain, step, heavy) = SCALES[level];
    const WIDE: usize = SIDE + 2 * RIM;
    const ALL: usize = WIDE + 2;
    let corner = Vec2::new(east as f32, south as f32) * SIDE as f32 * grain;
    let place = |i: usize, j: usize| corner + (Vec2::new(i as f32, j as f32) - RIM as f32 - 0.5) * grain;
    let ground: Vec<_> = (0..ALL * ALL).map(|k| {
        let p = place(k % ALL, k / ALL);
        world.survey(p.x, p.y)
    }).collect();
    let light = Vec3::new(-1.0, 1.35, -1.0).normalize();
    let mut page: Vec<Rgb> = Vec::with_capacity(WIDE * WIDE);
    for j in 0..WIDE {
        for i in 0..WIDE {
            let at = (j + 1) * ALL + i + 1;
            let g = ground[at];
            let slope = Vec2::new(ground[at + 1].height - ground[at - 1].height, ground[at + ALL].height - ground[at - ALL].height) * 0.5;
            let rise = slope.length();
            // Where this is on the whole map, so that patterns run on from
            // one sheet to the next.
            let (px, py) = (east * SIDE as i32 + i as i32, south * SIDE as i32 + j as i32);
            let stipple = py.rem_euclid(5) == 0 && (px + py / 5 % 2 * 4).rem_euclid(8) == 0;
            let p = place(i + 1, j + 1);
            let h = g.height;
            let lake = g.water.is_some_and(|level| level > 0.0);
            let shore = |c: Rgb, off: f32| blend(c, [70.0, 92.0, 100.0], 0.85 * line(off, rise, 1.3));
            if let Some(level) = g.water {
                page.push(if lake {
                    shore(LAKE, h - level)
                } else if h > -RANGE {
                    let sand = if stipple { [168.0, 154.0, 118.0] } else { [222.0, 214.0, 178.0] };
                    shore(blend(sand, SHOALS[0].1, 0.25), h)
                } else {
                    let k = SHOALS.iter().position(|s| -h < s.0).unwrap_or(0);
                    let edge = SHOALS.iter().take(2).map(|s| line(h + s.0, rise, 0.8)).fold(line(h + RANGE, rise, 0.8), f32::max);
                    blend(SHOALS[k].1, [92.0, 142.0, 160.0], 0.4 * edge)
                });
                continue;
            }
            let mut c = tint(h);
            let wood = world.habitat(p.x, p.y).wood;
            c = blend(c, [150.0, 176.0, 116.0], 0.65 * wood);
            c = match g.surface {
                Surface::Rock => blend(c, [160.0, 151.0, 144.0], 0.6),
                Surface::Snow => [243.0, 244.0, 245.0],
                Surface::Sand => if stipple && level > 1 { [170.0, 152.0, 112.0] } else { [226.0, 214.0, 170.0] },
                Surface::Mud if level > 0 => {
                    let dash = py.rem_euclid(5) == 0 && (px + py / 5 % 2 * 6).rem_euclid(12) < 7;
                    if dash { [92.0, 138.0, 146.0] } else { blend(c, [160.0, 186.0, 160.0], 0.5) }
                }
                Surface::Dirt if level > 2 => [168.0, 126.0, 88.0],
                _ => c,
            };
            // The light comes from the north-west, as it does on any map.
            let bold = [1.7, 1.35, 1.2, 1.1, 1.0][level];
            let normal = Vec3::new(-slope.x * bold / grain, 1.0, -slope.y * bold / grain).normalize();
            let lit = normal.dot(light) / light.y;
            c = if lit < 1.0 {
                blend(c, [c[0] * 0.44, c[1] * 0.46, c[2] * 0.6], ((1.0 - lit) * 0.85).min(1.0))
            } else {
                blend(c, [255.0, 250.0, 232.0], ((lit - 1.0) * 0.75).min(0.6))
            };
            // Contours thin out where a cliff would run them all together.
            let off = |step: f32| h - (h / step).round() * step;
            let crowd = |step: f32| smoothstep(2.0, 5.0, step / rise.max(1e-3));
            let fine = if h > step * 0.5 { line(off(step), rise, 0.8) * 0.42 * crowd(step) } else { 0.0 };
            let bolder = if h > heavy * 0.5 { line(off(heavy), rise, 1.5) * 0.72 * crowd(heavy) } else { 0.0 };
            c = blend(c, [104.0, 66.0, 38.0], fine.max(bolder));
            page.push(shore(c, if g.surface == Surface::Sand || h < 4.0 { h } else { f32::MAX }));
        }
    }
    if level > 1 {
        grown(world, &mut page, WIDE, place(1, 1), grain);
    }
    let bytes: Vec<u8> = page.iter().flat_map(|c| c.map(|v| v.clamp(0.0, 255.0) as u8)).collect();
    egui::ColorImage::from_rgb([WIDE, WIDE], &bytes)
}

/// Every tree, thicket and big stone, as wide as it is. `corner` is the
/// middle of the first pixel.
fn grown(world: &World, page: &mut [Rgb], wide: usize, corner: Vec2, grain: f32) {
    const CELL: f32 = 32.0;
    let span = wide as f32 * grain;
    let cells = |from: f32| ((from - CELL) / CELL).floor().max(0.0) as i32..=((from + span + CELL) / CELL) as i32;
    for cz in cells(corner.y) {
        for cx in cells(corner.x) {
            let (x, z) = ((cx as f32 + 0.5) * CELL, (cz as f32 + 0.5) * CELL);
            if x >= WORLD_W || z >= WORLD_D {
                continue;
            }
            for o in world.obstacles_near(x, z) {
                let (reach, ink) = match o.look {
                    Look::Spruce => (o.half.y * 0.34, [72.0, 104.0, 74.0]),
                    Look::Alder => (o.half.y * 0.6, [112.0, 138.0, 78.0]),
                    Look::Willow => (o.half.x, [132.0, 152.0, 92.0]),
                    Look::Rock if grain <= 1.0 => (o.half.x.max(o.half.z), [140.0, 132.0, 126.0]),
                    _ => continue,
                };
                let at = (o.centre.xz() - corner) / grain;
                let r = (reach / grain).max(0.75);
                for j in (at.y - r - 1.0).ceil().max(0.0) as usize..((at.y + r + 2.0).max(0.0) as usize).min(wide) {
                    for i in (at.x - r - 1.0).ceil().max(0.0) as usize..((at.x + r + 2.0).max(0.0) as usize).min(wide) {
                        let d = Vec2::new(i as f32, j as f32) - at;
                        let cover = (r + 0.5 - d.length()).clamp(0.0, 1.0);
                        // Lit from the same side as the hills.
                        let lit = 1.0 - 0.22 * ((d.x + d.y) / r).clamp(-1.0, 1.0);
                        let c = &mut page[j * wide + i];
                        *c = blend(*c, ink.map(|v| v * lit), cover);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sheets of one scale meet without a seam, and there is more on a
    /// finer one: the village shows its trees and paths only close to.
    #[test]
    fn sheets_meet_and_finer_ones_say_more() {
        let world = World::new(42);
        let (a, b) = (draw(&world, (2, 5, 4)), draw(&world, (2, 6, 4)));
        for j in 0..SIDE + 2 * RIM {
            assert_eq!(a.pixels[j * a.size[0] + SIDE], b.pixels[j * b.size[0]], "row {j}");
        }
        let kinds = |level: usize| {
            let side = SIDE as f32 * SCALES[level].0;
            let p = tango_core::island::KETTLE_SPRING;
            let at = world.places.iter().find(|q| q.name == p).unwrap().pos;
            let sheet = draw(&world, (level, (at.x / side) as i32, (at.y / side) as i32));
            sheet.pixels.iter().collect::<HashSet<_>>().len()
        };
        assert!(kinds(4) > 500);
    }
}
