//! What a household keeps: the things in a home that are there because of
//! who lives in it.
//!
//! Every resident's authored pastime (`Person::likes`) puts one real object
//! in their home, in their own coat colour: an oar pair on the wall for a
//! rower, a chess table, a loom, a bicycle, a kite. Each resident also has a
//! coat on the rail and boots under it by the door, and a folded blanket at
//! the foot of their bed. Round those the house itself is dressed as a
//! refuge from the weather: curtains at every window, small things along the
//! sills, a carpet in the bedroom, a mat inside the door, pictures on the
//! wall that is left, and the paint worn off the door posts at tail height.
//!
//! Things are placed against whatever wall and floor the furniture leaves
//! (`furniture::home_solids`), clear of windows, the door and the ways the
//! household walks. Whatever hangs on a wall is part of that wall's mesh, so
//! it leaves with the wall when the cutaway opens the room. Point at a
//! resident's thing in an open room and a line says whose it is.
//!
//! Presentation only: nothing here reaches the kernel.
use crate::{Feed, furniture, infra::Soup, interior::FLOOR, style};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use sim_core::Content;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// The inside face of a wall, from the wall's own centre line.
const FACE: f32 = 0.2;
/// Floor things stand clear of the skirting board.
const SKIRT: f32 = 0.08;

const OAK: u32 = 0x74503d;
const WOOD: u32 = 0xa6714a;
const PALE: u32 = 0xc9a676;
const CREAM: u32 = 0xf0e2c2;
const PAPER: u32 = 0xe9dfc6;
const IRON: u32 = 0x394146;
const BRASS: u32 = 0xbf9462;
const LEAF: u32 = 0x5f7d48;
const CLAY: u32 = 0xa9623f;
const ROPE: u32 = 0xcdb98a;
const INK: u32 = 0x2b2a2c;

/// A wall as this file needs it; `interior::walls` fills it in.
pub struct Face {
    pub at: Vec3,
    pub rotation: Quat,
    pub length: f32,
    /// Centre along the wall and width of each window.
    pub windows: Vec<(f32, f32)>,
    /// Centre and width of the door, on the front wall.
    pub door: Option<(f32, f32)>,
    pub built: bool,
}

/// The way the opening view looks across the ground. The walls it faces
/// are the ones left standing when a room is opened.
pub const VIEW: Vec3 = Vec3::new(0.54, 0., -0.84);

/// One resident's thing, where the pointer can find it.
#[derive(Clone, Debug)]
pub struct Thing {
    /// In the room's frame; `interior::build` turns it to the world.
    pub at: Vec3,
    pub owner: usize,
    pub what: &'static str,
    pub label: String,
}

#[derive(Default)]
pub(crate) struct Decor {
    pub floor: Soup,
    pub walls: [Soup; 4],
    pub things: Vec<Thing>,
}

/// Every placed thing on the island, in world coordinates.
#[derive(Resource, Default)]
pub struct Kept(pub Vec<(usize, Thing)>);

/// The same list for the place page, which is drawn without the world:
/// room, owner and what the thing is.
static LISTED: std::sync::Mutex<Vec<(usize, usize, &'static str)>> = std::sync::Mutex::new(Vec::new());

/// Remember what was placed, once the rooms are built.
pub fn list(kept: &[(usize, Thing)]) {
    if let Ok(mut listed) = LISTED.lock() {
        *listed = kept.iter().map(|(room, t)| (*room, t.owner, t.what)).collect();
    }
}

/// Whose things are kept in room `j`, and what each is.
pub fn kept_in(j: usize) -> Vec<(usize, &'static str)> {
    LISTED.lock().map_or_else(
        |_| Vec::new(),
        |listed| {
            listed
                .iter()
                .filter(|(room, ..)| *room == j)
                .map(|&(_, owner, what)| (owner, what))
                .collect()
        },
    )
}

fn rgb(c: u32) -> [f32; 4] {
    style::color(c).to_linear().to_f32_array()
}

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// Darker or lighter by `k` (1 leaves it alone).
fn shade(c: u32, k: f32) -> u32 {
    let ch = |s: u32| (((c >> s) & 0xff) as f32 * k).clamp(0., 255.) as u32;
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// A resident's own colour: the coat they are drawn in.
pub fn tint(id: usize) -> u32 {
    style::COATS[id % style::COATS.len()]
}

/// A local frame against a wall: x along it, y up from the floor boards,
/// z out into the room.
struct Kit<'a> {
    soup: &'a mut Soup,
    origin: Vec3,
    rot: Quat,
    /// Islanders are big people and their things are made to their hands:
    /// a resident's thing is drawn this much over the plain measure, about
    /// the floor, or about `pivot` up the wall for something hung.
    scale: f32,
    pivot: f32,
}

impl Kit<'_> {
    fn p(&self, x: f32, y: f32, z: f32) -> Vec3 {
        let s = self.scale;
        self.origin + self.rot * Vec3::new(x * s, self.pivot + (y - self.pivot) * s, z * s)
    }
    /// A box by its centre and full size.
    fn b(&mut self, c: u32, x: f32, y: f32, z: f32, w: f32, h: f32, l: f32) {
        let at = self.p(x, y, z);
        self.soup.boxed(at, Vec3::new(w, h, l) * 0.5 * self.scale, self.rot, rgb(c));
    }
    /// A box turned in the plane of the wall.
    fn t(&mut self, c: u32, x: f32, y: f32, z: f32, w: f32, h: f32, l: f32, turn: f32) {
        let at = self.p(x, y, z);
        self.soup.boxed(
            at,
            Vec3::new(w, h, l) * 0.5 * self.scale,
            self.rot * Quat::from_rotation_z(turn),
            rgb(c),
        );
    }
    /// An upright drum standing on y.
    fn d(&mut self, c: u32, x: f32, y: f32, z: f32, r: f32, h: f32) {
        let at = self.p(x, y, z);
        self.soup.drum(at, r * self.scale, h * self.scale, rgb(c));
    }
    fn rod(&mut self, c: u32, a: [f32; 3], b: [f32; 3], thick: f32) {
        let (a, b) = (self.p(a[0], a[1], a[2]), self.p(b[0], b[1], b[2]));
        self.soup.beam(a, b, thick * self.scale, rgb(c));
    }
    /// A ring in the plane of the wall: a wheel, a float, a hoop.
    fn ring(&mut self, c: u32, x: f32, y: f32, z: f32, r: f32, thick: f32) {
        for k in 0..10 {
            let a = |k: i32| k as f32 / 10. * std::f32::consts::TAU;
            let (a0, a1) = (a(k), a(k + 1));
            self.rod(
                c,
                [x + r * a0.cos(), y + r * a0.sin(), z],
                [x + r * a1.cos(), y + r * a1.sin(), z],
                thick,
            );
        }
    }
}

/// How much wall and floor a thing needs, and how it is made.
#[derive(Clone, Copy)]
struct Spec {
    name: &'static str,
    /// Half its run along the wall.
    half: f32,
    /// How far it stands out from the wall.
    depth: f32,
    /// The heights it occupies.
    y: (f32, f32),
    /// Hung things belong to the wall and leave with it.
    hung: bool,
    make: fn(&mut Kit, u32, u32),
}

const fn floor(name: &'static str, half: f32, depth: f32, top: f32, make: fn(&mut Kit, u32, u32)) -> Spec {
    Spec { name, half, depth, y: (0., top), hung: false, make }
}

const fn hung(name: &'static str, half: f32, y: (f32, f32), make: fn(&mut Kit, u32, u32)) -> Spec {
    Spec { name, half, depth: 0.16, y, hung: true, make }
}

/// How much over the plain measure a resident's thing is drawn where the
/// house has the wall for it, and the smaller sizes tried where it has not.
const GROWN: [f32; 3] = [1.28, 1., 0.8];

/// The thing a pastime leaves in the house, with the wall and floor it
/// takes drawn `grown` times the plain measure.
fn thing_for(likes: &str, grown: f32) -> Spec {
    let mut s = plain_thing(likes);
    let mid = (s.y.0 + s.y.1) / 2.;
    s.half *= grown;
    s.depth *= grown;
    s.y = if s.hung {
        (mid + (s.y.0 - mid) * grown, mid + (s.y.1 - mid) * grown)
    } else {
        (0., s.y.1 * grown)
    };
    s
}

fn plain_thing(likes: &str) -> Spec {
    match likes {
        "rowing" => hung("crossed oars", 0.85, (1.4, 2.5), oars),
        "fishing" => hung("rod rack", 0.85, (1.55, 2.2), rods),
        "kites" => hung("kite", 0.6, (1.3, 2.65), kite),
        "fiddling" => hung("fiddle", 0.4, (1.5, 2.4), fiddle),
        "calligraphy" => hung("hanging scroll", 0.4, (1.3, 2.8), scroll),
        "sketching" => hung("pinned sketches", 0.8, (1.35, 2.45), sketches),
        "mosaics" => hung("mosaic panel", 0.55, (1.45, 2.45), mosaic),
        "knotwork" => hung("knot board", 0.55, (1.45, 2.4), knots),
        "birding" => hung("bird prints", 0.8, (1.4, 2.4), birds),
        "cooking" => hung("pan rail", 0.75, (1.55, 2.35), pans),
        "baking" => hung("baking rail", 0.7, (1.55, 2.35), baking),
        "billiards" => hung("cue rack", 0.4, (0.9, 2.6), cues),
        "swimming" => hung("float and towel", 0.6, (1.3, 2.4), swim),
        "chess" | "scrabble" | "puzzles" => floor(
            match likes {
                "chess" => "chess table",
                "scrabble" => "letter-tile table",
                _ => "puzzle table",
            },
            0.6,
            0.8,
            1.05,
            match likes {
                "chess" => chess,
                "scrabble" => tiles,
                _ => puzzle,
            },
        ),
        "poetry" => floor("bookcase", 0.6, 0.36, 1.25, books),
        "comics" => floor("crate of comics", 0.5, 0.55, 0.6, comics),
        "theater" => floor("costume trunk", 0.55, 0.55, 1.1, trunk),
        "knitting" | "crochet" => floor("yarn basket", 0.45, 0.6, 0.75, yarn),
        "weaving" => floor("loom", 0.7, 0.5, 1.7, loom),
        "radio" => floor("radio set", 0.5, 0.45, 2.0, radio),
        "jazz" | "tango" | "dancing" => floor("gramophone", 0.6, 0.6, 1.6, gramophone),
        "singing" => floor("music stand", 0.45, 0.5, 1.6, music_stand),
        "drums" | "drumming" => floor("drums", 0.6, 0.7, 0.9, drums),
        "gardening" => floor("plant stand", 0.65, 0.42, 1.2, plants),
        "painting" => floor("easel", 0.55, 0.7, 1.85, easel),
        "printing" => floor("hand press", 0.6, 0.5, 2.15, press),
        "sculpture" => floor("sculpture", 0.4, 0.5, 1.7, sculpture),
        "pottery" => floor("shelf of pots", 0.65, 0.42, 1.05, pots),
        "carving" => floor("carving bench", 0.6, 0.6, 1.0, carving),
        "hiking" => floor("pack and boots", 0.5, 0.5, 1.6, pack),
        "walks" => floor("stick and hat", 0.35, 0.3, 2.0, stick),
        "sailing" => floor("model boat", 0.45, 0.45, 1.6, boat),
        "flying" => floor("model aeroplane", 0.45, 0.45, 1.5, plane),
        "cycling" => floor("bicycle", 0.95, 0.42, 1.2, bicycle),
        _ => floor("keepsake chest", 0.45, 0.45, 0.6, chest),
    }
}

// ---------------------------------------------------------------- hung ---

fn oars(k: &mut Kit, tint: u32, _: u32) {
    for s in [-1., 1.] {
        k.rod(WOOD, [-0.7 * s, 1.5, 0.05], [0.62 * s, 2.36, 0.05 + 0.03 * s], 0.025);
        k.t(tint, 0.66 * s, 2.38, 0.05 + 0.03 * s, 0.46, 0.15, 0.03, s * 0.57);
        k.t(CREAM, 0.5 * s, 2.28, 0.055 + 0.03 * s, 0.07, 0.16, 0.03, s * 0.57);
    }
    k.b(BRASS, 0., 1.95, 0.05, 0.1, 0.1, 0.08);
}

fn rods(k: &mut Kit, tint: u32, _: u32) {
    for x in [-0.6, 0.6] {
        k.b(OAK, x, 1.9, 0.03, 0.1, 0.6, 0.06);
        for y in [1.72, 2.06] {
            k.b(OAK, x, y, 0.1, 0.06, 0.05, 0.14);
        }
    }
    k.rod(PALE, [-0.82, 2.1, 0.11], [0.82, 2.1, 0.11], 0.016);
    k.rod(0x55604a, [-0.8, 1.76, 0.11], [0.82, 1.76, 0.11], 0.02);
    k.b(IRON, -0.4, 2.04, 0.11, 0.1, 0.1, 0.07);
    k.b(BRASS, -0.38, 1.7, 0.11, 0.12, 0.12, 0.08);
    // A float and a spare cast of line hung from a peg.
    k.rod(ROPE, [0.3, 1.74, 0.11], [0.3, 1.6, 0.11], 0.006);
    k.b(tint, 0.3, 1.6, 0.11, 0.07, 0.12, 0.07);
    k.b(CREAM, 0.3, 1.67, 0.11, 0.05, 0.04, 0.05);
}

fn kite(k: &mut Kit, tint: u32, v: u32) {
    let other = [CREAM, 0x2f8a8a, 0xd9a441, 0xd9573a][(v % 4) as usize];
    k.t(tint, 0., 2.12, 0.04, 0.72, 0.72, 0.02, FRAC_PI_4);
    k.t(other, 0., 2.3, 0.045, 0.36, 0.36, 0.02, FRAC_PI_4);
    k.b(WOOD, 0., 2.12, 0.055, 0.025, 1.02, 0.015);
    k.b(WOOD, 0., 2.12, 0.055, 1.02, 0.025, 0.015);
    // The tail, with its bows.
    k.rod(ROPE, [0., 1.61, 0.05], [0.12, 1.34, 0.05], 0.006);
    for (i, (x, y)) in [(0.02, 1.55), (0.07, 1.45), (0.11, 1.36)].into_iter().enumerate() {
        k.t(if i % 2 == 0 { other } else { tint }, x, y, 0.055, 0.16, 0.05, 0.015, 0.5);
    }
}

fn fiddle(k: &mut Kit, tint: u32, _: u32) {
    let body = 0x9a5a34;
    k.b(OAK, 0., 2.33, 0.03, 0.1, 0.08, 0.08);
    k.b(body, 0., 1.72, 0.07, 0.3, 0.34, 0.07);
    k.b(body, 0., 1.98, 0.07, 0.24, 0.22, 0.07);
    k.b(body, 0., 1.87, 0.07, 0.17, 0.1, 0.07);
    k.b(INK, 0., 2.02, 0.11, 0.05, 0.62, 0.02);
    k.b(INK, 0., 2.33, 0.1, 0.07, 0.12, 0.05);
    k.b(INK, 0., 1.66, 0.11, 0.09, 0.04, 0.03);
    // The bow beside it, and a ribbon tied to the scroll.
    k.rod(PALE, [0.25, 1.55, 0.06], [0.3, 2.3, 0.06], 0.012);
    k.rod(CREAM, [0.27, 1.56, 0.06], [0.32, 2.3, 0.06], 0.005);
    k.b(tint, -0.08, 2.24, 0.1, 0.05, 0.2, 0.02);
}

fn scroll(k: &mut Kit, tint: u32, v: u32) {
    k.rod(OAK, [-0.3, 2.7, 0.05], [0.3, 2.7, 0.05], 0.022);
    k.rod(OAK, [-0.3, 1.36, 0.05], [0.3, 1.36, 0.05], 0.026);
    k.b(tint, 0., 2.03, 0.035, 0.5, 1.34, 0.012);
    k.b(PAPER, 0., 2.03, 0.042, 0.38, 1.1, 0.012);
    // A few broad strokes down the paper, and the seal.
    for i in 0..5u32 {
        let h = mix(v ^ i.wrapping_mul(977));
        let y = 2.45 - i as f32 * 0.19;
        let w = 0.1 + (h % 9) as f32 * 0.018;
        let lean = ((h >> 5) % 7) as f32 * 0.14 - 0.42;
        k.t(INK, ((h >> 9) % 5) as f32 * 0.025 - 0.05, y, 0.05, w, 0.035, 0.008, lean);
        k.t(INK, ((h >> 13) % 5) as f32 * 0.02 - 0.04, y - 0.06, 0.05, 0.03, 0.11, 0.008, lean * 0.4);
    }
    k.b(0xb23a2e, 0.12, 1.58, 0.05, 0.06, 0.06, 0.008);
}

fn sketches(k: &mut Kit, tint: u32, v: u32) {
    for i in 0..6u32 {
        let h = mix(v ^ i.wrapping_mul(131));
        let x = -0.62 + (i % 3) as f32 * 0.6 + (h % 7) as f32 * 0.02;
        let y = 1.68 + (i / 3) as f32 * 0.48 + ((h >> 4) % 5) as f32 * 0.02;
        let lean = ((h >> 8) % 9) as f32 * 0.035 - 0.14;
        let tall = (h >> 12) % 2 == 0;
        let (w, t) = if tall { (0.3, 0.4) } else { (0.42, 0.3) };
        k.t(PAPER, x, y, 0.02, w, t, 0.008, lean);
        // Charcoal on most; a wash of the owner's colour on some.
        let c = if (h >> 16) % 3 == 0 { tint } else { 0x4b4a48 };
        k.t(c, x - 0.02, y - 0.03, 0.026, w * 0.55, t * 0.3, 0.006, lean + 0.3);
        k.t(0x6f6c66, x + 0.03, y + 0.06, 0.026, w * 0.3, t * 0.16, 0.006, lean - 0.5);
        k.b(BRASS, x, y + t / 2. - 0.03, 0.03, 0.025, 0.025, 0.01);
    }
}

fn mosaic(k: &mut Kit, tint: u32, v: u32) {
    k.b(OAK, 0., 1.95, 0.03, 0.96, 0.96, 0.04);
    let set = [tint, 0x2f6f76, CREAM, 0xc79a3e, 0x3f556b, shade(tint, 0.6)];
    for i in 0..8u32 {
        for j in 0..8u32 {
            // Rings out from the middle, broken up a little.
            let ring = (i as i32 * 2 - 7).abs().max((j as i32 * 2 - 7).abs()) as u32 / 2;
            let h = mix(v ^ (i * 8 + j));
            let c = set[((ring + if h % 5 == 0 { 1 } else { 0 }) % 6) as usize];
            k.b(
                c,
                -0.385 + i as f32 * 0.11,
                1.565 + j as f32 * 0.11,
                0.055,
                0.095,
                0.095,
                0.012,
            );
        }
    }
}

fn knots(k: &mut Kit, tint: u32, _: u32) {
    k.b(shade(tint, 0.55), 0., 1.92, 0.03, 0.95, 0.85, 0.03);
    k.b(OAK, 0., 2.36, 0.035, 1.0, 0.05, 0.05);
    k.b(OAK, 0., 1.48, 0.035, 1.0, 0.05, 0.05);
    for (i, (x, y)) in [(-0.28, 2.12), (0.28, 2.12), (-0.28, 1.72), (0.28, 1.72), (0., 1.92)]
        .into_iter()
        .enumerate()
    {
        match i % 3 {
            0 => {
                k.ring(ROPE, x, y, 0.06, 0.09, 0.016);
                k.rod(ROPE, [x - 0.13, y - 0.1, 0.06], [x + 0.13, y + 0.1, 0.06], 0.016);
            }
            1 => {
                k.t(ROPE, x, y, 0.06, 0.24, 0.035, 0.03, 0.6);
                k.t(ROPE, x, y, 0.065, 0.24, 0.035, 0.03, -0.6);
                k.b(ROPE, x, y, 0.07, 0.07, 0.07, 0.03);
            }
            _ => {
                k.ring(ROPE, x - 0.05, y, 0.06, 0.07, 0.014);
                k.ring(ROPE, x + 0.05, y, 0.065, 0.07, 0.014);
            }
        }
    }
}

fn birds(k: &mut Kit, tint: u32, v: u32) {
    for i in 0..3u32 {
        let h = mix(v ^ i.wrapping_mul(71));
        let x = -0.52 + i as f32 * 0.52;
        let y = 2.0 + (i % 2) as f32 * 0.1;
        k.b(OAK, x, y, 0.025, 0.4, 0.5, 0.03);
        k.b(PAPER, x, y, 0.042, 0.32, 0.42, 0.01);
        // A bird on a twig.
        let c = [tint, 0x3f556b, 0x8a5a3a, 0x55604a][(h % 4) as usize];
        k.rod(0x6b5a45, [x - 0.13, y - 0.1, 0.05], [x + 0.13, y - 0.07, 0.05], 0.008);
        k.t(c, x, y - 0.01, 0.052, 0.15, 0.1, 0.008, 0.35);
        k.b(c, x + 0.06, y + 0.06, 0.052, 0.07, 0.07, 0.008);
        k.t(BRASS, x + 0.11, y + 0.055, 0.052, 0.05, 0.018, 0.008, -0.2);
        k.t(shade(c, 0.7), x - 0.09, y - 0.06, 0.052, 0.1, 0.04, 0.008, 0.9);
    }
    // The glasses on their strap, on a peg under the middle print.
    k.b(OAK, 0., 1.6, 0.04, 0.05, 0.05, 0.08);
    k.rod(0x5a4636, [0., 1.6, 0.08], [0., 1.48, 0.08], 0.006);
    for s in [-1., 1.] {
        k.b(INK, s * 0.045, 1.44, 0.08, 0.07, 0.12, 0.07);
    }
}

fn pans(k: &mut Kit, tint: u32, _: u32) {
    k.rod(IRON, [-0.7, 2.28, 0.08], [0.7, 2.28, 0.08], 0.014);
    for x in [-0.65, 0.65] {
        k.b(IRON, x, 2.28, 0.04, 0.04, 0.04, 0.08);
    }
    for (x, r, c) in [(-0.45, 0.17, IRON), (-0.05, 0.14, 0xb06a3c), (0.3, 0.11, IRON)] {
        k.rod(IRON, [x, 2.27, 0.08], [x, 2.27 - 0.2, 0.08], 0.012);
        k.t(c, x, 2.05 - r, 0.07, r * 1.5, r * 1.5, 0.04, FRAC_PI_4);
        k.b(c, x, 2.05 - r, 0.07, r * 1.9, r * 1.1, 0.04);
        k.b(c, x, 2.05 - r, 0.07, r * 1.1, r * 1.9, 0.04);
    }
    // A string of dried kelp ends and a cloth in the cook's colour.
    k.b(0x49583c, 0.55, 2.0, 0.07, 0.07, 0.5, 0.05);
    k.b(tint, 0.05, 1.68, 0.06, 0.2, 0.3, 0.02);
}

fn baking(k: &mut Kit, tint: u32, _: u32) {
    k.b(OAK, 0., 2.25, 0.03, 1.3, 0.08, 0.04);
    for x in [-0.45, 0.45] {
        k.b(OAK, x, 2.18, 0.09, 0.05, 0.05, 0.14);
    }
    // The rolling pin across two pegs.
    k.rod(PALE, [-0.6, 2.23, 0.12], [0.6, 2.23, 0.12], 0.035);
    k.rod(OAK, [-0.68, 2.23, 0.12], [0.68, 2.23, 0.12], 0.015);
    // Tins, a whisk and the apron.
    for (x, w) in [(-0.5, 0.2), (-0.24, 0.16)] {
        k.rod(IRON, [x, 2.2, 0.07], [x, 2.02, 0.07], 0.008);
        k.b(0xb06a3c, x, 1.92, 0.07, w, w, 0.05);
        k.b(0x8a4f2c, x, 1.92, 0.1, w * 0.6, w * 0.6, 0.02);
    }
    k.rod(IRON, [0.05, 2.2, 0.07], [0.05, 1.95, 0.07], 0.01);
    k.b(0x9ba39e, 0.05, 1.85, 0.07, 0.09, 0.2, 0.09);
    k.b(tint, 0.42, 1.88, 0.06, 0.32, 0.62, 0.025);
    k.b(CREAM, 0.42, 1.78, 0.075, 0.16, 0.14, 0.01);
}

fn cues(k: &mut Kit, tint: u32, _: u32) {
    k.b(OAK, 0., 2.3, 0.04, 0.62, 0.1, 0.07);
    k.b(OAK, 0., 1.0, 0.06, 0.62, 0.1, 0.12);
    for (i, x) in [-0.2, 0., 0.2].into_iter().enumerate() {
        k.rod(PALE, [x, 1.05, 0.08], [x, 2.55, 0.08], 0.014);
        k.rod(if i == 1 { tint } else { INK }, [x, 1.05, 0.08], [x, 1.5, 0.08], 0.018);
    }
    // The triangle on its nail.
    for (a, b) in [([-0.12, 1.75], [0.12, 1.75]), ([0.12, 1.75], [0., 1.96]), ([0., 1.96], [-0.12, 1.75])] {
        k.rod(WOOD, [a[0] + 0.0, a[1], 0.13], [b[0], b[1], 0.13], 0.012);
    }
}

fn swim(k: &mut Kit, tint: u32, _: u32) {
    k.b(OAK, 0., 2.32, 0.03, 1.0, 0.07, 0.04);
    for x in [-0.3, 0.3] {
        k.b(BRASS, x, 2.3, 0.08, 0.04, 0.04, 0.1);
    }
    k.ring(CREAM, -0.3, 2.02, 0.09, 0.26, 0.05);
    for a in 0..4 {
        let t = a as f32 * FRAC_PI_2 + FRAC_PI_4;
        k.t(tint, -0.3 + 0.26 * t.cos(), 2.02 + 0.26 * t.sin(), 0.09, 0.13, 0.11, 0.11, t);
    }
    // A striped towel.
    k.b(CREAM, 0.3, 1.86, 0.07, 0.36, 0.9, 0.03);
    for y in [1.52, 1.66, 2.1] {
        k.b(tint, 0.3, y, 0.075, 0.37, 0.07, 0.03);
    }
}

// --------------------------------------------------------------- floor ---

/// A small table: a top `w` by `l` at height `h` on four legs.
fn table(k: &mut Kit, x: f32, z: f32, w: f32, l: f32, h: f32) {
    k.b(WOOD, x, h - 0.025, z, w, 0.05, l);
    for sx in [-1., 1.] {
        for sz in [-1., 1.] {
            k.b(OAK, x + sx * (w / 2. - 0.05), (h - 0.05) / 2., z + sz * (l / 2. - 0.05), 0.06, h - 0.05, 0.06);
        }
    }
}

/// A backless stool, as the island sits.
fn stool(k: &mut Kit, c: u32, x: f32, z: f32) {
    k.d(OAK, x, 0.0, z, 0.05, 0.42);
    k.b(OAK, x, 0.04, z, 0.34, 0.04, 0.34);
    k.d(c, x, 0.42, z, 0.2, 0.07);
}

fn chess(k: &mut Kit, tint: u32, v: u32) {
    table(k, -0.1, 0.33, 0.8, 0.58, 0.72);
    k.b(OAK, -0.1, 0.735, 0.33, 0.5, 0.02, 0.5);
    for i in 0..8u32 {
        for j in 0..8u32 {
            if (i + j) % 2 == 0 {
                k.b(CREAM, -0.31 + i as f32 * 0.06, 0.748, 0.12 + j as f32 * 0.06, 0.058, 0.008, 0.058);
            }
        }
    }
    // A game left half played.
    for n in 0..11u32 {
        let h = mix(v ^ n.wrapping_mul(389));
        let (i, j) = (h % 8, (h >> 4) % 8);
        let c = if n % 2 == 0 { PAPER } else { shade(tint, 0.55) };
        k.d(c, -0.31 + i as f32 * 0.06, 0.75, 0.12 + j as f32 * 0.06, 0.018, 0.05 + ((h >> 8) % 3) as f32 * 0.02);
    }
    // The taken pieces stand beside the board.
    for n in 0..3 {
        k.d(PAPER, 0.24, 0.72, 0.16 + n as f32 * 0.05, 0.016, 0.05);
    }
    stool(k, tint, 0.42, 0.33);
}

fn tiles(k: &mut Kit, tint: u32, v: u32) {
    table(k, -0.1, 0.33, 0.8, 0.58, 0.72);
    k.b(0x7c8f7a, -0.1, 0.735, 0.33, 0.52, 0.02, 0.52);
    // Words crossing on the board, and two racks.
    for n in 0..9 {
        k.b(PALE, -0.3 + n as f32 * 0.05, 0.75, 0.33, 0.045, 0.012, 0.045);
    }
    let down = 2 + (v % 4) as i32;
    for n in -3..3 {
        k.b(PALE, -0.3 + down as f32 * 0.05, 0.75, 0.33 + n as f32 * 0.05, 0.045, 0.012, 0.045);
    }
    for n in 0..5 {
        k.b(PALE, 0.0 + n as f32 * 0.05, 0.75, 0.18, 0.045, 0.012, 0.045);
    }
    for z in [0.08, 0.58] {
        k.b(OAK, -0.1, 0.745, z, 0.36, 0.03, 0.04);
        for n in 0..6 {
            k.b(PALE, -0.24 + n as f32 * 0.055, 0.775, z, 0.045, 0.045, 0.012);
        }
    }
    k.b(tint, 0.2, 0.75, 0.5, 0.14, 0.05, 0.1);
    stool(k, tint, 0.42, 0.33);
}

fn puzzle(k: &mut Kit, tint: u32, v: u32) {
    table(k, -0.1, 0.33, 0.8, 0.58, 0.72);
    // The done part, the edge still open, loose pieces and the box.
    k.b(0x5f84a2, -0.2, 0.728, 0.36, 0.34, 0.012, 0.26);
    k.b(0x6d8a4f, -0.2, 0.732, 0.44, 0.34, 0.012, 0.1);
    k.b(tint, -0.12, 0.736, 0.38, 0.08, 0.012, 0.07);
    for n in 0..14u32 {
        let h = mix(v ^ n.wrapping_mul(53));
        let c = [0x5f84a2, 0x6d8a4f, CREAM, tint][(h % 4) as usize];
        k.b(
            c,
            0.02 + (h % 11) as f32 * 0.022,
            0.728,
            0.1 + ((h >> 5) % 13) as f32 * 0.035,
            0.03,
            0.012,
            0.03,
        );
    }
    k.b(shade(tint, 0.8), -0.38, 0.745, 0.14, 0.16, 0.05, 0.12);
    stool(k, tint, 0.42, 0.33);
}

fn books(k: &mut Kit, tint: u32, v: u32) {
    let d = 0.3;
    k.b(OAK, -0.56, 0.5, d / 2., 0.05, 1.0, d);
    k.b(OAK, 0.56, 0.5, d / 2., 0.05, 1.0, d);
    k.b(shade(OAK, 0.8), 0., 0.5, 0.015, 1.1, 1.0, 0.02);
    for y in [0.04, 0.36, 0.68, 1.0] {
        k.b(WOOD, 0., y, d / 2., 1.17, 0.045, d + 0.02);
    }
    let spines = [tint, 0x7d4b45, 0x3f556b, 0x8a6b3f, 0x4d6a63, CREAM, 0x6b5a7a, shade(tint, 0.6)];
    for (row, y) in [0.065, 0.385, 0.705].into_iter().enumerate() {
        let mut x = -0.52;
        let mut n = row as u32 * 40;
        while x < 0.46 {
            let h = mix(v ^ n);
            n += 1;
            let w = 0.035 + (h % 4) as f32 * 0.012;
            let tall = 0.19 + ((h >> 3) % 5) as f32 * 0.018;
            // Now and then a gap where a book is out, or one lying flat.
            if (h >> 7) % 9 == 0 {
                x += 0.07;
                continue;
            }
            k.b(spines[((h >> 11) % 8) as usize], x + w / 2., y + tall / 2., d / 2. + 0.02, w - 0.004, tall, d - 0.08);
            x += w;
        }
    }
    // Open on top, with a candle to read by.
    k.t(PAPER, -0.2, 1.035, 0.16, 0.3, 0.02, 0.22, 0.);
    k.b(tint, -0.2, 1.028, 0.16, 0.32, 0.012, 0.24);
    k.b(INK, -0.2, 1.047, 0.16, 0.008, 0.004, 0.2);
    k.d(BRASS, 0.3, 1.02, 0.16, 0.06, 0.02);
    k.d(CREAM, 0.3, 1.04, 0.16, 0.022, 0.13);
}

fn comics(k: &mut Kit, tint: u32, v: u32) {
    k.b(WOOD, 0., 0.17, 0.26, 0.62, 0.3, 0.42);
    k.b(OAK, 0., 0.3, 0.06, 0.64, 0.06, 0.03);
    k.b(OAK, 0., 0.3, 0.46, 0.64, 0.06, 0.03);
    let set = [tint, 0xd9a441, 0x2f8a8a, 0xd9573a, CREAM, 0x7f93a8];
    for n in 0..12u32 {
        let h = mix(v ^ n.wrapping_mul(19));
        k.b(set[(h % 6) as usize], -0.25 + n as f32 * 0.045, 0.31, 0.26, 0.035, 0.3 + (h % 3) as f32 * 0.02, 0.26);
    }
    // Two left out on the floor, one open.
    k.t(set[(v % 6) as usize], 0.42, 0.012, 0.3, 0.22, 0.012, 0.3, 0.);
    k.b(PAPER, -0.44, 0.012, 0.42, 0.36, 0.012, 0.26);
    k.b(set[((v >> 3) % 6) as usize], -0.5, 0.02, 0.4, 0.1, 0.008, 0.12);
    k.b(INK, -0.44, 0.02, 0.42, 0.008, 0.008, 0.26);
}

fn trunk(k: &mut Kit, tint: u32, _: u32) {
    k.b(0x5c4636, 0., 0.24, 0.27, 0.95, 0.44, 0.48);
    k.b(shade(0x5c4636, 0.8), 0., 0.48, 0.27, 0.99, 0.06, 0.52);
    for x in [-0.36, 0.36] {
        k.b(BRASS, x, 0.24, 0.27, 0.05, 0.46, 0.5);
    }
    k.b(BRASS, 0., 0.36, 0.52, 0.1, 0.1, 0.02);
    // A cloak spilling out, a mask against the wall and a feathered hat.
    k.b(tint, 0.2, 0.3, 0.53, 0.4, 0.34, 0.03);
    k.b(tint, 0.24, 0.07, 0.6, 0.46, 0.05, 0.16);
    k.t(PAPER, -0.18, 0.72, 0.1, 0.26, 0.34, 0.04, 0.12);
    for s in [-1., 1.] {
        k.t(INK, -0.18 + s * 0.06, 0.76, 0.125, 0.06, 0.035, 0.01, 0.12 + s * 0.3);
    }
    k.t(0xb23a2e, -0.17, 0.64, 0.125, 0.1, 0.03, 0.01, 0.12);
    k.d(INK, 0.28, 0.51, 0.22, 0.2, 0.02);
    k.d(INK, 0.28, 0.53, 0.22, 0.11, 0.12);
    k.t(0xd9a441, 0.4, 0.74, 0.2, 0.04, 0.3, 0.01, -0.5);
}

fn yarn(k: &mut Kit, tint: u32, v: u32) {
    k.d(0xb08b55, 0., 0., 0.32, 0.3, 0.3);
    k.d(0x8f6f42, 0., 0.3, 0.32, 0.31, 0.03);
    let other = [0xdcd3c0, 0xd9a441, 0x7f93a8, 0x967a71][(v % 4) as usize];
    for (x, z, c) in [(-0.1, 0.26, tint), (0.11, 0.3, other), (0., 0.42, shade(tint, 0.7))] {
        k.d(c, x, 0.28, z, 0.11, 0.16);
        k.d(shade(c, 1.1), x, 0.44, z, 0.07, 0.04);
    }
    k.rod(PALE, [-0.16, 0.38, 0.22], [0.2, 0.7, 0.4], 0.008);
    k.rod(PALE, [-0.1, 0.36, 0.42], [0.22, 0.7, 0.26], 0.008);
    // The piece in hand, hung over the rim and down to the floor.
    k.b(tint, 0.34, 0.2, 0.34, 0.03, 0.34, 0.26);
    k.b(tint, 0.42, 0.02, 0.34, 0.2, 0.03, 0.26);
    for z in [0.25, 0.34, 0.43] {
        k.b(other, 0.357, 0.2, z, 0.012, 0.34, 0.035);
    }
}

fn loom(k: &mut Kit, tint: u32, v: u32) {
    for x in [-0.6, 0.6] {
        k.b(OAK, x, 0.8, 0.22, 0.08, 1.6, 0.08);
        k.b(OAK, x, 0.04, 0.24, 0.1, 0.08, 0.46);
    }
    for y in [0.3, 1.55] {
        k.rod(WOOD, [-0.62, y, 0.22], [0.62, y, 0.22], 0.04);
    }
    k.b(PAPER, 0., 0.92, 0.22, 1.06, 1.2, 0.01);
    // What is woven so far, from the bottom up.
    let other = [CREAM, 0xd9a441, 0x3f556b, 0x967a71][(v % 4) as usize];
    for n in 0..9u32 {
        let c = match n % 4 {
            0 | 2 => tint,
            1 => other,
            _ => shade(tint, 0.6),
        };
        k.b(c, 0., 0.37 + n as f32 * 0.07, 0.225, 1.06, 0.066, 0.02);
    }
    k.rod(PALE, [-0.5, 1.02, 0.25], [0.52, 1.02, 0.25], 0.02);
    k.b(tint, 0.3, 1.04, 0.27, 0.2, 0.04, 0.05);
}

fn radio(k: &mut Kit, tint: u32, _: u32) {
    table(k, 0., 0.22, 0.8, 0.4, 0.72);
    k.b(0x7c5a3c, -0.05, 0.9, 0.2, 0.56, 0.36, 0.3);
    k.b(shade(0x7c5a3c, 0.75), -0.05, 1.09, 0.2, 0.6, 0.03, 0.33);
    k.b(0xcab98f, -0.17, 0.92, 0.355, 0.24, 0.22, 0.01);
    for y in [0.86, 0.92, 0.98] {
        k.b(0x5a4636, -0.17, y, 0.36, 0.24, 0.015, 0.01);
    }
    k.b(PAPER, 0.1, 0.96, 0.355, 0.2, 0.1, 0.01);
    k.b(0xb23a2e, 0.12, 0.96, 0.36, 0.01, 0.09, 0.01);
    for x in [0.04, 0.16] {
        k.d(BRASS, x, 0.8, 0.37, 0.025, 0.03);
    }
    // The aerial lead up the wall, the log book and the headphones.
    k.rod(IRON, [0.2, 1.1, 0.06], [0.2, 1.95, 0.03], 0.006);
    k.rod(IRON, [0.2, 1.95, 0.03], [-0.35, 1.95, 0.03], 0.006);
    k.b(tint, 0.3, 0.735, 0.24, 0.16, 0.03, 0.22);
    k.ring(INK, -0.3, 0.83, 0.3, 0.08, 0.012);
    for s in [-1., 1.] {
        k.b(INK, -0.3 + s * 0.08, 0.77, 0.3, 0.035, 0.08, 0.07);
    }
}

fn horn(k: &mut Kit, tint: u32, x: f32, y: f32, z: f32) {
    k.rod(BRASS, [x, y, z], [x - 0.1, y + 0.22, z], 0.02);
    for (n, s) in [0.07f32, 0.12, 0.18, 0.25].into_iter().enumerate() {
        let u = n as f32 * 0.085;
        let c = if n == 3 { tint } else { BRASS };
        k.t(c, x - 0.13 - u * 0.75, y + 0.26 + u * 0.7, z, s * 2., 0.085, s * 2., -0.82);
    }
}

fn gramophone(k: &mut Kit, tint: u32, v: u32) {
    k.b(0x6b4a34, 0., 0.48, 0.28, 0.56, 0.6, 0.48);
    for sx in [-1., 1.] {
        for sz in [-1., 1.] {
            k.b(OAK, sx * 0.24, 0.09, 0.28 + sz * 0.2, 0.05, 0.18, 0.05);
        }
    }
    k.b(shade(0x6b4a34, 0.8), 0., 0.79, 0.28, 0.6, 0.03, 0.52);
    k.d(INK, 0.04, 0.805, 0.28, 0.19, 0.012);
    k.d(tint, 0.04, 0.817, 0.28, 0.05, 0.006);
    k.rod(BRASS, [0.25, 0.83, 0.42], [0.1, 0.84, 0.3], 0.01);
    k.b(BRASS, 0.3, 0.6, 0.3, 0.04, 0.04, 0.1);
    horn(k, tint, -0.12, 0.82, 0.16);
    // Records in their sleeves, leaning against the cabinet.
    for n in 0..4u32 {
        let c = [PAPER, tint, 0x7f93a8, 0xd9a441][((v >> n) % 4) as usize];
        k.b(c, 0.38 + n as f32 * 0.03, 0.17, 0.3, 0.02, 0.33, 0.33);
    }
}

fn music_stand(k: &mut Kit, tint: u32, _: u32) {
    k.d(IRON, 0., 0., 0.3, 0.03, 1.15);
    for a in 0..3 {
        let t = a as f32 * 2.094 + 0.5;
        k.rod(IRON, [0., 0.25, 0.3], [0.22 * t.cos(), 0.02, 0.3 + 0.22 * t.sin()], 0.012);
    }
    k.b(OAK, 0., 1.3, 0.28, 0.5, 0.36, 0.02);
    k.b(OAK, 0., 1.13, 0.31, 0.5, 0.03, 0.06);
    k.b(PAPER, -0.11, 1.31, 0.295, 0.2, 0.28, 0.008);
    k.b(PAPER, 0.11, 1.31, 0.295, 0.2, 0.28, 0.008);
    for y in [1.24, 1.3, 1.36, 1.42] {
        k.b(INK, 0., y, 0.3, 0.4, 0.006, 0.004);
    }
    // A song book and a tuning pipe on a stool beside it.
    stool(k, tint, -0.28, 0.28);
    k.b(tint, -0.28, 0.505, 0.28, 0.2, 0.03, 0.26);
    k.b(BRASS, -0.24, 0.53, 0.28, 0.03, 0.02, 0.12);
}

fn drums(k: &mut Kit, tint: u32, _: u32) {
    for (x, z, r, h) in [(-0.22, 0.34, 0.3, 0.5), (0.3, 0.3, 0.21, 0.36)] {
        k.d(tint, x, 0., z, r, h);
        k.d(shade(tint, 0.6), x, h * 0.42, z, r + 0.012, 0.05);
        k.d(PAPER, x, h, z, r + 0.01, 0.025);
        for a in 0..5 {
            let t = a as f32 * 1.2566;
            k.rod(ROPE, [x + r * t.cos(), h, z + r * t.sin()], [x + r * (t + 0.6).cos(), h * 0.45, z + r * (t + 0.6).sin()], 0.008);
        }
    }
    // The beaters lying across the big one.
    k.rod(PALE, [-0.4, 0.545, 0.26], [-0.02, 0.545, 0.44], 0.012);
    k.rod(PALE, [-0.38, 0.555, 0.44], [-0.04, 0.555, 0.24], 0.012);
    k.b(CREAM, -0.02, 0.55, 0.44, 0.05, 0.04, 0.05);
}

fn leaves(k: &mut Kit, x: f32, y: f32, z: f32, v: u32, big: f32) {
    for n in 0..4u32 {
        let h = mix(v ^ n.wrapping_mul(7919));
        let lean = (h % 13) as f32 * 0.1 - 0.6;
        let tall = big * (0.12 + ((h >> 4) % 5) as f32 * 0.035);
        let c = if n % 2 == 0 { LEAF } else { shade(LEAF, 1.2) };
        k.t(c, x + lean * tall * 0.45, y + tall * 0.45, z + (n as f32 - 1.5) * 0.02, 0.05 * big, tall, 0.012, -lean);
    }
}

fn plants(k: &mut Kit, tint: u32, v: u32) {
    for x in [-0.55, 0.55] {
        k.b(OAK, x, 0.36, 0.2, 0.05, 0.72, 0.36);
    }
    k.b(WOOD, 0., 0.3, 0.26, 1.2, 0.04, 0.3);
    k.b(WOOD, 0., 0.72, 0.16, 1.2, 0.04, 0.26);
    let mut n = 0u32;
    for (y, z, xs) in [(0.74, 0.16, [-0.4, -0.12, 0.16, 0.42]), (0.32, 0.28, [-0.42, -0.14, 0.14, 0.4])] {
        for x in xs {
            let h = mix(v ^ n.wrapping_mul(613));
            n += 1;
            let r = 0.06 + (h % 3) as f32 * 0.012;
            let c = if h % 5 == 0 { tint } else { CLAY };
            k.d(c, x, y, z, r, 0.11);
            k.d(0x3d3024, x, y + 0.105, z, r - 0.012, 0.01);
            leaves(k, x, y + 0.11, z, h, 1. + ((h >> 6) % 3) as f32 * 0.35);
            if (h >> 9) % 4 == 0 {
                k.b(0xd9a441, x + 0.03, y + 0.3, z, 0.04, 0.04, 0.02);
            }
        }
    }
    // The can and a trowel underneath.
    k.d(0x7f8f8a, 0.36, 0., 0.3, 0.09, 0.2);
    k.rod(0x7f8f8a, [0.42, 0.1, 0.3], [0.56, 0.24, 0.3], 0.012);
    k.rod(PALE, [-0.2, 0.02, 0.3], [0.0, 0.02, 0.36], 0.012);
}

fn easel(k: &mut Kit, tint: u32, v: u32) {
    k.rod(PALE, [-0.36, 0., 0.5], [-0.05, 1.8, 0.2], 0.02);
    k.rod(PALE, [0.36, 0., 0.5], [0.05, 1.8, 0.2], 0.02);
    k.rod(PALE, [0., 0., 0.06], [0., 1.8, 0.2], 0.02);
    k.b(PALE, 0., 0.86, 0.41, 0.7, 0.04, 0.08);
    // The canvas: sky, the sea, the land, and something in the painter's colour.
    let lean = Quat::from_rotation_x(-0.16);
    let mut pane = |c: u32, x: f32, y: f32, w: f32, h: f32, out: f32| {
        let z = 0.41 - (y - 0.88) * 0.165 + out;
        let at = k.p(x, y, z);
        k.soup.boxed(at, Vec3::new(w, h, 0.02) * 0.5 * k.scale, k.rot * lean, rgb(c));
    };
    pane(CREAM, 0., 1.24, 0.74, 0.7, 0.);
    let sky = [0x9fb7c2, 0xd8b98f, 0x7f93a8][(v % 3) as usize];
    pane(sky, 0., 1.4, 0.68, 0.3, 0.012);
    pane(0x3f6f78, 0., 1.17, 0.68, 0.16, 0.012);
    pane(0x6e6a45, -0.1, 1.02, 0.48, 0.14, 0.012);
    pane(tint, 0.14, 1.12, 0.12, 0.16, 0.02);
    pane(shade(tint, 1.2), 0.14, 1.23, 0.16, 0.06, 0.022);
    // The paint box, open on the floor, and a jar of brushes.
    k.b(OAK, 0.3, 0.05, 0.3, 0.3, 0.08, 0.22);
    for (n, c) in [tint, 0xd9a441, 0x2f8a8a, 0xd9573a, CREAM].into_iter().enumerate() {
        k.b(c, 0.19 + n as f32 * 0.055, 0.095, 0.3, 0.04, 0.02, 0.14);
    }
    k.d(0x7f93a8, -0.3, 0., 0.3, 0.05, 0.12);
    for n in 0..3 {
        k.rod(PALE, [-0.3, 0.1, 0.3], [-0.34 + n as f32 * 0.04, 0.3, 0.28], 0.006);
    }
}

fn press(k: &mut Kit, tint: u32, v: u32) {
    k.b(OAK, 0., 0.36, 0.26, 0.95, 0.72, 0.44);
    k.b(WOOD, 0., 0.74, 0.26, 1.0, 0.05, 0.48);
    for x in [-0.16, 0.16] {
        k.b(IRON, x, 0.98, 0.24, 0.05, 0.44, 0.08);
    }
    k.b(IRON, 0., 1.2, 0.24, 0.42, 0.06, 0.1);
    k.d(BRASS, 0., 0.94, 0.24, 0.025, 0.3);
    k.b(IRON, 0., 0.9, 0.24, 0.26, 0.05, 0.2);
    k.b(PAPER, 0., 0.775, 0.26, 0.3, 0.012, 0.24);
    k.rod(IRON, [-0.2, 1.26, 0.24], [0.2, 1.26, 0.24], 0.012);
    k.d(INK, -0.36, 0.765, 0.3, 0.05, 0.07);
    k.b(tint, 0.36, 0.775, 0.3, 0.14, 0.02, 0.1);
    // The day's prints pegged up to dry.
    k.rod(ROPE, [-0.58, 2.05, 0.05], [0.58, 2.0, 0.05], 0.005);
    for n in 0..4u32 {
        let h = mix(v ^ n);
        let x = -0.42 + n as f32 * 0.28;
        k.b(PAPER, x, 1.84, 0.05, 0.2, 0.3, 0.006);
        k.b(if h % 2 == 0 { tint } else { INK }, x, 1.85, 0.056, 0.13, 0.16, 0.004);
        k.b(INK, x, 1.75, 0.056, 0.13, 0.015, 0.004);
    }
}

fn sculpture(k: &mut Kit, tint: u32, v: u32) {
    k.b(0x8f8a80, 0., 0.4, 0.28, 0.4, 0.8, 0.4);
    k.b(0x7a756c, 0., 0.82, 0.28, 0.46, 0.04, 0.46);
    // A standing figure in rough blocks, half found in the stone.
    let stone = shade(tint, 0.9);
    k.b(stone, 0., 0.95, 0.28, 0.26, 0.22, 0.22);
    k.t(stone, 0.02, 1.16, 0.28, 0.2, 0.26, 0.18, 0.18);
    k.t(stone, -0.02, 1.38, 0.28, 0.24, 0.2, 0.16, -0.2);
    k.t(shade(stone, 1.15), 0.03, 1.56, 0.28, 0.13, 0.15, 0.13, 0.3);
    k.t(stone, 0.16, 1.3, 0.28, 0.07, 0.3, 0.08, -0.5);
    // Chips swept to the wall, the mallet and a chisel.
    for n in 0..7u32 {
        let h = mix(v ^ n.wrapping_mul(29));
        k.b(stone, -0.32 + (h % 13) as f32 * 0.05, 0.012, 0.06 + ((h >> 4) % 5) as f32 * 0.02, 0.03, 0.024, 0.03);
    }
    k.rod(PALE, [-0.3, 0.03, 0.3], [-0.3, 0.03, 0.45], 0.014);
    k.b(OAK, -0.3, 0.05, 0.45, 0.12, 0.09, 0.08);
}

fn pots(k: &mut Kit, tint: u32, v: u32) {
    for x in [-0.56, 0.56] {
        k.b(OAK, x, 0.22, 0.2, 0.05, 0.44, 0.36);
    }
    k.b(WOOD, 0., 0.46, 0.2, 1.22, 0.04, 0.38);
    k.b(WOOD, 0., 0.1, 0.2, 1.12, 0.03, 0.34);
    let glaze = [tint, CLAY, 0x8f8a80, 0x4d6a63, 0xc9b08e, shade(tint, 0.65)];
    for n in 0..5u32 {
        let h = mix(v ^ n.wrapping_mul(271));
        let x = -0.44 + n as f32 * 0.22;
        let r = 0.06 + (h % 4) as f32 * 0.012;
        let t = 0.12 + ((h >> 3) % 5) as f32 * 0.05;
        let c = glaze[((h >> 7) % 6) as usize];
        k.d(c, x, 0.48, 0.2, r, t);
        k.d(shade(c, 0.75), x, 0.48 + t, 0.2, r * 0.62, 0.035);
        k.d(c, x, 0.515 + t, 0.2, r * 0.8, 0.012);
    }
    // Bowls nested underneath, and a bag of clay.
    for (x, r) in [(-0.3, 0.12), (0.0, 0.1)] {
        k.d(CLAY, x, 0.115, 0.2, r, 0.07);
        k.d(shade(CLAY, 0.7), x, 0.185, 0.2, r - 0.02, 0.006);
    }
    k.b(0x8f8a80, 0.34, 0.2, 0.2, 0.26, 0.17, 0.22);
}

/// A small carved animal: body, head, ears, tail.
fn critter(k: &mut Kit, c: u32, x: f32, y: f32, z: f32, s: f32) {
    k.b(c, x, y + 0.07 * s, z, 0.16 * s, 0.08 * s, 0.07 * s);
    k.b(c, x + 0.1 * s, y + 0.12 * s, z, 0.08 * s, 0.07 * s, 0.06 * s);
    k.t(c, x - 0.1 * s, y + 0.11 * s, z, 0.1 * s, 0.03 * s, 0.03 * s, -0.6);
    for sx in [-0.05, 0.05] {
        k.b(c, x + sx * s, y + 0.02 * s, z, 0.03 * s, 0.05 * s, 0.05 * s);
    }
    k.b(c, x + 0.11 * s, y + 0.17 * s, z, 0.02 * s, 0.04 * s, 0.05 * s);
}

fn carving(k: &mut Kit, tint: u32, v: u32) {
    k.b(OAK, 0.05, 0.3, 0.26, 0.9, 0.6, 0.4);
    k.b(WOOD, 0.05, 0.62, 0.26, 0.96, 0.05, 0.46);
    // What has been made, in a row; the newest still pale.
    for n in 0..4u32 {
        let h = mix(v ^ n.wrapping_mul(97));
        let c = if n == 3 { PALE } else if h % 3 == 0 { tint } else { 0x8a5a3a };
        critter(k, c, -0.28 + n as f32 * 0.22, 0.645, 0.2, 1. + (h % 3) as f32 * 0.2);
    }
    k.rod(0x9ba39e, [0.3, 0.655, 0.4], [0.42, 0.655, 0.36], 0.008);
    k.rod(OAK, [0.22, 0.655, 0.43], [0.3, 0.655, 0.4], 0.014);
    // The block in hand on a stump, and the shavings round it.
    k.d(0x6b5a45, -0.42, 0., 0.42, 0.16, 0.4);
    k.b(PALE, -0.42, 0.47, 0.42, 0.12, 0.14, 0.1);
    for n in 0..12u32 {
        let h = mix(v ^ n.wrapping_mul(311));
        k.t(
            CREAM,
            -0.6 + (h % 17) as f32 * 0.05,
            0.008,
            0.5 + ((h >> 5) % 5) as f32 * 0.02,
            0.05,
            0.012,
            0.02,
            (h % 7) as f32,
        );
    }
}

fn boots(k: &mut Kit, c: u32, x: f32, z: f32, s: f32) {
    for sx in [-1., 1.] {
        k.b(c, x + sx * 0.09 * s, 0.06 * s, z + 0.03 * s, 0.13 * s, 0.12 * s, 0.32 * s);
        k.b(c, x + sx * 0.09 * s, 0.24 * s, z - 0.05 * s, 0.12 * s, 0.3 * s, 0.15 * s);
        k.b(shade(c, 0.6), x + sx * 0.09 * s, 0.012, z + 0.03 * s, 0.14 * s, 0.024, 0.34 * s);
    }
}

fn pack(k: &mut Kit, tint: u32, _: u32) {
    k.b(tint, -0.1, 0.34, 0.24, 0.46, 0.66, 0.3);
    k.b(shade(tint, 0.7), -0.1, 0.5, 0.4, 0.34, 0.26, 0.05);
    k.b(shade(tint, 0.7), -0.1, 0.69, 0.25, 0.48, 0.06, 0.32);
    for x in [-0.22, 0.02] {
        k.b(0x5a4636, x, 0.36, 0.395, 0.04, 0.6, 0.01);
    }
    // The bedroll strapped on top, a coil of rope, boots and the stick.
    k.rod(0x6e6a45, [-0.36, 0.8, 0.24], [0.16, 0.8, 0.24], 0.09);
    k.rod(0x5a4636, [-0.24, 0.8, 0.24], [-0.22, 0.8, 0.24], 0.1);
    k.rod(0x5a4636, [0.04, 0.8, 0.24], [0.06, 0.8, 0.24], 0.1);
    k.ring(ROPE, 0.32, 1.25, 0.05, 0.13, 0.03);
    k.b(OAK, 0.32, 1.4, 0.04, 0.05, 0.05, 0.08);
    boots(k, 0x4a3b30, 0.33, 0.3, 1.);
    k.rod(PALE, [-0.42, 0., 0.34], [-0.46, 1.5, 0.05], 0.016);
}

fn stick(k: &mut Kit, tint: u32, _: u32) {
    k.b(OAK, 0., 1.82, 0.03, 0.5, 0.07, 0.04);
    for x in [-0.14, 0.14] {
        k.b(BRASS, x, 1.8, 0.08, 0.035, 0.035, 0.1);
    }
    // A broad hat, a scarf and the stick worn pale at the grip.
    k.t(0x967a71, -0.14, 1.72, 0.1, 0.44, 0.03, 0.2, 0.);
    k.b(0x967a71, -0.14, 1.78, 0.1, 0.22, 0.12, 0.14);
    k.b(tint, -0.14, 1.735, 0.105, 0.23, 0.035, 0.15);
    k.b(tint, 0.14, 1.42, 0.08, 0.13, 0.72, 0.03);
    for y in [1.1, 1.14] {
        k.b(CREAM, 0.14, y, 0.085, 0.13, 0.02, 0.03);
    }
    k.rod(0x8a6b3f, [0.28, 0., 0.2], [0.24, 1.25, 0.05], 0.016);
    k.rod(PALE, [0.245, 1.0, 0.085], [0.24, 1.25, 0.05], 0.019);
}

fn pedestal(k: &mut Kit) {
    k.d(OAK, 0., 0., 0.24, 0.16, 0.04);
    k.d(OAK, 0., 0.04, 0.24, 0.04, 0.72);
    k.d(WOOD, 0., 0.76, 0.24, 0.24, 0.04);
}

fn boat(k: &mut Kit, tint: u32, _: u32) {
    pedestal(k);
    for x in [-0.1, 0.1] {
        k.b(OAK, x, 0.83, 0.24, 0.03, 0.06, 0.1);
    }
    // A long narrow hull, high at the bow, as the expedition boats are.
    k.b(tint, 0., 0.9, 0.24, 0.5, 0.08, 0.11);
    k.t(tint, 0.3, 0.93, 0.24, 0.16, 0.07, 0.09, 0.45);
    k.t(tint, -0.29, 0.91, 0.24, 0.12, 0.07, 0.1, -0.3);
    k.b(shade(tint, 0.6), 0., 0.945, 0.24, 0.5, 0.012, 0.12);
    k.b(PALE, -0.04, 1.0, 0.24, 0.2, 0.09, 0.09);
    k.rod(PALE, [0.06, 0.94, 0.24], [0.06, 1.5, 0.24], 0.008);
    k.t(PAPER, 0.17, 1.23, 0.24, 0.2, 0.42, 0.006, -0.12);
    k.rod(IRON, [-0.3, 0.98, 0.24], [-0.44, 0.9, 0.24], 0.006);
}

fn plane(k: &mut Kit, tint: u32, _: u32) {
    pedestal(k);
    k.rod(IRON, [0., 0.8, 0.24], [0., 1.05, 0.24], 0.008);
    // High wing, fat tyres, a little nose up.
    k.t(tint, 0., 1.1, 0.24, 0.5, 0.09, 0.09, 0.12);
    k.t(tint, -0.27, 1.11, 0.24, 0.1, 0.16, 0.02, 0.12);
    k.b(tint, -0.27, 1.07, 0.24, 0.08, 0.015, 0.22);
    k.b(CREAM, 0.06, 1.17, 0.24, 0.16, 0.02, 0.78);
    k.b(0x9fb7c2, 0.1, 1.14, 0.24, 0.1, 0.05, 0.095);
    k.t(INK, 0.27, 1.135, 0.24, 0.012, 0.2, 0.03, 0.12);
    for s in [-1., 1.] {
        k.rod(IRON, [0.08, 1.08, 0.24], [0.1, 0.99, 0.24 + s * 0.09], 0.006);
        k.b(INK, 0.1, 0.99, 0.24 + s * 0.1, 0.07, 0.07, 0.03);
        k.rod(IRON, [0.06, 1.16, 0.24 + s * 0.2], [0.08, 1.07, 0.24 + s * 0.04], 0.005);
    }
}

fn bicycle(k: &mut Kit, tint: u32, _: u32) {
    let z = 0.2;
    for x in [-0.55, 0.55] {
        k.ring(INK, x, 0.36, z, 0.35, 0.022);
        for a in 0..4 {
            let t = a as f32 * FRAC_PI_4 + 0.2;
            k.rod(0x9ba39e, [x - 0.33 * t.cos(), 0.36 - 0.33 * t.sin(), z], [x + 0.33 * t.cos(), 0.36 + 0.33 * t.sin(), z], 0.004);
        }
        k.b(0x9ba39e, x, 0.36, z, 0.05, 0.05, 0.07);
    }
    let (seat, head, crank) = ([-0.2, 0.86, z], [0.38, 0.9, z], [-0.08, 0.36, z]);
    for (a, b) in [(seat, head), (seat, crank), (crank, head), ([-0.55, 0.36, z], seat), ([-0.55, 0.36, z], crank), (head, [0.55, 0.36, z])] {
        k.rod(tint, a, b, 0.018);
    }
    k.rod(0x9ba39e, seat, [-0.22, 0.98, z], 0.012);
    k.b(0x4a3b30, -0.24, 1.0, z, 0.24, 0.05, 0.12);
    k.rod(0x9ba39e, head, [0.36, 1.06, z], 0.012);
    k.rod(0x9ba39e, [0.36, 1.06, z - 0.22], [0.36, 1.06, z + 0.22], 0.012);
    k.rod(IRON, [-0.08, 0.36, z + 0.06], [0.04, 0.24, z + 0.06], 0.012);
    k.b(IRON, 0.07, 0.23, z + 0.1, 0.1, 0.03, 0.06);
    // A carrier on the back with a crate in it.
    k.b(0x9ba39e, -0.62, 0.76, z, 0.36, 0.02, 0.16);
    k.b(WOOD, -0.62, 0.86, z, 0.3, 0.18, 0.2);
}

fn chest(k: &mut Kit, tint: u32, _: u32) {
    k.b(WOOD, 0., 0.2, 0.26, 0.74, 0.4, 0.42);
    k.b(tint, 0., 0.43, 0.26, 0.78, 0.07, 0.46);
    for x in [-0.28, 0.28] {
        k.b(IRON, x, 0.22, 0.26, 0.04, 0.46, 0.44);
    }
    k.b(BRASS, 0., 0.3, 0.48, 0.08, 0.1, 0.02);
    k.b(CREAM, 0.12, 0.49, 0.26, 0.2, 0.05, 0.16);
}

// --------------------------------------------------------------- placing ---

struct Placer<'a> {
    faces: &'a [Face; 4],
    solids: Vec<(Rect, f32)>,
    /// Footprint and the heights taken, for everything placed so far.
    used: Vec<(Rect, f32, f32)>,
    /// The floor the household walks.
    ways: Vec<Rect>,
}

impl Placer<'_> {
    /// The floor a thing covers, in the room's frame.
    fn rect(&self, wall: usize, x: f32, half: f32, depth: f32) -> Rect {
        let f = &self.faces[wall];
        let c = f.at + f.rotation * Vec3::new(x, 0., -(FACE + depth / 2.));
        let size = if wall % 2 == 0 {
            Vec2::new(2. * half, depth)
        } else {
            Vec2::new(depth, 2. * half)
        };
        Rect::from_center_size(c.xz(), size)
    }

    fn free(&self, wall: usize, x: f32, s: &Spec) -> bool {
        let f = &self.faces[wall];
        if !f.built || x.abs() + s.half > f.length / 2. - 0.45 {
            return false;
        }
        // Hung things keep clear of the glass and of the curtains drawn back
        // beside it; an easel or a loom may stand in the light.
        if s.hung
            && f.windows.iter().any(|&(at, w)| (x - at).abs() < s.half + w / 2. + 0.3)
        {
            return false;
        }
        if f.door.is_some_and(|(at, gap)| (x - at).abs() < s.half + gap / 2. + 0.3) {
            return false;
        }
        let rect = self.rect(wall, x, s.half, s.depth);
        let grown = Rect::from_center_size(rect.center(), rect.size() + Vec2::splat(0.16));
        // Something on the wall may show over a bed's head or a chest of
        // drawers, but not from behind a cupboard.
        let over = if s.hung { s.y.0 + 0.45 } else { s.y.0 - 0.12 };
        self.solids
            .iter()
            .all(|(o, top)| grown.intersect(*o).is_empty() || *top < over)
            && self
                .used
                .iter()
                .all(|(o, y0, y1)| grown.intersect(*o).is_empty() || *y1 < s.y.0 || *y0 > s.y.1)
            && (s.hung || self.ways.iter().all(|w| rect.intersect(*w).is_empty()))
    }

    /// A free run of wall for `s`, chosen by `seed` among those there are.
    fn find(&mut self, s: &Spec, seed: u32, walls: &[usize]) -> Option<(usize, f32)> {
        let mut open = Vec::new();
        for &wall in walls {
            let reach = self.faces[wall].length / 2.;
            let mut x = -reach;
            while x <= reach {
                if self.free(wall, x, s) {
                    open.push((wall, x));
                }
                x += 0.25;
            }
        }
        if open.is_empty() {
            return None;
        }
        let (wall, x) = open[(seed as usize) % open.len()];
        self.used.push((self.rect(wall, x, s.half, s.depth), s.y.0, s.y.1));
        Some((wall, x))
    }
}

fn kit<'a>(decor: &'a mut Decor, faces: &[Face; 4], wall: usize, x: f32, hung: bool) -> Kit<'a> {
    let f = &faces[wall];
    let turn = Quat::from_rotation_y(PI);
    if hung {
        Kit {
            soup: &mut decor.walls[wall],
            origin: Vec3::new(x, FLOOR, -FACE),
            rot: turn,
            scale: 1.,
            pivot: 0.,
        }
    } else {
        Kit {
            soup: &mut decor.floor,
            origin: f.at + f.rotation * Vec3::new(x, 0., -(FACE + SKIRT)) + Vec3::Y * FLOOR,
            rot: f.rotation * turn,
            scale: 1.,
            pivot: 0.,
        }
    }
}

/// The people whose things belong in room `j`: those who sleep in it, and
/// in a household's hall those of the household with no bed elsewhere.
pub fn keepers(d: &Content, j: usize) -> Vec<usize> {
    let hall = d.household_room(j) == j;
    d.people
        .iter()
        .enumerate()
        .filter(|(i, p)| {
            p.is_active()
                && p.machine.is_none()
                && match d.bed_location(*i) {
                    Some((room, _)) => room == j,
                    None => hall && d.household_room(p.home) == j,
                }
        })
        .map(|(i, _)| i)
        .collect()
}

const CURTAINS: [u32; 6] = [0x8a4b40, 0x3f6a66, 0xb48a3c, 0x5a6f8c, 0x7a5a78, 0x6f7a4a];
const CARPETS: [u32; 5] = [0x7d4b45, 0x4d6a63, 0x6b5a7a, 0x8a6b3f, 0x44586b];

fn curtains(soup: &mut Soup, f: &Face, cloth: u32) {
    let mut k = Kit { soup, origin: Vec3::new(0., 0., -FACE), rot: Quat::from_rotation_y(PI), scale: 1., pivot: 0. };
    for &(at, w) in &f.windows {
        let x = -at;
        k.rod(BRASS, [x - w / 2. - 0.34, 3.06, 0.07], [x + w / 2. + 0.34, 3.06, 0.07], 0.016);
        for s in [-1., 1.] {
            // Drawn back and tied: full at the top, gathered at the sill.
            let edge = x + s * (w / 2. + 0.1);
            k.b(cloth, edge, 2.62, 0.07, 0.36, 0.86, 0.07);
            k.b(shade(cloth, 0.86), edge + s * 0.04, 1.86, 0.075, 0.26, 0.7, 0.08);
            k.b(cloth, edge + s * 0.02, 1.32, 0.07, 0.3, 0.42, 0.07);
            k.b(CREAM, edge + s * 0.04, 1.56, 0.08, 0.28, 0.05, 0.09);
            k.b(shade(cloth, 0.7), edge, 3.0, 0.075, 0.38, 0.06, 0.08);
        }
    }
}

/// Jars, a plant, a candle end, a shell: whatever gathers on a sill.
fn sills(soup: &mut Soup, f: &Face, seed: u32) {
    let mut k = Kit { soup, origin: Vec3::new(0., 0., -FACE), rot: Quat::from_rotation_y(PI), scale: 1., pivot: 0. };
    let top = 1.195;
    for (n, &(at, w)) in f.windows.iter().enumerate() {
        let h = mix(seed ^ (n as u32).wrapping_mul(2063));
        let count = h % 4;
        for i in 0..count {
            let g = mix(h ^ i.wrapping_mul(389));
            let x = -at + ((g % 9) as f32 / 8. - 0.5) * (w - 0.5);
            let z = 0.13;
            match (g >> 4) % 5 {
                0 => {
                    k.d(0x9fc4bd, x, top, z, 0.05, 0.13);
                    k.d(BRASS, x, top + 0.13, z, 0.04, 0.02);
                }
                1 => {
                    k.d(CLAY, x, top, z, 0.065, 0.1);
                    leaves(&mut k, x, top + 0.1, z, g, 1.1);
                }
                2 => {
                    k.d(BRASS, x, top, z, 0.05, 0.015);
                    k.d(CREAM, x, top + 0.015, z, 0.02, 0.07 + ((g >> 8) % 3) as f32 * 0.03);
                }
                3 => {
                    k.b(0xe3d6c4, x, top + 0.025, z, 0.11, 0.05, 0.08);
                    k.b(0xc9a89a, x + 0.02, top + 0.055, z, 0.05, 0.02, 0.05);
                }
                _ => {
                    k.d(0x6f8f9c, x, top, z, 0.04, 0.2);
                    k.d(0x6f8f9c, x, top + 0.2, z, 0.018, 0.06);
                }
            }
        }
    }
}

fn picture(k: &mut Kit, seed: u32) {
    let h = mix(seed);
    let (w, t) = [(0.5, 0.4), (0.38, 0.5), (0.62, 0.44)][(h % 3) as usize];
    let y = 2.0;
    k.b(if h % 2 == 0 { OAK } else { 0x3a2f28 }, 0., y, 0.02, w + 0.08, t + 0.08, 0.035);
    match (h >> 3) % 3 {
        // The sea under a sky, an island on it.
        0 => {
            k.b(0xb9c7c9, 0., y + t / 4., 0.04, w, t / 2., 0.008);
            k.b(0x3f6f78, 0., y - t / 4., 0.04, w, t / 2., 0.008);
            k.b(0x55604a, w * 0.12, y + 0.03, 0.045, w * 0.4, 0.07, 0.006);
        }
        // A photograph: people in a row, gone a little brown.
        1 => {
            k.b(0xcdbb99, 0., y, 0.04, w, t, 0.008);
            for n in 0..(2 + (h >> 6) % 3) {
                let x = -w * 0.3 + n as f32 * w * 0.2;
                k.b(0x6b5a45, x, y - t * 0.14, 0.045, 0.07, t * 0.36, 0.006);
                k.b(0x6b5a45, x, y + t * 0.12, 0.045, 0.05, 0.05, 0.006);
            }
        }
        // A chart of the coast.
        _ => {
            k.b(PAPER, 0., y, 0.04, w, t, 0.008);
            k.t(0x9fb08f, -0.04, y, 0.045, w * 0.5, t * 0.3, 0.006, 0.4);
            k.t(0x9fb08f, 0.1, y + 0.06, 0.045, w * 0.2, t * 0.2, 0.006, -0.3);
            k.b(0xb23a2e, w * 0.3, y - t * 0.3, 0.046, 0.03, 0.03, 0.006);
        }
    }
}

/// Paint rubbed off at tail height on a corner people turn past.
fn tail_wear(k: &mut Kit, x: f32, z: f32, w: f32, l: f32, seed: u32) {
    let h = mix(seed);
    let y = 0.72 + (h % 5) as f32 * 0.03;
    k.b(0xb49673, x, y, z, w + 0.012, 0.34, l + 0.012);
    k.b(0xc7ad88, x, y + 0.2, z, w + 0.008, 0.12, l + 0.008);
    k.b(0xa5855f, x, y - 0.06, z, w + 0.016, 0.12, l + 0.016);
}

/// Dress room `j` for the people who live in it.
pub(crate) fn furnish(d: &Content, j: usize, faces: &[Face; 4], order: [usize; 4]) -> Decor {
    let mut decor = Decor::default();
    let r = &d.rooms[j];
    let size = Vec2::new(r.width as f32, r.depth as f32);
    let (hx, hz) = (size.x / 2., size.y / 2.);
    let (beds, door_x, hall) = match furniture::kind(d, j) {
        furniture::Kind::Home(beds, door_x) => (beds, door_x, true),
        furniture::Kind::Annex(beds) => (beds, r.door_x as f32, false),
        _ => return decor,
    };
    let seed = mix(0x7a17 ^ (j as u32).wrapping_mul(2654435761));
    let people = keepers(d, j);
    let plan = if hall { furniture::bedroom(size, beds) } else { None };

    let mut placer = Placer {
        faces,
        solids: furniture::home_solids(d, j),
        used: Vec::new(),
        ways: Vec::new(),
    };
    if hall {
        // The walk `sim_core` takes: in at the door, to the middle of the
        // house, through to the aisle at the beds' feet.
        let lane = |a: Vec2, b: Vec2| {
            Rect::from_corners(a.min(b) - Vec2::splat(0.45), a.max(b) + Vec2::splat(0.45))
        };
        let inner = Vec2::new(door_x, hz - 3.);
        placer.ways.push(lane(Vec2::new(door_x, hz), inner));
        placer.ways.push(lane(inner, Vec2::ZERO));
        placer.ways.push(lane(Vec2::ZERO, Vec2::new(0., -0.45)));
        for b in beds {
            placer.ways.push(lane(Vec2::new(0., -0.45), Vec2::new(b[0] as f32, -0.45)));
        }
    }

    // ---- the floor: carpet in the bedroom, a mat inside the door.
    {
        let mut k = Kit { soup: &mut decor.floor, origin: Vec3::Y * FLOOR, rot: Quat::IDENTITY, scale: 1., pivot: 0. };
        let field = CARPETS[(seed % 5) as usize];
        let band = 0xc2ab84;
        let carpet = if let Some(plan) = &plan {
            let right = plan.side.map_or(hx - 0.5, |s| s - 0.18);
            Some(Rect::new(-hx + 0.5, -hz + 0.5, right, plan.front - 0.22))
        } else if !hall && !beds.is_empty() {
            Some(Rect::new(-hx + 0.6, -hz + 0.6, hx - 0.6, hz - 0.9))
        } else {
            None
        };
        if let Some(c) = carpet.filter(|c| c.width() > 1.5 && c.height() > 1.5) {
            let (m, s) = (c.center(), c.size());
            k.b(band, m.x, 0.004, m.y, s.x, 0.008, s.y);
            k.b(field, m.x, 0.007, m.y, s.x - 0.3, 0.01, s.y - 0.3);
            k.b(shade(field, 1.25), m.x, 0.009, m.y, s.x - 0.9, 0.01, s.y - 0.9);
            k.b(field, m.x, 0.011, m.y, s.x - 1.1, 0.01, s.y - 1.1);
        }
        if hall && r.door_x.abs() < hx as f64 {
            k.b(0x6b5a45, door_x, 0.006, hz - 0.95, 1.7, 0.012, 0.95);
            k.b(0x9a8056, door_x, 0.012, hz - 0.95, 1.5, 0.014, 0.75);
        }
        // A blanket folded at the foot of each sleeper's bed, in their colour.
        for &i in &people {
            if let Some((room, slot)) = d.bed_location(i)
                && room == j
                && let Some(b) = beds.get(slot)
            {
                let (bx, bz) = (b[0] as f32, b[1] as f32 + furniture::BED_FOOT - 0.42);
                k.b(tint(i), bx, 0.83, bz, 1.3, 0.09, 0.5);
                k.b(shade(tint(i), 0.7), bx, 0.835, bz + 0.12, 1.31, 0.092, 0.07);
                k.b(CREAM, bx, 0.835, bz - 0.14, 1.31, 0.092, 0.04);
            }
        }
        // The posts of the bedroom doorway, and the end of its partition.
        if let Some(plan) = &plan {
            let post = furniture::BEDROOM_DOOR / 2. + 0.07;
            for (n, s) in [-1., 1.].into_iter().enumerate() {
                tail_wear(&mut k, s * post, plan.front, 0.14, 0.08, seed ^ n as u32);
            }
        }
    }

    // ---- by the door: a coat and a pair of boots for each of the household.
    if hall && faces[0].built {
        let rail = if furniture::cottage(size) { door_x - 2.65 } else { door_x + 2.65 };
        placer.used.push((placer.rect(0, rail, 1.25, 0.6), 0., 2.3));
        let n = people.len().min(5);
        for (slot, &i) in people.iter().take(5).enumerate() {
            let p = &d.people[i];
            let small = if p.age < 13 { 0.68 } else if p.stature == "short" { 0.9 } else { 1. };
            let off = (slot as f32 - (n as f32 - 1.) / 2.) * 0.44;
            let c = tint(i);
            let mut k = kit(&mut decor, faces, 0, rail, true);
            // Hung by its hood from the rail's peg.
            let top = 1.72;
            k.b(c, -off, top - 0.42 * small, 0.1, 0.36 * small, 0.78 * small, 0.13);
            k.b(shade(c, 0.82), -off, top - 0.06, 0.11, 0.26 * small, 0.2 * small, 0.15);
            for s in [-1., 1.] {
                k.t(c, -off + s * 0.2 * small, top - 0.4 * small, 0.09, 0.1 * small, 0.6 * small, 0.1, s * 0.12);
            }
            k.b(shade(c, 0.7), -off, top - 0.8 * small, 0.1, 0.37 * small, 0.05, 0.135);
            let mut k = kit(&mut decor, faces, 0, rail, false);
            let leather = [0x4a3b30, 0x2f2c2a, 0x5e5236][(mix(i as u32) % 3) as usize];
            boots(&mut k, leather, -off, 0.2, small);
        }
        // The paint is gone off the jambs where tails brush going in and out.
        if let Some((at, gap)) = faces[0].door {
            let mut k = Kit { soup: &mut decor.walls[0], origin: Vec3::new(0., FLOOR, -FACE), rot: Quat::from_rotation_y(PI), scale: 1., pivot: 0. };
            for (n, s) in [-1., 1.].into_iter().enumerate() {
                let x = -(at + s * (gap / 2. + 0.16));
                let y = 0.7 + (mix(seed ^ (n as u32 + 9)) % 4) as f32 * 0.04;
                k.b(0xb9a583, x, y, 0.004, 0.26, 0.4, 0.012);
                k.b(0xa48d6b, x - s * 0.05, y - 0.04, 0.006, 0.14, 0.24, 0.014);
            }
        }
    }

    // ---- each resident's own thing, the widest first while there is wall.
    let mut wanted: Vec<(usize, Spec)> = people
        .iter()
        .map(|&i| (i, thing_for(d.people[i].likes.as_str(), 1.)))
        .collect();
    wanted.sort_by(|a, b| (b.1.half * b.1.depth).total_cmp(&(a.1.half * a.1.depth)));
    for (i, _) in wanted {
        let v = mix(seed ^ (i as u32).wrapping_mul(40503));
        // The two walls the usual view leaves standing first, then the two
        // it cuts away; full size first, then smaller.
        let found = GROWN.into_iter().find_map(|grown| {
            let spec = thing_for(d.people[i].likes.as_str(), grown);
            placer
                .find(&spec, v, &order[..2])
                .or_else(|| placer.find(&spec, v, &order[2..]))
                .map(|at| (spec, grown, at))
        });
        let Some((spec, grown, (wall, x))) = found else { continue };
        let mut k = kit(&mut decor, faces, wall, x, spec.hung);
        k.scale = grown;
        k.pivot = if spec.hung { (spec.y.0 + spec.y.1) / 2. } else { 0. };
        (spec.make)(&mut k, tint(i), v);
        let f = &faces[wall];
        let mid = (spec.y.0 + spec.y.1) / 2.;
        let at = f.at
            + f.rotation * Vec3::new(x, 0., -(FACE + spec.depth / 2.))
            + Vec3::Y * (FLOOR + if spec.hung { mid } else { spec.y.1 * 0.6 });
        let p = &d.people[i];
        decor.things.push(Thing {
            at,
            owner: i,
            what: spec.name,
            label: format!("{}’s {} · likes {}", p.name, spec.name, p.likes),
        });
    }

    // ---- then the house's own: curtains, sills, and pictures on what is left.
    let cloth = CURTAINS[((seed >> 8) % 6) as usize];
    for (wall, f) in faces.iter().enumerate() {
        if !f.built {
            continue;
        }
        curtains(&mut decor.walls[wall], f, cloth);
        sills(&mut decor.walls[wall], f, seed ^ wall as u32);
    }
    let frame = hung("picture", 0.42, (1.6, 2.4), |_, _, _| {});
    let pictures = if hall { 2 + (seed >> 12) % 3 } else { 1 + (seed >> 12) % 2 };
    for n in 0..pictures {
        let v = mix(seed ^ (n + 77).wrapping_mul(6007));
        if let Some((wall, x)) = placer.find(&frame, v, &order) {
            let mut k = kit(&mut decor, faces, wall, x, true);
            picture(&mut k, v);
        }
    }
    decor
}

/// Whose it is, for the thing under the pointer in an open room.
pub fn labels(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    view: Res<crate::View>,
    kept: Res<Kept>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::scene::MainCam>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    if view.atlas || view.rover.active || ctx.is_pointer_over_area() {
        return Ok(());
    }
    let Some(pointer) = ctx.input(|i| i.pointer.hover_pos()) else {
        return Ok(());
    };
    let d = &feed.data;
    let Some(open) = crate::room_cutaway::framed_room(d, &view, &feed.view.poses) else {
        return Ok(());
    };
    let (cam, transform) = *camera;
    let near = kept
        .0
        .iter()
        .filter(|(room, _)| crate::roof_cutaway::same_building(d, Some(open), *room))
        .filter_map(|(_, thing)| {
            let p = cam.world_to_viewport(transform, thing.at).ok()?;
            let gap = egui::pos2(p.x, p.y).distance(pointer);
            // About half a metre of screen round the thing.
            let reach = cam
                .world_to_viewport(transform, thing.at + Vec3::Y * 0.55)
                .ok()
                .map_or(24., |q| (q - p).length().clamp(18., 90.));
            (gap < reach).then_some((gap, thing))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, thing)) = near {
        egui::Tooltip::always_open(
            ctx.clone(),
            egui::LayerId::background(),
            egui::Id::new(("kept", thing.owner)),
            egui::PopupAnchor::Pointer,
        )
        .show(|ui| {
            ui.label(egui::RichText::new(&thing.label).color(crate::theme::PARCHMENT));
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces(d: &Content, j: usize) -> [Face; 4] {
        crate::interior::faces(d, j)
    }

    /// Every pastime written into a resident has a thing of its own, so no
    /// one's corner of the house is the fallback chest.
    #[test]
    fn every_authored_pastime_has_its_own_thing() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        for p in d.people.iter().filter(|p| p.machine.is_none()) {
            assert_ne!(
                thing_for(&p.likes, 1.).name,
                "keepsake chest",
                "{} likes {}, which leaves nothing in the house",
                p.name,
                p.likes
            );
        }
    }

    /// Nearly everyone's thing finds wall in their own home, and nothing
    /// placed stands in furniture, in a window or in the household's way.
    #[test]
    fn a_household_s_things_fit_in_its_home() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        let (mut housed, mut shown) = (0, 0);
        for j in 0..d.rooms.len() {
            if !matches!(
                furniture::kind(d, j),
                furniture::Kind::Home(..) | furniture::Kind::Annex(..)
            ) {
                continue;
            }
            let faces = faces(d, j);
            let decor = furnish(d, j, &faces, [2, 1, 3, 0]);
            let people = keepers(d, j);
            housed += people.len();
            shown += decor.things.len();
            let r = &d.rooms[j];
            let inside = Rect::from_center_size(
                Vec2::ZERO,
                Vec2::new(r.width as f32, r.depth as f32) - Vec2::splat(0.3),
            );
            for t in &decor.things {
                assert!(people.contains(&t.owner), "{}: {}", r.key, t.label);
                assert!(inside.contains(t.at.xz()), "{}: {} at {}", r.key, t.label, t.at);
                for (o, top) in furniture::home_solids(d, j) {
                    assert!(
                        !o.contains(t.at.xz()) || top < t.at.y - FLOOR,
                        "{}: {} stands in furniture at {o:?}",
                        r.key,
                        t.label
                    );
                }
            }
        }
        assert!(housed > 60, "{housed} residents with a home");
        assert!(shown * 10 >= housed * 9, "{shown} of {housed} residents' things found wall");
    }
}
