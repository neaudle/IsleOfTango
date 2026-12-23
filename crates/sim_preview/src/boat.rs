//! One hull per vessel, placed from its current voyage or room.
use crate::{bridge::Feed, sample_pose, scene::color};
use bevy::prelude::*;

pub(crate) mod crew;
pub(crate) mod crosswind;

#[derive(Component)]
pub(crate) struct Skiff(u32);

#[derive(Component)]
pub(crate) struct Wake;

#[derive(Component)]
pub(crate) struct CatchCrate;

#[derive(Component)]
pub(crate) struct Painter;

/// Display berths at a shared offshore room. Use the same offset at the
/// end of the approach so hulls and their sailors stay together.
pub(crate) fn offshore_offset(serial: u32) -> Vec3 {
    let angle = (serial % 8) as f32 * std::f32::consts::FRAC_PI_4;
    Vec3::new(angle.cos(), 0., angle.sin()) * 10.
}

pub(crate) const HARBOUR_HEADING: f32 = 0.;

fn home_rank(feed: &Feed, room: usize, serial: u32) -> Option<usize> {
    feed.data
        .things
        .iter()
        .enumerate()
        .filter(|(_, boat)| boat.at == room && feed.data.thing_kinds[boat.kind].key == "work-skiff")
        .position(|(index, _)| index as u32 == serial)
}

fn harbour_mooring(feed: &Feed, serial: u32) -> Option<(Vec3, Vec3)> {
    let room = feed.data.things.get(serial as usize)?.at;
    feed.fleet
        .piers
        .room(room)?
        .harbour_mooring(home_rank(feed, room, serial)?)
}

pub(crate) fn is_bay_fishing_boat(feed: &Feed, serial: u32) -> bool {
    feed.data
        .things
        .get(serial as usize)
        .is_some_and(|boat| matches!(boat.key.as_str(), "bay-eider" | "bay-auklet"))
}

// The authored fishing hull's open sole, measured from its keel.
const FISHING_SOLE: f32 = 0.42;

pub(crate) fn crew_height(feed: &Feed, serial: u32) -> f32 {
    if is_bay_fishing_boat(feed, serial) {
        FISHING_SOLE - DRAFT
    } else {
        0.5
    }
}

/// Authored boats keep their place in the row while they are away.
pub(crate) fn work_berth(feed: &Feed, room: usize, serial: u32) -> Option<Vec3> {
    let slots = feed.fleet.piers.island_slots(room);
    let rank = home_rank(feed, room, serial)?;
    if let Some(port) = feed.fleet.piers.room(room) {
        return port.harbour_mooring(rank).map(|(slot, _)| slot);
    }
    slots
        .get(rank)
        .copied()
        .or_else(|| feed.fleet.piers.crosswind_slots(room).nth(rank))
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    commands.insert_resource(SkiffArt {
        model: server.load("models/tango/skiff.glb#Scene0"),
        fishing: server.load("models/tango/harbor/fishing_boat.glb#Scene0"),
        cube: meshes.add(Cuboid::default()),
        cargo: server.load("models/tango/tools/fish_basket.glb#Scene0"),
        foam: mats.add(color(0xa6c6c5)),
        rope: mats.add(color(0x9e8967)),
    });
    let timber = mats.add(color(0x574639));
    let ladder = meshes.add(Cuboid::default());
    for room in 0..feed.data.rooms.len() {
        for slot in feed.fleet.piers.island_slots(room) {
            let edge = slot.with_z(slot.z + 1.85);
            let top = crate::scene::deck_top();
            for x in [-0.48, 0.48] {
                commands.spawn((
                    Mesh3d(ladder.clone()),
                    MeshMaterial3d(timber.clone()),
                    Transform::from_translation(edge + Vec3::new(x, top - 2.1, 0.))
                        .with_scale(Vec3::new(0.14, 4.5, 0.18)),
                ));
            }
            for rung in 0..=10 {
                commands.spawn((
                    Mesh3d(ladder.clone()),
                    MeshMaterial3d(timber.clone()),
                    Transform::from_translation(edge.with_y(top - rung as f32 * 0.4))
                        .with_scale(Vec3::new(1.04, 0.11, 0.18)),
                ));
            }
        }
    }
}

#[derive(Resource)]
pub(crate) struct SkiffArt {
    model: Handle<Scene>,
    fishing: Handle<Scene>,
    cube: Handle<Mesh>,
    cargo: Handle<Scene>,
    foam: Handle<StandardMaterial>,
    rope: Handle<StandardMaterial>,
}

fn location(
    feed: &Feed,
    seconds: f32,
    vessel: &sim_core::ThingRecord,
) -> Option<(Transform, bool, bool, Option<Vec3>)> {
    if let Some(voyage) = feed.view.vessel_voyage(vessel.serial) {
        let (point, heading, _) = sample_pose(feed, voyage.crew);
        let mut tr = Transform::from_translation(
            point - Vec3::Y * (crew_height(feed, vessel.serial) + DRAFT),
        );
        if let Some(heading) = heading {
            tr.rotation = Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - heading) as f32);
        }
        return Some((tr, voyage.underway(), voyage.catch_kg > 0, None));
    }
    let sim_core::Place::Room(room) = vessel.place else {
        return None;
    };
    if feed.data.thing_kinds[vessel.kind].key != "work-skiff" {
        return None;
    }
    let slot = work_berth(feed, room, vessel.serial);
    let crosswind = feed
        .fleet
        .piers
        .crosswind
        .is_some_and(|pier| pier.room == room);
    let transform = if let Some(slot) = slot {
        moored_pose(
            feed,
            slot,
            vessel.serial,
            seconds,
            if crosswind || feed.fleet.piers.room(room).is_some() {
                HARBOUR_HEADING
            } else {
                -std::f32::consts::FRAC_PI_2
            },
        )
    } else if feed.data.rooms[room].key == "kitt-boatshed" {
        Transform::from_translation(crate::world(feed.data.anchor(room)))
    } else {
        return None;
    };
    Some((transform, false, false, slot))
}

const DRAFT: f32 = 0.28;

pub(crate) fn moored_pose(
    feed: &Feed,
    slot: Vec3,
    serial: u32,
    seconds: f32,
    heading: f32,
) -> Transform {
    let phase = seconds * 1.15 + serial as f32 * 1.7;
    let chop = (crate::water::wind_kmh(feed) / 50.).clamp(0.05, 1.);
    let heave = (0.035 + 0.09 * chop) * phase.sin();
    let surge = 0.22 * (phase * 0.8).sin();
    let sway = 0.16 * phase.cos();
    let yaw = heading + 0.035 * phase.sin();
    Transform::from_xyz(
        slot.x + surge,
        crate::water::surface_height(feed.view.minute) - DRAFT + heave,
        slot.z + sway,
    )
    .with_rotation(Quat::from_euler(
        EulerRot::YXZ,
        yaw,
        0.035 * chop * phase.cos(),
        0.055 * chop * phase.sin(),
    ))
}

pub fn update(
    mut commands: Commands,
    feed: Res<Feed>,
    time: Res<Time>,
    art: Res<SkiffArt>,
    mut boats: Query<(Entity, &Skiff, &Children, &mut Transform), Without<Painter>>,
    mut painters: Query<(&mut Transform, &mut Visibility), With<Painter>>,
    mut parts: Query<
        (&mut Visibility, Has<Wake>),
        (Without<Painter>, Or<(With<Wake>, With<CatchCrate>)>),
    >,
) {
    let mut visible = std::collections::BTreeMap::new();
    for vessel in &feed.view.vessels {
        if let Some(pose) = location(&feed, time.elapsed_secs(), vessel) {
            visible.insert(vessel.serial, pose);
        }
    }
    for (entity, skiff, children, mut transform) in &mut boats {
        let Some((mut next, wake, cargo, slot)) = visible.remove(&skiff.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        // A stopped offshore boat keeps the last heading of its voyage.
        if feed
            .view
            .vessel_voyage(skiff.0)
            .is_some_and(|v| !v.underway())
        {
            next.rotation = transform.rotation;
        }
        *transform = next;
        for child in children.iter() {
            if let Ok((mut line, mut vis)) = painters.get_mut(child) {
                if let Some(slot) = slot {
                    *line = painter(&feed, next, slot, skiff.0);
                }
                *vis = hull_part(slot.is_some());
            }
            if let Ok((mut vis, is_wake)) = parts.get_mut(child) {
                *vis = hull_part(if is_wake { wake } else { cargo });
            }
        }
    }
    for (serial, (transform, wake, cargo, slot)) in visible {
        let harbour_scale = harbour_mooring(&feed, serial).map_or(Vec3::ONE, |(_, scale)| scale);
        let fishing = is_bay_fishing_boat(&feed, serial);
        let (model, scale, cargo_height) = if fishing {
            (&art.fishing, Vec3::ONE, FISHING_SOLE)
        } else {
            (&art.model, harbour_scale, 0.36)
        };
        commands
            .spawn((Skiff(serial), transform, Visibility::Inherited))
            .with_children(|c| {
                c.spawn((SceneRoot(model.clone()), Transform::from_scale(scale)));
                c.spawn((
                    Painter,
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(art.rope.clone()),
                    slot.map_or(Transform::default(), |slot| {
                        painter(&feed, transform, slot, serial)
                    }),
                    hull_part(slot.is_some()),
                ));
                c.spawn((
                    CatchCrate,
                    SceneRoot(art.cargo.clone()),
                    Transform::from_xyz(0., cargo_height, -1.4).with_scale(Vec3::splat(1.65)),
                    hull_part(cargo),
                ));
                for side in [-1., 1.] {
                    c.spawn((
                        Wake,
                        Mesh3d(art.cube.clone()),
                        MeshMaterial3d(art.foam.clone()),
                        Transform::from_xyz(side * 0.9, DRAFT + 0.03, -4.)
                            .with_rotation(Quat::from_rotation_y(side * 0.32))
                            .with_scale(Vec3::new(0.12, 0.05, 3.)),
                        hull_part(wake),
                    ));
                }
            });
    }
}

fn painter(feed: &Feed, hull: Transform, slot: Vec3, serial: u32) -> Transform {
    let harbour = harbour_mooring(feed, serial).filter(|(home, _)| *home == slot);
    let bow = if is_bay_fishing_boat(feed, serial) {
        Vec3::new(0., 1.42, 3.38)
    } else {
        Vec3::new(0., 0.83, 1.95 * harbour.map_or(1., |(_, scale)| scale.z))
    };
    let forward = hull.rotation * Vec3::Z;
    let edge = if harbour.is_some() {
        Vec3::new(-2.55, 0., 2.55)
    } else if forward.z.abs() > 0.8 {
        Vec3::new(crosswind::cleat_offset(), 0.10, 2.55)
    } else {
        Vec3::new(-0.48, 0., 1.85)
    };
    let post = slot.with_y(crate::scene::deck_top() + 0.12) + edge;
    let end = hull.rotation.inverse() * (post - hull.translation);
    let span = end - bow;
    Transform::from_translation(bow.midpoint(end))
        .with_rotation(Quat::from_rotation_arc(Vec3::Z, span.normalize()))
        .with_scale(Vec3::new(0.055, 0.055, span.length()))
}

fn hull_part(visible: bool) -> Visibility {
    if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

#[cfg(test)]
fn display(a: &crate::bridge::Pose) -> (bool, bool) {
    a.voyage.map_or((false, false), |v| (true, v.underway()))
}

#[cfg(test)]
fn underway(a: &crate::bridge::Pose) -> Option<sim_core::Voyage> {
    a.voyage.filter(|v| v.underway())
}

#[test]
fn seed_42_tracks_only_actual_sea_transit_in_both_directions() {
    use crate::bridge::Frame;
    use sim_core::{Act, Portal, Sim, VILLAGE, VoyageStage};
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
            if let Some(v) = underway(a) {
                assert_eq!(a.act, Act::Travel);
                assert!(a.start <= minute && minute < a.end);
                assert_eq!(v.crew, person);
                if v.stage == VoyageStage::Outbound {
                    assert_eq!((a.room, a.target), (v.harbor, v.water));
                    if !outbound {
                        legs.push((minute, person));
                        outbound = true;
                    }
                } else {
                    assert_eq!((a.room, a.target), (v.water, v.harbor));
                    if !inbound {
                        legs.push((minute, person));
                        inbound = true;
                    }
                }
            } else if a.act != Act::Travel && !matches!(d.rooms[a.room].portal, Portal::Sea) {
                assert!(a.voyage.is_none(), "ashore is never afloat");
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
    use sim_core::{Sim, VILLAGE, VoyageStage};
    // Find, rather than assume, a crossing: the first two residents seen on a
    // sea leg (at the minute of their sighting) and the minute before the first
    // of them sets out.
    let mut sim = Sim::new(42, VILLAGE);
    let mut seen: Vec<(u64, usize)> = vec![];
    for minute in 0..(10 * 1440) {
        sim.advance(minute);
        let frame = Frame::read(&sim, 0);
        for (person, pose) in frame.poses.iter().enumerate() {
            if underway(pose).is_some() && !seen.iter().any(|&(_, p)| p == person) && seen.len() < 2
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
    assert!(underway(&before.view.poses[who]).is_none());
    for (minute, person) in seen {
        let feed = Feed::at(42, minute);
        let pose = &feed.view.poses[person];
        assert_eq!(display(pose), (true, true));
        let v = pose.voyage.unwrap();
        let t = (minute - pose.start) as f64 / (pose.end - pose.start) as f64;
        let (actual, actual_heading, walking) = sample_pose(&feed, person);
        let from_sea = v.stage == VoyageStage::Returning;
        let (land, sea) = (v.harbor, v.water);
        if let Some(berth) = work_berth(&feed, land, v.boat)
            && let Some(channel) = feed.fleet.piers.crosswind_leg(
                land,
                berth,
                feed.data.rooms[sea].trail[1],
                feed.data.anchor(sea),
            )
        {
            let (point, _) = channel.sample(if from_sea { 1. - t } else { t });
            let expected = crate::world(point)
                + offshore_offset(v.boat) * (if from_sea { 1. - t } else { t } as f32).powi(8);
            assert!(actual.xz().distance(expected.xz()) < 0.01);
        } else if let Some(pier) = feed.fleet.piers.room(land) {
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
        assert_eq!(
            actual.y,
            crate::water::surface_height(minute) + crew_height(&feed, v.boat)
        );
        assert!(!walking);
    }
}

#[test]
fn offshore_workers_remain_visible_with_their_vessel() {
    use crate::bridge::Frame;
    use sim_core::{Act, Portal, Sim, VILLAGE, VoyageStage};
    let mut sim = Sim::new(42, VILLAGE);
    for minute in (0..10 * 1440).step_by(10) {
        sim.advance(minute);
        let frame = Frame::read(&sim, 0);
        for (id, a) in frame.poses.iter().enumerate() {
            if a.act == Act::Work && matches!(sim.state().data.rooms[a.room].portal, Portal::Sea) {
                let v = a.voyage.expect("an offshore worker is aboard");
                assert_eq!(v.stage, VoyageStage::Working);
                assert_eq!(Some(v.boat), sim.get(id).boat);
                assert_eq!(display(a), (true, false));
                eprintln!("Offshore work: seed 42, minute {minute}, resident {id}");
                return;
            }
        }
    }
    panic!("no offshore work observed");
}

#[test]
fn kittiwake_skiffs_have_distinct_wet_berths_through_the_tide() {
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 0);
    let landing = feed
        .data
        .rooms
        .iter()
        .position(|r| r.key == "kitt-landing")
        .unwrap();
    let ferry = feed.data.rooms[landing].parent;
    let slots = feed.fleet.piers.island_slots(landing);
    assert_eq!(slots.len(), 2);
    let boats: Vec<_> = feed
        .view
        .vessels
        .iter()
        .filter_map(|v| work_berth(&feed, landing, v.serial).map(|slot| (v, slot)))
        .collect();
    assert_eq!(boats.len(), 2);
    assert!(boats[0].1.distance(boats[1].1) >= 10.);
    for (boat, slot) in boats {
        assert_eq!(boat.place, sim_core::Place::Room(landing));
        assert!(slot.z < crate::ferry::berth(&feed.data, &feed.fleet.piers, ferry).z - 12.);
        for x in -4..=4 {
            for z in -2..=2 {
                let bottom = crate::terrain::surface(
                    &feed.ground,
                    f64::from(slot.x) + f64::from(x),
                    f64::from(slot.z) + f64::from(z),
                );
                assert!(bottom < f64::from(crate::water::LEVEL) - 1.2);
            }
        }
        for seconds in 0..20 {
            let pose = moored_pose(
                &feed,
                slot,
                boat.serial,
                seconds as f32,
                -std::f32::consts::FRAC_PI_2,
            );
            let immersion = crate::water::surface_height(feed.view.minute) - pose.translation.y;
            assert!((0.15..0.41).contains(&immersion));
            assert!(pose.translation.xz().distance(slot.xz()) < 0.28);
        }
    }
    assert!(
        feed.data
            .rooms
            .iter()
            .any(|r| r.parent == landing && r.key == "sea-kittiwake-outer-water")
    );
}

#[test]
fn harbour_rows_have_clear_hulls_and_bay_uses_live_vessels() {
    let feed = Feed::at(42, 0);
    for (origin, count) in [(0., 6), (20000., 5)] {
        let port = feed.fleet.piers.origin(origin).unwrap();
        let row: Vec<_> = (0..count)
            .map(|rank| port.harbour_mooring(rank).unwrap())
            .collect();
        assert_eq!(row.iter().filter(|(_, scale)| scale.z > 1.).count(), 2);
        for &(slot, scale) in &row {
            // Allow the hulls to surge, sway and yaw at their moorings.
            assert!(slot.x - port.shore.x > crate::scene::PIER_WIDTH / 2. + 1.7);
            assert!(slot.z + 2.6 * scale.z + 0.5 < port.head().z);
        }
        for pair in row.windows(2) {
            let [(a, a_scale), (b, b_scale)] = pair else {
                unreachable!()
            };
            assert!(b.z - a.z > 2.6 * (a_scale.z + b_scale.z) + 1.);
        }
        for (rank, (_, scale)) in row.iter().enumerate() {
            let serial = feed
                .data
                .things
                .iter()
                .enumerate()
                .filter(|(_, boat)| {
                    boat.at == port.room && feed.data.thing_kinds[boat.kind].key == "work-skiff"
                })
                .nth(rank)
                .map(|(serial, _)| serial);
            if !port.reach {
                assert_eq!(
                    is_bay_fishing_boat(&feed, serial.expect("live Bay berth") as u32),
                    scale.z > 1.,
                );
            } else if let Some(serial) = serial {
                assert!(!is_bay_fishing_boat(&feed, serial as u32));
            }
        }
        if !port.reach {
            let mut live: Vec<_> = feed
                .view
                .vessels
                .iter()
                .filter(|boat| boat.place == sim_core::Place::Room(port.room))
                .filter_map(|boat| location(&feed, 0., boat).and_then(|(_, _, _, slot)| slot))
                .collect();
            live.sort_by(|a, b| a.z.total_cmp(&b.z));
            assert_eq!(live, row.iter().map(|(slot, _)| *slot).collect::<Vec<_>>());
        }
    }
}
