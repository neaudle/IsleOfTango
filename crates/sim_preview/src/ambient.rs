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
    for k in 0..DROPS {
        commands.spawn((
            Drop(k),
            Mesh3d(cube.clone()),
            MeshMaterial3d(rain.clone()),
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
    camera: Single<&Transform, With<crate::scene::MainCam>>,
    mut drops: Query<(&Drop, &mut Transform, &mut Visibility), Without<crate::scene::MainCam>>,
) {
    let f = &feed.view;
    let plain = std::env::args().any(|a| a == "--plain");
    // Rain falls from the cloud: a view aimed over its base has none.
    let over_cloud = sim_core::cloud_base(&f.air, true, !f.weather.precip)
        .is_some_and(|base| view.focus.y > base);
    let rain_visible = !plain && !view.atlas && raining(f) && !over_cloud;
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
    if !rain_visible {
        for (_, _, mut vis) in &mut drops {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let framed = framed_room(d, &view, &f.poses);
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
        if view.span < 90.
            && (r.key == COVERED_SHOP || crate::roof_cutaway::same_building(d, framed, j))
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


/// Turn the open ground and what grows on it with the day of the year: the
/// regional ground and the grass beside a settlement, the heath's mounds and
/// fans, the beach rye and the petals. Everything takes the same two colours
/// (`terrain::grass`, `terrain::shrub`), so no plant is left in last season.
#[allow(clippy::too_many_arguments)]
pub fn tint(
    feed: Res<crate::Feed>,
    view: Res<crate::View>,
    paint_map: Option<ResMut<crate::terrain::GroundPaint>>,
    heath: Option<Res<crate::terrain::HeathMaterials>>,
    rye: Option<Res<crate::wind_grass::WindGrass>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
    mut blown: ResMut<Assets<crate::wind_grass::GrassMaterial>>,
    mut petals: Query<&mut Visibility, With<crate::terrain::HeathPetals>>,
    mut seen: Local<Option<u32>>,
) {
    let day = if view.atmosphere {
        crate::style::year_day(feed.view.minute)
    } else {
        172
    };
    if *seen == Some(day) {
        return;
    }
    let (Some(mut paint), Some(heath)) = (paint_map, heath) else {
        return;
    };
    *seen = Some(day);
    let grass = crate::terrain::grass(day);
    let shrub = crate::terrain::shrub(day);
    // Beside a settlement the ground is all grass, so no seam shows where the
    // detailed village meets the island.
    paint.season(grass, day);
    if let Some(m) = plain.get_mut(&heath.shrub) {
        m.base_color = (shrub * 1.05).with_alpha(1.).into();
    }
    if let Some(m) = plain.get_mut(&heath.blade) {
        m.base_color = (grass * 1.2).with_alpha(1.).into();
    }
    if let Some(m) = rye.and_then(|r| blown.get_mut(&r.0)) {
        m.base.base_color = (grass * 1.3).with_alpha(1.).into();
    }
    let out = if crate::kenney::FLOWER_DAYS.contains(&u64::from(day)) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut petals {
        v.set_if_neq(out);
    }
}
