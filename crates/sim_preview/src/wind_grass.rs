//! Tall beach rye, the knee-high coastal grass of Aleutian settlements, round
//! the buildings of every settlement, showing the wind the kernel publishes:
//! on open ground it lies over downwind, pale where the blades bend, with
//! gusts running across it; in the lee of a building it barely stirs. Calm
//! air leaves all of it upright.
//!
//! Direction and speed are the ones the smoke, windsock and sea already use
//! (`smoke::sector`, `water::wind_kmh`). Shelter is worked out once at start
//! for each of the eight wind sectors and stored with every vertex, so a frame
//! changes one small uniform and the GPU bends the blades: no per-tuft entity
//! or transform. Tufts stand only outside room footprints, porches and
//! streets, so none grow through a room.
use crate::{Feed, scene::center, scene::facing};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use std::collections::{BTreeMap, BTreeSet};

/// Spacing of the tuft lattice, metres.
const STEP: f32 = 1.25;
/// How far from a building's walls tufts grow, metres.
const REACH: f32 = 13.;
/// How far downwind of a wall the lee reaches, metres.
const LEE: f32 = 14.;
/// Side of the square tiles the grass is batched in, metres.
const TILE: f32 = 80.;
/// Above this view span the tufts are smaller than a pixel and are hidden.
const SHOWN_BELOW_SPAN: f32 = 320.;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Gust {
    /// xy: downwind direction in the ground plane (x east, z south);
    /// z: wind strength 0..1; w: the wind's sector index 0..7.
    #[uniform(100)]
    pub wind: Vec4,
}
impl MaterialExtension for Gust {
    fn vertex_shader() -> ShaderRef {
        "embedded://sim_preview/wind_grass.wgsl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}
pub type GrassMaterial = ExtendedMaterial<StandardMaterial, Gust>;

#[derive(Resource)]
pub struct WindGrass(Handle<GrassMaterial>);
#[derive(Component)]
pub struct GrassBatch;

pub struct WindGrassPlugin;
impl Plugin for WindGrassPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "wind_grass.wgsl");
        app.add_plugins(MaterialPlugin::<GrassMaterial>::default());
    }
}

/// Wind strength the grass shows, 0 in still air to 1 in a gale: a light
/// breeze barely leans it, 47 km/h lays the open tufts well over.
pub fn strength(wind_kmh: f32) -> f32 {
    ((wind_kmh - 5.) / 45.).clamp(0., 1.)
}

/// A room's footprint on the ground: centre, inverse facing, half size.
#[derive(Clone, Copy)]
struct Footprint {
    at: Vec2,
    inverse: Quat,
    half: Vec2,
    /// The porch in front of the door, in room-local x and z: centre, half.
    porch: Option<(Vec2, Vec2)>,
}
impl Footprint {
    fn local(&self, p: Vec2) -> Vec2 {
        let l = self.inverse * Vec3::new(p.x - self.at.x, 0., p.y - self.at.y);
        Vec2::new(l.x, l.z)
    }
    fn contains(&self, p: Vec2, margin: f32) -> bool {
        let l = self.local(p);
        if l.abs().cmple(self.half + margin).all() {
            return true;
        }
        self.porch
            .is_some_and(|(c, h)| (l - c).abs().cmple(h + margin).all())
    }
    fn radius(&self) -> f32 {
        self.half.length()
    }
}

/// Shelter levels for the eight wind sectors, two bits each (0 open to
/// 3 deep lee): how close upwind the nearest building wall stands.
fn shelter_mask(p: Vec2, near: &[Footprint]) -> u32 {
    let mut mask = 0;
    for k in 0..8 {
        let up = -crate::smoke::sector_drift(k);
        let mut level = 0;
        let mut s = 0.75;
        while s <= LEE {
            if near.iter().any(|b| b.contains(p + up * s, 0.)) {
                level = if s <= 5. {
                    3
                } else if s <= 9.5 {
                    2
                } else {
                    1
                };
                break;
            }
            s += 0.75;
        }
        mask |= level << (2 * k);
    }
    mask
}

/// Shelter for something standing tall at `p` (a flag on its pole), as a
/// mask like the tufts' (two bits per wind sector, 0 open to 3 deep lee).
/// Only building walls count: porch roofs are too low to steal a flag's wind.
pub(crate) fn building_shelter(feed: &Feed, p: Vec2) -> u32 {
    let d = &feed.data;
    let near: Vec<Footprint> = d
        .rooms
        .iter()
        .enumerate()
        .filter(|(_, r)| r.z == 0. && !r.outdoor && r.building != "outside")
        .map(|(j, r)| {
            let c = center(r);
            Footprint {
                at: Vec2::new(c.x, c.z),
                inverse: facing(d, j).inverse(),
                half: Vec2::new(r.width as f32, r.depth as f32) / 2.,
                porch: None,
            }
        })
        .filter(|f| f.at.distance(p) < f.radius() + LEE + 1.)
        .collect();
    shelter_mask(p, &near)
}

/// The shelter level (0 open to 3 deep lee) a mask gives against a wind
/// from sector `k`.
pub(crate) fn shelter_level(mask: u32, k: usize) -> u32 {
    (mask >> (2 * (k % 8))) & 3
}

fn hash(x: i32, z: i32, salt: u32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x9e37_79b9)
        ^ (z as u32).wrapping_mul(0x85eb_ca6b)
        ^ salt.wrapping_mul(0xc2b2_ae35);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2c1b_3c6d);
    v ^= v >> 12;
    v = v.wrapping_mul(0x297a_2d39);
    v ^= v >> 15;
    (v >> 8) as f32 / 16_777_216.
}

/// One tuft's root, size and the shelter it gets from each wind sector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tuft {
    pub root: Vec3,
    pub height: f32,
    pub turn: f32,
    pub mask: u32,
}

/// Where tufts grow round each settlement's buildings, by settlement key.
pub(crate) fn tufts(feed: &Feed) -> BTreeMap<String, Vec<Tuft>> {
    let d = &feed.data;
    let footprint = |j: usize, r: &sim_core::Room| {
        let c = center(r);
        let half = Vec2::new(r.width as f32, r.depth as f32) / 2.;
        let porch = (!r.outdoor && r.building != "outside").then(|| {
            let (w, depth) = crate::exterior::Role::of(d, j).porch(r);
            (
                Vec2::new(r.door_x as f32, half.y + depth / 2.),
                Vec2::new(w / 2. + 0.6, depth / 2. + 0.6),
            )
        });
        Footprint {
            at: Vec2::new(c.x, c.z),
            inverse: facing(d, j).inverse(),
            half,
            porch,
        }
    };
    let ground: Vec<(usize, Footprint, bool)> = d
        .rooms
        .iter()
        .enumerate()
        .filter(|(_, r)| r.z == 0.)
        .map(|(j, r)| (j, footprint(j, r), !r.outdoor && r.building != "outside"))
        .collect();
    let streets: Vec<(Vec2, Vec2, f32)> = d
        .streets()
        .iter()
        .map(|s| {
            let a = Vec2::new(s.a[0] as f32, s.a[1] as f32);
            let b = Vec2::new(s.b[0] as f32, s.b[1] as f32);
            (a, b, if s.road { 4.2 } else { 1.4 })
        })
        .collect();
    let mut out: BTreeMap<String, Vec<Tuft>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for &(j, b, building) in &ground {
        if !building {
            continue;
        }
        let r = b.radius() + REACH;
        let (i0, i1) = (
            ((b.at.x - r) / STEP).floor() as i32,
            ((b.at.x + r) / STEP).ceil() as i32,
        );
        let (k0, k1) = (
            ((b.at.y - r) / STEP).floor() as i32,
            ((b.at.y + r) / STEP).ceil() as i32,
        );
        for i in i0..=i1 {
            for k in k0..=k1 {
                if !seen.insert((i, k)) {
                    continue;
                }
                // Patchy: tufts cluster in clumps rather than a lawn.
                let clump = hash(i.div_euclid(4), k.div_euclid(4), 3);
                if hash(i, k, 1) > 0.3 + 0.6 * clump {
                    continue;
                }
                let p = Vec2::new(
                    (i as f32 + 0.15 + 0.7 * hash(i, k, 5)) * STEP,
                    (k as f32 + 0.15 + 0.7 * hash(i, k, 7)) * STEP,
                );
                let near: Vec<Footprint> = ground
                    .iter()
                    .filter(|(_, f, _)| f.at.distance(p) < f.radius() + LEE + REACH)
                    .map(|&(_, f, _)| f)
                    .collect();
                let buildings: Vec<Footprint> = ground
                    .iter()
                    .filter(|(_, f, b)| *b && f.at.distance(p) < f.radius() + LEE + 1.)
                    .map(|&(_, f, _)| f)
                    .collect();
                // Close to a building, outside every room and porch.
                if !buildings.iter().any(|f| f.contains(p, REACH))
                    || near.iter().any(|f| f.contains(p, 0.6))
                {
                    continue;
                }
                if streets.iter().any(|&(a, b, half)| {
                    let v = b - a;
                    let t = ((p - a).dot(v) / v.length_squared().max(0.001)).clamp(0., 1.);
                    p.distance(a + v * t) < half
                }) {
                    continue;
                }
                let (x, z) = (p.x as f64, p.y as f64);
                // Only on the levelled settlement ground, never in the water.
                if feed.ground.kernel.gap(x, z) > 12. {
                    continue;
                }
                let y = crate::terrain::surface(&feed.ground, x, z) as f32;
                if y < -0.5 {
                    continue;
                }
                out.entry(d.rooms[j].town.clone()).or_default().push(Tuft {
                    root: Vec3::new(p.x, y, p.y),
                    height: 0.8 + 0.5 * hash(i, k, 11),
                    turn: hash(i, k, 13) * std::f32::consts::TAU,
                    mask: shelter_mask(p, &buildings),
                });
            }
        }
    }
    out
}

/// Blades of one tuft: positions, colours and (shelter mask, height above root).
fn blades(t: &Tuft, p: &mut Vec<[f32; 3]>, c: &mut Vec<[f32; 4]>, uv: &mut Vec<[f32; 2]>) {
    let rgb = |hex| crate::scene::color(hex).to_linear().to_f32_array();
    let mask = t.mask as f32;
    for j in 0..5 {
        let a = t.turn + 2.39996 * j as f32;
        let axis = Vec3::new(a.cos(), 0., a.sin());
        let cross = Vec3::new(-axis.z, 0., axis.x);
        let root = t.root + axis * (0.05 + j as f32 * 0.045);
        let tall = t.height * (0.75 + (j % 3) as f32 * 0.15);
        // Nearly upright, so the wind decides which way the tuft leans.
        let mid_h = tall * 0.5;
        let mid = root + Vec3::Y * mid_h + axis * 0.04;
        let tip = root + Vec3::Y * tall + axis * 0.1;
        let w = cross * 0.09;
        let base = rgb(if j % 2 == 0 { 0x5f7240 } else { 0x4c6036 });
        let top = rgb(if j % 2 == 0 { 0x7f9150 } else { 0x6d8046 });
        let mut tri = |v: [(Vec3, f32); 3], col: [[f32; 4]; 3]| {
            for ((at, h), col) in v.into_iter().zip(col) {
                p.push(at.to_array());
                c.push(col);
                uv.push([mask, h]);
            }
        };
        tri(
            [(root - w, 0.), (root + w, 0.), (mid + w * 0.6, mid_h)],
            [base, base, top],
        );
        tri(
            [
                (root - w, 0.),
                (mid + w * 0.6, mid_h),
                (mid - w * 0.6, mid_h),
            ],
            [base, top, top],
        );
        tri(
            [(mid - w * 0.6, mid_h), (mid + w * 0.6, mid_h), (tip, tall)],
            [top, top, top],
        );
    }
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GrassMaterial>>,
) {
    if std::env::args().any(|a| a == "--no-flora") {
        return;
    }
    let material = materials.add(GrassMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.95,
            cull_mode: None,
            double_sided: true,
            ..default()
        },
        extension: Gust { wind: Vec4::ZERO },
    });
    // One mesh per 80 m tile, so tiles out of view are culled.
    let mut tiles: BTreeMap<(i32, i32), Vec<Tuft>> = BTreeMap::new();
    for t in tufts(&feed).into_values().flatten() {
        let key = (
            (t.root.x / TILE).floor() as i32,
            (t.root.z / TILE).floor() as i32,
        );
        tiles.entry(key).or_default().push(t);
    }
    for list in tiles.into_values() {
        let (mut p, mut c, mut uv) = (vec![], vec![], vec![]);
        for t in &list {
            blades(t, &mut p, &mut c, &mut uv);
        }
        if p.is_empty() {
            continue;
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        mesh.compute_flat_normals();
        commands.spawn((
            GrassBatch,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            NotShadowCaster,
        ));
    }
    commands.insert_resource(WindGrass(material));
}

/// Hands the kernel's wind to the grass: one uniform, written only when the
/// wind or its direction changes; the blades move on the GPU.
pub fn blow(
    feed: Res<Feed>,
    view: Res<crate::View>,
    grass: Option<Res<WindGrass>>,
    mut materials: ResMut<Assets<GrassMaterial>>,
    mut batches: Query<&mut Visibility, With<GrassBatch>>,
) {
    let Some(grass) = grass else { return };
    let shown = view.span < SHOWN_BELOW_SPAN;
    for mut v in &mut batches {
        v.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let k = crate::smoke::sector(&feed);
    let down = crate::smoke::sector_drift(k);
    let wind = Vec4::new(
        down.x,
        down.y,
        strength(crate::water::wind_kmh(&feed)),
        k as f32,
    );
    if materials
        .get(&grass.0)
        .is_some_and(|m| m.extension.wind != wind)
        && let Some(m) = materials.get_mut(&grass.0)
    {
        m.extension.wind = wind;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workshop_grass_has_an_open_side_and_a_lee_and_stays_out_of_rooms() {
        let feed = Feed::at(42, 9480);
        let all = tufts(&feed);
        let total: usize = all.values().map(Vec::len).sum();
        let reach = &all["reach"];
        // A modest batch, not a lawn of entities.
        assert!(
            (500..60_000).contains(&total),
            "{total} tufts across the island"
        );
        let d = &feed.data;
        let j = d
            .rooms
            .iter()
            .position(|r| r.key == "reach-workshop")
            .unwrap();
        let w = center(&d.rooms[j]);
        let near: Vec<&Tuft> = reach
            .iter()
            .filter(|t| Vec2::new(t.root.x - w.x, t.root.z - w.z).length() < 40.)
            .collect();
        assert!(near.len() > 60, "{} tufts by the workshop", near.len());
        // Under the brief's wind, some tufts are in deep lee and some open.
        let k = crate::smoke::sector(&feed);
        let level = |t: &Tuft| (t.mask >> (2 * k)) & 3;
        let lee = near.iter().filter(|t| level(t) == 3).count();
        let open = near.iter().filter(|t| level(t) == 0).count();
        assert!(lee > 10 && open > 10, "lee {lee}, open {open}");
        // The lee lies downwind of the building, the open side upwind.
        let down = crate::smoke::sector_drift(k);
        let lee_side: f32 = near
            .iter()
            .filter(|t| level(t) == 3)
            .map(|t| Vec2::new(t.root.x - w.x, t.root.z - w.z).dot(down))
            .sum();
        assert!(lee_side > 0., "the lee is downwind");
        // No tuft inside a ground-floor room.
        for t in reach {
            for (r, room) in d.rooms.iter().enumerate().filter(|(_, r)| r.z == 0.) {
                let l = facing(d, r).inverse() * (t.root - center(room));
                assert!(
                    l.x.abs() > room.width as f32 / 2. || l.z.abs() > room.depth as f32 / 2.,
                    "tuft at {} inside {}",
                    t.root,
                    room.key
                );
            }
        }
    }

    #[test]
    fn calm_leaves_grass_upright_and_a_gale_lays_it_over() {
        assert_eq!(strength(0.), 0.);
        assert!(strength(12.) < 0.2);
        assert!(strength(47.) > 0.9);
        assert_eq!(strength(120.), 1.);
    }
}
