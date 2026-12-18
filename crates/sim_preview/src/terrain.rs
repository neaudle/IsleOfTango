//! The whole island as one continuous 3D surface: the kernel's regional relief
//! drawn at world scale, blended into each settlement's detailed land plate so
//! the camera can zoom from a room to the entire island without a seam.
//! Presentation only: it reads `sim_core::geography::relief` and never writes.
#[path = "flora.rs"]
mod flora;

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
const RISE: f64 = 1.6;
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

/// Ground colour away from any settlement, and how strongly the settlement's
/// own grass shows through (1 beside a plate, 0 well away from it).
fn paint(z: f64, gap: f64) -> ([f32; 4], f32) {
    let lin = |c| color(c).to_linear();
    let mix = |a: LinearRgba, b: LinearRgba, t: f64| a.mix(&b, t.clamp(0., 1.) as f32);
    let smooth = |a: f64, b: f64, x: f64| {
        let t = ((x - a) / (b - a)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    if z < 0. {
        // Shallows: pale teal deepening into the open-sea colour.
        (
            mix(lin(0x4f9a99), lin(0x245464), -z / 60.).to_f32_array(),
            0.,
        )
    } else {
        let mut c = mix(lin(0xc5b589), lin(0x668c60), smooth(0., 16., z));
        c = mix(c, lin(0x8b9766), smooth(80., 160., z));
        c = mix(c, lin(0x92816d), smooth(320., 440., z));
        c = mix(c, lin(0x8e9094), smooth(650., 760., z));
        c = mix(c, lin(0xdee8ec), smooth(990., 1100., z));
        (c.to_f32_array(), 1. - smooth(0., 500., gap) as f32)
    }
}

/// Per-vertex inputs kept so the ground can be repainted when the season or
/// the weather moves: beside a settlement it must equal the plate's own grass
/// and wear the same wet or snow sheet, so the village never reads as a patch.
#[derive(Resource)]
pub struct GroundPaint {
    mesh: Handle<Mesh>,
    far: Vec<[f32; 4]>,
    near: Vec<f32>,
    land: Vec<bool>,
    green: Vec<f32>,
    grass: LinearRgba,
    season_mix: f32,
    wet: LinearRgba,
    dirty: bool,
}

impl GroundPaint {
    pub fn season(&mut self, grass: LinearRgba, summer: LinearRgba) {
        self.grass = grass;
        // Midsummer is the palette itself; the further the grass has moved from
        // it, the more of the island's vegetation follows.
        let d = (grass.red - summer.red).abs()
            + (grass.green - summer.green).abs()
            + (grass.blue - summer.blue).abs();
        self.season_mix = (d * 6.).clamp(0., 0.85);
        self.dirty = true;
    }
    /// The wet or snow sheet's colour with its opacity in alpha.
    pub fn weather(&mut self, wet: LinearRgba) {
        if (wet.alpha - self.wet.alpha).abs() > 1e-4 || wet.red != self.wet.red {
            self.wet = wet;
            self.dirty = true;
        }
    }
}

/// Repaint the regional ground when the season or weather sheet changed.
pub fn repaint(paint: Option<ResMut<GroundPaint>>, mut meshes: ResMut<Assets<Mesh>>) {
    let Some(mut p) = paint else { return };
    if !p.dirty {
        return;
    }
    p.dirty = false;
    let (g, w) = (p.grass, p.wet);
    let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let want = [g.red, g.green, g.blue];
    let sheet = [w.red, w.green, w.blue];
    let col: Vec<[f32; 4]> = (0..p.far.len())
        .map(|i| {
            let (f, n, v) = (p.far[i], p.near[i], p.green[i]);
            let a = if p.land[i] { w.alpha } else { 0. };
            // Vegetated land takes the season's grass hue at its own brightness
            // (the midsummer palette is already about that grass); rock, snow
            // and sea keep theirs.
            let lit = luma([f[0], f[1], f[2]]) / luma(want).max(0.01);
            let mut c = [0.; 4];
            for k in 0..3 {
                let far = f[k] + (want[k] * lit - f[k]) * v * p.season_mix;
                let v = far + (want[k] - far) * n;
                c[k] = v * (1. - a) + sheet[k] * a;
            }
            c[3] = 1.;
            c
        })
        .collect();
    if let Some(m) = meshes.get_mut(&p.mesh) {
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    }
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
        if r.outdoor && r.building == "outside" && !r.private && outside {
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
    let mut near = Vec::with_capacity(nx * ny);
    let mut land = Vec::with_capacity(nx * ny);
    let mut green = Vec::with_capacity(nx * ny);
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
            let (far, w) = paint(real, gap);
            col.push(far);
            near.push(w);
            land.push(real >= 0.);
            let st = |a: f64, b: f64, x: f64| {
                let t = ((x - a) / (b - a)).clamp(0., 1.);
                t * t * (3. - 2. * t)
            };
            green.push((st(0., 12., real) * (1. - st(320., 440., real))) as f32);
        }
    }
    flora::build(
        &mut commands,
        &mut meshes,
        &mut materials,
        &feed,
        (nx, ny),
        &pos,
        &green,
        &land,
        &plates,
        &trails,
    );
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
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col.clone())
    .with_inserted_indices(Indices::U32(idx));
    mesh.compute_smooth_normals();
    let handle = meshes.add(mesh);
    commands.insert_resource(GroundPaint {
        mesh: handle.clone(),
        far: col,
        near,
        land,
        green,
        grass: color(0x728769).to_linear(),
        season_mix: 0.,
        wet: LinearRgba::new(0., 0., 0., 0.),
        dirty: true,
    });
    commands.spawn((
        Mesh3d(handle),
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

/// The kernel's regional roads as ribbons laid on the same ground. Far out
/// their width is exaggerated so a 20 km road still reads; close in they
/// shrink to a real road's width, and they stop at a settlement's plate where
/// the village's own paths take over. Presentation only: the network comes
/// from `sim_core::geography::network`.
#[derive(Component)]
pub struct Ribbon(sim_core::geography::network::Class);

/// Ribbon width for a camera span: a believable road up close, readable afar.
fn road_width(span: f32) -> f32 {
    (span * 0.0026).clamp(6., 90.)
}

fn ribbon(feed: &Feed, class: sim_core::geography::network::Class, width: f64) -> Option<Mesh> {
    let d = &feed.data;
    let plates: Vec<f64> = d
        .settlements
        .iter()
        .map(|t| t.origin_x + d.shore_x)
        .collect();
    let mut pos: Vec<[f32; 3]> = vec![];
    let mut idx: Vec<u32> = vec![];
    for r in feed.network.routes.iter().filter(|r| r.class == class) {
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
        // Keep only the stretches outside every settlement plate.
        let outside = |q: &[f64; 3]| plates.iter().all(|c| plate_gap(*c, q[0], q[1]) > 0.);
        let mut runs: Vec<Vec<[f64; 3]>> = vec![vec![]];
        for q in &p {
            if outside(q) {
                runs.last_mut().unwrap().push(*q);
            } else if !runs.last().unwrap().is_empty() {
                runs.push(vec![]);
            }
        }
        for p in runs.iter().filter(|r| r.len() > 1) {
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
    }
    if pos.is_empty() {
        return None;
    }
    let normals = vec![[0., 1., 0.]; pos.len()];
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(idx)),
    )
}

const CLASSES: [(sim_core::geography::network::Class, f64, u32); 3] = {
    use sim_core::geography::network::Class;
    [
        (Class::Road, 1., 0xe0c07a),
        (Class::Shortcut, 0.78, 0xe0c07a),
        (Class::Track, 0.6, 0xc9a373),
    ]
};

pub fn build_roads(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    for (class, scale, shade) in CLASSES {
        let Some(mesh) = ribbon(&feed, class, road_width(34000.) as f64 * scale) else {
            continue;
        };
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
            Ribbon(class),
        ));
    }
}

/// Re-cut the ribbons when the camera has moved a noticeable step in scale.
pub fn narrow_roads(
    view: Res<crate::View>,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    ribbons: Query<(&Ribbon, &Mesh3d)>,
    mut cut: Local<Option<i32>>,
) {
    let width = road_width(view.span);
    let step = (width.ln() / 1.12f32.ln()).round() as i32;
    if *cut == Some(step) {
        return;
    }
    *cut = Some(step);
    let width = 1.12f32.powi(step) as f64;
    for (Ribbon(class), mesh) in &ribbons {
        let scale = CLASSES.iter().find(|c| c.0 == *class).map_or(1., |c| c.1);
        if let Some(m) = ribbon(&feed, *class, width * scale) {
            let _ = meshes.insert(&mesh.0, m);
        }
    }
}
