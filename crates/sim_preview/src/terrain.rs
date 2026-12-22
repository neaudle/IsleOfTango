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
use bevy::math::DVec2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use rayon::prelude::*;
use sim_core::geography::{Drainage, ground::Ground as KernelGround};
use std::sync::Arc;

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

/// Preview ground and the drainage that shapes its fine relief.
pub struct Surface {
    pub kernel: KernelGround,
    pub reach_burn: Catchment,
    drainage: Arc<Drainage>,
    haul_out: Option<[f64; 2]>,
    haul_out_patches: Vec<([f64; 4], usize)>,
}

impl Surface {
    pub fn new(seed: u64, data: &sim_core::Content, drainage: &Arc<Drainage>) -> Self {
        Self {
            drainage: drainage.clone(),
            haul_out: None,
            haul_out_patches: Vec::new(),
            kernel: KernelGround::new(seed, data),
            reach_burn: Catchment::new(drainage, REACH_BURN),
        }
    }

    /// Fit walkers on open ground to the surface while keeping authored
    /// heights on paths outside the Reach and on levelled ground.
    pub fn reach_walk_height(&self, x: f64, z: f64, authored: f32) -> f32 {
        let catchment = smooth(0., 1., self.reach_burn.mask.at(x, z));
        if catchment == 0. {
            return authored;
        }
        let open = smooth(120., 240., self.kernel.gap(x, z));
        if open == 0. {
            return authored;
        }
        let h = surface(self, x, z);
        let weight = (catchment * open * smooth(3., 20., h)) as f32;
        authored + (h as f32 - authored) * weight
    }
}

/// Fine relief fades out toward the shore and levelled ground. The burn's
/// broad channel and divide profiles span several 40 m mesh cells.
fn detail(burn: &Catchment, x: f64, z: f64, h: f64, gap: f64) -> f64 {
    let land = smooth(3., 40., h);
    let away = smooth(120., 700., gap);
    if land == 0. || away == 0. {
        return 0.;
    }
    let m = burn.mask.at(x, z);
    if m >= 1. {
        return burn.relief(x, z) * land * away;
    }
    let hills = smooth(30., 260., h);
    let ridged = 1. - (2. * fbm(x / 420., z / 420., 3) - 1.).abs();
    let rolling = fbm(x / 170., z / 170., 2) - 0.5;
    let outside = rolling * 9. + (ridged - 0.45) * 55. * hills * hills;
    let fine = if m > 0. {
        outside + (burn.relief(x, z) - outside) * smooth(0., 1., m)
    } else {
        outside
    };
    fine * land * away
}

static HARBOURS: std::sync::OnceLock<Vec<[f64; 4]>> = std::sync::OnceLock::new();

/// Refine the mesh around working waterfronts without cutting the ground.
pub fn detail_ports(data: &sim_core::Content) {
    let _ = HARBOURS.get_or_init(|| {
        data.settlements
            .iter()
            .filter(|t| matches!(t.key.as_str(), "reach" | "bay"))
            .map(|t| {
                let x = t.origin_x;
                if t.key == "bay" {
                    // The ferry turns in east of the pier.
                    [x - 246., x + 120., 300., 880.]
                } else {
                    [x - 246., x + 36., 300., 820.]
                }
            })
            .collect()
    });
}

/// A finely meshed window of ground cut into the 40 m island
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
    pub step: f64,
    pub na: usize,
    pub nb: usize,
    pub h: Vec<f64>,
}

pub fn patches(g: &Surface) -> Vec<Patch> {
    patches_with_edges(g, |i, j| {
        surface(g, X0 + i as f64 * CELL, Y0 + j as f64 * CELL)
    })
}

/// Bounds (west, east, north, south) and subdivision of each finely meshed
/// window.
fn patch_bounds() -> impl Iterator<Item = ([f64; 4], usize)> {
    let harbours = HARBOURS
        .get()
        .into_iter()
        .flatten()
        .map(|&bounds| (bounds, 16));
    let west_stack = ([-9100., -8300., 220., 1380.], 4);
    // Basalt Cut's floor and walls are narrower than a coarse cell.
    let basalt_cut = ([4790., 4960., -3270., -3150.], 16);
    harbours.chain([west_stack, basalt_cut])
}

/// Whether a point lies in a finely meshed window, where the drawn ground
/// follows `surface` closely rather than the coarse 40 m triangles.
impl Surface {
    pub fn detail_haul_out(&mut self, [x, z]: [f64; 2]) {
        self.haul_out = Some([x, z]);
        let mut patches: Vec<_> = patch_bounds().collect();
        let mut beach = [x - 160., x + 160., z - 160., z + 160.];
        let mut subdivision = 16;
        // Merge windows that could share cells after rounding to the coarse grid.
        while let Some(index) = patches.iter().position(|(bounds, _)| {
            beach[0] - CELL < bounds[1]
                && bounds[0] - CELL < beach[1]
                && beach[2] - CELL < bounds[3]
                && bounds[2] - CELL < beach[3]
        }) {
            let (bounds, sub) = patches.remove(index);
            beach = [
                beach[0].min(bounds[0]),
                beach[1].max(bounds[1]),
                beach[2].min(bounds[2]),
                beach[3].max(bounds[3]),
            ];
            subdivision = subdivision.max(sub);
        }
        patches.push((beach, subdivision));
        self.haul_out_patches = patches;
    }
}

fn surface_patches(g: &Surface) -> impl Iterator<Item = ([f64; 4], usize)> + '_ {
    patch_bounds()
        .filter(|_| g.haul_out.is_none())
        .chain(g.haul_out_patches.iter().copied())
}

fn in_patch(g: &Surface, x: f64, z: f64) -> bool {
    surface_patches(g).any(|([west, east, north, south], _)| {
        let (w, e) = (((west - X0) / CELL).floor(), ((east - X0) / CELL).ceil());
        let (n, s) = (((north - Y0) / CELL).floor(), ((south - Y0) / CELL).ceil());
        let (i, j) = ((x - X0) / CELL, (z - Y0) / CELL);
        (w..=e).contains(&i) && (n..=s).contains(&j)
    })
}

fn patches_with_edges(g: &Surface, lattice: impl Fn(usize, usize) -> f64) -> Vec<Patch> {
    surface_patches(g)
        .map(|([west, east, north, south], sub)| {
            let i0 = ((west - X0) / CELL).floor() as usize;
            let i1 = ((east - X0) / CELL).ceil() as usize;
            let j0 = ((north - Y0) / CELL).floor() as usize;
            let j1 = ((south - Y0) / CELL).ceil() as usize;
            let step = CELL / sub as f64;
            let (na, nb) = ((i1 - i0) * sub, (j1 - j0) * sub);
            let (x0, z0) = (X0 + i0 as f64 * CELL, Y0 + j0 as f64 * CELL);
            let mut h = Vec::with_capacity((na + 1) * (nb + 1));
            for b in 0..=nb {
                for a in 0..=na {
                    let (x, z) = (x0 + a as f64 * step, z0 + b as f64 * step);
                    let edge = a == 0 || b == 0 || a == na || b == nb;
                    h.push(if edge {
                        // Linear along the coarse mesh's own edge.
                        let (ci, cj) = (a / sub, b / sub);
                        let (fx, fz) =
                            ((a % sub) as f64 / sub as f64, (b % sub) as f64 / sub as f64);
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
                step,
                na,
                nb,
                h,
            }
        })
        .collect()
}

/// The one surface everything on the island stands on: the kernel's ground
/// plus the preview's fine relief. The piers build over it, not through it.
pub fn surface(g: &Surface, x: f64, z: f64) -> f64 {
    let mut h = ungraded_surface(g, x, z);
    if let Some([cx, cz]) = g.haul_out {
        let coast = h - f64::from(crate::water::LEVEL);
        let weight = (1. - smooth(65., 145., (x - cx).hypot(z - cz)))
            * smooth(-4., -0.7, coast)
            * (1. - smooth(-0.2, 0.25, coast));
        // Break up the waterline while keeping the seal shelf above the wash.
        h += weight * (vnoise(x / 19., z / 19.) - 0.5) * 1.4;
    }
    let bed = g.drainage.spillway_ground(x, z, h);
    if bed < h && g.kernel.gap(x, z) < 45. {
        return h;
    }
    bed
}

pub(crate) fn ungraded_surface(g: &Surface, x: f64, z: f64) -> f64 {
    let h = g.kernel.height(x, z);
    if h < 3. {
        return h;
    }
    let weight = sim_core::geography::coastal_profiles::preview_detail_weight(x, z);
    if weight == 0. {
        return h;
    }
    h + weight * detail(&g.reach_burn, x, z, h, g.kernel.gap(x, z))
}

/// The ground as the player sees it. Between 40 m lattice points the coarse
/// mesh's flat triangles stand above every hollow in `surface`, so anything
/// small set on `surface` alone (a seal lying on the sand) is buried under
/// them. Inside a finely meshed window the drawn ground already follows
/// `surface`.
pub fn drawn_surface(g: &Surface, drawn: &HillsideGround, x: f64, z: f64) -> f64 {
    let h = surface(g, x, z);
    if in_patch(g, x, z) {
        h
    } else {
        h.max(drawn.height(x, z))
    }
}

/// What covers a patch of open moor. See `ground_cover`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    /// Crowberry, sedge and grass: the only cover whose colour follows the season.
    Heath,
    /// Dark wet peat in hollows and along streams.
    Peat,
    /// Grey scree and bare basalt on steep slopes and high ground.
    Rock,
    /// Pale shingle along the shore.
    Shingle,
}

/// Ground below this many metres above the sea is shore shingle.
const SHINGLE_TOP: f64 = 4.;
/// Slope (rise per metre) from which the ground is bare rock and scree.
const ROCK_SLOPE: f64 = 0.55;
/// Height above the sea from which the fell is bare rock.
const ROCK_HEIGHT: f64 = 380.;
/// Wetness (0..1) from which low ground is peat rather than heath.
const PEAT_WET: f64 = 0.55;
/// Peat does not form above this height; wet high ground stays heath.
const PEAT_TOP: f64 = 300.;
/// The day of year the mesh is first painted for (mid-July).
const MIDSUMMER: u32 = 196;

/// The ground cover at one point and its colour (linear RGB), from:
/// `h`, metres above the sea's surface; `slope`, rise per metre;
/// `wet`, 0 (dry) to 1 (standing water) from the kernel's drainage, or `None`
/// when there is no drainage data, in which case low flat ground counts as wet;
/// and `day`, the day of the year (0 = 1 January).
///
/// Order of the rules: shore shingle, then rock on steep or high ground, then
/// peat where it is wet and low, else heath. Only the heath colour depends on
/// `day`. Pure: the same inputs always give the same answer.
pub fn ground_cover(h: f64, slope: f64, wet: Option<f64>, day: u32) -> (Cover, LinearRgba) {
    let cover = if h < SHINGLE_TOP && slope < ROCK_SLOPE {
        Cover::Shingle
    } else if slope >= ROCK_SLOPE || h >= ROCK_HEIGHT {
        Cover::Rock
    } else {
        let wet =
            wet.unwrap_or_else(|| (1. - smooth(0.02, 0.1, slope)) * (1. - smooth(5., 80., h)));
        if wet >= PEAT_WET && h < PEAT_TOP {
            Cover::Peat
        } else {
            Cover::Heath
        }
    };
    let c = match cover {
        Cover::Heath => heath(day),
        Cover::Peat => color(crate::style::PEAT).to_linear(),
        Cover::Rock => color(crate::style::ROCK).to_linear(),
        Cover::Shingle => color(crate::style::SHINGLE).to_linear(),
    };
    (cover, c)
}

/// The heath's colour on `day` of the year, eased between the keyframes in
/// `style::HEATH` (which wrap round from December into January).
pub fn heath(day: u32) -> LinearRgba {
    let k = &crate::style::HEATH;
    let first = k[0].0;
    let d = day % 365;
    let d = if d < first { d + 365 } else { d };
    for w in 0..k.len() {
        let (a, ca) = k[w];
        let (b, cb) = if w + 1 < k.len() {
            k[w + 1]
        } else {
            (first + 365, k[0].1)
        };
        if d >= a && d < b {
            let t = (d - a) as f32 / (b - a) as f32;
            return color(ca).to_linear().mix(&color(cb).to_linear(), t);
        }
    }
    color(k[0].1).to_linear()
}

/// How wet the ground is (0 dry .. 1 standing water) on a 200 m grid, drawn
/// from the kernel's drainage: stream channels and their catchment, and
/// pools in enclosed hollows, spread a little to their banks.
pub struct Wetness {
    nx: usize,
    ny: usize,
    v: Vec<f32>,
}

const WET_STEP: f64 = 200.;

impl Wetness {
    pub fn from_drainage(d: &Drainage) -> Self {
        let nx = ((X1 - X0) / WET_STEP) as usize + 1;
        let ny = ((Y1 - Y0) / WET_STEP) as usize + 1;
        let mut v = vec![0f32; nx * ny];
        let mut put = |x: f64, z: f64, w: f32| {
            let (i, j) = (((x - X0) / WET_STEP).round(), ((z - Y0) / WET_STEP).round());
            if i >= 0. && j >= 0. && (i as usize) < nx && (j as usize) < ny {
                let k = j as usize * nx + i as usize;
                v[k] = v[k].max(w);
            }
        };
        for ((x, z), (u, w), cells) in d.channels() {
            // Bigger catchments keep wider, wetter banks.
            let s = 0.6 + 0.4 * smooth(20., 400., cells as f64) as f32;
            put(x, z, s);
            put((x + u) / 2., (z + w) / 2., s);
        }
        for (x, z) in d.wet_ground() {
            put(x, z, 0.55);
        }
        for (x, z) in d.pools().flat_map(|pool| pool.wet_vertices()) {
            put(x, z, 1.);
        }
        // Spread to the banks: each cell keeps at least its 3x3 mean.
        let mut out = v.clone();
        for j in 0..ny {
            for i in 0..nx {
                let mut sum = 0.;
                for dj in -1isize..=1 {
                    for di in -1isize..=1 {
                        let a = (i as isize + di).clamp(0, nx as isize - 1) as usize;
                        let b = (j as isize + dj).clamp(0, ny as isize - 1) as usize;
                        sum += v[b * nx + a];
                    }
                }
                out[j * nx + i] = v[j * nx + i].max(sum / 9.);
            }
        }
        Self { nx, ny, v: out }
    }

    /// Bilinear wetness at a world point.
    pub fn at(&self, x: f64, z: f64) -> f64 {
        let fx = ((x - X0) / WET_STEP).clamp(0., (self.nx - 1) as f64);
        let fz = ((z - Y0) / WET_STEP).clamp(0., (self.ny - 1) as f64);
        let (i, j) = (fx.floor() as usize, fz.floor() as usize);
        let (i1, j1) = ((i + 1).min(self.nx - 1), (j + 1).min(self.ny - 1));
        let (tx, tz) = (fx - i as f64, fz - j as f64);
        let g = |a: usize, b: usize| self.v[b * self.nx + a] as f64;
        let top = g(i, j) + (g(i1, j) - g(i, j)) * tx;
        let bot = g(i, j1) + (g(i1, j1) - g(i, j1)) * tx;
        top + (bot - top) * tz
    }
}

impl Wetness {
    /// Dry the lattice where `mask` is set, so a catchment that paints its own
    /// stream banks does not also wear the 200 m peat blobs.
    fn dry(&mut self, mask: &[f32]) {
        for (v, m) in self.v.iter_mut().zip(mask) {
            *v *= 1. - m;
        }
    }
}

/// The stream whose catchment wears the landform shading: the burn that
/// leaves the western fell and meets the sea beside Kettle Reach. This is the
/// last land cell of its channel on the kernel's drainage lattice.
pub const REACH_BURN: (f64, f64) = (0., 0.);

/// How strongly a vertex shows each landform, all 0..1. Read from the
/// kernel's own height field and stream network, never invented.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Form {
    /// Stands above its surroundings: a spur, shoulder or divide.
    pub ridge: f32,
    /// Lies below its surroundings: a gully or the foot of a slope.
    pub gully: f32,
    /// Beside the stream itself.
    pub bank: f32,
    /// Steep ground.
    pub steep: f32,
}

/// Radii of the two rings a point's height is compared against: the near one
/// finds gully lines and crests, the far one whole valleys and spurs.
const RING_NEAR: f64 = 80.;
const RING_FAR: f64 = 240.;

type Segment = [(f64, f64); 2];

/// One stream's catchment: where it lies and where its water runs. Inside it
/// the stream and its divides shape the relief, and the kernel's gullies and
/// ridges guide the tint.
pub struct Catchment {
    /// 1 inside the catchment and one drainage cell beyond its divide, on the
    /// wetness lattice; bilinear sampling fades it out over the next cell.
    mask: Wetness,
    /// The drawn stream as short segments, following `streams::course`.
    course: Vec<Segment>,
    /// Edges between drainage cells on opposite sides of the divide.
    divides: Vec<Segment>,
    /// Upstream ends of the drainage channels that make up that stream.
    reaches: Vec<(f64, f64)>,
}

impl Catchment {
    /// The catchment of the stream leaving through the drainage cell nearest
    /// `outlet`. Empty (and so painting nothing) if that cell is sea.
    pub fn new(d: &Drainage, outlet: (f64, f64)) -> Self {
        let nx = ((X1 - X0) / WET_STEP) as usize + 1;
        let ny = ((Y1 - Y0) / WET_STEP) as usize + 1;
        let index = |x: f64, z: f64| {
            let (i, j) = (((x - X0) / WET_STEP).round(), ((z - Y0) / WET_STEP).round());
            (i >= 0. && j >= 0. && (i as usize) < nx && (j as usize) < ny)
                .then(|| j as usize * nx + i as usize)
        };
        let mut inside = vec![false; nx * ny];
        let cells = d.catchment(outlet.0, outlet.1);
        for &(x, z) in &cells {
            if let Some(k) = index(x, z) {
                inside[k] = true;
            }
        }
        // Reach one cell past the divide so the bounding ridges are painted too.
        let mut v = vec![0f32; nx * ny];
        for j in 0..ny {
            for i in 0..nx {
                let near = (j.saturating_sub(1)..=(j + 1).min(ny - 1)).any(|b| {
                    (i.saturating_sub(1)..=(i + 1).min(nx - 1)).any(|a| inside[b * nx + a])
                });
                v[j * nx + i] = f32::from(near);
            }
        }
        let mut divides = vec![];
        let half = WET_STEP / 2.;
        for (x, z) in cells {
            for side in [-1., 1.] {
                if !index(x + side * WET_STEP, z).is_some_and(|k| inside[k]) {
                    let edge = x + side * half;
                    divides.push([(edge, z - half), (edge, z + half)]);
                }
                if !index(x, z + side * WET_STEP).is_some_and(|k| inside[k]) {
                    let edge = z + side * half;
                    divides.push([(x - half, edge), (x + half, edge)]);
                }
            }
        }
        let (mut course, mut reaches) = (vec![], vec![]);
        for ((x, z), (u, w), cells) in d.channels() {
            if cells < crate::streams::MIN_CELLS || !index(x, z).is_some_and(|k| inside[k]) {
                continue;
            }
            const STEPS: usize = 8;
            let at = |k: usize| crate::streams::course((x, z), (u, w), k as f64 / STEPS as f64);
            course.extend((0..STEPS).map(|k| [at(k), at(k + 1)]));
            reaches.push((x, z));
        }
        Self {
            mask: Wetness { nx, ny, v },
            course,
            divides,
            reaches,
        }
    }

    /// Whether the drainage channel starting at `(x, z)` is a reach of this
    /// catchment's drawn stream.
    pub fn carries(&self, x: f64, z: f64) -> bool {
        self.reaches.contains(&(x, z))
    }

    /// Metres from a point to the drawn stream.
    fn stream_distance(&self, x: f64, z: f64) -> f64 {
        distance_to(&self.course, x, z)
    }

    fn relief(&self, x: f64, z: f64) -> f64 {
        let channel = self.stream_distance(x, z);
        let divide = distance_to(&self.divides, x, z);
        let valley = 1. - smooth(20., 200., channel);
        // At the narrow mouth a divide can be close to the channel itself.
        let shoulder = (1. - smooth(0., 260., divide)) * smooth(80., 210., channel);
        12. * shoulder - 18. * valley
    }

    /// The landform at a point, from the kernel's height field. Nothing below
    /// 3 m (the shore keeps its own colours), nothing outside the catchment,
    /// and only the stream bank on ground people have levelled.
    pub fn form(&self, g: &KernelGround, x: f64, z: f64) -> Form {
        let m = self.mask.at(x, z);
        if m <= 0. {
            return Form::default();
        }
        let h = g.height(x, z);
        if h < 3. {
            return Form::default();
        }
        let ring = |r: f64| {
            let d = r * std::f64::consts::FRAC_1_SQRT_2;
            [
                (r, 0.),
                (d, d),
                (0., r),
                (-d, d),
                (-r, 0.),
                (-d, -d),
                (0., -r),
                (d, -d),
            ]
            .map(|(a, b)| g.height(x + a, z + b))
        };
        let (near, far) = (ring(RING_NEAR), ring(RING_FAR));
        let mean = |r: &[f64; 8]| r.iter().sum::<f64>() / 8.;
        // Metres above (+) or below (-) the surroundings, the fine scale
        // weighted up because its differences are smaller.
        let stand = (h - mean(&far)) / 6. + (h - mean(&near)) / 2.;
        let slope = (near[0] - near[4]).hypot(near[2] - near[6]) / (2. * RING_NEAR);
        let gap = g.gap(x, z);
        let open = smooth(30., 150., gap) * m;
        Form {
            ridge: (smooth(0.4, 3., stand) * open) as f32,
            gully: (smooth(0.4, 3., -stand) * open) as f32,
            bank: ((1. - smooth(15., 75., self.stream_distance(x, z))) * smooth(0., 30., gap) * m)
                as f32,
            steep: (smooth(0.14, 0.45, slope) * open) as f32,
        }
    }

    /// The form of every land vertex of the coarse mesh that has one, as
    /// (vertex index, form). Only the catchment's own rows and columns are
    /// visited, so the rest of the island costs nothing.
    fn forms(&self, g: &KernelGround, nx: usize, land: &[bool]) -> Vec<(u32, Form)> {
        let ny = land.len() / nx;
        let (mut lo, mut hi) = ((usize::MAX, usize::MAX), (0, 0));
        for (k, v) in self.mask.v.iter().enumerate() {
            if *v > 0. {
                let (i, j) = (k % self.mask.nx, k / self.mask.nx);
                lo = (lo.0.min(i), lo.1.min(j));
                hi = (hi.0.max(i), hi.1.max(j));
            }
        }
        if lo.0 == usize::MAX {
            return vec![];
        }
        // One wetness cell of margin for the bilinear fade, in mesh cells.
        let per = (WET_STEP / CELL) as usize;
        let span =
            |a: usize, b: usize, n: usize| (a.saturating_sub(1) * per, ((b + 1) * per).min(n - 1));
        let (i0, i1) = span(lo.0, hi.0, nx);
        let (j0, j1) = span(lo.1, hi.1, ny);
        (j0..=j1)
            .into_par_iter()
            .flat_map_iter(|j| {
                (i0..=i1).filter_map(move |i| {
                    let k = j * nx + i;
                    if !land[k] {
                        return None;
                    }
                    let f = self.form(g, X0 + i as f64 * CELL, Y0 + j as f64 * CELL);
                    (f != Form::default()).then_some((k as u32, f))
                })
            })
            .collect()
    }
}

fn distance_to(segments: &[Segment], x: f64, z: f64) -> f64 {
    let mut best = f64::INFINITY;
    for &[(ax, az), (bx, bz)] in segments {
        let (vx, vz) = (bx - ax, bz - az);
        let t = (((x - ax) * vx + (z - az) * vz) / (vx * vx + vz * vz).max(1e-9)).clamp(0., 1.);
        let (dx, dz) = (x - ax - vx * t, z - az - vz * t);
        best = best.min(dx * dx + dz * dz);
    }
    best.sqrt()
}

/// Tint one ground colour (linear RGB) by its landform: steep ground a little
/// darker, gullies toward damp moss, ridges toward dry pale grass, and the
/// stream's banks darkest and greenest so the water's line carries uphill.
fn tint(c: [f32; 3], f: &Form) -> [f32; 3] {
    let to = |c: [f32; 3], target: u32, t: f32| {
        let k = rgb(color(target).to_linear());
        [0, 1, 2].map(|i| c[i] + (k[i] - c[i]) * t)
    };
    let c = c.map(|v| v * (1. - 0.22 * f.steep));
    let c = to(c, crate::style::GULLY, 0.5 * f.gully);
    let c = to(c, crate::style::RIDGE, 0.55 * f.ridge);
    to(c, crate::style::STREAM_BANK, 0.85 * f.bank)
}

/// A vertex's colour split so the season can repaint it: `rest` is all of it
/// except the heath, `heath` the weight the heath colour of the day adds.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tone {
    rest: [f32; 4],
    heath: f32,
    elevation: f32,
    snow_threshold: f32,
}

impl Tone {
    fn on(&self, heath: [f32; 3]) -> [f32; 4] {
        let r = self.rest;
        [
            r[0] + heath[0] * self.heath,
            r[1] + heath[1] * self.heath,
            r[2] + heath[2] * self.heath,
            1.,
        ]
    }
}

fn rgb(c: LinearRgba) -> [f32; 3] {
    [c.red, c.green, c.blue]
}

/// Ground colour of one vertex: the cover `ground_cover` picks, with
/// broad noise bending its inputs so the covers lie in patches that follow
/// the land. Returns the tone and the settlement blend weight.
fn paint(x: f64, z: f64, h: f64, slope: f64, gap: f64, wet: Option<f64>) -> (Tone, f32) {
    let lin = |c| color(c).to_linear();
    let mix = |a: LinearRgba, b: LinearRgba, t: f64| a.mix(&b, t.clamp(0., 1.) as f32);
    let wet_sand = lin(crate::style::SEABED);
    if h < 0. {
        // Shallows: a muted wet seabed darkening into the open-sea colour, so
        // the water over it reads as a tint, not a bright band.
        return (
            Tone {
                rest: mix(wet_sand, lin(crate::style::SEA_DEEP), smooth(0.5, 14., -h))
                    .to_f32_array(),
                heath: 0.,
                elevation: 0.,
                snow_threshold: 0.,
            },
            0.,
        );
    }
    let patch = fbm(x / 55., z / 55., 3);
    let broad = fbm(x / 600. + 40., z / 600., 2);
    let fine = vnoise(x / 9., z / 9.);
    // Ragged edges: the shore line by a metre or so, the rock line on the
    // fell by up to 80 m, the scree on slopes and the bog margins by patch.
    let hc = h + (fine - 0.5) * 2. + (broad - 0.5) * 160. * smooth(60., 200., h);
    let sc = slope + (patch - 0.5) * 0.25;
    let wc = wet.map(|w| (w + (patch - 0.5) * 0.5 + (broad - 0.5) * 0.3).clamp(0., 1.));
    let (cover, base) = ground_cover(hc, sc, wc, MIDSUMMER);
    let shade = (0.88 + 0.24 * patch) as f32;
    let m = (0.92 + 0.16 * vnoise(x / 3.3, z / 3.3)) as f32;
    let (mut rest, mut heath) = if cover == Cover::Heath {
        ([0., 0., 0., 1.], shade * m)
    } else {
        let [r, g, b] = rgb(base).map(|v| v * shade * m);
        ([r, g, b, 1.], 0.)
    };
    // Foundations flatten the centre of every settlement to exactly zero.
    // Elevation alone made even the inland streets look like bare foreshore.
    // Keep sandy margins off the graded ground, easing back to the real
    // coastline away from it. Submerged points already returned above.
    let beach = (1. - smooth(3.5, 6.5, h + (fine - 0.5) * 1.4))
        * (1. - smooth(0.24, 0.55, slope))
        * smooth(0., 38., gap);
    let sand = mix(wet_sand, lin(0xb3a18a), smooth(0.10, 2.5 + fine, h));
    for (channel, sand) in rest[..3].iter_mut().zip(rgb(sand)) {
        *channel += (sand * m - *channel) * beach as f32;
    }
    heath *= 1. - beach as f32;
    // Shingle and steep exposed slopes need more snow before they turn white.
    let elevation = (h - 2.7).max(0.) as f32;
    let snow_threshold =
        (2. * (1. - smooth(3., 45., h)) + slope.clamp(0., 1.) * 3. + patch * 2.) as f32;
    (
        Tone {
            rest,
            heath,
            elevation,
            snow_threshold,
        },
        (1. - smooth(0., 500., gap) as f32)
            * (1. - beach as f32)
            * (0.67 + patch as f32 * 0.24 + fine as f32 * 0.09),
    )
}

/// Per-vertex inputs kept so the ground can be repainted when the season or
/// the weather moves: beside a settlement it must equal the plate's own grass
/// and wear the same wet or snow sheet, so the village never reads as a patch.
#[derive(Resource)]
pub struct GroundPaint {
    layers: Vec<Layer>,
    grass: LinearRgba,
    /// Day of the year the heath is painted for.
    day: u32,
    wet: f32,
    snow: [f32; crate::bridge::SNOW_LEVELS],
    dirty: bool,
}

struct Layer {
    mesh: Handle<Mesh>,
    tone: Vec<Tone>,
    near: Vec<f32>,
    land: Vec<bool>,
    /// Landform tints of the vertices that have one, by vertex index.
    forms: Vec<(u32, Form)>,
}

impl GroundPaint {
    /// The plate grass for beside a settlement and the day of the year for
    /// the heath; peat, rock and shingle do not change with the season.
    pub fn season(&mut self, grass: LinearRgba, day: u32) {
        self.grass = grass;
        self.day = day % 365;
        self.dirty = true;
    }
    pub fn weather(&mut self, wet: f32, snow: [f32; crate::bridge::SNOW_LEVELS]) {
        if wet != self.wet || snow != self.snow {
            self.wet = wet;
            self.snow = snow;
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
    let want = [g.red, g.green, g.blue];
    let wet = rgb(color(0x121a29).to_linear());
    let snow = rgb(color(0xe4edf0).to_linear());
    let heath_now = rgb(heath(p.day));
    for layer in &p.layers {
        let pixel = |i: usize, form: Option<&Form>| {
            let (f, n) = (layer.tone[i].on(heath_now), layer.near[i]);
            let (wet_alpha, snow_alpha) = if layer.land[i] {
                let tone = &layer.tone[i];
                let level = (tone.elevation / crate::bridge::SNOW_HEIGHT_STEP)
                    .min((p.snow.len() - 1) as f32);
                let lower = level as usize;
                let upper = (lower + 1).min(p.snow.len() - 1);
                let depth = p.snow[lower] + (p.snow[upper] - p.snow[lower]) * level.fract();
                let cover = ((depth - tone.snow_threshold) / 8.).clamp(0., 1.);
                (w, cover)
            } else {
                (0., 0.)
            };
            // Beside a settlement the ground meets the plate's grass.
            let mut v = [0, 1, 2].map(|k| f[k] + (want[k] - f[k]) * n);
            if let Some(form) = form {
                v = tint(v, form);
            }
            let mut c = [0.; 4];
            for k in 0..3 {
                let damp = v[k] + (wet[k] - v[k]) * wet_alpha;
                c[k] = damp + (snow[k] - damp) * snow_alpha;
            }
            c[3] = 1.;
            c
        };
        // Every vertex is independent; `collect` keeps index order.
        let mut col: Vec<[f32; 4]> = (0..layer.tone.len())
            .into_par_iter()
            .map(|i| pixel(i, None))
            .collect();
        for (i, form) in &layer.forms {
            col[*i as usize] = pixel(*i as usize, Some(form));
        }
        if let Some(m) = meshes.get_mut(&layer.mesh) {
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
        }
    }
}

#[derive(Component)]
pub struct Ground;

/// Ground gap and drawn surface height at every lattice vertex of rows
/// `0..ny`, sampled a row per task and joined in row-major order.
fn sample_rows(ground: &Surface, nx: usize, ny: usize) -> (Vec<f64>, Vec<f64>) {
    let rows: Vec<(Vec<f64>, Vec<f64>)> = (0..ny)
        .into_par_iter()
        .map(|j| {
            let mut heights = Vec::with_capacity(nx);
            let mut gaps = Vec::with_capacity(nx);
            for i in 0..nx {
                let (x, z) = (X0 + i as f64 * CELL, Y0 + j as f64 * CELL);
                gaps.push(ground.kernel.gap(x, z));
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
    tone: Vec<Tone>,
    near: Vec<f32>,
    land: Vec<bool>,
    green: Vec<f32>,
}

/// Position, colour, settlement blend, land flag and vegetation weight of
/// every vertex, a row per task over the finished `heights`. `wet` is the
/// drainage wetness, or `None` to judge wet ground by height and slope.
fn paint_rows(
    heights: &[f64],
    gaps: &[f64],
    nx: usize,
    ny: usize,
    holes: &[(usize, usize, usize, usize)],
    wet: Option<&Wetness>,
) -> Painted {
    let rows: Vec<Painted> = (0..ny)
        .into_par_iter()
        .map(|j| {
            let mut r = Painted {
                pos: Vec::with_capacity(nx),
                tone: Vec::with_capacity(nx),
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
                let (tone, w) = paint(
                    x,
                    z,
                    h - f64::from(crate::water::LEVEL),
                    slope,
                    gap,
                    wet.map(|w| w.at(x, z)),
                );
                r.tone.push(tone);
                r.near.push(w);
                let cut = holes
                    .iter()
                    .any(|&(i0, i1, j0, j1)| (i0..=i1).contains(&i) && (j0..=j1).contains(&j));
                r.land.push(h > f64::from(crate::water::LEVEL) && !cut);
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
        tone: Vec::with_capacity(nx * ny),
        near: Vec::with_capacity(nx * ny),
        land: Vec::with_capacity(nx * ny),
        green: Vec::with_capacity(nx * ny),
    };
    for r in rows {
        out.pos.extend(r.pos);
        out.tone.extend(r.tone);
        out.near.extend(r.near);
        out.land.extend(r.land);
        out.green.extend(r.green);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_ground() -> Surface {
        // As `Feed::at` builds it: the scenario's content after `Sim::new`.
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        Surface::new(42, &sim.state().data, sim.drainage())
    }

    #[test]
    fn interior_ground_triangles_stay_below_rotated_rooms() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        let nx = ((X1 - X0) / CELL) as usize + 1;
        let ny = ((Y1 - Y0) / CELL) as usize + 1;
        // Even if every surrounding sample was above the floor, each
        // triangle touching a room must have all three vertices at grade.
        let mut heights = vec![2.; nx * ny];
        heights[0] = -7.;
        fit_foundations(d, &mut heights, nx);
        assert_eq!(heights[0], -7.);
        assert_eq!(heights[1], 2.);
        for (j, r) in d.rooms.iter().enumerate() {
            if r.outdoor || r.building == "outside" || r.z != 0. {
                continue;
            }
            let (s, c) = d.yaw(j).sin_cos();
            for u in -5..=5 {
                for v in -5..=5 {
                    let x = r.width * u as f64 * 0.09999;
                    let z = r.depth * v as f64 * 0.09999;
                    let a = ((r.x + c * x + s * z - X0) / CELL) as usize;
                    let b = ((r.y - s * x + c * z - Y0) / CELL) as usize;
                    let k = b * nx + a;
                    for i in [k, k + 1, k + nx, k + nx + 1] {
                        assert!(heights[i] <= 0., "ground above {}", r.key);
                    }
                }
            }
        }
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
                want_g.push(ground.kernel.gap(x, z));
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

    #[test]
    fn sea_surface_seabed_at_the_shore_is_muted() {
        // The seabed just under the waterline used to be pale teal 0x4f9a99,
        // which glowed through the clear shallows as a cyan band.
        let old = Oklcha::from(color(0x4f9a99));
        let (tone, _) = paint(0., 0., -0.5, 0.02, 5000., None);
        let [r, g, b, _] = tone.rest;
        let now = Oklcha::from(Color::linear_rgb(r, g, b));
        assert!(now.lightness < old.lightness, "{now:?} vs {old:?}");
        assert!(now.chroma < old.chroma, "{now:?} vs {old:?}");
    }

    #[test]
    fn settlement_foundations_are_not_a_beach() {
        assert!(paint(80., 60., 0., 0., 0., None).1 > 0.6);
        assert_eq!(paint(80., 60., 0., 0., 300., None).1, 0.);
        assert_eq!(paint(80., 60., -1., 0., 0., None).1, 0.);
    }

    fn synthetic(x: f64, z: f64) -> f64 {
        // A tilted plane with a gentle bump; water below x = -50.
        if x < -50. {
            -3.
        } else {
            20. + 0.12 * x - 0.08 * z + 2. * (x / 40.).sin()
        }
    }

    #[test]
    fn regional_route_clears_a_rotated_home_across_a_cell_boundary() {
        let room = crate::scene::Footprint {
            centre: Vec3::new(64., 0., 10.),
            yaw: std::f32::consts::FRAC_PI_4,
            half: Vec2::splat(4.),
        };
        let index = BuildingIndex::new(&[room]);
        let route: Vec<_> = (0..40).map(|i| [3. * i as f64, 10., 0.]).collect();
        let runs = index.outside(lay_with(&route, &synthetic));
        assert_eq!(runs.len(), 2);
        assert!(runs[0].last().unwrap().pos[0] < 57.);
        assert!(runs[1][0].pos[0] > 71.);
        assert_eq!(runs[0][0].pos[0], 0.);
        assert_eq!(runs[1].last().unwrap().pos[0], 117.);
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

    /// Light and Alder Cut: a regional route through a town's junction square
    /// stops at the gravel rim on each side instead of lying across it.
    #[test]
    fn regional_route_runs_into_a_junction_square() {
        let route: Vec<[f64; 3]> = (0..40).map(|i| [i as f64 * 3., 10., 0.]).collect();
        let pts = lay_with(&route, &synthetic);
        let square = ([60., 10.], 8.);
        let runs = outside_squares(pts.clone(), &[square]);
        assert_eq!(runs.len(), 2, "one run each side of the square");
        let ends = [runs[0].last().unwrap(), runs[1].first().unwrap()];
        for (p, want) in ends.into_iter().zip([52., 68.]) {
            assert!((p.pos[0] - want).abs() < 0.01, "{} vs {want}", p.pos[0]);
        }
        for p in runs.iter().flatten() {
            assert!((p.pos[0] - 60.).hypot(p.pos[1] - 10.) >= 8. - 0.01);
        }
        assert_eq!(runs[0][0].pos, pts[0].pos);
        assert_eq!(runs[1].last().unwrap().pos, pts.last().unwrap().pos);
        // A route clear of every square is laid whole.
        assert_eq!(outside_squares(pts.clone(), &[([60., 40.], 8.)]).len(), 1);
    }

    #[test]
    fn regional_ribbon_rests_on_the_drawn_mesh_out_of_town() {
        // Alder Cut's approach lies on coarse ground. Where the drawn 40 m
        // triangles stand above the fine relief, the ribbon must follow them
        // or it sinks under the grass and reads as separate pieces.
        let ground = feed_ground();
        let nx = ((X1 - X0) / CELL) as usize + 1;
        let ny = ((Y1 - Y0) / CELL) as usize + 1;
        let lifted = 600.;
        let drawn = HillsideGround {
            heights: vec![lifted; nx * ny],
            columns: nx,
        };
        let points = [
            [19700., -650., 0.],
            [19800., -640., 0.],
            [19900., -660., 0.],
        ];
        assert!(!in_patch(&ground, 19800., -650.));
        let laid = lay_regional_span(&points, &ground, &drawn);
        assert!(laid.len() > 60);
        for pt in &laid {
            let true_h = ungraded_surface(&ground, pt.pos[0], pt.pos[1]);
            assert!((0. ..lifted).contains(&true_h), "ground {true_h}");
            assert!((pt.pos[2] - lifted).abs() < 1e-9, "laid {}", pt.pos[2]);
        }
        // Mesh below the surface: the true surface still holds the ribbon up.
        let sunk = HillsideGround {
            heights: vec![0.; nx * ny],
            columns: nx,
        };
        for pt in lay_regional_span(&points, &ground, &sunk) {
            let true_h = ungraded_surface(&ground, pt.pos[0], pt.pos[1]);
            assert!((pt.pos[2] - true_h).abs() < 1e-9);
        }
        // Animals lie on whichever ground is drawn on top.
        let (x, z) = (19800., -650.);
        assert_eq!(drawn_surface(&ground, &drawn, x, z), lifted);
        assert_eq!(drawn_surface(&ground, &sunk, x, z), surface(&ground, x, z));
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
        let got = paint_rows(&heights, &gaps, nx, ny, &holes, None);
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
                let (far, w) = paint(
                    x,
                    z,
                    h - f64::from(crate::water::LEVEL),
                    slope,
                    gaps[k],
                    None,
                );
                assert_eq!(got.tone[k], far);
                assert_eq!(got.near[k].to_bits(), w.to_bits());
                let hole = (3..=5).contains(&i) && (1..=2).contains(&j);
                assert_eq!(got.land[k], h > f64::from(crate::water::LEVEL) && !hole);
            }
        }
    }

    #[test]
    fn west_stack_mesh_retains_the_shared_cliff_and_water_gap() {
        let ground = feed_ground();
        let patch = patches(&ground)
            .into_iter()
            .find(|p| p.x0 < -8000.)
            .expect("fine West Stack mesh");
        assert_eq!(patch.step, 10.);
        let sampled = |x: f64, z: f64| {
            let i = ((x - patch.x0) / patch.step) as usize;
            let j = ((z - patch.z0) / patch.step) as usize;
            patch.h[j * (patch.na + 1) + i]
        };
        for x in [-8850., -8800., -8700., -8600., -8500., -8400.] {
            assert_eq!(sampled(x, 800.), ground.kernel.height(x, 800.));
        }
        assert_eq!(sampled(-8700., 800.), 96.);
        assert!(sampled(-8800., 800.) > sampled(-8600., 800.) + 20.);
        assert!(sampled(-8400., 800.) < -3.);
        let saddle = surface(&ground, -6050., -1050.);
        for (x, z) in [(-6650., -720.), (-5450., -1120.)] {
            assert!(surface(&ground, x, z) > saddle + 25.);
        }
        // A boundary vertex between coarse samples must lie on the coarse edge.
        let a = surface(&ground, patch.x0, patch.z0);
        let b = surface(&ground, patch.x0 + CELL, patch.z0);
        assert_eq!(patch.h[2], (a + b) * 0.5);
    }

    #[test]
    fn catchment_reach_burn_valley_and_spur_read_apart() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let ground = Surface::new(42, &sim.state().data, sim.drainage());
        let burn = &ground.reach_burn;
        // The stream is drawn from the fell to the last land cell.
        assert!(burn.carries(-1000., -1200.) && burn.carries(0., 0.));
        // North of the village the kernel's valley floor lies near x = -40
        // and the spur east of it near x = 160 (both at z = -240).
        let (floor, spur) = (
            burn.form(&ground.kernel, -40., -240.),
            burn.form(&ground.kernel, 160., -240.),
        );
        assert!(floor.gully > 0.6 && floor.ridge == 0., "{floor:?}");
        assert!(spur.ridge > 0.6 && spur.gully == 0., "{spur:?}");
        assert!(surface(&ground, -40., -240.) < surface(&ground, 160., -240.));
        // On the same heath the two end up clearly apart in lightness.
        let heath = rgb(heath(JANUARY));
        let light = |f: &Form| {
            let [r, g, b] = tint(heath, f);
            Oklcha::from(Color::linear_rgb(r, g, b)).lightness
        };
        assert!(light(&spur) - light(&floor) > 0.12, "{floor:?} {spur:?}");
        // The banks follow the drawn stream and nothing else.
        let (mx, mz) = crate::streams::course((0., -400.), (0., -200.), 0.5);
        assert!(burn.form(&ground.kernel, mx, mz).bank > 0.9);
        assert_eq!(burn.form(&ground.kernel, mx + 200., mz).bank, 0.);
        // Shore, levelled village ground and Lantern Bay are left alone.
        assert_eq!(burn.form(&ground.kernel, 0., 240.), Form::default());
        let street = burn.form(&ground.kernel, 280., 80.);
        assert_eq!((street.ridge, street.gully, street.steep), (0., 0., 0.));
        assert_eq!(burn.form(&ground.kernel, 20260., -400.), Form::default());
        for (x, z) in [(0., 240.), (280., 80.)] {
            assert_eq!(surface(&ground, x, z), ground.kernel.height(x, z));
        }
        assert_eq!(tint(heath, &Form::default()), heath);

        // Upstream, the centreline is cut into the ground and the road
        // sampler and walking pose both pick up the changed elevation.
        let (x, z) = (-1000., -1200.);
        let h = surface(&ground, x, z);
        assert!(h > 0. && h < ground.kernel.height(x, z));
        let points = [[x - CELL, z, 0.], [x, z, 0.], [x + CELL, z, 0.]];
        assert_eq!(lay_route(&points, &ground)[1].pos[2], h);
        let feet = ground.reach_walk_height(x, z, ground.kernel.height(x, z) as f32);
        assert!((feet - h as f32).abs() < 0.01, "feet {feet}, surface {h}");

        // At the shaded cross-section the relief profile favours the spur
        // over the floor, where the profile follows the stream.
        assert!(burn.relief(160., -240.) > burn.relief(-40., -240.));
    }

    const JULY: u32 = 196;
    const OCTOBER: u32 = 288;
    const JANUARY: u32 = 15;

    #[test]
    fn ground_cover_steep_or_high_ground_is_rock() {
        for wet in [None, Some(0.), Some(0.9)] {
            assert_eq!(ground_cover(120., 0.8, wet, JULY).0, Cover::Rock);
            assert_eq!(ground_cover(520., 0.05, wet, JULY).0, Cover::Rock);
        }
    }

    #[test]
    fn ground_cover_low_wet_hollow_is_peat() {
        assert_eq!(ground_cover(25., 0.02, Some(0.9), JULY).0, Cover::Peat);
        // The same spot dry is heath.
        assert_eq!(ground_cover(25., 0.02, Some(0.1), JULY).0, Cover::Heath);
        // Without drainage data a low flat hollow still counts as wet.
        assert_eq!(ground_cover(15., 0.01, None, JULY).0, Cover::Peat);
        assert_eq!(ground_cover(150., 0.2, None, JULY).0, Cover::Heath);
    }

    #[test]
    fn ground_cover_just_above_sea_is_shingle() {
        for h in [0.2, 1.5, 3.5] {
            for wet in [None, Some(0.), Some(0.9)] {
                assert_eq!(ground_cover(h, 0.05, wet, JULY).0, Cover::Shingle, "{h}");
            }
        }
    }

    #[test]
    fn ground_cover_july_heath_is_muted() {
        let (cover, c) = ground_cover(60., 0.1, Some(0.1), JULY);
        assert_eq!(cover, Cover::Heath);
        let chroma = |c: Color| Oklcha::from(c).chroma;
        let heath = chroma(Color::LinearRgba(c));
        // The plate's summer lawn green and the old moss the island wore.
        for lawn in [0x6c9a58, 0x7d9448, 0x4f7a42] {
            let lawn = chroma(color(lawn));
            assert!(heath < lawn * 0.75, "heath chroma {heath} vs lawn {lawn}");
        }
    }

    #[test]
    fn ground_cover_same_point_same_answer() {
        for k in 0..400 {
            let h = k as f64 * 1.7 - 5.;
            let slope = (k % 13) as f64 * 0.06;
            let wet = (k % 3 != 0).then_some((k % 7) as f64 / 6.);
            let day = (k * 37) as u32;
            let (a, ca) = ground_cover(h, slope, wet, day);
            let (b, cb) = ground_cover(h, slope, wet, day);
            assert_eq!(a, b);
            assert_eq!(ca.to_f32_array(), cb.to_f32_array());
        }
        // `paint` too, so a repaint never reshuffles the patches.
        let (x, z) = (1234.5, -678.9);
        assert_eq!(
            paint(x, z, 80., 0.2, 900., Some(0.4)),
            paint(x, z, 80., 0.2, 900., Some(0.4))
        );
    }

    #[test]
    fn ground_cover_season_moves_only_the_heath() {
        let points = [
            (Cover::Peat, 25., 0.02, Some(0.9)),
            (Cover::Rock, 520., 0.05, Some(0.1)),
            (Cover::Shingle, 1.5, 0.05, Some(0.1)),
        ];
        for (want, h, s, w) in points {
            let year: Vec<_> = (0..365)
                .map(|d| {
                    let (c, col) = ground_cover(h, s, w, d);
                    assert_eq!(c, want);
                    col.to_f32_array()
                })
                .collect();
            assert!(year.iter().all(|c| *c == year[0]), "{want:?} changed");
        }
        let heath = |d| ground_cover(60., 0.1, Some(0.1), d).1;
        let (jul, oct, jan) = (heath(JULY), heath(OCTOBER), heath(JANUARY));
        // Greener in July, russet in October, brown-olive in January.
        assert!(jul.green > jul.red, "July {jul:?}");
        assert!(oct.red > oct.green * 1.2, "October {oct:?}");
        assert!(
            jan.red > jan.green && jan.red < jan.green * 1.2,
            "January {jan:?}"
        );
        // The year wraps without a jump from December into January.
        let (dec, new) = (heath(364).to_f32_array(), heath(0).to_f32_array());
        for k in 0..3 {
            assert!((dec[k] - new[k]).abs() < 0.01);
        }
    }

    #[test]
    fn ground_cover_seed_42_island_shows_all_four_covers() {
        // The island as the preview paints it, with the kernel's drainage.
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let ground = Surface::new(42, &sim.state().data, sim.drainage());
        let wet = Wetness::from_drainage(sim.drainage());
        let mut seen = std::collections::BTreeMap::new();
        let step = 10. * CELL;
        let mut z = Y0;
        while z <= Y1 {
            let mut x = X0;
            while x <= X1 {
                let h = surface(&ground, x, z);
                if h > f64::from(crate::water::LEVEL) {
                    let slope = (surface(&ground, x + CELL, z) - surface(&ground, x - CELL, z))
                        .hypot(surface(&ground, x, z + CELL) - surface(&ground, x, z - CELL))
                        / (2. * CELL);
                    let (cover, _) = ground_cover(
                        h - f64::from(crate::water::LEVEL),
                        slope,
                        Some(wet.at(x, z)),
                        JULY,
                    );
                    *seen.entry(format!("{cover:?}")).or_insert(0usize) += 1;
                }
                x += step;
            }
            z += step;
        }
        for c in ["Heath", "Peat", "Rock", "Shingle"] {
            assert!(seen.get(c).copied().unwrap_or(0) > 0, "no {c}: {seen:?}");
        }
    }
}

/// A flat kernel foundation can fit entirely between 40 m samples. Lower
/// the corners of every cell under the rotated footprint so neither terrain
/// triangle can pierce the floor. Leave cuts below grade (e.g. slips) alone.
/// Within fine harbour patches the cell diagonal is already less than the
/// foundation's 6 m margin. Their borders follow this corrected lattice.
fn fit_foundations(data: &sim_core::Content, heights: &mut [f64], nx: usize) {
    let ny = heights.len() / nx;
    for (j, r) in data.rooms.iter().enumerate() {
        if r.outdoor || r.building == "outside" || r.z != 0. {
            continue;
        }
        let (s, c) = data.yaw(j).sin_cos();
        let dx = (c.abs() * r.width + s.abs() * r.depth) * 0.5;
        let dz = (s.abs() * r.width + c.abs() * r.depth) * 0.5;
        let first = |p: f64| (p / CELL).floor() as usize;
        let last = |p: f64| (p / CELL).ceil() as usize;
        for b in first(r.y - Y0 - dz)..=last(r.y - Y0 + dz).min(ny - 1) {
            for a in first(r.x - X0 - dx)..=last(r.x - X0 + dx).min(nx - 1) {
                let h = &mut heights[b * nx + a];
                *h = h.min(0.);
            }
        }
    }
}

/// A narrow bed can pass between all three corners of a coarse triangle.
/// Lower the triangle just enough to clear the graded water at those rows.
fn fit_spillways(drainage: &Drainage, heights: &mut [f64], gaps: &[f64], columns: usize) {
    for bed in drainage.spillways() {
        for (t, height) in bed.samples() {
            let [a, b] = crate::streams::spillway_row(bed, t, height);
            let centre = [(a[0] + b[0]) / 2., a[1], (a[2] + b[2]) / 2.];
            for [x, water, z] in [a, centre, b] {
                let (corners, weights) = ground_triangle(columns, heights.len(), x, z);
                if corners.into_iter().any(|i| gaps[i] < 45.) {
                    continue;
                }
                let ground: f64 = corners
                    .into_iter()
                    .zip(weights)
                    .map(|(i, w)| heights[i] * w)
                    .sum();
                let excess = ground - water + 0.25;
                if excess > 0. {
                    for i in corners {
                        heights[i] -= excess;
                    }
                }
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
    let (mut heights, gaps) = sample_rows(ground, nx, ny);
    fit_foundations(&feed.data, &mut heights, nx);
    fit_spillways(&ground.drainage, &mut heights, &gaps, nx);
    let cuts = patches_with_edges(ground, |i, j| heights[j * nx + i]);
    let holes: Vec<(usize, usize, usize, usize)> =
        cuts.iter().map(|p| (p.i0, p.i1, p.j0, p.j1)).collect();
    let catchment = &ground.reach_burn;
    let mut wetness = Wetness::from_drainage(&feed.view.drainage);
    wetness.dry(&catchment.mask.v);
    let Painted {
        pos,
        tone,
        near,
        land,
        green,
    } = paint_rows(&heights, &gaps, nx, ny, &holes, Some(&wetness));
    let summer = rgb(heath(MIDSUMMER));
    let col: Vec<[f32; 4]> = tone.iter().map(|t| t.on(summer)).collect();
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
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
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
    let forms = catchment.forms(&ground.kernel, nx, &land);
    let mut layers = vec![Layer {
        mesh: handle.clone(),
        tone,
        near,
        land,
        forms,
    }];
    for p in &cuts {
        let (w, d) = (p.na + 1, p.nb + 1);
        let at = |a: isize, b: isize| {
            p.h[(b.clamp(0, d as isize - 1) as usize) * w + a.clamp(0, w as isize - 1) as usize]
        };
        let (mut pos, mut col, mut tone, mut near, mut land) =
            (vec![], vec![], vec![], vec![], vec![]);
        for b in 0..d {
            for a in 0..w {
                let (x, z) = (p.x0 + a as f64 * p.step, p.z0 + b as f64 * p.step);
                let h = at(a as isize, b as isize);
                pos.push([x as f32, h.max(-80.) as f32, z as f32]);
                let (ai, bi) = (a as isize, b as isize);
                let slope = (at(ai + 1, bi) - at(ai - 1, bi))
                    .hypot(at(ai, bi + 1) - at(ai, bi - 1))
                    / (2. * p.step);
                let (t, n) = paint(
                    x,
                    z,
                    h - f64::from(crate::water::LEVEL),
                    slope,
                    ground.kernel.gap(x, z),
                    Some(wetness.at(x, z)),
                );
                col.push(t.on(summer));
                tone.push(t);
                near.push(n);
                land.push(h > f64::from(crate::water::LEVEL));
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
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx));
        m.compute_smooth_normals();
        let mh = meshes.add(m);
        commands.spawn((
            Mesh3d(mh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            NotShadowCaster,
            Ground,
        ));
        layers.push(Layer {
            mesh: mh,
            tone,
            near,
            land,
            forms: vec![],
        });
    }
    commands.insert_resource(HillsideGround {
        heights,
        columns: nx,
    });
    commands.insert_resource(GroundPaint {
        layers,
        grass: color(0x728769).to_linear(),
        day: MIDSUMMER,
        wet: 0.,
        snow: [0.; crate::bridge::SNOW_LEVELS],
        dirty: true,
    });
    commands.spawn((
        Mesh3d(handle),
        MeshMaterial3d(material),
        Transform::default(),
        NotShadowCaster,
        Ground,
    ));
}

/// The actual coarse terrain triangles under the Reach hillside, including
/// the foundation adjustments made before the terrain mesh is built.
#[derive(Resource)]
pub struct HillsideGround {
    heights: Vec<f64>,
    columns: usize,
}

fn ground_triangle(columns: usize, len: usize, x: f64, z: f64) -> ([usize; 3], [f64; 3]) {
    let rows = len / columns;
    let (fx, fz) = (
        ((x - X0) / CELL).clamp(0., (columns - 1) as f64 - 1e-9),
        ((z - Y0) / CELL).clamp(0., (rows - 1) as f64 - 1e-9),
    );
    let (i, j) = (fx as usize, fz as usize);
    let (x, z) = (fx - i as f64, fz - j as f64);
    let a = j * columns + i;
    let (b, c) = (a + 1, a + columns);
    if x + z > 1. {
        ([c + 1, c, b], [x + z - 1., 1. - x, 1. - z])
    } else {
        ([a, b, c], [1. - x - z, x, z])
    }
}

impl HillsideGround {
    /// Height of the drawn coarse mesh at a point: the plane of the terrain
    /// triangle over it, which between vertices differs from `surface`.
    pub fn height(&self, x: f64, z: f64) -> f64 {
        let (corners, weights) = ground_triangle(self.columns, self.heights.len(), x, z);
        corners
            .into_iter()
            .zip(weights)
            .map(|(i, w)| self.heights[i] * w)
            .sum()
    }

    /// Cut the polygon at the terrain triangle boundaries before projecting
    /// it. Sampling only the centre or edges can bridge a dip or clip a crest.
    pub fn pave(&self, polygon: &[DVec2], lift: f32, positions: &mut Vec<[f32; 3]>) {
        let min = polygon.iter().copied().reduce(DVec2::min).unwrap();
        let max = polygon.iter().copied().reduce(DVec2::max).unwrap();
        let cell = |p: DVec2| ((p - DVec2::new(X0, Y0)) / CELL).floor();
        let (min, max) = (cell(min), cell(max));
        for j in min.y as usize..=max.y as usize {
            for i in min.x as usize..=max.x as usize {
                let corner = DVec2::new(X0 + i as f64 * CELL, Y0 + j as f64 * CELL);
                let [ha, hb, hc, hd] = [0, 1, self.columns, self.columns + 1]
                    .map(|offset| self.heights[j * self.columns + i + offset]);
                let [a, b, c, d] =
                    [DVec2::ZERO, DVec2::X, DVec2::Y, DVec2::ONE].map(|p| corner + p * CELL);
                for (triangle, upper) in [([a, c, b], false), ([b, c, d], true)] {
                    let mut clipped = polygon.to_vec();
                    for k in 0..3 {
                        let start = triangle[k];
                        let edge = triangle[(k + 1) % 3] - start;
                        let side = |p: DVec2| edge.perp_dot(p - start);
                        let mut next = Vec::new();
                        for n in 0..clipped.len() {
                            let p = clipped[n];
                            let q = clipped[(n + 1) % clipped.len()];
                            let (dp, dq) = (side(p), side(q));
                            if dp <= 0. {
                                next.push(p);
                            }
                            if (dp < 0. && dq > 0.) || (dp > 0. && dq < 0.) {
                                next.push(p.lerp(q, dp / (dp - dq)));
                            }
                        }
                        clipped = next;
                    }
                    let vertex = |p: DVec2| {
                        let DVec2 { x, y: z } = (p - corner) / CELL;
                        let height = if upper {
                            hd + (hc - hd) * (1. - x) + (hb - hd) * (1. - z)
                        } else {
                            ha + (hb - ha) * x + (hc - ha) * z
                        };
                        [p.x as f32, height as f32 + lift, p.y as f32]
                    };
                    for k in 1..clipped.len().saturating_sub(1) {
                        let [a, b, c] = [clipped[0], clipped[k], clipped[k + 1]];
                        if (b - a).perp_dot(c - a) < -1e-7 {
                            positions.extend([a, b, c].map(vertex));
                        }
                    }
                }
            }
        }
    }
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

/// Lay a densified route on the true surface alone, as the drawn ribbons did
/// before they also rested on the coarse mesh (`lay_regional_span`).
#[cfg(test)]
fn lay_route(dense: &[[f64; 3]], ground: &Surface) -> Vec<Pt> {
    // Keep the road deck at its existing grade where an incised stream
    // passes below it.
    lay_with(dense, &|x, z| ungraded_surface(ground, x, z))
}

/// Precompute, for every densified route point, what a ribbon of any width
/// needs. This is the only place the relief is sampled.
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

pub(crate) fn regional_centerline(points: &[[f64; 3]]) -> Vec<[f64; 3]> {
    // Smooth the lattice's diagonal steps so the ribbon curves.
    let mut p = points.to_vec();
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
    dense
}

/// Lay a regional route on whichever is higher: the true surface or the drawn
/// coarse mesh. Between 40 m lattice points the mesh's flat triangles stand
/// above every hollow in the fine relief, and a ribbon laid on the true
/// surface alone sinks beneath them there, leaving a road drawn in pieces.
/// Over water the deck height stands; in a finely meshed window the drawn
/// ground already follows the surface.
fn lay_regional_span(points: &[[f64; 3]], ground: &Surface, drawn: &HillsideGround) -> Vec<Pt> {
    lay_with(&regional_centerline(points), &|x, z| {
        let h = ungraded_surface(ground, x, z);
        if h < 0. || in_patch(ground, x, z) {
            h
        } else {
            h.max(drawn.height(x, z))
        }
    })
}

/// The runs of a laid route outside every junction square, each cut exactly at
/// the square's gravel rim. A town square is where the route meets the
/// streets, so it ends there rather than lying across the paving.
fn outside_squares(pts: Vec<Pt>, squares: &[([f64; 2], f64)]) -> Vec<Vec<Pt>> {
    if squares.is_empty() {
        return vec![pts];
    }
    let inside = |p: &Pt| {
        squares
            .iter()
            .copied()
            .find(|([x, z], r)| (p.pos[0] - x).hypot(p.pos[1] - z) < *r)
    };
    // The point on `out`-`within` at the rim, with the outer point's side
    // normal and cross slope.
    let rim = |out: &Pt, within: &Pt, ([x, z], r): ([f64; 2], f64)| {
        let (mut lo, mut hi) = (0f64, 1f64);
        for _ in 0..24 {
            let t = (lo + hi) / 2.;
            let px = out.pos[0] + (within.pos[0] - out.pos[0]) * t;
            let pz = out.pos[1] + (within.pos[1] - out.pos[1]) * t;
            if (px - x).hypot(pz - z) < r {
                hi = t;
            } else {
                lo = t;
            }
        }
        let mut p = *out;
        for a in 0..3 {
            p.pos[a] += (within.pos[a] - out.pos[a]) * lo;
        }
        p
    };
    let mut runs = vec![];
    let mut run: Vec<Pt> = vec![];
    for k in 0..pts.len() {
        let here = inside(&pts[k]);
        if k > 0 {
            let before = inside(&pts[k - 1]);
            match (before, here) {
                (None, Some(sq)) => {
                    run.push(rim(&pts[k - 1], &pts[k], sq));
                    runs.push(std::mem::take(&mut run));
                }
                (Some(sq), None) => run.push(rim(&pts[k], &pts[k - 1], sq)),
                _ => {}
            }
        }
        if here.is_none() {
            run.push(pts[k]);
        }
    }
    runs.push(run);
    runs.retain(|r| r.len() >= 2);
    runs
}

// The regional ribbons used to ignore the same walls that local streets
// already avoid. Index the occupied cells once, not every room per kilometre.
#[derive(Default)]
struct BuildingIndex(std::collections::HashMap<(i32, i32), Vec<crate::scene::Footprint>>);

impl BuildingIndex {
    fn cell(x: f32) -> i32 {
        (x / 64.).floor() as i32
    }

    fn new(rooms: &[crate::scene::Footprint]) -> Self {
        let mut index = Self::default();
        for room in rooms {
            // Regional centreline samples are at most 3m apart. Include
            // that approach as well as the clearance for the ribbon edges.
            let reach = room.half.length() + 5.;
            let c = room.centre;
            for x in Self::cell(c.x - reach)..=Self::cell(c.x + reach) {
                for z in Self::cell(c.z - reach)..=Self::cell(c.z + reach) {
                    index.0.entry((x, z)).or_default().push(*room);
                }
            }
        }
        index
    }

    fn outside(&self, points: Vec<Pt>) -> Vec<Vec<Pt>> {
        let mut runs = Vec::new();
        let mut run = Vec::new();
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let flat = |p: Pt| Vec3::new(p.pos[0] as f32, 0., p.pos[1] as f32);
            let (start, end) = (flat(a), flat(b));
            let key = (Self::cell(start.x), Self::cell(start.z));
            let mut append = |left: Pt, right: Pt| {
                if run.last().is_none_or(|p: &Pt| p.pos != left.pos) {
                    if !run.is_empty() {
                        runs.push(std::mem::take(&mut run));
                    }
                    run.push(left);
                }
                run.push(right);
            };
            let Some(nearby) = self.0.get(&key) else {
                append(a, b);
                continue;
            };
            let at = |v: Vec3| {
                if v == start {
                    return a;
                }
                if v == end {
                    return b;
                }
                let t = (v.distance(start) / start.distance(end).max(0.0001)).clamp(0., 1.) as f64;
                let mut p = if t < 0.5 { a } else { b };
                p.pos = [0, 1, 2].map(|i| a.pos[i] + t * (b.pos[i] - a.pos[i]));
                p.ground = a.ground + t * (b.ground - a.ground);
                p
            };
            for (x, y) in crate::scene::outside_rooms(start, end, nearby, 1.5) {
                append(at(x), at(y));
            }
        }
        if !run.is_empty() {
            runs.push(run);
        }
        runs
    }
}

pub fn build_roads(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
    local: Res<crate::scene::ReachTrailSurfaces>,
    squares: Option<Res<crate::scene::JunctionSquares>>,
    drawn: Res<HillsideGround>,
) {
    let buildings = BuildingIndex::new(&crate::scene::ground_footprints(&feed.data));
    let squares = squares.as_deref().map_or(&[][..], |s| &s.0[..]);
    let mut all = vec![];
    for (class, _, _) in CLASSES {
        let mut routes = vec![];
        for r in feed.network.routes.iter().filter(|r| r.class == class) {
            // Shared walking segments already have a ground-fitted surface.
            // Start each remaining ribbon at its original node so smoothing
            // cannot pull it away from the shared segment at the handoff.
            let mut start = 0;
            for (i, w) in r.points.windows(2).enumerate() {
                if local.covers(w[0], w[1]) {
                    if i > start {
                        routes.push(lay_regional_span(
                            &r.points[start..=i],
                            &feed.ground,
                            &drawn,
                        ));
                    }
                    start = i + 1;
                }
            }
            if r.points.len() - start >= 2 {
                routes.push(lay_regional_span(&r.points[start..], &feed.ground, &drawn));
            }
        }
        let routes = routes
            .into_iter()
            .flat_map(|pts| outside_squares(pts, squares))
            .flat_map(|pts| buildings.outside(pts))
            .collect();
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
