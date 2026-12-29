// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A house, built the way `tango_core::homes` says it is and stood on the
//! ground `world::plots` has dug for it: skirt, walls, roof, whatever looks
//! out of the roof, and the landing and steps up to the door.

use super::shape::{Bag, Shape, Wall, casement, edging, pierced, roof, shell, window};
use super::{BARE, CONCRETE, IRON, Kit, NightLight, Skin, TIMBER};
use bevy::prelude::*;
use tango_core::homes::{EAVES, Home, Roof, Skirt, Walls};
use tango_core::people::{Resident, taproom};
use tango_core::people::rooms::{self, TALL};
use tango_core::world::plots::{LANDING, Plot, STEPS};
use tango_core::world::{Obstacle, World};

const DOORS: [u32; 5] = [0xe9e4d6, 0x243b53, 0xa63b30, 0x2c5a48, 0xdba628];
/// How far each sort of cladding runs before it repeats, along and down, m.
const LAID: Vec2 = Vec2::new(2.56, 1.28);
const UPRIGHT: Vec2 = Vec2::new(1.28, 2.56);
const STONES: Vec2 = Vec2::splat(1.7);

type Paint = Handle<StandardMaterial>;

/// Everything needed to put paint on something.
pub(super) struct Shop<'a, 'w, 's> {
    pub commands: &'a mut Commands<'w, 's>,
    pub meshes: &'a mut Assets<Mesh>,
    pub materials: &'a mut Assets<StandardMaterial>,
    pub images: &'a mut Assets<Image>,
    pub kit: &'a mut Kit,
}

impl Shop<'_, '_, '_> {
    fn flat(&mut self, hex: u32) -> Paint {
        self.kit.flat(self.materials, hex)
    }

    fn skin(&mut self, skin: Skin, hex: u32, wear: u8) -> Paint {
        self.kit.skin(self.materials, self.images, skin, hex, wear)
    }
}

pub(super) fn build(shop: &mut Shop, world: &World, people: &[Resident], root: Entity, ob: &Obstacle) {
    let h = ob.half;
    let v = Vec3::new;
    let r = |salt: u32| world.scatter(ob.centre.x as i32, ob.centre.z as i32, 500 + salt);
    let (top, floor) = (h.y, h.y - TALL);
    // Whoever's door this is.
    let step = ob.centre.xz() + ob.dir_to_world(Vec3::Z).xz() * (h.z + 0.9);
    let lived = people.iter().any(|p| p.door.distance(step) < 0.6);
    let derelict = !lived && r(2) < 0.22;
    let home = Home::of(world, ob);
    let wear = match (lived, derelict) {
        // Somebody keeps the front of the pub painted.
        (true, _) => !taproom::is(ob) as u8,
        (_, true) => 3,
        _ => 1 + (r(5) * 2.0) as u8,
    };
    let paint = if derelict { BARE } else { home.paint };
    let (clad, tile) = match home.walls {
        Walls::Boards => (shop.skin(Skin::Boards, paint, wear), LAID),
        Walls::Upright => (shop.skin(Skin::Planks, paint, wear), UPRIGHT),
    };
    let sheet = shop.skin(Skin::Tin, home.tin, wear);
    let trim = shop.flat(if derelict { 0xa9a394 } else { home.trim });
    let grey = shop.flat(BARE);
    let house = if lived { rooms::house_at(world, step) } else { None };
    let glass = match house {
        Some(house) => crate::rooms_view::furnish(shop.commands, shop.meshes, shop.materials, shop.images, shop.kit, root, ob, house, r),
        None => shop.flat(0x26323c),
    };
    let boards = derelict.then_some(&grey);
    let mut bag = Bag::default();

    // Walls. A round hut has boards at its ends and sheet down its sides.
    let sides = [Vec3::X, Vec3::NEG_X];
    let base = floor - 0.12;
    bag.add(&clad, pierced(ob, &[Vec3::Z, Vec3::NEG_Z], h.x, h.z, base, top, floor, tile), Transform::IDENTITY);
    if home.roof == Roof::Round {
        bag.add(&sheet, pierced(ob, &sides, h.x, h.z, base, top, floor, UPRIGHT), Transform::IDENTITY);
    } else {
        bag.add(&clad, pierced(ob, &sides, h.x, h.z, base, top, floor, tile), Transform::IDENTITY);
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            bag.block(&trim, v(0.13, TALL + 0.1, 0.13), v(sx * h.x, (top + floor) * 0.5 - 0.05, sz * h.z));
        }
    }
    for pane in rooms::panes(ob) {
        casement(&mut bag, &trim, &pane, h, floor);
        if house.is_some() {
            continue;
        }
        // Nobody in: dark glass, and where nobody has been for years, boards.
        let c = pane.centre(h) + Vec3::Y * floor;
        let along = if pane.out.x == 0.0 { Vec3::X } else { Vec3::Z };
        let slab = |wide: f32, tall: f32, thick: f32| along * wide + Vec3::Y * tall + pane.out.abs() * thick;
        bag.block(&glass, slab(pane.size.x, pane.size.y, 0.02), c - pane.out * 0.06);
        if let Some(grey) = boards {
            for k in 0..3 {
                let up = (k as f32 - 1.0) * pane.size.y * 0.32;
                bag.block(grey, slab(pane.size.x + 0.25, pane.size.y * 0.25, 0.03), c + pane.out * 0.07 + Vec3::Y * up);
            }
        }
    }
    let up = Loft { clad: &clad, sheet: &sheet, trim: &trim, glass: &glass, boards, tile };
    up.cover(&mut bag, &home, h);
    skirt(shop, &mut bag, world, ob, &home, &trim);

    // The door in its frame, with some shelter over it where the eaves give none.
    let door = shop.flat(if derelict { 0x6b655a } else { DOORS[(r(4) * DOORS.len() as f32) as usize % DOORS.len()] });
    bag.block(&trim, v(1.14, 2.12, 0.06), v(0.0, floor + 1.03, h.z));
    bag.block(&door, v(0.94, 2.0, 0.09), v(0.0, floor + 1.0, h.z));
    if !derelict {
        bag.block(&glass, v(0.4, 0.4, 0.1), v(0.0, floor + 1.5, h.z + 0.005));
    }
    if matches!(home.roof, Roof::Gable | Roof::Round) && r(7) < 0.7 {
        let timber = shop.flat(TIMBER);
        bag.turned(&sheet, v(1.7, 0.05, 0.95), Transform::from_xyz(0.0, floor + 2.38, h.z + 0.45).with_rotation(Quat::from_rotation_x(0.26)));
        for sx in [-0.78, 0.78] {
            bag.turned(&timber, v(0.05, 0.05, 0.9), Transform::from_xyz(sx, floor + 2.12, h.z + 0.36).with_rotation(Quat::from_rotation_x(-0.6)));
        }
    }
    if let Some(plot) = world.plot_of(ob) {
        porch(shop, &mut bag, plot, &home, h.z, floor);
    }

    // A stovepipe through the roof, or the old brick stack.
    let at = rooms::Layout::of(ob).stove;
    let flue = v(at.x, top + home.over(Vec2::new(h.x, h.z), at), at.y);
    if home.roof == Roof::Round || r(8) < 0.5 {
        let pipe = shop.flat(IRON);
        bag.round(&pipe, 0.085, 1.5, Transform::from_translation(flue + Vec3::Y * 0.4));
        bag.round(&pipe, 0.16, 0.05, Transform::from_translation(flue + Vec3::Y * 1.18));
    } else {
        let (brick, cap) = (shop.flat(0x6a4a40), shop.flat(CONCRETE));
        bag.block(&brick, v(0.46, 1.6, 0.46), flue + Vec3::Y * 0.3);
        bag.block(&cap, v(0.56, 0.08, 0.56), flue + Vec3::Y * 1.12);
    }
    if lived {
        // A lamp by the door, left on for whoever is still out.
        let lens = shop.kit.lens(shop.materials);
        bag.block(&lens, v(0.12, 0.16, 0.1), v(0.78, floor + 2.0, h.z + 0.06));
        shop.commands.spawn((NightLight(55_000.0), PointLight { color: Color::srgb(1.0, 0.78, 0.5), intensity: 0.0, range: 9.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.78, floor + 1.95, h.z + 0.5), ChildOf(root)));
    }
    if taproom::is(ob) {
        sign(shop, &mut bag, root, h, floor);
    }
    bag.spawn(shop.commands, shop.meshes, root);
}

/// The pub's sign: a mug painted on a board that hangs out by the door for
/// both ends of the road to see, with a lamp either side of it.
fn sign(shop: &mut Shop, bag: &mut Bag, root: Entity, h: Vec3, floor: f32) {
    use crate::pictures::{TALL as ROWS, WIDE, picture};
    let v = Vec3::new;
    let (iron, board, gold) = (shop.flat(IRON), shop.flat(0x243b53), shop.flat(0xf0c24a));
    // Out on an iron arm, clear of the eaves and of heads.
    let (x, mid, out) = (-1.15, floor + 2.55, h.z + 1.05);
    bag.block(&iron, v(0.05, 0.05, 1.6), v(x, mid + 0.56, h.z + 0.8));
    for s in [-0.4, 0.4] {
        bag.block(&iron, v(0.02, 0.12, 0.02), v(x, mid + 0.5, out + s));
    }
    bag.block(&board, v(0.07, 0.9, 1.04), v(x, mid, out));
    let dot = 0.058;
    for (row, dots) in picture(tango_core::icon::Icon::Mug).iter().enumerate() {
        for (k, _) in dots.bytes().enumerate().filter(|(_, c)| *c == b'#') {
            let y = mid + ((ROWS as f32 - 1.0) * 0.5 - row as f32) * dot;
            // The right way round from either side.
            let z = (k as f32 - (WIDE as f32 - 1.0) * 0.5) * dot;
            bag.block(&gold, v(0.012, dot, dot), v(x + 0.04, y, out - z));
            bag.block(&gold, v(0.012, dot, dot), v(x - 0.04, y, out + z));
            // And again over the door, for whoever is across the road.
            bag.block(&gold, v(dot * 0.8, dot * 0.8, 0.012), v(z * 0.8, floor + 2.6 + (y - mid) * 0.8, h.z + 0.095));
        }
    }
    let edge = shop.flat(0xe9e4d6);
    bag.block(&edge, v(2.0, 0.84, 0.05), v(0.0, floor + 2.6, h.z + 0.04));
    bag.block(&board, v(1.88, 0.72, 0.05), v(0.0, floor + 2.6, h.z + 0.065));
    for s in [-0.68, 0.68] {
        bag.turned(&gold, v(0.16, 0.16, 0.012), Transform::from_xyz(s, floor + 2.6, h.z + 0.095).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)));
    }
    let lens = shop.kit.lens(shop.materials);
    for s in [-1.0, 1.0] {
        let lamp = v(x + s * 0.34, mid + 0.44, out);
        bag.block(&iron, v(0.34, 0.03, 0.03), lamp + v(-s * 0.17, 0.12, 0.0));
        bag.block(&iron, v(0.16, 0.04, 0.16), lamp + Vec3::Y * 0.1);
        bag.block(&lens, v(0.09, 0.13, 0.09), lamp);
        let light = PointLight { color: Color::srgb(1.0, 0.76, 0.46), intensity: 0.0, range: 8.0, shadows_enabled: false, ..default() };
        shop.commands.spawn((NightLight(38_000.0), light, Transform::from_translation(lamp + v(s * 0.12, -0.05, 0.2)), ChildOf(root)));
    }
}

/// A length of timber from one point to another, `deep` standing up from it.
fn strut(bag: &mut Bag, paint: &Paint, a: Vec3, b: Vec3, wide: f32, deep: f32) {
    let way = b - a;
    let turn = Transform::from_translation((a + b) * 0.5).looking_to(way, Vec3::Y);
    bag.turned(paint, Vec3::new(wide, deep, way.length() + deep * 0.4), turn);
}

/// What everything above the walls is made of.
struct Loft<'a> {
    clad: &'a Paint,
    sheet: &'a Paint,
    trim: &'a Paint,
    glass: &'a Paint,
    boards: Option<&'a Paint>,
    tile: Vec2,
}

impl Loft<'_> {
    fn window(&self, bag: &mut Bag, wall: Wall, along: f32, y: f32, size: Vec2) {
        window(bag, self.trim, self.glass, self.boards, wall, along, y, size.x, size.y);
    }

    /// The roof, what closes the ends under it and the windows up in it.
    fn cover(&self, bag: &mut Bag, home: &Home, h: Vec3) {
        match home.roof {
            Roof::Gable => {
                let (a, b, slope, ridge) = (h.x + EAVES.x, h.z + EAVES.y, home.rise / h.x, h.y + home.rise + 0.02);
                bag.add(self.clad, shell(h.x, h.z, h.y, h.y, home.rise, self.tile), Transform::IDENTITY);
                bag.add(self.sheet, roof(a, b, ridge, slope), Transform::IDENTITY);
                edging(bag, self.trim, a, b, ridge, slope);
                self.window(bag, Wall::Front(h.z), 0.0, h.y + home.rise * 0.36, Vec2::splat(0.5));
            }
            Roof::Long | Roof::Saltbox => self.long(bag, home, h),
            Roof::Hipped => self.hipped(bag, home, h),
            Roof::Round => self.round(bag, home, h),
        }
    }

    fn long(&self, bag: &mut Bag, home: &Home, h: Vec3) {
        let v = Vec3::new;
        let (top, ridge) = (h.y, h.y + home.rise + 0.02);
        let z = home.ridge(Vec2::new(h.x, h.z));
        let (front, back) = (home.rise / (h.z - z), home.rise / (h.z + z));
        let (a, zf, zb) = (h.x + EAVES.x, h.z + EAVES.y, -h.z - EAVES.y);
        let (low, far) = (ridge - front * (zf - z), ridge - back * (z - zb));
        let mut ends = Shape::default();
        ends.face(&[v(h.x, top, h.z), v(h.x, top, -h.z), v(h.x, top + home.rise, z)], Vec3::NEG_Z, Vec3::NEG_Y, self.tile);
        ends.face(&[v(-h.x, top, -h.z), v(-h.x, top, h.z), v(-h.x, top + home.rise, z)], Vec3::Z, Vec3::NEG_Y, self.tile);
        bag.add(self.clad, ends.mesh(), Transform::IDENTITY);
        let mut s = Shape::default();
        s.face(&[v(-a, low, zf), v(a, low, zf), v(a, ridge, z), v(-a, ridge, z)], Vec3::X, v(0.0, -front, 1.0).normalize(), UPRIGHT);
        s.face(&[v(a, far, zb), v(-a, far, zb), v(-a, ridge, z), v(a, ridge, z)], Vec3::X, v(0.0, -back, -1.0).normalize(), UPRIGHT);
        bag.add(self.sheet, s.mesh(), Transform::IDENTITY);
        for x in [-a, a] {
            strut(bag, self.trim, v(x, low - 0.06, zf), v(x, ridge - 0.06, z), 0.05, 0.15);
            strut(bag, self.trim, v(x, far - 0.06, zb), v(x, ridge - 0.06, z), 0.05, 0.15);
        }
        bag.block(self.trim, v(a * 2.0, 0.13, 0.05), v(0.0, low - 0.04, zf));
        bag.block(self.trim, v(a * 2.0, 0.13, 0.05), v(0.0, far - 0.04, zb));
        for x in [-h.x, h.x] {
            self.window(bag, Wall::Side(x), z * 0.6, top + home.rise * 0.34, Vec2::splat(0.5));
        }
        self.dormer(bag, home.rise, h, front);
    }

    fn hipped(&self, bag: &mut Bag, home: &Home, h: Vec3) {
        let v = Vec3::new;
        let ridge = h.y + home.rise + 0.02;
        let long = (h.x - h.z).max(0.25);
        let (front, side) = (home.rise / h.z, home.rise / (h.x - long));
        let b = h.z + EAVES.y;
        let low = ridge - front * b;
        let a = long + (ridge - low) / side;
        let mut s = Shape::default();
        for o in [1.0, -1.0] {
            s.face(&[v(-a * o, low, b * o), v(a * o, low, b * o), v(long * o, ridge, 0.0), v(-long * o, ridge, 0.0)], Vec3::X * o, v(0.0, -front, o).normalize(), UPRIGHT);
            s.face(&[v(a * o, low, b * o), v(a * o, low, -b * o), v(long * o, ridge, 0.0)], Vec3::NEG_Z * o, v(o, -side, 0.0).normalize(), UPRIGHT);
            bag.block(self.trim, v(a * 2.0, 0.13, 0.05), v(0.0, low - 0.04, b * o));
            bag.block(self.trim, v(0.05, 0.13, b * 2.0), v(a * o, low - 0.04, 0.0));
            // Sheet folded down over the hips.
            for q in [1.0, -1.0] {
                strut(bag, self.sheet, v(long * o, ridge, 0.0), v(a * o, low, b * q), 0.14, 0.05);
            }
        }
        bag.add(self.sheet, s.mesh(), Transform::IDENTITY);
        bag.block(self.sheet, v(long * 2.0, 0.06, 0.16), v(0.0, ridge, 0.0));
        if home.rise > 1.45 {
            self.dormer(bag, home.rise, h, front);
        }
    }

    fn round(&self, bag: &mut Bag, home: &Home, h: Vec3) {
        const PARTS: usize = 14;
        let v = Vec3::new;
        // Round the curve, from one side wall up and over to the other.
        let on = |k: usize, grow: f32| {
            let (up, across) = (std::f32::consts::PI * k as f32 / PARTS as f32).sin_cos();
            Vec2::new(across * (h.x + grow), h.y + up * (home.rise + grow))
        };
        let b = h.z + 0.24;
        let (mut skin, mut ends) = (Shape::default(), Shape::default());
        for k in 0..PARTS {
            let (p, q) = (on(k, 0.03), on(k + 1, 0.03));
            skin.face(&[p.extend(b), p.extend(-b), q.extend(-b), q.extend(b)], Vec3::Z, (p - q).normalize().extend(0.0), UPRIGHT);
            let (p, q) = (on(k, 0.0), on(k + 1, 0.0));
            ends.face(&[v(0.0, h.y, h.z), p.extend(h.z), q.extend(h.z)], Vec3::X, Vec3::NEG_Y, self.tile);
            ends.face(&[v(0.0, h.y, -h.z), q.extend(-h.z), p.extend(-h.z)], Vec3::NEG_X, Vec3::NEG_Y, self.tile);
            for z in [-b, b] {
                strut(bag, self.trim, p.extend(z), q.extend(z), 0.06, 0.1);
            }
        }
        bag.add(self.sheet, skin.mesh(), Transform::IDENTITY);
        bag.add(self.clad, ends.mesh(), Transform::IDENTITY);
        self.window(bag, Wall::Front(h.z), 0.0, h.y + home.rise * 0.42, Vec2::new(0.7, 0.55));
    }

    /// A window standing up out of the front slope, over the door.
    fn dormer(&self, bag: &mut Bag, rise: f32, h: Vec3, slope: f32) {
        let v = Vec3::new;
        // Its sill a little up the slope, its own ridge short of the house's.
        let sill = h.y + rise * 0.14;
        let tall = (rise * 0.46).min(0.95);
        let (w, peak) = (0.62, (rise * 0.2).min(0.42));
        let (eave, ridge) = (sill + tall, sill + tall + peak);
        // How far forward the slope is at each height.
        let out = |y: f32| h.z - (y - h.y) / slope;
        let z = out(sill);
        let mut s = Shape::default();
        s.face(&[v(-w, sill, z), v(w, sill, z), v(w, eave, z), v(0.0, ridge, z), v(-w, eave, z)], Vec3::X, Vec3::NEG_Y, self.tile);
        s.face(&[v(w, sill, z), v(w, eave, out(eave)), v(w, eave, z)], Vec3::NEG_Z, Vec3::NEG_Y, self.tile);
        s.face(&[v(-w, eave, out(eave)), v(-w, sill, z), v(-w, eave, z)], Vec3::Z, Vec3::NEG_Y, self.tile);
        bag.add(self.clad, s.mesh(), Transform::IDENTITY);
        let (a, f, fall) = (w + 0.14, z + 0.16, peak / w);
        let (low, high) = (ridge - fall * a, ridge + 0.02);
        let mut s = Shape::default();
        s.face(&[v(a, low, f), v(a, low, out(low)), v(0.0, high, out(high)), v(0.0, high, f)], Vec3::Z, v(1.0, -fall, 0.0).normalize(), UPRIGHT);
        s.face(&[v(-a, low, out(low)), v(-a, low, f), v(0.0, high, f), v(0.0, high, out(high))], Vec3::Z, v(-1.0, -fall, 0.0).normalize(), UPRIGHT);
        bag.add(self.sheet, s.mesh(), Transform::IDENTITY);
        for sx in [-1.0, 1.0] {
            strut(bag, self.trim, v(a * sx, low - 0.03, f), v(0.0, ridge - 0.03, f), 0.04, 0.1);
        }
        self.window(bag, Wall::Front(z), 0.0, sill + tall * 0.52, Vec2::new(0.66, tall * 0.66));
    }
}

/// What closes in the space between the floor and the ground. Where the
/// hill drops away there is room for a store under the house.
fn skirt(shop: &mut Shop, bag: &mut Bag, world: &World, ob: &Obstacle, home: &Home, trim: &Paint) {
    let (h, v) = (ob.half, Vec3::new);
    let floor = h.y - TALL;
    let (paint, tile, out) = match home.skirt {
        Skirt::Boarded => (shop.skin(Skin::Planks, home.skirting, 2), UPRIGHT, -0.05),
        Skirt::Stone => (shop.skin(Skin::Stone, 0x7c7a72, 1), STONES, 0.03),
    };
    bag.add(&paint, shell(h.x + out, h.z + out, -h.y, floor - 0.1, 0.0, tile), Transform::IDENTITY);
    // A board all round to throw the rain clear of it.
    for s in [-1.0, 1.0] {
        bag.block(trim, v(h.x * 2.0 + 0.14, 0.09, 0.07), v(0.0, floor - 0.12, s * (h.z + 0.035)));
        bag.block(trim, v(0.07, 0.09, h.z * 2.0), v(s * (h.x + 0.035), floor - 0.12, 0.0));
    }
    // How far the ground is below the floor.
    let drop = |x: f32, z: f32| {
        let p = ob.centre + ob.dir_to_world(v(x, 0.0, z));
        floor + ob.centre.y - world.height(p.x, p.z)
    };
    let (dark, wood) = (shop.flat(0x23262b), shop.skin(Skin::Planks, 0x5f6b63, 2));
    let (x, z) = (h.x * 0.35, -h.z - out);
    let foot = floor - drop(x, -h.z - 0.4);
    if floor - foot > 2.05 {
        bag.block(trim, v(1.16, 1.84, 0.08), v(x, foot + 0.9, z));
        bag.block(&wood, v(1.0, 1.74, 0.12), v(x, foot + 0.87, z));
    }
    for (x, z, side) in [(-h.x * 0.4, -h.z - out, false), (h.x + out, 0.0, true), (-h.x - out, 0.0, true)] {
        if drop(x * 1.08, z * 1.08) < 1.15 {
            continue;
        }
        let size = |wide: f32, tall: f32, thick: f32| if side { v(thick, tall, wide) } else { v(wide, tall, thick) };
        bag.block(trim, size(0.74, 0.46, 0.08), v(x, floor - 0.58, z));
        bag.block(&dark, size(0.6, 0.32, 0.11), v(x, floor - 0.58, z));
    }
}

/// The landing at the front door and the steps down from it: slabs where it
/// is only a doorstep, a boarded deck with rails where it is any height.
fn porch(shop: &mut Shop, bag: &mut Bag, plot: &Plot, home: &Home, hz: f32, floor: f32) {
    let v = Vec3::new;
    let (rise, run, wide) = (plot.rise(), plot.run, plot.wide);
    let foot = floor - rise;
    let steps = (rise / 0.18).ceil().max(1.0) as usize;
    let deep = run / steps as f32;
    let mid = hz + LANDING * 0.5;
    let wood = plot.railed() || home.skirt == Skirt::Boarded;
    let (tread, under, tile) = if wood {
        (shop.skin(Skin::Boards, 0x8f8676, 2), shop.skin(Skin::Planks, home.skirting, 2), UPRIGHT)
    } else {
        (shop.flat(0x85837b), shop.skin(Skin::Stone, 0x7c7a72, 1), STONES)
    };
    let below = |bag: &mut Bag, half: f32, top: f32, from: f32, to: f32| {
        let mesh = shell(half, (to - from) * 0.5, foot - 0.5, top, 0.0, tile);
        bag.add(&under, mesh, Transform::from_xyz(0.0, 0.0, (from + to) * 0.5));
    };
    bag.block(&tread, v(wide * 2.0, 0.07, LANDING), v(0.0, floor - 0.035, mid));
    below(bag, wide - 0.05, floor - 0.06, hz, hz + LANDING - 0.05);
    for k in 0..steps {
        // The slope that feet are on goes through the middle of each tread.
        let near = hz + LANDING + k as f32 * deep;
        let y = floor - rise * (k as f32 + 0.5) / steps as f32;
        bag.block(&tread, v(STEPS * 2.0, 0.06, deep + 0.03), v(0.0, y - 0.03, near + deep * 0.5));
        below(bag, STEPS - 0.05, y - 0.05, near, near + deep);
    }
    if !plot.railed() {
        return;
    }
    let rail = shop.flat(home.trim);
    for sx in [-1.0, 1.0] {
        let x = sx * (wide - 0.04);
        for z in [hz + 0.08, mid, hz + LANDING - 0.05] {
            bag.block(&rail, v(0.08, 0.92, 0.08), v(x, floor + 0.46, z));
        }
        for y in [0.5, 0.92] {
            bag.block(&rail, v(0.06, 0.07, LANDING), v(x, floor + y, mid));
        }
    }
}
