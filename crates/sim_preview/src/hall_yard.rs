//! The hall yard of Kettle Reach: the open ground floor under the Loft.
//!
//! The yard is where the town spends its own time, so it is furnished as a
//! place to sit: long trestle tables with a backless bench down each side
//! (tails need no backs), under the timber frame that carries the storey
//! above. The seats are the kernel's yard places (`HALL_YARD_TABLES` and
//! `HALL_YARD_OFFSETS`); whoever holds one sits on the bench facing the
//! table. The frame is drawn whether or not the Loft is lifted, so the yard
//! reads as the inside of a building from any height.

use crate::bridge::{Feed, Pose};
use crate::scene::color;
use bevy::prelude::*;
use sim_core::{Content, HALL_YARD, HALL_YARD_OFFSETS, HALL_YARD_PLACES, HALL_YARD_TABLES};

/// Top of a bench above the yard's surface. A little higher than a mainland
/// bench: islanders are bigger.
pub const BENCH: f32 = 0.52;
/// Top of a table above the yard's surface.
const TABLE: f32 = 0.84;
/// Underside of the Loft's floor above the yard's surface.
const HEAD: f32 = 3.72;
/// Posts of the frame, in yard-local metres across and along.
const POSTS_X: [f32; 4] = [-17.4, -6., 6., 17.4];
const POSTS_Y: [f32; 3] = [-11.6, 0., 11.6];

/// Faded paint of each table's benches.
const PAINT: [u32; 6] = [0x4f7672, 0xa9843f, 0x8d4a3d, 0x52688a, 0x6c7a4a, 0x9a6a48];
const BOARD: u32 = 0x8f7558;
const TRESTLE: u32 = 0x5e4c3b;
const TIMBER: u32 = 0x4a3c30;
const JOIST: u32 = 0x4d3f33;
/// The two tones of the boarded floor under the frame.
const FLOORING: [u32; 2] = [0x86705a, 0x7c6752];

/// The table a place belongs to and where its seat is from that table's
/// centre, both in yard-local metres.
pub fn place(slot: usize) -> Option<([f64; 2], [f64; 2])> {
    let table = *HALL_YARD_TABLES.get(slot / HALL_YARD_OFFSETS.len())?;
    Some((table, HALL_YARD_OFFSETS[slot % HALL_YARD_OFFSETS.len()]))
}

/// Whether this resident holds a bench seat in the yard. Someone working in
/// the yard, or standing in its overflow, does not.
pub fn seat(d: &Content, a: &Pose) -> bool {
    d.rooms[a.room].key == HALL_YARD
        && sim_core::hall_yard_downtime(a.act)
        && a.spot.is_some_and(|(k, _)| k < HALL_YARD_PLACES)
}

/// The compass heading of someone on a bench: square to the table.
pub fn heading(d: &Content, a: &Pose) -> Option<f64> {
    let (_, [_, dy]) = place(a.spot?.0)?;
    let yaw = d.yaw(a.room) + 0f64.atan2(-dy);
    Some(std::f64::consts::FRAC_PI_2 - yaw)
}

/// Whether a yard-local point is on the furniture or a post, so nobody is
/// told to stand there.
pub fn blocked(x: f64, y: f64) -> bool {
    HALL_YARD_TABLES
        .iter()
        .any(|&[tx, ty]| (x - tx).abs() < 3.6 && (y - ty).abs() < 2.4)
        || POSTS_X.iter().any(|&px| {
            POSTS_Y
                .iter()
                .any(|&py| (x - f64::from(px)).hypot(y - f64::from(py)) < 0.9)
        })
}

/// Whether a yard-local point is within `reach` of one of the posts that
/// hold the Loft up, for a lens choosing where to stand.
pub fn post(x: f64, y: f64, reach: f64) -> bool {
    POSTS_X
        .iter()
        .any(|&px| POSTS_Y.iter().any(|&py| (x - f64::from(px)).hypot(y - f64::from(py)) < reach))
}

/// The yard-local place of a point of the island, if it is in the yard or
/// just outside it.
pub fn local(d: &Content, at: Vec3) -> Option<(f64, f64)> {
    let room = d.rooms.iter().position(|r| r.key == HALL_YARD)?;
    let r = &d.rooms[room];
    let turn = Quat::from_rotation_y(d.yaw(room) as f32);
    let p = turn.inverse() * (at - Vec3::new(r.x as f32, 0., r.y as f32)).with_y(0.);
    (f64::from(p.x.abs()) < r.width / 2. + 3. && f64::from(p.z.abs()) < r.depth / 2. + 3.).then_some((f64::from(p.x), f64::from(p.z)))
}

/// How high the furniture stands under a yard-local point: a table's
/// boards or a bench, for whatever lands on them.
pub fn top(x: f64, y: f64) -> Option<f32> {
    let bench = HALL_YARD_OFFSETS[0][1].abs();
    HALL_YARD_TABLES.iter().find_map(|&[tx, ty]| {
        let (dx, dy) = ((x - tx).abs(), (y - ty).abs());
        if dx < 2.35 && dy < 0.46 {
            Some(TABLE)
        } else if dx < 2.25 && (dy - bench).abs() < 0.19 {
            Some(BENCH)
        } else {
            None
        }
    })
}

/// The bowl in front of a bench seat, shown while whoever sits there eats.
#[derive(Component)]
pub struct Serving(usize);

/// A meal eaten in the yard is on the table: a bowl at every place where
/// someone is sitting over one. Portions are an islander's, so the bowls
/// are big.
pub fn serve(feed: Res<Feed>, mut bowls: Query<(&Serving, &mut Visibility)>) {
    let d = &feed.data;
    let mut eating = [false; HALL_YARD_PLACES];
    for (i, a) in feed.view.poses.iter().enumerate() {
        // Not a bowl a gull has had off the table (`snatch`).
        if a.act == sim_core::Act::Eat && seat(d, a) && !crate::snatch::bare(&feed, i) && let Some((k, _)) = a.spot {
            eating[k] = true;
        }
    }
    for (Serving(k), mut v) in &mut bowls {
        v.set_if_neq(if eating[*k] { Visibility::Inherited } else { Visibility::Hidden });
    }
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let Some(room) = d.rooms.iter().position(|r| r.key == HALL_YARD) else {
        return;
    };
    let r = &d.rooms[room];
    let turn = Quat::from_rotation_y(d.yaw(room) as f32);
    let origin = Vec3::new(r.x as f32, 0., r.y as f32);
    let cube = meshes.add(Cuboid::new(1., 1., 1.));
    let mut paints = std::collections::HashMap::new();
    // One box of the furniture or frame: `at` is its centre in yard-local
    // metres above `base`, `lean` tips it about its own long axis's normal.
    let upstairs = d
        .rooms
        .iter()
        .position(|o| o.parent == room && o.z > r.z && !o.outdoor);
    let mut piece = |base: Vec3, at: Vec3, size: Vec3, lean: Quat, c: u32| {
        let paint = paints
            .entry(c)
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: color(c),
                    perceptual_roughness: 0.92,
                    ..default()
                })
            })
            .clone();
        let mut made = commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(paint),
            Transform::from_translation(base + turn * at)
                .with_rotation(turn * lean)
                .with_scale(size),
        ));
        // The joists are the Loft's floor: they lift away with it.
        if c == JOIST && let Some(room) = upstairs {
            made.insert(crate::scene::Part { room, roof: true, wall: false });
        }
    };
    // The yard's surface under a yard-local point.
    let surface = |x: f32, y: f32| {
        let mut at = crate::ground_walker(&feed, origin + turn * Vec3::new(x, 0., y));
        at.y += crate::interior::FLOOR;
        at
    };
    let flat = Quat::IDENTITY;
    for (n, [x, y]) in HALL_YARD_TABLES.into_iter().enumerate() {
        let base = surface(x as f32, y as f32);
        // Two boards with a gap, on a trestle at each end and a stretcher.
        for side in [-1., 1.] {
            piece(base, Vec3::new(0., TABLE - 0.03, side * 0.235), Vec3::new(4.7, 0.06, 0.45), flat, BOARD);
        }
        piece(base, Vec3::new(0., 0.34, 0.), Vec3::new(3.7, 0.1, 0.07), flat, TRESTLE);
        for end in [-1., 1.] {
            piece(base, Vec3::new(end * 1.85, TABLE - 0.1, 0.), Vec3::new(0.1, 0.09, 0.84), flat, TRESTLE);
            for side in [-1., 1.] {
                piece(
                    base,
                    Vec3::new(end * 1.85, (TABLE - 0.1) / 2., side * 0.27),
                    Vec3::new(0.09, TABLE - 0.02, 0.09),
                    Quat::from_rotation_x(side * 0.2),
                    TRESTLE,
                );
            }
        }
        // A backless bench down each side.
        for side in [-1., 1.] {
            let z = side * HALL_YARD_OFFSETS[0][1].abs() as f32;
            piece(base, Vec3::new(0., BENCH - 0.03, z), Vec3::new(4.5, 0.06, 0.38), flat, PAINT[n % PAINT.len()]);
            for end in [-1.9, 0., 1.9] {
                piece(base, Vec3::new(end, (BENCH - 0.06) / 2., z), Vec3::new(0.07, BENCH - 0.06, 0.3), flat, TRESTLE);
            }
        }
        // What is left out on a table: a lamp and a kettle on its board.
        piece(base, Vec3::new(0.25, TABLE + 0.14, 0.), Vec3::new(0.15, 0.28, 0.15), flat, 0x2f3537);
        piece(base, Vec3::new(0.25, TABLE + 0.13, 0.), Vec3::new(0.17, 0.13, 0.17), flat, 0xe8c36a);
        piece(base, Vec3::new(-0.5, TABLE + 0.01, 0.05), Vec3::new(0.34, 0.02, 0.34), flat, 0x6b5a48);
        piece(base, Vec3::new(-0.5, TABLE + 0.11, 0.05), Vec3::new(0.22, 0.2, 0.22), flat, 0x3d5560);
    }
    // The frame that carries the Loft: posts on stone pads, a beam along
    // each row with a knee brace either side of every post, and joists
    // across.
    let (first, last) = (POSTS_X[0], POSTS_X[POSTS_X.len() - 1]);
    for y in POSTS_Y {
        for x in POSTS_X {
            let base = surface(x, y);
            piece(base, Vec3::new(0., 0.08, 0.), Vec3::new(0.62, 0.16, 0.62), flat, 0x7b7d7c);
            piece(base, Vec3::new(0., HEAD / 2., 0.), Vec3::new(0.3, HEAD, 0.3), flat, TIMBER);
            for side in [-1., 1.] {
                if (x + side * 1.).abs() > last {
                    continue;
                }
                piece(
                    base,
                    Vec3::new(side * 0.62, HEAD - 0.72, 0.),
                    Vec3::new(1.5, 0.16, 0.16),
                    Quat::from_rotation_z(side * std::f32::consts::FRAC_PI_4),
                    TIMBER,
                );
            }
        }
        let base = surface(0., y);
        piece(base, Vec3::new(0., HEAD - 0.15, 0.), Vec3::new(last - first + 0.5, 0.3, 0.26), flat, TIMBER);
    }
    let (near, far) = (POSTS_Y[0], POSTS_Y[POSTS_Y.len() - 1]);
    let bays = 12;
    for n in 0..=bays {
        let x = first + (last - first) * n as f32 / bays as f32;
        let base = surface(x, 0.);
        piece(base, Vec3::new(0., HEAD + 0.1, 0.), Vec3::new(0.14, 0.2, far - near + 0.5), flat, JOIST);
    }
    // Boards under the frame; the open ends of the yard stay bare ground.
    let courses = 38;
    let width = (far - near + 0.9) / courses as f32;
    for n in 0..courses {
        let y = near - 0.45 + width * (n as f32 + 0.5);
        let base = surface(0., y);
        piece(
            base,
            Vec3::new(0., 0.005, 0.),
            Vec3::new(last - first + 0.9, 0.03, width - 0.03),
            flat,
            FLOORING[(n * 7 / 3) % 2],
        );
    }
    let bowl: Handle<Scene> = server.load("models/tango/food/meal_bowl.glb#Scene0");
    for k in 0..HALL_YARD_PLACES {
        let Some(([tx, ty], [ox, oy])) = place(k) else { continue };
        let base = surface(tx as f32, ty as f32);
        // On the near board, in front of the sitter.
        let at = Vec3::new(ox as f32, TABLE, oy.signum() as f32 * 0.24);
        commands.spawn((
            Serving(k),
            SceneRoot(bowl.clone()),
            Transform::from_translation(base + turn * at)
                .with_rotation(turn * Quat::from_rotation_y(k as f32 * 1.7))
                .with_scale(Vec3::splat(1.3)),
            Visibility::Hidden,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_is_a_seat_at_a_bench_clear_of_the_frame() {
        let half = HALL_YARD_OFFSETS.len() / 2;
        for k in 0..HALL_YARD_PLACES {
            let ([tx, ty], [dx, dy]) = place(k).unwrap();
            // Seats come in pairs facing each other across the board.
            let (_, [ox, oy]) = place(k ^ 1).unwrap();
            assert_eq!((ox, oy), (dx, -dy), "seat {k} has nobody across from it");
            assert!((0.7..0.95).contains(&dy.abs()));
            // Nobody sits in a post, and the benches stay inside the yard.
            let (x, y) = (tx + dx, ty + dy);
            assert!(x.abs() < 17. && y.abs() < 22.5);
            for px in POSTS_X {
                for py in POSTS_Y {
                    assert!((x - f64::from(px)).hypot(y - f64::from(py)) > 1.2);
                }
            }
            // Neighbours on a bench have elbow room.
            for other in (0..HALL_YARD_PLACES).filter(|&o| o != k) {
                let ([ux, uy], [ex, ey]) = place(other).unwrap();
                assert!((x - ux - ex).hypot(y - uy - ey) >= 1.25);
            }
        }
        assert_eq!(half * 2, HALL_YARD_OFFSETS.len());
        assert!(place(HALL_YARD_PLACES).is_none());
    }
}
