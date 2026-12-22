//! A fixed free-camera pose for screenshots only.
//!
//! `--capture-pose EX EY EZ at TX TY TZ FOV` or
//! `--capture-pose EX EY EZ angles YAW PITCH FOV` puts the main camera at the
//! world point (EX, EY, EZ), height included, looking at (TX, TY, TZ) or along
//! YAW and PITCH in degrees, with a perspective lens of FOV degrees (vertical).
//! The overhead camera and the player's controls are untouched: the pose is
//! only read when the flag is given, and the capture exits after saving
//! `target/pose.png`. The resolved pose is printed as one line starting with
//! [`REPORT_PREFIX`] so the capture script can store it beside the image.

use bevy::prelude::*;

/// The flag that requests a free-camera capture.
pub const FLAG: &str = "--capture-pose";
/// Prefix of the stdout line holding the resolved pose as JSON.
pub const REPORT_PREFIX: &str = "Free camera pose: ";
/// Narrowest and widest vertical field of view accepted, in degrees.
pub const FOV_RANGE: (f32, f32) = (10., 120.);
/// Steepest pitch accepted, in degrees: straight up or down has no stable
/// "up" direction, and the overhead capture already covers top-down views.
pub const PITCH_LIMIT: f32 = 85.;
/// Bounds of the island's world coordinates, in metres.
pub const XZ_LIMIT: f32 = 100_000.;
/// Lowest and highest eye or target height, in metres.
pub const Y_RANGE: (f32, f32) = (-50., 5_000.);
/// The eye and target must be at least this far apart, in metres.
pub const MIN_DISTANCE: f32 = 0.5;
/// The eye must be at least this far above the ground under it, in metres.
pub const MIN_CLEARANCE: f32 = 0.2;

/// A checked, resolved camera pose.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Where the camera stands, in world metres.
    pub eye: Vec3,
    /// A unit vector along the line of sight.
    pub forward: Vec3,
    /// The point the camera aims at: the given target, or 20 m along the
    /// line of sight for the angle form.
    pub target: Vec3,
    /// Vertical field of view in degrees.
    pub fov_deg: f32,
    /// Which form the pose was given in: `at` or `angles`.
    pub form: &'static str,
}

impl Pose {
    /// Heading in degrees: 0 looks toward -Z, 90 toward +X.
    pub fn yaw_deg(&self) -> f32 {
        self.forward.x.atan2(-self.forward.z).to_degrees()
    }

    /// Pitch in degrees: positive looks up.
    pub fn pitch_deg(&self) -> f32 {
        self.forward.y.clamp(-1., 1.).asin().to_degrees()
    }

    /// The camera transform for this pose.
    pub fn transform(&self) -> Transform {
        Transform::from_translation(self.eye).looking_to(self.forward, Vec3::Y)
    }

    /// The perspective lens for this pose.
    pub fn projection(&self) -> Projection {
        Projection::Perspective(PerspectiveProjection {
            fov: self.fov_deg.to_radians(),
            near: 0.1,
            far: 30_000.,
            ..default()
        })
    }

    /// The resolved pose as JSON, rounded to centimetres and hundredths of a
    /// degree so reruns print the same text.
    pub fn report(&self, seed: u64, minute: u64, ground_at_eye: Option<f32>) -> serde_json::Value {
        let r = |v: f32| ((v as f64) * 100.).round() / 100.;
        let v3 = |v: Vec3| [r(v.x), r(v.y), r(v.z)];
        serde_json::json!({
            "seed": seed,
            "minute": minute,
            "form": self.form,
            "eye": v3(self.eye),
            "target": v3(self.target),
            "yaw_deg": r(self.yaw_deg()),
            "pitch_deg": r(self.pitch_deg()),
            "fov_deg": r(self.fov_deg),
            "eye_above_ground": ground_at_eye.map(|g| r(self.eye.y - g)),
            "projection": "perspective",
        })
    }
}

/// Reads `--capture-pose` and its fields from the arguments. `Ok(None)` when
/// the flag is absent; an error names the first bad field.
pub fn from_args(args: &[String]) -> Result<Option<Pose>, String> {
    let Some(index) = args.iter().position(|a| a == FLAG) else {
        return Ok(None);
    };
    if args.iter().filter(|a| *a == FLAG).count() > 1 {
        return Err(format!("{FLAG} may be given only once"));
    }
    let rest: Vec<&str> = args[index + 1..].iter().map(String::as_str).collect();
    parse(&rest).map(Some)
}

/// Parses `EX EY EZ at TX TY TZ FOV` or `EX EY EZ angles YAW PITCH FOV`.
/// Extra fields after FOV are left for other flags.
pub fn parse(fields: &[&str]) -> Result<Pose, String> {
    const USAGE: &str =
        "--capture-pose needs EX EY EZ at TX TY TZ FOV or EX EY EZ angles YAW PITCH FOV";
    let number = |i: usize, name: &str| -> Result<f32, String> {
        let text = fields.get(i).ok_or_else(|| USAGE.to_string())?;
        let value: f32 = text
            .parse()
            .map_err(|_| format!("{FLAG}: {name} {text:?} is not a number"))?;
        if !value.is_finite() {
            return Err(format!("{FLAG}: {name} must be finite"));
        }
        Ok(value)
    };
    let point = |start: usize, what: &str| -> Result<Vec3, String> {
        let p = Vec3::new(
            number(start, &format!("{what} x"))?,
            number(start + 1, &format!("{what} y"))?,
            number(start + 2, &format!("{what} z"))?,
        );
        if p.x.abs() > XZ_LIMIT || p.z.abs() > XZ_LIMIT {
            return Err(format!(
                "{FLAG}: {what} x and z must be within ±{XZ_LIMIT} m"
            ));
        }
        if !(Y_RANGE.0..=Y_RANGE.1).contains(&p.y) {
            return Err(format!(
                "{FLAG}: {what} height must be between {} and {} m",
                Y_RANGE.0, Y_RANGE.1
            ));
        }
        Ok(p)
    };
    let eye = point(0, "eye")?;
    let (form, forward, target, fov) = match fields.get(3).copied() {
        Some("at") => {
            let target = point(4, "target")?;
            let offset = target - eye;
            if offset.length() < MIN_DISTANCE {
                return Err(format!(
                    "{FLAG}: eye and target must be at least {MIN_DISTANCE} m apart"
                ));
            }
            ("at", offset.normalize(), target, number(7, "FOV")?)
        }
        Some("angles") => {
            let yaw = number(4, "yaw")?;
            let pitch = number(5, "pitch")?;
            if yaw.abs() > 360. {
                return Err(format!("{FLAG}: yaw must be within ±360 degrees"));
            }
            if pitch.abs() > PITCH_LIMIT {
                return Err(format!(
                    "{FLAG}: pitch must be within ±{PITCH_LIMIT} degrees"
                ));
            }
            let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
            let forward = Vec3::new(
                yaw.sin() * pitch.cos(),
                pitch.sin(),
                -yaw.cos() * pitch.cos(),
            );
            ("angles", forward, eye + forward * 20., number(6, "FOV")?)
        }
        _ => return Err(USAGE.to_string()),
    };
    let pitch = forward.y.clamp(-1., 1.).asin().to_degrees();
    if pitch.abs() > PITCH_LIMIT {
        return Err(format!(
            "{FLAG}: the line of sight is {pitch:.1}° from level; keep it within ±{PITCH_LIMIT}°"
        ));
    }
    if !(FOV_RANGE.0..=FOV_RANGE.1).contains(&fov) {
        return Err(format!(
            "{FLAG}: FOV must be between {} and {} degrees",
            FOV_RANGE.0, FOV_RANGE.1
        ));
    }
    Ok(Pose {
        eye,
        forward,
        target,
        fov_deg: fov,
        form,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn free_camera_absent_flag_keeps_overhead() {
        assert_eq!(from_args(&args("42 --capture-town 600 400 180")), Ok(None));
    }

    #[test]
    fn free_camera_look_at_resolves_heading_pitch_and_lens() {
        let pose = from_args(&args(
            "42 --minute 900 --capture-pose 10 1.6 10 at 10 1.6 0 50",
        ))
        .unwrap()
        .unwrap();
        assert_eq!(pose.form, "at");
        assert_eq!(pose.eye, Vec3::new(10., 1.6, 10.));
        assert!(pose.forward.abs_diff_eq(Vec3::NEG_Z, 1e-6));
        assert!(pose.yaw_deg().abs() < 1e-3);
        assert!(pose.pitch_deg().abs() < 1e-3);
        assert_eq!(pose.fov_deg, 50.);
        let report = pose.report(42, 900, Some(0.1));
        assert_eq!(report["eye"], serde_json::json!([10.0, 1.6, 10.0]));
        assert_eq!(report["eye_above_ground"], serde_json::json!(1.5));
        assert_eq!(report["seed"], 42);
        assert_eq!(report["minute"], 900);
    }

    #[test]
    fn free_camera_angles_match_the_equivalent_target() {
        let angled = parse(&["0", "2", "0", "angles", "90", "-30", "60"]).unwrap();
        assert!((angled.yaw_deg() - 90.).abs() < 1e-3);
        assert!((angled.pitch_deg() + 30.).abs() < 1e-3);
        let target = angled.target;
        let at = parse(&[
            "0",
            "2",
            "0",
            "at",
            &target.x.to_string(),
            &target.y.to_string(),
            &target.z.to_string(),
            "60",
        ])
        .unwrap();
        assert!(at.forward.abs_diff_eq(angled.forward, 1e-4));
        let a = angled.transform();
        let b = at.transform();
        assert!(a.rotation.abs_diff_eq(b.rotation, 1e-4));
        // The camera's -Z axis is the line of sight.
        assert!((a.rotation * Vec3::NEG_Z).abs_diff_eq(angled.forward, 1e-5));
    }

    #[test]
    fn free_camera_same_arguments_give_the_same_report() {
        let text = "--capture-pose 512.3 4 -88 at 530 0.5 -70 45";
        let a = from_args(&args(text)).unwrap().unwrap();
        let b = from_args(&args(text)).unwrap().unwrap();
        assert_eq!(a.report(7, 5060, None), b.report(7, 5060, None));
    }

    #[test]
    fn free_camera_rejects_bad_poses() {
        let bad = [
            "--capture-pose",
            "--capture-pose 1 2 3",
            "--capture-pose 1 2 3 at 4 5 6",
            "--capture-pose 1 2 3 toward 4 5 6 50",
            "--capture-pose x 2 3 at 4 5 6 50",
            "--capture-pose NaN 2 3 at 4 5 6 50",
            "--capture-pose 1 inf 3 at 4 5 6 50",
            "--capture-pose 1 2 3 at 1 2 3 50",
            "--capture-pose 1 2 3 at 1.1 2 3 50",
            "--capture-pose 0 10 0 at 0 0 0 50",
            "--capture-pose 0 2 0 at 10 2 0 5",
            "--capture-pose 0 2 0 at 10 2 0 170",
            "--capture-pose 0 2 0 at 10 2 0 -40",
            "--capture-pose 0 2 0 angles 0 89 50",
            "--capture-pose 0 2 0 angles 720 0 50",
            "--capture-pose 200000 2 0 at 0 2 0 50",
            "--capture-pose 0 9000 0 at 0 2 400 50",
            "--capture-pose 0 2 0 at 10 2 0 50 --capture-pose 0 2 0 at 10 2 0 50",
        ];
        for text in bad {
            assert!(from_args(&args(text)).is_err(), "accepted {text:?}");
        }
    }
}
