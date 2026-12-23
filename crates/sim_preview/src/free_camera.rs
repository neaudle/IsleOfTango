//! The free camera: a fixed pose for screenshots, and the player's own
//! flying camera in ordinary Preview.
//!
//! `--capture-pose EX EY EZ at TX TY TZ FOV` or
//! `--capture-pose EX EY EZ angles YAW PITCH FOV` puts the main camera at the
//! world point (EX, EY, EZ), height included, looking at (TX, TY, TZ) or along
//! YAW and PITCH in degrees, with a perspective lens of FOV degrees (vertical).
//! The overhead camera and the player's controls are untouched: the pose is
//! only read when the flag is given, and the capture exits after saving
//! `target/pose.png`. The resolved pose is printed as one line starting with
//! [`REPORT_PREFIX`] so the capture script can store it beside the image.
//! `--game-only` hides the interface in that capture.
//!
//! [`Flight`] is the player's version: C (or the Free camera button) leaves
//! the ordinary camera where it is and flies a perspective eye from the same
//! spot. P saves a photo of the world without the interface, with the pose
//! written beside it as a `--capture-pose` command that redraws the same
//! frame. C or Escape puts the ordinary camera back as it was.

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

/// The flag that requests a free-camera capture.
pub const FLAG: &str = "--capture-pose";
/// Hides the interface in a `--capture-pose` frame, as a player's photo does.
pub const GAME_ONLY_FLAG: &str = "--game-only";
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

/// The ordinary-camera span the scenery is loaded for while this pose is
/// shown. The capture and the player's flight share it, so a replayed photo
/// draws the same roads, grass and smoke as the frame the player saw.
pub fn scenery_span(pose: &Pose) -> f32 {
    (pose.eye.distance(pose.target).max(20.) * 2.).clamp(30., 600.)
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

/// Closest the player's eye may come to the ground or the sea, in metres:
/// low enough to stand at a doorway at eye level, high enough that the near
/// plane never cuts into the road.
pub const EYE_CLEARANCE: f32 = 0.6;
/// Steepest look in flight, in degrees. One degree inside [`PITCH_LIMIT`], so
/// the rounded target in a recorded photo still parses.
pub const FLY_PITCH: f32 = 84.;
/// Slowest and fastest flying speeds, in metres per second.
pub const SPEED_RANGE: (f32, f32) = (1., 400.);
/// The player's lens, in degrees (vertical).
pub const FLY_FOV: f32 = 55.;
/// Farthest the eye starts from the ordinary camera's focus, in metres, so
/// entering from the whole-island view stays inside the lens's far plane.
const ENTRY_REACH: f32 = 2_500.;
/// Degrees of turn per pixel of mouse movement while looking.
const LOOK_PER_PIXEL: f32 = 0.12;
/// Degrees per second when looking with the arrow keys.
const KEY_LOOK: f32 = 70.;
/// Shift multiplies the speed by this much.
const FAST: f32 = 4.;
/// Each mouse-wheel notch multiplies or divides the speed by this much.
const SPEED_STEP: f32 = 1.25;
/// Where photos and their pose records are written.
pub const PHOTO_DIR: &str = "target/free-camera";
/// Prefix of the stdout line holding a photo's record as JSON.
pub const PHOTO_PREFIX: &str = "Free camera photo: ";

/// The player's flying eye. Yaw and pitch follow [`Pose`]: yaw 0 looks
/// toward -Z and 90 toward +X; positive pitch looks up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fly {
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// Metres per second before Shift.
    pub speed: f32,
    pub fov_deg: f32,
}

/// One frame of the player's input, already read from the keys and mouse.
/// Each axis is -1 to 1; `look` is in degrees of yaw and pitch.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Controls {
    pub right: f32,
    pub up: f32,
    pub forward: f32,
    pub look: Vec2,
    pub fast: bool,
    /// Mouse-wheel notches: positive is faster.
    pub speed_notches: f32,
}

fn forward_of(yaw: f32, pitch: f32) -> Vec3 {
    let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
    Vec3::new(
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        -yaw.cos() * pitch.cos(),
    )
}

/// Keeps a heading within -180 to 180 degrees.
fn wrap(yaw: f32) -> f32 {
    (yaw + 180.).rem_euclid(360.) - 180.
}

impl Fly {
    /// Starts at the ordinary camera's eye, looking at its focus, so the
    /// picture barely jumps. `floor` gives the ground or sea height at x, z.
    pub fn from_ordinary(
        focus: Vec3,
        yaw: f32,
        tilt: f32,
        span: f32,
        floor: impl Fn(f32, f32) -> f32,
    ) -> Self {
        // Along the overhead camera's line of sight, at the distance where
        // the wider flying lens shows the same `span` across the focus, so
        // the subject keeps its place and size; shortened when the ordinary
        // view is far out.
        let back = Quat::from_rotation_y(yaw) * Vec3::new(0., tilt.sin(), tilt.cos());
        let reach = crate::scene::overhead_distance(span, FLY_FOV.to_radians());
        let eye = focus + back * reach.min(ENTRY_REACH);
        let look = -back;
        let mut fly = Self {
            eye,
            yaw: wrap(look.x.atan2(-look.z).to_degrees()),
            pitch: look
                .y
                .clamp(-1., 1.)
                .asin()
                .to_degrees()
                .clamp(-FLY_PITCH, FLY_PITCH),
            speed: 1.,
            fov_deg: FLY_FOV,
        };
        fly.keep_clear(&floor);
        // Fast enough to cross the view in a few seconds, slow at eye level.
        let height = fly.eye.y - floor(fly.eye.x, fly.eye.z);
        fly.speed = (height * 0.6).clamp(4., 150.);
        fly
    }

    /// Where the eye looks, as a unit vector.
    pub fn forward(&self) -> Vec3 {
        forward_of(self.yaw, self.pitch)
    }

    /// Moves and turns for `dt` seconds of held input. Movement is flat
    /// along the heading, so looking down never drives the eye into the road;
    /// rise and descend are separate. The eye never goes below the ground or
    /// the sea, nor off the map.
    pub fn step(&mut self, input: Controls, dt: f32, floor: impl Fn(f32, f32) -> f32) {
        self.speed =
            (self.speed * SPEED_STEP.powf(input.speed_notches)).clamp(SPEED_RANGE.0, SPEED_RANGE.1);
        self.yaw = wrap(self.yaw + input.look.x);
        self.pitch = (self.pitch - input.look.y).clamp(-FLY_PITCH, FLY_PITCH);
        let mut flat = Vec3::new(input.right, 0., input.forward);
        if flat.length() > 1. {
            flat = flat.normalize();
        }
        let local = flat + Vec3::Y * input.up.clamp(-1., 1.);
        let pace = self.speed * if input.fast { FAST } else { 1. };
        self.travel(local * pace * dt, &floor);
    }

    /// Moves by `local` metres: x to the right, y up, z along the flat
    /// heading. Used by `step` and by playtest sessions, which give metres
    /// rather than held keys.
    pub fn travel(&mut self, local: Vec3, floor: &impl Fn(f32, f32) -> f32) {
        let yaw = self.yaw.to_radians();
        let ahead = Vec3::new(yaw.sin(), 0., -yaw.cos());
        let right = Vec3::new(yaw.cos(), 0., yaw.sin());
        self.eye += right * local.x + Vec3::Y * local.y + ahead * local.z;
        self.keep_clear(floor);
    }

    /// Turns by yaw and pitch degrees (positive pitch looks up).
    pub fn turn(&mut self, yaw: f32, pitch: f32) {
        self.yaw = wrap(self.yaw + yaw);
        self.pitch = (self.pitch + pitch).clamp(-FLY_PITCH, FLY_PITCH);
    }

    fn keep_clear(&mut self, floor: &impl Fn(f32, f32) -> f32) {
        self.eye.x = self.eye.x.clamp(-XZ_LIMIT, XZ_LIMIT);
        self.eye.z = self.eye.z.clamp(-XZ_LIMIT, XZ_LIMIT);
        let lowest = floor(self.eye.x, self.eye.z) + EYE_CLEARANCE;
        self.eye.y = self.eye.y.clamp(lowest, Y_RANGE.1 - 1.);
    }

    /// The pose shown and recorded. The target sits further ahead the higher
    /// the eye is, which sets the scenery span through [`scenery_span`]: close
    /// detail at eye level, the wider roads and fields from the air.
    pub fn pose(&self, floor: impl Fn(f32, f32) -> f32) -> Pose {
        let forward = self.forward();
        let height = (self.eye.y - floor(self.eye.x, self.eye.z)).max(0.);
        let reach = (height * 2. + 30.).clamp(30., 300.);
        Pose {
            eye: self.eye,
            forward,
            target: self.eye + forward * reach,
            fov_deg: self.fov_deg,
            form: "at",
        }
    }
}

/// The `--capture-pose` arguments that redraw this pose, in millimetres and
/// to 1/1000 of a degree so the replay matches the photo.
pub fn replay_args(pose: &Pose) -> Vec<String> {
    let n = |v: f32| format!("{:.3}", v);
    let mut args = vec![FLAG.to_string()];
    args.extend([pose.eye.x, pose.eye.y, pose.eye.z].map(n));
    args.push("at".into());
    args.extend([pose.target.x, pose.target.y, pose.target.z].map(n));
    args.push(n(pose.fov_deg));
    args.push(GAME_ONLY_FLAG.into());
    args
}

/// What the ordinary camera was doing when the player took over, so leaving
/// puts it back. Only camera fields: panels opened while flying stay open.
/// Not `PartialEq`: Bevy's `Projection` does not implement it.
#[derive(Debug, Clone)]
struct Prior {
    aim: Vec3,
    focus: Vec3,
    zoom: f32,
    span: f32,
    yaw: f32,
    tilt: f32,
    selected: usize,
    ferry: Option<crate::ferry::Crossing>,
    follow: bool,
    lens: Projection,
}

/// The camera fields the flight writes every frame. If they differ on the
/// next frame, something else (Find, News, Back, a panel link) moved the
/// ordinary camera on purpose, and the flight hands over to that view.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Written {
    aim: Vec3,
    zoom: f32,
    yaw: f32,
    tilt: f32,
    follow: bool,
}

impl Written {
    fn read(v: &crate::View) -> Self {
        Self {
            aim: v.aim,
            zoom: v.zoom,
            yaw: v.yaw,
            tilt: v.tilt,
            follow: v.follow,
        }
    }
}

/// A photo in progress: the interface is hidden for a few frames around the
/// one that is saved.
#[derive(Debug, Clone)]
struct Photo {
    path: String,
    /// Frames until the screenshot is taken; the interface is already
    /// hidden on the frame the photo is asked for.
    shoot_in: u8,
    /// Frames the interface stays hidden after the screenshot.
    linger: u8,
}

/// The player's free camera and its overhead return view.
#[derive(Resource, Default)]
pub struct Flight {
    fly: Option<Fly>,
    persist_mode: bool,
    open_in_flight: bool,
    prior: Option<Prior>,
    written: Option<Written>,
    photo: Option<Photo>,
    /// The right mouse button is held for looking, started over the world.
    looking: bool,
    /// This flight locked and hid the pointer and must give it back.
    grabbed: bool,
    /// A toolbar or hint button asked to enter (true) or leave (false).
    pub request: Option<bool>,
    /// The toolbar asked for a photo.
    pub photo_request: bool,
    /// The last photo's image path, shown in the hint.
    pub last_photo: Option<String>,
    claimed: std::collections::HashSet<String>,
}

/// The ground or sea under x, z: the eye stays above whichever is higher.
pub fn floor(feed: &crate::bridge::Feed) -> impl Fn(f32, f32) -> f32 + '_ {
    move |x: f32, z: f32| {
        (crate::terrain::surface(&feed.ground, x as f64, z as f64) as f32).max(crate::water::LEVEL)
    }
}

// Use the same local target directory as Preview's bookmarks and photos.
const PLAYER_MODE: &str = "target/preview-camera-mode.txt";

pub(crate) fn ordinary_launch(args: &[String]) -> bool {
    args.iter().enumerate().all(|(index, arg)| {
        matches!(arg.as_str(), "--watch-mode" | "--ambience")
            || (index == 0 && (arg == "random" || arg.parse::<u64>().is_ok()))
    })
}

fn prefers_flight(saved: Option<&str>) -> bool {
    saved.map(str::trim) != Some("overhead")
}

fn harbor_opening(feed: &crate::bridge::Feed) -> Option<Fly> {
    let pier = feed.fleet.piers.origin(0.)?;
    // Stand at walking height above the inshore deck, looking along the
    // public approach into Reach. Use the generated shoreline for this seed.
    let mut eye = pier.head().with_z(pier.shore.z + 24.);
    eye.y = eye.y.max(floor(feed)(eye.x, eye.z)) + 2.4;
    Some(Fly {
        eye,
        yaw: 0.,
        pitch: -3.,
        speed: 4.,
        fov_deg: FLY_FOV,
    })
}

impl Flight {
    pub(crate) fn for_player() -> Self {
        let saved = std::fs::read_to_string(PLAYER_MODE).ok();
        Self {
            persist_mode: true,
            open_in_flight: prefers_flight(saved.as_deref()),
            ..default()
        }
    }

    pub(crate) fn save_preference(&self, flying: bool) {
        if self.persist_mode {
            let mode = if flying { "free\n" } else { "overhead\n" };
            if let Err(error) =
                std::fs::create_dir_all("target").and_then(|()| std::fs::write(PLAYER_MODE, mode))
            {
                eprintln!("Could not save Preview camera mode: {error}");
            }
        }
    }

    pub(crate) fn open_player_view(
        &mut self,
        v: &mut crate::View,
        feed: &crate::bridge::Feed,
        lens: &mut Projection,
    ) {
        if std::mem::take(&mut self.open_in_flight) {
            self.enter_at(v, feed, lens, harbor_opening(feed));
        }
    }

    pub fn active(&self) -> bool {
        self.fly.is_some()
    }

    pub fn fly(&self) -> Option<&Fly> {
        self.fly.as_ref()
    }

    pub fn fly_mut(&mut self) -> Option<&mut Fly> {
        self.fly.as_mut()
    }

    pub fn looking(&self) -> bool {
        self.looking
    }

    /// The interface is hidden for a photo this frame.
    pub fn hiding_ui(&self) -> bool {
        self.photo.is_some()
    }

    /// A photo is waiting for its frame; the eye holds still meanwhile so
    /// the record matches the image.
    pub fn photo_pending(&self) -> bool {
        self.photo.as_ref().is_some_and(|p| p.shoot_in > 0)
    }

    /// Takes over from the ordinary camera. The simulation speed, the
    /// selected resident and the ordinary camera's own settings are left
    /// alone; they come back on [`Flight::leave`].
    pub fn enter(
        &mut self,
        v: &mut crate::View,
        feed: &crate::bridge::Feed,
        lens: &mut Projection,
    ) {
        self.enter_at(v, feed, lens, None);
    }

    fn enter_at(
        &mut self,
        v: &mut crate::View,
        feed: &crate::bridge::Feed,
        lens: &mut Projection,
        opening: Option<Fly>,
    ) {
        if self.fly.is_some() {
            return;
        }
        let fly = opening.unwrap_or_else(|| {
            // Match the overhead sight line, including its clearance over hills.
            let overhead = crate::scene::overhead_distance(v.span, crate::scene::OVERHEAD_FOV);
            let tilt = crate::scene::clear_tilt(v.focus, v.yaw, v.tilt, overhead, floor(feed));
            Fly::from_ordinary(v.focus, v.yaw, tilt, v.span, floor(feed))
        });
        self.prior = Some(Prior {
            aim: v.aim,
            focus: v.focus,
            zoom: v.zoom,
            span: v.span,
            yaw: v.yaw,
            tilt: v.tilt,
            selected: v.selected,
            ferry: v.ferry,
            follow: v.follow,
            lens: lens.clone(),
        });
        v.follow = false;
        *lens = fly.pose(floor(feed)).projection();
        self.fly = Some(fly);
        self.written = None;
        self.write(v, feed);
    }

    /// Puts the ordinary camera back as it was. If the resident or ferry it
    /// followed has gone, it stays where it was looking instead.
    pub fn leave(
        &mut self,
        v: &mut crate::View,
        feed: &crate::bridge::Feed,
        lens: &mut Projection,
    ) {
        self.fly = None;
        self.written = None;
        self.looking = false;
        if let Some(prior) = self.prior.take() {
            let people = feed.data.people.len().min(feed.view.poses.len());
            let ferry = prior
                .ferry
                .filter(|trip| feed.fleet.live.contains_key(trip));
            let resident = prior.selected < people && feed.data.people[prior.selected].is_active();
            v.aim = prior.aim;
            v.focus = prior.focus;
            v.zoom = prior.zoom;
            v.span = prior.span;
            v.yaw = prior.yaw;
            v.tilt = prior.tilt;
            v.ferry = ferry;
            v.follow = prior.follow && (ferry.is_some() || resident);
            if v.follow && ferry.is_none() {
                v.selected = prior.selected;
            }
            *lens = prior.lens;
        }
    }

    /// Hands over to a view something else chose while flying, keeping it
    /// rather than the one from before the flight.
    pub(crate) fn hand_over(&mut self, lens: &mut Projection) {
        self.fly = None;
        self.written = None;
        self.looking = false;
        if let Some(prior) = self.prior.take() {
            *lens = prior.lens;
        }
    }

    /// Points the ordinary camera's fields at what the eye sees, so the
    /// scenery near the eye is loaded as it is for `--capture-pose`.
    fn write(&mut self, v: &mut crate::View, feed: &crate::bridge::Feed) {
        let Some(fly) = self.fly else { return };
        let pose = fly.pose(floor(feed));
        v.aim = pose.target;
        v.focus = pose.target;
        v.span = scenery_span(&pose);
        v.zoom = v.span;
        self.written = Some(Written::read(v));
    }

    /// One frame of flight: hand over if something else moved the camera,
    /// otherwise move by the input and return the camera transform.
    pub fn frame(
        &mut self,
        v: &mut crate::View,
        feed: &crate::bridge::Feed,
        lens: &mut Projection,
        input: Controls,
        dt: f32,
    ) -> Option<Transform> {
        if self.fly.is_none() {
            return None;
        }
        if self.written.is_some_and(|w| w != Written::read(v)) {
            self.hand_over(lens);
            return None;
        }
        if !self.photo_pending()
            && let Some(fly) = self.fly.as_mut()
        {
            fly.step(input, dt, floor(feed));
        }
        self.write(v, feed);
        let pose = self.fly?.pose(floor(feed));
        // Embodiment borrows the main lens while leaving the flight pose here.
        if !matches!(&*lens, Projection::Perspective(p) if p.fov == pose.fov_deg.to_radians() && p.far == 30_000.)
        {
            *lens = pose.projection();
        }
        Some(pose.transform())
    }

    /// Starts a photo of the current eye and writes its pose record. Returns
    /// the record, or None when not flying or a photo is already under way.
    pub fn photo(&mut self, feed: &crate::bridge::Feed) -> Option<serde_json::Value> {
        let fly = self.fly?;
        if self.photo.is_some() {
            return None;
        }
        let ground = floor(feed);
        let pose = fly.pose(&ground);
        let path = photo_name(feed.seed, feed.view.minute, |p| {
            self.claimed.contains(p) || std::path::Path::new(p).exists()
        });
        self.claimed.insert(path.clone());
        let terrain =
            crate::terrain::surface(&feed.ground, pose.eye.x as f64, pose.eye.z as f64) as f32;
        let mut record = pose.report(feed.seed, feed.view.minute, Some(terrain));
        let mut replay = vec![
            feed.seed.to_string(),
            "--minute".into(),
            feed.view.minute.to_string(),
        ];
        replay.extend(replay_args(&pose));
        record["image"] = serde_json::json!(path);
        record["camera"] = serde_json::json!("player free camera");
        record["speed_m_per_s"] = serde_json::json!((fly.speed * 100.).round() / 100.);
        record["replay"] = serde_json::json!(replay);
        let json_path = path.trim_end_matches(".png").to_string() + ".json";
        let written = std::fs::create_dir_all(PHOTO_DIR).and_then(|_| {
            std::fs::write(
                &json_path,
                serde_json::to_string_pretty(&record).unwrap_or_default(),
            )
        });
        if let Err(why) = written {
            eprintln!("free camera: could not write {json_path}: {why}");
        }
        record["record"] = serde_json::json!(json_path);
        println!("{PHOTO_PREFIX}{record}");
        self.photo = Some(Photo {
            path: path.clone(),
            shoot_in: 1,
            linger: 2,
        });
        self.last_photo = Some(path);
        Some(record)
    }
}

/// `target/free-camera/sSEED-mMINUTE.png`, numbered when that is taken.
pub fn photo_name(seed: u64, minute: u64, taken: impl Fn(&str) -> bool) -> String {
    let plain = format!("{PHOTO_DIR}/s{seed}-m{minute}.png");
    if !taken(&plain) {
        return plain;
    }
    (2u32..)
        .map(|n| format!("{PHOTO_DIR}/s{seed}-m{minute}-{n}.png"))
        .find(|p| !taken(p))
        .expect("some numbered name is free")
}

/// Hides the interface while a photo is taken, or for a `--game-only`
/// capture. Runs after egui has drawn: the shapes are dropped, the texture
/// updates are kept so the next frame's interface draws normally.
pub fn hide_ui(
    flight: Res<Flight>,
    game_only: Option<Res<GameOnly>>,
    mut outputs: Query<&mut bevy_egui::EguiRenderOutput, With<crate::pip::MainCam>>,
) {
    if !(flight.hiding_ui() || game_only.is_some()) {
        return;
    }
    for mut output in &mut outputs {
        output.paint_jobs.clear();
    }
}

/// Set by `--game-only`.
#[derive(Resource)]
pub struct GameOnly;

/// Takes the photo's screenshot once the interface has been hidden.
pub fn photos(mut commands: Commands, mut flight: ResMut<Flight>) {
    let Some(photo) = flight.photo.as_mut() else {
        return;
    };
    if photo.shoot_in > 0 {
        photo.shoot_in -= 1;
        if photo.shoot_in == 0 {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(photo.path.clone()));
        }
    } else if photo.linger > 0 {
        photo.linger -= 1;
    } else {
        flight.photo = None;
    }
}

/// Looking with the mouse: hold the right button over the world. The
/// pointer is locked and hidden only while it is held, and given back as
/// soon as it is released, the window loses focus or the flight ends.
pub fn pointer(
    mut flight: ResMut<Flight>,
    mouse: Res<ButtonInput<MouseButton>>,
    view: Res<crate::View>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
) {
    let Ok((window, mut cursor)) = windows.single_mut() else {
        flight.looking = false;
        return;
    };
    if !flight.active()
        || view.embodiment.is_some()
        || !window.focused
        || !mouse.pressed(MouseButton::Right)
    {
        flight.looking = false;
    } else if mouse.just_pressed(MouseButton::Right) && !view.pointer {
        flight.looking = true;
    }
    let want = flight.looking;
    if want != flight.grabbed {
        cursor.grab_mode = if want {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
        cursor.visible = !want;
        flight.grabbed = want;
    }
}

/// Reads this frame's flying input. Only called while flying and while no
/// text field has the keyboard.
pub fn keys(
    keys: &ButtonInput<KeyCode>,
    looking: bool,
    mouse: Vec2,
    wheel: f32,
    dt: f32,
) -> Controls {
    use KeyCode::*;
    let held = |k| if keys.pressed(k) { 1.0 } else { 0.0 };
    let mut look = Vec2::new(0., (held(ArrowDown) - held(ArrowUp)) * KEY_LOOK * dt);
    if looking {
        look += mouse * LOOK_PER_PIXEL;
    }
    Controls {
        right: held(KeyD) - held(KeyA),
        up: held(KeyE) - held(KeyQ),
        forward: held(KeyW) - held(KeyS),
        look,
        fast: keys.any_pressed([ShiftLeft, ShiftRight]),
        speed_notches: wheel.clamp(-6., 6.),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn player_camera_startup_respects_explicit_launches_and_saved_mode() {
        for launch in ["", "42", "random --ambience", "--watch-mode"] {
            assert!(ordinary_launch(&args(launch)), "{launch}");
        }
        for launch in [
            "--capture-harbor",
            "42 --capture-pose",
            "42 --minute 5060",
            "--scenario example.json",
            "--playtest example.json",
            "--bench",
        ] {
            assert!(!ordinary_launch(&args(launch)), "{launch}");
        }
        assert!(prefers_flight(None));
        assert!(prefers_flight(Some("free\n")));
        assert!(!prefers_flight(Some("overhead\n")));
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

    fn flat(_: f32, _: f32) -> f32 {
        0.
    }

    #[test]
    fn free_camera_flight_moves_by_elapsed_time() {
        let start = Fly {
            eye: Vec3::new(0., 10., 0.),
            yaw: 90.,
            pitch: 0.,
            speed: 8.,
            fov_deg: FLY_FOV,
        };
        let input = Controls {
            forward: 1.,
            up: 1.,
            ..default()
        };
        let mut once = start;
        once.step(input, 1., flat);
        let mut twice = start;
        twice.step(input, 0.5, flat);
        twice.step(input, 0.5, flat);
        assert!(once.eye.abs_diff_eq(twice.eye, 1e-4));
        // Yaw 90 faces +X; forward stays flat, rise is separate.
        assert!(once.eye.abs_diff_eq(Vec3::new(8., 18., 0.), 1e-4));
        let mut fast = start;
        fast.step(
            Controls {
                fast: true,
                ..input
            },
            1.,
            flat,
        );
        assert!((fast.eye.x - 32.).abs() < 1e-3);
    }

    #[test]
    fn free_camera_flight_stays_above_ground_and_within_pitch() {
        let mut fly = Fly {
            eye: Vec3::new(0., 3., 0.),
            yaw: 0.,
            pitch: 0.,
            speed: 20.,
            fov_deg: FLY_FOV,
        };
        let hill = |x: f32, _: f32| x * 0.5;
        fly.step(
            Controls {
                up: -1.,
                look: Vec2::new(0., 500.),
                ..default()
            },
            1.,
            hill,
        );
        assert_eq!(fly.eye.y, EYE_CLEARANCE);
        assert_eq!(fly.pitch, -FLY_PITCH);
        // Walking uphill lifts the eye with the ground.
        fly.yaw = 90.;
        fly.step(
            Controls {
                forward: 1.,
                ..default()
            },
            1.,
            hill,
        );
        assert!((fly.eye.y - (10. + EYE_CLEARANCE)).abs() < 1e-4);
        fly.turn(0., 400.);
        assert_eq!(fly.pitch, FLY_PITCH);
        fly.turn(200., 0.);
        assert!((-180. ..=180.).contains(&fly.yaw));
    }

    fn scene_reach(span: f32) -> f32 {
        crate::scene::overhead_distance(span, FLY_FOV.to_radians())
    }

    #[test]
    fn free_camera_flight_starts_where_the_ordinary_camera_looks() {
        let focus = Vec3::new(100., 0., 50.);
        let (yaw, tilt, span) = (-0.57, 0.67, 316.);
        let fly = Fly::from_ordinary(focus, yaw, tilt, span, flat);
        let back = Quat::from_rotation_y(yaw) * Vec3::new(0., tilt.sin(), tilt.cos());
        assert!(fly.forward().abs_diff_eq(-back, 1e-4));
        assert!(fly.eye.abs_diff_eq(focus + back * scene_reach(span), 1e-2));
        // The same span fills the view height at the focus in both lenses.
        let lens_height = |distance: f32, fov: f32| 2. * distance * (fov / 2.).tan();
        let overhead = crate::scene::overhead_distance(span, crate::scene::OVERHEAD_FOV);
        assert!((lens_height(overhead, crate::scene::OVERHEAD_FOV) - span).abs() < 1e-2);
        assert!((lens_height(scene_reach(span), FLY_FOV.to_radians()) - span).abs() < 1e-2);
        assert!((SPEED_RANGE.0..=SPEED_RANGE.1).contains(&fly.speed));
        // Straight down is held just inside the limit.
        let top = Fly::from_ordinary(focus, 0., 1.57, 45_000., flat);
        assert_eq!(top.pitch, -FLY_PITCH);
        assert!(top.eye.distance(focus) <= ENTRY_REACH + 1e-2);
    }

    #[test]
    fn free_camera_photo_replay_redraws_the_same_pose() {
        for (pitch, height) in [
            (0., 1.7),
            (-FLY_PITCH, 0.6),
            (FLY_PITCH, 40.),
            (-12.5, 300.),
        ] {
            let fly = Fly {
                eye: Vec3::new(512.34, height, -88.8),
                yaw: 133.3,
                pitch,
                speed: 5.,
                fov_deg: FLY_FOV,
            };
            let pose = fly.pose(flat);
            let args = replay_args(&pose);
            assert_eq!(args.last().map(String::as_str), Some(GAME_ONLY_FLAG));
            let replay = from_args(&args).unwrap().unwrap();
            assert!(replay.eye.abs_diff_eq(pose.eye, 1e-3));
            assert!(replay.forward.abs_diff_eq(pose.forward, 1e-4));
            assert!((scenery_span(&replay) - scenery_span(&pose)).abs() < 0.01);
        }
    }

    #[test]
    fn free_camera_photo_names_never_overwrite() {
        let mut taken = std::collections::HashSet::new();
        for expected in ["s7-m100.png", "s7-m100-2.png", "s7-m100-3.png"] {
            let name = photo_name(7, 100, |p| taken.contains(p));
            assert_eq!(name, format!("{PHOTO_DIR}/{expected}"));
            taken.insert(name);
        }
    }
}
