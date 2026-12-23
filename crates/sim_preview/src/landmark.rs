//! What each outlying settlement is recognised by, and how the camera arrives.
//!
//! Storm Cape Light gets its working beacon: a banded tower beside the keepers'
//! tower building (`content/rooms/light/0069-light-tower.toml`), a lantern that
//! glows by day, lights at dusk, in fog or while a keeper is tending the lamp
//! (`content/craft/duties/0102-light-tower-lamp.toml`), and sweeps its beam when
//! it is lit. A station whose shelf holds no signal lamp stands dark. A
//! limewashed compound wall rings the keepers' yard, open wherever a kernel
//! street or the trail passes. Kittiwake Island gets the mast of its
//! weather hut, whose sock streams the way the kernel's wind blows.
//!
//! Settlement buttons use `shot` to frame the station around those landmarks
//! and the real ground behind them. Presentation only: nothing here reaches the
//! kernel.
use crate::terrain::Surface;
use crate::{
    Feed, View,
    scene::{Part, center, color, world},
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::{Act, Content};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Tower radius at its foot, metres.
const TOWER_FOOT: f32 = 4.6;
const TOWER_TOP: f32 = 3.1;
/// Height of the gallery deck above the tower's foot.
const GALLERY: f32 = 27.;
/// Lantern glass between these heights above the tower's foot.
const GLASS: (f32, f32) = (28.1, 31.1);
const BEAM_LENGTH: f32 = 240.;
const WHITE: u32 = 0xf1ede2;
const RED: u32 = 0xa8322c;
const IRON: u32 = 0x2d3134;
const LAMP_DUTY: &str = "light-tower-lamp";

/// The tower room and the point on the ground the tower stands on: against
/// the back wall of the keepers' tower building, away from its door.
pub fn tower_site(d: &Content, ground: &Surface) -> Option<(usize, Vec3)> {
    let j = d.rooms.iter().position(|r| r.key == "light-tower")?;
    let c = center(&d.rooms[j]);
    let door = d.door(j).map(world)?;
    let back = (c - door).with_y(0.);
    let half = back.length();
    let back = back.normalize_or(Vec3::X);
    let p = c + back * (half + TOWER_FOOT + 0.4);
    let y = crate::terrain::surface(ground, p.x as f64, p.z as f64).max(0.) as f32;
    Some((j, p.with_y(y)))
}

pub fn tending_lamp(d: &Content, pose: &crate::bridge::Pose, i: usize) -> bool {
    pose.act == Act::Work
        && pose.duty.is_some_and(|k| d.duties[k].key == LAMP_DUTY)
        && d.rooms[pose.room].key == "light-tower"
        && d.people[i].is_active()
}

/// The weather hut and the foot of its mast: 3.5 m out behind the hut's
/// back wall, straight back from its door, on the real ground.
pub fn mast_site(d: &Content, ground: &Surface) -> Option<(usize, Vec3)> {
    let j = d
        .rooms
        .iter()
        .position(|r| r.key == crate::furniture::WEATHER_HUT)?;
    let door = d.door(j).map(world)?;
    let c = center(&d.rooms[j]);
    let back = (c - door).with_y(0.);
    let p = c + back.normalize_or(Vec3::Z) * (back.length() + 3.5);
    Some((
        j,
        p.with_y(crate::terrain::surface(ground, p.x as f64, p.z as f64).max(0.) as f32),
    ))
}

/// The duty that takes the weather observer out to the mast.
const MAST_DUTY: &str = "kitt-weather-hut-mast";
/// The duty that takes the weather observer down to the tide staff.
pub const TIDE_DUTY: &str = "kitt-weather-hut-tide";
/// The tide staff's model (`scripts/blender-props.py`, batch "tide"). Its
/// painted zero is `STAFF_ZERO` over the origin and the board faces +Z.
const STAFF_MODEL: &str = "models/tango/weather/tide_staff.glb#Scene0";
const STAFF_ZERO: f32 = 0.55;
/// The staff's painted zero is set this far below mean sea level, so the
/// lowest spring ebb (`sim_core::tide_height`, at most 0.78 m) still reads
/// on its 1.6 m board.
pub const STAFF_DATUM: f64 = 0.8;
/// Share of an outdoor round spent walking each way; the rest is spent at
/// the instrument.
pub const ROUND_WALK: f64 = 0.2;

/// The water on the staff, in metres above its painted zero, at `minute`:
/// the kernel's tide plus the staff's fixed datum. The sea in the preview
/// stands at the same tide, so the board and the water agree.
pub fn staff_reading(minute: u64) -> f64 {
    sim_core::tide_height(minute) + STAFF_DATUM
}

/// How far through an outdoor round the shift is, 0 at its start and 1 at
/// its end.
pub fn round_progress(feed: &Feed, a: &crate::bridge::Pose) -> f64 {
    ((feed.view.visual_time() - a.start as f64) / (a.end.max(a.start + 1) - a.start) as f64)
        .clamp(0., 1.)
}

/// Kittiwake's tide staff and where its reader stands. The staff is set at
/// the strand's waterline, found by walking the real ground from the middle
/// of the strand toward the nearest open sea until it drops just under mean
/// sea level, so the tide laps its foot for most of the day. The origin is
/// placed so the painted zero sits `STAFF_DATUM` under mean sea. The reader
/// stands on the last ground above a spring high water, at most 5 m back.
/// Returns the staff's origin and the reader's spot.
pub fn tide_staff_site(d: &Content, ground: &Surface) -> Option<(Vec3, Vec3)> {
    let strand = d.rooms.iter().find(|r| r.key == "kitt-strand")?;
    let start = center(strand);
    let (dir, far) = seaward(ground, start);
    if far <= 0. {
        return None;
    }
    let level = crate::water::LEVEL;
    let height = |p: Vec2| crate::terrain::surface(ground, p.x as f64, p.y as f64) as f32;
    let from = Vec2::new(start.x, start.z);
    let mut dry = None;
    let mut s = 0.;
    while s <= far + 25. {
        let p = from + dir * s;
        let h = height(p);
        if h < level - 0.3 {
            let mut stand = dry.unwrap_or(p - dir * 1.5);
            if p.distance(stand) > 5. {
                stand = p - dir * 5.;
            }
            let staff = Vec3::new(p.x, level - STAFF_DATUM as f32 - STAFF_ZERO, p.y);
            let stand = Vec3::new(stand.x, height(stand).max(level), stand.y);
            return Some((staff, stand));
        }
        // A spring high water reaches 0.78 m over mean sea.
        if h >= level + 0.85 {
            dry = Some(p);
        }
        s += 0.5;
    }
    None
}

/// The observer on "Checking the mast" leaves the console, goes out of the
/// front door and round the hut to the mast's foot, stays there looking up
/// at the sock and the anemometer for most of the shift, and walks back in
/// before it ends. The shift's own start and end time the walk, so one trip
/// is made per mast check, never on a loop. "Taking the tide" makes the same
/// trip down to the tide staff on the strand.
pub fn weather_round_pose(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let d = &feed.data;
    let a = feed.view.poses.get(i)?;
    let duty = &d.duties[a.duty?].key;
    if duty == MAST_DUTY {
        let (j, foot) = mast_site(d, &feed.ground)?;
        // Stand a pace off the mast, on the hut's side of it, and go round
        // the side away from the instrument bay.
        let q = crate::scene::facing(d, j);
        let stand = foot + q * Vec3::new(-1.2, 0., 0.8);
        let stand = stand.with_y(
            crate::terrain::surface(&feed.ground, stand.x as f64, stand.z as f64).max(0.) as f32,
        );
        hut_round_pose(feed, i, stand, foot, Some(-1.))
    } else if duty == TIDE_DUTY {
        let (staff, stand) = tide_staff_site(d, &feed.ground)?;
        hut_round_pose(feed, i, stand, staff, None)
    } else {
        None
    }
}

/// The walk out of the weather hut to `stand`, the wait there facing
/// `look`, and the walk back in, timed by the shift. `side` picks which end
/// of the hut the walk goes round (room-local -x or +x); `None` takes the
/// side nearer the destination.
fn hut_round_pose(
    feed: &Feed,
    i: usize,
    stand: Vec3,
    look: Vec3,
    side: Option<f32>,
) -> Option<(Vec3, Option<f64>, bool)> {
    let (d, f) = (&feed.data, &feed.view);
    let a = f.poses.get(i)?;
    if !matches!(a.act, Act::Work | Act::Assist)
        || d.rooms[a.room].key != crate::furniture::WEATHER_HUT
        || a.end <= a.start
    {
        return None;
    }
    let j = a.room;
    let r = &d.rooms[j];
    let q = crate::scene::facing(d, j);
    let (w, l) = (r.width as f32 / 2., r.depth as f32 / 2.);
    let door_x = r.door_x as f32;
    let size = Vec2::new(r.width as f32, r.depth as f32);
    let (console, _) =
        crate::furniture::weather_stand(size, crate::furniture::WeatherStand::Console);
    // Room-local points; the destination is brought into the same frame.
    // The door is on the room's +z face.
    let target = q.inverse() * (stand - center(r));
    let side = side.unwrap_or(if target.x < 0. { -1. } else { 1. }) * (w + 2.);
    let inside = |x: f32, z: f32| center(r) + q * Vec3::new(x, 0., z);
    let outside = |x: f32, z: f32| {
        let p = center(r) + q * Vec3::new(x, 0., z);
        p.with_y(
            crate::terrain::surface(&feed.ground, p.x as f64, p.z as f64)
                .max(f64::from(crate::water::LEVEL)) as f32,
        )
    };
    let mut path = vec![
        inside(console.x, console.y),
        inside(door_x, l - 1.2),
        outside(door_x, l + 2.),
    ];
    // Anything not out in front of the hut is reached round its side.
    if target.z < l + 2. {
        path.push(outside(side, l + 2.));
        path.push(outside(side, target.z.max(-l - 2.)));
    }
    path.push(stand);
    let t = round_progress(feed, a) as f32;
    let walk = ROUND_WALK as f32;
    let (leg_t, back) = if t < walk {
        (t / walk, false)
    } else if t > 1. - walk {
        ((1. - t) / walk, true)
    } else {
        let up = look - stand;
        return Some((stand, Some(f64::from(up.z.atan2(up.x))), false));
    };
    let lengths: Vec<f32> = path.windows(2).map(|p| p[0].distance(p[1])).collect();
    let mut along = leg_t * lengths.iter().sum::<f32>();
    for (k, &length) in lengths.iter().enumerate() {
        if along <= length || k == lengths.len() - 1 {
            let u = (along / length.max(1e-3)).clamp(0., 1.);
            let at = path[k].lerp(path[k + 1], u);
            let step = if back {
                path[k] - path[k + 1]
            } else {
                path[k + 1] - path[k]
            };
            return Some((at, Some(f64::from(step.z.atan2(step.x))), true));
        }
        along -= length;
    }
    None
}

/// The live needle over the recording console's painted wind dial, with the
/// turn of the console face it sits on.
#[derive(Component)]
pub struct WindDial(pub Quat);

/// The dial's sweep: calm points down-left, 100 km/h down-right.
pub fn dial_angle(wind_kmh: f32) -> f32 {
    let sweep = 0.75 * PI;
    sweep - (wind_kmh / 100.).clamp(0., 1.) * 2. * sweep
}

pub fn keeper_pose(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    if !tending_lamp(&feed.data, &feed.view.poses[i], i) {
        return None;
    }
    let (_, foot) = tower_site(&feed.data, &feed.ground)?;
    // The approach looks from the west. Put the keeper on that side of
    // the deck, between the lantern housing and the railing, facing the lens.
    let at = foot + Vec3::new(-(TOWER_TOP + 0.42), GALLERY + 0.5, 0.);
    Some((at, Some(0.), false))
}

/// Unit direction (x east, z south) from `p` to the nearest open sea, and how
/// far it is, found by walking the real ground outward in 16 directions.
pub fn seaward(ground: &Surface, p: Vec3) -> (Vec2, f32) {
    let level = f64::from(crate::water::LEVEL);
    let mut best = (Vec2::X, f32::MAX);
    for k in 0..16 {
        let a = k as f32 / 16. * TAU;
        let dir = Vec2::new(a.cos(), a.sin());
        let mut d = 25.;
        while d < 4000. && d < best.1 {
            let q = Vec2::new(p.x, p.z) + dir * d;
            if ground.kernel.height(q.x as f64, q.y as f64) < level {
                best = (dir, d);
                break;
            }
            d += 25.;
        }
    }
    if best.1 == f32::MAX {
        best.1 = 0.;
    }
    best
}

/// A composed camera: where it looks, from which side and how wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub aim: Vec3,
    pub yaw: f32,
    pub tilt: f32,
    pub span: f32,
}

impl Shot {
    pub fn apply(self, v: &mut View) {
        v.follow = false;
        v.ferry = None;
        v.inspect = false;
        v.room = None;
        v.peek = None;
        v.peek_ferry = None;
        v.atlas = false;
        if v.focus.distance(self.aim) > 1800. {
            v.focus = self.aim;
        }
        v.aim = self.aim;
        v.yaw = self.yaw;
        v.tilt = self.tilt;
        v.zoom = self.span;
    }

    /// True when the view is already on (or easing into) this shot.
    pub fn framed(self, v: &View) -> bool {
        v.aim.distance(self.aim) < 5. && (v.zoom - self.span).abs() < 1.
    }
}

/// Camera yaw that puts the eye on the side opposite `toward`, turned a
/// little so buildings show two faces.
fn yaw_facing(toward: Vec2, turn: f32) -> f32 {
    (-toward.x).atan2(-toward.y) + turn
}

/// Reverse the Cape reveal for an approach over open water.
pub fn cape_from_sea(mut shot: Shot) -> Shot {
    shot.yaw += PI;
    shot
}

/// The arrival shot for settlement `town`, close or wide; `None` for towns
/// that keep the plain framing.
pub fn shot(d: &Content, ground: &Surface, town: usize, wide: bool) -> Option<Shot> {
    let settlement = d.settlements.get(town)?;
    let yard = center(&d.rooms[d.center(town)]).with_y(0.);
    match settlement.key.as_str() {
        "light" => {
            let (_, tower) = tower_site(d, ground)?;
            let (sea, far) = seaward(ground, tower);
            let yaw = yaw_facing(sea, 0.32);
            Some(if wide {
                Shot {
                    aim: yard.lerp(tower, 0.55),
                    yaw,
                    tilt: 0.6,
                    span: (yard.distance(tower) * 0.85).max(820.),
                }
            } else {
                Shot {
                    aim: tower + Vec3::new(sea.x, 0., sea.y) * (far * 0.3).min(85.),
                    yaw,
                    tilt: 0.5,
                    span: 280.,
                }
            })
        }
        // A low islet: a near-broadside look from the landing side across the
        // water, so the sheds, mast and cottages sit as one low line on the sea.
        "kittiwake" => {
            let rooms: Vec<Vec3> = d
                .rooms
                .iter()
                .enumerate()
                .filter(|(j, r)| d.district(*j) == town && !r.outdoor && r.building != "outside")
                .map(|(_, r)| center(r).with_y(0.))
                .collect();
            let mid = rooms.iter().sum::<Vec3>() / rooms.len().max(1) as f32;
            // The ferry landing the island is reached from.
            let landing = d
                .rooms
                .iter()
                .enumerate()
                .find(|(j, r)| {
                    d.district(*j) == town && matches!(r.portal, sim_core::Portal::Ferry)
                })
                .map(|(_, r)| center(r).with_y(0.))
                .unwrap_or(yard);
            let toward = Vec2::new(mid.x - landing.x, mid.z - landing.z).normalize_or(Vec2::X);
            let yaw = yaw_facing(toward, -0.45);
            Some(if wide {
                Shot {
                    aim: mid,
                    yaw,
                    tilt: 0.62,
                    span: 820.,
                }
            } else {
                Shot {
                    aim: mid.lerp(landing, 0.2),
                    yaw,
                    tilt: 0.42,
                    span: 250.,
                }
            })
        }
        "driftbank" => Some(Shot {
            aim: yard + Vec3::Z * if wide { 60. } else { 18. },
            yaw: yaw_facing(Vec2::Y, -0.28),
            tilt: 0.52,
            span: if wide { 550. } else { 220. },
        }),
        "alder-cut" | "switchback" => {
            let road = &d.rooms[d.center(town)];
            let approach = center(&d.rooms[road.parent]) - yard;
            Some(Shot {
                aim: if wide { yard + approach * 0.18 } else { yard },
                yaw: yaw_facing(-Vec2::new(approach.x, approach.z), 0.25),
                tilt: 0.63,
                span: if wide { 620. } else { 200. },
            })
        }
        _ => None,
    }
}

/// Each settlement's close and wide arrival shots, worked out once.
#[derive(Resource, Default)]
pub struct Arrivals(pub Vec<Option<(Shot, Shot)>>);

/// The lit lantern's material and the tower it belongs to.
#[derive(Resource)]
pub struct Beacon {
    glass: Handle<StandardMaterial>,
    beam: Handle<StandardMaterial>,
}

#[derive(Component)]
pub struct BeaconLight;

/// The pivot both beam cones turn about.
#[derive(Component)]
pub struct Beam;

#[derive(Component)]
pub struct Windsock;

#[derive(Component)]
pub struct SockSeam(usize);

const SLEEVES: [&str; 3] = [
    "models/tango/weather/kittiwake_windsock_1.glb#Scene0",
    "models/tango/weather/kittiwake_windsock_2.glb#Scene0",
    "models/tango/weather/kittiwake_windsock_3.glb#Scene0",
];

fn sock_pitch(wind: f32, seconds: f32, section: usize) -> f32 {
    let lift = ((wind - 2.) / 32.).clamp(0., 1.);
    let section = section as f32;
    let droop = -0.06 - (1. - lift) * (0.42 + 0.22 * section);
    let ripple = (seconds * (2.1 + 2.7 * lift) - section * 0.82).sin();
    droop + ripple * (0.02 + 0.05 * lift) * (1. + section * 0.35)
}

#[test]
fn windsock_original_exports_and_wind_response() {
    for path in SLEEVES {
        let path = path
            .strip_prefix("models/tango/")
            .unwrap()
            .strip_suffix("#Scene0")
            .unwrap();
        let asset = crate::tango_models::read(path);
        assert!((180..=220).contains(&asset.triangles));
        assert!(asset.min[0] > -0.07 && asset.max[0] > 1. && asset.max[0] < 1.05);
        assert!(asset.metallic.iter().all(|&m| m == 0.));
    }
    for section in 0..3 {
        assert!(sock_pitch(4., 0., section) < sock_pitch(42., 0., section) - 0.20);
    }
    assert!(sock_pitch(4., 0., 2) < sock_pitch(4., 0., 0));
    assert_ne!(sock_pitch(42., 0., 2), sock_pitch(42., 0.35, 2));
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let d = &feed.data;
    let ground = &feed.ground;
    commands.insert_resource(Arrivals(
        (0..d.settlements.len())
            .map(|town| Some((shot(d, ground, town, false)?, shot(d, ground, town, true)?)))
            .collect(),
    ));
    let paint = |materials: &mut Assets<StandardMaterial>, c: u32| {
        materials.add(StandardMaterial {
            base_color: color(c),
            perceptual_roughness: 0.8,
            ..default()
        })
    };
    let (white, red, iron, basalt, lime, coping) = (
        paint(&mut materials, WHITE),
        paint(&mut materials, RED),
        paint(&mut materials, IRON),
        paint(&mut materials, 0x5b5952),
        paint(&mut materials, crate::style::LIMEWASH),
        paint(&mut materials, 0x8f8a7f),
    );
    if let Some((j, foot)) = tower_site(d, ground) {
        let part = || Part {
            room: j,
            roof: true,
            wall: false,
        };
        let mut piece = |mesh: Mesh, m: &Handle<StandardMaterial>, at: Vec3, q: Quat| {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(m.clone()),
                Transform::from_translation(foot + at).with_rotation(q),
                part(),
            ));
        };
        let id = Quat::IDENTITY;
        piece(
            Cylinder::new(TOWER_FOOT + 1., 1.4)
                .mesh()
                .resolution(16)
                .build(),
            &basalt,
            Vec3::Y * 0.5,
            id,
        );
        // Shaft in limewash with two red day-mark bands, tapering upward.
        let radius = |y: f32| TOWER_FOOT + (TOWER_TOP - TOWER_FOOT) * (y - 1.2) / (GALLERY - 1.2);
        let bands = [1.2, 9.5, 14.5, 20.5, 24.5, GALLERY];
        for (k, w) in bands.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            piece(
                ConicalFrustum {
                    radius_top: radius(b),
                    radius_bottom: radius(a),
                    height: b - a,
                }
                .mesh()
                .resolution(20)
                .build(),
                if k % 2 == 1 { &red } else { &white },
                Vec3::Y * (a + b) / 2.,
                id,
            );
        }
        // Stair windows up the yard side, so the tower reads as climbed.
        let yard = center(&d.rooms[d.rooms[j].parent]);
        let inward = (yard - foot).with_y(0.).normalize_or(-Vec3::X);
        for y in [5.5, 12., 17.5, 23.] {
            let at = inward * (radius(y) - 0.1) + Vec3::Y * y;
            piece(
                Cuboid::new(0.4, 1.4, 0.8).mesh().build(),
                &iron,
                at,
                Quat::from_rotation_y((-inward.z).atan2(inward.x)),
            );
        }
        piece(
            Cylinder::new(TOWER_TOP + 1.2, 0.5)
                .mesh()
                .resolution(20)
                .build(),
            &iron,
            Vec3::Y * (GALLERY + 0.25),
            id,
        );
        piece(
            Torus::new(TOWER_TOP + 1.05, TOWER_TOP + 1.2).mesh().build(),
            &iron,
            Vec3::Y * (GALLERY + 1.4),
            id,
        );
        for k in 0..12 {
            let a = k as f32 / 12. * TAU;
            piece(
                Cylinder::new(0.06, 1.0).mesh().resolution(4).build(),
                &iron,
                Vec3::new(a.cos(), 0., a.sin()) * (TOWER_TOP + 1.12) + Vec3::Y * (GALLERY + 0.95),
                id,
            );
        }
        piece(
            Cylinder::new(2.7, GLASS.0 - GALLERY - 0.5)
                .mesh()
                .resolution(16)
                .build(),
            &iron,
            Vec3::Y * (GALLERY + 0.5 + (GLASS.0 - GALLERY - 0.5) / 2.),
            id,
        );
        let glass = materials.add(StandardMaterial {
            base_color: color(0xfff1c8),
            emissive: LinearRgba::rgb(3., 2.4, 1.2),
            perceptual_roughness: 0.2,
            ..default()
        });
        let h = GLASS.1 - GLASS.0;
        commands.spawn((
            Mesh3d(meshes.add(Cylinder::new(2.5, h).mesh().resolution(16).build())),
            MeshMaterial3d(glass.clone()),
            Transform::from_translation(foot + Vec3::Y * (GLASS.0 + h / 2.)),
            part(),
            NotShadowCaster,
        ));
        let mut piece = |mesh: Mesh, m: &Handle<StandardMaterial>, at: Vec3, q: Quat| {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(m.clone()),
                Transform::from_translation(foot + at).with_rotation(q),
                part(),
            ));
        };
        for k in 0..8 {
            let a = k as f32 / 8. * TAU;
            piece(
                Cuboid::new(0.14, h, 0.14).mesh().build(),
                &iron,
                Vec3::new(a.cos(), 0., a.sin()) * 2.52 + Vec3::Y * (GLASS.0 + h / 2.),
                id,
            );
        }
        piece(
            Cone::new(3.0, 2.3).mesh().resolution(16).build(),
            &iron,
            Vec3::Y * (GLASS.1 + 1.15),
            id,
        );
        piece(
            Sphere::new(0.45).mesh().ico(1).unwrap(),
            &iron,
            Vec3::Y * (GLASS.1 + 2.6),
            id,
        );
        let lamp = foot + Vec3::Y * (GLASS.0 + h / 2.);
        commands.spawn((
            BeaconLight,
            PointLight {
                intensity: 0.,
                color: crate::style::raw(crate::style::LAMP),
                range: 110.,
                radius: 1.5,
                ..default()
            },
            Transform::from_translation(lamp),
        ));
        let beam = materials.add(StandardMaterial {
            base_color: Color::srgba(1., 0.93, 0.7, 0.),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            double_sided: true,
            ..default()
        });
        let cone = meshes.add(Cone::new(11., BEAM_LENGTH).mesh().resolution(16).build());
        commands
            .spawn((Beam, Transform::from_translation(lamp), Visibility::Hidden))
            .with_children(|pivot| {
                for side in [1., -1.] {
                    pivot.spawn((
                        Mesh3d(cone.clone()),
                        MeshMaterial3d(beam.clone()),
                        Transform::from_translation(Vec3::X * side * BEAM_LENGTH / 2.)
                            .with_rotation(Quat::from_rotation_z(side * FRAC_PI_2)),
                        NotShadowCaster,
                    ));
                }
            });
        commands.insert_resource(Beacon { glass, beam });
        compound_wall(
            &mut commands,
            &mut meshes,
            d,
            ground,
            d.district(j),
            foot,
            &lime,
            &coping,
        );
    }
    if let Some((j, room)) = d
        .rooms
        .iter()
        .enumerate()
        .find(|(_, r)| r.key == "kitt-ferry")
    {
        let center = center(room);
        let foot = center.with_y(
            crate::terrain::surface(ground, center.x as f64, center.z as f64).max(0.) as f32,
        );
        let w = room.width as f32;
        let depth = room.depth as f32;
        let timber = paint(&mut materials, crate::style::WOOD);
        let mut piece = |size: Vec3, at: Vec3, finish: &Handle<StandardMaterial>, roof| {
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::from_size(size))),
                MeshMaterial3d(finish.clone()),
                Transform::from_translation(foot + at),
                Part {
                    room: j,
                    roof,
                    wall: false,
                },
            ));
        };
        piece(
            Vec3::new(w + 1., 0.35, depth + 1.),
            Vec3::Y * 5.8,
            &iron,
            true,
        );
        for x in [-w * 0.44, w * 0.44] {
            for z in [-depth * 0.42, depth * 0.42] {
                piece(
                    Vec3::new(0.45, 5.8, 0.45),
                    Vec3::new(x, 2.9, z),
                    &timber,
                    false,
                );
            }
        }
        let board = Vec3::new(-w * 0.44, 2.8, -depth * 0.42);
        piece(Vec3::new(4.8, 2.5, 0.22), board, &timber, false);
        piece(
            Vec3::new(4.4, 2.1, 0.08),
            board + Vec3::Z * 0.15,
            &white,
            false,
        );
    }
    // Kittiwake's weather mast, behind the hut whose people read it.
    if let Some((j, foot)) = mast_site(d, ground)
        && let Some(door) = d.door(j).map(world)
    {
        let part = || Part {
            room: j,
            // The mast stands outside: opening a nearby roof must not hide it.
            roof: false,
            wall: false,
        };
        // The case is mounted next to the entrance, clear of the walk.
        let rotation = crate::scene::facing(d, j);
        let board = door + rotation * Vec3::new(4.2, 2.6, 0.32);
        for (size, position, finish) in [
            (Vec3::new(4.8, 2.6, 0.24), board, &iron),
            (
                Vec3::new(4.3, 2.1, 0.08),
                board + rotation * Vec3::Z * 0.15,
                &white,
            ),
            (
                Vec3::new(3.7, 0.28, 0.05),
                board + rotation * Vec3::new(0., 0.65, 0.21),
                &red,
            ),
        ] {
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::from_size(size))),
                MeshMaterial3d(finish.clone()),
                Transform::from_translation(position).with_rotation(rotation),
                part(),
            ));
        }

        let mast = 13.;
        let mut piece = |mesh: Mesh, m: &Handle<StandardMaterial>, at: Vec3, q: Quat| {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(m.clone()),
                Transform::from_translation(foot + at).with_rotation(q),
                part(),
            ));
        };
        piece(
            Cylinder::new(0.16, mast).mesh().resolution(8).build(),
            &white,
            Vec3::Y * mast / 2.,
            Quat::IDENTITY,
        );
        piece(
            Cuboid::new(2.4, 0.12, 0.12).mesh().build(),
            &iron,
            Vec3::Y * (mast - 1.6),
            Quat::IDENTITY,
        );
        for k in 0..3 {
            let a = k as f32 / 3. * TAU;
            piece(
                Sphere::new(0.22).mesh().ico(1).unwrap(),
                &iron,
                Vec3::new(a.cos() * 0.6, mast + 0.25, a.sin() * 0.6),
                Quat::IDENTITY,
            );
        }
        commands
            .spawn((
                Windsock,
                Transform::from_translation(foot + Vec3::Y * (mast - 0.6)),
                Visibility::default(),
                part(),
            ))
            .with_children(|pivot| {
                pivot.spawn(SceneRoot(server.load(SLEEVES[0])));
                pivot
                    .spawn((
                        SockSeam(1),
                        Transform::from_translation(Vec3::X),
                        Visibility::default(),
                    ))
                    .with_children(|first| {
                        first.spawn(SceneRoot(server.load(SLEEVES[1])));
                        first
                            .spawn((
                                SockSeam(2),
                                Transform::from_translation(Vec3::X),
                                Visibility::default(),
                            ))
                            .with_children(|second| {
                                second.spawn(SceneRoot(server.load(SLEEVES[2])));
                            });
                    });
            });
    }
    // Kittiwake's tide staff at the strand's waterline, its painted board
    // turned to the observer who reads it.
    if let Some((staff, stand)) = tide_staff_site(d, ground) {
        let toward = stand - staff;
        commands.spawn((
            SceneRoot(server.load(STAFF_MODEL)),
            Transform::from_translation(staff)
                .with_rotation(Quat::from_rotation_y(toward.x.atan2(toward.z))),
        ));
    }
}

/// A limewashed wall round the keepers' yard: the bounds of the station's
/// rooms and tower plus a margin, open wherever a street or trail crosses.
#[allow(clippy::too_many_arguments)]
fn compound_wall(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    d: &Content,
    ground: &Surface,
    town: usize,
    tower: Vec3,
    lime: &Handle<StandardMaterial>,
    coping: &Handle<StandardMaterial>,
) {
    let mut lo = Vec2::new(tower.x, tower.z) - Vec2::splat(TOWER_FOOT + 2.);
    let mut hi = Vec2::new(tower.x, tower.z) + Vec2::splat(TOWER_FOOT + 2.);
    for (j, r) in d.rooms.iter().enumerate() {
        if d.district(j) != town || r.z > 0. {
            continue;
        }
        let half = (r.width.max(r.depth) / 2.) as f32;
        let c = Vec2::new(r.x as f32, r.y as f32);
        lo = lo.min(c - Vec2::splat(half));
        hi = hi.max(c + Vec2::splat(half));
    }
    let (lo, hi) = (lo - Vec2::splat(9.), hi + Vec2::splat(9.));
    let corners = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)];
    let streets: Vec<(Vec2, Vec2)> = d
        .streets()
        .iter()
        .map(|s| {
            (
                Vec2::new(s.a[0] as f32, s.a[1] as f32),
                Vec2::new(s.b[0] as f32, s.b[1] as f32),
            )
        })
        .collect();
    let wall = meshes.add(Cuboid::new(1., 1., 1.));
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let len = a.distance(b);
        let gates: Vec<f32> = streets
            .iter()
            .filter_map(|&(p, q)| crossing(a, b, p, q))
            .map(|t| t * len)
            .collect();
        let dir = (b - a) / len;
        let steps = (len / 5.).ceil() as usize;
        let step = len / steps as f32;
        for i in 0..steps {
            let s = (i as f32 + 0.5) * step;
            if gates.iter().any(|g| (g - s).abs() < 4. + step / 2.) {
                continue;
            }
            let m = a + dir * s;
            let y = crate::terrain::surface(ground, m.x as f64, m.y as f64) as f32;
            if y < crate::water::LEVEL + 0.5 {
                continue;
            }
            let turn = Quat::from_rotation_y(-dir.y.atan2(dir.x));
            let at = Vec3::new(m.x, y, m.y);
            commands.spawn((
                Mesh3d(wall.clone()),
                MeshMaterial3d(lime.clone()),
                Transform {
                    translation: at + Vec3::Y * 0.6,
                    rotation: turn,
                    scale: Vec3::new(step + 0.05, 2.0, 1.1),
                },
            ));
            commands.spawn((
                Mesh3d(wall.clone()),
                MeshMaterial3d(coping.clone()),
                Transform {
                    translation: at + Vec3::Y * 1.68,
                    rotation: turn,
                    scale: Vec3::new(step + 0.05, 0.18, 1.4),
                },
            ));
        }
    }
}

/// Where segment `pq` crosses segment `ab`, as a fraction along `ab`.
fn crossing(a: Vec2, b: Vec2, p: Vec2, q: Vec2) -> Option<f32> {
    let r = b - a;
    let s = q - p;
    let den = r.perp_dot(s);
    if den.abs() < 1e-6 {
        return None;
    }
    let t = (p - a).perp_dot(s) / den;
    let u = (p - a).perp_dot(r) / den;
    ((0. ..=1.).contains(&t) && (0. ..=1.).contains(&u)).then_some(t)
}

pub fn shine(
    feed: Res<Feed>,
    view: Res<View>,
    time: Res<Time>,
    beacon: Option<Res<Beacon>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lights: Query<&mut PointLight, With<BeaconLight>>,
    mut beams: Query<
        (&mut Transform, &mut Visibility),
        (With<Beam>, Without<Windsock>, Without<SockSeam>),
    >,
    mut socks: Query<
        (&mut Transform, Option<&SockSeam>),
        (Or<(With<Windsock>, With<SockSeam>)>, Without<Beam>),
    >,
    mut dials: Query<
        (&WindDial, &mut Transform),
        (
            With<WindDial>,
            Without<Beam>,
            Without<Windsock>,
            Without<SockSeam>,
        ),
    >,
) {
    let drift = crate::smoke::drift(&feed);
    let heading = (-drift.y).atan2(drift.x);
    let wind = crate::water::wind_kmh(&feed);
    for (WindDial(face), mut dial) in &mut dials {
        // Keep the console's turn; only the spin about the dial face changes.
        let q = *face * Quat::from_rotation_z(dial_angle(wind));
        if !dial.rotation.abs_diff_eq(q, 1e-4) {
            dial.rotation = q;
        }
    }
    let seconds = time.elapsed_secs();
    for (mut sock, seam) in &mut socks {
        // Root turns downwind; each seam contributes only its relative bend.
        let q = if let Some(SockSeam(section)) = seam {
            Quat::from_rotation_z(
                sock_pitch(wind, seconds, *section) - sock_pitch(wind, seconds, *section - 1),
            )
        } else {
            Quat::from_rotation_y(heading) * Quat::from_rotation_z(sock_pitch(wind, seconds, 0))
        };
        if sock.rotation != q {
            sock.rotation = q;
        }
    }
    let Some(beacon) = beacon else { return };
    let minute = if view.atmosphere {
        feed.view.minute
    } else {
        172 * 1440 + 660
    };
    let dark = 1. - crate::scene::day_amount(minute);
    let fog = view.atmosphere && feed.view.weather.fog;
    let tending = feed.view.light_lit
        && feed
            .view
            .poses
            .iter()
            .enumerate()
            .any(|(i, pose)| tending_lamp(&feed.data, pose, i));
    // Lit from dusk to dawn and in fog, as the street lamps are, but only
    // while the station's shelf holds a signal lamp: a light out of lamps
    // stands dark in the fog it is meant for.
    let stocked = feed.view.light_lit;
    let on = if stocked {
        dark.max(if fog { 0.8 } else { 0. })
    } else {
        0.
    };
    let glow = 0.35 + if tending { 0.9 } else { 0. } + 2.6 * on;
    // `get_mut` alone marks a material modified, so compare before writing.
    let emissive = LinearRgba::rgb(9., 7., 3.6) * glow;
    if materials
        .get(&beacon.glass)
        .is_some_and(|m| m.emissive != emissive)
        && let Some(m) = materials.get_mut(&beacon.glass)
    {
        m.emissive = emissive;
    }
    let alpha = (on * 0.2 + if tending { 0.07 } else { 0. }).min(0.24);
    let want = Color::srgba(1., 0.93, 0.7, alpha);
    if materials
        .get(&beacon.beam)
        .is_some_and(|m| m.base_color != want)
        && let Some(m) = materials.get_mut(&beacon.beam)
    {
        m.base_color = want;
    }
    for mut light in &mut lights {
        let i = 2.0e6 * on + if tending { 4.0e5 } else { 0. };
        if light.intensity != i {
            light.intensity = i;
        }
    }
    let shown = alpha > 0.01 && view.roofs;
    for (mut pivot, mut vis) in &mut beams {
        // One sweep every eight seconds of real time, whatever the sim speed.
        pivot.rotation = Quat::from_rotation_y((time.elapsed_secs() * TAU / 8.) % (2. * PI));
        vis.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn island() -> (sim_core::Sim, Surface) {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let ground = Surface::new(42, &sim.state().data, sim.drainage());
        (sim, ground)
    }

    #[test]
    fn landmark_tower_stands_behind_the_tower_building_on_dry_ground() {
        let (sim, ground) = island();
        let d = &sim.state().data;
        let (j, foot) = tower_site(d, &ground).expect("Storm Cape tower");
        let r = &d.rooms[j];
        // Clear of the building it adjoins, but touching it.
        let gap = Vec2::new(foot.x - r.x as f32, foot.z - r.y as f32).length();
        assert!(gap > (r.width.min(r.depth) / 2.) as f32, "{gap}");
        assert!(
            gap < (r.width.max(r.depth) / 2.) as f32 + TOWER_FOOT + 2.,
            "{gap}"
        );
        assert!(foot.y >= 55., "{foot}");
        let approach = r.parent;
        let yard = d.rooms[approach].parent;
        assert_eq!(d.rooms[approach].key, "light-headland");
        assert_eq!(d.rooms[yard].key, "light-yard");
        assert!(!d.approach(yard, approach).is_empty());
        let store = d.rooms.iter().position(|r| r.key == "light-store").unwrap();
        let keeper = d.people.iter().position(|p| p.job == j).unwrap();
        let route = d
            .route_for(keeper, store, j)
            .expect("keeper can reach the tower");
        assert!(route.contains(&approach));
        for pair in d.leg(yard, approach).points().windows(2) {
            for step in 0..=10 {
                let t = f64::from(step) / 10.;
                let p: [f64; 3] =
                    std::array::from_fn(|k| pair[0][k] + (pair[1][k] - pair[0][k]) * t);
                let actual = crate::terrain::surface(&ground, p[0], p[1]);
                assert!(
                    (actual - p[2]).abs() < 0.5,
                    "path at {p:?}, ground {actual}"
                );
            }
        }
        // The lower edge of the revolving beam clears the ridge behind it.
        for k in 0..32 {
            let angle = k as f32 * TAU / 32.;
            for distance in (10..=BEAM_LENGTH as i32).step_by(5) {
                let distance = distance as f32;
                let p = foot + Vec3::new(angle.cos(), 0., angle.sin()) * distance;
                let edge = foot.y + (GLASS.0 + GLASS.1) / 2. - 11. * distance / BEAM_LENGTH;
                let actual = crate::terrain::surface(&ground, p.x as f64, p.z as f64) as f32;
                assert!(actual < edge, "beam at {p:?}, ground {actual}, edge {edge}");
            }
        }
        // No other room of the station under the tower.
        for (k, o) in d.rooms.iter().enumerate() {
            if k == j || d.district(k) != d.district(j) || o.building == "outside" {
                continue;
            }
            let half = Vec2::new(o.width as f32, o.depth as f32).max_element() / 2.;
            let off = Vec2::new(foot.x - o.x as f32, foot.z - o.y as f32).abs();
            assert!(off.max_element() > half, "tower inside {}", o.key);
        }
    }

    #[test]
    fn tide_staff_stands_at_kittiwake_waterline_with_a_dry_reading_spot() {
        let (sim, ground) = island();
        let d = &sim.state().data;
        let (staff, stand) = tide_staff_site(d, &ground).expect("Kittiwake tide staff");
        let level = crate::water::LEVEL;
        let at = |p: Vec3| crate::terrain::surface(&ground, p.x as f64, p.z as f64) as f32;
        // The foot is just under mean sea, so the tide laps it; the board's
        // zero is under the lowest ebb and its top over the highest flood.
        let foot = at(staff);
        assert!(foot < level, "foot {foot}");
        // Seated on the ground, not standing proud of a drop.
        assert!(foot > staff.y - 0.15, "foot {foot} origin {}", staff.y);
        let zero = staff.y + STAFF_ZERO;
        assert!(zero < level - 0.78 && zero + 1.6 > level + 0.78, "{zero}");
        for m in (0..1440).step_by(7) {
            let r = staff_reading(m);
            assert!((0. ..=1.6).contains(&r), "minute {m}: {r}");
        }
        // The reader stands close by on the shore, and the walk from the hut
        // is a short stroll, not across the island.
        assert!(
            stand.distance(staff.with_y(stand.y)) <= 5.1,
            "{stand} {staff}"
        );
        assert!(at(stand) > foot, "{stand}");
        let hut = d
            .rooms
            .iter()
            .find(|r| r.key == crate::furniture::WEATHER_HUT)
            .unwrap();
        let away = center(hut).with_y(0.).distance(stand.with_y(0.));
        assert!(away > 20. && away < 400., "{away}");
    }

    #[test]
    fn landmark_light_shot_looks_toward_the_real_sea_and_widens() {
        let (sim, ground) = island();
        let d = &sim.state().data;
        let town = d.settlements.iter().position(|t| t.key == "light").unwrap();
        let (_, tower) = tower_site(d, &ground).unwrap();
        let (sea, far) = seaward(&ground, tower);
        // Storm Cape faces the open ocean to the east (see `surf.rs`).
        assert!(sea.x > 0.5, "{sea:?}");
        assert!(far > 100. && far < 350., "{far}");
        let close = shot(d, &ground, town, false).unwrap();
        let wide = shot(d, &ground, town, true).unwrap();
        // The eye sits on the landward side, looking out over the tower.
        let eye = Quat::from_rotation_y(close.yaw) * Vec3::Z;
        assert!(Vec2::new(eye.x, eye.z).dot(sea) < -0.7, "{eye}");
        assert!(close.aim.distance(tower) < close.span * 0.4);
        let sea_eye = Quat::from_rotation_y(cape_from_sea(close).yaw) * Vec3::Z;
        assert!(Vec2::new(sea_eye.x, sea_eye.z).dot(sea) > 0.7);
        // Wide: enough ground to reach the sea beyond the ridge.
        assert!(wide.span > close.span * 3.);
        let depth = wide.span / wide.tilt.sin() / 2.;
        let reach = (Vec2::new(wide.aim.x - tower.x, wide.aim.z - tower.z)).dot(sea) + depth;
        assert!(reach > far, "reach {reach} far {far}");
    }

    #[test]
    fn seed_42_finds_two_lamp_duties_and_an_inactive_control() {
        let mut sim = sim_core::Sim::new(42, sim_core::ISLAND);
        let mut shifts = Vec::new();
        let mut control = None;
        for minute in (4800..14 * 1440).step_by(15) {
            sim.advance(minute);
            let d = &sim.state().data;
            let worker = sim.active_residents().find_map(|person| {
                let a = sim.get(person.id);
                (a.act == Act::Work && a.duty.is_some_and(|k| d.duties[k].key == LAMP_DUTY))
                    .then_some((person.id, a.start))
            });
            if let Some(shift) = worker {
                if !shifts.is_empty() && (control.is_none() || shifts.contains(&shift)) {
                    continue;
                }
                let frame = crate::bridge::Frame::read(&sim, shift.0);
                assert!(tending_lamp(d, &frame.poses[shift.0], shift.0));
                shifts.push(shift);
                println!(
                    "Gallery active at minute {minute}: {}",
                    d.people[shift.0].name
                );
            } else if !shifts.is_empty() && control.is_none() {
                let frame = crate::bridge::Frame::read(&sim, shifts[0].0);
                assert!(
                    !frame
                        .poses
                        .iter()
                        .enumerate()
                        .any(|(i, p)| tending_lamp(d, p, i))
                );
                control = Some(minute);
                println!("Gallery inactive at minute {minute}");
            }
            if shifts.len() >= 2 && control.is_some() {
                return;
            }
        }
        panic!("Expected two ordinary lamp shifts and an inactive control");
    }

    #[test]
    fn landmark_kittiwake_has_its_own_composition() {
        let (sim, ground) = island();
        let d = &sim.state().data;
        let at = |k: &str| d.settlements.iter().position(|t| t.key == k).unwrap();
        let light = shot(d, &ground, at("light"), false).unwrap();
        let kitt = shot(d, &ground, at("kittiwake"), false).unwrap();
        assert!(kitt.aim.distance(light.aim) > 1000.);
        assert!((kitt.tilt - light.tilt).abs() > 0.05 || (kitt.yaw - light.yaw).abs() > 0.5);
        assert!(shot(d, &ground, at("reach"), false).is_none());
    }

    #[test]
    fn landmark_wall_gates_where_streets_cross() {
        let t = crossing(
            Vec2::ZERO,
            Vec2::new(10., 0.),
            Vec2::new(3., -1.),
            Vec2::new(3., 1.),
        );
        assert_eq!(t, Some(0.3));
        assert_eq!(
            crossing(Vec2::ZERO, Vec2::X, Vec2::new(3., -1.), Vec2::new(3., 1.)),
            None
        );
    }
}
