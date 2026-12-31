// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The slates by the doors (`tango_core::slates`): what is drawn on each, a line at a
//! time as somebody draws it, and the cloth over the ones that ask for something.
//!
//! Something new to ask for needs its lines in `drawn`.

use crate::scene::srgb;
use crate::village::{Bag, Kit, Sway};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;
use std::f32::consts::TAU;
use tango_core::slates::{SIZE, Want};

/// Dots across a slate and down it.
const DOTS: (usize, usize) = (96, 124);
/// How many pictures there are of it on the way to being done, or wiped.
const STEPS: u8 = 8;
/// The cloth, m, and how far out of the wall it hangs.
const CLOTH: Vec2 = Vec2::new(0.34, 0.42);
const OUT: f32 = 0.2;
/// And how far along from the middle of the slate, clear of any roof over the door.
const ALONG: f32 = -0.2;

/// What is on one: a drawing, how much of it is there, and whether the rest is wiped off or still to draw.
type Face = Option<(Want, u8, bool)>;

#[derive(Component)]
struct Drawn(usize, Option<Face>);

#[derive(Component)]
struct Flown(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, chalk.in_set(crate::Stage::Surroundings));
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut kit = Kit::default();
    let face = meshes.add(Rectangle::new(SIZE.x * 2.0, SIZE.y * 2.0));
    let (wood, white, yellow, black) = (kit.flat(&mut materials, 0x7a5a3a), kit.flat(&mut materials, 0xf1ead8), kit.flat(&mut materials, 0xf6b51e), kit.flat(&mut materials, 0x22262a));
    for s in play.game.slates.all.iter() {
        let root = commands.spawn((Transform::from_translation(s.at).looking_to(-s.out, Vec3::Y), Visibility::Inherited)).id();
        let mut bag = Bag::default();
        // Hung on the wall in a frame, with a ledge for the chalk.
        let (w, h, bar) = (SIZE.x, SIZE.y, 0.032);
        for x in [-1.0, 1.0] {
            bag.block(&wood, Vec3::new(bar, h * 2.0 + bar * 2.0, 0.04), Vec3::new(x * (w + bar * 0.5), 0.0, -0.01));
        }
        for y in [-1.0, 1.0] {
            bag.block(&wood, Vec3::new(w * 2.0, bar, 0.04), Vec3::new(0.0, y * (h + bar * 0.5), -0.01));
        }
        bag.block(&wood, Vec3::new(w * 1.5, 0.014, 0.05), Vec3::new(0.0, -h - bar, 0.03));
        bag.block(&white, Vec3::new(0.06, 0.013, 0.013), Vec3::new(w * 0.4, -h - bar + 0.014, 0.035));
        bag.spawn(&mut commands, &mut meshes, root);
        commands.spawn((Drawn(s.house, None), Mesh3d(face.clone()), MeshMaterial3d(black.clone()), Transform::from_xyz(0.0, 0.0, 0.001), ChildOf(root)));

        // A cloth on a stick over it, dark at the hem so that it shows on a yellow house too.
        let top = h + 0.5;
        let flown = commands.spawn((Flown(s.house), Transform::IDENTITY, Visibility::Hidden, ChildOf(root))).id();
        let mut bag = Bag::default();
        bag.turned(&wood, Vec3::new(0.025, 0.025, OUT + 0.1), Transform::from_xyz(ALONG, top, OUT * 0.5 - 0.02));
        bag.block(&wood, Vec3::new(CLOTH.x + 0.06, 0.022, 0.022), Vec3::new(ALONG, top, OUT));
        bag.spawn(&mut commands, &mut meshes, flown);
        let rest = Transform::from_xyz(ALONG, top, OUT);
        let cloth = commands.spawn((Sway::cloth(s.at.x * 1.7 + s.at.z, rest), rest, Visibility::Inherited, ChildOf(flown))).id();
        let mut bag = Bag::default();
        bag.block(&yellow, Vec3::new(CLOTH.x, CLOTH.y, 0.006), Vec3::new(0.0, -CLOTH.y * 0.5, 0.0));
        bag.block(&black, Vec3::new(CLOTH.x, 0.05, 0.01), Vec3::new(0.0, -CLOTH.y + 0.05, 0.0));
        bag.spawn(&mut commands, &mut meshes, cloth);
    }
}

fn chalk(
    play: Res<crate::Play>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut faces: Query<(&mut Drawn, &mut MeshMaterial3d<StandardMaterial>)>,
    mut cloths: Query<(&Flown, &mut Visibility)>,
    mut made: Local<HashMap<Face, Handle<StandardMaterial>>>,
) {
    let game = &play.game;
    let slates = &game.slates;
    for (mut drawn, mut paint) in &mut faces {
        let house = drawn.0;
        let step = slates.under_way(house).map(|on| (on * STEPS as f32) as u8);
        let face: Face = match (slates.asks.get(&house), step) {
            (Some(want), wiped) => Some((*want, STEPS - wiped.unwrap_or(0).min(STEPS), wiped.is_some())),
            (None, Some(done)) => game.needs(house).map(|want| (want, done, false)),
            (None, None) => None,
        };
        if drawn.1 == Some(face) {
            continue;
        }
        drawn.1 = Some(face);
        let look = made.entry(face).or_insert_with(|| {
            let image = images.add(picture(face));
            materials.add(StandardMaterial { base_color: srgb(0xffffff), base_color_texture: Some(image), perceptual_roughness: 0.95, reflectance: 0.15, ..default() })
        });
        paint.0 = look.clone();
    }
    for (flown, mut seen) in &mut cloths {
        seen.set_if_neq(if slates.asks.contains_key(&flown.0) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// The lines of a drawing, in the order they are drawn: -1 to 1 across, and as far for its size up.
fn drawn(want: Want) -> Vec<Vec<Vec2>> {
    let ring = |x: f32, y: f32, a: f32, b: f32, from: f32, to: f32| -> Vec<Vec2> {
        (0..=20).map(|k| (from + (to - from) * k as f32 / 20.0) * TAU).map(|t| Vec2::new(x + a * t.cos(), y + b * t.sin())).collect()
    };
    let line = |a: [f32; 2], b: [f32; 2]| vec![Vec2::from(a), Vec2::from(b)];
    match want {
        // Three logs, stacked, end on.
        Want::Wood => {
            let mut all = Vec::new();
            for (x, y) in [(-0.42, -0.62), (0.3, -0.62), (-0.06, 0.02)] {
                all.push(ring(x, y, 0.33, 0.33, 0.0, 1.02));
                all.push(ring(x, y, 0.13, 0.13, 0.1, 1.0));
                all.push(line([x + 0.18, y + 0.28], [x + 0.42, y + 0.5]));
            }
            all.push(line([0.72, -0.34], [0.64, -0.7]));
            all.push(line([0.36, 0.52], [0.51, 0.3]));
            all
        }
        // A fish, and a pot for it.
        Want::Food => vec![
            ring(-0.14, 0.42, 0.56, 0.32, 0.06, 0.94),
            line([0.36, 0.54], [0.8, 0.8]),
            line([0.8, 0.8], [0.74, 0.02]),
            line([0.74, 0.02], [0.36, 0.3]),
            ring(-0.44, 0.5, 0.05, 0.05, 0.0, 1.0),
            ring(-0.32, 0.42, 0.12, 0.22, -0.2, 0.2),
            line([-0.66, -0.3], [0.66, -0.3]),
            ring(0.0, -0.32, 0.52, 0.62, 0.5, 1.0),
        ],
    }
}

fn hash(x: usize, y: usize, salt: usize) -> f32 {
    let n = (x * 374_761_393) ^ (y * 668_265_263) ^ (salt * 2_246_822_519);
    let n = ((n ^ (n >> 13)) & 0xffff_ffff) * 1_274_126_177;
    ((n >> 16) & 0xffff) as f32 / 65535.0
}

/// So much of the drawing, from where they started, or what a rag going down it has left.
fn picture(face: Face) -> Image {
    let (wide, tall) = DOTS;
    let mut chalk = vec![0.0f32; wide * tall];
    if let Some((want, part, wiped)) = face {
        let lines = drawn(want);
        let long: f32 = lines.iter().flat_map(|l| l.windows(2)).map(|w| w[0].distance(w[1])).sum();
        let mut left = if wiped { f32::MAX } else { long * part as f32 / STEPS as f32 };
        for seg in lines.iter().flat_map(|l| l.windows(2)) {
            if left <= 0.0 {
                break;
            }
            let (a, long) = (seg[0], seg[0].distance(seg[1]));
            let b = a.lerp(seg[1], (left / long.max(1e-5)).min(1.0));
            left -= long;
            for (k, dot) in chalk.iter_mut().enumerate() {
                let at = Vec2::new((k % wide) as f32 + 0.5, (k / wide) as f32 + 0.5) / wide as f32 * 2.0 - Vec2::new(1.0, tall as f32 / wide as f32);
                let at = Vec2::new(at.x, -at.y);
                let t = ((at - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
                let off = at.distance(a + (b - a) * t);
                *dot = dot.max(((0.075 - off) / 0.03).clamp(0.0, 1.0));
            }
        }
        if wiped {
            let down = tall - tall * part as usize / STEPS as usize;
            chalk[..down * wide].iter_mut().for_each(|dot| *dot *= 0.12);
        }
    }
    let mut data = Vec::with_capacity(wide * tall * 4);
    for (k, dot) in chalk.iter().enumerate() {
        let (x, y) = (k % wide, k / wide);
        // Old chalk rubbed into it, and a stick that skips over the grain.
        let dust = 0.05 + 0.07 * (x as f32 * 0.09 + (y as f32 * 0.05).sin() * 2.0).sin().abs() * hash(x / 5, y / 9, 3) + 0.03 * hash(x, y, 1);
        let on = (dot * (0.78 + 0.22 * hash(x, y, 2))).max(dust);
        let mix = |a: f32, b: f32| (a + (b - a) * on) as u8;
        data.extend([mix(38.0, 250.0), mix(44.0, 247.0), mix(50.0, 236.0), 255]);
    }
    Image::new(Extent3d { width: wide as u32, height: tall as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawing_grows_as_it_is_drawn_and_goes_as_it_is_wiped() {
        let white = |face: Face| picture(face).data.unwrap().chunks(4).filter(|p| p[0] > 170).count();
        for want in [Want::Wood, Want::Food] {
            let on: Vec<usize> = (0..=STEPS).map(|k| white(Some((want, k, false)))).collect();
            assert!(on[0] == 0 && on.is_sorted() && on[STEPS as usize] > 1000, "{want:?}: {on:?}");
            let off: Vec<usize> = (0..=STEPS).map(|k| white(Some((want, k, true)))).collect();
            assert!(off[0] == 0 && off.is_sorted() && off[STEPS as usize] == on[STEPS as usize], "{want:?}: {off:?}");
            let over = drawn(want).into_iter().flatten().any(|p| p.x.abs() > 0.92 || p.y.abs() > SIZE.y / SIZE.x - 0.08);
            assert!(!over, "{want:?} goes over the edge");
        }
    }
}
