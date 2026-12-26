//! Eyelids for the generated cast. The modelled eyes are always open: an
//! almond of white laid on the face with the iris on it. The lids are made
//! here from that almond once its mesh has loaded. An upper lid comes down
//! over each eye as far as the face asks (`face::Look`), its edge sloped in
//! for a glare or out for sorrow and a lash along it; the cheek pushes a
//! lower lid up to meet it, and an eye shut on a raised cheek is the arch of
//! a smile. Each eye has its own lids, so a face can be lopsided.
use super::face::Faces;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

/// The iris colour a design was modelled with, which names its eye primitive.
pub(crate) fn iris(key: &str) -> Option<u32> {
    Some(match key {
        "human" => 0x6b4a2e,
        "human-b" => 0x4f7f5a,
        "human-c" => 0x8a5a30,
        "human-d" => 0x5a8fb0,
        "wolf" => 0x4fa3c4,
        "wolf-b" => 0x8a5a26,
        "wolf-c" => 0xe0b040,
        "fox" => 0xd9a23a,
        "fox-b" => 0x6fb7c9,
        "fox-c" => 0x30877c,
        "lynx" => 0x8fb04a,
        "lynx-b" => 0xe6c23c,
        "lynx-c" => 0x4f9fd0,
        "otter" => 0x7a4a22,
        "seal" => 0x2f5560,
        _ => return None,
    })
}

/// The white every design's eyes were modelled with.
pub(crate) const WHITE: u32 = 0xfff7e4;

/// The generator gives each pair its own primitive. Humans recolour
/// this primitive to match their hair when dressed.
pub(crate) fn brow_tint(key: &str) -> Option<u32> {
    Some(match key {
        "wolf" => 0x8f989d,
        "fox" => 0x8a3c1e,
        "lynx" => 0x6e5335,
        key if super::is_human(key) => 0x30241f,
        "wolf-b" => 0x5a3d2c,
        "wolf-c" => 0x22242a,
        "fox-b" => 0x1d1a1d,
        "fox-c" => 0x394154,
        "lynx-b" => 0x55545c,
        "lynx-c" => 0xb9a48a,
        "otter" => 0x6b4631,
        "seal" => 0xe1e4da,
        _ => return None,
    })
}

/// The brow primitive of resident `.0`, of design `.1`, before it is split.
#[derive(Component)]
pub(crate) struct BrowMesh(pub usize, pub &'static str);

/// The lid of one eye of a resident: the skin of it, or the lash line.
#[derive(Component)]
pub(crate) struct Lid {
    id: usize,
    key: &'static str,
    /// 0 for the eye on the -x side.
    side: usize,
    ink: bool,
    iris: Handle<Mesh>,
    white: Handle<Mesh>,
    /// The fur of the head the eyes lie on.
    fur: Handle<Mesh>,
    shown: Option<Shape>,
}

/// Hang the lids of resident `id` on their iris primitive.
pub(crate) fn spawn(
    eye: &mut ChildSpawnerCommands,
    id: usize,
    key: &'static str,
    iris: &Handle<Mesh>,
    white: &Handle<Mesh>,
    fur: &Handle<Mesh>,
    skin: &Handle<StandardMaterial>,
    ink: &Handle<StandardMaterial>,
) {
    for side in 0..2 {
        for (inked, material) in [(false, skin), (true, ink)] {
            eye.spawn((
                Lid {
                    id,
                    key,
                    side,
                    ink: inked,
                    iris: iris.clone(),
                    white: white.clone(),
                    fur: fur.clone(),
                    shown: None,
                },
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }
}

/// The almond is modelled in this many columns from corner to corner.
const COLUMNS: usize = 17;

/// One eye as modelled: its frame on the face and the outline of its
/// opening, from the inner corner to the outer.
#[derive(Clone, Debug)]
pub(crate) struct Eye {
    out: Vec3,
    up: Vec3,
    /// Half the width of the opening, and the height of its middle.
    wide: f32,
    tall: f32,
    /// Top and bottom of each column, and where it lies from -1 (the inner
    /// corner) to 1.
    columns: Vec<(f32, Vec3, Vec3)>,
    /// The way the skin faces at the top and bottom of each column, so a
    /// lid takes the light as the fur around it does.
    facing: Vec<(Vec3, Vec3)>,
    /// The tone painted on the fur there (`skin::tones`).
    tones: Vec<(f32, f32)>,
}

impl Eye {
    /// Take the skin's own normals and painted tones from the vertices of
    /// the head nearest each end of each column.
    pub(crate) fn lit_by(&mut self, skin: &[[f32; 3]], normals: &[[f32; 3]], tones: Option<&[f32]>) {
        // The mean over a patch of fur: one vertex in the crease under
        // the modelled lash would streak the lid.
        let reach = (self.wide * 0.6).powi(2);
        let nearest = |p: Vec3| {
            let (mut facing, mut tone, mut weight) = (Vec3::ZERO, 0., 0.);
            for i in 0..skin.len().min(normals.len()) {
                let apart = Vec3::from_array(skin[i]).distance_squared(p);
                if apart < reach {
                    let w = 1. - apart / reach;
                    facing += Vec3::from_array(normals[i]) * w;
                    tone += tones.and_then(|t| t.get(i).copied()).unwrap_or(1.) * w;
                    weight += w;
                }
            }
            if weight > 0. { (facing.normalize_or(self.out), tone / weight) } else { (self.out, 1.) }
        };
        let ends: Vec<_> = self.columns.iter().map(|(_, top, bottom)| (nearest(*top), nearest(*bottom))).collect();
        self.facing = ends.iter().map(|(top, bottom)| (top.0, bottom.0)).collect();
        self.tones = ends.iter().map(|(top, bottom)| (top.1, bottom.1)).collect();
    }
}

/// The way an eye faces: the axis its lens is thinnest along, out of the
/// face. The lens is closed, so its normals cancel and cannot tell.
fn thin(points: impl Iterator<Item = Vec3>) -> Vec3 {
    let spread = points.fold(Mat3::ZERO, |m, d| m + Mat3::from_cols(d * d.x, d * d.y, d * d.z));
    let trace = spread.x_axis.x + spread.y_axis.y + spread.z_axis.z;
    // The least spread is the greatest of what is left of the trace.
    let rest = Mat3::from_diagonal(Vec3::splat(trace)) - spread;
    let mut out = Vec3::new(0.05, -0.05, 1.);
    for _ in 0..80 {
        out = (rest * out).try_normalize().unwrap_or(Vec3::Z);
    }
    if out.z < 0. { -out } else { out }
}

/// Both eyes of a design from the vertices of its iris and of its whites.
/// The whites share their primitive with the glints, which lie inside the
/// outline and so never stand for it.
pub(crate) fn outline(iris: &[[f32; 3]], white: &[[f32; 3]]) -> Option<[Eye; 2]> {
    let eye = |side: f32| -> Option<Eye> {
        let own: Vec<Vec3> = iris.iter().filter(|p| p[0] * side > 0.).map(|p| Vec3::from_array(*p)).collect();
        if own.is_empty() {
            return None;
        }
        let centre = own.iter().sum::<Vec3>() / own.len() as f32;
        let out = thin(own.iter().map(|p| *p - centre));
        // The frame the generator lays the almond out in.
        let across = (Vec3::X - out * out.x).try_normalize()?;
        let up = out.cross(across);
        let up = if up.y < 0. { -up } else { up };
        let reach = own.iter().map(|p| (*p - centre).dot(across).abs()).fold(0., f32::max);
        let near: Vec<Vec3> = white
            .iter()
            .map(|p| Vec3::from_array(*p))
            .filter(|p| p.x * side > 0. && p.distance(centre) < reach * 3.2)
            .collect();
        let along = |p: &Vec3| (*p - centre).dot(across);
        let (low, high) = near.iter().map(along).fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(x), h.max(x)));
        if near.is_empty() || high - low < reach {
            return None;
        }
        let mut columns: Vec<Option<(Vec3, Vec3)>> = vec![None; COLUMNS];
        for p in &near {
            let at = ((along(p) - low) / (high - low) * (COLUMNS - 1) as f32).round() as usize;
            let height = |q: &Vec3| (*q - centre).dot(up);
            let slot = columns[at].get_or_insert((*p, *p));
            if height(p) > height(&slot.0) {
                slot.0 = *p;
            }
            if height(p) < height(&slot.1) {
                slot.1 = *p;
            }
        }
        let mut columns: Vec<(f32, Vec3, Vec3)> = columns
            .into_iter()
            .enumerate()
            .map(|(i, column)| {
                let (top, bottom) = column?;
                // The outer corner is the one away from the nose.
                let a = (i as f32 / (COLUMNS - 1) as f32 * 2. - 1.) * side;
                Some((a, top, bottom))
            })
            .collect::<Option<_>>()?;
        columns.sort_by(|a, b| a.0.total_cmp(&b.0));
        let tall = columns.iter().map(|(_, top, bottom)| (*top - *bottom).dot(up)).fold(0., f32::max);
        let facing = vec![(out, out); columns.len()];
        let tones = vec![(1., 1.); columns.len()];
        Some(Eye { out, up, wide: (high - low) * 0.5, tall, columns, facing, tones })
    };
    Some([eye(-1.)?, eye(1.)?])
}

/// A lid's position, in the steps it is drawn in: how far the upper lid is
/// down, the slope of its edge, and how far the cheek is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Shape {
    down: u8,
    slant: i8,
    cheek: u8,
}

const DOWN: f32 = 12.;
const SLANT: f32 = 8.;
const CHEEK: f32 = 8.;

impl Shape {
    pub(crate) fn of(down: f32, slant: f32, cheek: f32) -> Shape {
        Shape {
            down: (down.clamp(0., 1.) * DOWN).round() as u8,
            slant: (slant.clamp(-0.75, 0.75) * SLANT).round() as i8,
            cheek: (cheek.clamp(0., 0.75) * CHEEK).round() as u8,
        }
    }

    /// Nothing lies over the eye.
    fn bare(self) -> bool {
        self.down == 0 && self.cheek == 0
    }
}

/// How proud of the face the lid stands at the middle of an eye `wide`
/// across: clear of the iris dome, its glint and the modelled lash.
fn proud(wide: f32) -> f32 {
    0.0088 + 0.06 * wide
}

/// The skin of the lids of `eye` at `shape`, and the lash lines on them.
pub(crate) fn lids(eye: &Eye, shape: Shape) -> (Mesh, Mesh) {
    let (down, slant, cheek) =
        (shape.down as f32 / DOWN, shape.slant as f32 / SLANT, shape.cheek as f32 / CHEEK);
    let (mut skin, mut ink) = (Sheet::default(), Sheet::default());
    let n = eye.columns.len();
    // Each column: the upper lid's edge and the lower lid's, as shares of
    // the way from the top of the opening to the bottom.
    let edges: Vec<(f32, f32)> = eye
        .columns
        .iter()
        .map(|(a, ..)| {
            let lower = 1. - cheek * (1. - 0.55 * a * a);
            let upper = if down >= 1. { 1. } else { (down - slant * a * 0.5).clamp(0., 1.) };
            (upper.min(lower), lower)
        })
        .collect();
    let at = |i: usize, share: f32, lift: f32, stand: f32| {
        let (a, top, bottom) = eye.columns[i];
        let round = (1. - a * a).max(0.).sqrt();
        top.lerp(bottom, share) + eye.up * lift + eye.out * (proud(eye.wide) * (0.74 + 0.26 * round) * stand)
    };
    let lash = |a: f32| eye.wide * 0.062 * (0.4 + 0.6 * (1. - a * a).max(0.));
    if shape.down > 0 {
        // From over the modelled lash down to the edge.
        skin.strip(n, eye, |i| [0., 0., edges[i].0], |i| {
            let (upper, _) = edges[i];
            [at(i, 0., eye.wide * 0.2, 0.55), at(i, 0., eye.wide * 0.07, 1.), at(i, upper, 0., 1.)]
        });
        ink.strip(n, eye, |i| [edges[i].0; 3], |i| {
            let ((upper, _), half) = (edges[i], lash(eye.columns[i].0));
            [at(i, upper, half, 1.1), at(i, upper, 0., 1.16), at(i, upper, -half, 1.1)]
        });
    }
    if shape.cheek > 0 {
        skin.strip(n, eye, |i| [edges[i].1, 1., 1.], |i| {
            let (_, lower) = edges[i];
            [at(i, lower, 0., 0.9), at(i, 1., -eye.wide * 0.03, 0.9), at(i, 1., -eye.wide * 0.12, 0.45)]
        });
        // A fine line where the cheek meets the eye, unless the lash lies there.
        ink.strip(n, eye, |i| [edges[i].1; 3], |i| {
            let (upper, lower) = edges[i];
            let half = if upper >= lower { 0. } else { eye.wide * 0.014 };
            [at(i, lower, half, 0.98), at(i, lower, 0., 1.02), at(i, lower, -half, 0.98)]
        });
    }
    (skin.mesh(), ink.mesh())
}

#[derive(Default)]
struct Sheet {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    tones: Vec<[f32; 4]>,
    order: Vec<u32>,
}

impl Sheet {
    /// A band of three rows, top to bottom, over `n` columns. `shares`
    /// says how far down its column each row lies, for the light.
    fn strip(
        &mut self,
        n: usize,
        eye: &Eye,
        shares: impl Fn(usize) -> [f32; 3],
        rows: impl Fn(usize) -> [Vec3; 3],
    ) {
        let base = self.points.len() as u32;
        for i in 0..n {
            self.points.extend(rows(i).map(|p| p.to_array()));
            let (top, bottom) = eye.facing[i];
            self.normals.extend(shares(i).map(|share| top.lerp(bottom, share).normalize_or(eye.out).to_array()));
            let (light, dark) = eye.tones[i];
            self.tones.extend(shares(i).map(|share| {
                let tone = light + (dark - light) * share;
                [tone, tone, tone, 1.]
            }));
        }
        // Columns run from the inner corner outward, which is toward +x in
        // one eye and -x in the other: wind each to face out of the head.
        let step = Vec3::from_array(self.points[base as usize + 3]) - Vec3::from_array(self.points[base as usize]);
        let flip = step.cross(-eye.up).dot(eye.out) < 0.;
        for i in 0..n as u32 - 1 {
            for row in 0..2 {
                let (a, b) = (base + i * 3 + row, base + (i + 1) * 3 + row);
                let quad = if flip { [a, a + 1, b + 1, b + 1, b, a] } else { [a, b, b + 1, b + 1, a + 1, a] };
                self.order.extend(quad);
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.tones)
            .with_inserted_indices(Indices::U32(self.order))
    }
}

/// The eyes of each design, once measured, and the lid meshes made so far.
#[derive(Resource, Default)]
pub(crate) struct Lids {
    eyes: HashMap<&'static str, Option<[Eye; 2]>>,
    made: HashMap<(&'static str, usize, Shape), [Handle<Mesh>; 2]>,
}

impl Lids {
    /// The height of an iris of design `key`, which the brows move by.
    pub(crate) fn tall(&self, key: &str) -> Option<f32> {
        Some(self.eyes.get(key)?.as_ref()?[0].tall * 0.5)
    }
}

/// How long a blink keeps the eye shut, in real seconds.
const BLINK: f32 = 0.11;

/// Whether resident `id` is in a blink at real time `seconds`. A drowsy
/// blink is slow. `cue` is what the lines on screen say of them (see
/// mouth::cue): someone listening holds the gaze and blinks less often.
pub(crate) fn shut(drowsy: bool, seconds: f32, id: usize, cue: Option<bool>) -> bool {
    // Everyone blinks at their own pace, and not in step.
    let every = 2.9 + 0.47 * (id % 7) as f32;
    let every = if cue == Some(false) { every * LISTEN_HOLD } else { every };
    let long = if drowsy { 2.4 * BLINK } else { BLINK };
    (seconds + id as f32 * 1.37).rem_euclid(every) < long
}

/// How much longer a listener goes between blinks.
const LISTEN_HOLD: f32 = 1.7;

/// How long a spell of laughing lasts, in real seconds.
const SMILE: f32 = 1.5;

/// Whether a pleased resident `id` is laughing at real time `seconds`: a
/// spell now and then, each at their own pace.
pub(crate) fn smiling(seconds: f32, id: usize) -> bool {
    let every = 6.1 + 0.83 * (id % 5) as f32;
    (seconds + id as f32 * 2.71).rem_euclid(every) < SMILE
}

/// Draw each eye's lids where the face has them.
pub(crate) fn animate(
    mut commands: Commands,
    faces: Res<Faces>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: ResMut<Lids>,
    mut lids: Query<(Entity, &mut Lid, &mut Visibility)>,
) {
    for (entity, mut lid, mut visibility) in &mut lids {
        let look = faces.of(lid.id);
        let shape = Shape::of(look.lid[lid.side], look.slant, look.cheek);
        if lid.shown == Some(shape) {
            continue;
        }
        let want = if shape.bare() { Visibility::Hidden } else { Visibility::Inherited };
        if !shape.bare() {
            let key = (lid.key, lid.side, shape);
            if !made.made.contains_key(&key) {
                if !made.eyes.contains_key(lid.key) {
                    let (Some(iris), Some(white), Some(fur)) =
                        (meshes.get(&lid.iris), meshes.get(&lid.white), meshes.get(&lid.fur))
                    else {
                        continue;
                    };
                    let read = |mesh: &Mesh, of| mesh.attribute(of).and_then(|a| a.as_float3()).map(<[_]>::to_vec);
                    let points = |mesh: &Mesh| read(mesh, Mesh::ATTRIBUTE_POSITION);
                    let mut eyes = points(iris).zip(points(white)).and_then(|(i, w)| outline(&i, &w));
                    if let (Some(eyes), Some(skin), Some(normals)) =
                        (eyes.as_mut(), points(fur), read(fur, Mesh::ATTRIBUTE_NORMAL))
                    {
                        let tones = super::skin::tones(fur);
                        eyes.iter_mut().for_each(|eye| eye.lit_by(&skin, &normals, tones.as_deref()));
                    }
                    made.eyes.insert(lid.key, eyes);
                }
                let Some(Some(eyes)) = made.eyes.get(lid.key) else {
                    lid.shown = Some(shape);
                    continue;
                };
                let (skin, ink) = self::lids(&eyes[lid.side], shape);
                let pair = [meshes.add(skin), meshes.add(ink)];
                made.made.insert(key, pair);
            }
            commands.entity(entity).insert(Mesh3d(made.made[&key][lid.ink as usize].clone()));
        }
        lid.shown = Some(shape);
        if *visibility != want {
            *visibility = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast::{DESIGNS, Paint, Role};

    #[test]
    fn every_generated_design_has_one_iris_and_one_white_on_its_head() {
        for design in DESIGNS {
            let Some(colour) = iris(design.key) else {
                continue;
            };
            let head = design.parts.iter().find(|p| p.role == Role::Head).unwrap();
            for colour in [colour, WHITE] {
                let count = head.paint.iter().filter(|p| **p == Paint::Hex(colour)).count();
                assert_eq!(count, 1, "{}", design.key);
            }
            assert!(crate::cast::skin::applies(design.key));
        }
        assert!(iris("tanny").is_none());
    }

    /// An almond of white on each side of a flat face, with a round iris
    /// and a glint on it, as the generator lays them out.
    fn modelled() -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
        let (mut iris, mut white) = (Vec::new(), Vec::new());
        for side in [-1., 1.] {
            let centre = Vec3::new(side * 0.08, 0.1, 0.2);
            for i in 0..COLUMNS {
                let a = i as f32 / (COLUMNS - 1) as f32 * 2. - 1.;
                let (top, bottom) = (0.25 * a + 0.3 * (1. - a * a), 0.25 * a - 0.37 * (1. - a * a));
                for row in 0..5 {
                    let y = bottom + (top - bottom) * row as f32 / 4.;
                    white.push((centre + Vec3::new(side * a * 0.04, y * 0.04, 0.002)).to_array());
                }
            }
            for i in 0..24 {
                let turn = i as f32 / 24. * std::f32::consts::TAU;
                for (ring, z) in [(1., 0.003), (0.5, 0.006), (0., 0.008)] {
                    iris.push((centre + Vec3::new(0.022 * ring * turn.cos(), 0.012 * ring * turn.sin(), z)).to_array());
                }
                white.push((centre + Vec3::new(0.004 * turn.cos() - side * 0.008, 0.004 * turn.sin() + 0.003, 0.009)).to_array());
            }
        }
        (iris, white)
    }

    fn bounds(mesh: &Mesh, axis: usize) -> (f32, f32) {
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        points.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[axis]), h.max(p[axis])))
    }

    #[test]
    fn the_outline_of_an_eye_is_read_from_its_white() {
        let (iris, white) = modelled();
        let eyes = outline(&iris, &white).unwrap();
        for (eye, side) in eyes.iter().zip([-1., 1.]) {
            assert!(eye.out.z > 0.99 && eye.up.y > 0.99, "{eye:?}");
            assert!((eye.wide - 0.04).abs() < 1e-4 && (eye.tall - 0.67 * 0.04).abs() < 1e-3, "{eye:?}");
            assert_eq!(eye.columns.len(), COLUMNS);
            // Inner corner first, outer last, which is higher: the eye slants up.
            let (first, last) = (eye.columns[0], eye.columns[COLUMNS - 1]);
            assert!(first.0 == -1. && last.0 == 1.);
            assert!(first.1.x * side < last.1.x * side && last.1.y > first.1.y + 0.015);
            // The corners close; the middle is open.
            assert!(first.1.distance(first.2) < 1e-5);
            let middle = eye.columns[COLUMNS / 2];
            assert!(middle.1.y - middle.2.y > 0.02);
        }
        assert!(outline(&iris, &[]).is_none() && outline(&[], &white).is_none());
    }

    #[test]
    fn a_lid_comes_down_by_degrees_and_covers_the_eye_when_shut() {
        let (iris, white) = modelled();
        let eyes = outline(&iris, &white).unwrap();
        let eye = &eyes[1];
        let mut last = f32::MAX;
        for step in 1..=12 {
            let (skin, ink) = lids(eye, Shape::of(step as f32 / 12., 0., 0.));
            // The lowest point of the lid goes on down, with the lash on it.
            let low = bounds(&skin, 1).0;
            assert!(low < last + 1e-6, "{step}");
            last = low;
            let lash = bounds(&ink, 1);
            assert!(lash.0 <= low + 1e-6 && lash.1 - lash.0 < 0.04);
            // Proud of the iris and its glint, and the lash proud of the lid.
            assert!(bounds(&skin, 2).1 > 0.2 + 0.0095 && bounds(&ink, 2).1 > bounds(&skin, 2).1);
            // Nothing crosses to the other eye.
            assert!(bounds(&skin, 0).0 > 0.);
        }
        // Shut, it reaches the bottom of the opening and over the top of it.
        let (shut, _) = lids(eye, Shape::of(1., 0., 0.));
        let (low, high) = bounds(&shut, 1);
        assert!(low < 0.1 - 0.36 * 0.04 && high > 0.1 + 0.3 * 0.04 + 0.25 * 0.04, "{low} {high}");
        // Every triangle faces out of the head.
        for mesh in [&shut, &lids(&eyes[0], Shape::of(0.5, 0.3, 0.3)).0] {
            for face in mesh.triangles().unwrap() {
                let [a, b, c] = face.vertices;
                assert!((b - a).cross(c - a).z >= -1e-9);
            }
        }
    }

    #[test]
    fn a_glare_slopes_in_and_sorrow_out_and_a_smile_is_an_arch() {
        let (iris, white) = modelled();
        let eyes = outline(&iris, &white).unwrap();
        for (eye, side) in eyes.iter().zip([-1., 1.]) {
            // Where the lash lies at the inner and outer thirds, against
            // the open eye's own top there.
            let drop = |shape: Shape, inner: bool| {
                let (_, ink) = lids(eye, shape);
                let points = ink.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
                let mid = side * 0.08;
                let part: Vec<&[f32; 3]> = points
                    .iter()
                    .filter(|p| ((p[0] - mid) * side < -0.015) == inner && ((p[0] - mid) * side).abs() > 0.015)
                    .collect();
                part.iter().map(|p| p[1]).sum::<f32>() / part.len() as f32
            };
            let level = Shape::of(0.45, 0., 0.);
            let glare = Shape::of(0.45, 0.6, 0.);
            let sorrow = Shape::of(0.45, -0.6, 0.);
            assert!(drop(glare, true) < drop(level, true) - 0.002 && drop(glare, false) > drop(level, false) + 0.002);
            assert!(drop(sorrow, true) > drop(level, true) + 0.002 && drop(sorrow, false) < drop(level, false) - 0.002);
        }
        // Shut on a raised cheek, the lash is higher in the middle than a
        // sleeping one, which follows the bottom of the eye.
        let eye = &eyes[1];
        let middle = |shape: Shape| {
            let (_, ink) = lids(eye, shape);
            let points = ink.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
            let part: Vec<f32> = points.iter().filter(|p| (p[0] - 0.08).abs() < 0.006).map(|p| p[1]).collect();
            part.iter().sum::<f32>() / part.len() as f32
        };
        assert!(middle(Shape::of(1., 0., 0.62)) > middle(Shape::of(1., 0., 0.)) + 0.008);
        // An open eye has nothing over it.
        assert!(Shape::of(0.03, 0.4, 0.).bare() && !Shape::of(0.1, 0., 0.).bare() && !Shape::of(0., 0., 0.3).bare());
    }

    #[test]
    fn blinks_are_short_and_a_drowsy_one_is_slow() {
        let count = |drowsy| (0..20_000).filter(|s| shut(drowsy, *s as f32 * 0.01, 5, None)).count();
        assert!(count(true) > 2 * count(false) && count(false) > 300 && count(false) < 1_200);
        let listening = (0..20_000).filter(|s| shut(false, *s as f32 * 0.01, 5, Some(false))).count();
        assert!(listening < count(false));
        // Laughing comes in spells.
        let spells = (0..20_000).filter(|s| smiling(*s as f32 * 0.01, 5)).count();
        assert!((2_000..6_000).contains(&spells));
    }
}
