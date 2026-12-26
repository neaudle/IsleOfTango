//! Exercise the same camera system as a rendered frame, including key and
//! wheel input, the story director and the final camera transform.
use super::*;
use observer::Watch;

fn camera(feed: Feed, view: View, watch: Watch) -> World {
    let mut world = World::new();
    world.spawn((scene::MainCam, Transform::default(), scene::main_projection()));
    world.insert_resource(view);
    world.insert_resource(feed);
    world.insert_resource(watch);
    world.init_resource::<Time<Real>>();
    world.init_resource::<ButtonInput<MouseButton>>();
    world.init_resource::<AccumulatedMouseMotion>();
    world.init_resource::<free_camera::Flight>();
    world
}

fn step(world: &mut World, key: KeyCode, wheel: f32) {
    use bevy::ecs::system::RunSystemOnce;
    let mut keys = ButtonInput::default();
    keys.press(key);
    world.insert_resource(keys);
    world.insert_resource(AccumulatedMouseScroll {
        unit: MouseScrollUnit::Line,
        delta: Vec2::Y * wheel,
    });
    world
        .resource_mut::<Time<Real>>()
        .advance_by(std::time::Duration::from_millis(50));
    world.run_system_once(control).unwrap();
}

#[test]
fn orbit_and_zoom_inside_a_story() {
    let feed = Feed::at(42, 740);
    let mut view = View {
        cut: true,
        quiet_ui: true,
        ..default()
    };
    let mut watch = Watch::default();
    watch.auto = true;
    for _ in 0..20 {
        watch.direct(0., &feed, &mut view);
        if view.story_room.is_some_and(|id| !feed.data.rooms[id].outdoor) {
            break;
        }
        watch.next_story();
    }
    let room = view.story_room.unwrap();
    assert!(!feed.data.rooms[room].outdoor);
    let zoom = view.zoom;
    // A talk with its subtitle up may be zoomed closer than other stories.
    let wanted = if watch.subtitle().is_some() {
        (zoom * wheel_factor(1.)).clamp(2.5, 45_000.)
    } else {
        wheel_span(zoom, 1.)
    };
    let mut world = camera(feed, view, watch);
    step(&mut world, KeyCode::KeyE, 1.);
    step(&mut world, KeyCode::ArrowDown, 0.);
    let framed = |world: &World| {
        let feed = world.resource::<Feed>();
        room_cutaway::framed_room(&feed.data, world.resource::<View>(), &feed.view.poses)
    };
    assert!(world.resource::<Watch>().auto);
    assert_eq!(world.resource::<View>().zoom, wanted);
    assert_eq!(framed(&world), Some(room));
    world.resource_mut::<View>().cut = false;
    step(&mut world, KeyCode::KeyQ, -1.);
    assert_eq!(framed(&world), None);
    world.resource_mut::<View>().cut = true;
    step(&mut world, KeyCode::KeyA, 0.);
    assert!(!world.resource::<Watch>().auto);
    assert_eq!(framed(&world), Some(room));
}

#[test]
fn orbit_after_following_a_runner() {
    use sim_core::exercise::{Exercise, active};
    let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
    let (minute, who) = (0..4320).step_by(5).find_map(|minute| {
        sim.advance(minute);
        (0..sim.state().data.people.len())
            .find(|&i| {
                let agent = sim.get(i);
                active(agent) == Some(Exercise::Run) && agent.end > minute + 1
            })
            .map(|who| (minute, who))
    }).expect("a ridge run in the first three days");
    let feed = Feed::from_sim(42, sim, minute);
    let mut view = View::default();
    let mut watch = Watch::default();
    navigation::go(
        &mut view,
        &feed,
        &mut watch,
        navigation::Destination::Follow(who, None),
        navigation::Source::WatchActivity,
    );
    let yaw = view.yaw;
    let mut world = camera(feed, view, watch);
    step(&mut world, KeyCode::KeyQ, 0.);
    let v = world.resource::<View>();
    assert!(v.follow);
    assert_ne!(yaw, v.yaw);
    assert_eq!(v.focus, v.aim);
    let before = v.aim;

    // Run flat out for one island minute, then orbit the other way.
    let mut feed = world.resource_mut::<Feed>();
    feed.input.send(Cmd::RunUntil(minute + 1)).unwrap();
    let start = std::time::Instant::now();
    while feed.view.minute == minute {
        assert!(start.elapsed().as_secs() < 10);
        std::thread::sleep(std::time::Duration::from_millis(5));
        feed.refresh();
    }
    step(&mut world, KeyCode::KeyE, 0.);
    let v = world.resource::<View>();
    assert!(v.follow);
    assert_eq!(v.selected, who);
    assert_ne!(before, v.aim);
    assert_eq!(v.aim, location(world.resource::<Feed>(), who) + Vec3::Y);
    assert!(v.focus.distance(v.aim) < v.span * 0.4);
}

#[test]
fn park_delivery_bot_and_resume_the_story() {
    let feed = Feed::at(42, 740);
    let mut view = View { quiet_ui: true, ..default() };
    view.rover.requested = true;
    let mut watch = Watch::default();
    watch.auto = true;
    watch.cinema = true;
    let mut world = camera(feed, view, watch);
    step(&mut world, KeyCode::KeyV, 0.);
    assert!(world.resource::<View>().rover.active);
    use bevy::ecs::system::RunSystemOnce;
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<StandardMaterial>>();
    world.run_system_once(rover::build).unwrap();
    world.run_system_once(rover::draw).unwrap();
    let mut parts = world.query::<(&rover::Part, &Transform, &Visibility)>();
    assert!(parts.iter(&world).any(|(part, _, vis)| {
        matches!(part, rover::Part::Sack) && *vis != Visibility::Hidden
    }));
    for (_, transform, _) in parts.iter(&world) {
        assert!(transform.is_finite());
    }
    assert!(!world.resource::<Watch>().auto);
    step(&mut world, KeyCode::KeyW, 0.);
    let parked = world.resource::<View>().focus;
    step(&mut world, KeyCode::Escape, 0.);
    assert!(!world.resource::<View>().rover.active);
    assert!(world.resource::<Watch>().auto && world.resource::<Watch>().cinema);
    world.resource_mut::<View>().rover.requested = true;
    step(&mut world, KeyCode::KeyV, 0.);
    assert_eq!(parked, world.resource::<View>().focus);
}

/// The tour's shots of single residents are film shots: low, and close
/// enough that the person is a good part of the picture's height.
#[test]
fn stories_frame_people_close() {
    let feed = Feed::at(42, 740);
    let mut view = View { cut: true, quiet_ui: true, ..default() };
    let mut watch = Watch::default();
    watch.auto = true;
    let mut people = 0;
    for shot in 0..12 {
        watch.direct(f64::from(shot) * 10., &feed, &mut view);
        if let Some(who) = watch.story_person()
            && watch.subtitle().is_none()
            && feed.view.poses[who].voyage.is_none()
            && feed.fleet.passenger(who).is_none()
        {
            people += 1;
            let tall = if feed.data.people[who].machine.is_some() { 2.4 } else { 1. };
            assert!(view.zoom <= 6. * tall, "shot {shot} is {} m tall", view.zoom);
            // Low, unless it has to look over a house to see them at all.
            assert!(view.tilt < 1., "shot {shot} looks down at {}", view.tilt);
            assert!(view.yaw.is_finite());
            // They are inside the picture, not beside it.
            assert!(view.aim.distance(location(&feed, who)) < view.zoom);
        }
        watch.next_story();
    }
    assert!(people > 0, "no single resident came up in twelve stories");
}
