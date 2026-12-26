//! The sea: one animated material over the whole region. Each vertex
//! carries what the shader needs to know about the place: the depth of water
//! over the kernel's `Ground` (red), how open it is to the ocean (green) and
//! how steeply the bed falls (blue). Colour, shoaling waves, surf and kelp
//! follow from those; the swell, ripples and chop come from the kernel's
//! wind, the waterline from its tide and rain rings from its weather.
//! Presentation only.
use crate::{Feed, View};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// Sea level just under the datum, as in `terrain::build`.
pub const LEVEL: f32 = sim_core::geography::ground::SEA_LEVEL as f32;

/// The shader perturbs normals in the fragment stage. The mesh itself
/// stays on the tidal plane.
pub(crate) fn surface_height(minute: u64) -> f32 {
    LEVEL + sim_core::tide_height(minute) as f32
}

const CELL: f64 = 40.;
/// Only quads with land (or shallows) near them get their own vertices; open
/// water uses the slab.
const NEAR: f64 = 400.;
/// Depth carried by open-water quads, and the cap on near-mesh vertex depths.
/// `water.wgsl`'s depth ramps all saturate by 120 m, so any value >= 120 tints
/// identically; 200 keeps the old slab value.
const OPEN_DEPTH: f32 = 200.;
/// Depth in metres over which the shallow tint fades into the open-sea colour.
pub const SHALLOW_FADE: f32 = 20.;
/// Wind in km/h below which the sea carries no whitecaps.
pub const CAPS_FROM_KMH: f32 = 30.;

/// Share of the whitecap threshold the wind reaches, 0..1: zero up to
/// `CAPS_FROM_KMH`, then rising linearly to 1 at 70 km/h. The shader turns it
/// into caps that cluster in streaks along the wind.
pub fn whitecap_cover(wind_kmh: f32) -> f32 {
    ((wind_kmh - CAPS_FROM_KMH) / 40.).clamp(0., 1.)
}

/// The sea's base colour (linear) before light and sky: the shallow tint at
/// the waterline easing into the deep colour by `SHALLOW_FADE`. Mirrors
/// `water.wgsl`, which gets the same colours and limits through `Sea`.
pub fn base_colour(depth: f32) -> LinearRgba {
    let shallow = crate::style::color(crate::style::SEA_SHALLOW).to_linear();
    let deep = crate::style::color(crate::style::SEA_DEEP).to_linear();
    let t = crate::style::fade(0., SHALLOW_FADE, depth);
    shallow.mix(&deep, t)
}

/// How open each point of the sea lattice is to the ocean, 0 (a cove, a
/// harbour, a lake) to 1 (a straight ocean coast, a headland, open water).
/// Sixteen rays run out over the depth lattice to about two kilometres; each
/// scores how far it runs before land. The shader scales swell, chop and
/// surf by it, so sheltered water lies quiet without being told where the
/// harbours are.
struct Exposure<'a> {
    depth: &'a [f32],
    nx: usize,
    ny: usize,
}
impl<'a> Exposure<'a> {
    /// Ray sample distances in lattice cells: close together near the
    /// point, where a spit or a breakwater matters most.
    const REACH: [f32; 12] = [1., 2., 3., 4., 6., 8., 11., 15., 20., 27., 36., 48.];
    const RAYS: usize = 16;

    fn new(depth: &'a [f32], nx: usize, ny: usize) -> Self {
        Self { depth, nx, ny }
    }

    fn at(&self, i: usize, j: usize) -> f32 {
        let mut sum = 0.;
        for k in 0..Self::RAYS {
            let a = k as f32 / Self::RAYS as f32 * std::f32::consts::TAU;
            let (dx, dz) = (a.cos(), a.sin());
            // How far the ray ran over water, in cells.
            let far = Self::REACH[Self::REACH.len() - 1];
            let mut got = far;
            let mut last = 0.;
            for r in Self::REACH.iter() {
                let (x, z) = (
                    (i as f32 + dx * r).round() as isize,
                    (j as f32 + dz * r).round() as isize,
                );
                // Beyond the lattice is ocean.
                if x < 0 || z < 0 || x as usize >= self.nx || z as usize >= self.ny {
                    break;
                }
                if self.depth[z as usize * self.nx + x as usize] < 0.5 {
                    got = last;
                    break;
                }
                last = *r;
            }
            sum += got / far;
        }
        // A straight open coast keeps about half its rays whole; the head
        // of a cove a fifth of that.
        crate::style::fade(0.1, 0.45, sum / Self::RAYS as f32)
    }

    /// How steeply the seabed falls at a lattice point, metres per metre.
    /// Kelp holds on to rock, and a steep bottom is a rocky one; a wide
    /// flat shelf is sand and grows none.
    fn steep(&self, i: usize, j: usize) -> f32 {
        let d = |i: usize, j: usize| self.depth[j.min(self.ny - 1) * self.nx + i.min(self.nx - 1)];
        let dx = d(i + 1, j) - d(i.saturating_sub(1), j);
        let dz = d(i, j + 1) - d(i, j.saturating_sub(1));
        dx.hypot(dz) / (2. * CELL as f32)
    }

    /// Bilinear between lattice points, for the fine windows; `u`, `v` in cells.
    fn sample(&self, u: f64, v: f64) -> f32 {
        self.between(u, v, &|i, j| self.at(i, j))
    }

    fn between(&self, u: f64, v: f64, of: &dyn Fn(usize, usize) -> f32) -> f32 {
        let (u, v) = (
            u.clamp(0., (self.nx - 1) as f64),
            v.clamp(0., (self.ny - 1) as f64),
        );
        let (i, j) = ((u as usize).min(self.nx - 2), (v as usize).min(self.ny - 2));
        let (fu, fv) = ((u - i as f64) as f32, (v - j as f64) as f32);
        let top = of(i, j) * (1. - fu) + of(i + 1, j) * fu;
        let bottom = of(i, j + 1) * (1. - fu) + of(i + 1, j + 1) * fu;
        top * (1. - fv) + bottom * fv
    }
}

/// Runs `(i0, i1, j)` of consecutive cells in row `j` (columns `i0..i1`) that are
/// neither near nor cut: these get open-water quads inside the lattice.
fn sea_cover(
    near: &[bool],
    cx: usize,
    cy: usize,
    cut: &dyn Fn(usize, usize) -> bool,
) -> Vec<(usize, usize, usize)> {
    let mut runs = vec![];
    for j in 0..cy {
        let mut start = None;
        for i in 0..=cx {
            let open = i < cx && !near[j * cx + i] && !cut(i, j);
            match (open, start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    runs.push((s, i, j));
                    start = None;
                }
                _ => {}
            }
        }
    }
    runs
}

/// Four rectangles `[xa, xb, za, zb]` tiling the square of half-width `r`
/// around the lattice rectangle, minus the rectangle itself.
fn frame_rects(x0: f64, x1: f64, z0: f64, z1: f64, r: f64) -> [[f64; 4]; 4] {
    let (cx, cz) = (10000., 0.);
    [
        [cx - r, x0, cz - r, cz + r],
        [x1, cx + r, cz - r, cz + r],
        [x0, x1, cz - r, z0],
        [x0, x1, z1, cz + r],
    ]
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Sea {
    // Fields sharing binding 100 form one uniform block, in this order.
    // Separate bindings also reserve vertex-stage slots, colliding with
    // Metal's vertex input when the transparent water pipeline is built.
    #[uniform(100)]
    pub params: Vec4,
    /// Light on the water: rgb multiplies the depth colours.
    #[uniform(100)]
    pub tint: Vec4,
    /// Sky colour the surface mirrors (rgb) and how strongly (a).
    #[uniform(100)]
    pub sky: Vec4,
    /// Shallow tint at the waterline (rgb) and `SHALLOW_FADE` (a).
    #[uniform(100)]
    pub shallow: Vec4,
    /// Open-sea colour (rgb) and `OPEN_DEPTH` (a).
    #[uniform(100)]
    pub deep: Vec4,
    /// Foam colour (rgb); a unused.
    #[uniform(100)]
    pub foam: Vec4,
    /// Open-ocean colour (rgb), reached by about 110 m of water.
    #[uniform(100)]
    pub abyss: Vec4,
    /// The colour of the first metre of water over the bed (rgb).
    #[uniform(100)]
    pub clear: Vec4,
    /// A kelp canopy lying on the surface (rgb).
    #[uniform(100)]
    pub kelp: Vec4,
    /// Exposed-coast breakers (`surf`): the zone the rocks share (centre xz,
    /// radius, mean energy), then per rock `(x, z, radius, energy)` and its
    /// seaward direction.
    #[uniform(100)]
    pub cape: Vec4,
    #[uniform(100)]
    pub rocks: [Vec4; crate::surf::MAX_ROCKS],
    #[uniform(100)]
    pub rock_sea: [Vec4; crate::surf::MAX_ROCKS],
    /// x: how far the sea is drawn as the island map's sheet, 0..1.
    /// y: the tide over mean sea level, metres. z: rain on the water, 0..1.
    #[uniform(100)]
    pub chart: Vec4,
}
impl MaterialExtension for Sea {
    fn fragment_shader() -> ShaderRef {
        "embedded://sim_preview/water.wgsl".into()
    }
    fn alpha_mode() -> Option<AlphaMode> {
        Some(AlphaMode::Blend)
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}
pub type SeaMaterial = ExtendedMaterial<StandardMaterial, Sea>;

#[derive(Resource)]
pub struct SeaHandle(Handle<SeaMaterial>);

pub struct WaterPlugin;
impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "water.wgsl");
        app.add_plugins(MaterialPlugin::<SeaMaterial>::default());
    }
}

#[derive(Component)]
pub struct TidalSea;

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SeaMaterial>>,
    mut stone: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let rocks = crate::surf::cape_rocks(&feed.ground.kernel, &feed.data);
    crate::surf::spawn_rocks(&mut commands, &mut meshes, &mut stone, &rocks);
    let (rock_at, rock_sea, cape) =
        crate::surf::uniforms(&rocks, wind_kmh(&feed), crate::smoke::drift(&feed));
    commands.insert_resource(crate::surf::Breakers(rocks));
    let handle = materials.add(ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.1,
            ..default()
        },
        extension: Sea {
            params: Vec4::ZERO,
            tint: Vec4::ONE,
            sky: Vec4::ZERO,
            shallow: base_colour(0.).to_vec3().extend(SHALLOW_FADE),
            deep: base_colour(OPEN_DEPTH).to_vec3().extend(OPEN_DEPTH),
            foam: crate::style::color(crate::style::SEA_FOAM)
                .to_linear()
                .to_vec3()
                .extend(1.),
            abyss: crate::style::color(crate::style::SEA_ABYSS)
                .to_linear()
                .to_vec3()
                .extend(1.),
            clear: crate::style::color(crate::style::SEA_CLEAR)
                .to_linear()
                .to_vec3()
                .extend(1.),
            kelp: crate::style::color(crate::style::SEA_KELP)
                .to_linear()
                .to_vec3()
                .extend(1.),
            cape,
            rocks: rock_at,
            rock_sea,
            chart: Vec4::ZERO,
        },
    });
    commands.insert_resource(SeaHandle(handle.clone()));
    let (x0, x1, y0, y1) = (-11000., 31000., -14000., 12000.);
    let (nx, ny) = (
        ((x1 - x0) / CELL) as usize + 1,
        ((y1 - y0) / CELL) as usize + 1,
    );
    // Depth of water at each lattice point, negative on land.
    let depth: Vec<f32> = (0..nx * ny)
        .map(|k| {
            let (i, j) = (k % nx, k / nx);
            -(crate::terrain::surface(&feed.ground, x0 + i as f64 * CELL, y0 + j as f64 * CELL)
                as f32
                - LEVEL)
        })
        .collect();
    // Which cells are within reach of shallows: dilate the "shallow" mask.
    let reach = (NEAR / CELL) as isize;
    let shallow: Vec<bool> = depth.iter().map(|d| *d < 60.).collect();
    let mut near = vec![false; (nx - 1) * (ny - 1)];
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            if !shallow[j * nx + i] {
                continue;
            }
            for dj in -reach..=reach {
                for di in -reach..=reach {
                    let (a, b) = (i as isize + di, j as isize + dj);
                    if a >= 0 && b >= 0 && (a as usize) < nx - 1 && (b as usize) < ny - 1 {
                        near[b as usize * (nx - 1) + a as usize] = true;
                    }
                }
            }
        }
    }
    let open = Exposure::new(&depth, nx, ny);
    let cuts = crate::terrain::patches(&feed.ground);
    let cut_cell = |i: usize, j: usize| {
        cuts.iter()
            .any(|p| (p.i0..p.i1).contains(&i) && (p.j0..p.j1).contains(&j))
    };
    let mut remap = vec![u32::MAX; nx * ny];
    let (mut pos, mut col, mut idx) = (vec![], vec![], vec![]);
    let mut vert = |k: usize, pos: &mut Vec<[f32; 3]>, col: &mut Vec<[f32; 4]>| -> u32 {
        if remap[k] == u32::MAX {
            remap[k] = pos.len() as u32;
            let (i, j) = (k % nx, k / nx);
            pos.push([
                (x0 + i as f64 * CELL) as f32,
                LEVEL,
                (y0 + j as f64 * CELL) as f32,
            ]);
            col.push([depth[k].min(OPEN_DEPTH), open.at(i, j), open.steep(i, j), 1.]);
        }
        remap[k]
    };
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            if !near[j * (nx - 1) + i] {
                continue;
            }
            if cut_cell(i, j) {
                continue;
            }
            let a = j * nx + i;
            // Skip cells wholly on land: terrain covers them.
            if [a, a + 1, a + nx, a + nx + 1]
                .iter()
                .all(|&k| depth[k] < -4.)
            {
                continue;
            }
            let (va, vb, vc, vd) = (
                vert(a, &mut pos, &mut col),
                vert(a + 1, &mut pos, &mut col),
                vert(a + nx, &mut pos, &mut col),
                vert(a + nx + 1, &mut pos, &mut col),
            );
            idx.extend([va, vc, vb, vb, vc, vd]);
        }
    }
    // Open water inside the lattice rectangle: merged runs of non-near cells.
    let (cx, cy) = (nx - 1, ny - 1);
    for (i0, i1, j) in sea_cover(&near, cx, cy, &cut_cell) {
        let base = pos.len() as u32;
        let (xa, xb) = (x0 + i0 as f64 * CELL, x0 + i1 as f64 * CELL);
        let (za, zb) = (y0 + j as f64 * CELL, y0 + (j + 1) as f64 * CELL);
        for (x, z) in [(xa, za), (xb, za), (xa, zb), (xb, zb)] {
            pos.push([x as f32, LEVEL, z as f32]);
            col.push([OPEN_DEPTH, 1., 0., 1.]);
        }
        idx.extend([base, base + 2, base + 1, base + 1, base + 2, base + 3]);
    }
    // Fine water windows matching the ground mesh.
    let mut windows = vec![];
    for p in &cuts {
        let (wd, dp) = (p.na + 1, p.nb + 1);
        let mut pos = vec![];
        let mut col = vec![];
        let mut idx = vec![];
        for b in 0..dp {
            for a in 0..wd {
                let (x, z) = (p.x0 + a as f64 * p.step, p.z0 + b as f64 * p.step);
                pos.push([x as f32, LEVEL, z as f32]);
                // Use the dug seabed's real depth. Artificially tinting
                // only the channel draws a blue stripe across the sea.
                let (u, v) = ((x - x0) / CELL, (z - y0) / CELL);
                let e = open.sample(u, v);
                let steep = open.between(u, v, &|i, j| open.steep(i, j));
                col.push([-(p.h[b * wd + a] as f32 - LEVEL), e, steep, 1.]);
            }
        }
        for b in 0..dp - 1 {
            for a in 0..wd - 1 {
                let i = (b * wd + a) as u32;
                if [i, i + 1, i + wd as u32, i + wd as u32 + 1]
                    .iter()
                    .all(|&k| col[k as usize][0] < -4.)
                {
                    continue;
                }
                idx.extend([
                    i,
                    i + wd as u32,
                    i + 1,
                    i + 1,
                    i + wd as u32,
                    i + wd as u32 + 1,
                ]);
            }
        }
        let n = pos.len();
        windows.push(
            Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_indices(Indices::U32(idx)),
        );
    }
    let n = pos.len();
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(Indices::U32(idx));
    // The open sea beyond the lattice rectangle: a frame of four quads, uniformly
    // deep, so every point of sea is covered by exactly one layer.
    let mut spos: Vec<[f32; 3]> = vec![];
    let mut sidx: Vec<u32> = vec![];
    for [xa, xb, za, zb] in frame_rects(x0, x1, y0, y1, 400000.) {
        let base = spos.len() as u32;
        for (x, z) in [(xa, za), (xb, za), (xa, zb), (xb, zb)] {
            spos.push([x as f32, LEVEL, z as f32]);
        }
        sidx.extend([base, base + 2, base + 1, base + 1, base + 2, base + 3]);
    }
    let sn = spos.len();
    let slab = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, spos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; sn])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[OPEN_DEPTH, 1., 0., 1.]; sn])
    .with_inserted_indices(Indices::U32(sidx));
    for m in [mesh, slab].into_iter().chain(windows) {
        commands.spawn((
            Mesh3d(meshes.add(m)),
            MeshMaterial3d(handle.clone()),
            Transform::from_xyz(0., sim_core::tide_height(feed.view.minute) as f32, 0.),
            TidalSea,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}


/// `--force-wind KMH` sets the wind the sea, windsock and grass show, for matched captures of
/// the same minute in a blow; the kernel's weather is untouched.
fn forced_wind() -> Option<f32> {
    static FORCED: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(|| {
        let args: Vec<String> = std::env::args().collect();
        args.iter()
            .position(|a| a == "--force-wind")
            .and_then(|i| args.get(i + 1))
            .and_then(|v| v.parse::<f32>().ok())
            .map(|v| v.clamp(0., 150.))
    })
}

/// The wind speed the sea is drawn for, km/h.
pub fn wind_kmh(feed: &Feed) -> f32 {
    forced_wind().unwrap_or(feed.view.weather.wind_kmh as f32)
}

/// Wind and daylight drive the sea's chop, its brightness and the breakers
/// on exposed rocks.
pub fn update(
    feed: Res<Feed>,
    view: Res<View>,
    sheet: Res<crate::turf::Sheet>,
    time: Res<Time<Real>>,
    sea: Option<Res<SeaHandle>>,
    breakers: Option<Res<crate::surf::Breakers>>,
    mut materials: ResMut<Assets<SeaMaterial>>,
    mut surfaces: Query<&mut Transform, With<TidalSea>>,
) {
    let tide = sim_core::tide_height(feed.view.minute) as f32;
    for mut surface in &mut surfaces {
        if surface.translation.y != tide {
            surface.translation.y = tide;
        }
    }
    let Some(sea) = sea else { return };
    let Some(m) = materials.get_mut(&sea.0) else {
        return;
    };
    let wind = wind_kmh(&feed);
    let chop = (wind / 50.).clamp(0.05, 1.);
    let (minute, weather) = crate::scene::lighting_inputs(&feed, &view);
    let mood = crate::style::mood(crate::scene::solar_elevation(minute), weather);
    // Downwind heading in the ground plane (x east, z south), as the smoke uses.
    let down = crate::smoke::drift(&feed);
    let p = Vec4::new(
        chop,
        whitecap_cover(wind),
        down.y.atan2(down.x),
        1. - mood.day,
    );
    let tint = mood.sea_tint.to_linear().to_vec4();
    let sky = mood.sky.to_linear().to_vec3().extend(mood.sea_mirror);
    if m.extension.tint != tint || m.extension.sky != sky {
        m.extension.tint = tint;
        m.extension.sky = sky;
    }
    if m.extension.params != p {
        m.extension.params = p;
    }
    // Rain comes on and eases off over a few seconds. Snow settles on the
    // sea without a mark.
    let wet = crate::ambient::raining(&feed.view) && !crate::ambient::freezing(&feed.view);
    let rain = m.extension.chart.z;
    let rain_now = if wet {
        (rain + time.delta_secs() * 0.4).min(1.)
    } else {
        (rain - time.delta_secs() * 0.25).max(0.)
    };
    if m.extension.chart.x != sheet.0
        || (m.extension.chart.y - tide).abs() > 0.004
        || rain_now != rain
    {
        m.extension.chart.x = sheet.0;
        m.extension.chart.y = tide;
        m.extension.chart.z = rain_now;
    }
    if let Some(breakers) = breakers {
        let (rocks, rock_sea, cape) = crate::surf::uniforms(&breakers.0, wind, down);
        if m.extension.cape != cape || m.extension.rocks != rocks {
            m.extension.cape = cape;
            m.extension.rocks = rocks;
            m.extension.rock_sea = rock_sea;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square sea 120 cells across with a straight coast along the top
    /// and, cut into it, a cove six cells wide and ten deep.
    fn coast() -> (Vec<f32>, usize, usize) {
        let (nx, ny) = (120, 120);
        let mut depth = vec![30.; nx * ny];
        for j in 0..40 {
            for i in 0..nx {
                let cove = (57..63).contains(&i) && j >= 30;
                depth[j * nx + i] = if cove { 3. } else { -5. };
            }
        }
        (depth, nx, ny)
    }

    #[test]
    fn a_cove_lies_quiet_and_the_open_coast_and_the_offing_do_not() {
        let (depth, nx, ny) = coast();
        let open = Exposure::new(&depth, nx, ny);
        let cove = open.at(60, 32);
        let mouth = open.at(60, 40);
        let shore = open.at(20, 41);
        let offing = open.at(60, 100);
        assert!(cove < 0.3, "head of the cove {cove}");
        assert!(mouth > cove && mouth <= shore, "mouth {mouth}, shore {shore}");
        assert!(shore > 0.8, "straight open coast {shore}");
        assert_eq!(offing, 1., "open water");
        // The fine windows read the same lattice between its points.
        let between = open.sample(60., 36.);
        assert!(between >= cove && between <= mouth, "{cove} {between} {mouth}");
    }
}
