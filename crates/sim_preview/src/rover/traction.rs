//! The body rides the ground under its four wheels. Wheels can lose
//! purchase on a climb: shut the claw on dry ground ahead and run the arm
//! in, and it draws the chassis up to that fixed point (`hand.rs`).
use super::*;

/// Half the width between the wheels of an axle, half the distance between
/// the axles, and the radius of a tyre.
pub(super) const TRACK: f32 = 0.43;
pub(super) const AXLE: f32 = 0.33;
pub(super) const RADIUS: f32 = 0.19;
/// How far a wheel can come up into its arch or hang down out of it.
const TRAVEL: f32 = 0.07;
/// The body on its springs, for pitch, roll (radians) and heave (metres):
/// how hard they push back, how much the worn dampers take out, and where
/// the stops are. About two bounces a second, and it takes three to settle.
const STIFF: Vec3 = Vec3::new(170., 215., 230.);
const DAMP: Vec3 = Vec3::new(6.5, 7.5, 8.5);
const STOPS: Vec3 = Vec3::new(0.13, 0.12, 0.055);
/// What picking up speed does to the nose, and cornering to the lean.
const SQUAT: f32 = 1.3;
const SWAY: f32 = 2.6;
/// The most the ground can throw at the springs in one frame.
const KICK: Vec3 = Vec3::new(3., 3., 1.2);

/// The cooler rides on four sprung wheels. Each wheel follows the ground
/// under it; the body hangs between them and has weight of its own, so it
/// squats when the bot pulls away, dips when it brakes, leans out of a
/// turn, lags a bump and sits lower under a load. Nothing here is added
/// shake: it is what the speed, the turn and the ground just did.
#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Springs {
    /// The body against the plane its wheels stand on: nose up, right side
    /// up, and height.
    pub at: Vec3,
    v: Vec3,
    /// Each wheel above or below that plane: left and right front, left
    /// and right back.
    pub wheels: [f32; 4],
    /// The plane itself, and how far over the bot's own spot its middle is.
    pub plane: Quat,
    pub rise: f32,
    /// The plane a frame ago (pitch, roll, height) and how fast it moved.
    ground: Option<(Vec3, Vec3)>,
    /// Where the bot was a frame ago, how it faced and how fast it went.
    last: Option<(Vec3, f32, Vec3)>,
    /// How much further the right wheels have turned than the left.
    pub spin: f32,
    /// The whip aerial on the lid: how far its tip is thrown back and to
    /// the left of upright, in radians. It is long and barely damped, so
    /// it tells on every shove the body gets.
    pub whip: Vec2,
    whip_v: Vec2,
}

impl Springs {
    /// How fast the body is moving on its springs.
    #[cfg(test)]
    pub(super) fn kicked(&self) -> Vec3 {
        self.v
    }
}

impl Rover {
    // The wheels stand on the ground under each of them; the plane through
    // the four carries the body, which leans on its springs.
    pub(super) fn settle(&mut self, feed: &Feed) {
        let yaw = Quat::from_rotation_y(self.yaw);
        let height = |x, z| ground(feed, self.pos + yaw * Vec3::new(x, 0., z)).y;
        let lf = height(-TRACK, -AXLE);
        let rf = height(TRACK, -AXLE);
        let lb = height(-TRACK, AXLE);
        let rb = height(TRACK, AXLE);
        let mut normal = Vec3::new((lf + lb - rf - rb) / (4. * TRACK), 1., (lf + rf - lb - rb) / (4. * AXLE));
        let air = self.air_pitch();
        let s = &mut self.springs;
        match air {
            // In the air it keeps the attitude it left with and noses
            // over, and the wheels hang out of their arches.
            Some(pitch) => {
                normal = Vec3::new(0., pitch.cos(), pitch.sin());
                s.rise = 0.;
                s.wheels = [-TRAVEL * 0.7; 4];
            }
            None => {
                let middle = (lf + rf + lb + rb) / 4.;
                s.rise = (middle - self.pos.y).clamp(-TRAVEL, TRAVEL);
                // What is left when the plane is taken out is the twist
                // in the ground: one diagonal up, the other down.
                let twist = ((lf + rb - rf - lb) / 4.).clamp(-TRAVEL, TRAVEL);
                s.wheels = [twist, -twist, -twist, twist];
            }
        }
        s.plane = yaw * Quat::from_rotation_arc(Vec3::Y, normal.normalize());
        // A hit rocks the body on its springs. A dented one never runs true.
        let wobble = self.wheel.sin() * 0.022 * f32::from(feed.view.rover_dents);
        self.body = s.plane
            * Quat::from_rotation_x(s.at.x + self.bumps.jolt.x)
            * Quat::from_rotation_z(s.at.y + self.bumps.jolt.y + wobble);
    }

    /// Where the body's own origin is: over the bot's spot on the ground,
    /// as high as the springs hold it just now.
    pub(super) fn seat(&self) -> Vec3 {
        self.pos + Vec3::Y * (self.springs.rise + self.springs.at.z - self.mire_drop())
    }

    /// A piece that turns with a wheel and is drawn `p` from the bot's
    /// origin: where it is now, and how it has turned.
    pub(super) fn wheel_frame(&self, p: Vec3) -> (Vec3, Quat) {
        let s = &self.springs;
        let corner = usize::from(p.x > 0.) + 2 * usize::from(p.z > 0.);
        let at = self.pos + Vec3::Y * (s.rise - self.mire_drop()) + s.plane * (p + Vec3::Y * s.wheels[corner]);
        (at, s.plane * Quat::from_rotation_x(self.wheel + p.x.signum() * s.spin))
    }

    /// One frame of the body's weight on its springs, from how the bot
    /// actually moved and what the ground did under it. Run before `settle`.
    pub(super) fn springs_step(&mut self, feed: &Feed, dt: f32) {
        if dt <= 0. {
            return;
        }
        let flying = self.flying();
        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z;
        let loads = self.loads(feed);
        let load = 0.012 * loads.min(1.) + 0.005 * (loads - 1.).max(0.);
        let yaw = Quat::from_rotation_y(self.yaw);
        let height = |x, z| ground(feed, self.pos + yaw * Vec3::new(x, 0., z)).y;
        let (lf, rf) = (height(-TRACK, -AXLE), height(TRACK, -AXLE));
        let (lb, rb) = (height(-TRACK, AXLE), height(TRACK, AXLE));
        // The weight at the claw compresses the springs on that side.
        // Use the horizontal lever arm in the wheel frame, even on a slope.
        let fraction = if self.hand.weighted() {
            if feed.view.rover_meal.is_some() { 1. / knock::LOAD } else { 1. }
        } else {
            self.hand.hoisted / knock::LOAD
        };
        let lever = yaw.inverse() * (self.claw() - self.seat());
        let pitch = (0.012 * lever.z / AXLE.powi(2)).clamp(-0.055, 0.055);
        let roll = (-0.012 * lever.x / TRACK.powi(2)).clamp(-0.055, 0.055);
        let s = &mut self.springs;
        let (mut pick_up, mut side) = (0., 0.);
        match s.last {
            Some((was, faced, went)) if was.distance(self.pos) < 2. => {
                let speed = (self.pos - was).with_y(0.) / dt;
                // Frame times are uneven: take the jitter out before
                // calling a change of speed a shove.
                let speed = went + (speed - went) * (1. - (-18. * dt).exp());
                let turn = ((self.yaw - faced + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI)
                    / dt;
                // A skid turns the nose before the load feels the turn.
                let acceleration = (speed - went) / dt;
                pick_up = acceleration.dot(ahead).clamp(-14., 14.);
                side = acceleration.dot(yaw * Vec3::NEG_X).clamp(-12., 12.);
                // Skid steer: the outside wheels go further round.
                s.spin -= turn * TRACK / RADIUS * dt;
                s.last = Some((self.pos, self.yaw, speed));
            }
            _ => {
                // First sight of it, or it was carried: start at rest.
                s.last = Some((self.pos, self.yaw, Vec3::ZERO));
                s.ground = None;
            }
        }
        if flying {
            s.ground = None;
        } else {
            let plane = Vec3::new(
                ((lf + rf - lb - rb) / (4. * AXLE)).atan(),
                ((rf + rb - lf - lb) / (4. * TRACK)).atan(),
                (lf + rf + lb + rb) / 4.,
            );
            match s.ground {
                Some((was, rate)) => {
                    // A steady climb moves nothing on the springs. Ground
                    // that changes its mind does: the body carries on the
                    // way it was going.
                    let now = rate + ((plane - was) / dt - rate) * (1. - (-30. * dt).exp());
                    s.v -= (now - rate).clamp(-KICK, KICK);
                    s.ground = Some((plane, now));
                }
                None => s.ground = Some((plane, Vec3::ZERO)),
            }
        }
        let push = Vec3::new(SQUAT * pick_up, -SWAY * side, 0.);
        let rest = Vec3::new(pitch * fraction, roll * fraction, -load);
        let steps = (dt * 240.).ceil().max(1.) as u32;
        let h = dt / steps as f32;
        // The aerial is left behind by whatever the bot does: back as it
        // pulls away, forward under the brake, outward in a turn.
        let thrown = Vec2::new(0.028 * pick_up, -0.028 * side);
        let before = s.v;
        for _ in 0..steps {
            s.whip_v += ((thrown - s.whip) * 95. - s.whip_v * 2.6) * h;
            s.whip = (s.whip + s.whip_v * h).clamp_length_max(0.55);
            s.v += (push - (s.at - rest) * STIFF - s.v * DAMP) * h;
            s.at += s.v * h;
            // On the stops: it goes no further and comes back a little.
            for i in 0..3 {
                if s.at[i].abs() > STOPS[i] {
                    s.at[i] = s.at[i].clamp(-STOPS[i], STOPS[i]);
                    if s.v[i] * s.at[i] > 0. {
                        s.v[i] *= -0.25;
                    }
                }
            }
        }
        // And it is flicked the other way by the body rocking under it.
        s.whip_v -= (s.v - before).xy() * 0.8;
    }

    /// The wheels came down at `closing` metres a second: the body carries
    /// on down onto its springs.
    pub(super) fn springs_land(&mut self, closing: f32) {
        self.springs.v.z -= (closing * 0.5).min(2.4);
    }

    /// A shove from inside the bot (the range box going in): the body
    /// rocks on its springs and the aerial tells on it.
    pub(super) fn springs_kick(&mut self, v: Vec3) {
        self.springs.v += v;
        self.springs.whip_v -= v.xy() * 2.;
    }

    /// How the body sits on its springs: nose up, right side up, height.
    #[cfg(test)]
    pub(super) fn sprung(&self) -> Vec3 {
        self.springs.at
    }
}

#[test]
#[ignore = "builds the island terrain"]
fn the_body_has_weight_on_its_springs() {
    use KeyCode::*;
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 5060);
    let mut r = Rover::default();
    r.start(&feed);
    let step = |r: &mut Rover, keys: &[KeyCode]| {
        let mut input = ButtonInput::default();
        for &k in keys {
            input.press(k);
        }
        r.frame(&feed, &input, 1. / 60.);
        r.sprung()
    };
    // Standing, it sits level and still.
    for _ in 0..60 {
        step(&mut r, &[]);
    }
    assert!(r.sprung().length() < 0.01, "{}", r.sprung());
    // Pulling away, the nose comes up; the wheels stay on the ground.
    let squat = (0..30).map(|_| step(&mut r, &[KeyW]).x).fold(0_f32, f32::max);
    assert!(squat > 0.015 && squat < 0.13, "squat {squat}");
    let (wheel, _) = r.wheel_frame(Vec3::new(TRACK, RADIUS, AXLE));
    assert!((wheel.y - RADIUS - ground(&feed, wheel).y).abs() < 0.08);
    for _ in 0..90 {
        step(&mut r, &[KeyW]);
    }
    // Braking, it dips, and comes back up when it has stopped.
    let dive = (0..40).map(|_| step(&mut r, &[Space]).x).fold(0_f32, f32::min);
    assert!(dive < -0.02, "dive {dive}");
    for _ in 0..240 {
        step(&mut r, &[]);
    }
    assert!(r.sprung().length() < 0.02, "{}", r.sprung());
    // The seat is where the lid is: the claw's shoulder rides with it.
    assert!((r.to_world(hand::SHOULDER) - r.seat()).length() < 0.8);
    // Turning left at speed it leans right, and the right wheels have
    // gone further round than the left.
    let spun = r.springs.spin;
    for _ in 0..60 {
        step(&mut r, &[KeyW]);
    }
    let lean = (0..40).map(|_| step(&mut r, &[KeyW, KeyA]).y).fold(0_f32, f32::min);
    assert!(lean < -0.015, "lean {lean}");
    assert!(r.springs.spin < spun - 0.5);
    // A landing puts it down on its springs.
    r.springs_land(4.);
    let low = (0..20).map(|_| step(&mut r, &[]).z).fold(0_f32, f32::min);
    assert!(low < -0.03, "low {low}");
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

/// Acceleration available at the contact patch, and the grade the motor
/// can hold. The tyres spend the same grip on turning and on braking.
#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Grip {
    pub acceleration: f32,
    pub grade: f32,
}

impl Grip {
    /// `hold` is the slope the range box adds to what the motor holds.
    pub fn new(kit: &sim_core::Kit, hold: f32, soft: bool, wet: bool, snow_drag: f32, load: f32) -> Self {
        let mut h = kit.handling();
        h.grade += hold;
        let mud = wet && soft;
        let loss: f32 = if mud { 0.79 } else if wet { 0.49 } else { 0. };
        // Even a shallow covering matters. A cleared road has no snow drag.
        let loss = loss.max(((1. - snow_drag) * 3.).min(0.8));
        let tread = if kit.has(sim_core::Fit::Knobbly) || kit.has(sim_core::Fit::Balloons) {
            0.65
        } else {
            1.
        };
        let loss = loss * tread;
        Self {
            acceleration: (h.brake * (1. - loss) / (1. + load * knock::LOAD / knock::MASS)).max(2.),
            grade: ((h.grade - load.min(1.) * 0.08 - (load - 1.).max(0.) * 0.02) * (1. - loss * 0.62)).max(0.07),
        }
    }

    fn steer(&self, old: Vec3, heading: Vec3, target: f32, dt: f32) -> Vec3 {
        let desired = heading * target;
        let change = desired - old;
        let budget = self.acceleration * dt;
        if change.length_squared() <= budget * budget {
            desired
        } else {
            old + change.normalize_or_zero() * budget
        }
    }
}

impl Rover {
    pub(super) fn purchase(&self, feed: &Feed, at: Vec3, load: f32) -> (Grip, f32) {
        let soft = crate::roadbed::soft(feed, at)
            && !crate::ramp::steel(feed, at)
            && !self.find_floats(feed);
        let snow = crate::snow::rover_drag(feed, at);
        let grip = Grip::new(&feed.view.rover_kit, self.range().hold(), soft, feed.view.weather.precip, snow, load);
        (grip, if soft { 0.8 * snow } else { snow })
    }

    pub(super) fn steer(&mut self, old: Vec3, wanted: f32, acceleration: f32, dt: f32) {
        let velocity = self.grip.drive(old, self.heading(), wanted, acceleration, dt);
        self.set_velocity(velocity);
        if self.bumps.push.length_squared() < 1e-10 {
            self.bumps.push = Vec3::ZERO;
        }
    }
}

impl Grip {
    pub(super) fn drive(&self, old: Vec3, heading: Vec3, wanted: f32, acceleration: f32, dt: f32) -> Vec3 {
        let along = old.dot(heading);
        let target = along + (wanted - along).clamp(-acceleration * dt, acceleration * dt);
        self.steer(old, heading, target, dt)
    }
}

#[test]
fn a_fast_turn_runs_wide_but_a_slow_one_bites() {
    let kit = sim_core::Kit::default();
    let mud = Grip::new(&kit, 0.,true, true, 1., 1.);
    let gravel = Grip::new(&kit, 0.,false, true, 1., 1.);
    let turn = Quat::from_rotation_y(0.05) * Vec3::NEG_Z;
    let drive = |g: &Grip, speed| g.steer(Vec3::NEG_Z * speed, turn, speed, 0.05);
    assert_eq!(drive(&mud, 2.), turn * 2.);
    assert_eq!(drive(&gravel, 6.), turn * 6.);
    assert!(drive(&mud, 6.).x.abs() < 0.2);
    assert!(mud.grade < gravel.grade);
    assert!(Grip::new(&kit, 0.,true, true, 1., 0.).grade > mud.grade);
    assert!(Grip::new(&kit, 0.,false, false, 0.7, 1.).acceleration < gravel.acceleration);
}

#[test]
#[ignore = "builds the island terrain"]
fn brake_before_the_bend() {
    let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
    let station = sim.salt_stops()[0].station;
    assert!(sim.rover_transfer(station, false));
    let frame = crate::bridge::Frame::read_cached(&sim, 0, &mut Default::default());
    let mut feed = Feed::from_sim(42, sim, 0);
    feed.view = std::sync::Arc::new(frame);
    let bed = crate::roadbed::RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
    let _ = feed.roads.set(std::sync::Arc::new(bed));
    let mut r = Rover::default();
    r.start(&feed);
    // A clear strip of open turf with room for the same approach and turn.
    let start = (0..10000).map(|i| ground(&feed, r.pos + Vec3::new(
        ((i % 100) - 50) as f32 * 5., 0., ((i / 100) - 50) as f32 * 5.,
    ))).find(|&p| (0..=14).all(|j| [-3., 0., 3.].iter().all(|&x| {
        let q = ground(&feed, p + Vec3::new(x, 0., -(j as f32)));
        r.clear(q) && crate::roadbed::soft(&feed, q) && (q.y - p.y).abs() < 0.25
    }))).expect("clear turf");
    let mut drive = |wet, seconds: f32, steer| {
        std::sync::Arc::get_mut(&mut feed.view).unwrap().weather.precip = wet;
        let mut r = Rover::default();
        r.start(&feed);
        r.pos = start;
        r.yaw = 0.;
        let run = |r: &mut Rover, keys: &str, frames: usize| {
            for _ in 0..frames {
                r.stage_drive(&feed, keys, 1. / 60.).unwrap();
            }
            (r.pos, r.velocity().length(), r.bumps.push.length())
        };
        let (at, speed, _) = run(&mut r, "W", (seconds * 60.) as usize);
        let (_, _, slide) = run(&mut r, "WA", if steer { 36 } else { 0 });
        let predicted = r.runout(&feed).expect("moving stop estimate").end;
        let before = r.scrub.count();
        run(&mut r, "B", 10);
        let under_brake = r.scrub.count();
        eprintln!("thrown before braking {before}, under brake {under_brake}");
        if !steer && wet {
            assert!(under_brake > before);
        }
        let (stop, rest, _) = run(&mut r, "B", 140);
        assert_eq!(r.scrub.count(), 0);
        let distance = (stop - at).xz().length();
        eprintln!("wet {wet} steer {steer} approach {speed:.2} m/s skid {slide:.2} m/s stop {distance:.2} m");
        eprintln!("stop error {:.3} m", predicted.distance(stop));
        assert!(predicted.distance(stop) < 0.15);
        assert!(r.runout(&feed).is_none());
        assert!(rest < 0.01);
        (speed, slide, distance)
    };
    // Long enough a run for the laden bot to reach its high-range speed on
    // wet turf too, where it picks up more slowly.
    let dry = drive(false, 2., false);
    let wet = drive(true, 2., false);
    assert!((dry.0 - wet.0).abs() < 0.1 && wet.0 > 4.);
    assert!(wet.2 > dry.2 * 2.);
    let gentle = drive(true, 0.35, true);
    let fast = drive(true, 1.6, true);
    assert!(fast.1 > gentle.1 + 0.5);

    // One way into the same yard. A brake point safe on dry ground
    // throws the bag in the wet. Back off a few metres earlier.
    let mut yard = |wet, brake_at| {
        std::sync::Arc::get_mut(&mut feed.view).unwrap().weather.precip = wet;
        let mut r = Rover::default();
        r.start(&feed);
        r.pos = start;
        r.yaw = 0.;
        r.walls.push(scene::Footprint {
            centre: start + Vec3::NEG_Z * 6.,
            yaw: 0.,
            half: Vec2::new(2., 0.1),
        });
        let mut airborne = false;
        let mut impact = false;
        let mut braking = false;
        let mut first = None;
        for frame in 0..270 {
            if first.is_none() && let Some(stop) = r.runout(&feed)
                && stop.alert().is_some_and(|t| t.starts_with("Wall"))
            {
                if brake_at == 0. {
                    let camera = r.chase_view(&feed, true, 0.);
                    braking::check_warning(&r, &feed, camera);
                }
                eprintln!("first warning at {:.2} m, frame {frame}", start.z - r.pos.z);
                first = Some(frame);
            }
            if brake_at == 0. && first.is_some_and(|f| frame >= f + 30) {
                braking = true;
            }
            braking |= brake_at > 0. && start.z - r.pos.z >= brake_at;
            r.stage_drive(&feed, if braking { "B" } else { "W" }, 1. / 60.).unwrap();
            airborne |= r.hand.fall.is_some();
            impact |= r.blocked;
        }
        assert!(braking);
        eprintln!("wet {wet} brake at {brake_at} m, moved {:.2} m, hit {impact}, bag flew {airborne}, landed on ground {}",
            r.pos.distance(start), r.spill.is_some());
        (impact, airborne)
    };
    assert_eq!(yard(false, 4.), (false, false));
    assert_eq!(yard(true, 2.2), (false, false));
    assert_eq!(yard(true, 4.), (true, true));
    // Give the driver half a second after seeing the warning.
    assert_eq!(yard(true, 0.), (false, false));

    // The same start after a fall of snow. The wheels dig in before the
    // rear axle has even crossed the original centre of the rover.
    let view = std::sync::Arc::get_mut(&mut feed.view).unwrap();
    view.weather.precip = false;
    view.snow.fill(20.);
    view.snow_scene.cm = 20.;
    let mut tracks = crate::tracks::Tracks::default();
    let mut r = Rover::default();
    r.start(&feed);
    r.pos = start;
    r.yaw = 0.;
    r.settle(&feed);
    tracks.roll(&feed, true, &r);
    for _ in 0..60 {
        r.stage_drive(&feed, "W", 1. / 60.).unwrap();
        tracks.roll(&feed, true, &r);
        if start.z - r.pos.z >= 0.25 { break }
    }
    tracks.check_ruts(start);
    let flakes = (0..scrub::COUNT).filter_map(|i| r.scrub.pose(i)).collect::<Vec<_>>();
    eprintln!("snow at launch: {} clumps after {:.2} m", flakes.len(), start.z - r.pos.z);
    assert!(!flakes.is_empty());
    assert!(flakes.iter().all(|(pose, kind)| pose.is_finite() && *kind == 2));
}

/// Follow the hill road with ordinary steering and throttle. Compare to
/// aiming straight across the inside of its biggest sweep.
#[test]
#[ignore = "builds the island terrain and drives the hill"]
fn drive_the_tunnel_bend() {
    let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 0);
    let bed = crate::roadbed::RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
    let _ = feed.roads.set(std::sync::Arc::new(bed));
    let route = feed.network.routes.iter().find(|r| r.to == "Magazine Tunnels").unwrap();
    let marks: Vec<_> = route.points.iter().copied().map(scene::world).collect();
    let detour = |w: &[Vec3]| {
        let dir = (w[6] - w[0]).xz().normalize();
        ((w[3] - w[0]).xz().perp_dot(dir)).abs()
    };
    let bend = marks.windows(7).max_by(|a, b| detour(a).total_cmp(&detour(b))).unwrap();
    eprintln!("bend {bend:?}");
    for cut in [false, true] {
        let mut r = Rover::default();
        r.start(&feed);
        r.pos = ground(&feed, bend[0]);
        let mut next = if cut { 6 } else { 1 };
        let dir = bend[next] - r.pos;
        r.yaw = (-dir.x).atan2(-dir.z);
        let mut off = 0;
        for tick in 0..3600 {
            let d = bend[next] - r.pos;
            if d.xz().length() < 5. {
                if next == 6 {
                    eprintln!("cut {cut} finished at {:.1}s, {:.1}s off road", tick as f32 / 60., off as f32 / 60.);
                    break;
                }
                next += 1;
            }
            let local = Quat::from_rotation_y(-r.yaw) * (bend[next] - r.pos);
            let angle = local.x.atan2(-local.z);
            let keys = if angle > 0.04 { "WD" } else if angle < -0.04 { "WA" } else { "W" };
            r.stage_drive(&feed, keys, 1. / 60.).unwrap();
            if feed.roads.get().unwrap().hit(r.pos.x as f64, r.pos.z as f64).is_none_or(|h| h.edge > 0.) {
                off += 1;
            }
            if tick % 300 == 0 {
                eprintln!("{tick} at {:?} speed {} next {next}", r.pos, r.speed);
            }
        }
        if !cut {
            assert!((r.pos - bend[6]).xz().length() < 5.);
        }
    }
}
