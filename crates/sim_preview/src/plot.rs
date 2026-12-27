//! What a household has made of an inherited wartime house: the entry it
//! built over the door, the lean-to and outshot it added, the dormer it cut
//! into the roof, and the yard behind it (shed, fish rack, washing, skiff,
//! pots, beds, fuel). Everything is planned from the house key, so a home
//! keeps its plot between runs, and no two neighbours get the same one.
//!
//! Planning is pure: `home` returns pieces in room-local metres (x along the
//! front wall, +z out of the door) and `scene::setup` only places them.
use crate::cladding::Finish;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

const TRIM: u32 = crate::exterior::TRIM;
const GLASS: u32 = 0x394e57;
const DRIFT: u32 = 0x8c867b;
const TIMBER: u32 = 0x7d6a52;
const DECK: u32 = 0x8a7458;
const DARK: u32 = 0x3a3431;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Box,
    /// Upright cylinder, one metre across and one high.
    Drum,
    /// `scene::prism`: gable, base along x, ridge along z.
    Prism,
    /// `wedge`: the tall side at -x.
    Wedge,
    /// Low-poly sphere, one metre across.
    Ball,
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub shape: Shape,
    pub color: u32,
    pub at: Vec3,
    pub turn: Quat,
    pub size: Vec3,
    pub finish: Option<(Finish, f32)>,
    /// Hides with the roof.
    pub roof: bool,
    /// Hides with the cut-away walls.
    pub wall: bool,
    /// Stands in the yard: `at.y` is measured from the ground under it.
    pub ground: bool,
    /// The boarded body of the yard shed, which `shed` builds wall by
    /// wall so that a wall can be broken.
    pub shed: bool,
}

/// How the door is sheltered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    /// A gabled arctic entry that runs back into the main roof.
    Gabled,
    /// An open deck with a rail under a shed roof.
    Deck,
    /// A glazed storm lobby under a shed roof.
    Lobby,
}

/// The house as the exterior kit knows it.
pub struct Lot<'a> {
    pub key: &'a str,
    pub w: f32,
    pub l: f32,
    pub h: f32,
    pub door_x: f32,
    pub paint: u32,
    pub roofing: u32,
    pub walling: Finish,
    pub wear: f32,
    pub pitch: f32,
    /// +1 when the solar bank lies on the front slope, -1 on the rear.
    pub sunny: f32,
    /// A pitched roof of its own (not a hut vault, not under an upper floor).
    pub pitched: bool,
    /// The kit already shelters this door its own way.
    pub entry: bool,
}

fn seed(key: &str) -> u32 {
    key.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

fn mix(seed: u32, salt: u32) -> u32 {
    let mut v = seed ^ salt.wrapping_mul(0x9e37_79b9);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2c1b_3c6d);
    v ^= v >> 12;
    v = v.wrapping_mul(0x297a_2d39);
    v ^ (v >> 15)
}

/// 0..1 from the house key.
fn roll(seed: u32, salt: u32) -> f32 {
    (mix(seed, salt) >> 8) as f32 / 16_777_216.
}

fn pick<T: Copy>(seed: u32, salt: u32, from: &[T]) -> T {
    from[mix(seed, salt) as usize % from.len()]
}

pub fn entry(key: &str) -> Entry {
    pick(seed(key), 1, &[Entry::Gabled, Entry::Deck, Entry::Lobby, Entry::Gabled])
}

/// Width and projection of the ground the entry covers.
pub fn entry_size(key: &str) -> (f32, f32) {
    match entry(key) {
        Entry::Gabled => (4.8, 2.9),
        Entry::Deck => (6.6, 3.2),
        Entry::Lobby => (4.6, 2.3),
    }
}

/// A right-angled wedge under a shed roof: one metre along x, falling from one
/// metre high at -x to nothing at +x, one metre deep.
pub fn wedge() -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::PrimitiveTopology;
    let mut pos: Vec<[f32; 3]> = vec![];
    let mut nor: Vec<[f32; 3]> = vec![];
    let mut tri = |p: [[f32; 3]; 3], n: [f32; 3]| {
        pos.extend(p);
        nor.extend([n; 3]);
    };
    let (a, b, c) = ([-0.5, 0.], [0.5, 0.], [-0.5, 1.]);
    let at = |p: [f32; 2], z: f32| [p[0], p[1], z];
    tri([at(a, 0.5), at(b, 0.5), at(c, 0.5)], [0., 0., 1.]);
    tri([at(a, -0.5), at(c, -0.5), at(b, -0.5)], [0., 0., -1.]);
    // Tall back face.
    tri([at(a, -0.5), at(a, 0.5), at(c, 0.5)], [-1., 0., 0.]);
    tri([at(a, -0.5), at(c, 0.5), at(c, -0.5)], [-1., 0., 0.]);
    // Slope.
    let n = [0.707, 0.707, 0.];
    tri([at(b, 0.5), at(b, -0.5), at(c, -0.5)], n);
    tri([at(b, 0.5), at(c, -0.5), at(c, 0.5)], n);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
}

/// Pieces gathered about one origin and heading.
struct Kit<'a> {
    out: &'a mut Vec<Piece>,
    origin: Vec3,
    yaw: Quat,
    finish: Option<(Finish, f32)>,
    roof: bool,
    wall: bool,
    ground: bool,
}

impl Kit<'_> {
    fn put(&mut self, shape: Shape, color: u32, at: [f32; 3], turn: Quat, size: [f32; 3]) {
        self.out.push(Piece {
            shape,
            color,
            at: self.origin + self.yaw * Vec3::from(at),
            turn: self.yaw * turn,
            size: Vec3::from(size),
            finish: self.finish,
            roof: self.roof,
            wall: self.wall,
            ground: self.ground,
            shed: false,
        });
    }
    fn cube(&mut self, color: u32, at: [f32; 3], size: [f32; 3]) {
        self.put(Shape::Box, color, at, Quat::IDENTITY, size);
    }
    fn clad(&mut self, finish: Option<(Finish, f32)>) -> &mut Self {
        self.finish = finish;
        self
    }
    /// A roof slab hung from `top`, falling along `fall` (a unit x or z
    /// direction) at `angle`, `run` metres on plan and `across` wide.
    fn slab(&mut self, color: u32, top: [f32; 3], fall: Vec3, angle: f32, run: f32, across: f32) {
        let length = run / angle.cos();
        let (turn, size) = if fall.x != 0. {
            (
                Quat::from_rotation_z(-fall.x * angle),
                [length, 0.16, across],
            )
        } else {
            (
                Quat::from_rotation_x(fall.z * angle),
                [across, 0.16, length],
            )
        };
        let mid = Vec3::from(top) + turn * (fall * length / 2.);
        self.put(Shape::Box, color, mid.to_array(), turn, size);
    }
}

fn roof_finish(roofing: u32, wear: f32) -> Option<(Finish, f32)> {
    Some((
        if roofing == crate::exterior::TAR {
            Finish::Felt
        } else {
            Finish::Sheet
        },
        wear,
    ))
}

/// Plans one home. `claim(at, radius, keep)` answers whether a circle of yard
/// in room-local x and z is free of roads, water, other buildings and
/// neighbours' things; with `keep` it also takes the ground.
#[cfg(test)]
pub fn home(lot: &Lot, claim: &mut dyn FnMut(Vec2, f32, bool) -> bool) -> Vec<Piece> {
    plan(lot, claim).0
}

/// What a place in a plot is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// The bench by the door.
    Bench,
    /// A box by the step, kept there to sit on.
    Box,
    /// The path before the step.
    Path,
    /// The washing line.
    Line,
    Rack,
    Skiff,
    Pots,
    Shed,
    Drums,
}

/// Somewhere in a plot a person can be. `at` is room-local like a piece: a
/// seat's top above the floor origin, or a standing place on the ground
/// (`ground`). `face` is the way they look from there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub what: Use,
    pub at: Vec3,
    pub face: Vec3,
    pub ground: bool,
}

/// Top of a door bench and of a sitting box above the floor origin.
pub const SEAT: f32 = 0.55;

/// `home`, and the places in it where its people can be found out of doors.
pub fn plan(lot: &Lot, claim: &mut dyn FnMut(Vec2, f32, bool) -> bool) -> (Vec<Piece>, Vec<Mark>) {
    let mut out = vec![];
    let mut marks = vec![];
    let s = seed(lot.key);
    let (w, l, h) = (lot.w, lot.l, lot.h);
    let walls = Some((lot.walling, lot.wear));
    let roofs = roof_finish(lot.roofing, lot.wear);
    let mut kit = Kit {
        out: &mut out,
        origin: Vec3::ZERO,
        yaw: Quat::IDENTITY,
        finish: None,
        roof: false,
        wall: true,
        ground: false,
    };

    if !lot.entry {
        let o = lot.door_x;
        let z0 = l / 2.;
        match entry(lot.key) {
            Entry::Gabled => {
                let (half, depth, eave) = (2.3, 2.4, 3.0);
                let angle = 30_f32.to_radians();
                let rise = (half + 0.1) * angle.tan();
                kit.cube(DECK, [o, 0.1, z0 + depth / 2.], [half * 2., 0.2, depth]);
                kit.clad(walls);
                for side in [-1., 1.] {
                    kit.cube(
                        lot.paint,
                        [o + side * half, eave / 2., z0 + depth / 2.],
                        [0.18, eave, depth],
                    );
                    kit.cube(
                        lot.paint,
                        [o + side * 1.9, eave / 2., z0 + depth],
                        [0.8, eave, 0.18],
                    );
                }
                kit.cube(lot.paint, [o, 2.87, z0 + depth], [3., 0.26, 0.18]);
                kit.put(
                    Shape::Prism,
                    lot.paint,
                    [o, eave, z0 + depth],
                    Quat::IDENTITY,
                    [half * 2. + 0.18, rise, 0.18],
                );
                kit.clad(None);
                for side in [-1., 1.] {
                    kit.cube(
                        TRIM,
                        [o + side * half, eave / 2., z0 + depth],
                        [0.24, eave, 0.24],
                    );
                    // A small side light.
                    kit.cube(
                        TRIM,
                        [o + side * (half + 0.08), 1.75, z0 + depth / 2.],
                        [0.06, 1.1, 1.],
                    );
                    kit.cube(
                        GLASS,
                        [o + side * (half + 0.11), 1.75, z0 + depth / 2.],
                        [0.06, 0.82, 0.72],
                    );
                }
                // The entry roof runs back until it dies into the main slope.
                kit.roof = true;
                kit.wall = false;
                let back = 1.2;
                let run = depth + 0.4 + back;
                let mid = z0 + (depth + 0.4 - back) / 2.;
                kit.clad(roofs);
                for side in [-1., 1.] {
                    kit.slab(
                        lot.roofing,
                        [o, eave + rise + 0.12, mid],
                        Vec3::X * side,
                        angle,
                        half + 0.45,
                        run,
                    );
                }
                kit.clad(None);
                kit.cube(0x30393e, [o, eave + rise + 0.2, mid], [0.4, 0.14, run + 0.1]);
                kit.roof = false;
                kit.cube(DECK, [o, 0.07, z0 + depth + 0.45], [3.4, 0.14, 0.8]);
            }
            Entry::Deck => {
                let (half, depth) = (3.2, 2.8);
                kit.wall = false;
                kit.cube(DECK, [o, 0.14, z0 + depth / 2.], [half * 2., 0.28, depth]);
                kit.cube(0x78634f, [o, 0.07, z0 + depth + 0.4], [3.2, 0.14, 0.7]);
                kit.wall = true;
                for side in [-1., 1.] {
                    let x = o + side * (half - 0.12);
                    kit.cube(TRIM, [x, 1.5, z0 + depth - 0.12], [0.2, 3., 0.2]);
                    kit.cube(TRIM, [o + side * 1.7, 1.5, z0 + depth - 0.12], [0.16, 3., 0.16]);
                    for y in [0.62, 1.08] {
                        kit.cube(TRIM, [x, y, z0 + depth / 2.], [0.08, 0.09, depth - 0.2]);
                        kit.cube(
                            TRIM,
                            [o + side * (half + 1.7) / 2., y, z0 + depth - 0.12],
                            [half - 1.7, 0.09, 0.08],
                        );
                    }
                }
                kit.clad(roofs);
                kit.slab(
                    lot.roofing,
                    [o, 3.62, z0 - 0.05],
                    Vec3::Z,
                    0.2,
                    depth + 0.45,
                    half * 2. + 0.5,
                );
                kit.clad(None);
            }
            Entry::Lobby => {
                let (half, depth, low, high) = (2.2, 2.1, 2.9, 3.5);
                // Lobbies are built from whatever paint was left: trim white.
                let skin = Some((Finish::Batten, lot.wear));
                kit.cube(DECK, [o, 0.1, z0 + depth / 2.], [half * 2., 0.2, depth]);
                kit.clad(skin);
                for side in [-1., 1.] {
                    kit.cube(
                        TRIM,
                        [o + side * half, low / 2., z0 + depth / 2.],
                        [0.16, low, depth],
                    );
                    kit.put(
                        Shape::Wedge,
                        TRIM,
                        [o + side * half, low, z0 + depth / 2.],
                        Quat::from_rotation_y(-FRAC_PI_2),
                        [depth, high - low, 0.16],
                    );
                    kit.cube(
                        TRIM,
                        [o + side * 1.85, low / 2., z0 + depth],
                        [0.7, low, 0.16],
                    );
                }
                kit.cube(TRIM, [o, 2.82, z0 + depth], [3., 0.16, 0.16]);
                kit.clad(None);
                for side in [-1., 1.] {
                    kit.cube(
                        GLASS,
                        [o + side * (half + 0.06), 1.8, z0 + depth / 2.],
                        [0.08, 1.2, depth - 0.7],
                    );
                    kit.cube(
                        lot.paint,
                        [o + side * (half + 0.07), 1.8, z0 + depth / 2.],
                        [0.1, 1.24, 0.08],
                    );
                }
                kit.clad(roofs);
                let angle = ((high - low) / depth).atan();
                kit.slab(
                    lot.roofing,
                    [o, high + 0.1, z0 - 0.05],
                    Vec3::Z,
                    angle,
                    depth + 0.4,
                    half * 2. + 0.5,
                );
                kit.clad(None);
                kit.cube(DECK, [o, 0.07, z0 + depth + 0.4], [3.2, 0.14, 0.7]);
            }
        }
        // A backless bench by the door, for boots and for sitting out.
        let side = if roll(s, 3) < 0.5 { -1. } else { 1. };
        let (across, reach) = entry_size(lot.key);
        let mut seats = 0;
        if roll(s, 2) < 0.55 {
            let x = o + side * (across / 2. + 1.7);
            if x.abs() < w / 2. - 1.4 {
                // The bench stays when the wall is cut away: someone may be on it.
                kit.wall = false;
                kit.cube(TIMBER, [x, SEAT - 0.05, z0 + 0.5], [2.1, 0.1, 0.5]);
                for end in [-0.8, 0.8] {
                    kit.cube(0x655542, [x + end, 0.25, z0 + 0.5], [0.12, 0.5, 0.44]);
                }
                for seat in [-0.5, 0.5] {
                    marks.push(Mark {
                        what: Use::Bench,
                        at: Vec3::new(x + seat, SEAT, z0 + 0.5),
                        face: Vec3::Z,
                        ground: false,
                    });
                    seats += 1;
                }
            }
        }
        // Where there is no bench, a fish box stands by the step: somewhere
        // to pull boots on, and to sit out on a dry day.
        if seats == 0 {
            let x = o - side * (across / 2. + 0.55);
            let z = z0 + reach - 0.1;
            kit.wall = false;
            kit.cube(pick(s, 70, &[0x6f6252, 0x54708a, 0x8a6a4a]), [x, SEAT / 2., z], [0.62, SEAT, 0.46]);
            kit.cube(0x3f3a35, [x, SEAT - 0.12, z], [0.66, 0.05, 0.5]);
            marks.push(Mark {
                what: Use::Box,
                at: Vec3::new(x, SEAT, z),
                face: Vec3::Z,
                ground: false,
            });
        }
        marks.push(Mark {
            what: Use::Path,
            at: Vec3::new(o + 0.3, 0., z0 + reach + 1.5),
            face: Vec3::Z,
            ground: true,
        });
    }
    kit.wall = true;
    kit.roof = false;

    // Additions in whatever boards and paint came to hand.
    let other = |salt| {
        let c = pick(
            s,
            salt,
            &[DRIFT, DRIFT, lot.paint, 0x7f2a26, 0xe6e1d2, 0x27496b, 0x2d7a52],
        );
        let finish = if c == DRIFT { Finish::Batten } else { Finish::Lapped };
        (c, Some((finish, (lot.wear + 0.25).min(1.))))
    };
    let patch = pick(s, 4, &[0x6b4532, crate::exterior::TAR, 0xa3abab, lot.roofing]);

    // A lean-to against one gable end.
    let lean = if roll(s, 5) < 0.6 {
        let side = if roll(s, 6) < 0.5 { -1. } else { 1. };
        let (reach, low, high) = (4.2, 2.3, 3.4);
        let length = (0.38 + 0.2 * roll(s, 7)) * l;
        let zc = -l / 2. + length / 2. + 0.4 + roll(s, 8) * 1.5;
        let x = side * (w / 2. + reach / 2.);
        if claim(Vec2::new(x + side * 0.3, zc), length / 2. + 0.3, true) {
            let (c, skin) = other(9);
            kit.clad(skin);
            kit.cube(c, [x, low / 2., zc], [reach, low, length]);
            kit.put(
                Shape::Wedge,
                c,
                [x, low, zc],
                if side > 0. { Quat::IDENTITY } else { Quat::from_rotation_y(PI) },
                [reach, high - low, length],
            );
            kit.clad(roof_finish(patch, (lot.wear + 0.3).min(1.)));
            kit.roof = true;
            kit.wall = false;
            kit.slab(
                patch,
                [side * w / 2., high + 0.1, zc],
                Vec3::X * side,
                ((high - low) / reach).atan(),
                reach + 0.35,
                length + 0.5,
            );
            kit.roof = false;
            kit.wall = true;
            kit.clad(None);
            let face = side * (w / 2. + reach + 0.03);
            kit.cube(DARK, [face, 0.95, zc + length * 0.2], [0.08, 1.9, 0.95]);
            kit.cube(TRIM, [face, 1.5, zc - length * 0.22], [0.06, 0.8, 1.]);
            kit.cube(GLASS, [face + side * 0.02, 1.5, zc - length * 0.22], [0.06, 0.6, 0.8]);
            side
        } else {
            0.
        }
    } else {
        0.
    };

    // Behind: a gabled wing that makes the plan a T, or an outshot under a
    // continuation of the roof.
    let rear = roll(s, 10);
    let mut wing = None;
    if lot.pitched && rear < 0.38 {
        let half = 3.1 + 1.1 * roll(s, 11);
        let reach = 4.4 + 2. * roll(s, 12);
        let xc = (roll(s, 13) - 0.5) * (w - 2. * half - 3.);
        let zc = -l / 2. - reach / 2.;
        if claim(Vec2::new(xc, zc - 0.4), half.max(reach / 2.) + 0.4, true) {
            wing = Some((xc, half));
            let angle = lot.pitch.min(0.7);
            let rise = half * angle.tan();
            let far = -l / 2. - reach;
            kit.clad(walls);
            kit.cube(lot.paint, [xc, h / 2., zc], [half * 2., h, reach]);
            kit.clad(None);
            for side in [-1., 1.] {
                kit.cube(TRIM, [xc + side * half, h / 2., far], [0.4, h + 0.1, 0.4]);
                kit.cube(TRIM, [xc + side * (half + 0.03), 1.9, zc], [0.06, 1.5, 1.5]);
                kit.cube(GLASS, [xc + side * (half + 0.05), 1.9, zc], [0.06, 1.24, 1.24]);
            }
            kit.cube(TRIM, [xc, 1.9, far - 0.03], [2.6, 1.5, 0.06]);
            kit.cube(GLASS, [xc, 1.9, far - 0.05], [2.34, 1.24, 0.06]);
            kit.cube(TRIM, [xc, 1.9, far - 0.07], [0.1, 1.24, 0.04]);
            kit.roof = true;
            kit.wall = false;
            kit.clad(walls);
            kit.put(
                Shape::Prism,
                lot.paint,
                [xc, h, far + 0.2],
                Quat::IDENTITY,
                [half * 2., rise, 0.4],
            );
            kit.clad(None);
            kit.cube(TRIM, [xc, h + rise * 0.42, far - 0.03], [1.1, 1.2, 0.06]);
            kit.cube(GLASS, [xc, h + rise * 0.42, far - 0.05], [0.86, 0.96, 0.06]);
            // The wing's ridge runs in until the main slope swallows it.
            let inward = rise / lot.pitch.tan();
            let run = reach + 0.45 + inward;
            let mid = -l / 2. + (inward - reach - 0.45) / 2.;
            kit.clad(roofs);
            for side in [-1., 1.] {
                kit.slab(
                    lot.roofing,
                    [xc, h + rise + 0.14, mid],
                    Vec3::X * side,
                    angle,
                    half + 0.48,
                    run,
                );
            }
            kit.clad(None);
            kit.cube(0x30393e, [xc, h + rise + 0.24, mid], [0.5, 0.2, run + 0.1]);
            kit.roof = false;
            kit.wall = true;
        }
    } else if rear < 0.75 {
        let across = (0.3 + 0.25 * roll(s, 11)) * w;
        let xc = (roll(s, 12) - 0.5) * (w - across - 1.2);
        let (reach, low, high) = (3.6, 2.3, 3.3);
        let zc = -l / 2. - reach / 2.;
        if claim(Vec2::new(xc, zc - 0.3), across / 2., true) {
            let (c, skin) = if roll(s, 13) < 0.5 {
                (lot.paint, walls)
            } else {
                other(14)
            };
            kit.clad(skin);
            kit.cube(c, [xc, low / 2., zc], [across, low, reach]);
            kit.put(
                Shape::Wedge,
                c,
                [xc, low, zc],
                Quat::from_rotation_y(FRAC_PI_2),
                [reach, high - low, across],
            );
            kit.clad(roofs);
            kit.roof = true;
            kit.wall = false;
            kit.slab(
                lot.roofing,
                [xc, high + 0.1, -l / 2. + 0.1],
                -Vec3::Z,
                ((high - low) / reach).atan(),
                reach + 0.5,
                across + 0.5,
            );
            kit.roof = false;
            kit.wall = true;
            kit.clad(None);
            let face = -l / 2. - reach - 0.03;
            kit.cube(TRIM, [xc, 1.55, face], [1.5, 1., 0.06]);
            kit.cube(GLASS, [xc, 1.55, face - 0.02], [1.26, 0.78, 0.06]);
        }
    }

    // Dormers on the slope the solar bank leaves free.
    if lot.pitched && lot.pitch >= 0.52 && roll(s, 15) < 0.45 {
        let side = -lot.sunny;
        let tan = lot.pitch.tan();
        let inset = 1.3;
        let top = h + inset * tan + 1.5;
        let depth = 1.5 / tan + 0.2;
        let spots: &[f32] = match mix(s, 16) % 3 {
            0 => &[-0.25, 0.25],
            1 => &[0.2],
            _ => &[-0.22],
        };
        kit.roof = true;
        kit.wall = false;
        for &spot in spots {
            let x = spot * w;
            let crowded = if side < 0. {
                wing.is_some_and(|(xc, half): (f32, f32)| (x - xc).abs() < half + 2.2)
            } else {
                (x - lot.door_x).abs() < 4.6
            };
            if crowded {
                continue;
            }
            let front = side * (l / 2. - inset);
            let zc = front - side * depth / 2.;
            let bottom = h + 0.5;
            kit.clad(walls);
            kit.cube(
                lot.paint,
                [x, (top + bottom) / 2., zc],
                [2., top - bottom, depth],
            );
            kit.put(
                Shape::Prism,
                lot.paint,
                [x, top, front - side * 0.1],
                Quat::IDENTITY,
                [2., 0.62, 0.2],
            );
            kit.clad(None);
            kit.cube(TRIM, [x, top - 0.8, front + side * 0.03], [1.45, 1.25, 0.06]);
            kit.cube(GLASS, [x, top - 0.8, front + side * 0.06], [1.17, 0.97, 0.06]);
            kit.clad(roofs);
            // The little ridge runs back until the main slope swallows it.
            let ridge = depth + 0.7 / tan + 0.35;
            for fall in [-1., 1.] {
                kit.slab(
                    lot.roofing,
                    [x, top + 0.7, front + side * (0.35 - ridge / 2.)],
                    Vec3::X * fall,
                    0.62_f32.atan(),
                    1.3,
                    ridge,
                );
            }
            kit.clad(None);
        }
    }
    kit.roof = false;
    kit.wall = false;
    kit.ground = true;

    let back = -l / 2.;
    // A weathered rail fence round the back, where there is room for one. It
    // is drawn before the yard fills, so only neighbours can break it.
    if roll(s, 18) < 0.72 {
        let c = pick(s, 19, &[DRIFT, DRIFT, 0xe6e1d2, 0x7f2a26]);
        let (xl, xr, zb) = (-w / 2. - 1.6, w / 2. + 1.6, back - 13.8 - roll(s, 30));
        let mut line = vec![];
        let mut run = |a: Vec2, b: Vec2| {
            let steps = ((b - a).length() / 2.6).round().max(1.) as usize;
            for k in 0..steps {
                line.push((a.lerp(b, k as f32 / steps as f32), a.lerp(b, (k + 1) as f32 / steps as f32)));
            }
        };
        run(Vec2::new(xl, back - 0.4), Vec2::new(xl, zb));
        run(Vec2::new(xl, zb), Vec2::new(xr, zb));
        run(Vec2::new(xr, zb), Vec2::new(xr, back - 0.4));
        let gate = 1 + mix(s, 31) as usize % (line.len() - 2);
        // Decide every rail before marking any, or each would block the next.
        let line: Vec<(Vec2, Vec2)> = line
            .into_iter()
            .enumerate()
            .filter(|&(k, (a, b))| {
                k != gate && [a, b, (a + b) / 2.].into_iter().all(|p| claim(p, 0.45, false))
            })
            .map(|(_, rail)| rail)
            .collect();
        for (a, b) in line {
            for p in [a, b] {
                kit.cube(c, [p.x, 0.6, p.y], [0.13, 1.2, 0.13]);
            }
            // Mark the run so the next yard's fence stops short of it. A post
            // shared with the last rail is already marked, which is fine.
            for p in [a, (a + b) / 2., b] {
                claim(p, 0.3, true);
            }
            let v = b - a;
            let turn = Quat::from_rotation_y(-v.y.atan2(v.x));
            let mid = (a + b) / 2.;
            for y in [0.5, 0.98] {
                kit.put(Shape::Box, c, [mid.x, y, mid.y], turn, [v.length(), 0.1, 0.05]);
            }
        }
    }

    // The yard. Slots behind and beside the house, taken in an order of the
    // household's own.
    let mut slots = vec![
        Vec2::new(-w / 2. + 3., back - 4.6),
        Vec2::new(0., back - 5.),
        Vec2::new(w / 2. - 3., back - 4.6),
        Vec2::new(-w / 2. + 2.5, back - 9.6),
        Vec2::new(0.5, back - 10.),
        Vec2::new(w / 2. - 2.5, back - 9.6),
    ];
    for side in [-1., 1.] {
        if lean != side {
            slots.push(Vec2::new(side * (w / 2. + 3.6), -1.));
        }
    }
    for i in (1..slots.len()).rev() {
        slots.swap(i, mix(s, 20 + i as u32) as usize % (i + 1));
    }
    let mut things: Vec<u32> = (0..8).collect();
    for i in (1..things.len()).rev() {
        things.swap(i, mix(s, 40 + i as u32) as usize % (i + 1));
    }
    let wanted = 4 + mix(s, 17) as usize % 4;
    let mut placed = 0;
    for (n, thing) in things.into_iter().enumerate() {
        if placed == wanted {
            break;
        }
        let radius = match thing {
            0 | 1 | 3 => 3.2,
            2 | 5 => 2.5,
            _ => 1.7,
        };
        let Some(at) = slots
            .iter()
            .copied()
            .find(|&at| claim(at, radius, false))
        else {
            continue;
        };
        claim(at, radius, true);
        slots.retain(|&slot| slot != at);
        placed += 1;
        let t = mix(s, 60 + n as u32);
        kit.origin = Vec3::new(at.x, 0., at.y);
        let skew = (roll(t, 1) - 0.5) * 0.5;
        // Long things lie along the back wall; beside the house, along it.
        let along = if at.y > back { FRAC_PI_2 } else { 0. };
        kit.yaw = Quat::from_rotation_y(along + skew);
        match thing {
            0 => shed(&mut kit, t, lot),
            1 => rack(&mut kit, t),
            2 => skiff(&mut kit, t),
            3 => washing(&mut kit, t),
            4 => pots(&mut kit, t),
            5 => beds(&mut kit, t),
            6 => drums(&mut kit, t),
            _ => tank(&mut kit, t),
        }
        // Where someone seeing to it stands, and the way they face it.
        let stand = match thing {
            0 => Some((Use::Shed, [-0.6, 2.7], -Vec3::Z)),
            1 => Some((Use::Rack, [0.5, 1.15], -Vec3::Z)),
            2 => Some((Use::Skiff, [1.45, 0.4], -Vec3::X)),
            3 => Some((Use::Line, [-0.8, 1.05], -Vec3::Z)),
            4 => Some((Use::Pots, [-0.2, 2.1], -Vec3::Z)),
            6 => Some((Use::Drums, [1.5, -1.0], -Vec3::X)),
            _ => None,
        };
        if let Some((what, [x, z], face)) = stand {
            marks.push(Mark {
                what,
                at: kit.origin + kit.yaw * Vec3::new(x, 0., z),
                face: kit.yaw * face,
                ground: true,
            });
        }
    }
    (out, marks)
}

fn shed(kit: &mut Kit, t: u32, lot: &Lot) {
    let c = pick(t, 2, &[DRIFT, DRIFT, 0x7f2a26, 0x2d7a52, 0xe0ac33, lot.paint]);
    let finish = if c == DRIFT { Finish::Batten } else { Finish::Lapped };
    let (across, deep, low, high) = (crate::shed::ACROSS, crate::shed::DEEP, crate::shed::LOW, 3.1);
    kit.clad(Some((finish, 0.75)));
    kit.cube(c, [0., low / 2., 0.], [across, low, deep]);
    kit.out.last_mut().unwrap().shed = true;
    kit.put(
        Shape::Wedge,
        c,
        [0., low, 0.],
        Quat::from_rotation_y(-FRAC_PI_2),
        [deep, high - low, across],
    );
    let roofing = pick(t, 3, &[0x6b4532, crate::exterior::TAR, 0xa3abab]);
    kit.clad(roof_finish(roofing, 0.8));
    kit.slab(
        roofing,
        [0., high + 0.1, -deep / 2. - 0.15],
        Vec3::Z,
        ((high - low) / deep).atan(),
        deep + 0.5,
        across + 0.4,
    );
    kit.clad(None);
    kit.cube(DARK, [-0.6, 0.9, deep / 2. + 0.03], [1., 1.8, 0.07]);
    kit.cube(TRIM, [1., 1.35, deep / 2. + 0.03], [0.8, 0.7, 0.06]);
    kit.cube(GLASS, [1., 1.35, deep / 2. + 0.05], [0.62, 0.52, 0.06]);
}

/// Split fish drying on an A-frame rack.
fn rack(kit: &mut Kit, t: u32) {
    for x in [-1.7, 1.7] {
        for lean in [-1., 1.] {
            kit.put(
                Shape::Box,
                DRIFT,
                [x, 1.2, lean * 0.36],
                Quat::from_rotation_x(-lean * 0.29),
                [0.1, 2.52, 0.1],
            );
        }
    }
    kit.cube(DRIFT, [0., 2.4, 0.], [3.9, 0.09, 0.09]);
    for z in [-0.3, 0.3] {
        kit.cube(DRIFT, [0., 1.55, z * 1.5], [3.6, 0.07, 0.07]);
    }
    let fish = [0xc8553d, 0xb5482f, 0xd9794f, 0xa8402e];
    let count = 7 + mix(t, 2) % 5;
    for k in 0..count {
        let x = -1.45 + 2.9 * k as f32 / (count - 1) as f32;
        let drop = 0.42 + 0.16 * roll(t, 10 + k);
        kit.cube(
            fish[(mix(t, 30 + k) % 4) as usize],
            [x, 2.36 - drop / 2., 0.],
            [0.17, drop, 0.05],
        );
        if k % 2 == mix(t, 3) % 2 {
            kit.cube(
                fish[(mix(t, 50 + k) % 4) as usize],
                [x + 0.1, 1.52 - drop / 2., if k % 4 < 2 { 0.45 } else { -0.45 }],
                [0.17, drop, 0.05],
            );
        }
    }
}

/// A skiff turned over on blocks for the winter.
fn skiff(kit: &mut Kit, t: u32) {
    let hull = pick(t, 2, &[0xe6e1d2, 0x2c66a8, 0xd46f2a, 0x2d7a52, 0xa5372b]);
    for z in [-1.25, 1.25] {
        kit.cube(0x655542, [0., 0.11, z], [1.75, 0.22, 0.24]);
    }
    kit.put(Shape::Ball, hull, [0., 0.22, 0.], Quat::IDENTITY, [1.55, 1.25, 4.5]);
    kit.cube(0x4a4038, [0., 0.86, 0.], [0.09, 0.08, 3.5]);
    // Oars leant on the blocks.
    kit.put(
        Shape::Box,
        0xb99b5b,
        [1.05, 0.14, 0.2],
        Quat::from_rotation_y(0.06),
        [0.07, 0.07, 3.2],
    );
}

fn washing(kit: &mut Kit, t: u32) {
    for x in [-3., 3.] {
        kit.cube(DRIFT, [x, 1.1, 0.], [0.11, 2.2, 0.11]);
        kit.cube(DRIFT, [x, 2.14, 0.], [0.09, 0.08, 1.1]);
    }
    let cloth = [0xe9e4d6, 0xb9453a, 0x3e6f9e, 0xe2b548, 0x6aa08a, 0xd9d2c0, 0x8a5a7a, 0x2f3d4c];
    for (row, z) in [-0.45, 0.45].into_iter().enumerate() {
        kit.cube(0xcfc8b8, [0., 2.12, z], [6., 0.025, 0.025]);
        let mut x = -2.6 + roll(t, 2 + row as u32);
        let mut k = 0;
        while x < 2.4 {
            let wide = 0.5 + 0.8 * roll(t, 10 + 16 * row as u32 + k);
            let drop = 0.6 + 0.6 * roll(t, 11 + 16 * row as u32 + k);
            let billow = 0.1 + 0.25 * roll(t, 12 + 16 * row as u32 + k);
            kit.put(
                Shape::Box,
                cloth[(mix(t, 13 + 16 * row as u32 + k) % 8) as usize],
                [x + wide / 2., 2.1 - drop / 2. * billow.cos(), z + drop / 2. * billow.sin()],
                Quat::from_rotation_x(-billow),
                [wide, drop, 0.03],
            );
            x += wide + 0.15 + 0.5 * roll(t, 14 + 16 * row as u32 + k);
            k += 1;
        }
    }
}

/// Stacked pots, a coil of line and a few floats.
fn pots(kit: &mut Kit, t: u32) {
    let tall = 2 + mix(t, 2) % 3;
    for column in 0..2 {
        for k in 0..tall - column {
            let x = column as f32 * 1.2 - 0.6;
            kit.cube(
                if (k + column) % 2 == 0 { 0x3f4a45 } else { 0x4a4038 },
                [x, 0.23 + k as f32 * 0.46, 0.],
                [1.1, 0.42, 0.85],
            );
            kit.cube(0xd9a441, [x, 0.455 + k as f32 * 0.46, 0.], [1.14, 0.035, 0.89]);
        }
    }
    kit.put(Shape::Drum, 0xb99b5b, [0.2, 0.08, 1.1], Quat::IDENTITY, [0.7, 0.16, 0.7]);
    let floats = [0xe2572b, 0xf0d24a, 0xe8e2d2, 0xd85a8a];
    for k in 0..3 + mix(t, 3) % 3 {
        kit.put(
            Shape::Ball,
            floats[(mix(t, 10 + k) % 4) as usize],
            [-0.9 + 0.45 * k as f32, 0.2, 0.95 + 0.4 * roll(t, 20 + k)],
            Quat::IDENTITY,
            [0.4, 0.4, 0.4],
        );
    }
}

/// Raised beds, one under a cold-frame light.
fn beds(kit: &mut Kit, t: u32) {
    let count = 2 + mix(t, 2) % 2;
    let glazed = mix(t, 3) % count;
    for k in 0..count {
        let x = (k as f32 - (count - 1) as f32 / 2.) * 1.75;
        kit.cube(TIMBER, [x, 0.2, 0.], [1.3, 0.4, 3.3]);
        kit.cube(0x3a2f27, [x, 0.41, 0.], [1.12, 0.04, 3.1]);
        if k == glazed {
            kit.put(
                Shape::Box,
                0xa9c9cf,
                [x, 0.66, 0.],
                Quat::from_rotation_z(0.2),
                [1.34, 0.05, 3.3],
            );
            kit.cube(TIMBER, [x - 0.62, 0.6, 0.], [0.06, 0.42, 3.3]);
            continue;
        }
        for row in 0..6 {
            let green = if (row + k) % 3 == 0 { 0x6f9a4a } else { 0x3e6a45 };
            kit.put(
                Shape::Ball,
                green,
                [x + 0.22 * ((row % 2) as f32 - 0.5), 0.5, -1.25 + row as f32 * 0.5],
                Quat::IDENTITY,
                [0.5, 0.34, 0.44],
            );
        }
    }
}

fn drums(kit: &mut Kit, t: u32) {
    let paint = [0x2f5d8a, 0x8a4a2c, 0x556b4e, 0xb9453a];
    for k in 0..2 + mix(t, 2) % 2 {
        kit.put(
            Shape::Drum,
            paint[(mix(t, 10 + k) % 4) as usize],
            [-0.75 + 0.7 * k as f32, 0.46, 0.35 * (k % 2) as f32],
            Quat::IDENTITY,
            [0.62, 0.92, 0.62],
        );
    }
    for k in 0..2 + mix(t, 3) % 3 {
        kit.put(
            Shape::Box,
            0x9a8463,
            [0.3, 0.07 + 0.16 * k as f32, -1.],
            Quat::from_rotation_y(0.08 * k as f32),
            [1.2, 0.13, 1.],
        );
    }
}

/// A household fuel tank on its cradle.
fn tank(kit: &mut Kit, t: u32) {
    let c = pick(t, 2, &[0xd9d2c0, 0x587a5a, 0xb9453a, 0x8d9896]);
    for z in [-0.65, 0.65] {
        kit.cube(0x4a4038, [0., 0.3, z], [0.95, 0.6, 0.16]);
    }
    kit.put(
        Shape::Drum,
        c,
        [0., 1.05, 0.],
        Quat::from_rotation_x(FRAC_PI_2),
        [1., 2.1, 1.],
    );
    kit.cube(0x30393e, [0., 1.6, 0.4], [0.14, 0.14, 0.14]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lot(key: &str) -> Lot<'_> {
        Lot {
            key,
            w: 20.,
            l: 14.,
            h: 3.8,
            door_x: 0.,
            paint: 0xa5372b,
            roofing: crate::exterior::TAR,
            walling: Finish::Lapped,
            wear: 0.4,
            pitch: 35_f32.to_radians(),
            sunny: 1.,
            pitched: true,
            entry: false,
        }
    }

    #[test]
    fn neighbours_do_not_get_the_same_plot() {
        let keys = ["reach-tern", "reach-glass", "reach-reed", "reach-east", "reach-west"];
        let plans: Vec<usize> = keys
            .iter()
            .map(|key| home(&lot(key), &mut |_, _, _| true).len())
            .collect();
        let mut distinct = plans.clone();
        distinct.sort();
        distinct.dedup();
        assert!(distinct.len() >= 3, "{plans:?}");
    }

    #[test]
    fn a_plot_is_the_same_every_time() {
        let a = home(&lot("reach-tern"), &mut |_, _, _| true);
        let b = home(&lot("reach-tern"), &mut |_, _, _| true);
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(&b).all(|(a, b)| a.at == b.at && a.size == b.size));
    }

    #[test]
    fn a_crowded_house_keeps_its_entry_and_nothing_else_on_the_ground() {
        let pieces = home(&lot("reach-tern"), &mut |_, _, _| false);
        assert!(!pieces.is_empty());
        assert!(pieces.iter().all(|p| !p.ground));
        // Nothing reaches past the entry or out of the gable ends.
        assert!(pieces.iter().all(|p| p.at.x.abs() < 10.6 && p.at.z > -7.5 || p.roof));
    }

    #[test]
    fn the_door_stays_open() {
        for key in ["reach-tern", "reach-glass", "reach-reed", "bay-net", "kitt-a", "x"] {
            for p in home(&lot(key), &mut |_, _, _| true) {
                if p.ground || p.roof || p.at.z < 7.05 {
                    continue;
                }
                // Above the walk, or to one side of the three metre opening.
                // Gables and wedges stand on their base.
                let based = matches!(p.shape, Shape::Prism | Shape::Wedge);
                let low = p.at.y - if based { 0. } else { p.size.y / 2. };
                let half = p.size.x / 2.;
                assert!(
                    low > 2.6 || p.at.y + p.size.y / 2. < 0.3 || p.at.x.abs() - half > 1.45,
                    "{key}: {p:?}"
                );
            }
        }
    }

    #[test]
    fn yard_things_take_separate_ground() {
        for key in ["reach-tern", "reach-glass", "reach-reed", "bay-net", "kitt-a"] {
            let mut claims = vec![];
            home(&lot(key), &mut |at, radius, keep| {
                // Fence marks are small and may repeat at a shared post.
                if keep && radius > 1. {
                    claims.push((at, radius));
                }
                true
            });
            for (i, &(a, ra)) in claims.iter().enumerate() {
                for &(b, rb) in &claims[i + 1..] {
                    // Yard slots never coincide.
                    assert!(a.distance(b) > 0.5 * (ra + rb).min(4.), "{key}: {a} {b}");
                }
            }
        }
    }
}
