//! The body rides the ground under its four wheels. Wheels can lose
//! purchase on a climb: shut the claw on dry ground ahead and run the arm
//! in, and it draws the chassis up to that fixed point (`hand.rs`).
use super::*;

impl Rover {
    // Match the body to the plane through the axle and side midpoints.
    pub(super) fn settle(&mut self, feed: &Feed) {
        let yaw = Quat::from_rotation_y(self.yaw);
        let height = |x, z| ground(feed, self.pos + yaw * Vec3::new(x, 0., z)).y;
        let lf = height(-0.41, -0.33);
        let rf = height(0.41, -0.33);
        let lb = height(-0.41, 0.33);
        let rb = height(0.41, 0.33);
        let normal = Vec3::new((lf + lb - rf - rb) / 1.64, 1., (lf + rf - lb - rb) / 1.32);
        // In the air it keeps the attitude it left with and noses over.
        let normal = match self.air_pitch() {
            Some(pitch) => Vec3::new(0., pitch.cos(), pitch.sin()),
            None => normal,
        };
        // A hit rocks the body on its springs. A dented one never runs true.
        let wobble = self.wheel.sin() * 0.022 * f32::from(feed.view.rover_dents);
        self.body = yaw
            * Quat::from_rotation_arc(Vec3::Y, normal.normalize())
            * Quat::from_rotation_x(self.bumps.jolt.x)
            * Quat::from_rotation_z(self.bumps.jolt.y + wobble);
    }
}

#[test]
#[ignore = "builds the island terrain"]
fn climb_by_claw() {
    use KeyCode::*;
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 0);
    let mut r = Rover::default();
    r.start(&feed);
    // A dry, roughly 44% grade on the hillside above the bay.
    let start = ground(&feed, Vec3::new(20043.037, 0., -46.4));
    r.pos = start;
    r.yaw = 0.;
    let step = |key| {
        let mut input = ButtonInput::default();
        input.press(key);
        input
    };
    let idle = ButtonInput::default();
    r.frame(&feed, &step(KeyW), 0.016);
    assert!(r.slipping);
    assert_eq!(r.pos, start);
    assert!((r.body * Vec3::NEG_Z).y > 0.);
    // Run the arm out, bite the slope ahead and haul.
    for _ in 0..30 {
        r.frame(&feed, &step(KeyR), 0.05);
    }
    let bite = ground(&feed, start + Vec3::NEG_Z * 1.9);
    for _ in 0..20 {
        r.point_at(bite, false, false);
        r.frame(&feed, &idle, 0.05);
    }
    r.point_at(bite, true, false);
    r.frame(&feed, &idle, 0.05);
    let Some(hand::Hold::Ground(anchor)) = r.hand.hold else { panic!("no purchase") };
    assert!(anchor.distance(bite) < 0.3);
    for _ in 0..40 {
        r.frame(&feed, &step(KeyF), 0.05);
    }
    assert!(!r.slipping);
    assert!(r.pos.y > start.y + 0.3, "climbed {} m", r.pos.y - start.y);
    // The arm stops short of its own claw, and the claw never moved.
    assert!((anchor - r.pos).with_y(0.).length() >= 0.74);
    assert!(r.claw().distance(anchor) < 0.01);
    // Driving off against a planted claw drags it free.
    r.yaw = std::f32::consts::PI;
    for _ in 0..60 {
        r.frame(&feed, &step(KeyW), 0.05);
    }
    assert!(r.hand.hold.is_none());
    // A wall across the way holds the chassis where it is.
    r.pos = start;
    r.yaw = 0.;
    r.speed = 0.;
    r.frame(&feed, &idle, 0.05);
    for _ in 0..20 {
        r.point_at(bite, false, false);
        r.frame(&feed, &idle, 0.05);
    }
    r.point_at(bite, true, false);
    r.frame(&feed, &idle, 0.05);
    assert!(r.hand.planted());
    r.walls.push(scene::Footprint {
        centre: start + Vec3::NEG_Z * 1.0,
        yaw: 0.,
        half: Vec2::new(3., 0.05),
    });
    for _ in 0..40 {
        r.frame(&feed, &step(KeyF), 0.05);
    }
    assert!((r.pos - start).length() < 0.45, "hauled through a wall");
}
