//! The whole island as one continuous 3D surface: the kernel's regional relief
//! drawn at world scale, blended into each settlement's detailed land plate so
//! the camera can zoom from a room to the entire island without a seam.
//! Presentation only: it reads `sim_core::geography::relief` and never writes.
use crate::Feed;
use crate::scene::{color, land_limits};
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

const X0: f64 = -11000.;
const X1: f64 = 31000.;
const Y0: f64 = -14000.;
const Y1: f64 = 12000.;
const CELL: f64 = 70.;
/// Vertical exaggeration so ridges read from a high oblique camera.
pub const RISE: f64 = 1.6;

/// Where a kernel point in relief metres (a field and the regional road out
/// to it) is drawn: on the exaggerated ground, at the road ribbon's height
/// once clear of the town's floor (kernel z 0).
pub fn on_relief(p: Vec3) -> Vec3 {
    let z = p.y.max(0.) as f64;
    Vec3::new(
        p.x,
        (z * RISE + 3.5 * (z / 2.).clamp(0., 1.)) as f32,
        p.z,
    )
}
/// Distance over which the regional ground rises from the settlement plate.
const BLEND: f64 = 700.;
const SEA_TOP: f32 = -2.7;

/// Distance from a point to the settlement's land plate (0 inside it).
fn plate_gap(coast: f64, x: f64, z: f64) -> f64 {
    let (px, pz) = (x - coast, z);
    // Distance to the vertical extent first, then to the section's x limits.
    let zc = pz.clamp(-278., 1063.);
    let dz = pz - zc;
    let (l, r) = land_limits(zc as f32).map_or((0., 0.), |(l, r)| (l as f64, r as f64));
    let dx = (l - px).max(px - r).max(0.);
    dx.hypot(dz)
}

fn paint(z: f64, gap: f64) -> [f32; 4] {
    let lin = |c| color(c).to_linear();
    let mix = |a: LinearRgba, b: LinearRgba, t: f64| a.mix(&b, t.clamp(0., 1.) as f32);
    let smooth = |a: f64, b: f64, x: f64| {
        let t = ((x - a) / (b - a)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let c = if z < 0. {
        // Shallows: pale teal deepening into the open-sea colour.
        mix(lin(0x4f9a99), lin(0x245464), -z / 60.)
    } else {
        let mut c = mix(lin(0xc5b589), lin(0x668c60), smooth(0., 16., z));
        c = mix(c, lin(0x8b9766), smooth(80., 160., z));
        c = mix(c, lin(0x92816d), smooth(320., 440., z));
        c = mix(c, lin(0x8e9094), smooth(650., 760., z));
        c = mix(c, lin(0xdee8ec), smooth(990., 1100., z));
        // Beside a settlement the ground matches its detailed land plate.
        mix(lin(0x728769), c, smooth(0., 500., gap)).mix(&c, 0.0)
    };
    c.to_f32_array()
}

#[derive(Component)]
pub struct Ground;

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let d = &feed.data;
    let seed = feed.seed;
    let plates: Vec<f64> = d
        .settlements
        .iter()
        .map(|t| t.origin_x + d.shore_x)
        .collect();
    // Wild places outside the plates, and the walks that reach them: the ground
    // under these is kept level and dry so the road and the people stand on it.
    let mut trails: Vec<[Vec2; 2]> = Vec::new();
    for (j, r) in d.rooms.iter().enumerate() {
        let c = Vec2::new(r.x as f32, r.y as f32);
        let outside = plates.iter().all(|p| plate_gap(*p, r.x, r.y) > 0.);
        // A field is reached by the regional road, which is drawn as a road:
        // the ground stays as the relief made it.
        let field = d.field_resource(j).is_some();
        if r.outdoor && r.building == "outside" && !r.private && outside && !field {
            let leg = d.leg(r.parent, j);
            let mut last = None;
            for k in 0..=48 {
                let [x, y, _] = leg.sample(k as f64 / 48.).0;
                let q = Vec2::new(x as f32, y as f32);
                if let Some(l) = last {
                    trails.push([l, q]);
                }
                last = Some(q);
            }
            trails.push([c, c]);
        }
    }
    let (nx, ny) = (
        ((X1 - X0) / CELL) as usize + 1,
        ((Y1 - Y0) / CELL) as usize + 1,
    );
    let mut pos = Vec::with_capacity(nx * ny);
    let mut col = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            let (x, z) = (X0 + i as f64 * CELL, Y0 + j as f64 * CELL);
            let gap = plates
                .iter()
                .map(|c| plate_gap(*c, x, z))
                .fold(f64::MAX, f64::min);
            let at = Vec2::new(x as f32, z as f32);
            let way = trails
                .iter()
                .map(|[a, b]| {
                    let v = *b - *a;
                    let t = ((at - *a).dot(v) / v.length_squared().max(1e-6)).clamp(0., 1.);
                    at.distance(*a + v * t) as f64
                })
                .fold(f64::MAX, f64::min);
            let dry = gap == 0. || way <= 45.;
            // The relief has detail finer than the grid: average a few samples so
            // it reads as smooth ground, not as aliased ridges.
            let h = CELL;
            let mut sum = 0.;
            for (u, v) in [-1., 0., 1.]
                .iter()
                .flat_map(|u| [-1., 0., 1.].map(|v| (*u, v)))
            {
                sum += sim_core::geography::relief(seed, x + u * h, z + v * h);
            }
            let real = sum / 9.;
            let real = if dry { real.max(2.) } else { real };
            let gap = gap.min((way - 45.).max(0.) * 2.7);
            let y = if real < 0. {
                // Water stays under the sea slab; only the shallows show.
                if real > -60. {
                    SEA_TOP as f64 + 0.15
                } else {
                    -4.
                }
            } else {
                let s = if dry { 0. } else { (gap / BLEND).clamp(0., 1.) };
                let s = s * s * (3. - 2. * s);
                // Hidden just under the plate, then rising to the real relief.
                -0.6 + (real * RISE + 0.6) * s
            };
            pos.push([x as f32, y as f32, z as f32]);
            col.push(paint(real, gap));
        }
    }
    let mut idx = Vec::with_capacity((nx - 1) * (ny - 1) * 6);
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let a = (j * nx + i) as u32;
            let (b, c, e) = (a + 1, a + nx as u32, a + nx as u32 + 1);
            idx.extend([a, c, b, b, c, e]);
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(Indices::U32(idx));
    mesh.compute_smooth_normals();
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.92,
            ..default()
        })),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
        Ground,
    ));
}

/// The kernel's regional roads as ribbons laid on the same ground. Widths are
/// exaggerated so a 20 km road still reads from the island-wide camera.
/// Presentation only: the network comes from `sim_core::geography::network`.
pub fn build_roads(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    use sim_core::geography::network::Class;
    let net = &feed.network;
    for (class, width, shade) in [
        (Class::Road, 90., 0xe0c07a),
        (Class::Shortcut, 70., 0xe0c07a),
        (Class::Track, 55., 0xc9a373),
    ] {
        let mut pos: Vec<[f32; 3]> = vec![];
        let mut idx: Vec<u32> = vec![];
        for r in net.routes.iter().filter(|r| r.class == class) {
            // Smooth the lattice's diagonal steps so the ribbon curves.
            let mut p: Vec<[f64; 3]> = r.points.clone();
            for _ in 0..3 {
                let q = p.clone();
                for k in 1..q.len() - 1 {
                    for a in 0..3 {
                        p[k][a] = 0.25 * q[k - 1][a] + 0.5 * q[k][a] + 0.25 * q[k + 1][a];
                    }
                }
            }
            let base = pos.len() as u32;
            for k in 0..p.len() {
                let (a, b) = (p[k.saturating_sub(1)], p[(k + 1).min(p.len() - 1)]);
                let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
                let n = dx.hypot(dz).max(1e-6);
                let (nx, nz) = (-dz / n * width / 2., dx / n * width / 2.);
                let y = (p[k][2].max(2.) * RISE + 3.5) as f32;
                pos.push([(p[k][0] + nx) as f32, y, (p[k][1] + nz) as f32]);
                pos.push([(p[k][0] - nx) as f32, y, (p[k][1] - nz) as f32]);
                if k + 1 < p.len() {
                    let i = base + 2 * k as u32;
                    idx.extend([i, i + 2, i + 1, i + 1, i + 2, i + 3]);
                }
            }
        }
        if pos.is_empty() {
            continue;
        }
        let normals = vec![[0., 1., 0.]; pos.len()];
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(idx));
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color(shade),
                perceptual_roughness: 1.,
                ..default()
            })),
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}
