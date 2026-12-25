//! Wheels can lose purchase on a climb. Plant the claw on dry ground,
//! then draw the chassis towards that fixed point with the arm.
use super::*;

const TOE: f32 = 0.72;
const LOWER: f32 = 0.42;
const DRAW: f32 = 1.25;

pub(super) struct Pull {
    start: Vec3,
    pub tip: Vec3,
    end: Vec3,
    time: f32,
    pub safe: bool,
}

fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Pull {
    pub fn grip(&self) -> Vec3 {
        let hover = self.tip + Vec3::Y * 0.85;
        hover.lerp(
            self.tip + Vec3::Y * 0.12,
            ease(self.time / LOWER) - ease((self.time - LOWER - DRAW) / LOWER),
        )
    }

    pub fn prompt(&self) -> String {
        if self.time > 0. {
            return "Claw planted · pulling…".into();
        }
        if !self.safe {
            return "No purchase · aim farther out on clear, dry ground".into();
        }
        format!(
            "E   Plant claw and pull {:.1} m",
            self.end.distance(self.start)
        )
    }
}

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
        // A hit rocks the body on its springs. A dented one never runs true.
        let wobble = self.wheel.sin() * 0.022 * f32::from(feed.view.rover_dents);
        self.body = yaw
            * Quat::from_rotation_arc(Vec3::Y, normal.normalize())
            * Quat::from_rotation_x(self.bumps.jolt.x)
            * Quat::from_rotation_z(self.bumps.jolt.y + wobble);
    }

    pub(super) fn aim(&self, feed: &Feed, offset: Vec3) -> Pull {
        let flat = offset.with_y(0.).clamp_length_max(REACH);
        let tip = ground(feed, self.pos + flat);
        let end = ground(feed, tip - flat.normalize_or_zero() * TOE);
        let mut safe = flat.length() > TOE + 0.25 && tip.distance(self.pos) <= REACH + 0.01;
        // Sweep the whole stroke before committing. Never jump a narrow
        // wall or channel. Recover dropped cargo before using the claw.
        let mut prev = self.pos;
        for i in 1..=24 {
            if !safe {
                break;
            }
            let p = ground(feed, self.pos.lerp(tip, i as f32 / 24.));
            safe = self.clear(p) && (p.y - prev.y).abs() <= flat.length() / 24. * 1.15;
            prev = p;
        }
        Pull {
            start: self.pos,
            tip,
            end,
            time: 0.,
            safe,
        }
    }

    pub(super) fn pull_step(&mut self, feed: &Feed, motion: Vec3, press: bool, dt: f32) {
        let p = self.pull.as_mut().unwrap();
        if p.time == 0. && (!press || !p.safe) {
            if motion != Vec3::ZERO {
                let offset = p.tip - p.start + motion * dt * 1.6;
                self.pull = Some(self.aim(feed, offset));
            }
            return;
        }
        p.time += dt;
        let t = ease((p.time - LOWER) / DRAW);
        let next = ground(feed, p.start.lerp(p.end, t));
        let forward = Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z;
        self.wheel -= (next - self.pos).dot(forward) / 0.19;
        self.pos = next;
        if p.time >= LOWER * 2. + DRAW {
            self.pull = None;
            self.slipping = false;
            self.blocked = false;
        }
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
    r.frame(&feed, &step(KeyW), 0.016);
    assert!(r.slipping);
    assert_eq!(r.pos, start);
    assert!((r.body * Vec3::NEG_Z).y > 0.);
    r.frame(&feed, &step(KeyF), 0.05);
    let end = r.pull.as_ref().unwrap().end;
    r.frame(&feed, &step(KeyE), 0.05);
    let tip = r.pull.as_ref().unwrap().tip;
    for _ in 0..20 {
        r.frame(&feed, &ButtonInput::default(), 0.05);
    }
    assert_eq!(r.pull.as_ref().unwrap().tip, tip);
    assert!(r.pos.y > start.y && r.pos.y < end.y);
    for _ in 0..25 {
        r.frame(&feed, &ButtonInput::default(), 0.05);
    }
    assert!(r.pull.is_none() && !r.slipping);
    assert!(r.pos.distance(end) < 0.001);
    assert!(!r.aim(&feed, Vec3::ZERO).safe);
    r.pos = start;
    r.walls.push(scene::Footprint {
        centre: end,
        yaw: r.yaw,
        half: Vec2::splat(0.05),
    });
    r.frame(&feed, &step(KeyF), 0.05);
    assert!(!r.pull.as_ref().unwrap().safe);
    r.frame(&feed, &step(KeyE), 0.05);
    assert_eq!(r.pull.as_ref().unwrap().time, 0.);
    r.frame(&feed, &step(KeyF), 0.05);
    r.spill = Some(end);
    r.frame(&feed, &step(KeyF), 0.05);
    assert!(r.pull.is_none());
}
