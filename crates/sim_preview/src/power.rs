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

pub(crate) const HOUSING_HEIGHT: f32 = 2.2;
const HOUSING_SIZE: Vec3 = Vec3::new(7., 3.4, 4.2);

pub(crate) fn hits_housing(feed: &Feed, ray: Ray3d) -> bool {
    plant(feed).is_some_and(|base| {
        let housing = Aabb3d::new(base + Vec3::Y * HOUSING_HEIGHT, HOUSING_SIZE / 2.);
        RayCast3d::from_ray(ray, 180.)
            .aabb_intersection_at(&housing)
            .is_some()
    })
}

pub fn plant(feed: &Feed) -> Option<Vec3> {
    let yard = feed.data.rooms.iter().find(|room| room.key == SITE)?;
    Some(at_ground(feed, center(yard) + Vec3::new(10., 0., -6.)))
}

fn at_ground(feed: &Feed, mut at: Vec3) -> Vec3 {
    at.y = surface(&feed.ground, at.x.into(), at.z.into()).max(0.) as f32;
    at
}

pub fn fridge(feed: &Feed, room: usize) -> Vec3 {
    let place = &feed.data.rooms[room];
    let side = crate::scene::facing(&feed.data, room)
        * Vec3::new(
            place.width as f32 * 0.5 + 2.2,
            0.,
            place.depth as f32 * 0.33,
        );
    at_ground(feed, center(place) + side)
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(base) = plant(&feed) else { return };
    let cube = meshes.add(Cuboid::default());
    let steel = materials.add(raw(0x34434a));
    let enamel = materials.add(raw(0x9a672f));
    let concrete = materials.add(raw(0x797e7a));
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
    let mut block = |at: Vec3, scale, material: &Handle<StandardMaterial>| {
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at).with_scale(scale),
        ));
    };
    block(base + Vec3::Y * 0.25, Vec3::new(10., 0.7, 6.), &concrete);
    block(base + Vec3::Y * HOUSING_HEIGHT, HOUSING_SIZE, &enamel);
    block(
        base + Vec3::new(-3., 4., 0.5),
        Vec3::new(0.8, 5.8, 0.8),
        &steel,
    );
    for row in 0..4 {
        block(
            base + Vec3::new(1.1, 1.4 + row as f32 * 0.55, 2.13),
            Vec3::new(3.7, 0.19, 0.16),
            &steel,
        );
    }
    let mut fridge_pilots = Vec::new();
    let white = materials.add(raw(0xb5cdd3));
    for (room, stock) in feed.view.cold_stores.iter().enumerate() {
        if stock.is_none() {
            continue;
        }
        let foot = fridge(&feed, room);
        fridge_pilots.push((
            foot + Vec3::Y * 3.12,
            feed.data.rooms[room].key == sim_core::power::CAFE,
        ));
        block(foot + Vec3::Y * 1.5, Vec3::new(3., 3., 2.5), &white);
        block(
            foot + Vec3::new(0., 2., 1.28),
            Vec3::new(1.6, 0.25, 0.2),
            &steel,
        );
    }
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
            Transform::from_translation(at).with_scale(Vec3::new(1., 0.3, 0.65)),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_reach_tracks_outage_repair_and_neighbour() {
        let mut supplied = sim_core::Sim::reach_power_scene(42, true);
        let mut outage = sim_core::Sim::reach_power_scene(42, false);
        supplied.advance(power::SCENE_MINUTE);
        outage.advance(power::SCENE_MINUTE);
        assert_eq!(
            service_reach(&supplied.state().power, WORKSHOP, false, false),
            Some(ServiceState::Reached)
        );
        assert_eq!(
            service_reach(&outage.state().power, WORKSHOP, false, false),
            Some(ServiceState::Interrupted)
        );
        let (neighbour, hall) = outage
            .state()
            .data
            .rooms
            .iter()
            .enumerate()
            .find(|(_, room)| room.key == "reach-beer-hall")
            .unwrap();
        assert_eq!(
            service_reach(
                &outage.state().power,
                &hall.key,
                outage.on_home_circuit(neighbour),
                false
            ),
            None
        );

        let mut repaired = sim_core::Sim::reach_repair_scene(42, true);
        repaired.advance(power::REPAIR_SCENE_MINUTE - 114);
        let state = repaired.state();
        let grid = &state.power;
        let working = state
            .data
            .people
            .iter()
            .any(|person| grid.repair_activity(person.id).is_some());
        assert!(working);
        assert_eq!(
            service_reach(grid, WORKSHOP, false, working),
            Some(ServiceState::Recovering)
        );
        let (home, place) = state
            .data
            .rooms
            .iter()
            .enumerate()
            .find(|(room, place)| {
                repaired.on_home_circuit(*room)
                    && state.data.rooms[place.parent].building != place.building
            })
            .expect("a Reach home with an exterior entrance");
        assert_eq!(
            service_reach(grid, &place.key, repaired.on_home_circuit(home), working),
            Some(ServiceState::Recovering)
        );
        assert_eq!(
            service_reach(grid, power::CAFE, false, working),
            Some(ServiceState::Reached)
        );

        repaired.advance(power::REPAIR_SCENE_MINUTE);
        assert_eq!(
            service_reach(&repaired.state().power, WORKSHOP, false, false),
            Some(ServiceState::Reached)
        );
    }
}
