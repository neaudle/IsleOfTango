//! Draw the mouth directly on the curved face. A flat mouth would disappear
//! into the cheeks in profile. Sample rays from inside the muzzle for
//! each aperture, sharing the finished meshes across residents.
//!
//! The lip line is one sheet. An open mouth lays three more on it: the dark
//! inside, the teeth along the top (with fangs on a snout) and the tongue.
//! Bared teeth fill a shut mouth, and someone lost in their work may leave
//! the tip of the tongue out. What to draw comes from `face::Look`.
use super::face::{Faces, Look};
use super::{Paint, Piece, Slot, mouth, is_human};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::collections::{HashMap, hash_map::Entry};

#[derive(Component)]
pub(crate) struct Muzzle {
    key: &'static str,
    parts: [Handle<Mesh>; 2],
    id: usize,
    /// The sheets for the inside, the teeth and the tongue.
    layers: [Entity; 3],
    shown: Option<Drawn>,
}

fn supported(key: &str) -> bool {
    is_human(key) || super::is_coastal(key)
        || matches!(key.split('-').next(), Some("wolf" | "fox" | "lynx"))
}

pub(super) fn spawn(
    head: &mut ChildSpawnerCommands,
    id: usize,
    key: &'static str,
    piece: &Piece,
    parts: &[(Handle<Mesh>, Handle<StandardMaterial>)],
    ink: &Handle<StandardMaterial>,
    inside: &[Handle<StandardMaterial>; 3],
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
    let layers = [0, 1, 2].map(|i| {
        head.spawn((
            MeshMaterial3d(inside[i].clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
        ))
        .id()
    });
    head.spawn((
        Muzzle { key, parts: [body.clone(), detail.clone()], id, layers, shown: None },
        MeshMaterial3d(paint.clone()),
        Transform::IDENTITY,
        NotShadowCaster,
    ));
}

const STEPS: usize = 6;
const ACROSS: usize = 32;
const DOWN: usize = 6;

/// The turn of the corners is drawn in this many steps each way.
const CURVES: i8 = 2;

/// One sheet of a mouth.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Layer {
    Lips,
    Inside,
    /// The upper teeth of an open mouth.
    Teeth,
    /// Teeth set together across the whole of a bared, shut mouth.
    Grit,
    Tongue,
    /// The tip of the tongue left out of a shut mouth.
    Blep,
}

/// What a mouth shows: the turn of its corners, its opening, and which
/// sheets lie in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Drawn {
    curve: i8,
    step: u8,
    teeth: Option<Layer>,
    tongue: Option<Layer>,
}

pub(crate) fn drawn(look: &Look) -> Drawn {
    let said = if look.open <= mouth::SHUT { 0 } else { ((look.open * STEPS as f32).round() as u8).clamp(1, STEPS as u8) };
    let bare = look.teeth > 0.5;
    // Lips drawn back off shut teeth leave a gap to show them in.
    let step = if bare { said.max(2) } else { said };
    let teeth = if bare && said < 2 {
        Some(Layer::Grit)
    } else if step >= 2 && (bare || step >= 4) {
        Some(Layer::Teeth)
    } else {
        None
    };
    let tongue = if said >= 3 {
        Some(Layer::Tongue)
    } else if said == 0 && !bare && look.blep > 0.5 {
        Some(Layer::Blep)
    } else {
        None
    };
    let curve = (look.curve.clamp(-1., 1.) * CURVES as f32).round() as i8;
    Drawn { curve, step, teeth, tongue }
}

/// Between a frown, rest and a smile.
fn between(curve: f32, [frown, rest, smile]: [f32; 3]) -> f32 {
    if curve < 0. { rest + (frown - rest) * -curve } else { rest + (smile - rest) * curve }
}

/// Where a layer's sheet lies in the aperture: across from -1 to 1, down
/// from 0 at the upper lip to 1 at the lower, and how far below that it
/// hangs.
fn place(layer: Layer, fangs: bool, t: f32, v: f32) -> (f32, f32, f32) {
    match layer {
        Layer::Lips => (t, v, 0.),
        Layer::Inside => (0.9 * t, 0.14 + 0.72 * v, 0.),
        Layer::Teeth => {
            let across = 0.8 * t;
            let fang = if fangs { (1. - ((across.abs() - 0.55) / 0.16).abs()).max(0.) } else { 0. };
            (across, 0.1 + (0.24 + 0.34 * fang) * v, 0.)
        }
        Layer::Grit => (0.82 * t, 0.16 + 0.68 * v, 0.),
        Layer::Tongue => {
            let top = 0.5 + 0.3 * t * t;
            (0.5 * t, top + (0.92 - top) * v, 0.)
        }
        Layer::Blep => (0.2 + 0.17 * t, 0.5, v * (1. - 0.75 * t * t)),
    }
}

/// How far proud of the face each sheet lies, so that they stack.
fn proud(layer: Layer) -> f32 {
    match layer {
        Layer::Lips => 0.002,
        Layer::Inside => 0.0027,
        Layer::Blep => 0.003,
        Layer::Teeth | Layer::Grit | Layer::Tongue => 0.0034,
    }
}

// Recover each sculpt's width, centre and natural smile. Cast straight
// ahead onto the chin so the lower lip follows its slope as the jaw opens.
fn human(line: &Mesh, faces: &[[Vec3; 3]], open: f32, curve: f32, layer: Layer) -> Option<Mesh> {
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
    let rise = between(curve, [-0.013, smile * 0.6, smile + 0.009]);
    surface(faces, proud(layer), |t, v| {
        let (t, v, hang) = place(layer, false, t, v);
        let arch = 1. - t * t;
        let gap = 0.004 + 0.007 * arch + open * 0.020 * arch * (1. - 0.5 * t * t);
        let y = centre + rise * t * t + 0.005 - v * gap - hang * 0.011;
        Some(Ray3d::new(Vec3::new(width * t, y, 0.), Dir3::Z))
    })
}

fn lips(faces: &[[Vec3; 3]], origin: Vec3, cat: bool, open: f32, curve: f32, layer: Layer) -> Option<Mesh> {
    surface(faces, proud(layer), |t, v| {
        let (t, v, hang) = place(layer, true, t, v);
        // Two soft lobes under the cat's nose, longer smile lines on dogs.
        let yaw = t * if cat { 1.04 } else { 1.82 };
        let arch = if cat { 0.19 * (std::f32::consts::PI * t).sin().abs() } else { 0.08 };
        // Pitch increases down the face. Keep the centre under the
        // nose fixed so the syllable reads through the expression.
        let lift = between(curve, [-0.24, 0.055, 0.33]);
        // On long snouts much of the line wraps around the sides.
        // Start the downturn early so it also reads from the front.
        let early = (1.4 * t).sin().powi(2);
        let bend = if !cat && curve < 0. { t * t + (early - t * t) * -curve } else { t * t };
        let top = 0.23 + arch - lift * bend;
        let gap = 0.12 * (1. - 0.65 * t * t) + open * 0.68 * (1. - t * t).powi(2);
        let pitch = top + gap * v + hang * 0.26;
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

fn fit(muzzle: &Muzzle, meshes: &mut Assets<Mesh>, layer: Layer, curve: i8, step: u8) -> Option<Handle<Mesh>> {
    let [base, detail] = &muzzle.parts;
    let mut faces: Vec<_> = meshes.get(base)?.triangles().ok()?.map(|f| f.vertices).collect();
    let open = step as f32 / STEPS as f32;
    let curve = curve as f32 / CURVES as f32;
    let detail = meshes.get(detail)?;
    if is_human(muzzle.key) {
        faces.retain(|tri| tri.iter().any(|p| p.z > 0. && p.x.abs() < 0.1));
        let mesh = human(detail, &faces, open, curve, layer)?;
        return Some(meshes.add(mesh));
    }
    faces.extend(detail.triangles().ok()?.map(|f| f.vertices));
    // Head-local coordinates. The nose pad is ink, so the furthest fur
    // vertex is the tip of the muzzle on both long and short faces.
    let tip = faces.iter().flatten().map(|v| v.z).fold(0., f32::max);
    let origin = Vec3::new(0., 0.106, tip - 0.053);
    faces.retain(|f| f.iter().any(|p| p.z > origin.z - 0.05 && p.y < 0.16));
    // The otter and the seal have a cat's short muzzle and two pads.
    let cat = muzzle.key.starts_with("lynx") || super::is_coastal(muzzle.key);
    lips(&faces, origin, cat, open, curve, layer).map(|m| meshes.add(m))
}

// Fit only shapes actually worn, including for residents who never speak.
type Shapes = HashMap<(&'static str, Layer, i8, u8), Option<Handle<Mesh>>>;

pub(crate) fn animate(
    mut commands: Commands,
    faces: Res<Faces>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: Local<Shapes>,
    mut mouths: Query<(Entity, &mut Muzzle)>,
) {
    for (entity, mut muzzle) in &mut mouths {
        let want = drawn(&faces.of(muzzle.id));
        if muzzle.shown == Some(want) {
            continue;
        }
        if !muzzle.parts.iter().all(|part| meshes.contains(part)) {
            continue;
        }
        let mut shape = |layer: Layer, muzzle: &Muzzle| {
            // Only the lip line turns with the feeling and has a shut form.
            let key = (muzzle.key, layer, want.curve, want.step);
            match cache.entry(key) {
                Entry::Occupied(entry) => entry.get().clone(),
                Entry::Vacant(entry) => entry.insert(fit(muzzle, &mut meshes, layer, want.curve, want.step)).clone(),
            }
        };
        if let Some(lips) = shape(Layer::Lips, &muzzle) {
            commands.entity(entity).insert(Mesh3d(lips));
        }
        let inside = (want.step >= 2).then_some(Layer::Inside);
        for (slot, layer) in [inside, want.teeth, want.tongue].into_iter().enumerate() {
            let mut sheet = commands.entity(muzzle.layers[slot]);
            match layer.and_then(|layer| shape(layer, &muzzle)) {
                Some(mesh) => sheet.insert((Mesh3d(mesh), Visibility::Inherited)),
                None => sheet.insert(Visibility::Hidden),
            };
        }
        muzzle.shown = Some(want);
    }
}

#[cfg(test)]
fn look(open: f32, curve: f32, teeth: f32, blep: f32) -> Look {
    Look { open, curve, teeth, blep, ..Default::default() }
}

#[test]
fn a_mouth_shows_what_the_face_asks() {
    // Shut and at rest: a lip line and nothing else.
    let rest = drawn(&look(0., 0., 0., 0.));
    assert_eq!(rest, Drawn { curve: 0, step: 0, teeth: None, tongue: None });
    // The corners turn by degrees.
    let curves: Vec<i8> = [-1., -0.5, 0., 0.5, 1.].map(|c| drawn(&look(0., c, 0., 0.)).curve).to_vec();
    assert_eq!(curves, [-2, -1, 0, 1, 2]);
    // A small syllable is only a gap; a wide one shows teeth and tongue.
    let small = drawn(&look(0.3, 0., 0., 0.));
    assert_eq!((small.step, small.teeth, small.tongue), (2, None, None));
    let wide = drawn(&look(0.9, 1., 0., 0.));
    assert_eq!((wide.step, wide.teeth, wide.tongue), (5, Some(Layer::Teeth), Some(Layer::Tongue)));
    // Bared teeth fill a shut mouth, and stay along the top of an open one.
    let grit = drawn(&look(0., -1., 1., 0.));
    assert_eq!((grit.step, grit.teeth, grit.tongue), (2, Some(Layer::Grit), None));
    assert_eq!(drawn(&look(0.5, -1., 1., 0.)).teeth, Some(Layer::Teeth));
    // The tongue tip is out only while the mouth is shut and not bared.
    assert_eq!(drawn(&look(0., 0., 0., 1.)).tongue, Some(Layer::Blep));
    assert_eq!(drawn(&look(0.3, 0., 0., 1.)).tongue, None);
    assert_eq!(drawn(&look(0., 0., 1., 1.)).tongue, None);
    // Fangs hang below the rest of the teeth, either side of the middle.
    let depth = |t: f32| place(Layer::Teeth, true, t, 1.).1;
    assert!(depth(0.69) > depth(0.) + 0.25 && depth(-0.69) > depth(0.) + 0.25);
    assert_eq!(place(Layer::Teeth, false, 0.69, 1.).1, place(Layer::Teeth, false, 0., 1.).1);
    assert_eq!(between(-1., [1., 2., 4.]), 1.);
    assert_eq!(between(0.5, [1., 2., 4.]), 3.);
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
        let muzzle = Muzzle { key, parts, id: 0, layers: [Entity::PLACEHOLDER; 3], shown: None };
        let middle = ACROSS / 2 * (DOWN + 1);
        let mut previous = [f32::NEG_INFINITY; STEPS + 1];
        let points = |meshes: &Assets<Mesh>, shape: &Handle<Mesh>| -> Vec<[f32; 3]> {
            meshes.get(shape).unwrap().attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec()
        };
        for curve in -CURVES..=CURVES {
            let mut last = 0.;
            for (step, corner) in previous.iter_mut().enumerate() {
                let shape = fit(&muzzle, &mut meshes, Layer::Lips, curve, step as u8).unwrap();
                let points = points(&meshes, &shape);
                // Lips lie on the face: none may stand out in front of the snout.
                let far = points.iter().fold([0f32; 3], |m, p| if p[2] > m[2] { *p } else { m });
                assert!(far[2] < reach + 0.004, "{key} {curve} {step}: {far:?} past {reach}");
                if is_human(key) {
                    // Both corners stay on the front of the chin. A ray
                    // hitting the back of the skull would leave a large seam.
                    for (left, right) in points.iter().zip(&points[DOWN + 1..]) {
                        assert!((left[2] - right[2]).abs() < 0.01, "{key} {curve} {step}");
                    }
                }
                let height = points[middle][1] - points[middle + DOWN][1];
                assert!(height > last, "{key} {curve} {step}");
                last = height;
                assert!(points[0][1] > *corner, "{key} {curve} {step}");
                *corner = points[0][1];
            }
        }
        // Every sheet of an open mouth lies inside its lips, and the tongue
        // tip of a shut one hangs below them.
        let bounds = |points: &[[f32; 3]]| {
            points.iter().fold((f32::MAX, f32::MIN, 0f32), |(l, h, w), p| (l.min(p[1]), h.max(p[1]), w.max(p[0].abs())))
        };
        let mut sheet = |layer: Layer, step: u8| {
            let shape = fit(&muzzle, &mut meshes, layer, 0, step).unwrap();
            bounds(&points(&meshes, &shape))
        };
        for step in [2, 4, 6] {
            let lips = sheet(Layer::Lips, step);
            for layer in [Layer::Inside, Layer::Teeth, Layer::Grit, Layer::Tongue] {
                let sheet = sheet(layer, step);
                assert!(sheet.0 > lips.0 - 0.002 && sheet.1 < lips.1 + 0.002 && sheet.2 < lips.2 + 0.002, "{key} {layer:?} {step}: {sheet:?} {lips:?}");
            }
        }
        let shut = sheet(Layer::Lips, 0);
        let blep = sheet(Layer::Blep, 0);
        assert!(blep.0 < shut.0 - 0.002 && blep.2 < shut.2, "{key}: {blep:?} {shut:?}");
    }
}
