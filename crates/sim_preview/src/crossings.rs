//! The corridor's built crossings, drawn where the sim fitted them
//! (`sim_core::crossings`). A stream bridge is a timber deck with rails, a
//! river bridge a stone deck with parapets, each on stone abutments set back
//! on the banks, with the stream ribbon running on beneath. A ford is a line
//! of stepping stones; on a day the sim runs it too high to wade, the stones
//! go under a sheet of fast water until the day dries out.
use crate::Feed;
use bevy::math::DVec2;
use bevy::prelude::*;
use sim_core::crossings::{BuiltCrossing, CrossingKind};

/// Part of a ford: shown while the water is low (`high == false`) or only
/// while it is high (`high == true`).
#[derive(Component)]
pub struct FordMark {
    section: usize,
    high: bool,
}

/// Height the stream ribbon is laid above its resting ground (`streams.rs`).
const WATER_LIFT: f64 = 0.55;
/// Top of a road's gravel above its ground (`roadbed.rs`).
const ROAD_LIFT: f64 = 0.12;
const DECK: f32 = 0.28;
/// Steepest ramp from the road up onto a deck raised over the water.
const RAMP_GRADE: f64 = 0.12;

fn cross(a: DVec2, b: DVec2, p: DVec2, q: DVec2) -> Option<DVec2> {
    let (r, s) = (b - a, q - p);
    let det = r.perp_dot(s);
    if det.abs() < 1e-9 {
        return None;
    }
    let t = (p - a).perp_dot(s) / det;
    let u = (p - a).perp_dot(r) / det;
    ((0. ..=1.).contains(&t) && (0. ..=1.).contains(&u)).then(|| a + r * t)
}

/// Where the drawn stream meets the drawn way nearest the sim's site, and
/// the way's direction there. The sim's lines are straight; the drawn stream
/// meanders and the regional ribbon is smoothed, so the bridge goes where an
/// observer sees the water cross the road.
fn drawn_site(feed: &Feed, lines: &[Vec<[f64; 3]>], c: &BuiltCrossing) -> (DVec2, DVec2) {
    let [p, q] = c.channel;
    let (start, end) = (DVec2::new(p.0, p.1), DVec2::new(q.0, q.1));
    let rows: Vec<DVec2> = match feed.view.drainage.spillway(p) {
        Some(bed) => bed.samples().map(|(t, _)| start.lerp(end, t)).collect(),
        None => {
            let steps = (start.distance(end) / 8.).ceil().max(1.) as usize;
            (0..=steps)
                .map(|k| {
                    let (x, z) = crate::streams::course(p, q, k as f64 / steps as f64);
                    DVec2::new(x, z)
                })
                .collect()
        }
    };
    let at = DVec2::new(c.at.0, c.at.1);
    let street = &feed.data.streets()[c.section];
    let own = vec![street.a, street.b];
    let mut best: Option<(f64, DVec2, DVec2)> = None;
    for line in lines.iter().chain(std::iter::once(&own)) {
        for seg in line.windows(2) {
            let (a, b) = (
                DVec2::new(seg[0][0], seg[0][1]),
                DVec2::new(seg[1][0], seg[1][1]),
            );
            if a.distance(at) > 150. && b.distance(at) > 150. {
                continue;
            }
            for w in rows.windows(2) {
                let Some(hit) = cross(a, b, w[0], w[1]) else {
                    continue;
                };
                let d = hit.distance(at);
                if d < 60. && best.is_none_or(|(bd, _, _)| d < bd) {
                    best = Some((d, hit, (b - a).normalize_or_zero()));
                }
            }
        }
    }
    match best {
        Some((_, hit, dir)) if dir != DVec2::ZERO => (hit, dir),
        _ => (at, DVec2::new(c.along.0, c.along.1)),
    }
}

/// Where a bridge stands as drawn, and half its span: the road bed stops at
/// each abutment and the deck carries the way over.
pub(crate) fn bridged(feed: &Feed) -> Vec<(DVec2, f64)> {
    let lines: Vec<Vec<[f64; 3]>> = feed
        .network
        .routes
        .iter()
        .map(|r| crate::terrain::regional_centerline(&r.points))
        .collect();
    feed.view
        .built_crossings
        .iter()
        .filter(|c| c.kind != CrossingKind::Ford)
        .map(|c| (drawn_site(feed, &lines, c).0, c.span_m / 2.))
        .collect()
}

fn put(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: &Handle<StandardMaterial>,
    size: Vec3,
    at: Vec3,
    rotation: Quat,
) -> Entity {
    commands
        .spawn((
            Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at).with_rotation(rotation),
        ))
        .id()
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
    drawn: Res<crate::terrain::HillsideGround>,
) {
    let crossings = &feed.view.built_crossings;
    if crossings.is_empty() {
        return;
    }
    let g = &feed.ground;
    let lines: Vec<Vec<[f64; 3]>> = feed
        .network
        .routes
        .iter()
        .map(|r| crate::terrain::regional_centerline(&r.points))
        .collect();
    let timber = materials.add(StandardMaterial {
        base_color: crate::scene::color(crate::style::WOOD),
        perceptual_roughness: 0.9,
        ..default()
    });
    let stone = materials.add(StandardMaterial {
        base_color: crate::scene::color(crate::style::SHINGLE),
        perceptual_roughness: 1.,
        ..default()
    });
    let spate = materials.add(StandardMaterial {
        base_color: crate::style::raw(crate::style::FRESH_WATER).with_alpha(0.88),
        perceptual_roughness: 0.2,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let resting = |p: DVec2| crate::terrain::surface(g, p.x, p.y).max(drawn.height(p.x, p.y));
    let road = |p: DVec2| {
        crate::terrain::ungraded_surface(g, p.x, p.y).max(drawn.height(p.x, p.y)) + ROAD_LIFT
    };
    let at = |p: DVec2, y: f64| Vec3::new(p.x as f32, y as f32, p.y as f32);
    for c in crossings.iter() {
        let (hit, dir) = drawn_site(&feed, &lines, c);
        let side = DVec2::new(dir.y, -dir.x);
        let yaw = Quat::from_rotation_y(dir.x.atan2(dir.y) as f32);
        let water = resting(hit) + WATER_LIFT;
        let half = c.span_m / 2.;
        let ends = [(-1., hit - dir * half), (1., hit + dir * half)];
        // As wide as the way it carries.
        let before = hit - dir * (half + 3.);
        let carries = feed.roads.get().and_then(|bed| bed.hit(before.x, before.y));
        let width = match carries {
            Some(way) if way.kind == crate::roadbed::Kind::Road => 5.,
            Some(_) => 3.,
            None if c.road => 4.2,
            None => 2.6,
        };
        if c.kind == CrossingKind::Ford {
            // Stepping stones just proud of the base flow, staggered a little.
            let n = (c.span_m / 0.85).ceil().max(2.) as usize;
            for k in 0..n {
                let t = -half + (k as f64 + 0.5) * c.span_m / n as f64;
                let stagger = if k % 2 == 0 { 0.18 } else { -0.18 };
                let p = hit + dir * t + side * stagger;
                let id = put(
                    &mut commands,
                    &mut meshes,
                    &stone,
                    Vec3::new(0.75, 0.4, 0.55),
                    at(p, water + 0.06 - 0.2),
                    yaw,
                );
                commands.entity(id).insert(FordMark {
                    section: c.section,
                    high: false,
                });
            }
            // The spate: a sheet of water over the stones and the wade.
            let id = put(
                &mut commands,
                &mut meshes,
                &spate,
                Vec3::new(
                    (width + 2. * c.water_m) as f32,
                    0.08,
                    (c.span_m + 2.) as f32,
                ),
                at(hit, water + 0.35),
                yaw,
            );
            commands.entity(id).insert((
                FordMark {
                    section: c.section,
                    high: true,
                },
                Visibility::Hidden,
            ));
            continue;
        }
        let river = c.kind == CrossingKind::RiverBridge;
        let clearance = if river { 1.1 } else { 0.6 };
        let deck_top = ends
            .iter()
            .map(|&(_, e)| road(e))
            .fold(road(hit).max(water + clearance), f64::max);
        let length = (c.span_m + 1.) as f32;
        put(
            &mut commands,
            &mut meshes,
            if river { &stone } else { &timber },
            Vec3::new(width as f32, DECK, length),
            at(hit, deck_top - DECK as f64 / 2.),
            yaw,
        );
        for s in [-1., 1.] {
            let rail = hit + side * s * (width / 2. - 0.12);
            if river {
                put(
                    &mut commands,
                    &mut meshes,
                    &stone,
                    Vec3::new(0.35, 0.8, length),
                    at(rail, deck_top + 0.4),
                    yaw,
                );
                continue;
            }
            for (y, size) in [(0.95, 0.1), (0.5, 0.06)] {
                put(
                    &mut commands,
                    &mut meshes,
                    &timber,
                    Vec3::new(size, size, length),
                    at(rail, deck_top + y),
                    yaw,
                );
            }
            let posts = (c.span_m / 2.).ceil().max(1.) as usize;
            for k in 0..=posts {
                let t = -(half + 0.5) + k as f64 * (c.span_m + 1.) / posts as f64;
                put(
                    &mut commands,
                    &mut meshes,
                    &timber,
                    Vec3::new(0.14, 1., 0.14),
                    at(rail + dir * t, deck_top + 0.5),
                    yaw,
                );
            }
        }
        for (s, e) in ends {
            // Abutment: stone from below the bank up under the deck.
            let foot = resting(e).min(road(e) - ROAD_LIFT) - 0.6;
            let top = deck_top - DECK as f64;
            let tall = (top - foot).max(0.6);
            put(
                &mut commands,
                &mut meshes,
                &stone,
                Vec3::new((width + 0.6) as f32, tall as f32, 1.4),
                at(e, top - tall / 2.),
                yaw,
            );
            // Ramp from the road up onto a deck raised over the water.
            let rise = deck_top - road(e);
            if rise > 0.15 {
                let run = (rise / RAMP_GRADE).clamp(1.5, 14.);
                let low = road(e + dir * s * run);
                let rise = (deck_top - low).max(0.);
                let pitch = Quat::from_rotation_x((s * rise.atan2(run)) as f32);
                put(
                    &mut commands,
                    &mut meshes,
                    if river { &stone } else { &timber },
                    Vec3::new(width as f32, DECK, run.hypot(rise) as f32),
                    at(
                        e + dir * s * (run / 2.),
                        (deck_top + low) / 2. - DECK as f64 / 2.,
                    ),
                    yaw * pitch,
                );
            }
        }
    }
}

/// Put the ford's stones under the spate on a high-water day, and back.
pub fn show_fords(feed: Res<Feed>, mut marks: Query<(&FordMark, &mut Visibility)>) {
    for (mark, mut shown) in &mut marks {
        let high = feed.view.high_fords.contains(&mark.section);
        let want = if high == mark.high {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
    }
}
