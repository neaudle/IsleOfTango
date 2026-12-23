//! Lit windows: a room's panes glow after dusk while someone is inside it.
//! Occupancy comes from the kernel's poses and the hour from the clock, so
//! an observer can read from outside which houses are awake.
use crate::{
    bridge::*,
    interior::Wall,
    room_cutaway::COVERED_SHOP,
    scene::{Part, center, facing, solar_elevation},
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::Act;

#[derive(Component, Clone, Copy)]
pub enum Glow {
    Occupied(usize),
    /// A public step lit after dark. A grid-fed room's step needs its feeder.
    PublicEntry(Option<usize>),
    GridPilot(Option<usize>),
    FeederOut(usize),
    FridgePilot(bool),
}

#[derive(Component)]
pub struct WindowLight;

#[derive(Component)]
pub(crate) struct PaneColors {
    normal: Handle<StandardMaterial>,
    reduced: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(crate) struct FullIntensity(f32);

const INWARD_LUMENS: f32 = 90_000.;

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    walls: Query<(Entity, &Wall, &Part, &Transform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let cube = meshes.add(Cuboid::default());
    let lamp = materials.add(StandardMaterial {
        base_color: crate::style::raw(crate::style::LAMP),
        unlit: true,
        ..default()
    });
    let dim_lamp = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.30, 0.12),
        unlit: true,
        ..default()
    });
    let mut shop_windows = Vec::new();
    // A pane inherits the visibility of its wall, including in cutaways.
    for (entity, wall, part, wall_pose) in &walls {
        let room = &d.rooms[part.room];
        let shop = room.key == COVERED_SHOP;
        let ground = room.z == 0.;
        let occupied = Glow::Occupied(part.room);
        let mut fixture = |glow, at: Vec3, size: Vec3| {
            let separate = shop && at.z > 1.;
            let pose = Transform::from_translation(at).with_scale(size);
            let mut fixture = commands.spawn((
                glow,
                Mesh3d(cube.clone()),
                MeshMaterial3d(lamp.clone()),
                PaneColors {
                    normal: lamp.clone(),
                    reduced: dim_lamp.clone(),
                },
                if separate {
                    wall_pose.mul_transform(pose)
                } else {
                    pose
                },
                Visibility::Hidden,
                NotShadowCaster,
            ));
            if !separate {
                fixture.insert(ChildOf(entity));
            }
        };
        let canopy = wall.canopy_x().filter(|_| {
            ground
                && d.rooms
                    .get(room.parent)
                    .is_none_or(|parent| parent.building != room.building)
        });
        // A public step remains findable even when the room itself is dark,
        // as long as its feeder (if any) is live; an outage darkens it too.
        let porch = if room.private || d.people.iter().any(|p| p.home == part.room) {
            occupied
        } else {
            Glow::PublicEntry(sim_core::power::dependent_room(&room.key).then_some(part.room))
        };
        if let Some(x) = canopy {
            fixture(porch, Vec3::new(x, 3.07, 1.1), Vec3::new(0.56, 0.20, 0.46));
        }
        let windows = wall.windows();
        for &(x, width) in &windows {
            if wall.authored_window {
                // Two panes fit between the GLB's frame and centre mullion.
                for side in [-1., 1.] {
                    fixture(
                        occupied,
                        Vec3::new(x + side * width * 0.12, 2.06, 0.253),
                        Vec3::new(width * 0.15, 1.0, 0.004),
                    );
                }
            } else if width > 0.32 {
                fixture(
                    occupied,
                    Vec3::new(x, 2.06, 0.31),
                    Vec3::new(width - 0.32, 1.5, 0.015),
                );
                if shop {
                    fixture(
                        occupied,
                        Vec3::new(x, 2.06, -0.31),
                        Vec3::new(width - 0.32, 1.5, 0.015),
                    );
                }
            }
        }
        if !ground {
            continue;
        }
        let mut beam = |glow: Glow, at, slope, intensity, range, outer_angle| {
            let pose =
                Transform::from_translation(at).looking_to(Vec3::new(0., -1., slope), Vec3::Y);
            let mut light = commands.spawn((
                glow,
                FullIntensity(intensity),
                SpotLight {
                    color: crate::style::raw(crate::style::LAMP),
                    intensity,
                    range,
                    outer_angle,
                    inner_angle: 0.15,
                    ..default()
                },
                if shop {
                    wall_pose.mul_transform(pose)
                } else {
                    pose
                },
                Visibility::Hidden,
            ));
            if !shop {
                light.insert(ChildOf(entity));
            }
        };
        if let Some(x) = canopy {
            beam(porch, Vec3::new(x, 2.94, 1.1), 0.25, 68_000., 5., 0.70);
        }
        for &(x, width) in &windows {
            if width > 0.32 {
                // Start outside the sill and aim away from the wall.
                beam(
                    occupied,
                    Vec3::new(x, 1.31, 0.47),
                    0.55,
                    12_000. * (width / 3.2),
                    2.65,
                    0.62,
                );
            }
        }
        if shop {
            shop_windows.extend(
                windows
                    .into_iter()
                    .filter(|&(_, width)| width > 0.32)
                    .map(|(x, _)| wall_pose.transform_point(Vec3::new(x, 2.65, -0.4))),
            );
        }
    }
    let Some(shop) = d.rooms.iter().position(|room| room.key == COVERED_SHOP) else {
        return;
    };
    let origin = center(&d.rooms[shop]);
    let rotation = facing(d, shop);
    for service in d.objects.iter().filter(|service| service.room == shop) {
        for &[x, z] in service.tables.iter().take(service.slots.div_ceil(6)) {
            let table = origin + rotation * Vec3::new(x as f32, 0., z as f32);
            let Some(&window) = shop_windows.iter().min_by(|a, b| {
                a.distance_squared(table)
                    .total_cmp(&b.distance_squared(table))
            }) else {
                continue;
            };
            // Light the dining pocket from the nearest existing window.
            // Keep its transform and switch independent of the observer's cut.
            commands.spawn((
                Glow::Occupied(shop),
                WindowLight,
                SpotLight {
                    color: crate::style::raw(crate::style::LAMP),
                    intensity: 0.,
                    range: window.distance(table) + 4.,
                    outer_angle: 0.38,
                    inner_angle: 0.22,
                    ..default()
                },
                Transform::from_translation(window).looking_at(table, Vec3::Y),
                Visibility::Hidden,
            ));
        }
    }
}

pub(crate) fn shine(
    feed: Res<Feed>,
    view: Res<crate::View>,
    time: Option<Res<Time>>,
    mut panes: Query<(
        &Glow,
        &mut Visibility,
        Option<&mut SpotLight>,
        Has<WindowLight>,
        Option<&FullIntensity>,
        Option<(&PaneColors, &mut MeshMaterial3d<StandardMaterial>)>,
    )>,
) {
    let f = &feed.view;
    let dark = view.atmosphere && (solar_elevation(f.minute) < 0.14 || f.weather.fog);
    let mut awake = vec![false; feed.data.rooms.len()];
    if dark {
        for a in &f.poses {
            if a.act != Act::Travel && a.act != Act::Sleep {
                awake[a.room] = true;
            }
        }
    }
    let step = time
        .as_ref()
        .map_or(1., |time| time.delta_secs().min(0.1) / 0.45);
    for (glow, mut vis, light, inward, full, pane) in &mut panes {
        // A Reach home's lamps share the Workshop feeder with its fridge.
        let service = |j: usize| {
            if f.home_circuit.get(j).copied().unwrap_or(false) {
                f.reach_power.home_service()
            } else {
                f.reach_power.room_service(&feed.data.rooms[j].key)
            }
        };
        let dim = match *glow {
            Glow::Occupied(room) | Glow::PublicEntry(Some(room)) => {
                service(room) == sim_core::power::Service::Reduced
            }
            _ => false,
        };
        let brightness = if dim { 0.25 } else { 1. };
        if let Some((colors, mut material)) = pane {
            let target = if dim { &colors.reduced } else { &colors.normal };
            if &material.0 != target {
                material.0 = target.clone();
            }
        }
        let on = match glow {
            Glow::Occupied(j) => awake[*j] && service(*j) != sim_core::power::Service::Unavailable,
            Glow::GridPilot(room) => room.map_or_else(
                || f.reach_power.supply() > 0,
                |j| f.reach_power.room_powered(&feed.data.rooms[j].key),
            ),
            Glow::FeederOut(room) => !f.reach_power.room_powered(&feed.data.rooms[*room].key),
            Glow::FridgePilot(cafe) => f.reach_power.cold_store(*cafe).0 != "unpowered",
            Glow::PublicEntry(room) => {
                dark && room.is_none_or(|j| f.reach_power.room_powered(&feed.data.rooms[j].key))
            }
        };
        let mut visible = on;
        if let Some(mut light) = light {
            if inward {
                let target = if on { INWARD_LUMENS * brightness } else { 0. };
                light.intensity +=
                    (target - light.intensity).clamp(-INWARD_LUMENS * step, INWARD_LUMENS * step);
                visible = light.intensity > 0.;
            } else if let Some(full) = full {
                light.intensity = full.0 * brightness;
            }
        }
        vis.set_if_neq(if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[test]
fn night_capture_has_working_lights_near_town_centre() {
    use crate::{View, infra, interior};
    let mut app = App::new();
    app.insert_resource(Feed::at(42, 3 * 1440 + 22 * 60))
        .init_resource::<View>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Startup, (interior::build, build, infra::build).chain())
        .add_systems(Update, (shine, infra::glow));
    app.update();
    let world = app.world_mut();
    let market_walk = world
        .resource::<Feed>()
        .data
        .rooms
        .iter()
        .find(|room| room.key == "reach-market-walk")
        .unwrap();
    let view = View {
        focus: center(market_walk),
        span: 300.,
        tilt: 0.75,
        ..default()
    };
    let camera = crate::main_camera_transform(&view, &mut crate::scene::main_projection());
    let near = |p: Vec3| {
        let local = camera.rotation.inverse() * (p - view.focus);
        local.x.abs() < 240. && local.y.abs() < 150.
    };
    // Every public porch beam in frame, lit or not, named by its room, so a
    // failure says which porch went dark rather than only how many stayed lit.
    let mut porches = Vec::new();
    for (at, parent, visible, glow) in world
        .query::<(&Transform, Option<&ChildOf>, &Visibility, &Glow)>()
        .iter(world)
    {
        if !matches!(glow, Glow::PublicEntry(_)) {
            continue;
        }
        let (position, room) = parent.map_or((at.translation, None), |parent| {
            let wall = world.get::<Transform>(parent.parent()).unwrap();
            let room = world.get::<Part>(parent.parent()).map(|part| part.room);
            (wall.transform_point(at.translation), room)
        });
        if near(position) {
            let feed = world.resource::<Feed>();
            let key = room.map_or("covered shop", |j| feed.data.rooms[j].key.as_str());
            porches.push(format!("{key} {visible:?}"));
        }
    }
    porches.sort();
    porches.dedup();
    let isolated = world
        .resource::<Feed>()
        .view
        .reach_power
        .workshop_isolated();
    let mut roads = 0;
    let mut steps = 0;
    let mut windows = 0;
    for (at, light, parent, visible, glow, street) in world
        .query::<(
            &Transform,
            &SpotLight,
            Option<&ChildOf>,
            &Visibility,
            Option<&Glow>,
            Has<infra::StreetLight>,
        )>()
        .iter(world)
    {
        if light.intensity == 0. || *visible == Visibility::Hidden {
            continue;
        }
        // The covered shop's porch light is in world space so it stays lit
        // when the observer cuts away the wall.
        let position = parent.map_or(at.translation, |parent| {
            let wall = world.get::<Transform>(parent.parent()).unwrap();
            wall.transform_point(at.translation)
        });
        if street && near(position) {
            roads += 1;
        }
        if matches!(glow, Some(Glow::PublicEntry(_))) && near(position) {
            steps += 1;
        }
        if parent.is_some() && matches!(glow, Some(Glow::Occupied(_))) && at.translation.y < 2. {
            windows += 1;
        }
    }
    assert!(
        roads >= 2 && steps >= 2 && windows >= 4,
        "{roads} street lights and {steps} public porches in frame, {windows} occupied panes across town; \
         porch beams in frame: {porches:?}; Workshop feeder isolated: {isolated}"
    );
    let noon = Feed::at(42, 3 * 1440 + 720);
    assert!(!noon.view.weather.fog);
    world.insert_resource(noon);
    app.update();
    let world = app.world_mut();
    assert!(
        world
            .query::<(&Visibility, &SpotLight)>()
            .iter(world)
            .all(|(vis, light)| *vis == Visibility::Hidden || light.intensity == 0.)
    );
}
