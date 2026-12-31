// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Boats (`tango_core::boats`): the hull, as far as it has been painted, its oars,
//! and what stands round it while it is being worked on. A board nailed over one of
//! its holes is a loose thing like any other, and draws itself.

use crate::rest::Settle;
use crate::village::{Bag, Kit};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;
use tango_core::boats::{BEAM, BEARERS, Boat, COATS, HOLES, LONG, PINS, RISE, SEAT, SIDES, SOLE, oars};
use tango_core::people::{Act, BRUSH};

/// The bottom of it: what three summers have left, board by board, and red lead.
const WORN: [u32; 3] = [0x93786a, 0x857b70, 0x9d7f70];
const FRESH: u32 = 0x9e3525;
const GREEN: [u32; 2] = [0x2f6b55, 0x2a604d];
const BAND: u32 = 0xdca63f;
const INSIDE: u32 = 0xb9c3b8;
const OAK: u32 = 0xa87b4b;
const FLOOR: u32 = 0x9c8a6d;
const RIBS: u32 = 0x7b6144;
const IRON: u32 = 0x3b3d3f;

/// How far each hole goes either way from its middle, less than a board does, m.
const GAPE: Vec2 = Vec2::new(0.11, 0.55);
/// Where one go with the brush stops and the next begins, from bow to stern.
const GOES: [f32; COATS / 2 + 1] = [-LONG, -0.525, 0.725, LONG];
/// How finely the wet edge of the paint is drawn.
const DABS: usize = 8;

/// Which boat this is a piece of.
#[derive(Component, Clone, Copy)]
struct Piece(usize, Of);

#[derive(Clone, Copy, PartialEq)]
enum Of {
    Hull,
    Oar(usize),
    /// What it is propped up on.
    Bearer(usize),
    Pot,
    Brush,
}

/// The two halves of a bottom, painted and not, and how many dabs that was drawn at.
#[derive(Component)]
struct Bottom {
    boat: usize,
    drawn: Option<usize>,
    of: Option<usize>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup.after(crate::scene::setup)).add_systems(Update, (recoat, draw).in_set(crate::Stage::Surroundings));
}

/// Flat pieces that share a paint.
#[derive(Default)]
struct Sheet {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    idx: Vec<u32>,
}

impl Sheet {
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        let n = (c - a).cross(d - b).normalize_or(Vec3::Y).to_array();
        let k = self.pos.len() as u32;
        self.pos.extend([a, b, c, d].map(|p| p.to_array()));
        self.nor.extend([n; 4]);
        self.idx.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }

    fn mesh(self) -> Mesh {
        let uv = vec![[0.0f32; 2]; self.pos.len()];
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// The lines of it at so far along: `z` runs from the bow, at -[`LONG`], to the stern.
#[derive(Clone, Copy)]
struct Frame {
    z: f32,
    /// How far the keel comes up, and where the bottom ends, from the middle.
    keel: f32,
    chine: f32,
    rail: Vec2,
    /// The stem leans out over the water.
    rake: f32,
}

impl Frame {
    fn at(z: f32) -> Frame {
        let u = ((z + LONG) / (2.0 * LONG)).clamp(0.0, 1.0);
        let full = |most: f32, bow: f32, pow: f32, stern: f32| {
            let (ahead, behind) = ((1.0 - u / bow).max(0.0), ((u - bow) / (1.0 - bow)).max(0.0));
            most * (1.0 - ahead.powf(pow)) * (1.0 - stern * behind * behind)
        };
        let (fore, aft) = (((-z - 1.0) / 1.1).max(0.0), ((z - 1.5) / 0.6).max(0.0));
        Frame {
            z,
            keel: 0.17 * fore * fore + 0.05 * aft * aft,
            chine: full(0.62, 0.65, 1.7, 0.26),
            rail: Vec2::new(full(BEAM, 0.6, 2.2, 0.28), SIDES + 0.13 * fore * fore + 0.05 * aft * aft),
            rake: 0.2 * (1.0 - u).powi(8),
        }
    }

    /// On the bottom, this far out from the keel.
    fn under(&self, x: f32) -> Vec3 {
        let x = x.clamp(-self.chine, self.chine);
        Vec3::new(x, self.keel + x.abs() * RISE, self.z + self.rake)
    }

    /// Up the side: 0 where it meets the bottom, 1 at the rail.
    fn side(&self, side: f32, up: f32) -> Vec3 {
        let low = self.under(side * self.chine);
        // It has some belly to it.
        let belly = 0.05 * (up * (1.0 - up) * 4.0) * (self.chine / 0.62);
        low.lerp(Vec3::new(side * self.rail.x, self.rail.y, self.z), up) + Vec3::X * side * belly
    }

    /// Where the side of it is at this height.
    fn level(&self, y: f32) -> Vec3 {
        let low = self.under(self.chine).y;
        self.side(1.0, ((y - low) / (self.rail.y - low)).clamp(0.0, 1.0))
    }
}

fn frames(n: usize) -> impl Iterator<Item = (Frame, Frame)> {
    let z = move |k: usize| -LONG + 2.0 * LONG * k as f32 / n as f32;
    (0..n).map(move |k| (Frame::at(z(k)), Frame::at(z(k + 1))))
}

/// How many dabs of paint are on it.
fn dabs(paint: f32) -> usize {
    (paint * (COATS * DABS) as f32).round() as usize
}

/// The part of the bottom made of the boards `of`, painted for so many dabs and bare after that.
fn bottom(done: usize, of: Option<usize>) -> Mesh {
    let mut sheet = Sheet::default();
    for (n, side) in [1.0, -1.0].into_iter().enumerate() {
        for (go, ends) in GOES.windows(2).enumerate() {
            for dab in 0..DABS {
                let painted = (n * COATS / 2 + go) * DABS + dab < done;
                let z = |k: usize| ends[0] + (ends[1] - ends[0]) * k as f32 / DABS as f32;
                let edges = [0.0, HOLES[0].x - GAPE.x, HOLES[0].x + GAPE.x, 0.62];
                for (board, w) in edges.windows(2).enumerate() {
                    let wanted = if painted { of.is_none() } else { of == Some((board + n) % WORN.len()) };
                    if !wanted {
                        continue;
                    }
                    for (a, b) in whole(side, board == 1, z(dab), z(dab + 1)) {
                        let (a, b) = (Frame::at(a), Frame::at(b));
                        sheet.quad(a.under(side * w[0]), a.under(side * w[1]), b.under(side * w[1]), b.under(side * w[0]));
                    }
                }
            }
        }
    }
    // An empty mesh is not one the engine will take.
    if sheet.pos.is_empty() {
        sheet.quad(Vec3::Y * 0.1, Vec3::Y * 0.1, Vec3::Y * 0.1, Vec3::Y * 0.1);
    }
    sheet.mesh()
}

/// What there is of a board between here and there: `holed` ones have gaps in them.
fn whole(side: f32, holed: bool, from: f32, to: f32) -> Vec<(f32, f32)> {
    let mut left = vec![(from, to)];
    for h in HOLES.iter().filter(|h| holed && h.x.signum() == side) {
        let (a, b) = (h.y - GAPE.y, h.y + GAPE.y);
        left = left.into_iter().flat_map(|(from, to)| [(from, to.min(a)), (from.max(b), to)]).filter(|s| s.1 - s.0 > 1e-4).collect();
    }
    left
}

/// A stick of this size from one point to another.
fn stick(a: Vec3, b: Vec3, wide: f32, tall: f32) -> (Vec3, Transform) {
    let way = (b - a).normalize_or(Vec3::Z);
    let up = if way.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
    (Vec3::new(wide, tall, a.distance(b)), Transform::from_translation((a + b) * 0.5).looking_to(way, up))
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut kit: ResMut<Kit>) {
    let mut paint = |hex: u32| kit.flat(&mut materials, hex);
    let green = GREEN.map(&mut paint);
    let worn = WORN.map(&mut paint);
    let [band, inside, oak, floor, ribs, iron, fresh, tin, bristle] = [BAND, INSIDE, OAK, FLOOR, RIBS, IRON, FRESH, 0x9aa0a2, 0x3a2c22].map(paint);
    for k in 0..play.game.boats.all.len() {
        let root = commands.spawn((Piece(k, Of::Hull), Transform::IDENTITY, Visibility::Visible)).id();
        for of in [None, Some(0), Some(1), Some(2)] {
            let paint = of.map_or(&fresh, |n: usize| &worn[n]);
            commands.spawn((Bottom { boat: k, drawn: None, of }, Mesh3d(meshes.add(bottom(0, of))), MeshMaterial3d(paint.clone()), Transform::IDENTITY, ChildOf(root)));
        }
        let mut bag = Bag::default();
        hull(&mut bag, &green, [&band, &inside, &oak, &floor, &ribs, &iron]);
        bag.spawn(&mut commands, &mut meshes, root);

        for n in 0..2 {
            let mut bag = Bag::default();
            bag.round(&oak, 0.021, 2.05, Transform::from_xyz(0.0, 1.025, 0.0));
            bag.round(&ribs, 0.026, 0.16, Transform::from_xyz(0.0, 0.74, 0.0));
            // Wider towards the end of it, with a dipped tip.
            for (long, wide, up) in [(0.16, 0.075, 2.08), (0.3, 0.125, 2.27)] {
                bag.block(&oak, Vec3::new(wide, long, 0.018), Vec3::Y * up);
            }
            bag.block(&band, Vec3::new(0.128, 0.1, 0.021), Vec3::Y * 2.4);
            let root = commands.spawn((Piece(k, Of::Oar(n)), Transform::IDENTITY, Visibility::Visible)).id();
            bag.spawn(&mut commands, &mut meshes, root);

            let mut bag = Bag::default();
            bag.block(&ribs, Vec3::new(1.95, 0.09, 0.12), Vec3::Y * (BEARERS - 0.045));
            for side in [-1.0, 1.0] {
                bag.block(&floor, Vec3::new(0.3, BEARERS - 0.09, 0.2), Vec3::new(side * 0.72, (BEARERS - 0.09) * 0.5, 0.0));
            }
            let root = commands.spawn((Piece(k, Of::Bearer(n)), Transform::IDENTITY, Visibility::Visible)).id();
            bag.spawn(&mut commands, &mut meshes, root);
        }

        let mut bag = Bag::default();
        bag.round(&tin, 0.085, 0.17, Transform::from_xyz(0.0, 0.085, 0.0));
        bag.round(&fresh, 0.078, 0.01, Transform::from_xyz(0.0, 0.17, 0.0));
        bag.round(&fresh, 0.0865, 0.035, Transform::from_xyz(0.0, 0.15, 0.0));
        let root = commands.spawn((Piece(k, Of::Pot), Transform::IDENTITY, Visibility::Hidden)).id();
        bag.spawn(&mut commands, &mut meshes, root);

        // Its tip is where it paints.
        let mut bag = Bag::default();
        bag.block(&fresh, Vec3::new(0.075, 0.03, 0.02), Vec3::Y * 0.015);
        bag.block(&bristle, Vec3::new(0.075, 0.035, 0.022), Vec3::Y * 0.045);
        bag.block(&tin, Vec3::new(0.08, 0.03, 0.026), Vec3::Y * 0.075);
        bag.round(&oak, 0.014, 0.24, Transform::from_xyz(0.0, 0.2, 0.0));
        let root = commands.spawn((Piece(k, Of::Brush), Transform::IDENTITY, Visibility::Hidden)).id();
        bag.spawn(&mut commands, &mut meshes, root);
    }
}

/// All of it but the bottom, which changes.
fn hull(bag: &mut Bag, green: &[Handle<StandardMaterial>; 2], [band, inside, oak, floor, ribs, iron]: [&Handle<StandardMaterial>; 6]) {
    let flat = Transform::IDENTITY;
    // Three boards up each side, each lapped over the one below.
    for (n, (low, high)) in [(0.0, 0.42), (0.38, 0.8), (0.76, 1.0)].into_iter().enumerate() {
        let (mut out, mut within) = (Sheet::default(), Sheet::default());
        for (a, b) in frames(26) {
            for side in [-1.0f32, 1.0] {
                let lap = |f: &Frame, up: f32, by: f32| f.side(side, up) + Vec3::X * side * by * (f.chine / 0.1).min(1.0);
                let [c, d, e, f] = [lap(&a, low, 0.022), lap(&b, low, 0.022), lap(&b, high, 0.004), lap(&a, high, 0.004)];
                out.quad(c, d, e, f);
                // The edge of it, that the light catches.
                out.quad(c, d, lap(&b, low, 0.0), lap(&a, low, 0.0));
                within.quad(lap(&a, low, -0.012), lap(&b, low, -0.012), lap(&b, high, -0.012), lap(&a, high, -0.012));
            }
        }
        bag.add(if n == 2 { band } else { &green[n] }, out.mesh(), flat);
        bag.add(inside, within.mesh(), flat);
    }
    let (mut boards, mut under) = (Sheet::default(), Sheet::default());
    for (a, b) in frames(26) {
        // Up to where the stem is at this height, and no further.
        let (from, to) = (a.level(SOLE), b.level(SOLE));
        let (wa, wb) = ((from.x - 0.015).max(0.0), (to.x - 0.015).max(0.0));
        let across = |y: f32, from: f32| [Vec3::new(-wa, y, from), Vec3::new(wa, y, from), Vec3::new(wb, y, to.z), Vec3::new(-wb, y, to.z)];
        let ([a, b, c, d], [e, f, g, h]) = (across(SOLE, from.z + 0.02), across(SOLE - 0.008, from.z));
        boards.quad(a, b, c, d);
        under.quad(e, f, g, h);
    }
    bag.add(floor, boards.mesh(), flat);
    // What shows between them is dark, and not the sea.
    bag.add(ribs, under.mesh(), flat);

    let stern = Frame::at(LONG);
    let mut end = Sheet::default();
    // It covers the ends of the planks, and inside it stops short of them.
    for (z, over) in [(LONG + 0.014, 0.026), (LONG, 0.026), (LONG - 0.03, -0.014)] {
        let edge = |s: f32, up: f32| stern.side(s, up).with_z(z) + Vec3::X * s * over;
        end.quad(edge(-1.0, 0.0), Vec3::new(0.0, stern.keel, z), edge(1.0, 0.0), edge(1.0, 0.0).lerp(edge(-1.0, 0.0), 0.5));
        for k in 0..8 {
            let (low, high) = (k as f32 / 8.0, (k + 1) as f32 / 8.0);
            end.quad(edge(-1.0, low), edge(1.0, low), edge(1.0, high), edge(-1.0, high));
            for s in [-1.0, 1.0].into_iter().filter(|_| z > LONG) {
                let back = Vec3::Z * (z - LONG);
                end.quad(edge(s, low), edge(s, low) - back, edge(s, high) - back, edge(s, high));
            }
        }
    }
    bag.add(oak, end.mesh(), flat);

    let put = |bag: &mut Bag, paint: &Handle<StandardMaterial>, a: Vec3, b: Vec3, wide: f32, tall: f32| {
        let (size, at) = stick(a, b, wide, tall);
        bag.turned(paint, size, at);
    };
    for (a, b) in frames(20) {
        for side in [-1.0, 1.0] {
            put(bag, oak, a.side(side, 1.0), b.side(side, 1.0) + (b.side(side, 1.0) - a.side(side, 1.0)) * 0.03, 0.055, 0.035);
        }
        // The keel, all the way along and up the front.
        put(bag, oak, a.under(0.0), b.under(0.0), 0.05, 0.05);
    }
    let bow = Frame::at(-LONG);
    put(bag, oak, bow.under(0.0), Vec3::new(0.0, bow.rail.y + 0.07, -LONG - 0.01), 0.055, 0.06);
    put(bag, oak, stern.side(-1.0, 1.0), stern.side(1.0, 1.0), 0.05, 0.04);
    let nose = Frame::at(-LONG + 0.2);
    bag.block(oak, Vec3::new(nose.rail.x * 1.1, 0.03, 0.16), Vec3::new(0.0, nose.rail.y - 0.01, -LONG + 0.17));

    for k in 0..9 {
        let f = Frame::at(-1.5 + 0.4 * k as f32);
        for side in [-1.0, 1.0] {
            let up = Vec3::Y * 0.022;
            put(bag, ribs, f.under(0.0) + up, f.under(side * f.chine) + up, 0.05, 0.035);
            put(bag, inside, f.side(side, 0.02) - Vec3::X * side * 0.024, f.side(side, 0.5) - Vec3::X * side * 0.024, 0.035, 0.03);
            put(bag, inside, f.side(side, 0.5) - Vec3::X * side * 0.024, f.side(side, 0.97) - Vec3::X * side * 0.024, 0.035, 0.03);
        }
    }
    // Three seats, and what the oars turn in.
    for (z, deep) in [(-0.28, 0.24), (-1.25, 0.22), (1.42, 0.26)] {
        // As long as there is room for at its narrow end.
        let wide = Frame::at(z - deep * 0.5).level(SEAT - 0.035).x - 0.02;
        bag.block(oak, Vec3::new(wide * 2.0, 0.035, deep), Vec3::new(0.0, SEAT - 0.0175, z));
    }
    for side in [-1.0, 1.0] {
        let at = Vec3::new(side * (BEAM - 0.005), SIDES, 0.2);
        let block = PINS - 0.08;
        bag.block(oak, Vec3::new(0.06, block, 0.2), at + Vec3::Y * block * 0.5);
        for z in [-0.032, 0.032] {
            bag.round(iron, 0.009, 0.1, Transform::from_translation(at + Vec3::new(side * 0.02, PINS, z)));
        }
    }
}

/// Another dab of paint on it.
fn recoat(play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut bottoms: Query<(&mut Bottom, &Mesh3d)>) {
    for (mut b, mesh) in &mut bottoms {
        let now = play.game.boats.all.get(b.boat).map(|boat| dabs(boat.paint));
        if now != b.drawn
            && let Some(done) = now
        {
            b.drawn = now;
            let _ = meshes.insert(&mesh.0, bottom(done, b.of));
        }
    }
}

/// How far over it has been turned: 0 upside down, 1 right side up.
fn righted(b: &Boat) -> f32 {
    if b.upright { 1.0 } else { (1.0 - b.roll / std::f32::consts::PI).clamp(0.0, 1.0) }
}

fn draw(play: Res<crate::Play>, mut pieces: Query<(&Piece, &mut Transform, &mut Visibility)>) {
    let game = &play.game;
    for (&Piece(k, of), mut at, mut seen) in &mut pieces {
        let Some(b) = game.boats.all.get(k) else { continue };
        let hull = Transform::from_translation(game.shown(b.pos, b.vel())).with_rotation(b.rot());
        let pad = tango_core::island::slip::BERTHS[b.berth].pad;
        let ground = |p: Vec2| p.extend(game.world.height(p.x, p.y)).xzy();
        let painter = b.shift.map(|s| &game.people[s.who]).filter(|p| p.act() == Some(Act::Paint));
        let to = match of {
            Of::Hull => Some(hull),
            Of::Oar(n) => {
                let (handle, blade) = oars(b.stroke, b.oars)[n];
                let way = (blade - handle).normalize_or(Vec3::Y);
                // Flat in the boat, and on edge in the water.
                let broad = Vec3::Y.reject_from_normalized(way).normalize_or(Vec3::X);
                let turn = Quat::from_mat3(&Mat3::from_cols(broad, way, broad.cross(way))) * Quat::from_rotation_y(FRAC_PI_2 * (1.0 - b.oars));
                Some(hull * Transform::from_translation(handle).with_rotation(turn))
            }
            Of::Bearer(n) => {
                // Out from under it, and laid by.
                let aside = Vec2::new(1.75 + 0.3 * n as f32, 0.2);
                let under = Vec2::new(0.0, if n == 0 { -1.1 } else { 1.1 });
                let e = righted(b);
                let turn = Quat::from_rotation_y(FRAC_PI_2 * e);
                Some(Transform::from_translation(ground(pad + under.lerp(aside, e))).with_rotation(turn))
            }
            Of::Pot => (!b.upright && b.paint < 1.0 && (painter.is_some() || b.paint > 0.0)).then(|| {
                let go = ((b.paint * COATS as f32) as usize).min(COATS - 1);
                let side = if go < COATS / 2 { 1.0 } else { -1.0 };
                let along = (GOES[go % (COATS / 2)] + GOES[go % (COATS / 2) + 1]) * 0.5;
                Transform::from_translation(ground(b.at(Vec3::new(side * 1.12, 0.0, along + 0.55)).xz()))
            }),
            Of::Brush => painter.and_then(|p| Some((p, p.reach?))).map(|(p, hand)| {
                let tip = hand + p.forward() * BRUSH.x - Vec3::Y * BRUSH.y;
                Transform::from_translation(tip).with_rotation(Quat::from_rotation_arc(Vec3::Y, (hand - tip).normalize_or(Vec3::Y)))
            }),
        };
        seen.set_if_neq(if to.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some(to) = to {
            at.settle(to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(mesh: &Mesh) -> f32 {
        mesh.triangles().unwrap().map(|t| (t.vertices[1] - t.vertices[0]).cross(t.vertices[2] - t.vertices[0]).length() * 0.5).sum()
    }

    #[test]
    fn paint_covers_all_of_the_bottom_that_is_left() {
        let bare = |done: usize| (0..WORN.len()).map(|n| area(&bottom(done, Some(n)))).sum::<f32>();
        let all = bare(0);
        assert!(area(&bottom(0, None)) < 1e-4 && all > 2.0, "{all}");
        for done in [7, 24, COATS * DABS] {
            assert!((area(&bottom(done, None)) + bare(done) - all).abs() < 1e-2);
        }
        assert!(bare(COATS * DABS) < 1e-4);
        // Whoever turned it over would see daylight where the boards are gone.
        assert_eq!(whole(1.0, true, -LONG, LONG).len(), 3);
        assert_eq!(whole(-1.0, true, -LONG, LONG).len(), 2);
        assert_eq!(whole(1.0, false, -LONG, LONG), [(-LONG, LONG)]);
    }

    #[test]
    fn the_sea_stays_out_and_the_board_lies_on_the_bottom() {
        for (f, _) in frames(40) {
            assert!(f.under(0.0).y < SOLE && f.rail.y >= SIDES);
        }
        for h in HOLES {
            let bottom = Frame::at(h.y).under(h.x);
            assert!((bottom.y - h.x.abs() * RISE).abs() < 1e-3, "{bottom}");
        }
    }
}
