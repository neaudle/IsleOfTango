//! The wild places residents walk out to (a ridge trail, a meadow, two bits of
//! coast): the kernel keeps them as ordinary rooms, so the preview only has to
//! furnish them. Everything here is local decor around a real room.
use crate::Feed;
use crate::scene::{center, color};
use bevy::prelude::*;

const FRUIT_MARKERS: usize = 36;

/// Use the last leg of the walk so the post marks the arrival side, not north.
fn trail_marker(at: Vec3, from: Vec3) -> Vec3 {
    let toward = Vec3::new(from.x - at.x, 0., from.z - at.z)
        .try_normalize()
        .unwrap_or(Vec3::Z);
    let side = Vec3::new(toward.z, 0., -toward.x);
    toward * 10. + side * 4.5
}

#[derive(Component)]
pub(crate) struct WildFruit {
    resource: usize,
    rank: usize,
    capacity: usize,
}

fn visible_markers(remaining: usize, capacity: usize) -> usize {
    if capacity == 0 {
        return 0;
    }
    (remaining.min(capacity) as u128 * FRUIT_MARKERS as u128).div_ceil(capacity as u128) as usize
}

pub(crate) fn fruit_stock(feed: Res<Feed>, mut fruit: Query<(&WildFruit, &mut Visibility)>) {
    for (marker, mut visibility) in &mut fruit {
        let count = feed
            .view
            .resources
            .get(marker.resource)
            .map_or(0, |stock| visible_markers(stock.source, marker.capacity));
        let next = if marker.rank < count {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trail_marker_sits_beside_each_real_approach() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        let mut found = 0;
        for town in &d.settlements {
            let Some(key) = &town.trail else { continue };
            let j = d.rooms.iter().position(|r| &r.key == key).unwrap();
            let at = center(&d.rooms[j]);
            let from = crate::scene::world(d.anchor(d.rooms[j].parent));
            let toward = (from - at).with_y(0.).normalize();
            let mark = trail_marker(at, from);
            assert!((mark.dot(toward) - 10.).abs() < 0.001, "{key}");
            assert!(
                ((mark - 10. * toward).length() - 4.5).abs() < 0.001,
                "{key}"
            );
            found += 1;
        }
        assert!(found >= 3);
    }

    #[test]
    fn fruit_markers_are_bounded_and_monotonic() {
        assert_eq!(visible_markers(0, 400), 0);
        assert_eq!(visible_markers(1, 400), 1);
        assert_eq!(visible_markers(200, 400), 18);
        assert_eq!(visible_markers(450, 400), 36);
        assert_eq!(visible_markers(40, 0), 0);
        let mut ranks: Vec<_> = (0..FRUIT_MARKERS).map(|n| n * 13 % FRUIT_MARKERS).collect();
        ranks.sort();
        assert_eq!(ranks, (0..FRUIT_MARKERS).collect::<Vec<_>>());
    }

    #[test]
    fn a_real_berry_harvest_reduces_fruit_markers() {
        let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let resource = sim
            .state()
            .data
            .resources
            .iter()
            .position(|r| r.key == "wild-berries")
            .unwrap();
        let limit = sim.state().data.resources[resource].limit;
        let mut previous = sim.state().resources[resource];
        let mut prior_harvest = sim.state().stats.harvested[resource];
        for minute in (10..=14 * 1440).step_by(10) {
            sim.advance(minute);
            let stock = sim.state().resources[resource];
            let (a, b) = (
                visible_markers(previous.source, limit),
                visible_markers(stock.source, limit),
            );
            let harvested = sim.state().stats.harvested[resource];
            if harvested > prior_harvest && b < a {
                eprintln!(
                    "seed 42, meadow: minute {} stocked {} kg ({} markers), minute {} stocked {} kg ({} markers)",
                    minute - 10,
                    previous.source,
                    a,
                    minute,
                    stock.source,
                    b
                );
                return;
            }
            prior_harvest = harvested;
            previous = stock;
        }
        panic!("a real berry harvest should visibly reduce the fruit");
    }
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let d = &feed.data;
    let cube = meshes.add(Cuboid::default());
    let rock = meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap());
    let log = meshes.add(Cylinder::new(0.5, 1.0));
    let mut paint = |c: u32| materials.add(color(c));
    let (leaf, fruit) = (paint(0x3f6b3a), paint(0xb23a3a));
    let (wood, stone, drift, post) = (
        paint(0x8b6b4a),
        paint(0x7b8078),
        paint(0xb9ab94),
        paint(0x5b4636),
    );
    let waymark = paint(0xb66f44);
    let wall_cap = paint(0x646b66);
    for t in &d.settlements {
        for (key, shore) in [(&t.trail, false), (&t.shore, true)] {
            let Some(j) = key
                .as_ref()
                .and_then(|k| d.rooms.iter().position(|r| &r.key == k))
            else {
                continue;
            };
            let r = &d.rooms[j];
            if r.building != "outside" || r.private {
                continue;
            }
            let berry_stock = d
                .resources
                .iter()
                .enumerate()
                .find(|(_, x)| x.work == j && x.key == "wild-berries");
            let at = center(r);
            let yaw = Quat::from_rotation_y(d.yaw(j) as f32);
            let mut put =
                |m: &Handle<Mesh>, mat: &Handle<StandardMaterial>, p: Vec3, q: Quat, s: Vec3| {
                    let mut position = at + yaw * p;
                    if !shore {
                        position.y = feed
                            .ground
                            .kernel
                            .height(position.x as f64, position.z as f64)
                            as f32
                            + p.y;
                    }
                    commands.spawn((
                        Mesh3d(m.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform {
                            translation: position,
                            rotation: yaw * q,
                            scale: s,
                        },
                    ));
                };
            let id = Quat::IDENTITY;
            // Mark the last approach, offset from the walking line.
            let marker = if shore {
                Vec3::new(14., 0., -10.)
            } else {
                yaw.inverse() * trail_marker(at, crate::scene::world(d.anchor(r.parent)))
            };
            put(
                &cube,
                &post,
                marker + Vec3::Y * 1.2,
                id,
                Vec3::new(0.3, 2.4, 0.3),
            );
            put(
                &cube,
                if shore { &wood } else { &waymark },
                marker + Vec3::Y * 2.1,
                id,
                Vec3::new(2.0, 0.6, 0.15),
            );
            // A bench to sit on and look from.
            put(
                &cube,
                &wood,
                Vec3::new(-10., 0.45, 9.),
                id,
                Vec3::new(4., 0.25, 1.1),
            );
            put(
                &cube,
                &post,
                Vec3::new(-11.4, 0.2, 9.),
                id,
                Vec3::new(0.3, 0.4, 0.9),
            );
            put(
                &cube,
                &post,
                Vec3::new(-8.6, 0.2, 9.),
                id,
                Vec3::new(0.3, 0.4, 0.9),
            );
            if shore {
                // Driftwood logs and stones thrown up by the tide.
                for (k, (x, z, a)) in [(-4., -9., 0.3), (3., -11., -0.5), (9., 8., 1.1)]
                    .into_iter()
                    .enumerate()
                {
                    put(
                        &log,
                        &drift,
                        Vec3::new(x, 0.3, z),
                        Quat::from_rotation_y(a)
                            * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                        Vec3::new(0.5 + k as f32 * 0.1, 5. + k as f32, 0.5),
                    );
                }
                for (x, z) in [(-14., -2.), (12., 2.), (6., 11.)] {
                    put(
                        &rock,
                        &stone,
                        Vec3::new(x, 0.3, z),
                        id,
                        Vec3::new(2.4, 1.0, 1.8),
                    );
                }
            } else {
                // A worn gravel patch makes the rest stop a place, not a row of props.
                put(
                    &rock,
                    &stone,
                    Vec3::new(-10.1, 0.035, 9.55),
                    id,
                    Vec3::new(10.2, 0.14, 5.7),
                );
                // A low dry-stone windbreak gives the bench a sheltered side.
                // Leave the ends open and the trail itself clear.
                for course in 0..3 {
                    for i in if course == 2 { 1..5 } else { 0..6 } {
                        let x = -14.3 + i as f32 * 1.55 + course as f32 * 0.46;
                        let z = 11.2 - if i == 0 || i == 5 { 0.48 } else { 0. };
                        let a = (i * 7 + course * 3) as f32 * 0.53;
                        put(
                            &rock,
                            if course == 0 { &stone } else { &wall_cap },
                            Vec3::new(x, 0.25 + course as f32 * 0.43, z),
                            Quat::from_rotation_y(a),
                            Vec3::new(1.85, 0.68, 1.27 + (i % 3) as f32 * 0.12),
                        );
                    }
                }
                // A cairn on the high ground.
                for (k, s) in [2.6, 1.9, 1.2].into_iter().enumerate() {
                    put(
                        &rock,
                        &stone,
                        Vec3::new(0., 0.5 + k as f32 * 1.1, -4.),
                        Quat::from_rotation_y(k as f32),
                        Vec3::new(s, 1.2, s),
                    );
                }
            }
            if let Some((resource, berries)) = berry_stock {
                // Keep these anchored to the same world ground as the picker.
                let place = |local: Vec3| {
                    let mut p = at + yaw * local;
                    p.y = feed.ground.kernel.height(p.x as f64, p.z as f64) as f32 + local.y;
                    p
                };
                let count = feed
                    .view
                    .resources
                    .get(resource)
                    .map_or(0, |stock| visible_markers(stock.source, berries.limit));
                for k in 0..9 {
                    let (a, rad) = (k as f32 * 2.4, 8. + (k % 3) as f32 * 4.);
                    let p = Vec3::new(a.cos() * rad * 1.5, 0.7, a.sin() * rad * 0.9 - 3.);
                    commands.spawn((
                        Mesh3d(rock.clone()),
                        MeshMaterial3d(leaf.clone()),
                        Transform::from_translation(place(p))
                            .with_rotation(yaw * Quat::from_rotation_y(a))
                            .with_scale(Vec3::new(3.0, 1.45, 2.6)),
                    ));
                    for f in 0..4 {
                        let rank = (k * 4 + f) * 13 % FRUIT_MARKERS;
                        let o = Vec3::new(
                            ((f * 3 + k) % 5) as f32 * 0.5 - 1.,
                            0.79,
                            ((f + k * 2) % 4) as f32 * 0.5 - 0.7,
                        );
                        let visibility = if rank < count {
                            Visibility::Visible
                        } else {
                            Visibility::Hidden
                        };
                        commands.spawn((
                            WildFruit {
                                resource,
                                rank,
                                capacity: berries.limit,
                            },
                            Mesh3d(rock.clone()),
                            MeshMaterial3d(fruit.clone()),
                            Transform::from_translation(place(p + o)).with_scale(Vec3::splat(0.39)),
                            visibility,
                        ));
                    }
                }
            }
        }
    }
}
