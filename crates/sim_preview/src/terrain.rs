//! The whole island as one continuous 3D surface: the kernel's regional relief
//! drawn at world scale, blended into each settlement's detailed land plate so
//! the camera can zoom from a room to the entire island without a seam.
//! Presentation only: it reads `sim_core::geography::relief` and never writes.
#[path = "flora.rs"]
mod flora;

use crate::Feed;
use crate::scene::color;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use rayon::prelude::*;

/// Metres one repeat of the ground detail texture covers.
const TILE: f32 = 48.;
const X0: f64 = -11000.;
const X1: f64 = 31000.;
const Y0: f64 = -14000.;
const Y1: f64 = 12000.;
const CELL: f64 = 40.;

fn lattice(ix: i64, iz: i64, period: i64, salt: i64) -> f32 {
    hash2(
        ix.rem_euclid(period) + salt * 131,
        iz.rem_euclid(period) + salt * 977,
    ) as f32
}
/// Value noise that tiles every `period` lattice cells.
fn tile_noise(x: f32, z: f32, period: i64, salt: i64) -> f32 {
    let (ix, iz) = (x.floor(), z.floor());
    let (fx, fz) = (x - ix, z - iz);
    let (u, v) = (fx * fx * (3. - 2. * fx), fz * fz * (3. - 2. * fz));
    let (ix, iz) = (ix as i64, iz as i64);
    let a = lattice(ix, iz, period, salt)
        + (lattice(ix + 1, iz, period, salt) - lattice(ix, iz, period, salt)) * u;
    let b = lattice(ix, iz + 1, period, salt)
        + (lattice(ix + 1, iz + 1, period, salt) - lattice(ix, iz + 1, period, salt)) * u;
    a + (b - a) * v
}

/// A tileable, mip-mapped detail texture: tussock speckle, moss and peat
/// mottling, gravel flecks. Multiplies the ground's vertex colours, so its
/// mean is near white and it adds contrast without changing the palette.
pub fn detail_texture() -> Image {
    const N: usize = 512;
    let mut level: Vec<[f32; 3]> = Vec::with_capacity(N * N);
    for j in 0..N {
        for i in 0..N {
            let (u, v) = (i as f32 / N as f32, j as f32 / N as f32);
            let n =
                |cells: i64, salt: i64| tile_noise(u * cells as f32, v * cells as f32, cells, salt);
            let broad = n(4, 1) - 0.5;
            let patch = n(11, 2) - 0.5;
            let clump = n(38, 3) - 0.5;
            let fine = n(120, 4) - 0.5;
            let grit = n(256, 5) - 0.5;
            let l = 1. + broad * 0.32 + patch * 0.34 + clump * 0.38 + fine * 0.3 + grit * 0.18;
            // Warmer on the clump crowns, cooler and greener in the hollows.
            let warm = (clump + patch * 0.6).clamp(-0.5, 0.5);
            let dark = smooth(0.62, 0.8, n(9, 6) as f64) as f32 * 0.22;
            let spot = smooth(0.8, 0.9, n(200, 7) as f64) as f32 * 0.35;
            let l = (l - dark).max(0.35);
            let rgb = [
                (l * (1. + warm * 0.22) + spot * 0.3).clamp(0., 1.6),
                (l * (1. + warm * 0.04) + spot * 0.3).clamp(0., 1.6),
                (l * (1. - warm * 0.28) + spot * 0.25).clamp(0., 1.6),
            ];
            level.push(rgb);
        }
    }
    let mut data: Vec<u8> = vec![];
    let mut size = N;
    let mut levels = 0;
    loop {
        for p in &level {
            for c in p {
                // The texture is stored sRGB: map the linear multiplier 0..1.6 into 0..1 first.
                data.push((c / 1.6 * 255.).clamp(0., 255.) as u8);
            }
            data.push(255);
        }
        levels += 1;
        if size == 1 {
            break;
        }
        let half = size / 2;
        let mut next = Vec::with_capacity(half * half);
        for j in 0..half {
            for i in 0..half {
                let mut acc = [0.; 3];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = level[(2 * j + dy) * size + 2 * i + dx];
                    for k in 0..3 {
                        acc[k] += p[k] * 0.25;
                    }
                }
                next.push(acc);
            }
        }
        level = next;
        size = half;
    }
    let mut image = Image::new(
        Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data[..N * N * 4].to_vec(),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    // Bevy checks only the base level on creation; the rest of the chain follows.
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

fn hash2(ix: i64, iz: i64) -> f64 {
    let mut v =
        (ix as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ (iz as u64).wrapping_mul(0xd1b54a32d192ed03);
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((v ^ (v >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}
fn vnoise(x: f64, z: f64) -> f64 {
    let (ix, iz) = (x.floor(), z.floor());
    let (fx, fz) = (x - ix, z - iz);
    let (ux, uz) = (fx * fx * (3. - 2. * fx), fz * fz * (3. - 2. * fz));
    let (ix, iz) = (ix as i64, iz as i64);
    let a = hash2(ix, iz) + (hash2(ix + 1, iz) - hash2(ix, iz)) * ux;
    let b = hash2(ix, iz + 1) + (hash2(ix + 1, iz + 1) - hash2(ix, iz + 1)) * ux;
    a + (b - a) * uz
}
fn fbm(x: f64, z: f64, octaves: u32) -> f64 {
    let (mut sum, mut amp, mut f, mut norm) = (0., 1., 1., 0.);
    for k in 0..octaves {
        sum += amp * vnoise(x * f + k as f64 * 17.3, z * f - k as f64 * 9.1);
        norm += amp;
        amp *= 0.5;
        f *= 2.03;
    }
    sum / norm
}
fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Fine relief the kernel's coarse field lacks: rolling tundra, drainage
/// gullies and ridged spurs on the hills. Shore and every settlement's levelled
/// ground are left alone, and the wavelengths stay over three mesh cells so the
/// road ribbons that sample the same function stay on the drawn surface.
fn detail(x: f64, z: f64, h: f64, gap: f64) -> f64 {
    let land = smooth(3., 40., h);
    let hills = smooth(30., 260., h);
    let away = smooth(120., 700., gap);
    let ridged = 1. - (2. * fbm(x / 420., z / 420., 3) - 1.).abs();
    let rolling = fbm(x / 170., z / 170., 2) - 0.5;
    (rolling * 9. + (ridged - 0.45) * 55. * hills * hills) * land * away
}

static HARBOURS: std::sync::OnceLock<Vec<f64>> = std::sync::OnceLock::new();

/// The hand-placed piers (`scene::setup`) stand 113 m out from their quay at
/// z = 370. The kernel's ground has no slip there, so the preview digs one:
/// a flat-bottomed basin under the pier's seaward 95 m, with banks rising to the quay.
/// Presentation only; nobody walks on the seabed.
pub fn dig_harbours(origins: &[f64]) {
    let _ = HARBOURS.set(origins.to_vec());
}

fn basin(x: f64, z: f64) -> f64 {
    let Some(origins) = HARBOURS.get() else {
        return 0.;
    };
    let mut depth = 0.;
    for &ox in origins {
        // Interior rectangle, then a 16 m bank; `patches` meshes it finely.
        let dx = ((x - (ox - 62.5)).abs() - 47.5).max(0.);
        let dz = ((z - 370.).abs() - 24.).max(0.);
        let d = dx.hypot(dz);
        depth = f64::max(depth, 1. - smooth(0., 16., d));
    }
    depth
}

/// A finely meshed window of ground (2.5 m cells) cut into the 40 m island
/// mesh around each harbour, aligned to the coarse lattice so its border
/// follows the coarse mesh's edges exactly.
pub struct Patch {
    /// Lattice index range replaced in the coarse mesh (cells i0..i1, j0..j1).
    pub i0: usize,
    pub i1: usize,
    pub j0: usize,
    pub j1: usize,
    pub x0: f64,
    pub z0: f64,
    pub na: usize,
    pub nb: usize,
    pub h: Vec<f64>,
}
pub const PATCH_STEP: f64 = 2.5;
const SUB: usize = (CELL / PATCH_STEP) as usize;

pub fn patches(g: &sim_core::geography::ground::Ground) -> Vec<Patch> {
    let Some(origins) = HARBOURS.get() else {
        return vec![];
    };
    origins
        .iter()
        .map(|&ox| {
            let i0 = ((ox - 200. - X0) / CELL).floor() as usize;
            let i1 = ((ox + 20. - X0) / CELL).ceil() as usize;
            let j0 = ((300. - Y0) / CELL).floor() as usize;
            let j1 = ((440. - Y0) / CELL).ceil() as usize;
            let (na, nb) = ((i1 - i0) * SUB, (j1 - j0) * SUB);
            let (x0, z0) = (X0 + i0 as f64 * CELL, Y0 + j0 as f64 * CELL);
            let lattice =
                |i: usize, j: usize| surface(g, X0 + i as f64 * CELL, Y0 + j as f64 * CELL);
            let mut h = Vec::with_capacity((na + 1) * (nb + 1));
            for b in 0..=nb {
                for a in 0..=na {
                    let (x, z) = (x0 + a as f64 * PATCH_STEP, z0 + b as f64 * PATCH_STEP);
                    let edge = a == 0 || b == 0 || a == na || b == nb;
                    h.push(if edge {
                        // Linear along the coarse mesh's own edge.
                        let (ci, cj) = (a / SUB, b / SUB);
                        let (fx, fz) =
                            ((a % SUB) as f64 / SUB as f64, (b % SUB) as f64 / SUB as f64);
                        let (ci1, cj1) = (
                            (ci + (fx > 0.) as usize).min(i1 - i0),
                            (cj + (fz > 0.) as usize).min(j1 - j0),
                        );
                        let (p00, p10) = (lattice(i0 + ci, j0 + cj), lattice(i0 + ci1, j0 + cj));
                        let (p01, p11) = (lattice(i0 + ci, j0 + cj1), lattice(i0 + ci1, j0 + cj1));
                        (p00 * (1. - fx) + p10 * fx) * (1. - fz) + (p01 * (1. - fx) + p11 * fx) * fz
                    } else {
                        surface(g, x, z)
                    });
                }
            }
            Patch {
                i0,
                i1,
                j0,
                j1,
                x0,
                z0,
                na,
                nb,
                h,
            }
        })
        .collect()
}

/// The one surface everything on the island stands on: the kernel's ground
/// plus the preview's fine relief and the pier slips.
pub fn surface(g: &sim_core::geography::ground::Ground, x: f64, z: f64) -> f64 {
    let h = g.height(x, z);
    let b = basin(x, z);
    let h = if b > 0. { h + (-7. - h) * b } else { h };
    if h < 3. {
        return h;
    }
    h + detail(x, z, h, g.gap(x, z))
}

/// Ground colour from height, slope, moisture and patchwork noise: dark
/// volcanic shingle at the tide line, mossy and ochre tundra in mosaics, wet
/// peat in hollows, bare basalt on steep faces and scree, snow on the summits.
fn paint(x: f64, z: f64, h: f64, slope: f64, gap: f64) -> ([f32; 4], f32) {
    let lin = |c| color(c).to_linear();
    let mix = |a: LinearRgba, b: LinearRgba, t: f64| a.mix(&b, t.clamp(0., 1.) as f32);
    if h < 0. {
        // Shallows: pale teal deepening into the open-sea colour.
        return (
            mix(lin(0x4f9a99), lin(0x245464), -h / 60.).to_f32_array(),
            0.,
        );
    }
    let patch = fbm(x / 55., z / 55., 3);
    let broad = fbm(x / 600. + 40., z / 600., 2);
    let fine = vnoise(x / 9., z / 9.);
    // Tide line: dark shingle and black sand rather than holiday gold.
    let mut c = mix(lin(0x5d5a52), lin(0x7c7a6c), fine);
    // Tundra mosaic.
    let moss = mix(lin(0x4f7a42), lin(0x7d9448), patch);
    let ochre = mix(lin(0x9a9552), lin(0x7c7a42), fine);
    let tundra = mix(
        moss,
        ochre,
        smooth(0.45, 0.7, broad * 0.8 + patch * 0.4 - 0.1),
    );
    let peat = lin(0x4a4a34);
    let tundra = mix(
        tundra,
        peat,
        smooth(0.62, 0.8, vnoise(x / 130. + 9., z / 130.)) * 0.7,
    );
    c = mix(c, tundra, smooth(0.6, 3.0, h));
    // Upland heath fades to brown fell and grey stone with height.
    c = mix(
        c,
        mix(lin(0x7f7a52), lin(0x6c6a4f), patch),
        smooth(120., 260., h),
    );
    c = mix(
        c,
        mix(lin(0x625f58), lin(0x7a7468), fine),
        smooth(330., 480., h),
    );
    // Steep faces show bare basalt and scree.
    let rock = mix(lin(0x4b4b4e), lin(0x6b665d), fine);
    c = mix(c, rock, smooth(0.38, 0.7, slope + (patch - 0.5) * 0.25));
    // Snow on the high ground, deeper in the hollows.
    let snow = smooth(760., 980., h + (patch - 0.5) * 120. - slope * 160.);
    c = mix(c, lin(0xe4edf0), snow);
    // Everything gets a faint wash of local mottling.
    let m = 0.92 + 0.16 * vnoise(x / 3.3, z / 3.3);
    c = LinearRgba::new(c.red * m as f32, c.green * m as f32, c.blue * m as f32, 1.);
    (c.to_f32_array(), 1. - smooth(0., 500., gap) as f32)
}

/// Per-vertex inputs kept so the ground can be repainted when the season or
/// the weather moves: beside a settlement it must equal the plate's own grass
/// and wear the same wet or snow sheet, so the village never reads as a patch.
#[derive(Resource)]
pub struct GroundPaint {
    layers: Vec<Layer>,
    grass: LinearRgba,
    season_mix: f32,
    wet: LinearRgba,
    dirty: bool,
}

struct Layer {
    mesh: Handle<Mesh>,
    far: Vec<[f32; 4]>,
    near: Vec<f32>,
    land: Vec<bool>,
    green: Vec<f32>,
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
    let season_mix = p.season_mix;
    for layer in &p.layers {
        // Every vertex is independent; `collect` keeps index order.
        let col: Vec<[f32; 4]> = (0..layer.far.len())
            .into_par_iter()
            .map(|i| {
                let (f, n, v) = (layer.far[i], layer.near[i], layer.green[i]);
                let a = if layer.land[i] { w.alpha } else { 0. };
                // Vegetated land takes the season's grass hue at its own brightness
                // (the midsummer palette is already about that grass); rock, snow
                // and sea keep theirs.
                let lit = luma([f[0], f[1], f[2]]) / luma(want).max(0.01);
                let mut c = [0.; 4];
                for k in 0..3 {
                    let far = f[k] + (want[k] * lit - f[k]) * v * season_mix;
                    let v = far + (want[k] - far) * n;
                    c[k] = v * (1. - a) + sheet[k] * a;
                }
                c[3] = 1.;
                c
            })
            .collect();
        if let Some(m) = meshes.get_mut(&layer.mesh) {
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
        }
    }
}

#[derive(Component)]
pub struct Ground;

/// Ground gap and drawn surface height at every lattice vertex of rows
/// `0..ny`, sampled a row per task and joined in row-major order.
fn sample_rows(
    ground: &sim_core::geography::ground::Ground,
    nx: usize,
    ny: usize,
) -> (Vec<f64>, Vec<f64>) {
    let rows: Vec<(Vec<f64>, Vec<f64>)> = (0..ny)
        .into_par_iter()
        .map(|j| {
            let mut heights = Vec::with_capacity(nx);
            let mut gaps = Vec::with_capacity(nx);
            for i in 0..nx {
                let (x, z) = (X0 + i as f64 * CELL, Y0 + j as f64 * CELL);
                gaps.push(ground.gap(x, z));
                heights.push(surface(ground, x, z));
            }
            (heights, gaps)
        })
        .collect();
    let mut heights = Vec::with_capacity(nx * ny);
    let mut gaps = Vec::with_capacity(nx * ny);
    for (h, g) in rows {
        heights.extend(h);
        gaps.extend(g);
    }
    (heights, gaps)
}

/// Per-vertex attributes of the coarse island mesh, row-major.
struct Painted {
    pos: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    near: Vec<f32>,
    land: Vec<bool>,
    green: Vec<f32>,
}

/// Position, colour, settlement blend, land flag and vegetation weight of
/// every vertex, a row per task over the finished `heights`.
fn paint_rows(
    heights: &[f64],
    gaps: &[f64],
    nx: usize,
    ny: usize,
    holes: &[(usize, usize, usize, usize)],
) -> Painted {
    let rows: Vec<Painted> = (0..ny)
        .into_par_iter()
        .map(|j| {
            let mut r = Painted {
                pos: Vec::with_capacity(nx),
                col: Vec::with_capacity(nx),
                near: Vec::with_capacity(nx),
                land: Vec::with_capacity(nx),
                green: Vec::with_capacity(nx),
            };
            for i in 0..nx {
                let (x, z) = (X0 + i as f64 * CELL, Y0 + j as f64 * CELL);
                let k = j * nx + i;
                let h = heights[k];
                // Deep water stays under the sea; only the shallows show.
                let y = h.max(-80.);
                r.pos.push([x as f32, y as f32, z as f32]);
                let at = |di: isize, dj: isize| {
                    let (a, b) = (
                        (i as isize + di).clamp(0, nx as isize - 1) as usize,
                        (j as isize + dj).clamp(0, ny as isize - 1) as usize,
                    );
                    heights[b * nx + a]
                };
                let slope = ((at(1, 0) - at(-1, 0)).hypot(at(0, 1) - at(0, -1))) / (2. * CELL);
                let gap = gaps[k];
                // The sea's surface sits just under the datum, so ground between
                // the two is wet beach, not water.
                let (far, w) = paint(x, z, h + 2.7, slope, gap);
                r.col.push(far);
                r.near.push(w);
                let cut = holes
                    .iter()
                    .any(|&(i0, i1, j0, j1)| (i0..=i1).contains(&i) && (j0..=j1).contains(&j));
                r.land.push(h > -2.7 && !cut);
                r.green.push(
                    (smooth(2.7, 8., h + 2.7)
                        * (1. - smooth(320., 440., h))
                        * (1. - smooth(0.45, 0.8, slope))) as f32,
                );
            }
            r
        })
        .collect();
    let mut out = Painted {
        pos: Vec::with_capacity(nx * ny),
        col: Vec::with_capacity(nx * ny),
        near: Vec::with_capacity(nx * ny),
        land: Vec::with_capacity(nx * ny),
        green: Vec::with_capacity(nx * ny),
    };
    for r in rows {
        out.pos.extend(r.pos);
        out.col.extend(r.col);
        out.near.extend(r.near);
        out.land.extend(r.land);
        out.green.extend(r.green);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_ground() -> sim_core::geography::ground::Ground {
        // As `Feed::at` builds it: the scenario's content after `Sim::new`.
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        sim_core::geography::ground::Ground::new(42, &sim.state().data)
    }

    #[test]
    fn terrain_rows_parallel_sampling_equals_sequential() {
        let ground = feed_ground();
        let nx = ((X1 - X0) / CELL) as usize + 1;
        // A band of rows reaching from the open sea onto the southern coast.
        let ny = 6;
        let (heights, gaps) = sample_rows(&ground, nx, ny);
        let (mut want_h, mut want_g) = (vec![], vec![]);
        for j in 0..ny {
            for i in 0..nx {
                let (x, z) = (X0 + i as f64 * CELL, Y0 + j as f64 * CELL);
                want_g.push(ground.gap(x, z));
                want_h.push(surface(&ground, x, z));
            }
        }
        assert_eq!(heights.len(), nx * ny);
        assert_eq!(gaps.len(), nx * ny);
        for k in 0..nx * ny {
            assert_eq!(heights[k].to_bits(), want_h[k].to_bits(), "height at {k}");
            assert_eq!(gaps[k].to_bits(), want_g[k].to_bits(), "gap at {k}");
        }
    }

    fn synthetic(x: f64, z: f64) -> f64 {
        // A tilted plane with a gentle bump; water below x = -50.
        if x < -50. {
            -3.
        } else {
            20. + 0.12 * x - 0.08 * z + 2. * (x / 40.).sin()
        }
    }

    fn synthetic_paths() -> Paths {
        let route: Vec<[f64; 3]> = (0..40)
            .map(|i| [i as f64 * 3., 10. + (i as f64 * 0.2).sin() * 6., 0.])
            .collect();
        Paths(vec![(
            sim_core::geography::network::Class::Road,
            vec![lay_with(&route, &synthetic)],
        )])
    }

    #[test]
    fn road_recut_edge_heights_match_per_edge_sampling() {
        let paths = synthetic_paths();
        let class = sim_core::geography::network::Class::Road;
        for width in [2., 5., 12.] {
            let mesh = ribbon(&paths, class, width).unwrap();
            let pos = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .to_vec();
            let pts = &paths.0[0].1[0];
            assert_eq!(pos.len(), pts.len() * 2);
            let lift = 0.45 + width * 0.05;
            for (k, pt) in pts.iter().enumerate() {
                for side in 0..2 {
                    let v = pos[2 * k + side];
                    let h = synthetic(v[0] as f64, v[2] as f64);
                    let want = if h >= 0. {
                        h.max(pt.pos[2] - 0.6)
                    } else {
                        pt.pos[2]
                    };
                    let got = v[1] as f64 - lift;
                    assert!(
                        (got - want).abs() < 0.15,
                        "w{width} k{k} s{side}: {got} vs {want}"
                    );
                }
            }
        }
    }

    #[test]
    fn road_recut_second_request_reuses_cached_handle() {
        let paths = synthetic_paths();
        let class = sim_core::geography::network::Class::Road;
        let mut meshes = Assets::<Mesh>::default();
        let mut cache = RoadMeshes::default();
        let a = cache.get(&paths, &mut meshes, class, 10).unwrap();
        let b = cache.get(&paths, &mut meshes, class, 12).unwrap();
        let n = meshes.len();
        let a2 = cache.get(&paths, &mut meshes, class, 10).unwrap();
        let b2 = cache.get(&paths, &mut meshes, class, 12).unwrap();
        assert_eq!(a, a2);
        assert_eq!(b, b2);
        assert_ne!(a, b);
        assert_eq!(meshes.len(), n);
    }

    #[test]
    fn terrain_rows_paint_keeps_row_major_order() {
        let ground = feed_ground();
        let (nx, ny) = (40, 5);
        let (heights, gaps) = sample_rows(&ground, nx, ny);
        let holes = [(3, 5, 1, 2)];
        let got = paint_rows(&heights, &gaps, nx, ny, &holes);
        assert_eq!(got.pos.len(), nx * ny);
        for j in 0..ny {
            for i in 0..nx {
                let k = j * nx + i;
                let (x, z) = (X0 + i as f64 * CELL, Y0 + j as f64 * CELL);
                let h = heights[k];
                assert_eq!(got.pos[k], [x as f32, h.max(-80.) as f32, z as f32]);
                let at = |di: isize, dj: isize| {
                    let (a, b) = (
                        (i as isize + di).clamp(0, nx as isize - 1) as usize,
                        (j as isize + dj).clamp(0, ny as isize - 1) as usize,
                    );
                    heights[b * nx + a]
                };
                let slope = ((at(1, 0) - at(-1, 0)).hypot(at(0, 1) - at(0, -1))) / (2. * CELL);
                let (far, w) = paint(x, z, h + 2.7, slope, gaps[k]);
                assert_eq!(got.col[k], far);
                assert_eq!(got.near[k].to_bits(), w.to_bits());
                let hole = (3..=5).contains(&i) && (1..=2).contains(&j);
                assert_eq!(got.land[k], h > -2.7 && !hole);
            }
        }
    }
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    feed: Res<Feed>,
) {
    let ground = &feed.ground;
    let (nx, ny) = (
        ((X1 - X0) / CELL) as usize + 1,
        ((Y1 - Y0) / CELL) as usize + 1,
    );
    let holes: Vec<(usize, usize, usize, usize)> = patches(ground)
        .iter()
        .map(|p| (p.i0, p.i1, p.j0, p.j1))
        .collect();
    let (heights, gaps) = sample_rows(ground, nx, ny);
    let Painted {
        pos,
        col,
        near,
        land,
        green,
    } = paint_rows(&heights, &gaps, nx, ny, &holes);
    flora::build(
        &mut commands,
        &mut meshes,
        &mut materials,
        &feed,
        (nx, ny),
        &pos,
        &green,
        &land,
    );
    let uv: Vec<[f32; 2]> = pos.iter().map(|p| [p[0] / TILE, p[2] / TILE]).collect();
    let cuts = patches(ground);
    let mut idx = Vec::with_capacity((nx - 1) * (ny - 1) * 6);
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            if cuts
                .iter()
                .any(|p| (p.i0..p.i1).contains(&i) && (p.j0..p.j1).contains(&j))
            {
                continue;
            }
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
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(idx));
    mesh.compute_smooth_normals();
    let handle = meshes.add(mesh);
    let material = materials.add(StandardMaterial {
        // The detail texture stores its multiplier divided by 1.6.
        base_color: Color::linear_rgb(1.6, 1.6, 1.6),
        base_color_texture: Some(images.add(detail_texture())),
        perceptual_roughness: 0.92,
        ..default()
    });
    let mut layers = vec![Layer {
        mesh: handle.clone(),
        far: col,
        near,
        land,
        green,
    }];
    for p in &cuts {
        let (w, d) = (p.na + 1, p.nb + 1);
        let at = |a: isize, b: isize| {
            p.h[(b.clamp(0, d as isize - 1) as usize) * w + a.clamp(0, w as isize - 1) as usize]
        };
        let (mut pos, mut col, mut near, mut land, mut green) =
            (vec![], vec![], vec![], vec![], vec![]);
        for b in 0..d {
            for a in 0..w {
                let (x, z) = (p.x0 + a as f64 * PATCH_STEP, p.z0 + b as f64 * PATCH_STEP);
                let h = at(a as isize, b as isize);
                pos.push([x as f32, h.max(-80.) as f32, z as f32]);
                let (ai, bi) = (a as isize, b as isize);
                let slope = (at(ai + 1, bi) - at(ai - 1, bi))
                    .hypot(at(ai, bi + 1) - at(ai, bi - 1))
                    / (2. * PATCH_STEP);
                let (far, n) = paint(x, z, h + 2.7, slope, ground.gap(x, z));
                col.push(far);
                near.push(n);
                land.push(h > -2.7);
                green.push((smooth(2.7, 8., h + 2.7) * (1. - smooth(0.45, 0.8, slope))) as f32);
            }
        }
        let mut idx = vec![];
        for b in 0..d - 1 {
            for a in 0..w - 1 {
                let i = (b * w + a) as u32;
                let (j, k, l) = (i + 1, i + w as u32, i + w as u32 + 1);
                idx.extend([i, k, j, j, k, l]);
            }
        }
        let uv: Vec<[f32; 2]> = pos
            .iter()
            .map(|p: &[f32; 3]| [p[0] / TILE, p[2] / TILE])
            .collect();
        let mut m = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx));
        m.compute_smooth_normals();
        let mh = meshes.add(m);
        commands.spawn((
            Mesh3d(mh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
            Ground,
        ));
        layers.push(Layer {
            mesh: mh,
            far: col,
            near,
            land,
            green,
        });
    }
    commands.insert_resource(GroundPaint {
        layers,
        grass: color(0x728769).to_linear(),
        season_mix: 0.,
        wet: LinearRgba::new(0., 0., 0., 0.),
        dirty: true,
    });
    commands.spawn((
        Mesh3d(handle),
        MeshMaterial3d(material),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
        Ground,
    ));
}

/// The kernel's road network as ribbons laid on the one ground. Far out their
/// width is exaggerated so a 20 km road still reads; close in they shrink to a
/// real road's width. Streets inside a settlement and trails far from one are
/// drawn by the same code (`scene::build_roads`) and widen the same way.
/// Presentation only: the network comes from `sim_core::geography::network`.
#[derive(Component)]
pub struct Ribbon(sim_core::geography::network::Class);

/// The smoothed routes with their heights on the ground, kept so a re-cut for a
/// new zoom does not sample the relief again.
#[derive(Resource)]
pub struct Paths(Vec<(sim_core::geography::network::Class, Vec<Vec<Pt>>)>);

/// One densified route point with all a ribbon of any width needs, so a re-cut
/// is arithmetic only: the unit side normal and the ground's cross slope.
#[derive(Clone, Copy, Debug)]
pub struct Pt {
    /// x, z and the laid height (ground on land, deck height over water).
    pos: [f64; 3],
    /// Unit normal to the left of travel, in x, z.
    n: [f64; 2],
    /// Ground height under the centreline (negative over water).
    ground: f64,
    /// Ground rise per metre of offset along `n` on the +/- side; `None` where
    /// that side is water, so the deck height stands.
    slope: [Option<f64>; 2],
}

/// Offset at which the cross slope is sampled when the route is built.
const SLOPE_REACH: f64 = 3.;

/// Meshes already cut, by (class, width step), so zooming back and forth over
/// the same steps builds nothing new.
#[derive(Resource, Default)]
pub struct RoadMeshes(std::collections::HashMap<(u8, i32), Handle<Mesh>>);

impl RoadMeshes {
    /// The mesh for `class` at width step `step` (`1.12^step` metres, scaled by
    /// the class), cutting and adding it only the first time.
    fn get(
        &mut self,
        paths: &Paths,
        meshes: &mut Assets<Mesh>,
        class: sim_core::geography::network::Class,
        step: i32,
    ) -> Option<Handle<Mesh>> {
        let key = (class as u8, step);
        if let Some(h) = self.0.get(&key) {
            return Some(h.clone());
        }
        let scale = CLASSES.iter().find(|c| c.0 == class).map_or(1., |c| c.1);
        let mesh = ribbon(paths, class, 1.12f64.powi(step) * scale)?;
        let handle = meshes.add(mesh);
        self.0.insert(key, handle.clone());
        Some(handle)
    }
}

/// Ribbon width for a camera span: a believable road up close, readable afar.
pub fn road_width(span: f32) -> f32 {
    (span * 0.0026).clamp(0., 90.)
}

fn ribbon(paths: &Paths, class: sim_core::geography::network::Class, width: f64) -> Option<Mesh> {
    let mut pos: Vec<[f32; 3]> = vec![];
    let mut idx: Vec<u32> = vec![];
    for (c, routes) in &paths.0 {
        if *c != class {
            continue;
        }
        for p in routes {
            let base = pos.len() as u32;
            for k in 0..p.len() {
                let pt = &p[k];
                let half = width / 2.;
                // Each edge sits on the ground beside it, so a cross slope
                // never buries one side; over water the deck height stands.
                let lift = 0.45 + width * 0.05;
                for (side, sign) in [1., -1.].into_iter().enumerate() {
                    let off = sign * half;
                    let x = pt.pos[0] + pt.n[0] * off;
                    let z = pt.pos[1] + pt.n[1] * off;
                    let y = match pt.slope[side] {
                        Some(s) if pt.ground >= 0. => {
                            (pt.ground + s * off * sign).max(pt.pos[2] - 0.6)
                        }
                        _ => pt.pos[2],
                    };
                    pos.push([x as f32, (y + lift) as f32, z as f32]);
                }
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
        (Class::Road, 1., 0xf0e3c2),
        (Class::Shortcut, 0.78, 0xf0e3c2),
        (Class::Track, 0.6, 0xdcc59a),
    ]
};

/// Lay a densified route on the ground and precompute, for every point, what a
/// ribbon of any width needs. This is the only place the relief is sampled.
fn lay_route(dense: &[[f64; 3]], ground: &sim_core::geography::ground::Ground) -> Vec<Pt> {
    lay_with(dense, &|x, z| surface(ground, x, z))
}

fn lay_with(dense: &[[f64; 3]], surface: &dyn Fn(f64, f64) -> f64) -> Vec<Pt> {
    let last = dense.len() - 1;
    (0..dense.len())
        .map(|k| {
            let q = dense[k];
            let (a, b) = (dense[k.saturating_sub(1)], dense[(k + 1).min(last)]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dz).max(1e-6);
            let n = [-dz / len, dx / len];
            let g = surface(q[0], q[1]);
            let slope = [1., -1.].map(|sign| {
                let h = surface(
                    q[0] + sign * n[0] * SLOPE_REACH,
                    q[1] + sign * n[1] * SLOPE_REACH,
                );
                (h >= 0. && g >= 0.).then(|| (h - g) / SLOPE_REACH)
            });
            let y = if g >= 0. { g } else { q[2].max(0.) };
            Pt {
                pos: [q[0], q[1], y],
                n,
                ground: g,
                slope,
            }
        })
        .collect()
}

pub fn build_roads(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let mut all = vec![];
    for (class, _, _) in CLASSES {
        let mut routes = vec![];
        for r in feed.network.routes.iter().filter(|r| r.class == class) {
            // Smooth the lattice's diagonal steps so the ribbon curves.
            let mut p: Vec<[f64; 3]> = r.points.clone();
            for _ in 0..3 {
                let q = p.clone();
                for k in 1..q.len().saturating_sub(1) {
                    for a in 0..3 {
                        p[k][a] = 0.25 * q[k - 1][a] + 0.5 * q[k][a] + 0.25 * q[k + 1][a];
                    }
                }
            }
            // Densify so the straight ribbon follows the ground between points.
            let mut dense = vec![p[0]];
            for w in p.windows(2) {
                let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                let n = (len / 3.).ceil().max(1.) as usize;
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    dense.push([0, 1, 2].map(|a| w[0][a] + (w[1][a] - w[0][a]) * t));
                }
            }
            routes.push(lay_route(&dense, &feed.ground));
        }
        all.push((class, routes));
    }
    let paths = Paths(all);
    for (class, scale, shade) in CLASSES {
        let Some(mesh) = ribbon(&paths, class, road_width(34000.) as f64 * scale) else {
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
    commands.insert_resource(paths);
}

/// Re-cut the ribbons when the camera has moved a noticeable step in scale.
pub fn narrow_roads(
    view: Res<crate::View>,
    paths: Option<Res<Paths>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ribbons: Query<(&Ribbon, &mut Mesh3d)>,
    mut cache: Local<RoadMeshes>,
    mut cut: Local<Option<i32>>,
) {
    let Some(paths) = paths else { return };
    let width = road_width(view.span).max(2.);
    let step = (width.ln() / 1.12f32.ln()).round() as i32;
    if *cut == Some(step) {
        return;
    }
    *cut = Some(step);
    for (Ribbon(class), mut mesh) in &mut ribbons {
        if let Some(h) = cache.get(&paths, &mut meshes, *class, step) {
            if mesh.0 != h {
                mesh.0 = h;
            }
        }
    }
}
