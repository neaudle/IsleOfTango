//! Fine control of one transfer. Keep the bag clamped until it can be
//! set down safely. Only a completed placement changes stock.
use super::*;

const TOLERANCE: f32 = 0.25;

pub(super) struct Arm {
    from: Vec3,
    to: Vec3,
    pivot: Vec3,
    carriage: Vec3,
    velocity: Vec3,
    pub grip: Vec3,
    pub carrying: bool,
    pub unload: bool,
    lowering: bool,
    missed: bool,
    pub plate: bool,
}

impl Arm {
    pub fn new(pivot: Vec3, tray: Vec3, pad: Vec3, unload: bool) -> Self {
        let (from, to) = if unload { (tray, pad) } else { (pad, tray) };
        let carriage = pivot.with_y(tray.y.max(pad.y) + 0.62);
        Self {
            from,
            to,
            pivot,
            carriage,
            grip: carriage,
            unload,
            carrying: false,
            lowering: false,
            missed: false,
            plate: false,
            velocity: Vec3::ZERO,
        }
    }

    pub fn goal(&self) -> Vec3 {
        if self.carrying { self.to } else { self.from }
    }

    fn error(&self) -> Vec3 {
        (self.goal() - self.grip).with_y(0.)
    }

    pub fn aligned(&self) -> bool {
        self.error().length() <= TOLERANCE
    }

    pub fn prompt(&self, yaw: f32) -> String {
        let error = Quat::from_rotation_y(-yaw) * self.error();
        let action = if self.carrying { "set down" } else { "grip" };
        let target = if !self.carrying {
            if self.plate { "plate" } else { "bag" }
        } else if self.unload {
            "pad"
        } else {
            "tray"
        };
        if self.lowering {
            return "Lowering claw…".into();
        }
        if self.grip.y < self.carriage.y - 0.01 {
            return if self.missed {
                "Missed · lifting claw…"
            } else {
                if self.plate { "Lifting plate…" } else { "Lifting bag…" }
            }
            .into();
        }
        if self.aligned() {
            return format!("E   {action} · aligned with {target}");
        }
        let direction = if error.x.abs() > error.z.abs() {
            if error.x > 0. { "D →" } else { "A ←" }
        } else if error.z > 0. {
            "S ↓"
        } else {
            "W ↑"
        };
        let retry = if self.missed { "Missed · " } else { "" };
        format!(
            "{retry}{direction}   {:.0} cm to {target}",
            error.length() * 100.
        )
    }

    // A loaded claw trails the carriage on a damped spring. Test the
    // actual jaws at contact, so a swinging load can still miss.
    pub fn step(&mut self, motion: Vec3, lower: bool, dt: f32) -> bool {
        if lower && !self.lowering && self.grip.y >= self.carriage.y - 0.01 {
            self.lowering = true;
            self.missed = false;
        }
        let steps = (dt * 120.).ceil().max(1.) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            if !self.lowering && self.grip.y >= self.carriage.y - 0.01 {
                let offset = (self.carriage - self.pivot).with_y(0.) + motion * (1.45 * h);
                self.carriage = self.pivot.with_y(self.carriage.y) + offset.clamp_length_max(REACH);
            }
            let (spring, damping) = if self.carrying {
                (48., 6.)
            } else {
                (220., 26.)
            };
            self.velocity +=
                ((self.carriage - self.grip).with_y(0.) * spring - self.velocity * damping) * h;
            self.grip += self.velocity * h;
            // Stop short of the cooler if the driver lowers over it.
            let tray = if self.unload { self.from } else { self.to };
            let over_tray = (self.grip - tray).with_y(0.).length() < 0.48;
            let floor = if over_tray && !self.aligned() {
                self.goal().y.max(tray.y)
            } else {
                self.goal().y
            };
            if self.lowering {
                self.grip.y = (self.grip.y - h * 2.4).max(floor);
                if self.grip.y <= floor {
                    self.lowering = false;
                    self.missed = !self.aligned();
                    if !self.missed {
                        if self.carrying {
                            return true;
                        }
                        self.carrying = true;
                        self.grip = self.from;
                        self.carriage = self.from.with_y(self.carriage.y);
                        self.velocity = Vec3::ZERO;
                    }
                }
            } else {
                self.grip.y = (self.grip.y + h * 2.4).min(self.carriage.y);
            }
        }
        false
    }
}

#[test]
fn missed_set_down_keeps_the_same_bag() {
    for hz in [10, 30, 60, 120] {
        let mut arm = Arm::new(Vec3::ZERO, Vec3::Y * 0.8, Vec3::new(1.45, 0.28, 0.), true);
        let run = |arm: &mut Arm, motion, lower| {
            (0..hz).any(|i| arm.step(motion, lower && i == 0, 1. / hz as f32))
        };
        assert!(!run(&mut arm, Vec3::ZERO, true));
        assert!(arm.carrying);
        assert!(!run(&mut arm, Vec3::ZERO, true));
        assert!(arm.missed && arm.carrying);
        assert!(!run(&mut arm, Vec3::X, false));
        assert!(arm.grip.x < arm.carriage.x);
        assert!(!run(&mut arm, Vec3::ZERO, false));
        assert!(run(&mut arm, Vec3::ZERO, true));
    }
}
