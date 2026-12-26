//! The Reach schoolhouse: its classroom, the bell by the door and the yard.
//!
//! `sim_core::school` decides who is at a lesson and who is out at the noon
//! break. This file draws the room they do it in and says where each pupil
//! sits. Everything is built here from plain boards so the room can be laid
//! out to the children's size: two to a desk on a backless form, facing the
//! board on the back wall.

use crate::bridge::Feed;
use crate::scene::{center, color};
use bevy::prelude::*;
use sim_core::school::{SCHOOLHOUSE, SCHOOL_YARD};
use sim_core::{Act, Content};

/// Desk columns and rows, and the room places they stand at.
const COLUMNS: [f32; 4] = [-8.2, -3.2, 3.2, 8.2];
const ROWS: [f32; 3] = [-2.6, 0.2, 3.0];
/// Height of the form a pupil sits on, and of the desk lid's low edge.
pub const FORM: f32 = 0.55;
const LID: f32 = 0.84;
/// Where the teacher walks, in front of the board.
const FRONT: f32 = 2.6;

fn room(d: &Content, key: &str) -> Option<usize> {
    d.rooms.iter().position(|r| r.key == key)
}

/// The room place of the `rank`th pupil at a lesson and the way they face:
/// front desks first, two to a desk.
pub fn desk(rank: usize) -> ((f32, f32), (f32, f32)) {
    let desks = COLUMNS.len() * ROWS.len();
    let k = rank % (desks * 2);
    let (desk, side) = (k / 2, k % 2);
    let x = COLUMNS[desk % COLUMNS.len()] + if side == 0 { -0.5 } else { 0.5 };
    let z = ROWS[desk / COLUMNS.len()] + 0.62;
    ((x, z), (0., -1.))
}

/// The teacher's walk along the board, as a route in room places.
pub fn front(depth: f32) -> [(f32, f32); 2] {
    let z = -depth / 2. + FRONT;
    [(-6., z), (6., z)]
}

/// Whether this resident is a pupil sitting at a lesson right now.
pub fn seated(feed: &Feed, i: usize) -> bool {
    let d = &feed.data;
    let Some(a) = feed.view.poses.get(i) else {
        return false;
    };
    a.act == Act::Work
        && d.people[i].is_child()
        && d.rooms[a.room].key == SCHOOLHOUSE
        && a.duty.is_some_and(|k| d.duties[k].stance == "desk")
}

struct Kit<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    materials: &'a mut Assets<StandardMaterial>,
    origin: Vec3,
    turn: Quat,
}

impl Kit<'_, '_, '_> {
    fn paint(&mut self, c: u32, rough: f32) -> Handle<StandardMaterial> {
        self.materials.add(StandardMaterial {
            base_color: color(c),
            perceptual_roughness: rough,
            ..default()
        })
    }
    /// A board of `size` centred at room place `at`, turned by `q` in the room.
    fn board(&mut self, m: &Handle<StandardMaterial>, size: Vec3, at: Vec3, q: Quat) {
        let mesh = self.meshes.add(Cuboid::from_size(size));
        self.put(mesh, m, at, q);
    }
    fn put(&mut self, mesh: Handle<Mesh>, m: &Handle<StandardMaterial>, at: Vec3, q: Quat) {
        self.commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(m.clone()),
            Transform::from_translation(self.origin + self.turn * at)
                .with_rotation(self.turn * q),
        ));
    }
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let id = Quat::IDENTITY;
    if let Some(j) = room(d, SCHOOLHOUSE) {
        let r = &d.rooms[j];
        let (w, l) = (r.width as f32, r.depth as f32);
        let mut kit = Kit {
            commands: &mut commands,
            meshes: &mut meshes,
            materials: &mut materials,
            origin: center(r) + Vec3::Y * crate::interior::FLOOR,
            turn: crate::scene::facing(d, j),
        };
        let pine = kit.paint(0xb98a56, 0.75);
        let dark = kit.paint(0x6d4a2c, 0.8);
        let iron = kit.paint(0x2c2f33, 0.6);
        let slate = kit.paint(0x26352f, 0.95);
        let chalk = kit.paint(0xe9e6da, 1.);
        let cream = kit.paint(0xe7dcc0, 0.95);
        let sea = kit.paint(0x5f8fa8, 0.9);
        let land = kit.paint(0x7d9a58, 0.9);
        let red = kit.paint(0xb5483a, 0.85);
        let rug = kit.paint(0x8d3f3a, 1.);
        let rug_band = kit.paint(0xd8b86a, 1.);
        let brass = kit.paint(0xc9a24a, 0.35);
        // Desks: a sloped lid on two plank ends, a shelf under it, and a
        // backless form behind for two children with tails.
        for &z in &ROWS {
            for &x in &COLUMNS {
                let lid = Quat::from_rotation_x(0.16);
                kit.board(&pine, Vec3::new(1.9, 0.05, 0.62), Vec3::new(x, LID + 0.06, z), lid);
                kit.board(&dark, Vec3::new(1.9, 0.05, 0.1), Vec3::new(x, LID + 0.12, z - 0.33), id);
                kit.board(&dark, Vec3::new(1.7, 0.04, 0.45), Vec3::new(x, LID - 0.2, z), id);
                for side in [-0.9, 0.9] {
                    kit.board(&dark, Vec3::new(0.06, LID, 0.56), Vec3::new(x + side, LID / 2., z), id);
                    kit.board(&dark, Vec3::new(0.06, FORM, 0.3), Vec3::new(x + side, FORM / 2., z + 0.72), id);
                }
                kit.board(&pine, Vec3::new(1.95, 0.06, 0.34), Vec3::new(x, FORM, z + 0.72), id);
                // A slate each, and one inkwell between them.
                for side in [-0.5, 0.5] {
                    kit.board(&slate, Vec3::new(0.34, 0.015, 0.26), Vec3::new(x + side, LID + 0.1, z + 0.02), lid);
                }
                let well = kit.meshes.add(Cylinder::new(0.035, 0.05));
                kit.put(well, &iron, Vec3::new(x, LID + 0.16, z - 0.32), id);
            }
        }
        // The board on the back wall, with its frame, ledge and the day's sums.
        let back = -l / 2. + 0.32;
        kit.board(&dark, Vec3::new(7.3, 1.75, 0.08), Vec3::new(0., 1.75, back), id);
        kit.board(&slate, Vec3::new(7., 1.45, 0.1), Vec3::new(0., 1.75, back + 0.01), id);
        kit.board(&pine, Vec3::new(7.3, 0.05, 0.16), Vec3::new(0., 0.9, back + 0.1), id);
        for (k, (x, y, len)) in [
            (-2.6, 2.2, 1.3),
            (-2.4, 1.95, 0.9),
            (-2.5, 1.7, 1.1),
            (-2.7, 1.45, 0.7),
            (1.2, 2.15, 1.8),
            (1.6, 1.3, 0.6),
        ]
        .into_iter()
        .enumerate()
        {
            let tilt = Quat::from_rotation_z((k as f32 * 1.7).sin() * 0.04);
            kit.board(&chalk, Vec3::new(len, 0.045, 0.012), Vec3::new(x, y, back + 0.065), tilt);
        }
        // A chalk island on the right half of the board.
        for (x, y, sx, sy) in [(1.9, 1.75, 1.3, 0.34), (2.3, 1.62, 0.7, 0.2), (1.5, 1.85, 0.5, 0.16)] {
            kit.board(&chalk, Vec3::new(sx, sy, 0.012), Vec3::new(x, y, back + 0.062), Quat::from_rotation_z(0.25));
        }
        // The island chart on the left wall and the alphabet strip over the board.
        let left = -w / 2. + 0.3;
        let side = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        kit.board(&dark, Vec3::new(3.3, 2.1, 0.05), Vec3::new(left, 1.9, -1.), side);
        kit.board(&sea, Vec3::new(3.1, 1.9, 0.06), Vec3::new(left + 0.01, 1.9, -1.), side);
        for (z, y, sz, sy) in [(-1.2, 1.95, 1.5, 0.5), (-0.6, 1.75, 0.8, 0.36), (-1.7, 2.15, 0.6, 0.3)] {
            kit.board(&land, Vec3::new(sz, sy, 0.07), Vec3::new(left + 0.02, y, z), side * Quat::from_rotation_z(0.3));
        }
        for k in 0..13 {
            let m = if k % 3 == 0 { &red } else { &cream };
            kit.board(m, Vec3::new(0.42, 0.3, 0.02), Vec3::new(-3.2 + k as f32 * 0.53, 2.9, back), id);
        }
        // The teacher's table and stool, a stack of slates and the hand bell.
        let table = Vec3::new(-9.2, 0., -l / 2. + 3.4);
        kit.board(&pine, Vec3::new(2.3, 0.07, 1.), table + Vec3::Y * 0.95, id);
        for (sx, sz) in [(-1., -0.4), (1., -0.4), (-1., 0.4), (1., 0.4)] {
            kit.board(&dark, Vec3::new(0.09, 0.92, 0.09), table + Vec3::new(sx, 0.46, sz), id);
        }
        for k in 0..5 {
            kit.board(&slate, Vec3::new(0.36, 0.022, 0.28), table + Vec3::new(-0.6, 1. + k as f32 * 0.024, 0.1), Quat::from_rotation_y(k as f32 * 0.2));
        }
        let bell = kit.meshes.add(Cone { radius: 0.09, height: 0.16 });
        kit.put(bell, &brass, table + Vec3::new(0.6, 1.07, -0.1), id);
        kit.board(&dark, Vec3::new(0.03, 0.14, 0.03), table + Vec3::new(0.6, 1.2, -0.1), id);
        // A reading rug with cushions in the front right corner, by the shelf.
        let nook = Vec3::new(w / 2. - 3.4, 0., -l / 2. + 3.6);
        kit.board(&rug, Vec3::new(4.2, 0.03, 3.4), nook + Vec3::Y * 0.015, id);
        kit.board(&rug_band, Vec3::new(3.6, 0.034, 0.18), nook + Vec3::new(0., 0.016, 1.2), id);
        kit.board(&rug_band, Vec3::new(3.6, 0.034, 0.18), nook + Vec3::new(0., 0.016, -1.2), id);
        for (k, (x, z)) in [(-1.1, 0.4), (0.2, -0.5), (1.2, 0.6)].into_iter().enumerate() {
            let m = [&sea, &land, &rug_band][k];
            let cushion = kit.meshes.add(Cylinder::new(0.42, 0.16));
            kit.put(cushion, m, nook + Vec3::new(x, 0.11, z), id);
        }
        // The bookcase on the right wall: three shelves of readers.
        let right = w / 2. - 0.45;
        kit.board(&dark, Vec3::new(0.5, 1.9, 3.2), Vec3::new(right, 0.95, -l / 2. + 3.6), id);
        for shelf in 0..3 {
            let y = 0.45 + shelf as f32 * 0.58;
            kit.board(&pine, Vec3::new(0.52, 0.04, 3.), Vec3::new(right - 0.02, y - 0.2, -l / 2. + 3.6), id);
            for k in 0..11 {
                let tone = [0xb5483a, 0x3f6f8a, 0xd8b86a, 0x4f7a54, 0x8a5a7a][(k * 7 + shelf * 3) % 5];
                let m = kit.paint(tone, 0.9);
                let tall = 0.3 + ((k * 13 + shelf * 5) % 4) as f32 * 0.03;
                kit.board(&m, Vec3::new(0.3, tall, 0.2), Vec3::new(right - 0.16, y - 0.18 + tall / 2., -l / 2. + 2.3 + k as f32 * 0.25), id);
            }
        }
        // The stove in the back left corner with its flue.
        let stove = Vec3::new(-w / 2. + 1.5, 0., l / 2. - 2.2);
        let barrel = kit.meshes.add(Cylinder::new(0.42, 0.95));
        kit.put(barrel, &iron, stove + Vec3::Y * 0.62, id);
        kit.board(&iron, Vec3::new(1., 0.14, 1.), stove + Vec3::Y * 0.07, id);
        let flue = kit.meshes.add(Cylinder::new(0.1, 2.3));
        kit.put(flue, &iron, stove + Vec3::Y * 2.2, id);
        // Pegs by the door with a satchel on most of them.
        let front = l / 2. - 0.32;
        kit.board(&dark, Vec3::new(7., 0.12, 0.05), Vec3::new(6.5, 1.35, front), id);
        for k in 0..14 {
            let x = 3.3 + k as f32 * 0.48;
            kit.board(&iron, Vec3::new(0.04, 0.04, 0.14), Vec3::new(x, 1.35, front - 0.08), id);
            if k % 5 != 3 {
                let tone = [0x7a5a3a, 0x566b7d, 0x8a4a3a, 0x5f6b4a][k % 4];
                let m = kit.paint(tone, 0.95);
                kit.board(&m, Vec3::new(0.3, 0.34, 0.12), Vec3::new(x, 1.08, front - 0.12), id);
            }
        }
        // Outside: the school bell on its post, to the right of the door.
        let post = Vec3::new(3.2, -crate::interior::FLOOR, l / 2. + 1.6);
        kit.board(&dark, Vec3::new(0.16, 2.9, 0.16), post + Vec3::Y * 1.45, id);
        kit.board(&dark, Vec3::new(0.9, 0.1, 0.12), post + Vec3::new(0.38, 2.7, 0.), id);
        for (side, lean) in [(-0.33, 0.6), (0.33, -0.6)] {
            kit.board(&red, Vec3::new(0.8, 0.05, 0.6), post + Vec3::new(0.45 + side, 3.02, 0.), Quat::from_rotation_z(lean));
        }
        let bell = kit.meshes.add(Cone { radius: 0.24, height: 0.36 });
        kit.put(bell, &brass, post + Vec3::new(0.62, 2.42, 0.), id);
        let clapper = kit.meshes.add(Sphere::new(0.06));
        kit.put(clapper, &iron, post + Vec3::new(0.62, 2.2, 0.), id);
        kit.board(&cream, Vec3::new(0.02, 1.1, 0.02), post + Vec3::new(0.62, 1.65, 0.), id);
    }
    if let Some(j) = room(d, SCHOOL_YARD) {
        let r = &d.rooms[j];
        let (w, l) = (r.width as f32, r.depth as f32);
        let turn = crate::scene::facing(d, j);
        let c = center(r);
        let ground = &feed.ground;
        // Every piece of the yard stands on the real ground under it.
        let foot = |x: f32, z: f32| {
            let p = c + turn * Vec3::new(x, 0., z);
            p.with_y(crate::terrain::surface(ground, p.x as f64, p.z as f64).max(0.) as f32)
        };
        let mut paint = |c: u32| {
            materials.add(StandardMaterial {
                base_color: color(c),
                perceptual_roughness: 0.9,
                ..default()
            })
        };
        let (grey, rope, tyre, chalk, red, white) = (
            paint(0x8c8778),
            paint(0xcbb98a),
            paint(0x24262a),
            paint(0xe9e6da),
            paint(0xb5483a),
            paint(0xe4e0d2),
        );
        let mut piece = |mesh: Mesh, m: &Handle<StandardMaterial>, at: Vec3, q: Quat| {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(m.clone()),
                Transform::from_translation(at).with_rotation(turn * q),
            ));
        };
        // A weathered rail fence, open on the side that faces the schoolhouse door.
        let (hx, hz) = (w / 2., l / 2.);
        let mut rail = |a: (f32, f32), b: (f32, f32)| {
            let (pa, pb) = (foot(a.0, a.1), foot(b.0, b.1));
            let run = pb - pa;
            let n = (run.length() / 2.4).ceil().max(1.) as usize;
            for k in 0..=n {
                let t = k as f32 / n as f32;
                let (x, z) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                piece(Cuboid::new(0.12, 1.1, 0.12).into(), &grey, foot(x, z) + Vec3::Y * 0.5, id);
            }
            let along = Quat::from_rotation_arc(Vec3::X, run.normalize_or(Vec3::X));
            for y in [0.45, 0.9] {
                piece(
                    Cuboid::new(run.length(), 0.09, 0.05).into(),
                    &grey,
                    (pa + pb) / 2. + Vec3::Y * y,
                    turn.inverse() * along,
                );
            }
        };
        rail((-hx, -hz), (hx, -hz));
        rail((-hx, -hz), (-hx, hz));
        rail((hx, -hz), (hx, hz));
        rail((-hx, hz), (-3.5, hz));
        rail((3.5, hz), (hx, hz));
        let mut piece = |mesh: Mesh, m: &Handle<StandardMaterial>, at: Vec3, q: Quat| {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(m.clone()),
                Transform::from_translation(at).with_rotation(turn * q),
            ));
        };
        // The swing: two A-frames, a top bar and two plank seats on ropes.
        let swing = (-hx + 4., -1.5);
        let base = foot(swing.0, swing.1);
        for end in [-1.9_f32, 1.9] {
            for lean in [-0.32_f32, 0.32] {
                piece(
                    Cuboid::new(0.12, 3., 0.12).into(),
                    &grey,
                    base + turn * Vec3::new(end, 1.4, lean * 1.45),
                    Quat::from_rotation_x(-lean),
                );
            }
        }
        piece(Cuboid::new(4.1, 0.12, 0.12).into(), &grey, base + Vec3::Y * 2.82, id);
        for (k, seat) in [-0.95_f32, 0.95].into_iter().enumerate() {
            let swung = Quat::from_rotation_x(if k == 0 { 0.22 } else { -0.1 });
            let hang = base + turn * Vec3::new(seat, 2.8, 0.);
            for side in [-0.24_f32, 0.24] {
                piece(
                    Cuboid::new(0.03, 2.1, 0.03).into(),
                    &rope,
                    hang + turn * (swung * Vec3::new(side, -1.05, 0.)),
                    swung,
                );
            }
            piece(
                Cuboid::new(0.6, 0.05, 0.24).into(),
                &red,
                hang + turn * (swung * Vec3::new(0., -2.1, 0.)),
                swung,
            );
        }
        // Hopscotch chalked on a swept patch, and a ring for marbles.
        let hop = (hx - 5., -2.);
        for (k, (dx, dz)) in [(0., 0.), (0., 0.7), (-0.35, 1.4), (0.35, 1.4), (0., 2.1), (-0.35, 2.8), (0.35, 2.8), (0., 3.5)]
            .into_iter()
            .enumerate()
        {
            let at = foot(hop.0 + dx, hop.1 + dz) + Vec3::Y * 0.03;
            let m = if k % 2 == 0 { &chalk } else { &white };
            for (sx, sz, ox, oz) in [(0.66, 0.05, 0., -0.33), (0.66, 0.05, 0., 0.33), (0.05, 0.66, -0.33, 0.), (0.05, 0.66, 0.33, 0.)] {
                piece(Cuboid::new(sx, 0.02, sz).into(), m, at + turn * Vec3::new(ox, 0., oz), id);
            }
        }
        piece(
            Torus::new(0.78, 0.82).into(),
            &chalk,
            foot(5., hz - 2.5) + Vec3::Y * 0.03,
            id,
        );
        // Two tyres sunk on edge to vault over, and a post with a ring to throw at.
        for (k, x) in [0.0_f32, 1.5].into_iter().enumerate() {
            piece(
                Torus::new(0.3, 0.62).into(),
                &tyre,
                foot(hx - 2.5, 1.5 + x) + Vec3::Y * (0.28 - k as f32 * 0.06),
                Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            );
        }
        let pole = foot(-hx + 1.2, hz - 2.);
        piece(Cuboid::new(0.12, 3., 0.12).into(), &grey, pole + Vec3::Y * 1.5, id);
        piece(
            Torus::new(0.3, 0.36).into(),
            &red,
            pole + turn * Vec3::new(0., 2.7, 0.42),
            id,
        );
        piece(Cuboid::new(0.9, 0.7, 0.05).into(), &white, pole + turn * Vec3::new(0., 2.95, 0.06), id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pupil_has_a_place_at_a_desk_inside_the_room() {
        let mut taken: Vec<(f32, f32)> = vec![];
        for rank in 0..sim_core::school::PUPILS {
            let (at, _) = desk(rank);
            assert!(at.0.abs() < 12. && at.1.abs() < 8., "{at:?}");
            assert!(taken.iter().all(|b| (b.0 - at.0).hypot(b.1 - at.1) > 0.8));
            taken.push(at);
        }
    }
}

use sim_core::school::tag::{Game, HZ};
use std::sync::Mutex;

/// One advancing copy per published minute, shared by movement and acting.
pub struct Chase {
    start: Game,
    seen: Mutex<(Game, Vec<Vec2>)>,
}

impl Chase {
    pub fn new(start: Game) -> Self {
        let at = start.kids.iter().map(|k| Vec2::new(k.at.x, k.at.z)).collect();
        Self { seen: Mutex::new((start.clone(), at)), start }
    }
}

pub fn playing(frame: &crate::bridge::Frame, i: usize) -> Option<usize> {
    let g = &frame.chase.as_ref()?.start;
    let a = &frame.poses[i];
    if a.room != g.yard || a.act != Act::Personal { return None; }
    g.kids.iter().position(|k| k.who == i)
}

fn sample<T>(frame: &crate::bridge::Frame, i: usize, f: impl FnOnce(&Game, usize, Vec2) -> T) -> Option<T> {
    let slot = playing(frame, i)?;
    let chase = frame.chase.as_ref()?;
    let t = (frame.visual_time() - chase.start.minute as f64).clamp(0., 1.) * 60. * HZ as f64;
    let target = chase.start.tick + t.floor() as u32 + 1;
    let mut lock = chase.seen.lock().unwrap_or_else(|e| e.into_inner());
    let (g, previous) = &mut *lock;
    if g.tick > target { g.clone_from(&chase.start); }
    while g.tick < target {
        for (at, k) in previous.iter_mut().zip(&g.kids) {
            *at = Vec2::new(k.at.x, k.at.z);
        }
        g.step();
    }
    let p = g.kids[slot].at;
    let at = previous[slot].lerp(Vec2::new(p.x, p.z), t.fract() as f32);
    Some(f(g, slot, at))
}

pub fn chase_pose(feed: &Feed, i: usize) -> Option<(Vec3, f64, bool)> {
    sample(&feed.view, i, |g, slot, at| {
        let kid = &g.kids[slot];
        let turn = crate::scene::facing(&feed.data, g.yard);
        let pos = center(&feed.data.rooms[g.yard]) + turn * Vec3::new(at.x, 0., at.y);
        let facing = f64::from(kid.face) - feed.data.yaw(g.yard);
        (crate::ground_walker(feed, pos), facing, kid.vel.len() > 0.45)
    })
}

pub fn arms(feed: &Feed, i: usize, side: f32) -> Option<f32> {
    sample(&feed.view, i, |g, slot, _| {
        let kid = &g.kids[slot];
        if kid.frozen {
            Some(-2.85 + 0.15 * (g.tick as f32 * 0.35 + side).sin())
        } else if side > 0. && g.it == slot {
            Some(-2.5 + kid.reach)
        } else if side > 0. && kid.reach > 0. {
            Some(-1.55 * kid.reach.sqrt())
        } else {
            None
        }
    })?
}

pub fn tag_action(frame: &crate::bridge::Frame, i: usize) -> Option<String> {
    sample(frame, i, |g, slot, _| {
        if g.kids[slot].frozen {
            "is frozen in tag, waiting for a hand".into()
        } else if slot == g.it {
            "is it in the schoolyard game of freeze tag".into()
        } else {
            "is playing freeze tag in the School yard".into()
        }
    })
}

/// Use the existing activity rings so the chase reads at yard scale too.
pub fn ring(frame: &crate::bridge::Frame, i: usize) -> Option<u32> {
    sample(frame, i, |g, slot, _| {
        if slot == g.it { 0xff7a27 }
        else if g.kids[slot].frozen { 0x68dbff }
        else { 0xffedbc }
    })
}
