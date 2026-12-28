//! The plant, doorway indicators and pilot lamps read the same supply as work and windows.

use crate::{
    bridge::{Feed, Frame},
    lights::Glow,
    scene::center,
    style::raw,
    terrain::surface,
};
use bevy::{
    light::NotShadowCaster,
    math::bounding::{Aabb3d, RayCast3d},
    prelude::*,
};
use sim_core::power::{self, Grid, SITE, WORKSHOP};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ServiceState {
    Reached,
    Interrupted,
    Recovering,
}

impl ServiceState {
    pub(crate) fn interrupted(self) -> bool {
        self != Self::Reached
    }
}

pub(crate) fn repair(frame: &Frame) -> Option<(usize, &'static str)> {
    frame.reach_power.workshop_isolated().then_some(())?;
    (0..frame.poses.len())
        .find_map(|person| Some((person, frame.reach_power.repair_activity(person)?)))
}

/// None means this service has no modeled connection to the room.
fn service_reach(grid: &Grid, key: &str, home: bool, repairing: bool) -> Option<ServiceState> {
    let feeder = if home { WORKSHOP } else { key };
    if !power::dependent_room(feeder) {
        return None;
    }
    Some(if grid.room_powered(feeder) {
        ServiceState::Reached
    } else if feeder == WORKSHOP && grid.workshop_isolated() && repairing {
        ServiceState::Recovering
    } else {
        ServiceState::Interrupted
    })
}

pub(crate) fn room_state(feed: &Feed, room: usize, repairing: bool) -> Option<ServiceState> {
    service_reach(
        &feed.view.reach_power,
        &feed.data.rooms[room].key,
        feed.view.home_circuit[room],
        repairing,
    )
}

pub(crate) fn room_label(feed: &Feed, room: usize, state: ServiceState) -> &'static str {
    match state {
        ServiceState::Reached if feed.view.home_circuit[room] => {
            feed.view.reach_power.home_service().label()
        }
        ServiceState::Reached => feed
            .view
            .reach_power
            .room_service(&feed.data.rooms[room].key)
            .label(),
        ServiceState::Interrupted => "Power out",
        ServiceState::Recovering => "Power out · feeder repair under way",
    }
}

const HOUSING_HEIGHT: f32 = 2.2;
const HOUSING_SIZE: Vec3 = Vec3::new(7., 3.4, 4.2);

pub(crate) fn housing_distance(feed: &Feed, ray: Ray3d) -> Option<f32> {
    plant(feed).and_then(|base| {
        let housing = Aabb3d::new(base + Vec3::Y * HOUSING_HEIGHT, HOUSING_SIZE / 2.);
        RayCast3d::from_ray(ray, 180.)
            .aabb_intersection_at(&housing)
    })
}

pub fn target(feed: &Feed) -> crate::finder::Target {
    let yard = feed.data.rooms.iter().position(|room| room.key == SITE)
        .expect("a generator has a relay yard");
    crate::finder::Target::Place(yard)
}

pub fn plant(feed: &Feed) -> Option<Vec3> {
    let yard = feed.data.rooms.iter().find(|room| room.key == SITE)?;
    Some(at_ground(feed, center(yard) + Vec3::new(10., 0., -6.)))
}

fn at_ground(feed: &Feed, mut at: Vec3) -> Vec3 {
    at.y = surface(&feed.ground, at.x.into(), at.z.into()).max(0.) as f32;
    at
}

/// The box a click on the fridge is tested against: a little larger than
/// the appliance whichever wall it stands on.
const CABINET: Vec3 = Vec3::new(1.2, 2.2, 1.2);

fn cabinet_center(foot: Vec3) -> Vec3 {
    foot + Vec3::Y * (CABINET.y / 2.)
}

#[derive(Resource, Default)]
pub struct Cabinets(Vec<(usize, Aabb3d)>);

impl Cabinets {
    fn add(&mut self, room: usize, center: Vec3) {
        self.0.push((room, Aabb3d::new(center, CABINET / 2.)));
    }

    pub fn pick(&self, ray: Ray3d) -> Option<(usize, f32)> {
        let cast = RayCast3d::from_ray(ray, 300.);
        self.0
            .iter()
            .filter_map(|(room, bounds)| Some((*room, cast.aabb_intersection_at(bounds)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// Where a room's fridge stands on its floor, and the way its doors face.
/// The fridge is furniture (`furniture::fridge_spot`): indoors, against a
/// kitchen wall. `None` for a room whose floor has no place for one.
pub fn fridge(feed: &Feed, room: usize) -> Option<(Vec3, Quat)> {
    let place = &feed.data.rooms[room];
    let (at, front) = crate::furniture::fridge_spot(&feed.data, room)?;
    let q = crate::scene::facing(&feed.data, room);
    Some((
        center(place) + q * Vec3::new(at.x, crate::interior::FLOOR, at.y),
        q * Quat::from_rotation_y(front.x.atan2(front.y)),
    ))
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(base) = plant(&feed) else { return };
    let cube = meshes.add(Cuboid::default());
    commands.spawn((
        SceneRoot(server.load("models/tango/infrastructure/relay_yard_generator.glb#Scene0")),
        Transform::from_translation(base),
    ));
    let pilot = materials.add(StandardMaterial {
        base_color: raw(0x8ff0bf),
        unlit: true,
        ..default()
    });
    let outage = materials.add(StandardMaterial {
        base_color: raw(0xff7547),
        unlit: true,
        ..default()
    });
    let mut cabinets = Cabinets::default();
    let mut fridge_pilots = Vec::new();
    // The fridge itself is drawn with the room's furniture
    // (`interior::build`). Here: where a click finds it, and its pilot lamp,
    // a strip under the maker's badge on the freezer door.
    for (room, stock) in feed.view.cold_stores.iter().enumerate() {
        if stock.is_none() {
            continue;
        }
        let Some((foot, turn)) = fridge(&feed, room) else {
            continue;
        };
        fridge_pilots.push((
            Transform::from_translation(foot + turn * Vec3::new(0.18, 1.7, 0.455))
                .with_rotation(turn)
                .with_scale(Vec3::new(0.2, 0.035, 0.02)),
            feed.data.rooms[room].key == sim_core::power::CAFE,
        ));
        cabinets.add(room, cabinet_center(foot));
    }
    commands.insert_resource(cabinets);
    for (room, place) in feed.data.rooms.iter().enumerate() {
        if room_state(&feed, room, false).is_none()
            || feed.data.rooms[place.parent].building == place.building
        {
            continue;
        }
        let Some(door) = feed.data.door(room) else {
            continue;
        };
        let at = crate::scene::world(door) + Vec3::Y * 3.5;
        let indicator = if place.key == WORKSHOP {
            Vec3::new(2.4, 0.85, 1.15)
        } else {
            Vec3::new(1.15, 0.68, 1.15)
        };
        commands.spawn((
            Glow::FeederOut(room),
            Mesh3d(cube.clone()),
            MeshMaterial3d(outage.clone()),
            Transform::from_translation(at).with_scale(indicator),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
    for (at, cafe) in fridge_pilots {
        commands.spawn((
            Glow::FridgePilot(cafe),
            Mesh3d(cube.clone()),
            MeshMaterial3d(pilot.clone()),
            at,
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
    commands.spawn((
        Glow::GeneratorPilot,
        Mesh3d(cube),
        MeshMaterial3d(pilot),
        Transform::from_translation(base + Vec3::new(-1.65, 3.35, 2.2))
            .with_scale(Vec3::new(0.85, 0.75, 0.85)),
        Visibility::Hidden,
        NotShadowCaster,
    ));
}

#[test]
fn pick_nearest_cabinet_and_miss_the_gap() {
    let mut cabinets = Cabinets::default();
    cabinets.add(1, Vec3::ZERO);
    cabinets.add(2, Vec3::Z * 5.);
    let ray = |x| Ray3d::new(Vec3::new(x, 0., 10.), Dir3::NEG_Z);
    assert_eq!(cabinets.pick(ray(0.)), Some((2, 4.4)));
    assert_eq!(cabinets.pick(ray(0.7)), None);
}
