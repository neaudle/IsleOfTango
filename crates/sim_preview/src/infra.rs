//! Utility poles, wires and street lamps along the kernel's town streets.
//! Presentation only: positions come from the street list and the shared
//! ground surface; the lamps glow when the kernel's clock says it is dark.
//! Each kind is one merged mesh, so the whole network costs three draw calls.
use crate::{Feed, scene::color, scene::world};
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

const SPACING: f32 = 38.;
const HEIGHT: f32 = 8.;
/// How far from a building door or a street junction a street lamp may
/// stand. Further out the poles carry wires only, so the open moor stays dark.
const LAMP_REACH: f32 = 40.;
/// Give junctions first choice, then group nearby doors across road segments.
fn select_lamps(poles: &[Vec2], doors: &[Vec2], junctions: &[Vec2]) -> Vec<usize> {
    let mut chosen: Vec<usize> = Vec::new();
    for target in junctions.iter().chain(doors) {
        let Some((i, pole)) = poles.iter().enumerate().min_by(|(_, a), (_, b)| {
            a.distance_squared(*target)
                .total_cmp(&b.distance_squared(*target))
        }) else {
            continue;
        };
        if pole.distance(*target) <= LAMP_REACH
            && chosen.iter().all(|&j| poles[j].distance(*pole) >= 30.)
        {
            chosen.push(i);
        }
    }
    chosen
}

/// Points where three or more street ends meet (world x, z).
fn junctions(ends: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = vec![];
    for p in ends {
        let meeting = ends.iter().filter(|q| q.distance_squared(*p) < 1.).count();
        if meeting >= 3 && !out.iter().any(|q| q.distance_squared(*p) < 1.) {
            out.push(*p);
        }
    }
    out
}

#[derive(Default)]
pub(crate) struct Soup {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}
impl Soup {
    /// An upright eight-sided cylinder (or a drum) standing on `base`.
    pub(crate) fn drum(&mut self, base: Vec3, r: f32, h: f32, rgb: [f32; 4]) {
        self.prism(base, r, h, 8, 0., rgb);
    }
    /// An upright `n`-sided prism with a lid, standing on `base`, its first
    /// corner turned `turn` radians from +x.
    pub(crate) fn prism(&mut self, base: Vec3, r: f32, h: f32, n: usize, turn: f32, rgb: [f32; 4]) {
        let ring = |a: f32| Vec3::new((a + turn).cos() * r, 0., (a + turn).sin() * r);
        let top = self.pos.len() as u32;
        self.pos.push((base + Vec3::Y * h).to_array());
        self.nor.push([0., 1., 0.]);
        self.col.push(rgb);
        for k in 0..n {
            let (a0, a1) = (
                k as f32 / n as f32 * std::f32::consts::TAU,
                (k + 1) as f32 / n as f32 * std::f32::consts::TAU,
            );
            let (p0, p1) = (base + ring(a0), base + ring(a1));
            let nm = ring((a0 + a1) / 2.).normalize_or_zero();
            let v = self.pos.len() as u32;
            for p in [p0, p1, p1 + Vec3::Y * h, p0 + Vec3::Y * h] {
                self.pos.push(p.to_array());
                self.nor.push(nm.to_array());
                self.col.push(rgb);
            }
            self.idx.extend([v, v + 2, v + 1, v, v + 3, v + 2]);
            // Lid.
            let l = self.pos.len() as u32;
            for p in [p1 + Vec3::Y * h, p0 + Vec3::Y * h] {
                self.pos.push(p.to_array());
                self.nor.push([0., 1., 0.]);
                self.col.push(rgb);
            }
            // Wound to face up: a lid is looked at from above.
            self.idx.extend([top, l, l + 1]);
        }
    }
    /// The same soup, `k` times the size about its own origin.
    pub(crate) fn scaled(mut self, k: f32) -> Self {
        for p in &mut self.pos {
            *p = [p[0] * k, p[1] * k, p[2] * k];
        }
        self
    }
    /// Add another soup, turned by `rot` and then moved to `at`.
    pub(crate) fn append(&mut self, other: Soup, at: Vec3, rot: Quat) {
        let base = self.pos.len() as u32;
        self.pos.extend(
            other
                .pos
                .iter()
                .map(|p| (at + rot * Vec3::from(*p)).to_array()),
        );
        self.nor
            .extend(other.nor.iter().map(|n| (rot * Vec3::from(*n)).to_array()));
        self.col.extend(other.col);
        self.idx.extend(other.idx.iter().map(|i| base + i));
    }
    /// Loose triangles, three positions each, with flat normals.
    pub(crate) fn tris(&mut self, positions: &[[f32; 3]], rgb: [f32; 4]) {
        for t in positions.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(Vec3::from);
            let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
            let base = self.pos.len() as u32;
            for p in [a, b, c] {
                self.pos.push(p.to_array());
                self.nor.push(n.to_array());
                self.col.push(rgb);
            }
            self.idx.extend([base, base + 1, base + 2]);
        }
    }
    /// A flat four-cornered patch, wound to face up whatever the corner order.
    pub(crate) fn quad(&mut self, c: [Vec3; 4], rgb: [f32; 4]) {
        let n = (c[1] - c[0]).cross(c[2] - c[0]);
        let (n, order): (Vec3, [u32; 6]) = if n.y >= 0. {
            (n.normalize_or(Vec3::Y), [0, 1, 2, 0, 2, 3])
        } else {
            (-n.normalize_or(Vec3::NEG_Y), [0, 2, 1, 0, 3, 2])
        };
        let base = self.pos.len() as u32;
        for p in c {
            self.pos.push(p.to_array());
            self.nor.push(n.to_array());
            self.col.push(rgb);
        }
        self.idx.extend(order.map(|k| base + k));
    }
    /// An oriented box: centre, half extents along the orthonormal axes u, v, w.
    pub(crate) fn boxed(&mut self, c: Vec3, half: Vec3, rot: Quat, rgb: [f32; 4]) {
        let axes = [rot * Vec3::X, rot * Vec3::Y, rot * Vec3::Z];
        for (f, n) in axes.iter().enumerate() {
            let (a, b) = (axes[(f + 1) % 3], axes[(f + 2) % 3]);
            let (ha, hb) = (half[(f + 1) % 3], half[(f + 2) % 3]);
            for s in [-1., 1.] {
                let o = c + *n * half[f] * s;
                let base = self.pos.len() as u32;
                for (da, db) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                    self.pos.push((o + a * ha * da + b * hb * db).to_array());
                    self.nor.push((*n * s).to_array());
                    self.col.push(rgb);
                }
                let order: [u32; 6] = if s > 0. {
                    [0, 1, 2, 0, 2, 3]
                } else {
                    [0, 2, 1, 0, 3, 2]
                };
                self.idx.extend(order.map(|k| base + k));
            }
        }
    }
    pub(crate) fn beam(&mut self, a: Vec3, b: Vec3, thick: f32, rgb: [f32; 4]) {
        let d = b - a;
        let rot = Quat::from_rotation_arc(Vec3::Z, d.normalize_or_zero());
        self.boxed(
            (a + b) * 0.5,
            Vec3::new(thick, thick, d.length() * 0.5),
            rot,
            rgb,
        );
    }
    pub(crate) fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
        .with_inserted_indices(Indices::U32(self.idx))
    }
}

#[derive(Resource)]
pub struct Lamps(Handle<StandardMaterial>);

#[derive(Component)]
pub struct StreetLight;

fn street_light(on: f32) -> SpotLight {
    SpotLight {
        color: crate::style::raw(0xffcf8a),
        // The head hangs 7 m up: a wide cone with a long soft edge lays a pool
        // some 20 m across the road, its verges and the nearest house fronts,
        // bright under the pole and dying away, not a disc with a rim.
        intensity: 2_300_000. * on,
        range: 30.,
        inner_angle: 0.12,
        outer_angle: 1.12,
        ..default()
    }
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let rgb = |c| color(c).to_linear().to_f32_array();
    let (mut poles, mut wires, mut lamps) = (Soup::default(), Soup::default(), Soup::default());
    let flat2 = |v: Vec3| Vec2::new(v.x, v.z);
    let doors: Vec<Vec2> = (0..feed.data.rooms.len())
        .filter_map(|j| feed.data.door(j))
        .map(|xyz| flat2(world(xyz)))
        .collect();
    let ends: Vec<Vec2> = feed
        .data
        .streets()
        .iter()
        .filter(|s| s.road && !s.trail)
        .flat_map(|s| [flat2(world(s.a)), flat2(world(s.b))])
        .collect();
    let junctions = junctions(&ends);
    let plant = crate::power::plant(&feed);
    let mut candidates = Vec::new();
    for (id, street) in feed.data.streets().iter().enumerate() {
        if !street.road || street.trail {
            continue;
        }
        let (a, b) = (world(street.a), world(street.b));
        let flat = Vec3::new(b.x - a.x, 0., b.z - a.z);
        let len = flat.length();
        if len < 14. {
            continue;
        }
        let dir = flat / len;
        let side = Vec3::new(-dir.z, 0., dir.x) * if id % 2 == 0 { 5.2 } else { -5.2 };
        let n = (len / SPACING).floor().max(1.) as usize;
        let mut tops: Vec<Vec3> = vec![];
        for k in 0..=n {
            let t =
                (k as f32 + 0.5 * (k == 0) as i32 as f32 - 0.5 * (k == n) as i32 as f32) / n as f32;
            // Keep the pole and its crossarm off the generator plinth.
            let road = a.lerp(b, t);
            let side = if plant.is_some_and(|base| {
                let offset = road + side - base;
                offset.x.abs() < 6. && offset.z.abs() < 4.
            }) {
                -side
            } else {
                side
            };
            let p = road + side;
            let y = crate::terrain::surface(&feed.ground, p.x as f64, p.z as f64).max(0.) as f32;
            let foot = Vec3::new(p.x, y, p.z);
            let top = foot + Vec3::Y * HEIGHT;
            poles.beam(foot, top, 0.2, rgb(0x4a3f36));
            let arm = Quat::from_rotation_y(dir.x.atan2(dir.z));
            poles.boxed(
                top - Vec3::Y * 0.5,
                Vec3::new(1.3, 0.09, 0.09),
                arm * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                rgb(0x3a3029),
            );
            tops.push(top - Vec3::Y * 0.5);
            // Short roads have coincident first and last poles.
            if k > 0 || n > 1 {
                candidates.push((top, side, arm));
            }
        }
        // Two wires between neighbouring poles, sagging a little.
        for w in tops.windows(2) {
            for off in [-1., 1.] {
                let sideways = Quat::from_rotation_y(dir.x.atan2(dir.z)) * Vec3::X * off * 1.1;
                let (p, q) = (w[0] + sideways, w[1] + sideways);
                let mut prev = p;
                for s in 1..=4 {
                    let t = s as f32 / 4.;
                    let sag = (1. - (2. * t - 1.).powi(2)) * 0.7;
                    let next = p.lerp(q, t) - Vec3::Y * sag;
                    wires.beam(prev, next, 0.022, rgb(0x1d1f22));
                    prev = next;
                }
            }
        }
    }
    let positions: Vec<_> = candidates.iter().map(|(top, _, _)| flat2(*top)).collect();
    for i in select_lamps(&positions, &doors, &junctions) {
        let (top, side, arm) = candidates[i];
        // A street lamp on a short bracket toward the road.
        let toward = -side.normalize_or_zero();
        let head = top - Vec3::Y * 1.0 + toward * 1.7;
        poles.beam(top - Vec3::Y * 1.0, head, 0.05, rgb(0x2b2f35));
        lamps.boxed(
            head - Vec3::Y * 0.12,
            Vec3::new(0.32, 0.1, 0.22),
            arm,
            rgb(0xf3e6bf),
        );
        commands.spawn((
            StreetLight,
            street_light(0.),
            Transform::from_translation(head - Vec3::Y * 0.23)
                .looking_to(Vec3::NEG_Y + toward * 0.20, Vec3::Y),
        ));
        poles.boxed(
            head + Vec3::Y * 0.05,
            Vec3::new(0.38, 0.05, 0.28),
            arm,
            rgb(0x2b2f35),
        );
    }
    let plain = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.9,
        ..default()
    });
    let lamp = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::BLACK,
        perceptual_roughness: 0.5,
        ..default()
    });
    commands.insert_resource(Lamps(lamp.clone()));
    for (soup, material) in [(poles, plain.clone()), (wires, plain), (lamps, lamp)] {
        if soup.pos.is_empty() {
            continue;
        }
        commands.spawn((
            Mesh3d(meshes.add(soup.mesh())),
            MeshMaterial3d(material),
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

/// Lamps light from dusk to dawn, and in fog by day.
pub fn glow(
    feed: Res<Feed>,
    view: Res<crate::View>,
    mut street: Query<&mut SpotLight, With<StreetLight>>,
    lamps: Option<Res<Lamps>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(lamps) = lamps else { return };
    let minute = if view.atmosphere {
        feed.view.minute
    } else {
        172 * 1440 + 660
    };
    let dark = 1. - crate::scene::day_amount(minute);
    let gloom = if view.atmosphere && feed.view.weather.fog {
        0.6
    } else {
        0.
    };
    let on = dark.max(gloom);
    // Every lamp shares this material. Writing it each frame, even unchanged,
    // would make Bevy re-prepare it every frame, so write only a real change.
    let emissive = LinearRgba::rgb(7., 5.6, 3.2) * on;
    if materials
        .get(&lamps.0)
        .is_some_and(|m| m.emissive != emissive)
        && let Some(m) = materials.get_mut(&lamps.0)
    {
        m.emissive = emissive;
    }
    let intensity = street_light(on).intensity;
    for mut light in &mut street {
        if light.intensity != intensity {
            light.intensity = intensity;
        }
    }
}
