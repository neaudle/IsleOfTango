// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Life indoors. A lived-in house is one room with a table, a stove, a
//! settee and a steep stair up to the beds, and whoever is home is really
//! somewhere in it: getting supper together, sat over it, reading, looking
//! out at the weather or dancing on the rug. What a household does with
//! twenty minutes comes out of who is in, the hour and the day, so nobody
//! has to be told, and it is the same whether or not anybody looks in.
//!
//! Everything here is laid out in the house's own frame: the door is in
//! the middle of the +z wall, x runs along it, and the floor is at 0.
//! The window draws the furniture from the same [`Layout`], and lets its
//! glass into the walls where [`panes`] says there is some.

use super::*;
use crate::world::{Look, Obstacle};

/// From the floor to the eaves, m.
pub const TALL: f32 = 3.0;
/// How far up the stair somebody is out of sight, m.
const LOFT: f32 = 2.8;
/// How long a household keeps at one thing, island minutes.
const SPELL: f32 = 20.0;
/// Lamps out, and lamps on again.
pub const NIGHT: (f32, f32) = (23.5 * 60.0, 5.5 * 60.0);
/// How near the glass a rover has to be for those inside to notice it, m.
const NOTICE: f32 = 8.0;

/// Somewhere in the room to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Door,
    Counter,
    /// At the table: which stool.
    Table(u8),
    /// On the settee: which end.
    Settee(u8),
    Stove,
    Window,
    /// At the side window past the end of the counter.
    Side,
    /// Down on the rug.
    Rug,
    /// Round and round on it: which of the two.
    Floor(u8),
    /// The foot of the stair. Whoever gets there goes up.
    Stair,
    /// On their feet at the bar, how far along it, and behind it.
    Bar(u8),
    Tap(u8),
    /// By the stove with the room in front of them.
    Hearth,
    /// Off the bottom of the stair, turned to whoever is at the counter.
    Threshold,
}

/// Where somebody has got to in their own house.
#[derive(Clone, Debug)]
pub struct Room {
    /// Which of the world's obstacles it is.
    pub house: usize,
    pub place: Place,
    /// What they are at, once they are there and settled.
    pub act: Option<Act>,
    /// Up the stair, out of sight.
    pub upstairs: bool,
    /// The corners still ahead of them, the next one last.
    path: Vec<Vec2>,
}

/// Where things stand in a house of this size.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    /// The village's house rather than anybody's own (see `taproom`).
    pub public: bool,
    /// Half the inside, wall to wall.
    pub half: Vec2,
    pub table: Vec2,
    pub stove: Vec2,
    /// The middle of its seat. Its back is to the +x wall.
    pub settee: Vec2,
    pub counter: Vec2,
    pub stair: Vec2,
    pub rug: Vec2,
}

/// Half the table's top, and how high it is.
pub const TABLE: Vec3 = Vec3::new(0.78, 0.8, 0.36);
/// How far the table's stools stand from the middle of it.
const STOOL: Vec2 = Vec2::new(0.4, TABLE.z + 0.05 + PERCH);
/// How far from the middle of the rug each of two dancers keeps, m.
pub const REEL: f32 = 0.58;
/// How far along the front wall its windows are, as a share of half of it.
const PANE: f32 = 0.6;

impl Layout {
    pub fn of(ob: &Obstacle) -> Layout {
        let h = ob.half;
        if taproom::is(ob) {
            return Layout {
                public: true,
                half: Vec2::new(h.x - 0.1, h.z - 0.1),
                table: Vec2::new(-3.1, 1.75),
                stove: Vec2::new(3.1, -h.z + 0.75),
                settee: Vec2::new(h.x - 0.62, -1.1),
                counter: Vec2::new(-2.4, -h.z + 0.42),
                stair: Vec2::new(1.55, -h.z + 0.5),
                rug: Vec2::new(0.0, 0.6),
            };
        }
        Layout {
            public: false,
            half: Vec2::new(h.x - 0.1, h.z - 0.1),
            table: Vec2::new(-0.5 * h.x, 0.25 * h.z),
            stove: Vec2::new(0.42 * h.x, -0.4 * h.z),
            settee: Vec2::new(h.x - 0.62, 0.12 * h.z),
            counter: Vec2::new(-0.55 * h.x, -h.z + 0.42),
            stair: Vec2::new(0.3, -h.z + 0.5),
            rug: Vec2::new(0.35, 0.36 * h.z),
        }
    }

    /// The middle of every table there is.
    pub fn tables(&self) -> Vec<Vec2> {
        if self.public { vec![self.board(0), self.board(4)] } else { vec![self.table] }
    }

    /// The table that stool is at.
    fn board(&self, n: u8) -> Vec2 {
        if self.public && n >= 4 { self.table * Vec2::new(-1.0, 1.0) } else { self.table }
    }

    /// Half a table's top as it stands. The pub's are end on to the windows,
    /// so that nobody sits with their back to one.
    pub fn top(&self) -> Vec2 {
        if self.public { Vec2::new(TABLE.z, TABLE.x) } else { Vec2::new(TABLE.x, TABLE.z) }
    }

    /// The middle of each stool, four to a table.
    pub fn stool(&self, n: u8) -> Vec2 {
        if self.public {
            return self.board(n) + Vec2::new(STOOL.y, STOOL.x) * Vec2::new(if n.is_multiple_of(2) { -1.0 } else { 1.0 }, if n % 4 < 2 { -1.0 } else { 1.0 });
        }
        self.board(n) + STOOL * Vec2::new(if n % 4 < 2 { -1.0 } else { 1.0 }, if n.is_multiple_of(2) { -1.0 } else { 1.0 })
    }

    /// Where their feet go, which way they face, and where to come at it from.
    fn spot(&self, place: Place) -> (Vec2, Vec2, Vec2) {
        let v = Vec2::new;
        if self.public && let Some(spot) = taproom::spot(place) {
            return spot;
        }
        match place {
            Place::Door => (v(0.0, self.half.y - 0.45), Vec2::Y, v(0.0, self.half.y - 0.6)),
            Place::Counter | Place::Bar(_) | Place::Tap(_) => (self.counter + v(0.0, 0.72), Vec2::NEG_Y, v(-0.2, self.counter.y + 0.8)),
            Place::Table(n) => {
                let seat = self.stool(n);
                if self.public {
                    // In from the end of the table that is nearer the bar.
                    let table = self.board(n);
                    let way = v((table.x - seat.x).signum(), 0.0);
                    let at = seat + way * PERCH;
                    return (at, way, v(at.x - way.x * 0.1, table.y - TABLE.x - 0.4));
                }
                let way = v(0.0, (self.table.y - seat.y).signum());
                let at = seat + way * PERCH;
                (at, way, v(self.table.x + TABLE.x + 0.4, at.y))
            }
            Place::Settee(n) => {
                let at = self.settee + v(-PERCH, if n == 0 { -0.5 } else { 0.5 });
                (at, Vec2::NEG_X, at + v(-0.25, 0.0))
            }
            Place::Stove | Place::Hearth => (self.stove + v(0.0, 0.78), Vec2::NEG_Y, self.stove + v(-0.2, 0.95)),
            Place::Window => (v(PANE * (self.half.x + 0.1), self.half.y - 0.5), Vec2::Y, v(1.1, self.half.y - 0.6)),
            Place::Side => {
                let z = -0.45 * (self.half.y + 0.1);
                (v(0.5 - self.half.x, z), Vec2::NEG_X, v(-0.9, z))
            }
            Place::Rug => (self.rug + v(0.1, -0.35), v(-0.5, 1.0).normalize(), self.rug),
            Place::Floor(0) => (self.rug - v(REEL, 0.0), Vec2::X, self.rug),
            Place::Floor(_) => (self.rug + v(REEL, 0.0), Vec2::NEG_X, self.rug),
            Place::Threshold => {
                let at = self.stair + v(0.1, 1.0);
                (at, (self.counter + v(0.0, 0.72) - at).normalize(), at)
            }
            Place::Stair => (self.stair + v(0.0, 0.7), Vec2::NEG_Y, self.stair + v(0.0, 0.9)),
        }
    }
}

/// A window: which wall, how far along it from the middle, how high its
/// middle is off the floor, and how big the glass is.
#[derive(Clone, Copy, Debug)]
pub struct Pane {
    /// Out of the house through it, in the house's own frame.
    pub out: Vec3,
    pub along: f32,
    pub y: f32,
    pub size: Vec2,
}

/// The windows of a house somebody lives in.
pub fn panes(ob: &Obstacle) -> [Pane; 7] {
    let h = ob.half;
    let pane = |out, along, size: Vec2| Pane { out, along, y: 2.16 - size.y * 0.5, size };
    let public = taproom::is(ob);
    // Anybody going by the pub is meant to see who is in.
    let (front, side) = (Vec2::new(if public { 2.5 } else { 1.3 }, if public { 1.5 } else { 1.36 }), Vec2::new(0.9, 1.1));
    [
        pane(Vec3::Z, -PANE * h.x, front),
        pane(Vec3::Z, PANE * h.x, front),
        pane(Vec3::X, -0.45 * h.z, side),
        pane(Vec3::X, 0.45 * h.z, side),
        pane(Vec3::NEG_X, -0.45 * h.z, side),
        pane(Vec3::NEG_X, 0.45 * h.z, side),
        // Over the kitchen counter, so it is wide and high.
        pane(Vec3::NEG_Z, if public { 0.82 } else { -0.5 } * h.x, Vec2::new(1.1, 0.7)),
    ]
}

impl Pane {
    /// The middle of the glass, off the middle of the house's floor.
    pub fn centre(&self, half: Vec3) -> Vec3 {
        if self.out.x == 0.0 { Vec3::new(self.along, self.y, self.out.z * half.z) } else { Vec3::new(self.out.x * half.x, self.y, self.along) }
    }
}

/// The height of a house's floor.
pub fn floor(ob: &Obstacle) -> f32 {
    ob.centre.y + ob.half.y - TALL
}

/// A spot in the house's own frame, `y` above its floor, out in the world.
pub fn out(ob: &Obstacle, at: Vec2, y: f32) -> Vec3 {
    let d = ob.dir_to_world(Vec3::new(at.x, 0.0, at.y));
    Vec3::new(ob.centre.x + d.x, floor(ob) + y, ob.centre.z + d.z)
}

/// In front of whichever front window is nearer to `at`, this far from the wall.
pub fn outside(ob: &Obstacle, at: Vec3, back: f32) -> Vec2 {
    let pane = panes(ob)[(within(ob, at).x > 0.0) as usize];
    out(ob, Vec2::new(pane.along, ob.half.z + back), 0.0).xz()
}

/// The other way about.
pub fn within(ob: &Obstacle, at: Vec3) -> Vec3 {
    let q = ob.to_local(Vec3::new(at.x, ob.centre.y, at.z));
    Vec3::new(q.x, at.y - floor(ob), q.z)
}

/// Whether somebody at `eye` can see `at`, which is inside this house:
/// from inside too, or in through the glass.
pub fn sees_in(ob: &Obstacle, eye: Vec3, at: Vec3) -> bool {
    let from = within(ob, eye);
    (from.x.abs() < ob.half.x && from.z.abs() < ob.half.z) || through(ob, eye, at).is_some()
}

/// Where the line from `eye` outside to `at` inside goes through a window,
/// along and up from the middle of the glass.
pub fn through(ob: &Obstacle, eye: Vec3, at: Vec3) -> Option<Vec2> {
    let (from, to) = (within(ob, eye), within(ob, at));
    panes(ob).iter().find_map(|p| {
        let c = p.centre(ob.half);
        let (a, b) = ((from - c).dot(p.out), (to - c).dot(p.out));
        if a <= 0.0 || b >= 0.0 {
            return None;
        }
        let hit = from + (to - from) * (a / (a - b)) - c;
        let hit = Vec2::new(if p.out.x == 0.0 { hit.x } else { hit.z }, hit.y);
        (hit.x.abs() < p.size.x * 0.5 && hit.y.abs() < p.size.y * 0.5).then_some(hit)
    })
}

/// Where to stand for a look at something outside: at the window on that side
/// of the house, or a front one if the furniture is in the way.
pub(super) fn lookout(ob: &Obstacle, at: Vec3) -> Place {
    let off = within(ob, at).xz() / ob.half.xz();
    match off.x.abs() > off.y.abs() {
        _ if taproom::is(ob) => Place::Window,
        true if off.x < 0.0 => Place::Side,
        false if off.y < 0.0 => Place::Counter,
        _ => Place::Window,
    }
}

/// Which house has its front step here, if it is a house and not a bunker
/// or a boat.
pub fn house_at(world: &World, door: Vec2) -> Option<usize> {
    world.obstacles.iter().position(|o| o.look == Look::House && (o.centre.xz() + o.dir_to_world(Vec3::Z).xz() * (o.half.z + 0.9)).distance(door) < 0.6)
}

/// Give everybody the key to their own front door.
pub fn move_in(people: &mut [Resident], world: &World) {
    for p in people {
        p.house = house_at(world, p.door);
    }
}

pub(super) fn hash(a: usize, b: u32, c: u32) -> f32 {
    let mut n = (a as u32).wrapping_mul(374_761_393) ^ b.wrapping_mul(668_265_263) ^ c.wrapping_mul(2_246_822_519);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65536.0
}

/// What the `k`th of `n` people who are up and about in this house gets on with.
fn pastime(house: usize, clock: f64, young: bool, k: usize, n: usize) -> (Place, Act) {
    let day = (clock / 86_400.0) as u32;
    let minute = (clock.rem_euclid(86_400.0) / 60.0) as f32;
    let spell = (minute / SPELL) as u32;
    let pick = hash(house, day, spell);
    let stool = |k: usize| (Place::Table((k % 4) as u8), Act::Eat);
    let settee = |k: usize| (Place::Settee((k % 2) as u8), Act::Sit);
    let hour = minute / 60.0;
    let meal = (NIGHT.1 / 60.0..8.5).contains(&hour) || (11.5..13.7).contains(&hour) || (17.0..21.4).contains(&hour);
    if meal {
        // Somebody has to get it ready.
        return if spell.is_multiple_of(2) && k == 0 { (Place::Counter, Act::Cook) } else { stool(k) };
    }
    if n == 1 {
        return match (pick * 5.0) as u32 {
            0 => (Place::Window, Act::Stand),
            1 => (Place::Stove, Act::Warm),
            2 => (Place::Counter, Act::Cook),
            _ if young => (Place::Rug, Act::Play),
            _ => (Place::Settee(0), Act::Read),
        };
    }
    let dance = pick < 0.16;
    match k {
        0 => {
            if dance {
                (Place::Floor(0), Act::Dance)
            } else if pick < 0.55 {
                settee(0)
            } else if pick < 0.75 {
                stool(0)
            } else {
                (Place::Settee(0), Act::Read)
            }
        }
        1 if dance => (Place::Floor(1), Act::Dance),
        _ if young && !dance => (Place::Rug, Act::Play),
        _ if dance => settee(k),
        1 if pick < 0.55 => settee(1),
        _ if pick < 0.75 => stool(k),
        1 => (Place::Window, Act::Stand),
        2 => (Place::Stove, Act::Warm),
        _ => stool(k),
    }
}

/// Upstairs by now?
fn abed(p: &Resident, minute: f32) -> bool {
    let up = if p.young { NIGHT.0 - 90.0 } else { NIGHT.0 - 14.0 };
    minute >= up || minute < NIGHT.1
}

/// What everybody who is home means to be doing. `None` for the rest.
pub(super) fn plans(people: &[Resident], clock: f64) -> Vec<Option<(Place, Act)>> {
    let minute = (clock.rem_euclid(86_400.0) / 60.0) as f32;
    // A place at the table depends on how many are up and their order
    // in the household. Count once, then deal out places in roster order.
    let mut homes = std::collections::BTreeMap::new();
    for p in people {
        if let Some(house) = p.house
            && p.doing == Doing::Indoors && p.visiting.is_none() && !abed(p, minute)
        {
            homes.entry(house).or_insert((0, 0)).0 += 1;
        }
    }
    let mut plans: Vec<_> = people
        .iter()
        .map(|p| {
            let house = p.under().filter(|_| p.doing == Doing::Indoors)?;
            if p.visiting.is_some() {
                return Some(taproom::visit(p));
            }
            if abed(p, minute) {
                return Some((Place::Stair, Act::Stand));
            }
            let (n, next) = homes.get_mut(&house)?;
            let k = *next;
            *next += 1;
            if p.keeps_bar && let Some(plan) = taproom::keep(people, house, clock) {
                return Some(plan);
            }
            Some(match pastime(house, clock, p.young, k, *n) {
                // Nobody holds their hands out to a cold stove.
                (Place::Stove, Act::Warm) if p.cold_stove => (Place::Window, Act::Stand),
                plan => plan,
            })
        })
        .collect();
    pantry::rouse(people, clock, &mut plans);
    racket::rouse(people, &mut plans);
    plans
}

/// Put everybody who is home straight where they would be at this hour.
pub(super) fn settle(people: &mut [Resident], world: &World, clock: f64) {
    taproom::seat(people);
    let plans = plans(people, clock);
    for (p, plan) in people.iter_mut().zip(plans) {
        p.room = None;
        let (Some(house), Some((place, act))) = (p.under(), plan) else { continue };
        let ob = &world.obstacles[house];
        let (at, way, _) = Layout::of(ob).spot(place);
        let upstairs = place == Place::Stair;
        p.room = Some(Room { house, place, act: (!upstairs).then_some(act), upstairs, path: Vec::new() });
        p.pos = out(ob, at, if upstairs { LOFT } else { 0.0 });
        p.heading = bearing(ob, way);
        p.crouch = act.crouch();
        p.seat = if act.seated() { 1.0 } else { 0.0 };
    }
}

/// A direction in the house's own frame as a heading.
fn bearing(ob: &Obstacle, way: Vec2) -> f32 {
    heading_to(ob.dir_to_world(Vec3::new(way.x, 0.0, way.y)).xz())
}

/// Get on with it. True once they are stood at the door to go out, if
/// `leaving`, or if there is no room round them to cross first.
pub(super) fn live(p: &mut Resident, plan: Option<(Place, Act)>, leaving: bool, world: &World, clock: f64, dt: f32) -> bool {
    let Some(house) = p.under() else { return leaving };
    let ob = &world.obstacles[house];
    let lay = Layout::of(ob);
    let (place, act) = plan.filter(|_| !leaving).unwrap_or((Place::Door, Act::Stand));
    let mut room = match p.room.take() {
        Some(room) => room,
        None => {
            // In through the door.
            p.pos = out(ob, lay.spot(Place::Door).0, 0.0);
            p.heading = bearing(ob, Vec2::NEG_Y);
            Room { house, place: Place::Door, act: None, upstairs: false, path: Vec::new() }
        }
    };
    if room.place != place {
        // Round by the middle of the floor, which is kept clear.
        let hub = if lay.public { lay.rug } else { Vec2::new(0.15, 0.3 * ob.half.z) };
        let (at, _, by) = lay.spot(place);
        let from = lay.spot(room.place).2;
        // Clear of the end of a bar before turning down the room.
        let end = |gate: Vec2| Vec2::new(gate.x, -1.2);
        room.path = match (lay.public && taproom::behind(room.place), lay.public && taproom::behind(place)) {
            (true, true) => vec![at],
            (true, false) => vec![at, by, hub, end(from), from],
            (false, true) => vec![at, by, end(by), hub, from],
            (false, false) => vec![at, by, hub, from],
        };
        room.place = place;
        room.act = None;
        room.upstairs = false;
    }
    // Tiptoe, or as near as anybody that size comes to it.
    let tiptoe = p.sneaking && !leaving;
    let (down, sat) = room.act.map_or((if tiptoe { 0.24 } else { 0.0 }, 0.0), |a| (a.crouch(), if a.seated() { 1.0 } else { 0.0 }));
    p.crouch += (down - p.crouch).clamp(-1.6 * dt, 1.6 * dt);
    p.seat += (sat - p.seat).clamp(-1.7 * dt, 1.3 * dt);
    let mut ready = false;
    if let Some(f) = p.fright().filter(|_| !room.upstairs) {
        // Not a muscle, once they have turned to it.
        p.speed = 0.0;
        if f.t > 0.15 {
            p.turn(heading_to((f.at - p.pos).xz()), dt);
        }
    } else if room.upstairs || (p.seat > 0.1 && room.act.is_none()) {
        // Out of sight, or still getting up.
        p.speed = 0.0;
    } else if place != Place::Stair && p.pos.y > floor(ob) + 0.01 {
        // Down backwards, as the stair is steep.
        let step = (0.8 * dt).min(p.pos.y - floor(ob));
        p.heading = bearing(ob, Vec2::NEG_Y);
        p.speed = 0.6;
        p.stride -= step;
        p.pos.y -= step;
    } else if let Some(&next) = room.path.last() {
        let here = within(ob, p.pos).xz();
        let gap = next - here;
        // Close in by the furniture they go round the corners properly.
        let close = if room.path.len() <= 2 { 0.05 } else { 0.25 };
        if gap.length() < close {
            room.path.pop();
        } else {
            let off = p.turn(bearing(ob, gap), dt);
            let gait = if tiptoe { 0.5 } else { 0.8 };
            let want = gait * p.pace() * (1.0 - 0.8 * (off.abs() / 1.1).min(1.0)) * (gap.length() / 0.4 + 0.2).min(1.0);
            p.speed += (want - p.speed).clamp(-5.0 * dt, 2.5 * dt);
            // They know where the furniture is, and step where they mean to.
            let step = (p.speed * dt).min(gap.length());
            p.stride += step;
            p.pos = out(ob, here + gap.normalize_or_zero() * step, 0.0);
        }
    } else if let Place::Floor(n) = place {
        // Round each other, now quicker and now slower, always face to face.
        let t = (clock / crate::game::TIME_RATE % 6283.0) as f32;
        let round = 0.9 * t + 0.5 * (0.8 * t).sin() + if n == 0 { std::f32::consts::PI } else { 0.0 };
        let here = within(ob, p.pos).xz();
        let step = (lay.rug + Vec2::from_angle(round) * REEL - here).clamp_length_max(1.3 * dt);
        p.stride += step.length();
        p.pos = out(ob, here + step, 0.0);
        p.speed = 0.35;
        p.turn(bearing(ob, lay.rug - here), dt);
        room.act = Some(Act::Dance);
    } else {
        p.speed = 0.0;
        // Stood idle, they turn from the window to whoever is talking to them.
        let listening = p.heed.is_some() && p.tale.is_none() || p.talk.is_some_and(|t| !t.passing);
        let to = match p.gaze.filter(|_| listening) {
            Some(at) if room.act.is_some_and(|a| matches!(a, Act::Stand | Act::Warm | Act::Drink | Act::Serve)) => heading_to((at - p.pos).xz()),
            _ => bearing(ob, lay.spot(place).1),
        };
        if p.turn(to, dt).abs() < 0.1 {
            ready = leaving;
            if place == Place::Stair {
                let step = 0.8 * dt;
                p.speed = 0.6;
                p.stride += step;
                p.pos.y += step;
                room.upstairs = p.pos.y > floor(ob) + LOFT;
            }
            room.act = (place != Place::Stair && !leaving).then_some(act);
        }
    }
    p.room = Some(room);
    ready
}

impl Resident {
    /// Anywhere an eye could fall on them: out of doors, or downstairs at home.
    pub fn in_sight(&self) -> bool {
        self.outdoors() || self.room.as_ref().is_some_and(|r| !r.upstairs)
    }

    /// Settled at something indoors that leaves them free to talk.
    pub(super) fn at_ease_indoors(&self) -> bool {
        self.room.as_ref().is_some_and(|r| r.act.is_some_and(|a| !matches!(a, Act::Dance | Act::Nibble))) && self.fright().is_none()
    }

    /// What they are doing with their hands, in or out.
    pub fn act(&self) -> Option<Act> {
        match self.doing {
            Doing::At(act) => Some(act),
            Doing::Indoors => self.room.as_ref()?.act,
            _ => None,
        }
    }

    /// What somebody looking in would say they were doing.
    pub fn home_line(&self) -> Option<&'static str> {
        let room = self.room.as_ref()?;
        if room.upstairs {
            return Some("upstairs in bed");
        }
        if let Some(line) = self.taproom_line(room.place) {
            return Some(line);
        }
        Some(match (room.place, room.act) {
            (Place::Threshold, _) => "at the foot of the stair, looking at the pie",
            _ if self.fright().is_some_and(|f| f.lens) => "caught at the pie",
            _ if self.fright().is_some() => "trying to look as if there were no pie",
            (_, Some(Act::Nibble)) => "at the pie while everybody is asleep",
            _ if self.kept_up() => "up in the middle of the night, wanting to know what that racket is",
            _ if self.after_pie() => "creeping about in the dark",
            (_, None) => "pottering about at home",
            (Place::Counter | Place::Bar(_) | Place::Tap(_), _) => "getting something to eat together",
            (Place::Table(_), _) => "sat at the kitchen table",
            (Place::Settee(_), Some(Act::Read)) => "reading on the settee",
            (Place::Settee(_), _) => "sat on the settee",
            (Place::Stove | Place::Hearth, _) => "warming their hands at the stove",
            (Place::Window | Place::Side, _) => "looking out of the window",
            (Place::Rug, _) => "playing on the rug",
            (Place::Floor(_), _) => "dancing in the front room",
            (Place::Door | Place::Stair, _) => "just inside the door",
        })
    }
}

/// A rover outside the glass is worth a look, and once in a while a wave.
/// True if this is the first they have seen of it.
pub(super) fn notice(p: &mut Resident, rover: &Rover, world: &World, clock: f64) -> bool {
    let Some(room) = p.room.as_ref().filter(|r| !r.upstairs) else { return false };
    let lens = rover.pos + Vec3::Y * 0.3;
    let face = company::face(p);
    if face.distance(lens) > NOTICE || rover.vel.length() > 3.0 || !sees_in(&world.obstacles[room.house], lens, face) {
        return false;
    }
    if p.talk.is_none_or(|t| !t.speaking()) {
        p.gaze = Some(lens);
    }
    // Nor does anybody wave with their mouth full of what is not theirs.
    if clock - p.greeted < 3.0 * 3600.0 || p.sour() || p.after_pie() || p.fright.is_some() {
        return false;
    }
    p.greeted = clock;
    p.wave = 2.0;
    !std::mem::replace(&mut p.met, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{DAY, Game};
    use crate::rover::Controls;

    fn island_at(hour: f64) -> Game {
        let mut game = Game::new(42);
        game.clock = 2.0 * DAY + hour * 3600.0;
        super::super::settle(&mut game.people, &game.errands, &game.world, game.clock);
        game
    }

    #[test]
    fn nobody_at_home_stands_in_the_furniture_or_outside_the_walls() {
        let mut game = island_at(21.1);
        let (mut seen, mut acts) = (0, Vec::new());
        for step in 0..(60 * 150) {
            game.tick(&Controls::default(), 1.0 / 60.0);
            if step % 20 != 0 {
                continue;
            }
            for p in &game.people {
                let Some(room) = p.room.as_ref().filter(|r| !r.upstairs) else { continue };
                seen += 1;
                let ob = &game.world.obstacles[room.house];
                let (lay, at) = (Layout::of(ob), within(ob, p.pos));
                assert!(at.x.abs() < lay.half.x && at.z.abs() < lay.half.y, "{} is in the wall at {at}", p.name);
                assert!(at.y.abs() < 0.01 || (at.xz() - lay.stair).length() < 1.0,"{} is off the floor", p.name);
                for table in lay.tables() {
                    let table = (at.xz() - table).abs();
                    assert!(table.x > lay.top().x || table.y > lay.top().y, "{} is in the table at {at} by {:?}", p.name, room.place);
                }
                if lay.public {
                    let bar = (at.xz() - taproom::COUNTER_AT).abs();
                    assert!(bar.x > taproom::COUNTER.x || bar.y > taproom::COUNTER.z, "{} is in the bar at {at} by {:?}", p.name, room.place);
                }
                assert!((at.xz() - lay.stove).abs().max_element() > 0.3, "{} is in the stove", p.name);
                if let Some(act) = room.act
                    && !acts.contains(&act)
                {
                    acts.push(act);
                }
            }
        }
        assert!(seen > 1000 && acts.len() >= 5, "an evening has some variety to it: {acts:?}");
    }

    #[test]
    fn the_household_goes_up_to_bed_and_comes_out_by_the_door_in_the_morning() {
        let mut game = island_at(23.0);
        assert!(game.people.iter().any(|p| p.in_sight() && !p.outdoors()), "somebody is still up at eleven");
        for _ in 0..(60 * 80) {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
        let home = |p: &&Resident| p.house.is_some() && p.doing == Doing::Indoors;
        assert!(game.people.iter().filter(home).all(|p| !p.in_sight()), "all of them are up in bed after half past eleven");
        let mut game = island_at(7.4);
        let mut out = 0;
        for _ in 0..(60 * 200) {
            let before: Vec<bool> = game.people.iter().map(|p| home(&p)).collect();
            game.tick(&Controls::default(), 1.0 / 60.0);
            for (p, was_in) in game.people.iter().zip(before) {
                if was_in && p.outdoors() {
                    out += 1;
                    assert!(p.at().distance(p.door) < 0.5, "{} came out at the door", p.name);
                }
            }
        }
        assert!(out > 5, "people go out in the morning: {out}");
    }

    #[test]
    fn a_window_can_be_seen_through_and_a_wall_cannot() {
        let game = island_at(12.0);
        let ob = game.world.obstacles.iter().find(|o| o.look == Look::House).unwrap();
        let someone = out(ob, Layout::of(ob).table, 1.5);
        let pane = panes(ob)[0];
        assert!(sees_in(ob, out(ob, Vec2::new(pane.along, ob.half.z + 3.0), 1.2), someone), "in through the front window");
        assert!(!sees_in(ob, out(ob, Vec2::new(0.0, ob.half.z + 0.6), 1.2), out(ob, Vec2::ZERO, 1.2)), "not through the door");
        assert!(sees_in(ob, out(ob, Vec2::ZERO, 1.5), someone), "nor is there a wall inside");
    }

    #[test]
    fn a_rover_at_the_window_gets_a_wave() {
        let mut game = island_at(20.95);
        // Some houses stand too high over the street for it to see in.
        let supper = |p: &&Resident| {
            let Some(Room { place: Place::Table(_), house, .. }) = p.room else { return false };
            let ob = &game.world.obstacles[house];
            let at = outside(ob, p.pos, 2.6);
            sees_in(ob, Vec3::new(at.x, game.world.height(at.x, at.y) + 0.45, at.y), p.face_at())
        };
        let (house, who) = game.people.iter().find(supper).and_then(|p| Some((p.under()?, p.pos))).expect("somebody at supper");
        let ob = game.world.obstacles[house];
        game.place_rover(outside(&ob, who, 2.6), 0.0);
        let mut waved = false;
        for _ in 0..(60 * 20) {
            game.tick(&Controls::default(), 1.0 / 60.0);
            waved |= game.people.iter().any(|p| p.room.is_some() && p.wave > 0.0 && p.met);
        }
        assert!(waved, "somebody in there saw it and waved");
    }
}
