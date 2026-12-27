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
    let Some(rank) = home_rank(feed, room, serial) else {
        // A skiff from another harbour that has come in here rafts up too.
        let berths = feed.fleet.piers.crosswind_slots(room).count();
        let lying_here = |serial: u32| feed.view.vessels.iter().any(|vessel| vessel.serial == serial && vessel.place == sim_core::Place::Room(room));
        let index = feed
            .data
            .things
            .iter()
            .enumerate()
            .filter(|(index, boat)| boat.at != room && feed.data.thing_kinds[boat.kind].key == "work-skiff" && lying_here(*index as u32))
            .position(|(index, _)| index as u32 == serial)?;
        let homed = feed.data.things.iter().filter(|boat| boat.at == room && feed.data.thing_kinds[boat.kind].key == "work-skiff").count();
        return rafted(feed, room, berths.max(homed) + index);
    };
    if let Some(port) = feed.fleet.piers.room(room) {
        return port.harbour_mooring(rank).map(|(slot, _)| slot);
    }
    slots
        .get(rank)
        .copied()
        .or_else(|| feed.fleet.piers.crosswind_slots(room).nth(rank))
        .or_else(|| rafted(feed, room, rank))
}

/// Crosswind has more skiffs than berths. The last ones in lie in a
/// neighbour's berth while she is out, and rafted outboard of her when
/// she is home.
fn rafted(feed: &Feed, room: usize, rank: usize) -> Option<Vec3> {
    let berths = feed.fleet.piers.crosswind_slots(room).count();
    let inner = *[2, 4, 1, 3].get(rank.checked_sub(berths)?)?;
    let slot = feed.fleet.piers.crosswind_slots(room).nth(inner)?;
    let home = feed.view.vessels.iter().any(|vessel| {
        vessel.place == sim_core::Place::Room(room)
            && feed.view.vessel_voyage(vessel.serial).is_none()
            && home_rank(feed, room, vessel.serial) == Some(inner)
    });
    Some(if home { slot - Vec3::X * 1.95 } else { slot })
}

/// Whether this boat is lying at her berth in this room just now.
pub(crate) fn lying(feed: &Feed, room: usize, serial: u32) -> bool {
    feed.view.vessel_voyage(serial).is_none()
        && feed.view.vessels.iter().any(|vessel| vessel.serial == serial && vessel.place == sim_core::Place::Room(room))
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
