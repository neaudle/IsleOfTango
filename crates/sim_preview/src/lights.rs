//! Lit windows: a room's panes glow after dusk while someone is inside it.
//! Occupancy comes from the kernel's poses and the hour from the clock, so
//! an observer can read from outside which houses are awake.
use crate::{
    bridge::*,
    interior::Wall,
    scene::{Part, solar_elevation},
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::Act;

#[derive(Component, Clone, Copy)]
pub enum Glow {
    Occupied(usize),
    PublicEntry,
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    walls: Query<(Entity, &Wall, &Part)>,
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
    // A pane inherits the visibility of its wall, including in cutaways.
    for (entity, wall, part) in &walls {
        let room = &d.rooms[part.room];
        let ground = room.z == 0.;
        let occupied = Glow::Occupied(part.room);
        let mut fixture = |glow, at: Vec3, size: Vec3| {
            commands.spawn((
                ChildOf(entity),
                glow,
                Mesh3d(cube.clone()),
                MeshMaterial3d(lamp.clone()),
                Transform::from_translation(at).with_scale(size),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        };
        let canopy = wall.canopy_x().filter(|_| {
            ground
                && d.rooms
                    .get(room.parent)
                    .is_none_or(|parent| parent.building != room.building)
        });
        // A public step remains findable even when the room itself is dark.
        let porch = if room.private || d.people.iter().any(|p| p.home == part.room) {
            occupied
        } else {
            Glow::PublicEntry
        };
        if let Some(x) = canopy {
            fixture(porch, Vec3::new(x, 3.07, 1.1), Vec3::new(0.56, 0.20, 0.46));
        }
        let windows = wall.windows();
        for &(x, width) in &windows {
            if width > 0.32 {
                fixture(
                    occupied,
                    Vec3::new(x, 2.06, 0.31),
                    Vec3::new(width - 0.32, 1.5, 0.015),
                );
            }
        }
        if !ground {
            continue;
        }
        let mut beam = |glow: Glow, at, slope, intensity, range, outer_angle| {
            commands.spawn((
                ChildOf(entity),
                glow,
                SpotLight {
                    color: crate::style::raw(crate::style::LAMP),
                    intensity,
                    range,
                    outer_angle,
                    inner_angle: 0.15,
                    ..default()
                },
                Transform::from_translation(at).looking_to(Vec3::new(0., -1., slope), Vec3::Y),
                Visibility::Hidden,
            ));
        };
        if let Some(x) = canopy {
            beam(porch, Vec3::new(x, 2.94, 1.1), 0.25, 68_000., 5., 0.70);
        }
        for (x, width) in windows {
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
    }
}

pub fn shine(feed: Res<Feed>, view: Res<crate::View>, mut panes: Query<(&Glow, &mut Visibility)>) {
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
    for (glow, mut vis) in &mut panes {
        let on = match glow {
            Glow::Occupied(j) => awake[*j],
            Glow::PublicEntry => dark,
        };
        vis.set_if_neq(if on {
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
    let view = View {
        focus: Vec3::new(640., 0., 380.),
        span: 300.,
        tilt: 0.75,
        ..default()
    };
    let camera = crate::main_camera_transform(&view, &mut Projection::default());
    let near = |p: Vec3| {
        let local = camera.rotation.inverse() * (p - view.focus);
        local.x.abs() < 240. && local.y.abs() < 150.
    };
    let mut roads = 0;
    let mut steps = 0;
    let mut windows = 0;
    for (at, light, parent, visible, glow) in world
        .query::<(
            &Transform,
            &SpotLight,
            Option<&ChildOf>,
            &Visibility,
            Option<&Glow>,
        )>()
        .iter(world)
    {
        if light.intensity == 0. || *visible == Visibility::Hidden {
            continue;
        }
        if let Some(parent) = parent {
            let wall = world.get::<Transform>(parent.parent()).unwrap();
            if near(wall.transform_point(at.translation)) && matches!(glow, Some(Glow::PublicEntry))
            {
                steps += 1;
            }
            if matches!(glow, Some(Glow::Occupied(_))) && at.translation.y < 2. {
                windows += 1;
            }
        } else if near(at.translation) {
            roads += 1;
        }
    }
    assert!(
        roads >= 2 && steps >= 2 && windows >= 4,
        "{roads} street lights and {steps} public porches in frame, {windows} occupied panes across town"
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
