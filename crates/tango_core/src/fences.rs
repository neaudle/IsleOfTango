// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Garden fences. A fence is posts with two boards nailed to them from one to
//! the next, and the boards are boards: each is an [`Item`] like the ones lying
//! about the shore, and good for anything they are.
//!
//! What holds one up is its nails ([`Rail::nails`]), and anything that is too much
//! for them has it off: a rover or its trailer running into it, or a gale that
//! has worked at it for long enough. A knock that is not quite enough leaves
//! it looser. It is then lying there for anybody, the gap is a gap for wheels
//! and feet, and it stays one until there is a board in it again.
//!
//! The people of the house put it back, by daylight and in reasonable weather, with
//! whatever board is lying near. It need not be the one that came off.
//! They know whose doing it was if they were in, or somebody saw.
//!
//! [`Bay`] is where a board goes, worked out from the island. [`Rail`] is what changes.

use crate::cargo::{Item, ItemKind, WHEELS, rover_points};
use crate::errand::{Errand, Errands};
use crate::game::Game;
use crate::island::clear_of_things;
use crate::pasts::{Event, Hand};
use crate::people::{Put, Resident};
use crate::rover::{Rover, STEP};
use crate::touch::outside;
use crate::world::plots::{LANDING, Plot};
use crate::world::{Look, Obstacle, World};
use glam::{Mat3, Quat, Vec2, Vec3, Vec3Swizzles};
use std::sync::LazyLock;

/// From one post to the next: as long as a board, m.
const BAY: f32 = 1.3;
/// Half the thickness of a post, and how far it stands out of the ground, m.
const POST: f32 = 0.045;
const TALL: f32 = 0.86;
/// How high the middle of each board is, m.
const HEIGHTS: [f32; 2] = [0.22, 0.66];
/// The share of houses that have one.
const FENCED: f32 = 0.24;
/// How far past the side of a house it goes, and how far back from the front line, in bays.
const ASIDE: f32 = 3.0;
const BACK: usize = 2;
/// How near the edge of a road one may stand, m.
const VERGE: f32 = 0.85;
/// Fewer than this and it is not worth the nails.
const FEWEST: usize = 5;

/// What new nails stand, N s: the whole rover at not much over a walk.
const HOLDS: f32 = 24.0;
/// A touch is no knock, N s, and how much of what a knock had in it goes on the nails.
const TOUCH: f32 = 7.0;
const LOOSENS: f32 = 0.3;
/// Seconds before the same shove counts as another.
const AGAIN: f32 = 0.6;
/// The wind that starts to work at them, m/s, and how much of a nail goes in a
/// second of the height of a gale.
const BLOWS: f32 = 6.5;
const WORKS: f32 = 6e-5;

/// A board this near a gap is what goes in it, m.
const HERE: f32 = 12.0;
/// Seconds between one look round the garden and the next.
const ASK: f32 = 1.5;
/// How long it takes to nail one up, s.
const NAILS: f32 = 3.0;
/// Minutes of the day when anybody goes out to it, and the rain they do it in.
const DAYTIME: std::ops::Range<f32> = 400.0..1260.0;
const DRY: f32 = 0.12;

/// More names than there will ever be boards.
static TAGS: LazyLock<Vec<String>> = LazyLock::new(|| (0..1000).map(|k| format!("rail-{k}")).collect());

/// The place for one board.
#[derive(Clone, Debug)]
pub struct Bay {
    /// Which of the world's obstacles stands for the board while it is up, and the house it belongs to.
    pub ob: usize,
    pub house: usize,
    /// Somebody grown up lives there.
    lived_in: bool,
    pub put: Put,
    /// Away from the posts: the side it is nailed to.
    out: Vec3,
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Rail {
    /// Where it is, which is how a save knows it again.
    at: Vec3,
    /// The board that is up.
    pub board: Option<usize>,
    /// What is left of the nails, 0..1.
    pub nails: f32,
    /// Seconds since the last knock, counting down.
    knocked: f32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Fences {
    /// One to a bay, in the same order.
    pub rails: Vec<Rail>,
    /// Boards the rover had off, and has not made up for.
    pub(crate) wronged: Vec<usize>,
    pub(crate) errands: Errands,
    ask: f32,
    #[serde(skip)]
    pub bays: std::sync::Arc<Vec<Bay>>,
}

/// (There is no timber to spare for it on the other island.)
/// The posts and rails of every garden there is room for one round, for the
/// island to be made with. The front goes along the street with a way in at the steps,
/// and round both sides. The back is open to the hill.
pub(crate) fn lay(world: &World) -> Vec<Obstacle> {
    let mut all = Vec::new();
    for plot in world.plots.all.iter().filter(|p| p.centre.y < crate::island::sound::SHORE && world.scatter(p.centre.x as i32, p.centre.y as i32, 1501) < FENCED) {
        let bays = round(world, plot);
        if bays.len() < FEWEST {
            continue;
        }
        let mut posts: Vec<Vec2> = Vec::new();
        for (a, b, out) in bays {
            for p in [a, b] {
                if posts.iter().all(|q| q.distance(p) > 0.1) {
                    posts.push(p);
                    let ground = world.untrodden(p.x, p.y);
                    let half = Vec3::new(POST, (TALL + 0.4) * 0.5, POST);
                    all.push(Obstacle { look: Look::Paling, centre: Vec3::new(p.x, ground + TALL - half.y, p.y), half, yaw: plot.yaw, tint: posts.len() as u8 });
                }
            }
            let (low, high) = (world.untrodden(a.x, a.y), world.untrodden(b.x, b.y));
            let (board, _) = ItemKind::Plank.build();
            let at = (a + b) * 0.5 + out * (POST + board.y);
            for (tint, up) in HEIGHTS.into_iter().enumerate() {
                let centre = Vec3::new(at.x, (low + high) * 0.5 + up, at.y);
                // Thick enough that nothing goes through between one step and the next.
                let half = Vec3::new(board.z, board.x + (high - low).abs() * 0.4, 0.035);
                all.push(Obstacle { look: Look::Rail, centre, half, yaw: out.x.atan2(out.y), tint: tint as u8 });
            }
        }
    }
    all
}

/// Each stretch between two posts, and which way is out of the garden.
fn round(world: &World, plot: &Plot) -> Vec<(Vec2, Vec2, Vec2)> {
    let turn = |v: Vec2| (plot.out(v) - plot.out(Vec2::ZERO)).normalize();
    let off_road = |p: Vec2| {
        world.roads.iter().all(|r| r.pts.windows(2).all(|l| {
            let (a, b) = (l[0].xz(), l[1].xz());
            let on = a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
            p.distance(on) > r.half_width + VERGE
        }))
    };
    let wide = ((plot.half.x + ASIDE - plot.wide.max(1.0) - 0.4) / BAY).floor() as usize;
    let gate = plot.wide.max(1.0) + 0.4;
    // As far out as there is room for between the house and the road.
    let corners = [-1.0, 1.0].map(|s| s * (gate + wide as f32 * BAY));
    let front = (0..14).map(|k| plot.half.y + LANDING + plot.run + 0.5 - 0.2 * k as f32).find(|&z| {
        z > plot.half.y + 0.9 && corners.iter().chain(&[-gate, gate]).all(|&x| off_road(plot.out(Vec2::new(x, z))))
    });
    let Some(front) = front else { return Vec::new() };
    let stands = |a: Vec2, b: Vec2, out: Vec2| {
        let fall = (world.untrodden(a.x, a.y) - world.untrodden(b.x, b.y)).abs();
        fall < 0.42
            && (0..=4).map(|k| a.lerp(b, k as f32 / 4.0)).all(|p| {
                off_road(p) && world.dry(p.x, p.y) && clear_of_things(world, p, 0.4) && !world.railing(p, 0.4)
                    && world.plots.all.iter().all(|q| q.centre == plot.centre || q.gate().distance(p) > 2.4)
            })
            // Somebody has to be able to get at it.
            && clear_of_things(world, (a + b) * 0.5 + out * STAND, 0.35)
    };
    let mut bays = Vec::new();
    for side in [-1.0, 1.0] {
        let at = |x: f32, z: f32| plot.out(Vec2::new(side * x, z));
        for k in 0..wide {
            let x = gate + k as f32 * BAY;
            bays.push((at(x, front), at(x + BAY, front), turn(Vec2::Y)));
        }
        let x = gate + wide as f32 * BAY;
        for k in 0..BACK {
            let z = front - k as f32 * BAY;
            bays.push((at(x, z), at(x, z - BAY), turn(Vec2::X * side)));
        }
    }
    bays.retain(|&(a, b, out)| stands(a, b, out));
    bays
}

/// How far off somebody stands to nail one up, m. Bent double, their shoulders
/// are half a metre ahead of their feet.
const STAND: f32 = 1.05;

impl Bay {
    pub(crate) fn all(world: &World, people: &[Resident]) -> Vec<Bay> {
        let homes: std::collections::BTreeSet<usize> = people.iter().filter(|p| !p.young).filter_map(|p| p.house).collect();
        let houses: Vec<usize> = (0..world.obstacles.len()).filter(|&h| world.obstacles[h].look == Look::House).collect();
        let rails = world.obstacles.iter().enumerate().filter(|(_, o)| o.look == Look::Rail);
        rails
            .map(|(ob, o)| {
                let wall = |h: &usize| {
                    let house = &world.obstacles[*h];
                    let q = house.to_local(o.centre).abs();
                    Vec2::new(q.x - house.half.x, q.z - house.half.z).max(Vec2::ZERO).length()
                };
                let house = houses.iter().copied().min_by(|a, b| wall(a).total_cmp(&wall(b))).expect("a fence round no house");
                let (along, out) = (o.dir_to_world(Vec3::X), o.dir_to_world(Vec3::Z));
                let end = |s: f32| (o.centre + along * o.half.x * s - out * POST).xz();
                let ground = |s: f32| world.untrodden(end(s).x, end(s).y);
                let along = (along * o.half.x * 2.0 + Vec3::Y * (ground(1.0) - ground(-1.0))).normalize();
                let lie = Quat::from_mat3(&Mat3::from_cols(out.cross(along), out, along));
                let put = Put { at: o.centre, stand: (o.centre + out * STAND).xz(), lie, fix: NAILS };
                Bay { ob, house, lived_in: homes.contains(&house), put, out }
            })
            .collect()
    }

    /// The board that is up here when the island is new.
    fn board(&self, k: usize) -> Item {
        let mut it = Item::at(ItemKind::Plank, self.put.at, self.put.lie).tagged(TAGS.get(k).map_or("", |t| t.as_str()));
        it.carried = true;
        it.asleep = true;
        it
    }
}

/// Every board there is in a fence, as it was put up.
pub(crate) fn boards(bays: &[Bay]) -> impl Iterator<Item = Item> + '_ {
    bays.iter().enumerate().map(|(k, bay)| bay.board(k))
}

impl Fences {
    /// Every fence whole, with its boards the last of the things there are, from `first` on.
    pub(crate) fn new(world: &World, bays: Vec<Bay>, first: usize) -> Fences {
        let rail = |(k, bay): (usize, &Bay)| {
            let at = bay.put.at;
            // Some have been up for years.
            Rail { at, board: Some(first + k), nails: world.scatter((at.x * 10.0) as i32, (at.z * 10.0) as i32, 1502 + (k % 2) as u32).max(0.004), knocked: 0.0 }
        };
        Fences { rails: bays.iter().enumerate().map(rail).collect(), bays: bays.into(), ..Default::default() }
    }

    /// Put what was saved to the bays of the island as it is now.
    pub(crate) fn bind(&mut self, world: &World, bays: Vec<Bay>) -> Result<(), String> {
        let saved = std::mem::take(&mut self.rails);
        let find = |bay: &Bay| saved.iter().find(|r| r.at.distance(bay.put.at) < 0.05).copied().ok_or("a fence has changed");
        self.rails = bays.iter().map(find).collect::<Result<_, _>>()?;
        self.bays = bays.into();
        for (bay, rail) in self.bays.iter().zip(&self.rails) {
            world.set_up(bay.ob, rail.board.is_some());
        }
        Ok(())
    }

    /// Which of this many things are boards that are up in one.
    pub fn nailed(&self, items: usize) -> Vec<bool> {
        let mut all = vec![false; items];
        for i in self.rails.iter().filter_map(|r| r.board) {
            all[i] = true;
        }
        all
    }

    /// How many boards are off.
    pub fn gaps(&self) -> usize {
        self.rails.iter().filter(|r| r.board.is_none()).count()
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

/// The hardest a chassis is about to meet a board: how much there is in it, N s,
/// how fast it is closing, where, and the way out.
fn meets(rover: &Rover, ob: &Obstacle) -> Option<(f32, f32, Vec3, Vec3)> {
    let points = rover_points(rover).into_iter().enumerate().filter_map(|(i, local)| {
        let p = rover.pos + rover.rot * local;
        let (gap, n) = outside(ob, p);
        let closing = -rover.point_vel(p).dot(n);
        let girth = if WHEELS.contains(&i) { rover.spec.wheel_radius } else { 0.0 };
        (closing > 0.0 && n.y.abs() < 0.7 && gap < girth + 0.01 + closing * STEP).then(|| (rover.heft(p) * closing, closing, p, n))
    });
    points.max_by(|a, b| a.0.total_cmp(&b.0))
}

impl Game {
    /// Before the rover moves: what it and the trailer are about to run into.
    pub(crate) fn meet_fences(&mut self) {
        let bays = self.fences.bays.clone();
        for towed in [false, true] {
            let Some(chassis) = (if towed { self.trailer.as_mut().map(|t| &mut t.body) } else { Some(&mut self.rover) }) else { continue };
            if chassis.vel.length_squared() < 0.16 {
                continue;
            }
            let reach = chassis.spec.reach() + 0.8;
            for (k, bay) in bays.iter().enumerate() {
                if bay.put.at.distance_squared(chassis.pos) > reach * reach || self.fences.rails[k].board.is_none() {
                    continue;
                }
                let Some((blow, closing, p, n)) = meets(chassis, &self.world.obstacles[bay.ob]) else { continue };
                let rail = &mut self.fences.rails[k];
                let holds = HOLDS * rail.nails;
                if blow < holds {
                    if blow > TOUCH && rail.knocked <= 0.0 {
                        rail.nails -= LOOSENS * blow / HOLDS;
                    }
                    rail.knocked = AGAIN;
                    continue;
                }
                // What it took to have it off is gone out of the machine.
                chassis.jolt(p, n * holds);
                let throw = -n * closing * 0.7 + Vec3::Y * 0.6;
                let at = bay.put.at;
                if let Some(i) = self.drop_rail(k, throw) {
                    // Taken by one end, it swings.
                    self.items[i].ang = (p - at).cross(throw).clamp_length_max(6.0);
                    self.fences.wronged.push(i);
                    crate::people::news::broken(&mut self.people, &self.world, bay.house, at, self.clock);
                    self.at_house(bay.house, Hand::Rover, Event::Broken);
                }
                // The borrow of the chassis is up. The next board can wait a step.
                break;
            }
        }
    }

    /// One comes away, going this way.
    pub(crate) fn drop_rail(&mut self, k: usize, vel: Vec3) -> Option<usize> {
        let bay = &self.fences.bays[k];
        let i = self.fences.rails[k].board.take()?;
        self.fences.rails[k].nails = 0.0;
        self.world.set_up(bay.ob, false);
        let it = &mut self.items[i];
        it.stand(bay.put.at, bay.put.lie);
        // Pushed at from outside, it breaks past the posts it was on.
        let clear = it.half.y * 2.0 + 0.012;
        it.pos += bay.out * if vel.dot(bay.out) < 0.0 { -(POST * 2.0 + clear) } else { clear * 0.4 };
        it.vel = vel;
        it.carried = false;
        it.favour = 0.0;
        Some(i)
    }

    /// Ten times a second: what the wind does to them, and who is mending what.
    pub(crate) fn step_fences(&mut self, dt: f32) {
        if self.fences.bays.is_empty() {
            return;
        }
        let bays = self.fences.bays.clone();
        self.see_what_is_nailed(&bays);
        for rail in &mut self.fences.rails {
            rail.knocked = (rail.knocked - dt).max(0.0);
        }
        self.fences.ask -= dt;
        let look = self.fences.ask <= 0.0;
        if look {
            self.fences.ask = ASK;
            self.blow_on_fences(&bays);
        }
        self.mend_fences(&bays, look, dt);
        self.chores.extend(self.fences.errands.all.iter().map(Errand::chore));
    }

    /// What the wind has done to them since the last look.
    fn blow_on_fences(&mut self, bays: &[Bay]) {
        let wind = self.weather.wind(self.clock);
        let strain = (wind.length() - BLOWS).max(0.0) * WORKS * ASK;
        if strain == 0.0 {
            return;
        }
        for (k, bay) in bays.iter().enumerate() {
            if self.fences.rails[k].board.is_none() {
                continue;
            }
            self.fences.rails[k].nails -= strain * self.weather.gust(self.clock, bay.put.at.xz());
            if self.fences.rails[k].nails <= 0.0 {
                self.drop_rail(k, bay.out * 0.5 + (wind * 0.06).extend(0.0).xzy());
                self.at_house(bay.house, Hand::Wind, Event::Broken);
            }
        }
    }

    /// A board that is where one goes, with nobody's hands on it any more, is up.
    fn see_what_is_nailed(&mut self, bays: &[Bay]) {
        if self.fences.gaps() == 0 {
            return;
        }
        let nailed = self.fences.nailed(self.items.len());
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if nailed[i] || it.kind != ItemKind::Plank || !it.carried || self.people.iter().any(|p| p.carrying == Some(i)) {
                continue;
            }
            let Some(k) = (0..bays.len()).find(|&k| self.fences.rails[k].board.is_none() && bays[k].put.at.distance(it.pos) < 0.01) else { continue };
            let rail = &mut self.fences.rails[k];
            (rail.board, rail.nails) = (Some(i), 1.0);
            self.world.set_up(bays[k].ob, true);
            self.fences.wronged.retain(|&w| w != i);
            let by = self.fences.errands.all.iter().find(|e| e.item == i).map_or(Hand::Nobody, |e| Hand::Person(e.who));
            self.at_house(bays[k].house, by, Event::Mended);
        }
    }

    /// Whoever lives there sees to it, one board at a time each.
    fn mend_fences(&mut self, bays: &[Bay], look: bool, dt: f32) {
        let still = self.rover.vel.length() < 0.35;
        let mut errands = std::mem::take(&mut self.fences.errands);
        errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item) && !still);
        if look {
            if !DAYTIME.contains(&self.minute_of_day()) {
                errands.try_again();
            } else if self.sky.rain < DRY {
                for (bay, _) in bays.iter().zip(&self.fences.rails).filter(|(b, r)| r.board.is_none() && b.lived_in) {
                    if errands.all.iter().any(|e| e.to == bay.put) {
                        continue;
                    }
                    let gap = |i: &usize| self.items[*i].pos.distance(bay.put.at);
                    let lies = |i: &usize| {
                        let it = &self.items[*i];
                        it.kind == ItemKind::Plank && !it.carried && it.vel.length() < 0.35 && gap(i) < HERE && (still || !self.aboard(*i)) && !self.put_by(*i) && !errands.spoken(*i)
                    };
                    let Some(item) = (0..self.items.len()).filter(lies).min_by(|a, b| gap(a).total_cmp(&gap(b))) else { continue };
                    if let Some(who) = self.spare_hands(&errands, bay.house, false, |p| p.at().distance(bay.put.stand) < 60.0) {
                        errands.all.push(Errand::new(who, item, bay.put, true));
                    }
                }
            }
        }
        self.fences.errands = errands;
    }
}
