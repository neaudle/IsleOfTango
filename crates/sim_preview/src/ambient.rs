//! Weather effects driven by the simulation clock and conditions.
use crate::{
    bridge::*,
    exterior::door_canopy,
    room_cutaway::{COVERED_SHOP, framed_room},
    scene::{center, facing, solar_elevation},
};
use bevy::{
    light::NotShadowCaster,
    math::{
        Dir3A,
        bounding::{Aabb3d, RayCast3d},
    },
    prelude::*,
};

const DROPS: usize = 700;
const GUTTER_DROPS: usize = 12;
const GUTTER_PUDDLE: usize = DROPS + GUTTER_DROPS;
const GUTTER_LEAF_CLUMPS: usize = 5;

#[derive(Component)]
pub struct Drop(usize);
#[derive(Resource)]
pub struct Damp {
    drop: Handle<StandardMaterial>,
    level: f32,
}
#[derive(Component)]
pub struct Surf {
    base: Vec3,
    k: usize,
}

fn unit(k: usize, salt: f32) -> f32 {
    ((k as f32 * 12.9898 + salt * 78.233).sin() * 43758.545)
        .fract()
        .abs()
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let cube = meshes.add(Cuboid::default());
    let rain = materials.add(StandardMaterial {
        base_color: Color::srgba(0.75, 0.85, 0.95, 0.45),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    commands.insert_resource(Damp {
        drop: rain.clone(),
        level: 0.,
    });
    let leaves = materials.add(Color::srgb(0.27, 0.17, 0.08));
    for k in 0..=GUTTER_PUDDLE + GUTTER_LEAF_CLUMPS {
        commands.spawn((
            Drop(k),
            Mesh3d(cube.clone()),
            MeshMaterial3d(if k > GUTTER_PUDDLE {
                leaves.clone()
            } else if k == GUTTER_PUDDLE {
                materials.add(Color::srgba(0.14, 0.20, 0.25, 0.72))
            } else {
                rain.clone()
            }),
            Transform::default().with_scale(Vec3::new(0.03, 1.4, 0.03)),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

/// Whether it is raining: the kernel's word, or `--force-rain` for previews.
pub fn raining(f: &Frame) -> bool {
    f.weather.precip || std::env::args().any(|a| a == "--force-rain")
}

/// Whether precipitation would be snow: freezing air, or `--force-snow`.
pub fn freezing(f: &Frame) -> bool {
    f.weather.celsius <= 1 || std::env::args().any(|a| a == "--force-snow")
}

pub fn rain(
    feed: Res<Feed>,
    time: Res<Time>,
    view: Res<crate::View>,
    camera: Single<&Transform, With<crate::pip::MainCam>>,
    mut drops: Query<(&Drop, &mut Transform, &mut Visibility), Without<crate::pip::MainCam>>,
) {
    let f = &feed.view;
    let plain = std::env::args().any(|a| a == "--plain");
    let rain_visible = !plain && raining(f);
    let gutter = f.gutter.filter(|_| !plain);
    let secs = time.elapsed_secs();
    let reach = (view.span * 0.9).clamp(30., 400.);
    let height = reach * 0.6;
    let slant = Vec3::new(1., 0., 0.25) * (f.weather.wind_kmh as f32 * 0.02);
    let snowing = freezing(f);
    let pace = if snowing { 0.2 } else { 1. };
    let size = if snowing {
        Vec3::splat(0.12 + reach * 0.004)
    } else {
        Vec3::new(
            0.03 + reach * 0.0007,
            0.7 + reach * 0.012,
            0.03 + reach * 0.0007,
        )
    };
    let d = &feed.data;
    for (Drop(k), mut tr, mut vis) in &mut drops {
        if *k < DROPS {
            if !rain_visible {
                vis.set_if_neq(Visibility::Hidden);
            }
            continue;
        }
        vis.set_if_neq(Visibility::Hidden);
        let Some((room, state)) = gutter else {
            continue;
        };
        let r = &d.rooms[room];
        let front = r.depth as f32 / 2.;
        let k = *k - DROPS;
        let (local, scale) = if k > GUTTER_DROPS {
            if !state.blocked() {
                continue;
            }
            let clump = (k - GUTTER_DROPS - 1) as f32;
            let eave = crate::interior::wall_height(d, room);
            (
                Vec3::new(r.door_x as f32 + (clump - 2.) * 0.48, eave, front + 0.45),
                Vec3::new(0.55, 0.21 + 0.04 * clump, 0.35),
            )
        } else if k == GUTTER_DROPS {
            if !state.damp_entry() {
                continue;
            }
            (
                Vec3::new(r.door_x as f32, 0.04, front + 0.9),
                Vec3::new(3.2, 0.06, 1.8),
            )
        } else {
            if !f.weather.precip || f.weather.celsius <= 1 {
                continue;
            }
            let blocked = state.blocked();
            if !blocked && k >= 4 {
                continue;
            }
            let fall = (secs * 2. + k as f32 * 0.31).fract();
            let eave = crate::interior::wall_height(d, room);
            let x = if blocked {
                r.door_x as f32 + (k % 5) as f32 * 0.56 - 1.12
            } else {
                r.width as f32 / 2. - 0.45
            };
            (
                Vec3::new(x, 0.38 + (1. - fall) * (eave - 0.5), front + 0.55),
                Vec3::new(if blocked { 0.20 } else { 0.12 }, 0.75, 0.14),
            )
        };
        tr.translation = center(r) + facing(d, room) * local;
        tr.rotation = facing(d, room);
        tr.scale = scale;
        vis.set_if_neq(Visibility::Inherited);
    }
    if !rain_visible {
        return;
    }
    let framed = framed_room(d, &view, f.poses[view.selected].room);
    let framed_building = framed
        .and_then(|j| d.rooms.get(j))
        .filter(|r| !r.outdoor && r.building != "outside")
        .map(|r| r.building.as_str());
    // Only footprints that overlap the drop field need a world-space check.
    let drift = slant * height * 0.3;
    let field_center = view.focus + drift / 2.;
    let field_half = Vec2::splat(reach) + Vec2::new(drift.x, drift.z).abs() / 2.;
    let mut footprints = Vec::new();
    let mut shots = Vec::new();
    for (j, r) in d.rooms.iter().enumerate() {
        if r.outdoor || r.building == "outside" {
            continue;
        }
        let base = center(r);
        let half = Vec2::new(r.width as f32, r.depth as f32) / 2.;
        let delta = base - field_center;
        // Allow for a rotated room and the canopy beyond its front wall.
        if Vec2::new(delta.x, delta.z)
            .abs()
            .cmpgt(field_half + Vec2::splat(half.length() + 4.))
            .any()
        {
            continue;
        }
        let inverse = facing(d, j).inverse();
        let canopy = door_canopy(d, j).map(|(width, depth)| {
            (
                Vec3::new(r.door_x as f32, 0., half.y + depth / 2.),
                Vec2::new(width, depth) / 2.,
            )
        });
        if r.z == 0. {
            footprints.push((base, inverse, half, canopy));
        }
        let aim = inverse * (view.aim - base);
        let manual_cut = view.cut && Vec2::new(aim.x, aim.z).abs().cmple(half).all();
        if view.span < 90.
            && (manual_cut || r.key == COVERED_SHOP || framed_building == Some(r.building.as_str()))
        {
            let direction =
                Dir3A::new((inverse * *camera.forward()).into()).expect("unit camera direction");
            // A street drop in front of the building can overlap the floor
            // and seats in the orthographic view, even through a glass roof.
            let occupied = |at: Vec3, half: Vec2| {
                Aabb3d::new(
                    at + Vec3::Y * 1.2,
                    Vec3::new(half.x + size.x, 1.2 + size.y / 2., half.y + size.z),
                )
            };
            shots.push((base, inverse, direction, occupied(Vec3::ZERO, half)));
            if let Some((at, half)) = canopy {
                shots.push((base, inverse, direction, occupied(at, half)));
            }
        }
    }
    for (Drop(k), mut tr, mut vis) in &mut drops {
        if *k >= DROPS {
            continue;
        }
        let fall = (secs * pace * (0.9 + unit(*k, 5.) * 0.4) + unit(*k, 6.)).fract();
        let x = (unit(*k, 7.) - 0.5) * 2. * reach;
        let z = (unit(*k, 8.) - 0.5) * 2. * reach;
        let at =
            view.focus + Vec3::new(x, (1. - fall) * height, z) + slant * (1. - fall) * height * 0.3;
        let covered = footprints.iter().any(|(base, inverse, half, canopy)| {
            let local = *inverse * (at - *base);
            let xz = Vec2::new(local.x, local.z);
            xz.abs().cmple(*half).all()
                || canopy.is_some_and(|(porch, half)| {
                    (xz - Vec2::new(porch.x, porch.z)).abs().cmple(half).all()
                })
        });
        let in_shot = !covered
            && shots.iter().any(|(base, inverse, direction, bounds)| {
                RayCast3d::new(*inverse * (at - *base), *direction, reach * 4.)
                    .aabb_intersection_at(bounds)
                    .is_some()
            });
        vis.set_if_neq(if covered || in_shot {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        tr.translation = at;
        tr.scale = size;
    }
}

/// The shared pine mesh, which marks a tree that leans with the wind.
#[derive(Resource)]
pub struct PineMesh(pub Handle<Mesh>);

pub fn sway(
    feed: Res<Feed>,
    time: Res<Time>,
    view: Res<crate::View>,
    pine: Res<PineMesh>,
    mut trees: Query<(&Mesh3d, &mut Transform)>,
) {
    // Only trees you can see sway; far away the motion is invisible work.
    if view.span > 500. {
        return;
    }
    let wind = feed.view.weather.wind_kmh as f32;
    let amp = (0.012 + wind * 0.0045).min(0.18);
    let secs = time.elapsed_secs();
    for (mesh, mut tr) in &mut trees {
        if mesh.0 != pine.0 {
            continue;
        }
        let phase = tr.translation.x * 0.31 + tr.translation.z * 0.17;
        let gust = (secs * 1.3 + phase).sin() + 0.5 * (secs * 2.9 + phase * 1.7).sin();
        tr.rotation = Quat::from_rotation_z(-gust * amp) * Quat::from_rotation_x(gust * amp * 0.4);
    }
}

/// Surf running up and back along the shore, quicker and higher in more wind.
pub fn surge(
    feed: Res<Feed>,
    time: Res<Time>,
    view: Res<crate::View>,
    mut surf: Query<(&Surf, &mut Transform)>,
) {
    if view.span > 1500. {
        return;
    }
    let wind = feed.view.weather.wind_kmh as f32;
    let secs = time.elapsed_secs();
    for (s, mut tr) in &mut surf {
        let wave = (secs * (0.5 + wind * 0.012) + s.k as f32 * 0.37).sin();
        tr.translation = s.base + Vec3::X * wave * (4. + wind * 0.25);
        tr.scale = Vec3::new(
            1.5 + (wave * 0.5 + 0.5) * (1.5 + wind * 0.1),
            0.08,
            7. + (s.k * 7 % 11) as f32,
        );
    }
}

/// Ground darkens while it rains and stays damp on a day that has had rain,
/// easing in and out on the presentation clock.
pub fn dampen(
    feed: Res<Feed>,
    time: Res<Time>,
    view: Res<crate::View>,
    mut damp: ResMut<Damp>,
    paint_map: Option<ResMut<crate::terrain::GroundPaint>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let f = &feed.view;
    let today = sim_core::geography::rain_mm(feed.seed, f.minute / 1440);
    let target = if raining(f) {
        1.
    } else {
        (today as f32 / 12.).min(0.6)
    };
    // A fresh start shows the day as it is rather than fading in.
    if time.elapsed_secs() < 0.3 {
        damp.level = target;
    }
    let step = time.delta_secs() * 0.25;
    damp.level += (target - damp.level).clamp(-step, step);
    let cold = freezing(f);
    if let Some(mut p) = paint_map {
        let wet = (damp.level * 12.).round() / 40.;
        p.weather(wet, f.snow);
    }
    // Drops only show the light there is to catch: dim them at night so the
    // rain never outshines the lamps.
    let minute = if view.atmosphere {
        f.minute
    } else {
        172 * 1440 + 660
    };
    let m = crate::style::mood(
        solar_elevation(minute),
        view.atmosphere.then_some(&f.weather),
    );
    let lit = drop_light(&m);
    if let Some(mat) = materials.get_mut(&damp.drop) {
        let (rgb, alpha) = if cold {
            ([1., 1., 1.], 0.9)
        } else {
            ([0.75, 0.85, 0.95], 0.45)
        };
        mat.base_color = Color::srgba(rgb[0] * lit, rgb[1] * lit, rgb[2] * lit, alpha * lit);
    }
}

/// How much of their daytime colour and alpha falling drops keep, from the
/// `Mood`'s daylight and fill: 1 by day, a quarter to a third at night, where
/// only the cool fill (moonlight, brighter under cloud) catches them.
pub fn drop_light(m: &crate::style::Mood) -> f32 {
    let lum = |c: Color| {
        let c = c.to_linear();
        0.2126 * c.red + 0.7152 * c.green + 0.0722 * c.blue
    };
    // The fill against the clear daytime fill colour.
    let fill = (lum(m.fill) / lum(crate::style::raw(0xb4c8f6))).clamp(0., 1.);
    let day = m.day.clamp(0., 1.);
    (0.12 + 0.88 * day + 0.3 * fill * (1. - day)).min(1.)
}

#[test]
fn night_rain_is_dim() {
    use crate::style::mood;
    let wet = sim_core::Weather {
        celsius: 8,
        wind_kmh: 20,
        fog: false,
        precip: true,
    };
    for w in [None, Some(&wet)] {
        let noon = drop_light(&mood(0.9, w));
        let night = drop_light(&mood(-0.6, w));
        assert!(noon > 0.95, "daytime drops keep their colour: {noon}");
        assert!(
            night <= noon * 0.4,
            "night rain alpha {night} should be at most 40% of day {noon}"
        );
        assert!(night > 0.1, "night rain still shows: {night}");
    }
}

/// Shared materials of the living ground cover, re-tinted by the kernel's
/// season so the island looks different in January than in July.
#[derive(Resource)]
pub struct Seasonal {
    pub grass: Option<Handle<StandardMaterial>>,
    pub pines: [Option<Handle<StandardMaterial>>; 3],
    pub shrub: Option<Handle<StandardMaterial>>,
}
fn mix(a: u32, b: u32, t: f32) -> Color {
    Color::LinearRgba(
        crate::scene::color(a)
            .to_linear()
            .mix(&crate::scene::color(b).to_linear(), t.clamp(0., 1.)),
    )
}
/// Warmth 0 (midwinter) to 1 (midsummer) with the kernel's climate curve, and
/// how far the year is into a turning season (peaks at the equinoxes).
fn season(minute: u64) -> (f32, f32, bool) {
    let day = (minute / 1440 % 365) as i32;
    let t = (182 - (day - 182).abs()) as f32 / 182.;
    (t, 4. * t * (1. - t), day > 182)
}
pub fn tint(
    feed: Res<crate::Feed>,
    view: Res<crate::View>,
    seasonal: Res<Seasonal>,
    paint_map: Option<ResMut<crate::terrain::GroundPaint>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut seen: Local<Option<u64>>,
) {
    let minute = if view.atmosphere {
        feed.view.minute
    } else {
        172 * 1440 + 660
    };
    let day = minute / 1440;
    if *seen == Some(day) {
        return;
    }
    *seen = Some(day);
    let (t, turning, autumn) = season(minute);
    let mut paint = |h: &Option<Handle<StandardMaterial>>, c: Color| {
        if let Some(m) = h.as_ref().and_then(|h| materials.get_mut(h)) {
            m.base_color = c;
        }
    };
    let blade = mix(0x6f9072, 0x6c9a58, t);
    let grass = if autumn {
        blade
            .to_linear()
            .mix(&crate::scene::color(0x9a8d52).to_linear(), turning * 0.8)
    } else {
        blade
            .to_linear()
            .mix(&crate::scene::color(0x86ab62).to_linear(), turning * 0.5)
    };
    paint(&seasonal.grass, Color::LinearRgba(grass));
    for (h, c) in seasonal.pines.iter().zip([0x435f51, 0x4d705c, 0x627a51]) {
        paint(h, mix(c, 0x2f4a43, (1. - t) * 0.55));
    }
    let shrub = if autumn {
        mix(0x70834b, 0xb8782f, turning)
    } else {
        mix(0x70834b, 0x7fa84f, turning * 0.5)
    };
    paint(&seasonal.shrub, shrub);
    // The regional ground's heath takes the day of the year's colour
    // (`terrain::ground_cover`); peat, rock and shingle keep theirs. Beside a
    // settlement it is repainted to the plate's own grass, so no seam shows
    // where the detailed village meets the island.
    if let Some(mut p) = paint_map {
        p.season(grass, (day % 365) as u32);
    }
}
