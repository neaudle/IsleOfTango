//! The soft place in each long road (`sim_core::lifts::soft`), as a thing
//! to see coming. Dry, it is a stain of darker ground with two old ruts
//! through it. Wet, the ruts stand full of water and the ground between
//! them shines. Under falling snow it is a drift across the road. Once
//! somebody has sat in it there is a stake beside it with a rag on, and
//! the boards people have left in the ruts lie where they were dropped.
//!
//! `under` is the same place for wheels: how soft the ground is here, if
//! it is soft at all today.
use crate::infra::Soup;
use crate::{Feed, scene::color, scene::world};
use bevy::prelude::*;
use sim_core::lifts::{Mire, Wet};

/// Half the length of the place along the road, and half its width.
pub(crate) const LONG: f32 = 6.2;
pub(crate) const WIDE: f32 = 2.;
/// Where a truck's wheels run, out from the middle of the road.
const RUT: f32 = 0.78;

const STAIN: u32 = 0x3d362e;
const RUT_DRY: u32 = 0x2f2923;
const SLOP: u32 = 0x4a3b2c;
const CLOD: u32 = 0x35291e;
const WATER: u32 = 0x7c8789;
const SNOW: u32 = 0xeef2f5;
const TIMBER: u32 = 0x9a917f;
const TIMBER_DARK: u32 = 0x6b665b;
const RAG: u32 = 0xd8452e;

fn rgba(c: u32, a: f32) -> [f32; 4] {
    let mut c = color(c).to_linear().to_f32_array();
    c[3] = a;
    c
}

fn jitter(k: u32) -> f32 {
    let x = k.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    let x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32
}

fn axes(m: &Mire) -> (Vec3, Vec3, Vec3) {
    let (sin, cos) = (m.heading.sin() as f32, m.heading.cos() as f32);
    (world(m.at), Vec3::new(cos, 0., sin), Vec3::new(sin, 0., -cos))
}

/// How soft the ground is under `at`, nought to one, and which place it
/// is: nothing on a dry day or off the patch.
pub(crate) fn under(feed: &Feed, at: Vec3) -> Option<(usize, f32)> {
    feed.view.mires.iter().enumerate().find_map(|(k, m)| {
        let wet = match m.wet {
            Wet::Dry => return None,
            Wet::Mud => 1.,
            Wet::Snow => 0.85,
        };
        let (centre, along, right) = axes(m);
        let d = at - centre;
        if d.length_squared() > 40. {
            return None;
        }
        let r = (d.dot(along) / LONG).powi(2) + (d.dot(right) / WIDE).powi(2);
        // Soft right across, a little firmer toward the edge.
        (r < 1.).then(|| (k, wet * (1. - 0.5 * r) * (1. - 0.12 * m.boards.min(3) as f32)))
    })
}

#[derive(Component)]
pub(crate) struct Piece(usize, Kind);

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Dry,
    Mud,
    Drift,
    Stake,
    Board(u32),
}

/// A ragged sheet laid on the road about `centre`: `scale` of the whole
/// place, lifted `lift` and humped `hump` in the middle, fading out in
/// three steps at the rim.
fn sheet(feed: &Feed, soup: &mut Soup, m: &Mire, salt: u32, scale: Vec2, lift: f32, hump: f32, tint: u32, alpha: f32) {
    let (centre, along, right) = axes(m);
    const N: u32 = 22;
    let rim = |k: u32, r: f32| {
        let a = k as f32 / N as f32 * std::f32::consts::TAU;
        let ragged = 0.82 + 0.3 * jitter(salt * 131 + k % N);
        let p = centre + along * a.cos() * LONG * scale.x * r * ragged + right * a.sin() * WIDE * scale.y * r * ragged;
        p.with_y(crate::roadbed::ground(feed, p.x as f64, p.z as f64) + lift + hump * (1. - r * r).max(0.))
    };
    // Not quite from the middle: a quad with two corners in one place
    // has no way up and is not drawn.
    for (r0, r1, a) in [(0.004, 0.8, 1.),(0.8, 0.92, 0.6), (0.92, 1.03, 0.28)] {
        for k in 0..N {
            soup.quad([rim(k, r0), rim(k + 1, r0), rim(k + 1, r1), rim(k, r1)], rgba(tint, alpha * a));
        }
    }
}

/// A rut: a ribbon along the road on one side, in short lengths that
/// follow the ground and wander a little.
fn rut(feed: &Feed, soup: &mut Soup, m: &Mire, side: f32, half: f32, lift: f32, tint: u32, alpha: f32) {
    let (centre, along, right) = axes(m);
    let salt = if side > 0. { 7 } else { 3 };
    let edge = |s: f32, w: f32| {
        let wander = 0.09 * (s * 1.3 + side).sin() + 0.05 * (jitter(((s * 4.) as i32 as u32).wrapping_add(salt)) - 0.5);
        let p = centre + along * s + right * (side * RUT + wander + w);
        p.with_y(crate::roadbed::ground(feed, p.x as f64, p.z as f64) + lift)
    };
    let reach = LONG * 0.9;
    let n = 18;
    for k in 0..n {
        let (s0, s1) = (-reach + 2. * reach * k as f32 / n as f32, -reach + 2. * reach * (k + 1) as f32 / n as f32);
        // Thin at the ends, where it climbs out.
        let w = |s: f32| half * (1. - (s / reach).powi(4)).max(0.15);
        soup.quad([edge(s0, -w(s0)), edge(s1, -w(s1)), edge(s1, w(s1)), edge(s0, w(s0))], rgba(tint, alpha));
    }
}

pub(crate) fn update(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut built: Local<bool>,
    mut pieces: Query<(&Piece, &mut Visibility)>,
) {
    let mires = &feed.view.mires;
    if !*built {
        if mires.is_empty() || feed.roads.get().is_none() {
            return;
        }
        *built = true;
        let paint = |rough: f32, materials: &mut Assets<StandardMaterial>| {
            materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: rough, alpha_mode: AlphaMode::Blend, depth_bias: 40., ..default() })
        };
        let earth = paint(0.95, &mut materials);
        let wet = paint(0.3, &mut materials);
        let solid = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, ..default() });
        for (k, m) in mires.iter().enumerate() {
            let salt = k as u32 + 1;
            let (centre, along, right) = axes(m);
            let on = |p: Vec3| p.with_y(crate::roadbed::ground(&feed, p.x as f64, p.z as f64));
            let mut spawn = |kind: Kind, soup: Soup, material: &Handle<StandardMaterial>| {
                commands.spawn((Piece(k, kind), Name::new("Soft place"), Mesh3d(meshes.add(soup.mesh())), MeshMaterial3d(material.clone()), Transform::default(), Visibility::Hidden));
            };
            // Dry: a stain and two old ruts.
            let mut dry = Soup::default();
            sheet(&feed, &mut dry, m, salt, Vec2::ONE, 0.02, 0., STAIN, 0.42);
            rut(&feed, &mut dry, m, -1., 0.2, 0.03, RUT_DRY, 0.7);
            rut(&feed, &mut dry, m, 1., 0.2, 0.03, RUT_DRY, 0.7);
            spawn(Kind::Dry, dry, &earth);
            // Wet: slop from side to side, and the ruts full of water.
            let mut mud = Soup::default();
            sheet(&feed, &mut mud, m, salt, Vec2::new(1.05, 1.1), 0.025, 0., SLOP, 0.9);
            // What the wheels have thrown up along the ruts.
            for n in 0..26u32 {
                let j = |q: u32| jitter(salt * 977 + n * 13 + q);
                let side = if n % 2 == 0 { -1. } else { 1. };
                let out = if n % 4 < 2 { 0.42 + 0.3 * j(1) } else { -0.4 - 0.25 * j(1) };
                let p = on(centre + along * LONG * 0.85 * (2. * j(0) - 1.) + right * (side * RUT + out));
                mud.prism(p, 0.07 + 0.11 * j(2), 0.03 + 0.07 * j(3), 5, j(4) * 6., rgba(CLOD, 1.));
            }
            spawn(Kind::Mud, mud, &earth);
            let mut water = Soup::default();
            rut(&feed, &mut water, m, -1., 0.24, 0.045, WATER, 0.8);
            rut(&feed, &mut water, m, 1., 0.24, 0.045, WATER, 0.8);
            spawn(Kind::Mud, water, &wet);
            // Snow: a drift lying across the road.
            let mut drift = Soup::default();
            sheet(&feed, &mut drift, m, salt + 80, Vec2::new(1.05, 1.5), 0.03, 0.3, SNOW, 1.);
            spawn(Kind::Drift, drift, &earth);
            // The stake, off the downhill... off one side, clear of wheels.
            let mut stake = Soup::default();
            let foot = on(centre + along * (LONG * 0.55) + right * (WIDE + 1.5));
            let lean = Vec3::new(0.12 * (jitter(salt * 5) - 0.5), 1.5, 0.2 * (jitter(salt * 9) - 0.5));
            stake.beam(foot - Vec3::Y * 0.3, foot + lean, 0.035, rgba(TIMBER_DARK, 1.));
            let turn = Quat::from_rotation_arc(Vec3::X, right);
            stake.boxed(foot + lean * 0.9 + right * 0.2, Vec3::new(0.19, 0.11, 0.008), turn * Quat::from_rotation_z(-0.15), rgba(RAG, 1.));
            stake.boxed(foot + lean * 0.82 + right * 0.42, Vec3::new(0.08, 0.05, 0.008), turn * Quat::from_rotation_z(-0.55), rgba(RAG, 1.));
            spawn(Kind::Stake, stake, &solid);
            // Boards across the ruts, each where somebody dropped it.
            for n in 0..sim_core::lifts::HOLE_BOARDS {
                let mut board = Soup::default();
                let side = if n % 2 == 0 { -1. } else { 1. };
                let at = on(centre + along * (-1.9 + 1.9 * n as f32) + right * side * RUT) + Vec3::Y * 0.05;
                let skew = 0.5 * (jitter(salt * 17 + n) - 0.5);
                let turn = Quat::from_rotation_arc(Vec3::Z, along) * Quat::from_rotation_y(skew);
                board.boxed(at, Vec3::new(0.13, 0.022, 1.05), turn, rgba(if n == 1 { TIMBER_DARK } else { TIMBER }, 1.));
                spawn(Kind::Board(n), board, &solid);
            }
        }
        return;
    }
    for (Piece(k, kind), mut visibility) in &mut pieces {
        let Some(m) = mires.get(*k) else { continue };
        let show = match kind {
            Kind::Dry => m.wet == Wet::Dry,
            Kind::Mud => m.wet == Wet::Mud,
            Kind::Drift => m.wet == Wet::Snow,
            Kind::Stake => m.staked,
            Kind::Board(n) => *n < m.boards,
        };
        let want = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != want {
            *visibility = want;
        }
    }
}
