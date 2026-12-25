//! Draw lips directly on the curved face. A flat mouth would disappear
//! into the cheeks in profile. Sample rays from inside the muzzle for
//! each aperture, sharing the finished meshes across residents.
use super::{Paint, Piece, Slot, mouth, is_human};
use crate::bridge::Feed;
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use sim_core::Act;
use std::collections::{HashMap, hash_map::Entry};

#[derive(Component)]
pub(crate) struct Muzzle {
    key: &'static str,
    parts: [Handle<Mesh>; 2],
    id: usize,
}

fn supported(key: &str) -> bool {
    is_human(key) || super::coast_radius(key).is_some()
        || matches!(key.split('-').next(), Some("wolf" | "fox" | "lynx"))
}

pub(super) fn spawn(
    head: &mut ChildSpawnerCommands,
    id: usize,
    key: &'static str,
    piece: &Piece,
    parts: &[(Handle<Mesh>, Handle<StandardMaterial>)],
    ink: &Handle<StandardMaterial>,
) {
    if !supported(key) {
        return;
    }
    let find = |paint| piece.paint.iter().position(|p| *p == paint).map(|i| &parts[i]);
    let Some((body, _)) = find(Paint::Slot(Slot::Body)) else { return };
    let (detail, paint) = if let Some(colour) = mouth::lips(key) {
        let Some(pair) = find(Paint::Hex(colour)) else { return };
        (&pair.0, &pair.1)
    } else {
        let Some((pale, _)) = find(Paint::Slot(Slot::Pale)) else { return };
        (pale, ink)
    };
    head.spawn((
        Muzzle { key, parts: [body.clone(), detail.clone()], id },
        MeshMaterial3d(paint.clone()),
        Transform::IDENTITY,
        NotShadowCaster,
    ));
}

const STEPS: usize = 6;
const ACROSS: usize = 32;
const DOWN: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Expression {
    Worried,
    Rest,
    Happy,
}

fn expression(act: Act, spirits: f32) -> Expression {
    if act == Act::Sleep {
        Expression::Rest
    } else if spirits <= -0.25 {
        Expression::Worried
    } else if spirits >= 0.5 {
        Expression::Happy
    } else {
        Expression::Rest
    }
}

// Recover each sculpt's width, centre and natural smile. Cast straight
// ahead onto the chin so the lower lip follows its slope as the jaw opens.
fn human(line: &Mesh, faces: &[[Vec3; 3]], open: f32, look: Expression) -> Option<Mesh> {
    let points = line.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let width = points.iter().map(|p| p[0].abs()).reduce(f32::max)?;
    let height = |outer: bool| {
        let mut bounds = (f32::MAX, f32::MIN);
        for p in points {
            let t = p[0].abs() / width;
            if (outer && t > 0.87) || (!outer && t < 0.12) {
                bounds = (bounds.0.min(p[1]), bounds.1.max(p[1]));
            }
        }
        (bounds.0 + bounds.1) * 0.5
    };
    let baseline = height(false);
    let smile = height(true) - baseline;
    // Leave chin below the widest syllable, even on the short jaw.
    let centre = baseline + 0.010;
    let rise = match look {
        Expression::Worried => -0.013,
        Expression::Rest => smile * 0.6,
        Expression::Happy => smile + 0.009,
    };
    surface(faces, 0.002, |t, v| {
        let arch = 1. - t * t;
        let gap = 0.004 + 0.007 * arch + open * 0.020 * arch * (1. - 0.5 * t * t);
        let y = centre + rise * t * t + 0.005 - v * gap;
        Some(Ray3d::new(Vec3::new(width * t, y, 0.), Dir3::Z))
    })
}

// The whisker pads overlap the chin. Project inward from in front
// to trace the outer surface of all three, even across their seams.
// Offsets are in skull radii, as in blender-coast.py.
fn whiskers(faces: &[[Vec3; 3]], radius: f32, open: f32, look: Expression) -> Option<Mesh> {
    let lift = match look {
        Expression::Worried => -0.075,
        Expression::Rest => 0.015,
        Expression::Happy => 0.095,
    };
    surface(faces, -0.002, |t, v| {
        let arch = 1. - t * t;
        let dip = 0.057 * (std::f32::consts::PI * t).sin().abs();
        let gap = 0.018 + 0.031 * arch + open * 0.155 * arch * arch;
        let y = 0.31 - dip + lift * t * t - gap * v;
        let from = Vec3::new(radius * 0.375 * t, radius * y, 0.4);
        Some(Ray3d::new(from, Dir3::NEG_Z))
    })
}

fn lips(faces: &[[Vec3; 3]], origin: Vec3, cat: bool, open: f32, look: Expression) -> Option<Mesh> {
    surface(faces, 0.002, |t, v| {
        // Two soft lobes under the cat's nose, longer smile lines on dogs.
        let yaw = t * if cat { 1.04 } else { 1.82 };
        let arch = if cat { 0.19 * (std::f32::consts::PI * t).sin().abs() } else { 0.08 };
        // Pitch increases down the face. Keep the centre under the
        // nose fixed so the syllable reads through the expression.
        let lift = match look {
            Expression::Worried => -0.24,
            Expression::Rest => 0.055,
            Expression::Happy => 0.33,
        };
        // On long snouts much of the line wraps around the sides.
        // Start the downturn early so it also reads from the front.
        let curve = if !cat && look == Expression::Worried {
            (1.4 * t).sin().powi(2)
        } else {
            t * t
        };
        let top = 0.23 + arch - lift * curve;
        let gap = 0.12 * (1. - 0.65 * t * t) + open * 0.68 * (1. - t * t).powi(2);
        let pitch = top + gap * v;
        let dir = Vec3::new(yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos());
        Some(Ray3d::new(origin, Dir3::new(dir).ok()?))
    })
}

fn surface(faces: &[[Vec3; 3]], offset: f32, ray_at: impl Fn(f32, f32) -> Option<Ray3d>) -> Option<Mesh> {
    let mut points = Vec::with_capacity((ACROSS + 1) * (DOWN + 1));
    let mut order = Vec::with_capacity(ACROSS * DOWN * 6);
    for i in 0..=ACROSS {
        let t = 2. * i as f32 / ACROSS as f32 - 1.;
        for j in 0..=DOWN {
            let ray = ray_at(t, j as f32 / DOWN as f32)?;
            let distance = faces.iter()
                .filter_map(|face| crate::scene_pick::triangle(ray, *face))
                .min_by(f32::total_cmp)?;
            // Leave two millimetres for the chord across each facet.
            points.push(ray.get_point(distance + offset).to_array());
            if i > 0 && j > 0 {
                let d = points.len() as u32 - 1;
                let b = d - DOWN as u32 - 1;
                order.extend([b - 1, b, d, d, d - 1, b - 1]);
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_indices(Indices::U32(order));
    mesh.compute_smooth_normals();
    Some(mesh)
}

fn fit(muzzle: &Muzzle, meshes: &mut Assets<Mesh>, look: Expression, step: usize) -> Option<Handle<Mesh>> {
    let [base, detail] = &muzzle.parts;
    let mut faces: Vec<_> = meshes.get(base)?.triangles().ok()?.map(|f| f.vertices).collect();
    let open = step as f32 / STEPS as f32;
    let detail = meshes.get(detail)?;
    if is_human(muzzle.key) {
        faces.retain(|tri| tri.iter().any(|p| p.z > 0. && p.x.abs() < 0.1));
        let mesh = human(detail, &faces, open, look)?;
        return Some(meshes.add(mesh));
    }
    if let Some(radius) = super::coast_radius(muzzle.key) {
        let pads: Vec<_> = detail.triangles().ok()?.map(|f| f.vertices).collect();
        return Some(meshes.add(whiskers(&pads, radius, open, look)?));
    }
    faces.extend(detail.triangles().ok()?.map(|f| f.vertices));
    // Head-local coordinates. The nose pad is ink, so the furthest fur
    // vertex is the tip of the muzzle on both long and short faces.
    let tip = faces.iter().flatten().map(|v| v.z).fold(0., f32::max);
    let origin = Vec3::new(0., 0.106, tip - 0.053);
    faces.retain(|f| f.iter().any(|p| p.z > origin.z - 0.05 && p.y < 0.16));
    let cat = muzzle.key.starts_with("lynx");
    lips(&faces, origin, cat, open, look).map(|m| meshes.add(m))
}

// Fit only shapes actually worn, including for residents who never speak.
type Shapes = HashMap<(&'static str, Expression, usize), Option<Handle<Mesh>>>;

pub(crate) fn animate(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: Local<Shapes>,
    time: Res<Time<Real>>,
    mut contexts: bevy_egui::EguiContexts,
    mouths: Query<(Entity, &Muzzle, Option<&Mesh3d>)>,
) {
    let now = time.elapsed_secs();
    let ctx = contexts.ctx_mut().ok();
    for (entity, muzzle, current) in &mouths {
        let id = muzzle.id;
        let Some(actor) = feed.view.poses.get(id) else { continue };
        let with = actor.partner.filter(|&other| {
            actor.act == Act::Talk && feed.view.poses.get(other)
                .is_some_and(|p| p.act == Act::Talk && p.partner == Some(id))
        });
        let cue = (actor.act == Act::Talk)
            .then(|| ctx.as_deref().and_then(|ctx| mouth::cue(ctx, id, actor.partner))).flatten();
        let open = mouth::open(actor.act, actor.pleased, now, id, with, cue);
        let look = expression(actor.act, actor.spirits);
        let step = if open <= mouth::SHUT { 0 } else { (open * STEPS as f32).round() as usize };
        let key = (muzzle.key, look, step);
        if let Entry::Vacant(entry) = cache.entry(key) {
            if !muzzle.parts.iter().all(|part| meshes.contains(part)) {
                continue;
            }
            entry.insert(fit(muzzle, &mut meshes, look, step));
        }
        let Some(shape) = &cache[&key] else {
            continue;
        };
        if current.is_none_or(|m| m.0 != *shape) {
            commands.entity(entity).insert(Mesh3d(shape.clone()));
        }
    }
}

#[test]
fn sleeping_relaxes_even_a_worried_face() {
    assert_eq!(expression(Act::Talk, -0.5), Expression::Worried);
    assert_eq!(expression(Act::Talk, 0.), Expression::Rest);
    assert_eq!(expression(Act::Talk, 0.5), Expression::Happy);
    assert_eq!(expression(Act::Sleep, -1.), Expression::Rest);
    assert_eq!(expression(Act::Sleep, 1.), Expression::Rest);
}

#[test]
fn speech_fits_the_shipped_faces() {
    use super::{DESIGNS, Role};
    for design in DESIGNS {
        let key = design.key;
        if !supported(key) {
            continue;
        }
        let head = design.parts.iter().find(|p| p.role == Role::Head).unwrap();
        let glb = gltf::Gltf::open(format!("assets/{}", super::path(key))).unwrap();
        let data = glb.blob.as_deref().unwrap();
        let model = glb.meshes().nth(head.mesh).unwrap();
        let mut meshes = Assets::default();
        let detail = mouth::lips(key).map(Paint::Hex).unwrap_or(Paint::Slot(Slot::Pale));
        let parts: [Handle<Mesh>; 2] = [Paint::Slot(Slot::Body), detail].map(|paint| {
            let index = head.paint.iter().position(|p| *p == paint).unwrap();
            let primitive = model.primitives().nth(index).unwrap();
            let reader = primitive.reader(|_| Some(data));
            let points = reader.read_positions().unwrap().collect::<Vec<_>>();
            let indices = reader.read_indices().unwrap().into_u32().collect();
            meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
                .with_inserted_indices(Indices::U32(indices)))
        });
        let reach = parts.iter()
            .flat_map(|part| meshes.get(part).unwrap().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap())
            .map(|p| p[2])
            .fold(0., f32::max);
        let muzzle = Muzzle { key, parts, id: 0 };
        let middle = ACROSS / 2 * (DOWN + 1);
        let mut previous = [f32::NEG_INFINITY; STEPS + 1];
        for look in [Expression::Worried, Expression::Rest, Expression::Happy] {
            let mut last = 0.;
            for (step, corner) in previous.iter_mut().enumerate() {
                let shape = fit(&muzzle, &mut meshes, look, step).unwrap();
                let mesh = meshes.get(&shape).unwrap();
                let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                // Lips lie on the face: none may stand out in front of the snout.
                let far = points.iter().fold([0f32; 3], |m, p| if p[2] > m[2] { *p } else { m });
                assert!(far[2] < reach + 0.004, "{key} {look:?} {step}: {far:?} past {reach}");
                if is_human(key) {
                    // Both corners stay on the front of the chin. A ray
                    // hitting the back of the skull would leave a large seam.
                    for (left, right) in points.iter().zip(&points[DOWN + 1..]) {
                        assert!((left[2] - right[2]).abs() < 0.01, "{key} {look:?} {step}");
                    }
                }
                let height = points[middle][1] - points[middle + DOWN][1];
                assert!(height > last, "{key} {look:?} {step}");
                last = height;
                assert!(points[0][1] > *corner, "{key} {look:?} {step}");
                *corner = points[0][1];
            }
        }
    }
}
