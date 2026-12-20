//! The sea: one animated material over the whole region. Depth tint and
//! shoreline foam come from the kernel's `Ground` height under each vertex; the
//! swell, ripples and chop come from the kernel's wind. Presentation only.
use crate::Feed;
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// Sea level just under the datum, as in `terrain::build`.
pub const LEVEL: f32 = -3.2;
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

/// The depth the shader colours by: the true depth, pulled to the open-sea
/// depth inside a harbour basin (`basin` 1 inside, 0 outside), so the basin
/// wears the same colour as the open sea.
pub fn tint_depth(depth: f32, basin: f32) -> f32 {
    depth + (OPEN_DEPTH - depth) * basin.clamp(0., 1.)
}

/// The sea's base colour (linear) before light and sky: the shallow tint at
/// the waterline easing into the deep colour by `SHALLOW_FADE`. Mirrors
/// `water.wgsl`, which gets the same colours and limits through `Sea`.
pub fn base_colour(depth: f32, basin: f32) -> LinearRgba {
    let shallow = crate::style::color(crate::style::SEA_SHALLOW).to_linear();
    let deep = crate::style::color(crate::style::SEA_DEEP).to_linear();
    let t = crate::style::fade(0., SHALLOW_FADE, tint_depth(depth, basin));
    shallow.mix(&deep, t)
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
    /// Centre of the natural Lantern Bay shore (xz metres) and enable weight (z).
    #[uniform(100)]
    pub bay_shore: Vec4,
    /// Exposed-coast breakers (`surf`): the zone the rocks share (centre xz,
    /// radius, mean energy), then per rock `(x, z, radius, energy)` and its
    /// seaward direction.
    #[uniform(100)]
    pub cape: Vec4,
    #[uniform(100)]
    pub rocks: [Vec4; crate::surf::MAX_ROCKS],
    #[uniform(100)]
    pub rock_sea: [Vec4; crate::surf::MAX_ROCKS],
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

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SeaMaterial>>,
    mut stone: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let rocks = crate::surf::cape_rocks(&feed.ground, &feed.data);
    crate::surf::spawn_rocks(&mut commands, &mut meshes, &mut stone, &rocks);
    let (rock_at, rock_sea, cape) =
        crate::surf::uniforms(&rocks, wind_kmh(&feed), crate::smoke::drift(&feed));
    commands.insert_resource(crate::surf::Breakers(rocks));
    let bay_shore = feed
        .data
        .settlements
        .iter()
        .find(|town| town.key == "bay")
        .map_or(Vec4::ZERO, |town| {
            Vec4::new(town.origin_x as f32 + 30., 600., 1., 0.)
        });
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
            shallow: base_colour(0., 0.).to_vec3().extend(SHALLOW_FADE),
            deep: base_colour(OPEN_DEPTH, 0.).to_vec3().extend(OPEN_DEPTH),
            foam: crate::style::color(crate::style::SEA_FOAM)
                .to_linear()
                .to_vec3()
                .extend(1.),
            bay_shore,
            cape,
            rocks: rock_at,
            rock_sea,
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
                + 3.0)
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
            col.push([depth[k].min(OPEN_DEPTH), 0., 0., 1.]);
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
            col.push([OPEN_DEPTH, 0., 0., 1.]);
        }
        idx.extend([base, base + 2, base + 1, base + 1, base + 2, base + 3]);
    }
    // Fine windows around each harbour, matching the ground's own.
    let mut windows = vec![];
    for p in &cuts {
        let (wd, dp) = (p.na + 1, p.nb + 1);
        let mut pos = vec![];
        let mut col = vec![];
        let mut idx = vec![];
        for b in 0..dp {
            for a in 0..wd {
                let (x, z) = (
                    p.x0 + a as f64 * crate::terrain::PATCH_STEP,
                    p.z0 + b as f64 * crate::terrain::PATCH_STEP,
                );
                pos.push([x as f32, LEVEL, z as f32]);
                // Green carries how far inside the dug basin this is, so the
                // shader colours basin water like the open sea.
                let inside = crate::terrain::basin(x, z) as f32;
                col.push([-(p.h[b * wd + a] as f32 + 3.0), inside, 0., 1.]);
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
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[OPEN_DEPTH, 0., 0., 1.]; sn])
    .with_inserted_indices(Indices::U32(sidx));
    for m in [mesh, slab].into_iter().chain(windows) {
        commands.spawn((
            Mesh3d(meshes.add(m)),
            MeshMaterial3d(handle.clone()),
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask() -> (Vec<bool>, usize, usize) {
        let (cx, cy) = (12, 6);
        let near = (0..cx * cy)
            .map(|k| {
                let (i, j) = (k % cx, k / cx);
                (3..6).contains(&i) && (2..4).contains(&j) || i == 10
            })
            .collect();
        (near, cx, cy)
    }

    #[test]
    fn sea_cover_covers_each_cell_once() {
        let (near, cx, cy) = mask();
        let cut = |i: usize, j: usize| (4..6).contains(&i) && (3..5).contains(&j);
        let runs = sea_cover(&near, cx, cy, &cut);
        let mut hits = vec![0; cx * cy];
        for (i0, i1, j) in runs {
            assert!(i0 < i1);
            for i in i0..i1 {
                hits[j * cx + i] += 1;
            }
        }
        for j in 0..cy {
            for i in 0..cx {
                let n = near[j * cx + i];
                let c = cut(i, j);
                // Near cells (and cut cells) are never open water; the rest exactly once.
                let want = if n || c { 0 } else { 1 };
                assert_eq!(hits[j * cx + i], want, "cell {i},{j}");
            }
        }
    }

    #[test]
    fn sea_cover_merges_runs() {
        let (near, cx, cy) = mask();
        let runs = sea_cover(&near, cx, cy, &|_, _| false);
        // Row 0 has two runs split by the near column 10.
        assert_eq!(runs.iter().filter(|r| r.2 == 0).count(), 2);
        assert!(runs.contains(&(0, 10, 0)));
    }

    #[test]
    fn sea_cover_frame_surrounds_lattice() {
        let f = frame_rects(-11000., 31000., -14000., 12000., 400000.);
        let area: f64 = f.iter().map(|r| (r[1] - r[0]) * (r[3] - r[2])).sum();
        let total = 800000. * 800000.;
        assert_eq!(area, total - 42000. * 26000.);
    }

    #[test]
    fn sea_surface_whitecaps_only_above_30_kmh_and_grow_with_wind() {
        for w in [0., 10., 15., 25., 30.] {
            assert_eq!(whitecap_cover(w), 0., "{w} km/h");
        }
        let mut last = whitecap_cover(30.);
        for w in 31..=60 {
            let c = whitecap_cover(w as f32);
            assert!(c > last, "cover must grow at {w} km/h: {c} <= {last}");
            last = c;
        }
        assert!(whitecap_cover(60.) < 1.);
    }

    #[test]
    fn sea_surface_shallow_tint_is_darker_and_greyer_than_the_old_cyan_band() {
        // The old shader's shallow colour (linear), which drew the cyan band.
        let old = Oklcha::from(Color::linear_rgb(0.15, 0.60, 0.56));
        let now = Oklcha::from(Color::from(base_colour(0., 0.)));
        assert!(now.lightness < old.lightness, "{now:?} vs {old:?}");
        assert!(now.chroma < old.chroma, "{now:?} vs {old:?}");
        // It fades out to the open-sea colour.
        assert_eq!(base_colour(SHALLOW_FADE, 0.), base_colour(OPEN_DEPTH, 0.));
    }

    #[test]
    fn sea_surface_basin_and_open_sea_share_a_base_colour() {
        // The basin is about 4 m deep; inside it the colour is the open sea's.
        let open = base_colour(OPEN_DEPTH, 0.);
        for depth in [0.5, 4., 7.] {
            assert_eq!(base_colour(depth, 1.), open, "basin depth {depth}");
        }
        // Outside a basin, the same depth is tinted as shallows.
        assert_ne!(base_colour(4., 0.), open);
    }

    #[test]
    fn sea_cover_depth_matches_at_boundary() {
        // Deep near vertices clamp to the open-water depth.
        assert_eq!(1000f32.min(OPEN_DEPTH), OPEN_DEPTH);
        assert!(OPEN_DEPTH >= 120.);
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
    sea: Option<Res<SeaHandle>>,
    breakers: Option<Res<crate::surf::Breakers>>,
    mut materials: ResMut<Assets<SeaMaterial>>,
) {
    let Some(sea) = sea else { return };
    let Some(m) = materials.get_mut(&sea.0) else {
        return;
    };
    let wind = wind_kmh(&feed);
    let chop = (wind / 50.).clamp(0.05, 1.);
    let mood = crate::style::mood(
        crate::scene::solar_elevation(feed.view.minute),
        Some(&feed.view.weather),
    );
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
    if let Some(breakers) = breakers {
        let (rocks, rock_sea, cape) = crate::surf::uniforms(&breakers.0, wind, down);
        if m.extension.cape != cape || m.extension.rocks != rocks {
            m.extension.cape = cape;
            m.extension.rocks = rocks;
            m.extension.rock_sea = rock_sea;
        }
    }
}
