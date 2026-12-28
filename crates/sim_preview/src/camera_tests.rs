//! Exercise the same camera system as a rendered frame, including key and
//! wheel input, the story director and the final camera transform.
use super::*;
use observer::Watch;

pub(super) fn camera(feed: Feed, view: View, watch: Watch) -> World {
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

pub(super) fn step(world: &mut World, key: KeyCode, wheel: f32) {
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
fn orbit_after_following_a_walker() {
    let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
    let (minute, who) = (0..10080).step_by(5).find_map(|minute| {
        sim.advance(minute);
        (0..sim.state().data.people.len())
            .find(|&i| {
                let agent = sim.get(i);
                agent.act == sim_core::Act::Travel && agent.start < minute && agent.end > minute + 1
            })
            .map(|who| (minute, who))
    }).expect("someone on a walk in the first week");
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
    // Whoever is followed may be riding or upstairs: the aim keeps its own height.
    let at = location(world.resource::<Feed>(), who);
    assert_eq!((v.aim.x, v.aim.z), (at.x, at.z));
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

/// Run alone because it steps the capture clock. Project through the actual
/// camera at 20 fps, including the lag through rebounds and switches of play.
#[test]
#[ignore = "steps the shared pitch rehearsal clock"]
fn soccer_camera_in_play() {
    use sim_core::field_game::play::{Happening, MINUTE};
    let mut sim = sim_core::Sim::new(42, sim_core::EVERYONE);
    let minute = (1..7 * 1440).find(|&minute| {
        sim.advance(minute);
        let Some(game) = sim.field_game().filter(|g| g.match_clock().is_some()) else {
            return false;
        };
        let mut play = game.play;
        (0..MINUTE).any(|_| matches!(play.step(), Some(Happening::Goal { assist: Some(_), .. })))
    }).expect("an assisted goal in a week");
    println!("minute {minute}");
    let feed = Feed::from_sim(42, sim, minute);
    let game = feed.view.field_game.unwrap();
    let mut view = View { quiet_ui: true, ..default() };
    let mut watch = Watch::default();
    watch.auto = true;
    watch.cinema = true;
    watch.soccer = Some(field_game::broadcast::Broadcast::start(&feed, &game, &mut view));
    let mut world = camera(feed, view, watch);
    let mut limits = (Vec2::ONE, Vec2::ZERO);
    let mut misses = 0;
    for frame in 0..1180 {
        let seconds = frame as f32 / 20.;
        field_game::ahead(seconds);
        step(&mut world, KeyCode::ShiftLeft, 0.);
        let transform = *world.query::<&Transform>().single(&world).unwrap();
        let feed = world.resource::<Feed>();
        let origin = field_game::pitch(&feed.data, game.room);
        let project = |at: Vec3| {
            let p = transform.rotation.inverse() * (at - transform.translation);
            let h = -2. * p.z * (scene::OVERHEAD_FOV * 0.5).tan();
            Vec2::new(0.5 + 0.75 * p.x / h, 0.5 - p.y / h)
        };
        let ball = project(origin + field_game::ball(feed, &game) + Vec3::Y * (field_game::BALL + field_game::TURF));
        limits = (limits.0.min(ball), limits.1.max(ball));
        if !(0.02..0.98).contains(&ball.x) || !(0.02..0.82).contains(&ball.y) {
            misses += 1;
        }
        if frame % 5 == 0 {
            let players: Vec<_> = game.players.iter().flatten().filter_map(|&who| {
                let (pos, ..) = field_game::pose(feed, who)?;
                let p = project(pos);
                Some(format!("{} ({:.0},{:.0})", feed.data.people[who].name, p.x*800., p.y*600.))
            }).collect();
            println!("{seconds:.2} ball ({:.0},{:.0}) {} · {}", ball.x*800., ball.y*600.,
                players.join(" "), field_game::caption(feed, game).1);
        }
    }
    field_game::ahead(0.);
    println!("ball bounds {limits:?}");
    assert_eq!(misses, 0);
}
