//! Weather and wildlife that follow the kernel's conditions: gulls wheel over
//! the two landings by day and fewer in fog, and rain streaks fall around the
//! camera only while the kernel says it is raining. Motion runs on the
//! presentation clock; whether it happens is read from kernel state.
use crate::{
    bridge::*,
    scene::{center, land_surface, solar_elevation, visible_shore},
};
use bevy::{light::NotShadowCaster, prelude::*};

const GULLS: usize = 14;
const DROPS: usize = 700;
const CLOUDS: usize = 9;

#[derive(Component)]
pub struct Gull {
    k: usize,
    home: Vec3,
}
#[derive(Component)]
pub struct Wing(f32);
#[derive(Component)]
pub struct Drop(usize);
#[derive(Component)]
pub struct Wetness;
#[derive(Component)]
pub struct CloudShadow(usize);
#[derive(Resource)]
pub struct Damp {
    sheet: Handle<StandardMaterial>,
    drop: Handle<StandardMaterial>,
    level: f32,
    /// How much snow lies on the ground, from nothing to a full cover.
    snow: f32,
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
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let cube = meshes.add(Cuboid::default());
    let white = materials.add(StandardMaterial {
        base_color: Color::srgb(0.93, 0.94, 0.95),
        perceptual_roughness: 1.,
        ..default()
    });
    let grey = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.6, 0.64),
        perceptual_roughness: 1.,
        ..default()
    });
    let rain = materials.add(StandardMaterial {
        base_color: Color::srgba(0.75, 0.85, 0.95, 0.45),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    // Landings: every harbor or ferry room, outdoors, named by the content.
    let landings: Vec<Vec3> = d
        .rooms
        .iter()
        .filter(|r| r.key.contains("harbor") || r.key.contains("ferry"))
        .map(center)
        .collect();
    for k in 0..GULLS {
        let Some(&home) = landings.get(k % landings.len().max(1)) else {
            break;
        };
        commands
            .spawn((
                Gull { k, home },
                Transform::from_translation(home),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .with_children(|g| {
                g.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(white.clone()),
                    Transform::from_scale(Vec3::new(0.35, 0.3, 1.0)),
                ));
                for side in [-1., 1.] {
                    g.spawn((
                        Wing(side),
                        Transform::from_xyz(side * 0.15, 0.05, 0.),
                        Visibility::default(),
                    ))
                    .with_children(|w| {
                        w.spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(grey.clone()),
                            Transform::from_xyz(side * 0.75, 0., 0.)
                                .with_scale(Vec3::new(1.5, 0.05, 0.5)),
                        ));
                    });
                }
            });
    }
    let foam = materials.add(StandardMaterial {
        base_color: Color::srgba(0.86, 0.94, 0.96, 0.28),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    // Surf lines along the same shore the scene's rocks follow.
    for town in &d.settlements {
        let coast = d.shore_x as f32 + town.origin_x as f32;
        for k in (0..112).step_by(2) {
            if (52..=56).contains(&k) {
                continue;
            }
            let t = k as f32;
            let b = (t * 0.14).sin();
            let z = t * 10. - 170.;
            let Some(edge) = visible_shore(z, town.key == "reach") else {
                continue;
            };
            let base = Vec3::new(coast + edge - 24. + b * 12., -2.55, z);
            commands.spawn((
                Surf { base, k },
                Mesh3d(cube.clone()),
                MeshMaterial3d(foam.clone()),
                Transform::from_translation(base).with_scale(Vec3::new(
                    1.5,
                    0.08,
                    7. + (k * 7 % 11) as f32,
                )),
                NotShadowCaster,
            ));
        }
    }
    // Wet ground: one translucent dark sheet over each town's land, whose
    // opacity follows how wet the day has been.
    let wet = materials.add(StandardMaterial {
        base_color: Color::srgba(0.07, 0.1, 0.16, 0.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let wet_mesh = meshes.add(land_surface(0.005));
    for town in &d.settlements {
        let coast = d.shore_x as f32 + town.origin_x as f32;
        commands.spawn((
            Wetness,
            Mesh3d(wet_mesh.clone()),
            MeshMaterial3d(wet.clone()),
            Transform::from_xyz(coast, 0., 0.),
            NotShadowCaster,
        ));
    }
    commands.insert_resource(Damp {
        sheet: wet,
        drop: rain.clone(),
        level: 0.,
        snow: 0.,
    });
    // Cloud shadows drifting across the land.
    let shade = materials.add(StandardMaterial {
        base_color: Color::srgba(0.02, 0.04, 0.08, 0.2),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let blob = meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap());
    for k in 0..CLOUDS {
        commands.spawn((
            CloudShadow(k),
            Mesh3d(blob.clone()),
            MeshMaterial3d(shade.clone()),
            Transform::from_xyz(0., 0.25, 0.).with_scale(Vec3::ZERO),
            NotShadowCaster,
        ));
    }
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

pub fn fly(
    feed: Res<Feed>,
    time: Res<Time>,
    mut gulls: Query<(&Gull, &mut Transform, &mut Visibility), Without<Wing>>,
    mut wings: Query<(&Wing, &mut Transform), (Without<Gull>, Without<Drop>)>,
) {
    let f = &feed.view;
    let day = solar_elevation(f.minute) > 0.0;
    let secs = time.elapsed_secs();
    for (g, mut tr, mut vis) in &mut gulls {
        // Fog, the dark and heavy rain keep gulls on the ground.
        let up = day && !f.weather.fog && unit(g.k, 9.) > if f.weather.precip { 0.7 } else { 0.1 };
        vis.set_if_neq(if up {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if !up {
            continue;
        }
        let speed = 0.16 + unit(g.k, 1.) * 0.14;
        let a = secs * speed + g.k as f32 * 1.9;
        let r = 30. + unit(g.k, 2.) * 60.;
        let at = g.home
            + Vec3::new(
                a.cos() * r,
                12. + unit(g.k, 3.) * 22. + (a * 2.3).sin() * 2.,
                a.sin() * r * 0.7,
            );
        let ahead = g.home + Vec3::new((a + 0.05).cos() * r, 0., (a + 0.05).sin() * r * 0.7);
        tr.translation = at;
        let dir = Vec3::new(
            ahead.x - g.home.x - a.cos() * r,
            0.,
            ahead.z - g.home.z - a.sin() * r * 0.7,
        );
        tr.rotation = Quat::from_rotation_y(dir.x.atan2(dir.z))
            * Quat::from_rotation_z((a * 0.0).sin() * 0.2 - 0.15);
        tr.scale = Vec3::splat(2.);
    }
    let flap = (secs * 6.).sin() * 0.7;
    for (Wing(side), mut tr) in &mut wings {
        tr.rotation = Quat::from_rotation_z(side * flap);
    }
}

pub fn rain(
    feed: Res<Feed>,
    time: Res<Time>,
    view: Res<crate::View>,
    mut drops: Query<(&Drop, &mut Transform, &mut Visibility)>,
) {
    let d = &feed.data;
    // Roofs keep the rain off: skip any streak that would fall inside a building.
    let roofs: Vec<(Vec3, Quat, f32, f32)> = d
        .rooms
        .iter()
        .enumerate()
        .filter(|(_, r)| !r.outdoor && r.building != "outside" && r.z == 0.)
        .map(|(j, r)| {
            (
                center(r),
                Quat::from_rotation_y(-(d.yaw(j) as f32)),
                r.width as f32 / 2.,
                r.depth as f32 / 2.,
            )
        })
        .collect();
    let f = &feed.view;
    // `--force-rain` previews the streaks when the kernel's weather is dry.
    let on = raining(f) && !std::env::args().any(|a| a == "--plain");
    let secs = time.elapsed_secs();
    let reach = (view.span * 0.9).clamp(30., 400.);
    let height = reach * 0.6;
    let slant = Vec3::new(1., 0., 0.25) * (f.weather.wind_kmh as f32 * 0.02);
    for (Drop(k), mut tr, mut vis) in &mut drops {
        vis.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if !on {
            continue;
        }
        let snowing = freezing(f);
        let pace = if snowing { 0.2 } else { 1. };
        let fall = (secs * pace * (0.9 + unit(*k, 5.) * 0.4) + unit(*k, 6.)).fract();
        let x = (unit(*k, 7.) - 0.5) * 2. * reach;
        let z = (unit(*k, 8.) - 0.5) * 2. * reach;
        let at =
            view.focus + Vec3::new(x, (1. - fall) * height, z) + slant * (1. - fall) * height * 0.3;
        let under_roof = roofs.iter().any(|(c, q, hw, hd)| {
            let l = *q * (at - *c);
            l.x.abs() < *hw && l.z.abs() < *hd
        });
        vis.set_if_neq(if under_roof {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        tr.translation = at;
        tr.scale = if snowing {
            Vec3::splat(0.12 + reach * 0.004)
        } else {
            Vec3::new(
                0.03 + reach * 0.0007,
                0.7 + reach * 0.012,
                0.03 + reach * 0.0007,
            )
        };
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
    // Snow settles while it falls in the cold and melts once it is above freezing.
    let cold = freezing(f);
    let melt = if cold { 0. } else { time.delta_secs() * 0.02 };
    let settle = if cold && raining(f) {
        time.delta_secs() * 0.015
    } else {
        0.
    };
    if time.elapsed_secs() < 0.3 && cold {
        damp.snow = if raining(f) { 0.8 } else { 0.4 };
    }
    damp.snow = (damp.snow + settle - melt).clamp(0., 1.);
    let (level, snow, cold) = (damp.level, damp.snow, cold);
    if let Some(m) = materials.get_mut(&damp.sheet) {
        let t = snow;
        m.base_color = Color::srgba(
            0.07 + 0.85 * t,
            0.1 + 0.85 * t,
            0.16 + 0.8 * t,
            (level * 0.3).max(snow * 0.75),
        );
        // The island's ground wears the same sheet (quantised so the regional
        // mesh is repainted only when the look has visibly changed).
        if let Some(mut p) = paint_map {
            let mut c = m.base_color.to_linear();
            c.alpha = (c.alpha * 40.).round() / 40.;
            p.weather(c);
        }
    }
    if let Some(m) = materials.get_mut(&damp.drop) {
        m.base_color = if cold {
            Color::srgba(1., 1., 1., 0.9)
        } else {
            Color::srgba(0.75, 0.85, 0.95, 0.45)
        };
    }
}

/// Shadows of clouds that slide downwind across the island, quicker in more
/// wind and more of them in fog or rain. Positions follow the camera focus so
/// they are always where someone is looking.
pub fn drift_clouds(
    feed: Res<Feed>,
    time: Res<Time>,
    view: Res<crate::View>,
    mut clouds: Query<(&CloudShadow, &mut Transform)>,
) {
    let f = &feed.view;
    let wind = f.weather.wind_kmh as f32;
    let heavy = f.weather.fog || f.weather.precip;
    let shown = if heavy { CLOUDS } else { CLOUDS / 2 };
    let reach = (view.span * 1.6).clamp(120., 1200.);
    let secs = time.elapsed_secs();
    for (CloudShadow(k), mut tr) in &mut clouds {
        if *k >= shown || view.span < 25. || view.span > 2500. {
            tr.scale = Vec3::ZERO;
            continue;
        }
        let travel = secs * (1.5 + wind * 0.25) + *k as f32 * 97.;
        // Wrap along the wind axis through the camera's neighbourhood.
        let along = (travel % (2. * reach)) - reach;
        let across = (unit(*k, 4.) - 0.5) * 2. * reach;
        tr.translation = Vec3::new(view.focus.x + along, 0.25, view.focus.z + across);
        let size = reach * (0.35 + unit(*k, 5.) * 0.3);
        tr.scale = Vec3::new(size, 0.05, size * 0.6);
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
    ground: Query<&MeshMaterial3d<StandardMaterial>, With<crate::terrain::Ground>>,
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
    let blade = mix(0x7d8678, 0x6c9a58, t);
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
    // The regional ground wears the same season as the plates: its vertex
    // colours are midsummer, so `terrain::repaint` shifts its vegetation by
    // how far the grass has moved.
    let summer = crate::scene::color(0x6c9a58).to_linear();
    for h in &ground {
        if let Some(m) = materials.get_mut(&h.0) {
            m.base_color = Color::WHITE;
        }
    }
    // Beside a settlement the regional ground is repainted to the plate's own
    // grass, so no seam shows where the detailed village meets the island.
    if let Some(mut p) = paint_map {
        p.season(grass, summer);
    }
}
