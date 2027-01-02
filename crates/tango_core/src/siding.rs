// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The boards on the houses, and what becomes of a wall. Anything that runs into
//! one hard enough has boards off it, whoever is driving, and so now and then does
//! a gale. What comes off is a board like any other ([`Item`]), in the paint of the
//! house it came from, and there is a hole where it was until there is a board
//! in it again.
//!
//! Whoever lives there puts a fallen board back or accepts a replacement, by daylight
//! and in the dry, and is not fussy: it can be the one that came off or any other. A
//! wall wears what it was mended with.
//!
//! [`Bay`] is where a board can come off, worked out from the island. [`Gap`] is
//! a place where one has. A sound wall is not kept track of at all, and the boards
//! that are part of one wait out of the world (`is_spare`) until they are wanted.

use crate::cargo::{ADRIFT, Item, ItemKind, Point, rover_points};
use crate::errand::{Errand, Errands};
use crate::game::Game;
use crate::homes::{self, Home, Roof, Walls};
use crate::island::clear_of_things;
use crate::pasts::{Event, Hand};
use crate::people::Put;
use crate::rover::{Rover, STEP};
use crate::touch::outside;
use crate::world::{Look, Obstacle, World};
use glam::{Mat3, Quat, Vec2, Vec3, Vec3Swizzles};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

/// Half a board: its width, thickness and length, m.
pub const BOARD: Vec3 = Vec3::new(0.14, 0.016, 0.65);
/// How high the middle of each board that can come off is over the floor, m: where a
/// bumper gets it, and one more above. One that stands on end has the middle of it here.
const ROWS: [f32; 2] = [0.1, 0.4];
const ON_END: f32 = 0.6;
/// From one to the next along a wall, m.
const ALONG: f32 = 1.34;
const UPRIGHT: f32 = 0.34;
/// How far off the wall somebody stands to nail one up, m. Bent double, their
/// shoulders are half a metre ahead of their feet.
const STAND: f32 = 0.95;
/// How far the ground they stand on may be from the floor, below and above, m.
const FOOTING: Range<f32> = -0.85..0.25;

/// What the nails of the worst board and the best stand, N s, of what a corner of a
/// machine has behind it (`Rover::heft`). For the rover that is 5 m/s and 7 or so.
const HOLDS: Range<f32> = 15.0..22.0;
/// However heavy it is, slower than this it only leans on the wall, m/s.
const SHOVE: f32 = 2.2;
/// Every so much more has off another board as well, N s, and no more than this many.
const MORE: f32 = 8.0;
const MOST: usize = 3;
/// How far from where it was hit a board can be and still come off, along and up, m.
const STRUCK: Vec2 = Vec2::new(1.0, 0.75);
/// Seconds before anything can have off another.
const AGAIN: f32 = 0.6;

/// The wind that has them off, m/s, and the chance of one in every look round for
/// each m/s over that. It leaves off when there is this much to mend already.
const BLOWS: f32 = 7.5;
const TEARS: f32 = 0.0012;
const ENOUGH: usize = 4;

/// A board that a rover has brought this near a hole is what goes in it, m, on it or off it.
/// Anything further off is somebody else's.
const HANDED: f32 = 6.0;
/// Unless it went to get one because they asked. Then it is theirs if it stops outside, m.
const ASKED: f32 = 16.0;
/// Seconds between one look at the walls and the next.
const ASK: f32 = 1.5;
/// How long it takes to nail one up, s.
const NAILS: f32 = 4.0;
/// Minutes of the day when anybody goes out to it, and the rain they do it in.
const DAYTIME: Range<f32> = 400.0..1260.0;
const DRY: f32 = 0.12;

/// As many boards as can be off, or up in the wrong place, all over the island.
pub const SPARE: usize = 36;
const CLAP: &str = "clap-";
const TAGS: [&str; SPARE] = [
    "clap-0", "clap-1", "clap-2", "clap-3", "clap-4", "clap-5", "clap-6", "clap-7", "clap-8", "clap-9", "clap-10", "clap-11",
    "clap-12", "clap-13", "clap-14", "clap-15", "clap-16", "clap-17", "clap-18", "clap-19", "clap-20", "clap-21", "clap-22", "clap-23",
    "clap-24", "clap-25", "clap-26", "clap-27", "clap-28", "clap-29", "clap-30", "clap-31", "clap-32", "clap-33", "clap-34", "clap-35",
];

/// Boards that are nowhere until they come off a wall, for the island's stock.
pub(crate) fn spares() -> impl Iterator<Item = Item> {
    TAGS.into_iter().map(|tag| {
        let mut it = Item::at(ItemKind::Plank, ADRIFT, Quat::IDENTITY).tagged(tag);
        (it.carried, it.asleep) = (true, true);
        it
    })
}

/// Whether this board is out of the world, as part of some wall.
pub fn is_spare(it: &Item) -> bool {
    it.kind == ItemKind::Plank && it.carried && it.pos == ADRIFT && it.tag.starts_with(CLAP)
}

/// Where a board can come off a house.
#[derive(Clone, Debug)]
pub struct Bay {
    /// Which of the world's obstacles the house is.
    pub house: usize,
    pub put: Put,
    /// Out of the wall.
    pub out: Vec3,
    /// What the nails stand, N s.
    pub holds: f32,
}

/// A place where a board has come off.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Gap {
    /// Where it is, which is how a save knows it again.
    at: Vec3,
    /// The board that has gone up there since.
    pub board: Option<usize>,
    /// Since when it has been as it is, island seconds.
    since: f64,
    #[serde(skip)]
    pub bay: usize,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Siding {
    pub gaps: Vec<Gap>,
    /// The paint on each board that has been part of a wall.
    coats: BTreeMap<usize, u32>,
    /// Boards the rover had off, and has not made up for.
    wronged: Vec<usize>,
    pub(crate) errands: Errands,
    ask: f32,
    struck: f32,
    #[serde(skip)]
    pub bays: Arc<Vec<Bay>>,
    /// Each house that has any, and which they are.
    #[serde(skip)]
    houses: Arc<Vec<(usize, Range<usize>)>>,
}

/// Every board that can come off this house, whichever way up they are laid.
fn round(world: &World, house: usize, all: &mut Vec<Bay>) {
    let ob = &world.obstacles[house];
    let home = Home::of(world, ob);
    if let Some(kind) = homes::kind(ob) {
        return modelled(world, house, kind, all);
    }
    if home.walls == Walls::Stone {
        return;
    }
    let h = ob.half;
    let floor = homes::floor(ob);
    let upright = home.walls == Walls::Upright;
    let (half, step) = if upright { (Vec2::new(BOARD.x, BOARD.z), UPRIGHT) } else { (Vec2::new(BOARD.z, BOARD.x), ALONG) };
    let rows: &[f32] = if upright { &[ON_END] } else { &ROWS };
    let panes = homes::panes(ob);
    // The landing comes out in front of the door.
    let porch = world.plot_of(ob).map_or(0.8, |p| p.wide + 0.1);
    for out in [Vec3::Z, Vec3::X, Vec3::NEG_Z, Vec3::NEG_X] {
        // A garrison hut has sheet down its sides.
        if home.roof == Roof::Round && out.x != 0.0 {
            continue;
        }
        let (wide, deep, way) = if out.x == 0.0 { (h.x, h.z, Vec3::X) } else { (h.z, h.x, Vec3::Z) };
        let count = ((wide - 0.1 - half.x) * 2.0 / step).floor() as usize + 1;
        for k in 0..count {
            let x = (k as f32 - (count - 1) as f32 * 0.5) * step;
            if out == Vec3::Z && x.abs() < half.x + porch {
                continue;
            }
            let local = way * x + out * deep;
            let stand = ob.centre.xz() + ob.dir_to_world(local + out * STAND).xz();
            let ground = world.untrodden(stand.x, stand.y) - floor;
            if !FOOTING.contains(&ground) || !world.dry(stand.x, stand.y) || world.railing(stand, 0.3) || !clear_of_things(world, stand, 0.35) {
                continue;
            }
            for &y in rows {
                let glazed = |p: &homes::Pane| p.out == out && (p.along - x).abs() < p.size.x * 0.5 + 0.12 + half.x && (p.y - y).abs() < p.size.y * 0.5 + 0.12 + half.y;
                if panes.iter().any(glazed) || y + half.y < ground + 0.1 {
                    continue;
                }
                let face = ob.dir_to_world(out);
                let at = ob.centre.with_y(floor + y) + ob.dir_to_world(local) + face * (BOARD.y + 0.006);
                let long = if upright { Vec3::Y } else { ob.dir_to_world(way) };
                let lie = Quat::from_mat3(&Mat3::from_cols(face.cross(long), face, long));
                let good = world.scatter((at.x * 10.0) as i32, (at.z * 10.0) as i32, 1601 + (y * 10.0) as u32);
                let put = Put { at, stand, lie, fix: NAILS };
                all.push(Bay { house, put, out: face, holds: HOLDS.start + (HOLDS.end - HOLDS.start) * good });
            }
        }
    }
}

/// The same for a house modelled inside and out: along the outside of each length of
/// wall that stands on its floor. Its cladding stands this far proud of the wall, m.
const CLAD: f32 = 0.026;

fn modelled(world: &World, house: usize, kind: homes::Kind, all: &mut Vec<Bay>) {
    let ob = &world.obstacles[house];
    let layout = kind.layout();
    let floor = homes::floor(ob);
    let half = Vec2::new(BOARD.z, BOARD.x);
    // The windows cut each wall into pieces: put back together, by the face they
    // share, whatever stands on the floor. The entry's too: on a hillside the doorstep
    // is often the only wall with the ground near its foot.
    let mut faces: BTreeMap<(bool, i32), Vec<(f32, f32, f32, f32)>> = BTreeMap::new();
    for piece in layout.pieces.iter().filter(|p| p.look == Look::Wall && p.centre.y - p.half.y < 0.05) {
        let along_x = piece.half.x > piece.half.z;
        let (at, deep, mid, long) = if along_x {
            (piece.centre.z, piece.half.z, piece.centre.x, piece.half.x)
        } else {
            (piece.centre.x, piece.half.x, piece.centre.z, piece.half.z)
        };
        faces.entry((along_x, (at * 20.0).round() as i32)).or_default().push((mid - long, mid + long, piece.half.y * 2.0, deep));
    }
    for ((along_x, at), mut pieces) in faces {
        let at = at as f32 / 20.0;
        let (way, thin) = if along_x { (Vec3::X, Vec3::Z) } else { (Vec3::Z, Vec3::X) };
        pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Runs of wall with no gap in them, as high as their lowest piece.
        let mut runs: Vec<(f32, f32, f32, f32)> = Vec::new();
        for p in pieces {
            match runs.last_mut() {
                Some(r) if p.0 <= r.1 + 0.02 => *r = (r.0, r.1.max(p.1), r.2.min(p.2), r.3.max(p.3)),
                _ => runs.push(p),
            }
        }
        for (lo, hi, top, deep) in runs {
            for out in [thin, -thin] {
                let room = (hi - lo) * 0.5 - 0.1 - half.x;
                if room < 0.0 {
                    continue;
                }
                let count = (room * 2.0 / ALONG).floor() + 1.0;
                for k in 0..count as usize {
                    let x = (lo + hi) * 0.5 + (k as f32 - (count - 1.0) * 0.5) * ALONG;
                    let face = way * x + thin * at + out * (deep + CLAD);
                    // The room, or the entry, is on the other side.
                    let beyond = face + out * 0.3;
                    if layout.on_floor(Vec2::new(beyond.x, beyond.z)) {
                        continue;
                    }
                    let stand = homes::from_model(ob, kind, face + out * STAND).xz();
                    let ground = world.untrodden(stand.x, stand.y) - floor;
                    if !FOOTING.contains(&ground) || !world.dry(stand.x, stand.y) || world.railing(stand, 0.3) || !clear_of_things(world, stand, 0.35) {
                        continue;
                    }
                    let (out_w, long_w) = (ob.dir_to_world(out), ob.dir_to_world(way));
                    for &y in &ROWS {
                        if y + half.y > top - 0.05 || y - half.y < ground + 0.1 {
                            continue;
                        }
                        let at = homes::from_model(ob, kind, face.with_y(y)) + out_w * (BOARD.y + 0.006);
                        let lie = Quat::from_mat3(&Mat3::from_cols(out_w.cross(long_w), out_w, long_w));
                        let good = world.scatter((at.x * 10.0) as i32, (at.z * 10.0) as i32, 1601 + (y * 10.0) as u32);
                        all.push(Bay { house, put: Put { at, stand, lie, fix: NAILS }, out: out_w, holds: HOLDS.start + (HOLDS.end - HOLDS.start) * good });
                    }
                }
            }
        }
    }
}

impl Siding {
    /// Every wall sound.
    pub(crate) fn new(world: &World) -> Siding {
        let mut siding = Siding::default();
        siding.survey(world);
        siding
    }

    fn survey(&mut self, world: &World) {
        let (mut bays, mut houses) = (Vec::new(), Vec::new());
        for house in (0..world.obstacles.len()).filter(|&h| world.obstacles[h].look == Look::House) {
            let first = bays.len();
            round(world, house, &mut bays);
            if bays.len() > first {
                houses.push((house, first..bays.len()));
            }
        }
        (self.bays, self.houses) = (bays.into(), houses.into());
    }

    /// Put what was saved to the houses as they are now. A house that has been moved
    /// since has been put up again sound, and the boards that were on it are loose.
    pub(crate) fn bind(&mut self, world: &World) {
        self.survey(world);
        let bays = self.bays.clone();
        self.gaps.retain_mut(|g| {
            let bay = bays.iter().position(|b| b.put.at.distance(g.at) < 0.02);
            g.bay = bay.unwrap_or(0);
            bay.is_some()
        });
    }

    /// To the boards there are since the game changed. Whoever was seeing to one starts again.
    pub(crate) fn follow(&mut self, to: &crate::game::save::since::Moves) {
        for g in &mut self.gaps {
            g.board = g.board.and_then(|b| to.item(b));
        }
        self.coats = std::mem::take(&mut self.coats).into_iter().filter_map(|(b, paint)| Some((to.item(b)?, paint))).collect();
        self.wronged = self.wronged.iter().filter_map(|&b| to.item(b)).collect();
        self.errands = Errands::default();
    }

    /// Whether this is up on a house.
    pub fn has(&self, item: usize) -> bool {
        self.gaps.iter().any(|g| g.board == Some(item))
    }

    /// The paint on this board, if it has ever been part of a house.
    pub fn coat(&self, item: usize) -> Option<u32> {
        self.coats.get(&item).copied()
    }

    /// Places with nothing in them.
    pub fn open(&self) -> impl Iterator<Item = &Gap> {
        self.gaps.iter().filter(|g| g.board.is_none())
    }

    /// Whether this is something the rover broke and has done nothing about.
    pub(crate) fn wrong(&self, item: usize) -> bool {
        self.wronged.contains(&item)
    }

    /// How many boards are off this house, and how many are up that never belonged to it.
    pub fn state(&self, world: &World, house: usize) -> (usize, usize) {
        let mine = || self.gaps.iter().filter(|g| self.bays[g.bay].house == house);
        let paint = Home::of(world, &world.obstacles[house]).paint;
        (mine().filter(|g| g.board.is_none()).count(), mine().filter(|g| g.board.is_some_and(|b| self.coat(b) != Some(paint))).count())
    }

    /// Pushing about what it has broken is no favour, nor is having it land on the
    /// rack. Taking it up in the claw is a start on putting it right.
    pub(crate) fn no_favour(&mut self, items: &mut [Item], held: Option<usize>) {
        self.wronged.retain(|&i| held != Some(i));
        for &i in &self.wronged {
            items[i].favour = 0.0;
        }
    }
}

/// A chassis about to meet a wall.
struct Blow {
    /// How much there is in it, N s, and how fast it is closing, m/s.
    much: f32,
    closing: f32,
    at: Vec3,
    /// Out of the wall.
    out: Vec3,
}

/// The hardest any of it is about to.
fn meets(rover: &Rover, ob: &Obstacle) -> Option<Blow> {
    let points = rover_points(rover).into_iter().filter_map(|(what, local)| {
        let at = rover.pos + rover.rot * local;
        let (gap, out) = outside(ob, at);
        let closing = -rover.point_vel(at).dot(out);
        let girth = if let Point::Wheel(i) = what { rover.spec.wheels[i].radius() } else { 0.0 };
        (closing > SHOVE && out.y.abs() < 0.7 && gap < girth + 0.01 + closing * STEP).then(|| Blow { much: rover.heft(at) * closing, closing, at, out })
    });
    points.max_by(|a, b| a.much.total_cmp(&b.much))
}

impl Game {
    /// Before anything moves: what is about to run into a house.
    pub(crate) fn meet_walls(&mut self) {
        self.siding.struck = (self.siding.struck - STEP).max(0.0);
        if self.siding.struck > 0.0 {
            return;
        }
        let Some((bays, blow, by)) = self.about_to_hit() else { return };
        self.siding.struck = AGAIN;
        let all = self.siding.bays.clone();
        let along = blow.out.cross(Vec3::Y);
        // Whatever is up there and was near enough to feel it, the nearest first.
        let mut felt: Vec<(f32, usize)> = bays
            .filter(|&k| all[k].out.dot(blow.out) > 0.9 && self.whole(k))
            .filter_map(|k| {
                let off = blow.at - all[k].put.at;
                let off = Vec2::new(off.dot(along).abs(), off.y.abs());
                off.cmplt(STRUCK).all().then_some((off.length(), k))
            })
            .collect();
        felt.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut left = blow.much;
        for (nth, (_, k)) in felt.into_iter().take(MOST).enumerate() {
            let bay = &all[k];
            if left < bay.holds {
                break;
            }
            left -= MORE;
            // It springs off the wall, and lands on whoever did it.
            let throw = blow.out * (0.8 + blow.closing * 0.14) + Vec3::Y * (0.7 + blow.closing * 0.1);
            let Some(i) = self.board_off(k, throw) else { break };
            self.items[i].ang = along * 1.5 + bay.put.lie * Vec3::Z * (1.0 - nth as f32) * 1.4;
            if by == Hand::Rover {
                self.siding.wronged.push(i);
                crate::people::news::broken(&mut self.people, &self.world, bay.house, bay.put.at, self.clock);
            }
            self.at_house(bay.house, by, Event::Broken);
        }
    }

    /// The boards of the house something is about to run into, how hard and whose doing it is.
    fn about_to_hit(&self) -> Option<(Range<usize>, Blow, Hand)> {
        let towed = self.trailer.as_ref().filter(|t| t.hitched).map(|t| &t.body);
        let ours = [Some(&self.rover), towed].into_iter().flatten().map(|b| (b, Hand::Rover));
        ours.filter(|(b, _)| b.vel.length_squared() > SHOVE * SHOVE).find_map(|(body, by)| {
            let near = |ob: &Obstacle| ob.centre.xz().distance(body.pos.xz()) < ob.half.xz().length() + body.spec.reach() + 0.3;
            let walls = self.siding.houses.iter().map(|(house, bays)| (&self.world.obstacles[*house], bays));
            walls.filter(|(ob, _)| near(ob)).find_map(|(ob, bays)| Some((bays.clone(), meets(body, ob)?, by)))
        })
    }

    /// Whether there is a board here to come off.
    fn whole(&self, bay: usize) -> bool {
        self.siding.gaps.iter().all(|g| g.bay != bay || g.board.is_some())
    }

    /// One comes away, going this way.
    pub fn board_off(&mut self, k: usize, vel: Vec3) -> Option<usize> {
        if !self.whole(k) {
            return None;
        }
        let bay = self.siding.bays[k].clone();
        let mended = self.siding.gaps.iter().find(|g| g.bay == k).and_then(|g| g.board);
        let item = match mended {
            Some(item) => item,
            None => {
                let item = self.spare_board()?;
                self.siding.coats.insert(item, Home::of(&self.world, &self.world.obstacles[bay.house]).paint);
                item
            }
        };
        self.siding.gaps.retain(|g| g.bay != k);
        self.siding.gaps.push(Gap { at: bay.put.at, board: None, since: self.clock, bay: k });
        let it = &mut self.items[item];
        it.stand(bay.put.at + bay.out * 0.04, bay.put.lie);
        it.vel = vel;
        it.carried = false;
        (it.favour, it.brought) = (0.0, false);
        Some(item)
    }

    /// A board off no wall in particular. With none left, somebody has got round to painting over
    /// what was mended longest ago, and that is one.
    fn spare_board(&mut self) -> Option<usize> {
        if let Some(i) = (0..self.items.len()).find(|&i| is_spare(&self.items[i])) {
            return Some(i);
        }
        let ours = |g: &Gap| g.board.filter(|&b| self.items[b].tag.starts_with(CLAP));
        let mended = self.siding.gaps.iter().enumerate().filter_map(|(k, g)| Some((k, ours(g)?, g.since)));
        let (k, item, _) = mended.min_by(|a, b| a.2.total_cmp(&b.2))?;
        self.siding.gaps.remove(k);
        self.siding.coats.remove(&item);
        Some(item)
    }

    /// One board blew clear across the village into the depot yard. The others
    /// landed close enough for the neighbours to put back themselves.
    pub(crate) fn after_the_gale(&mut self) {
        let start = crate::island::START;
        let bays = self.siding.bays.clone();
        let far = |k: &usize| bays[*k].put.at.xz().distance(start);
        // Walls that somebody coming from there would see.
        let faces = |k: &usize| bays[*k].out.xz().dot(start - bays[*k].put.at.xz()) > 0.0;
        let mut near: Vec<usize> = (0..bays.len()).filter(|k| far(k) < 260.0 && faces(k)).collect();
        near.sort_by(|a, b| far(a).total_cmp(&far(b)));
        // A house across the road from the yard, within calling distance.
        let across = near.iter().position(|k| far(k) >= 32.0 && self.people.iter().any(|p| {
            p.house == Some(bays[*k].house) && !p.young && p.door.distance(start) < 45.0
        }));
        if let Some(index) = across {
            let first = near.remove(index);
            near.insert(0, first);
        }
        let mut done: Vec<usize> = Vec::new();
        for k in near {
            let bay = &bays[k];
            if done.len() == 3 {
                return;
            }
            if done.contains(&bay.house) {
                continue;
            }
            let Some(item) = self.board_off(k, Vec3::ZERO) else { return };
            done.push(bay.house);
            let from = if done.len() == 1 {
                start + Vec2::new(5.0, -2.0)
            } else {
                bay.put.at.xz() + bay.out.xz() * 0.6
            };
            let blown = bay.out.xz() * 1.3;
            // Somewhere round there that a board can lie.
            let lies = |p: &Vec2| clear_of_things(&self.world, *p, 0.6) && self.world.height(p.x, p.y) > 1.0 && self.world.slope_at(p.x, p.y) < 0.3;
            let at = (0..12).map(|t| from + Vec2::from_angle(t as f32 * 0.52).rotate(blown)).find(lies).unwrap_or(from);
            let along = bay.put.lie * Vec3::Z;
            let yaw = if along.y.abs() > 0.5 { 0.4 } else { along.x.atan2(along.z) + 0.2 };
            let laid = Item::on_ground(ItemKind::Plank, &self.world, at.x, at.y, yaw);
            self.items[item].stand(laid.pos, laid.rot);
            self.at_house(bay.house, Hand::Wind, Event::Broken);
        }
    }

    /// Ten times a second: what has been put up, what the wind does, and who is mending what.
    pub(crate) fn step_siding(&mut self, dt: f32) {
        if self.siding.bays.is_empty() {
            return;
        }
        let bays = self.siding.bays.clone();
        self.see_what_is_nailed(&bays);
        self.siding.ask -= dt;
        let look = self.siding.ask <= 0.0;
        if look {
            self.siding.ask = ASK;
            self.blow_on_walls(&bays);
        }
        self.mend_walls(&bays, look, dt);
        self.chores.extend(self.siding.errands.all.iter().map(Errand::chore));
    }

    /// How near a hole a board has to be brought to be meant for it.
    fn handed(&self, hole: Vec3) -> f32 {
        if self.asking.sent_for(hole) { ASKED } else { HANDED }
    }

    /// Pick up fallen siding in the yard without waiting for a delivery. Further
    /// afield, or on a rack, only take what a driver has brought for this wall.
    fn wall_board(&self, at: Vec3, errands: &Errands, take_from_rack: bool) -> Option<usize> {
        let far = self.handed(at);
        let off = |i: usize| self.items[i].pos.distance(at);
        let fits = |&i: &usize| {
            let it = &self.items[i];
            if it.kind != ItemKind::Plank || it.carried || off(i) >= far || errands.spoken(i) {
                return false;
            }
            if self.aboard(i) {
                return take_from_rack && self.brought(i);
            }
            self.brought(i) || off(i) < HANDED && self.siding.coat(i).is_some()
        };
        (0..self.items.len()).filter(fits).min_by(|&a, &b| off(a).total_cmp(&off(b)))
    }

    /// Holes that still need a delivery, by house.
    pub(crate) fn wants_boards(&self) -> Vec<(usize, Vec3)> {
        let bays = &self.siding.bays;
        let errands = &self.siding.errands;
        let open = self.siding.open().filter(|g| !errands.all.iter().any(|e| e.to == bays[g.bay].put));
        open.filter(|g| self.wall_board(g.at, errands, false).is_none()).map(|g| (bays[g.bay].house, g.at)).collect()
    }

    /// Whether what lies here is by some other hole, in a wall or a boat, than the one at `but`.
    pub(crate) fn bespoke(&self, at: Vec3, but: Vec3) -> bool {
        let walls = self.siding.open().map(|g| (g.at, HANDED));
        let boats = self.boats.all.iter().filter(|b| !b.sound()).map(|b| (b.pos, crate::boats::HERE));
        walls.chain(boats).any(|(place, far)| place.distance(but) > 0.1 && place.distance(at) < far)
    }

    /// Whichever wall it gets behind the boards of.
    fn blow_on_walls(&mut self, bays: &[Bay]) {
        let wind = self.weather.wind(self.clock);
        let chance = (wind.length() - BLOWS).max(0.0) * TEARS;
        // One draw to each look round, and the look rounds are 45 island seconds apart.
        let draw = |salt: i32| self.world.scatter((self.clock / 45.0) as i32, salt, 1610);
        if chance == 0.0 || self.siding.open().count() >= ENOUGH || draw(0) >= chance {
            return;
        }
        let k = ((draw(1) * bays.len() as f32) as usize).min(bays.len() - 1);
        let throw = bays[k].out * 1.2 + (wind * 0.25).extend(0.8).xzy();
        if self.board_off(k, throw).is_some() {
            self.at_house(bays[k].house, Hand::Wind, Event::Broken);
        }
    }

    /// A board that is where one goes, with nobody's hands on it any more, is up.
    fn see_what_is_nailed(&mut self, bays: &[Bay]) {
        for k in 0..self.siding.gaps.len() {
            let gap = self.siding.gaps[k];
            if gap.board.is_some() {
                continue;
            }
            let up = |i: &usize| {
                let it = &self.items[*i];
                it.kind == ItemKind::Plank && it.carried && it.pos.distance(gap.at) < 0.01 && !self.people.iter().any(|p| p.carrying == Some(*i))
            };
            let Some(i) = (0..self.items.len()).find(up) else { continue };
            (self.siding.gaps[k].board, self.siding.gaps[k].since) = (Some(i), self.clock);
            self.siding.wronged.retain(|&w| w != i);
            let by = self.siding.errands.all.iter().find(|e| e.item == i).map_or(Hand::Nobody, |e| Hand::Person(e.who));
            self.siding.errands.all.retain(|e| e.item != i);
            let house = bays[gap.bay].house;
            self.record_house(house, by, Event::Mended);
            if self.items[i].brought {
                self.owe_a_word(house, by, Event::Mended);
            }
        }
    }

    /// Whoever lives there puts up what has been brought, one board at a time each.
    fn mend_walls(&mut self, bays: &[Bay], look: bool, dt: f32) {
        let still = self.rover.vel.length() < 0.35;
        let mut errands = std::mem::take(&mut self.siding.errands);
        errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item) && !(still && self.items[e.item].pos.distance(e.to.at) < self.handed(e.to.at)));
        if look && DAYTIME.contains(&self.minute_of_day()) {
            for bay in self.siding.open().map(|g| &bays[g.bay]) {
                if errands.all.iter().any(|e| e.to == bay.put) || self.sky_at(bay.put.stand).rain > DRY {
                    continue;
                }
                let Some(item) = self.wall_board(bay.put.at, &errands, still) else { continue };
                if self.items[item].vel.length() >= 0.35 {
                    continue;
                }
                if let Some(who) = self.spare_hands(&errands, bay.house, |p| p.at().distance(bay.put.stand) < 60.0) {
                    errands.all.push(Errand::new(who, item, bay.put));
                }
            }
        }
        self.siding.errands = errands;
    }
}
