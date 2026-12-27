//! Bumper to a tailgate. A pickup down to its axles on one of the long
//! roads (`sim_core::lifts`) comes out when enough is pushing it, and the
//! bot counts: square behind it, against the tailgate, motor pulling.
//! The truck creeps as the pushing adds up and then goes. What the
//! driver makes of that is the island's business.
use super::*;

/// Seconds of honest pushing that get a truck out.
const PUSH: f32 = 4.5;
/// Where the tailgate is behind the truck's origin, and how far behind
/// that a bumper still counts as on it, metres.
const TAIL: std::ops::Range<f32> = 2.3..3.6;
const WIDE: f32 = 1.15;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Shove {
    serial: Option<u32>,
    done: f32,
    sent: bool,
    /// A truck is stuck within sight.
    #[serde(skip)]
    near: bool,
    #[serde(skip)]
    on: bool,
}

impl Rover {
    pub(super) fn shove_step(&mut self, feed: &Feed, dt: f32) {
        let heading = self.heading();
        let (mut near, mut on) = (false, None);
        for (serial, at, way, _) in crate::lifts::bogged(feed) {
            if at.distance_squared(self.pos) > 40. * 40. {
                continue;
            }
            near = true;
            let along = Vec3::new(way.cos() as f32, 0., way.sin() as f32);
            let right = Vec3::new(way.sin() as f32, 0., -way.cos() as f32);
            let from = self.pos - at;
            let touching = TAIL.contains(&-from.dot(along)) && from.dot(right).abs() < WIDE;
            if touching && heading.dot(along) > 0.6 && self.motor_target > 0.3 {
                on = Some(serial);
            }
        }
        let s = &mut self.shove;
        s.near = near;
        s.on = on.is_some();
        match on {
            Some(serial) => {
                if s.serial != Some(serial) {
                    *s = Shove { serial: Some(serial), near, on: true, ..default() };
                }
                s.done = (s.done + dt / PUSH).min(1.);
                if s.done >= 1. && !s.sent {
                    s.sent = true;
                    let _ = feed.input.try_send(Cmd::RoverFreeTruck(serial, feed.view.visual_time()));
                    self.turn_heads(self.pos);
                }
                // The frame shudders against something that will not go.
                let beat = crate::lifts::heave(crate::tempo::beat());
                self.bumps.jolt_v.x += (0.5 + 1.6 * beat) * dt;
            }
            None => {
                s.done = (s.done - dt * 0.3).max(0.);
                if s.done == 0. || !near {
                    *s = Shove { near, ..default() };
                }
            }
        }
        let s = &self.shove;
        crate::lifts::set_shove(s.serial.filter(|_| !s.sent).map(|serial| (serial, s.done)));
    }

    pub(super) fn shove_instruction(&self) -> Option<String> {
        (self.shove.near && !self.shove.on && !self.shove.sent).then(|| "A truck is stuck · put your bumper to its tailgate and push".to_string())
    }
}

#[test]
#[ignore = "full island"]
fn the_bot_pushes_a_bogged_truck_out() {
    use sim_core::lifts::BOG_DOWN;
    // Run the island until somebody is down in the road behind a truck.
    let mut sim = sim_core::Sim::new(42, sim_core::EVERYONE);
    let mut minute = 0;
    let serial = loop {
        minute += 1;
        assert!(minute < 30 * 1440, "no truck ever bogged");
        sim.advance(minute);
        let t = minute as f64;
        if let Some(r) = sim.lift_runs().iter().find(|r| r.bog.as_ref().is_some_and(|b| b.told && b.at + BOG_DOWN < t && b.at + b.hold - t > 3.)) {
            break r.serial;
        }
    };
    let mut feed = Feed::from_sim(42, sim, minute);
    // The road as built: the hole is in a graded bed, not on the raw hill.
    let bed = crate::roadbed::RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
    let _ = feed.roads.set(std::sync::Arc::new(bed));
    let (_, at, way, _) = crate::lifts::bogged(&feed).into_iter().find(|b| b.0 == serial).expect("the picture has it stuck too");
    let was = feed.view.lift_runs.iter().find(|r| r.serial == serial).unwrap().end;
    let tips = feed.view.rover_kit.tips;
    let mut r = Rover::default();
    r.start(&feed);
    let along = Vec3::new(way.cos() as f32, 0., way.sin() as f32);
    // Beside whoever is already at the tailgate, not through them.
    let right = Vec3::new(way.sin() as f32, 0., -way.cos() as f32);
    r.pos = ground(&feed, at - along * 4.6 + right * 0.3);
    r.yaw = Transform::default().looking_to(along, Vec3::Y).rotation.to_euler(EulerRot::YXZ).0;
    assert!(r.heading().dot(along) > 0.95, "facing the tailgate, {:?} for {along:?}", r.heading());
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyW);
    // Parked behind it does nothing; nor does pushing for a moment.
    r.frame(&feed, &ButtonInput::default(), 0.02);
    assert!(r.shove.near && !r.shove.on);
    assert!(r.shove_instruction().is_some());
    for _ in 0..600 {
        r.frame(&feed, &keys, 0.02);
        if r.shove.sent {
            break;
        }
    }
    assert!(r.shove.sent, "pushed {:.2}, at {:?}, truck {at:?}, blocked {} slipping {}, {}", r.shove.done, r.pos, r.blocked, r.slipping, r.mire_says());
    assert!(r.pos.distance(at) > 2.4, "not driven through the tailgate");
    let freed = |f: &Feed| f.view.lift_runs.iter().find(|r| r.serial == serial).is_some_and(|r| r.bog.as_ref().is_some_and(|b| b.bot));
    for _ in 0..800 {
        feed.refresh();
        if freed(&feed) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(freed(&feed), "the island knows the bot did it");
    let run = feed.view.lift_runs.iter().find(|r| r.serial == serial).unwrap();
    assert!(run.end < was, "and the truck is in sooner: {} against {was}", run.end);
    println!("tips {tips} -> {}", feed.view.rover_kit.tips);
}
