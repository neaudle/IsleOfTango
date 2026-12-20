//! The skiff carrying a resident offshore, under way or stopped to work.
use crate::{
    bridge::{Feed, Pose},
    sample_pose,
    scene::color,
};
use bevy::prelude::*;
use sim_core::{Act, Content, Portal};

#[derive(Component)]
pub(crate) struct Skiff(usize);

#[derive(Component)]
pub(crate) struct Wake;

fn on_leg(d: &Content, a: &Pose) -> bool {
    if a.act != Act::Travel {
        return false;
    }
    let from = &d.rooms[a.room];
    let to = &d.rooms[a.target];
    (matches!(from.portal, Portal::Sea) && from.parent == a.target)
        || (matches!(to.portal, Portal::Sea) && to.parent == a.room)
}
pub(crate) fn on_sea_leg(d: &Content, a: &Pose) -> bool {
    a.boat.is_some() && (on_leg(d, a) || matches!(d.rooms[a.room].portal, Portal::Sea))
}

/// Display berths at a shared offshore room. Use the same offset at the
/// end of the approach so hulls and their sailors stay together.
pub(crate) fn offshore_offset(serial: u32) -> Vec3 {
    let angle = (serial % 8) as f32 * std::f32::consts::FRAC_PI_4;
    Vec3::new(angle.cos(), 0., angle.sin()) * 10.
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let model = server.load("models/tango/skiff.glb#Scene0");
    let cube = meshes.add(Cuboid::default());
    let hull = mats.add(color(0x704a35));
    let trim = mats.add(color(0xd4c4a1));
    let foam = mats.add(color(0xa6c6c5));
    for i in 0..feed.data.people.len() {
        commands
            .spawn((Skiff(i), Transform::default(), Visibility::Hidden))
            .with_children(|c| {
                // The authored skiff is already sized and oriented for this renderer.
                c.spawn((SceneRoot(model.clone()), Transform::default()));
                for (mesh, mat, pos, scale, angle) in [
                    (
                        cube.clone(),
                        hull.clone(),
                        Vec3::new(0., 0.20, 0.),
                        Vec3::new(2.5, 0.55, 5.2),
                        0.,
                    ),
                    (
                        cube.clone(),
                        trim.clone(),
                        Vec3::new(0., 0.53, 0.),
                        Vec3::new(2.7, 0.12, 4.8),
                        0.,
                    ),
                    (
                        cube.clone(),
                        hull.clone(),
                        Vec3::new(0., 0.37, 2.8),
                        Vec3::new(1.8, 0.38, 1.1),
                        0.,
                    ),
                    (
                        cube.clone(),
                        foam.clone(),
                        Vec3::new(-0.9, 0.03, -4.0),
                        Vec3::new(0.12, 0.05, 3.0),
                        -0.32,
                    ),
                    (
                        cube.clone(),
                        foam.clone(),
                        Vec3::new(0.9, 0.03, -4.0),
                        Vec3::new(0.12, 0.05, 3.0),
                        0.32,
                    ),
                ] {
                    let wake = angle != 0.;
                    let mut part = c.spawn((
                        Mesh3d(mesh),
                        MeshMaterial3d(mat),
                        Transform::from_translation(pos)
                            .with_rotation(Quat::from_rotation_y(angle))
                            .with_scale(scale),
                    ));
                    // The box hull stands in only until the model loads.
                    if wake {
                        part.insert(Wake);
                    } else {
                        part.insert(crate::kenney::Stand(model.clone()));
                    }
                }
            });
    }
}
fn display(d: &Content, a: &Pose) -> (bool, bool) {
    let afloat = on_sea_leg(d, a);
    (afloat, afloat && on_leg(d, a))
}

pub fn update(
    feed: Res<Feed>,
    mut boats: Query<(&Skiff, &Children, &mut Transform, &mut Visibility), Without<Wake>>,
    mut wakes: Query<&mut Visibility, (With<Wake>, Without<Skiff>)>,
) {
    for (Skiff(i), children, mut tr, mut vis) in &mut boats {
        let (afloat, making_wake) = display(&feed.data, &feed.view.poses[*i]);
        *vis = if afloat {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if !afloat {
            continue;
        }
        let (point, heading, _) = sample_pose(&feed, *i);
        tr.translation = point;
        // At anchor keep the heading from the last leg, rather than snapping north.
        if let Some(heading) = heading {
            tr.rotation = Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - heading) as f32);
        }
        for child in children.iter() {
            if let Ok(mut wake) = wakes.get_mut(child) {
                *wake = if making_wake {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}

#[test]
fn seed_42_tracks_only_actual_sea_transit_in_both_directions() {
    use crate::bridge::Frame;
    use sim_core::{Sim, VILLAGE};
    let mut sim = Sim::new(42, VILLAGE);
    let mut outbound = false;
    let mut inbound = false;
    let mut ashore = false;
    let mut legs = Vec::new();
    for minute in 0..(10 * 1440) {
        sim.advance(minute);
        let frame = Frame::read(&sim, 0);
        let d = &sim.state().data;
        for (person, a) in frame.poses.iter().enumerate() {
            if on_leg(d, a) {
                assert_eq!(a.act, Act::Travel);
                assert!(a.start <= minute && minute < a.end);

                if matches!(d.rooms[a.target].portal, Portal::Sea) {
                    if !outbound {
                        legs.push((minute, person));
                        outbound = true;
                    }
                } else if !inbound {
                    legs.push((minute, person));
                    inbound = true;
                }
            } else if a.act != Act::Travel && !matches!(d.rooms[a.room].portal, Portal::Sea) {
                ashore = true;
            }
        }
        if outbound && inbound && ashore {
            break;
        }
    }
    assert!(outbound && inbound && ashore);
    for (minute, person) in legs {
        let feed = Feed::at(42, minute);
        assert_eq!(
            crate::panel::transit_activity(&feed, person),
            Some("Sailing")
        );
        assert!(!sample_pose(&feed, person).2, "no walking gait aboard");
    }
}

#[test]
fn seed_42_pose_uses_wet_berth_and_has_no_skiff_before_departure() {
    use crate::bridge::Frame;
    use sim_core::{Sim, VILLAGE};
    // Find, rather than assume, a crossing: the first two residents seen on a
    // sea leg (at the minute of their sighting) and the minute before the first
    // of them sets out.
    let mut sim = Sim::new(42, VILLAGE);
    let mut seen: Vec<(u64, usize)> = vec![];
    for minute in 0..(10 * 1440) {
        sim.advance(minute);
        let frame = Frame::read(&sim, 0);
        for (person, pose) in frame.poses.iter().enumerate() {
            if on_leg(&sim.state().data, pose)
                && !seen.iter().any(|&(_, p)| p == person)
                && seen.len() < 2
            {
                seen.push((minute, person));
            }
        }
        if seen.len() == 2 {
            break;
        }
    }
    assert_eq!(seen.len(), 2, "two residents are seen crossing in ten days");
    let (first, who) = seen[0];
    let before = Feed::at(42, first - 1);
    assert!(!on_leg(&before.data, &before.view.poses[who]));
    for (minute, person) in seen {
        let feed = Feed::at(42, minute);
        let pose = &feed.view.poses[person];
        assert_eq!(display(&feed.data, pose), (true, true));
        let t = (minute - pose.start) as f64 / (pose.end - pose.start) as f64;
        let (actual, actual_heading, walking) = sample_pose(&feed, person);
        let from_sea = matches!(feed.data.rooms[pose.room].portal, Portal::Sea);
        let (land, sea) = if from_sea {
            (pose.target, pose.room)
        } else {
            (pose.room, pose.target)
        };
        if let Some(pier) = feed.fleet.piers.room(land) {
            let dock = pier.head() - Vec3::X * 7.;
            let offshore = crate::world(feed.data.anchor(sea));
            assert!(actual_heading.is_some());
            if t == 0. && !from_sea {
                assert!(actual.xz().distance(dock.xz()) < 0.001);
            }
            for i in 0..=80 {
                let pos = dock.lerp(offshore, i as f32 / 80.);
                let g = crate::terrain::surface(&feed.ground, pos.x as f64, pos.z as f64);
                assert!(
                    g < crate::water::LEVEL as f64,
                    "skiff grounds at {pos:?}, depth {g}"
                );
            }
        } else {
            let (expected, heading) = feed.data.leg(pose.room, pose.target).sample(t);
            assert!((actual.x as f64 - expected[0]).abs() < 0.01);
            assert!((actual.z as f64 - expected[1]).abs() < 0.01);
            assert_eq!(actual_heading, Some(heading));
        }
        assert_eq!(actual.y, -2.7);
        assert!(!walking);
    }
}

#[test]
fn offshore_workers_remain_visible_with_their_vessel() {
    use crate::bridge::Frame;
    use sim_core::{Sim, VILLAGE};
    let mut sim = Sim::new(42, VILLAGE);
    for minute in (0..10 * 1440).step_by(10) {
        sim.advance(minute);
        let frame = Frame::read(&sim, 0);
        for (id, a) in frame.poses.iter().enumerate() {
            if a.act == Act::Work && matches!(sim.state().data.rooms[a.room].portal, Portal::Sea) {
                assert!(a.boat.is_some());
                assert_eq!(display(&sim.state().data, a), (true, false));
                eprintln!("Offshore work: seed 42, minute {minute}, resident {id}");
                return;
            }
        }
    }
    panic!("no offshore work observed");
}
