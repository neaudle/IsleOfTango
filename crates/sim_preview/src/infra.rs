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
/// Radius of the light pool a lamp throws on the road, in metres.
const POOL_RADIUS: f32 = 3.5;
/// Peak strength of the pool at its centre, fading to nothing at the rim.
const POOL_ALPHA: f32 = 0.275;

/// Whether a pole at `pole` (world x, z) gets a street lamp: only within
/// `LAMP_REACH` of a building door or a street junction.
pub(crate) fn lamp_wanted(pole: Vec2, doors: &[Vec2], junctions: &[Vec2]) -> bool {
    doors
        .iter()
        .chain(junctions)
        .any(|p| p.distance_squared(pole) <= LAMP_REACH * LAMP_REACH)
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
        let n = 8;
        let ring = |a: f32| Vec3::new(a.cos() * r, 0., a.sin() * r);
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
            self.idx.extend([top, l + 1, l]);
        }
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

/// Pool strength at fractions of the radius: full at the centre, a soft
/// shoulder halfway out and zero at the rim. Additive blending multiplies the
/// colour by this alpha, so the edge vanishes into the road.
const POOL_RINGS: [(f32, f32); 3] = [(0., 1.), (0.5, 0.35), (1., 0.)];

/// One light pool centred on `c`, as a fan with a middle ring.
fn pool(soup: &mut Soup, c: Vec3) {
    let seg = 16u32;
    let centre = soup.pos.len() as u32;
    soup.pos.push(c.to_array());
    soup.nor.push([0., 1., 0.]);
    soup.col.push([1., 1., 1., POOL_RINGS[0].1]);
    for &(r, a) in &POOL_RINGS[1..] {
        for s in 0..seg {
            let t = s as f32 / seg as f32 * std::f32::consts::TAU;
            soup.pos.push([
                c.x + t.cos() * POOL_RADIUS * r,
                c.y,
                c.z + t.sin() * POOL_RADIUS * r,
            ]);
            soup.nor.push([0., 1., 0.]);
            soup.col.push([a, a, a, a]);
        }
    }
    let (inner, outer) = (centre + 1, centre + 1 + seg);
    for s in 0..seg {
        let n = (s + 1) % seg;
        soup.idx.extend([centre, inner + n, inner + s]);
        soup.idx.extend([inner + s, inner + n, outer + n]);
        soup.idx.extend([inner + s, outer + n, outer + s]);
    }
}

#[derive(Resource)]
pub struct Lamps(Handle<StandardMaterial>, Handle<StandardMaterial>);

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let rgb = |c| color(c).to_linear().to_f32_array();
    let (mut poles, mut wires, mut lamps, mut pools) = (
        Soup::default(),
        Soup::default(),
        Soup::default(),
        Soup::default(),
    );
    let flat2 = |v: Vec3| Vec2::new(v.x, v.z);
    let doors: Vec<Vec2> = (0..feed.data.rooms.len())
        .filter_map(|j| feed.data.door(j))
        .map(|xyz| flat2(world(xyz)))
        .collect();
    let ends: Vec<Vec2> = feed
        .data
        .streets()
        .iter()
        .filter(|s| s.road)
        .flat_map(|s| [flat2(world(s.a)), flat2(world(s.b))])
        .collect();
    let junctions = junctions(&ends);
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
            let p = a.lerp(b, t) + side;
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
            if k % 2 == 1 && lamp_wanted(flat2(foot), &doors, &junctions) {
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
                // The pool of light it throws on the road: bright under the
                // lamp, fading through a middle ring to nothing at the rim.
                let gy = crate::terrain::surface(&feed.ground, head.x as f64, head.z as f64).max(0.)
                    as f32
                    + 0.5;
                pool(&mut pools, Vec3::new(head.x, gy, head.z));
                poles.boxed(
                    head + Vec3::Y * 0.05,
                    Vec3::new(0.38, 0.05, 0.28),
                    arm,
                    rgb(0x2b2f35),
                );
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
    let glow = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(1., 0.72, 0.38, 0.),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        ..default()
    });
    commands.insert_resource(Lamps(lamp.clone(), glow.clone()));
    for (soup, material) in [
        (poles, plain.clone()),
        (wires, plain),
        (lamps, lamp),
        (pools, glow),
    ] {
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
    if let Some(m) = materials.get_mut(&lamps.0) {
        m.emissive = LinearRgba::rgb(7., 5.6, 3.2) * on;
    }
    if let Some(m) = materials.get_mut(&lamps.1) {
        m.base_color = Color::linear_rgba(1., 0.72, 0.38, POOL_ALPHA * on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamp_only_near_doors() {
        let door = Vec2::new(0., 0.);
        let junction = Vec2::new(500., 0.);
        assert!(!lamp_wanted(Vec2::new(0., 100.), &[door], &[junction]));
        assert!(!lamp_wanted(Vec2::new(500., 100.), &[door], &[junction]));
        assert!(lamp_wanted(Vec2::new(20., 0.), &[door], &[junction]));
        assert!(lamp_wanted(Vec2::new(500., 20.), &[door], &[junction]));
        assert!(!lamp_wanted(Vec2::new(20., 0.), &[], &[]));
    }

    #[test]
    fn junctions_need_three_ends() {
        let ends = [
            Vec2::ZERO,
            Vec2::ZERO,
            Vec2::new(50., 0.),
            Vec2::new(50., 0.),
            Vec2::new(50., 0.2),
        ];
        assert_eq!(junctions(&ends), vec![Vec2::new(50., 0.)]);
    }

    #[test]
    fn pools_are_half_size_and_fade_to_nothing() {
        // Previously 7 m across the radius at alpha 0.55.
        assert!(POOL_RADIUS <= 7. / 2. && POOL_ALPHA <= 0.55 / 2.);
        let mut soup = Soup::default();
        pool(&mut soup, Vec3::ZERO);
        for (p, c) in soup.pos.iter().zip(&soup.col) {
            let r = Vec2::new(p[0], p[2]).length();
            assert!(r <= POOL_RADIUS + 1e-4);
            if r > POOL_RADIUS - 1e-3 {
                assert_eq!(*c, [0., 0., 0., 0.], "rim must be dark");
            }
        }
    }
}
