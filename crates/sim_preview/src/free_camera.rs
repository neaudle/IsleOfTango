//! Shared perspective poses for player flight, saved photos and --capture-pose.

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
const NOTCHES_PER_DOUBLING: f32 = 2.;
/// The flying speeds the keys and the on-screen steps choose between, slowest
/// first, in metres per second, each with its name. The wheel still sets any
/// speed in between.
pub const GEARS: [(f32, &str); 5] =
    [(2., "Walk"), (6., "Jog"), (20., "Glide"), (60., "Fly"), (200., "Soar")];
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
    /// Steps along [`GEARS`]: positive is faster.
    pub gear: i8,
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
        fly.speed = GEARS[fly.gear()].0;
        fly
    }

    /// The step of [`GEARS`] nearest the cruising speed, by ratio.
    pub fn gear(&self) -> usize {
        let off = |gear: f32| (self.speed / gear).ln().abs();
        (0..GEARS.len())
            .min_by(|&a, &b| off(GEARS[a].0).total_cmp(&off(GEARS[b].0)))
            .unwrap_or(0)
    }

    /// Whether the cruising speed is exactly a step of [`GEARS`], rather
    /// than a speed the wheel left in between.
    pub fn in_gear(&self) -> bool {
        GEARS[self.gear()].0 == self.speed
    }

    /// Moves `steps` along [`GEARS`]. From a speed in between, the first
    /// step goes to the next gear in that direction.
    pub fn shift(&mut self, steps: i8) {
        for _ in 0..steps.unsigned_abs() {
            let next = if steps > 0 {
                GEARS.iter().find(|g| g.0 > self.speed * 1.001)
            } else {
                GEARS.iter().rev().find(|g| g.0 < self.speed * 0.999)
            };
            let Some(next) = next else { break };
            self.speed = next.0;
        }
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
        self.shift(input.gear);
        self.speed =
            (self.speed * (input.speed_notches / NOTCHES_PER_DOUBLING).exp2()).clamp(SPEED_RANGE.0, SPEED_RANGE.1);
        self.yaw = wrap(self.yaw + input.look.x);
        self.pitch = (self.pitch - input.look.y).clamp(-FLY_PITCH, FLY_PITCH);
        let mut flat = Vec3::new(input.right, 0., input.forward);
        if flat.length() > 1. {
            flat = flat.normalize();
        }
        let local = flat + Vec3::Y * input.up.clamp(-1., 1.);
        self.travel(local * self.pace(input.fast) * dt, &floor);
    }

    pub fn pace(&self, boosted: bool) -> f32 {
        if boosted { self.speed * FAST } else { self.speed }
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
    /// L keeps the mouse looking without a button held, until L again,
    /// the quick menu or a lost window gives the pointer back.
    locked: bool,
    /// This flight locked and hid the pointer and must give it back.
    grabbed: bool,
    pub boosted: bool,
    pub speed_hint_left: f32,
    /// A step of [`GEARS`] chosen on screen, taken on the next frame.
    pub gear_request: Option<usize>,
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
        speed: GEARS[1].0,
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

    /// L: keep the mouse looking, or give the pointer back.
    pub fn toggle_lock(&mut self) {
        self.locked = !self.locked;
    }

    pub fn unlock(&mut self) {
        self.locked = false;
    }

    pub fn locked(&self) -> bool {
        self.locked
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
            Fly::from_ordinary(v.camera_focus(), v.yaw, v.camera_tilt(), v.span, floor(feed))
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
        self.boosted = false;
        self.speed_hint_left = 0.;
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
            let chosen = self.gear_request.take().filter(|&g| g < GEARS.len());
            if let Some(gear) = chosen {
                fly.speed = GEARS[gear].0;
            }
            self.speed_hint_left = if input.speed_notches != 0.
                || input.gear != 0
                || chosen.is_some()
                || self.boosted != input.fast
            {
                1.6
            } else {
                (self.speed_hint_left - dt).max(0.)
            };
            self.boosted = input.fast;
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

/// Only a drag started over the world may grab the pointer.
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
    if !flight.active() || view.embodiment.is_some() || !window.focused || view.menu.is_some() {
        flight.looking = false;
        flight.locked = false;
    } else if flight.locked {
        flight.looking = true;
    } else if !mouse.pressed(MouseButton::Right) {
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
        // Space and Ctrl as in a noclip camera; E and Q still work.
        up: (held(Space) + held(KeyE)).min(1.)
            - (held(ControlLeft) + held(ControlRight) + held(KeyQ)).min(1.),
        forward: held(KeyW) - held(KeyS),
        look,
        fast: keys.any_pressed([ShiftLeft, ShiftRight]),
        speed_notches: wheel.clamp(-6., 6.),
        gear: (keys.any_just_pressed([KeyX, BracketRight]) as i8)
            - (keys.any_just_pressed([KeyZ, BracketLeft]) as i8),
    }
}

#[test]
fn gear_keys_step_through_named_speeds_and_stop_at_the_ends() {
    let mut fly = Fly { eye: Vec3::Y * 10., yaw: 0., pitch: 0., speed: GEARS[1].0, fov_deg: FLY_FOV };
    assert!(fly.in_gear());
    for (gear, expected) in [(1, 2), (1, 3), (1, 4), (1, 4), (-1, 3), (-3, 0), (-1, 0)] {
        fly.step(Controls { gear, ..default() }, 0.1, |_, _| 0.);
        assert_eq!((fly.gear(), fly.speed), (expected, GEARS[expected].0));
    }
    // The wheel leaves a speed between two gears; a key goes to the next one
    // in its direction instead of skipping it.
    fly.speed = 9.;
    assert!(!fly.in_gear());
    assert_eq!(fly.gear(), 1);
    fly.shift(1);
    assert_eq!(fly.speed, 20.);
    fly.speed = 9.;
    fly.shift(-1);
    assert_eq!(fly.speed, 6.);
    // A flight starts in a gear whatever the height it starts from.
    for span in [20., 300., 4_000.] {
        assert!(Fly::from_ordinary(Vec3::ZERO, 0.3, 0.9, span, |_, _| 0.).in_gear());
    }
}

#[test]
fn z_and_x_step_the_gear_once_a_press() {
    let mut held = ButtonInput::<KeyCode>::default();
    held.press(KeyCode::KeyX);
    assert_eq!(keys(&held, false, Vec2::ZERO, 0., 0.1).gear, 1);
    held.clear();
    assert_eq!(keys(&held, false, Vec2::ZERO, 0., 0.1).gear, 0, "held, not repeated");
    held.press(KeyCode::BracketLeft);
    assert_eq!(keys(&held, false, Vec2::ZERO, 0., 0.1).gear, -1);
}

#[test]
fn wheel_sets_cruising_speed_and_shift_only_boosts_while_held() {
    let mut fly = Fly { eye: Vec3::Y * 10., yaw: 0., pitch: 0., speed: 4., fov_deg: FLY_FOV };
    for (speed_notches, fast, expected) in [
        (2., false, 8.), (0., true, 32.), (0., false, 8.), (-2., false, 4.),
        (-50., false, SPEED_RANGE.0), (50., false, SPEED_RANGE.1),
    ] {
        let before = fly.eye;
        fly.step(Controls { forward: 1., speed_notches, fast, ..default() }, 1., |_, _| 0.);
        assert_eq!(fly.pace(fast), expected);
        assert_eq!(before.z - fly.eye.z, expected);
    }
}
