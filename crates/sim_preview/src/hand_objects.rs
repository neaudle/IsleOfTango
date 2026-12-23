//! Each visible tool follows its registry serial through storage and the hand.
use std::collections::HashMap;

use bevy::prelude::*;
use sim_core::Place;

use crate::{
    Feed,
    activity::{Grip, Walking, grip_pose},
    scene::{center, facing},
    storage_scenes,
    style::raw,
};

#[derive(Resource)]
pub struct RegistryModels {
    drill: Vec<PropPart>,
    sledge: Vec<PropPart>,
    deck: Vec<PropPart>,
    wheelset: Vec<PropPart>,
    cart: Vec<PropPart>,
}

type PropPart = (Mesh3d, MeshMaterial3d<StandardMaterial>, Transform);

#[derive(Component)]
pub struct RegistryProp(u32);

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // +Z points down the barrel. The origin sits inside the pistol grip.
    let block = meshes.add(Cuboid::new(1., 1., 1.));
    let axial = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let mut part = |mesh, colour, transform| {
        (
            Mesh3d(mesh),
            MeshMaterial3d(materials.add(raw(colour))),
            transform,
        )
    };
    let mut box_part = |colour, at: [f32; 3], size: [f32; 3]| {
        part(
            block.clone(),
            colour,
            Transform::from_translation(at.into()).with_scale(size.into()),
        )
    };
    let mut parts = vec![
        box_part(0xc98738, [0., 0.14, 0.09], [0.21, 0.20, 0.36]),
        box_part(0x3d3530, [0., -0.01, 0.], [0.10, 0.25, 0.12]),
        box_part(0x4a4e4c, [0., -0.14, 0.01], [0.17, 0.09, 0.20]),
        box_part(0xd6ae70, [0., 0.147, -0.10], [0.16, 0.15, 0.08]),
    ];
    parts.extend([
        part(
            meshes.add(Cylinder::new(0.086, 0.12)),
            0x42494a,
            Transform::from_xyz(0., 0.14, 0.31).with_rotation(axial),
        ),
        part(
            meshes.add(Cylinder::new(0.052, 0.27)),
            0xb9c5c6,
            Transform::from_xyz(0., 0.14, 0.49).with_rotation(axial),
        ),
        part(
            meshes.add(Torus::new(0.041, 0.065)),
            0x556666,
            Transform::from_xyz(0., 0.14, 0.62).with_rotation(axial),
        ),
    ]);
    let mut box_part = |colour, at: [f32; 3], size: [f32; 3]| {
        part(
            block.clone(),
            colour,
            Transform::from_translation(at.into()).with_scale(size.into()),
        )
    };
    // The grip sits below the balance point so the steel head reads above the fist.
    let sledge = vec![
        box_part(0xb4814d, [0., 0.12, 0.], [0.08, 0.88, 0.08]),
        box_part(0x555c60, [0., 0.54, 0.], [0.18, 0.17, 0.36]),
    ];
    let mut deck = Vec::new();
    for x in [-0.42, -0.14, 0.14, 0.42] {
        deck.push(box_part(0xc79154, [x, 0.33, 0.], [0.25, 0.14, 1.18]));
    }
    for z in [-0.4, 0.4] {
        deck.push(box_part(0x72503a, [0., 0.22, z], [1.16, 0.1, 0.17]));
    }
    let mut wheelset = vec![box_part(0x80959f, [0., 0.29, 0.], [1.25, 0.10, 0.10])];
    let rails = [-0.4, 0.4].map(|x| box_part(0x72503a, [x, 0.33, -0.78], [0.11, 0.12, 0.70]));
    let side = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let tyre = meshes.add(Cylinder::new(0.29, 0.14));
    let hub = meshes.add(Cylinder::new(0.17, 0.17));
    for x in [-0.63, 0.63] {
        let at = Transform::from_xyz(x, 0.29, 0.).with_rotation(side);
        wheelset.push(part(tyre.clone(), 0x26393a, at));
        wheelset.push(part(hub.clone(), 0x468d87, at));
    }
    let mut cart = wheelset.clone();
    cart.extend(deck.iter().cloned().map(|(mesh, material, mut at)| {
        at.translation.y += 0.13;
        (mesh, material, at)
    }));
    cart.extend(rails);

    commands.insert_resource(RegistryModels {
        drill: parts,
        sledge,
        deck,
        wheelset,
        cart,
    });
}

pub fn update(
    mut commands: Commands,
    server: Res<AssetServer>,
    feed: Res<Feed>,
    walking: Res<Walking>,
    models: Res<RegistryModels>,
    grips: Query<(Entity, &Grip)>,
    mut objects: Query<(
        Entity,
        &RegistryProp,
        &mut Transform,
        &mut Visibility,
        Option<&ChildOf>,
    )>,
) {
    let records: Vec<_> = feed
        .view
        .workshop_drills
        .iter()
        .chain(&feed.view.cart_workpieces)
        .chain(&feed.view.field_tools)
        .collect();
    let rendered: HashMap<_, _> = objects
        .iter()
        .map(|(entity, prop, _, _, _)| (prop.0, entity))
        .collect();
    for (&serial, &entity) in &rendered {
        if !records.iter().any(|r| r.serial == serial) {
            commands.entity(entity).despawn();
        }
    }
    let sockets: HashMap<_, _> = grips
        .iter()
        .map(|(entity, grip)| (grip.0, entity))
        .collect();
    let now = feed.view.visual_time() as f32;
    let data = &feed.data;
    for (index, record) in records.iter().enumerate() {
        let key = record.item.map(|item| data.items[item].key.as_str());
        let model = match key {
            Some("hand-sledge") => &models.sledge,
            Some("cart-deck") => &models.deck,
            Some("cart-wheelset") => &models.wheelset,
            Some("hand-cart") => &models.cart,
            _ => &models.drill,
        };
        let wheelset_ride = feed.view.cart_freight.as_ref().and_then(|cart| {
            let Place::Carried(i) = record.place else {
                return None;
            };
            if key != Some("cart-wheelset") {
                return None;
            }
            feed.view.freight.iter().find(|truck| {
                truck.order == Some(cart.order)
                    && truck.driver == Some(i)
                    && truck.stage == Some(sim_core::FreightStage::Outbound)
            })
        });
        let (parent, transform) = match (record.place, wheelset_ride) {
            (_, Some(truck)) => {
                let (at, heading) = crate::freight::vehicle_pose(&feed, truck);
                let rotation =
                    Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - heading) as f32);
                let bed = at + rotation * Vec3::new(0., 0.75, -0.56);
                (
                    None,
                    Some(Transform::from_translation(bed).with_rotation(
                        rotation * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                    )),
                )
            }
            (Place::Carried(i), None) => {
                let pose = &feed.view.poses[i];
                let moving = walking.0.get(i).copied().unwrap_or(false);
                let grip = sockets.get(&i).copied().zip(grip_pose(data, pose, moving));
                let deck_with_wheels = key == Some("cart-deck")
                    && feed.view.cart_workpieces.iter().any(|part| {
                        part.serial != record.serial
                            && part.place == record.place
                            && part
                                .item
                                .is_some_and(|item| data.items[item].key == "cart-wheelset")
                    });
                match grip.filter(|_| pose.hand_object == Some(record.serial) || deck_with_wheels) {
                    Some((socket, grip)) => (
                        Some(socket),
                        Some(
                            Transform::from_rotation(Quat::from_rotation_x(
                                grip.pitch(now)
                                    + if key == Some("hand-sledge") { 0.45 } else { 0. },
                            ))
                            .with_translation(Vec3::Y * if deck_with_wheels { 0.4 } else { 0. }),
                        ),
                    ),
                    None => (None, None),
                }
            }
            (Place::Worn(_), None) => (None, None),
            (Place::Stored(cabinet), None) => {
                let slot = records[..index]
                    .iter()
                    .filter(|r| r.place == record.place)
                    .count();
                let transform = storage_scenes::cabinet_top(data, cabinet).map(|mut top| {
                    // The cabinet top stands in for its closed interior.
                    top.rotation *= Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
                    top.translation +=
                        top.rotation * Vec3::new((slot as f32 - 0.5) * 0.22, 0.19, -0.25);
                    top
                });
                (None, transform)
            }
            (Place::Room(room), None) => {
                let r = &data.rooms[room];
                let on_cart_bench =
                    matches!(r.key.as_str(), "reach-prep-room" | "reach-repair-room")
                        && matches!(key, Some("cart-deck" | "cart-wheelset" | "hand-cart"));
                let local = if on_cart_bench {
                    let size = Vec2::new(r.width as f32, r.depth as f32);
                    let mut top =
                        crate::furniture::layout(crate::furniture::kind(data, room), size)
                            .into_iter()
                            .find_map(|piece| piece.worktop())
                            .unwrap_or_default();
                    top.x += match key {
                        Some("cart-deck") => -0.65,
                        Some("cart-wheelset") => 0.65,
                        _ => 0.,
                    };
                    if key == Some("cart-deck") {
                        top.y -= 0.19;
                    }
                    top
                } else {
                    Vec3::Y * 0.38
                };
                let at = center(r) + facing(data, room) * local;
                (
                    None,
                    Some(Transform::from_translation(at).with_rotation(facing(data, room))),
                )
            }
        };
        let visibility = if transform.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let transform = transform.unwrap_or_default();
        if let Some(&entity) = rendered.get(&record.serial) {
            let Ok((_, _, mut current, mut vis, attached)) = objects.get_mut(entity) else {
                continue;
            };
            current.set_if_neq(transform);
            vis.set_if_neq(visibility);
            if attached.map(ChildOf::parent) != parent {
                if let Some(parent) = parent {
                    commands.entity(entity).insert(ChildOf(parent));
                } else {
                    commands.entity(entity).remove::<ChildOf>();
                }
            }
        } else {
            let mut entity = commands.spawn((RegistryProp(record.serial), transform, visibility));
            if let Some(parent) = parent {
                entity.insert(ChildOf(parent));
            }
            entity.with_children(|tool| {
                if key == Some("stone-chisel") {
                    // The model already uses the socket origin and points its edge along +Z.
                    tool.spawn((
                        SceneRoot(server.load("models/tango/workshop/stone_chisel.glb#Scene0")),
                        Transform::IDENTITY,
                    ));
                } else {
                    for (mesh, material, at) in model {
                        tool.spawn((mesh.clone(), material.clone(), *at));
                    }
                }
            });
        }
    }
}

#[test]
fn the_same_drill_moves_between_cabinet_and_its_holders_grip() {
    use crate::bridge::Frame;
    use sim_core::{Sim, VILLAGE};
    use std::sync::Arc;

    // The renderer's input is custody, so run the cabinet operations with two
    // known drills instead of waiting for unrelated workshop production.
    let (mut state, mut residents) = Sim::initial_state(42, VILLAGE);
    let cabinet = state
        .data
        .containers
        .iter()
        .position(|c| c.key == "reach-tool-cabinet")
        .unwrap();
    let workshop = state.data.containers[cabinet].room.unwrap();
    let holder = state
        .data
        .people
        .iter()
        .position(|p| p.job == workshop)
        .unwrap();
    let other = state
        .data
        .people
        .iter()
        .find(|p| p.id != holder)
        .unwrap()
        .id;
    let drill = state
        .data
        .items
        .iter()
        .position(|item| item.key == "basalt-drill")
        .unwrap();
    let kind = state.data.implement_kind();
    let serial = state.thing_next;
    // Reserve cabinet space for these two fixture objects.
    state.data.containers[cabinet].capacity += 2;
    for serial in serial..serial + 2 {
        state.things.push(sim_core::ThingRecord {
            serial,
            kind,
            name: state.data.items[drill].name.clone(),
            left: state.data.items[drill].uses as i32,
            defects: vec![],
            place: Place::Stored(cabinet),
            user: None,
            item: Some(drill),
            owner: sim_core::Owner::Workplace(workshop),
            loan: None,
            handler: None,
            refit: None,
            garment_mended: false,
        });
    }
    state.thing_next += 2;
    let bench_duty = state
        .data
        .duties
        .iter()
        .position(|duty| duty.room == workshop && duty.stance == "bench")
        .expect("the workshop has a bench duty");
    residents[holder].room = workshop;
    residents[holder].target = workshop;
    residents[holder].act = sim_core::Act::Work;
    residents[holder].duty = Some(bench_duty);
    let mut sim = Sim::restore(state, residents).unwrap();
    let (state, residents) = sim.snapshot();
    let feed = Feed::from_sim(42, Sim::restore(state, residents).unwrap(), 0);
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Scene>()
        .insert_resource(Walking(vec![false; feed.data.people.len()], Vec::new()))
        .insert_resource(feed)
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Startup, build)
        .add_systems(Update, update);

    let holder_grip = app.world_mut().spawn(Grip(holder)).id();
    let other_grip = app.world_mut().spawn(Grip(other)).id();
    let mut drill_entity = None;
    let stored = Place::Stored(cabinet);
    let held = Place::Carried(holder);
    for (step, place) in [stored, held, held, stored].into_iter().enumerate() {
        if step == 1 {
            assert!(sim.take_thing(holder, serial, cabinet));
        } else if step == 3 {
            assert!(sim.put_thing(holder, serial, cabinet));
        }
        let frame = Frame::read(&sim, holder);
        let drill = frame
            .workshop_drills
            .iter()
            .find(|r| r.serial == serial)
            .unwrap();
        assert_eq!(drill.place, place, "drill {serial} at step {step}");
        let expected_parent = if place == Place::Carried(holder) {
            assert!(
                matches!(
                    grip_pose(
                        &app.world().resource::<Feed>().data,
                        &frame.poses[holder],
                        false
                    ),
                    Some(crate::activity::GripPose::Bench)
                ),
                "holder {holder} should grip drill {serial} at the bench at step {step}: \
                 act {:?}, duty {:?}, hand object {:?}",
                frame.poses[holder].act,
                frame.poses[holder].duty,
                frame.poses[holder].hand_object,
            );
            Some(holder_grip)
        } else {
            None
        };
        if step == 2 {
            let fixture_drills: Vec<_> = frame
                .workshop_drills
                .iter()
                .filter(|drill| (serial..serial + 2).contains(&drill.serial))
                .map(|drill| (drill.serial, drill.place))
                .collect();
            assert_eq!(fixture_drills, [(serial, held), (serial + 1, stored)]);
        }
        assert_eq!(drill.left, 120);
        app.world_mut().resource_mut::<Feed>().view = Arc::new(frame);
        app.update();

        let mut drill_query = app.world_mut().query::<(
            Entity,
            &RegistryProp,
            &Visibility,
            Option<&ChildOf>,
            &Children,
        )>();
        let (entity, _, visibility, parent, pieces) = drill_query
            .iter(app.world())
            .find(|(_, prop, _, _, _)| prop.0 == serial)
            .unwrap();
        assert_eq!(*drill_entity.get_or_insert(entity), entity);
        assert_eq!(*visibility, Visibility::Inherited);
        assert!(!pieces.is_empty());
        assert_eq!(parent.map(ChildOf::parent), expected_parent);
        assert!(app.world().get::<Children>(other_grip).is_none());
    }
}
