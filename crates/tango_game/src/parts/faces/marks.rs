// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The little inked marks that jump out round a head when something has
//! really happened to it, as they do in a comic: wedges for a fright, stars
//! for a knock, a drop for hard work, a vein for a grudge. `mark` is when,
//! `piece` is how each one moves. They are for events, not for moods:
//! somebody with nothing the matter has none.
//!
//! Lengths are in skulls, as in the rest of `faces`.

use super::sculpt::{Rgb, Skin, hex};
use super::{Head, skull};
use crate::people_view::Puppet;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use tango_core::people::{Doing, Resident};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    /// Wedges flying off the side of the head.
    Fright,
    /// Stars going round it.
    Stars,
    /// Sweat.
    Drop,
    /// A vein standing out on the brow.
    Vein,
    /// It could not have gone better.
    Sparkle,
    /// The shadow that falls over somebody who has let everyone down.
    Gloom,
}

/// The most of these any one head has out at once.
const PIECES: usize = 3;
/// Seconds each is out for.
const FRIGHT: f32 = 0.6;
const DIZZY: (f32, f32) = (0.3, 2.3);
const GRUDGE: f32 = 1.1;
const JOY: f32 = 1.3;
/// From when to when after it went in.
const SORRY: (f32, f32) = (0.8, 2.3);
/// Seconds from one drop to the next, and how much of that it can be seen.
const SWEAT: (f32, f32) = (1.6, 1.1);
/// Smaller than this in the picture there is no telling what a mark is:
/// metres off, through a lens a radian high.
const FAR: f32 = 30.0;

/// What is round somebody's head, and how many seconds it has been there.
pub fn mark(p: &Resident) -> Option<(Mark, f32)> {
    let for_a_bit = |mark, t: f32, long: f32| (0.0..long).contains(&t).then_some((mark, t));
    match p.doing {
        // Stepping aside for somebody is only manners.
        Doing::Reeling(_) if p.stepping_aside() => None,
        Doing::Reeling(t) | Doing::Fumbling(t) | Doing::Wrestling(t) => for_a_bit(Mark::Fright, t, FRIGHT),
        Doing::Sprawled(t) => for_a_bit(Mark::Stars, t - DIZZY.0, DIZZY.1 - DIZZY.0),
        // A child has forgotten about it already.
        Doing::Rising(t) if !p.young && p.body.as_ref().is_some_and(|b| b.blames()) => for_a_bit(Mark::Vein, t, GRUDGE),
        Doing::Thanking(t) | Doing::Cheering(t) => for_a_bit(Mark::Sparkle, t, JOY),
        Doing::Sunk(t) => for_a_bit(Mark::Gloom, t - SORRY.0, SORRY.1 - SORRY.0),
        Doing::Boating if p.shrug <= 0.0 => {
            use tango_core::fishing::Stage;
            let rod = p.rod?;
            match rod.stage {
                Stage::Playing => for_a_bit(Mark::Fright, rod.t, FRIGHT),
                Stage::Landing => for_a_bit(Mark::Sparkle, rod.t, JOY),
                _ => None,
            }
        }
        Doing::Puffing(t) if p.wave <= 0.0 => for_a_bit(Mark::Drop, t.rem_euclid(SWEAT.0), SWEAT.1),
        _ if p.shrug > 0.0 => for_a_bit(Mark::Drop, 1.9 - p.shrug, SWEAT.1),
        _ => None,
    }
}

/// One piece of a mark: how far right of, above and in front of the middle
/// of the head, as the camera sees it, how far round, and how big.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Piece {
    at: Vec3,
    turn: f32,
    size: f32,
}

/// Out past its size and back to it in a tenth of a second or so.
fn pop(t: f32) -> f32 {
    if t <= 0.0 { 0.0 } else { 1.0 - (-26.0 * t).exp() * (32.0 * t).cos() }
}

/// Going: 1 until `left` is nearly up, then down to nothing.
fn go(left: f32) -> f32 {
    (left / 0.12).clamp(0.0, 1.0)
}

fn piece(mark: Mark, n: usize, t: f32) -> Option<Piece> {
    let k = n as f32;
    // Redrawn twelve times a second, never quite the same.
    let boil = ((t * 12.0).floor() * 2.4 + k * 1.9).sin();
    Some(match mark {
        Mark::Fright => {
            // Fanned out from over one eye, and thrown clear.
            let a = 0.35 + 0.42 * k;
            let far = 1.5 + 0.45 * (1.0 - (-14.0 * t).exp()) + 0.12 * (k - 1.0).abs();
            Piece { at: Vec3::new(a.cos() * far, a.sin() * far + 0.2, 0.9), turn: a - PI / 2.0 + 0.07 * boil, size: [0.62, 0.8, 0.58][n] * pop(t) * go(FRIGHT - t) }
        }
        Mark::Stars => {
            let a = t * 5.2 + k * TAU / PIECES as f32;
            Piece { at: Vec3::new(a.cos() * 1.25, 1.35 + 0.1 * (a * 2.0).sin(), a.sin() * 1.1), turn: 0.22 * boil + 0.3 * a.sin(), size: 0.36 * pop(t - 0.06 * k) * go(DIZZY.1 - DIZZY.0 - t) }
        }
        Mark::Drop if n == 0 => {
            // Out at the temple, hangs there, and then runs.
            let run = (t - 0.3).max(0.0);
            Piece { at: Vec3::new(1.25, 0.75 - 0.9 * run * run, 0.9), turn: -0.22, size: 0.42 * pop(t) * go(SWEAT.1 - t) }
        }
        Mark::Vein if n == 0 => {
            let throb = (t * TAU * 2.6).sin().max(0.0);
            Piece { at: Vec3::new(0.85, 1.0, 1.25), turn: 0.12 + 0.05 * boil, size: 0.42 * pop(t) * (1.0 + 0.22 * throb) * go(GRUDGE - t) }
        }
        Mark::Gloom => {
            // Let down one after another, over the bowed head, and left hanging there.
            let since = t - 0.09 * k;
            let hung = 1.0 - (-9.0 * since.max(0.0)).exp();
            let (x, y, big) = [(-0.55, 1.75, 0.62), (0.05, 1.95, 0.8), (0.62, 1.7, 0.56)][n];
            Piece { at: Vec3::new(x + 0.02 * boil, y + 0.5 * (1.0 - hung), 1.0), turn: 0.03 * boil, size: big * pop(since) * go(SORRY.1 - SORRY.0 - t) }
        }
        Mark::Drop | Mark::Vein => return None,
        Mark::Sparkle => {
            // One after another, each over as soon as it has shone.
            let since = t - 0.16 * k;
            let shine = (since / 0.75).clamp(0.0, 1.0);
            let (x, y, big) = [(1.45, 0.95, 0.62), (-1.5, 0.55, 0.42), (1.75, 0.05, 0.36)][n];
            Piece { at: Vec3::new(x, y + 0.15 * shine, 0.7), turn: 0.35 * shine, size: big * pop(since) * (1.0 - shine * shine) }
        }
    })
}

/// A flat shape with an inked edge, drawn from its corners, anticlockwise.
fn cut(corners: &[Vec2], fill: Rgb, edge: f32) -> Skin {
    let n = corners.len();
    let square = |a: Vec2, b: Vec2| -(b - a).normalize_or_zero().perp();
    let mut edged = Vec::with_capacity(n);
    for i in 0..n {
        let at = corners[i];
        let (a, b) = (square(corners[(i + n - 1) % n], at), square(at, corners[(i + 1) % n]));
        // Sharp corners stay sharp, up to a point.
        edged.push(at + (a + b) / (1.0 + a.dot(b)).max(0.35) * edge);
    }
    let mut skin = Skin::default();
    for (outline, z, colour) in [(&edged[..], 0.0, hex(0x241c2c)), (corners, 0.02, fill)] {
        let middle = outline.iter().sum::<Vec2>() / n as f32;
        let points: Vec<Vec3> = std::iter::once(&middle).chain(outline).map(|p| p.extend(z)).collect();
        // As light as the day is, whichever way it is seen from: `show` keeps
        // these pointing at the sky, near enough.
        let normals = vec![Vec3::Y; n + 1];
        let faces = (0..n as u32).flat_map(|i| [0, i + 1, (i + 1) % n as u32 + 1]).collect();
        skin.add(Skin { points, normals, colours: vec![colour; n + 1], faces });
    }
    skin
}

/// Points taking turns at two distances from the middle.
fn star(points: usize, inner: f32) -> Vec<Vec2> {
    (0..points * 2).map(|i| Vec2::from_angle(PI / 2.0 + i as f32 * PI / points as f32) * if i % 2 == 0 { 1.0 } else { inner }).collect()
}

/// Four bent strokes with their elbows together.
fn vein() -> Skin {
    let mut skin = Skin::default();
    let (a, b, c) = (Vec2::new(1.0, 0.2), Vec2::splat(0.2), Vec2::new(0.2, 1.0));
    // One edge of a stroke, `t` of the way along it.
    let edge = |t: f32, side: f32| {
        let way = (b - a).lerp(c - b, t).normalize_or(Vec2::NEG_X);
        a.lerp(b, t).lerp(b.lerp(c, t), t) - way.perp() * side * 0.13 * (0.35 + 0.65 * (t * PI).sin())
    };
    for quarter in 0..4 {
        let turn = Vec2::from_angle(quarter as f32 * PI / 2.0);
        // In short lengths, so that each can be filled from its middle.
        for i in 0..6 {
            let (t, u) = (i as f32 / 6.0, (i + 1) as f32 / 6.0);
            let corners = [edge(t, 1.0), edge(u, 1.0), edge(u, -1.0), edge(t, -1.0)].map(|p| turn.rotate(p));
            skin.add(cut(&corners, hex(0xd8262c), 0.09));
        }
    }
    skin
}

fn drop() -> Skin {
    let round = |i: usize| {
        let a = i as f32 / 20.0 * TAU;
        Vec2::new(-0.62 * a.sin() * (a / 2.0).sin().powf(1.4), a.cos())
    };
    let mut skin = cut(&(0..20).map(round).collect::<Vec<_>>(), hex(0x8fd4f2), 0.16);
    let glint = |i: usize| Vec2::new(-0.2, -0.4) + Vec2::from_angle(i as f32 / 10.0 * TAU) * Vec2::new(0.1, 0.2);
    let mut shine = cut(&(0..10).map(glint).collect::<Vec<_>>(), Vec3::ONE, 0.0);
    shine.colours.fill(Vec3::ONE);
    for p in &mut shine.points {
        p.z += 0.03;
    }
    skin.add(shine);
    skin
}

fn draw(mark: Mark) -> Skin {
    match mark {
        Mark::Fright => {
            let mut wedge = cut(&[Vec2::new(-0.1, -0.5), Vec2::new(0.1, -0.5), Vec2::new(0.27, 0.5), Vec2::new(-0.27, 0.42)], hex(0xfff6dc), 0.09);
            // These are never seen upright: the middle one lies this far over.
            wedge.normals.fill(Vec2::from_angle(PI - 0.77).extend(0.0));
            wedge
        }
        Mark::Stars => cut(&star(5, 0.48), hex(0xffcf3f), 0.2),
        Mark::Sparkle => cut(&star(4, 0.24), hex(0xfff0a8), 0.13),
        Mark::Gloom => cut(&[Vec2::new(-0.02, -0.5), Vec2::new(0.02, -0.5), Vec2::new(0.09, 0.5), Vec2::new(-0.09, 0.5)], hex(0x5b63b0), 0.05),
        Mark::Drop => drop(),
        Mark::Vein => vein(),
    }
}

const ALL: [Mark; 6] = [Mark::Fright, Mark::Stars, Mark::Drop, Mark::Vein, Mark::Sparkle, Mark::Gloom];
/// How many pieces there are to go round everybody. The nearest get them.
const POOL: usize = 24;

#[derive(Resource)]
struct Drawn([Handle<Mesh>; ALL.len()]);

#[derive(Component)]
struct Slip(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, lay_out).add_systems(Update, show.in_set(crate::Stage::Surroundings));
}

fn lay_out(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let paint = materials.add(StandardMaterial { perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
    let drawn = ALL.map(|mark| meshes.add(draw(mark).mesh(1.0)));
    for n in 0..POOL {
        commands.spawn((Slip(n), Mesh3d(drawn[0].clone()), MeshMaterial3d(paint.clone()), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster, NotShadowReceiver));
    }
    commands.insert_resource(Drawn(drawn));
}

#[allow(clippy::type_complexity)]
fn show(
    play: Res<crate::Play>,
    drawn: Res<Drawn>,
    figures: Query<(&Puppet, &Head, &Transform), Without<Slip>>,
    bones: Query<&Transform, Without<Slip>>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Slip>)>,
    mut slips: Query<(&Slip, &mut Transform, &mut Visibility, &mut Mesh3d)>,
    mut out: Local<Vec<(f32, usize, Transform)>>,
) {
    let (eye, lens) = *cam;
    let fov = if let Projection::Perspective(lens) = lens { lens.fov } else { 1.0 };
    out.clear();
    for (puppet, head, root) in &figures {
        let Some(p) = play.game.people.get(puppet.who).filter(|p| p.outdoors() && puppet.near) else {
            continue;
        };
        let (Some((mark, t)), Ok(bone)) = (mark(p), bones.get(head.bone)) else {
            continue;
        };
        let middle = root.transform_point(bone.translation);
        let far = middle.distance(eye.translation) * fov;
        if far > FAR {
            continue;
        }
        let k = skull(&p.build) * bone.scale.x;
        // Drawn bolder from further off, the way it would be in a wide panel.
        let bold = (far / 4.0).clamp(1.0, 2.0);
        for piece in (0..PIECES).filter_map(|n| piece(mark, n, t)).filter(|piece| piece.size > 0.01) {
            let at = middle + eye.rotation * (piece.at * k * (1.0 + 0.3 * (bold - 1.0)));
            let to = Transform { translation: at, rotation: eye.rotation * Quat::from_rotation_z(piece.turn), scale: Vec3::splat(piece.size * k * bold) };
            out.push((far, mark as usize, to));
        }
    }
    if out.len() > POOL {
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    for (slip, mut at, mut seen, mut mesh) in &mut slips {
        let Some((_, mark, to)) = out.get(slip.0) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        if mesh.0 != drawn.0[*mark] {
            mesh.0 = drawn.0[*mark].clone();
        }
        at.set_if_neq(*to);
        seen.set_if_neq(Visibility::Visible);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_for_things_that_happen_and_do_not_outstay_them() {
        let game = tango_core::game::Game::new(42);
        let mut p = game.people[tango_core::island::MARO].clone();
        (p.wave, p.shrug, p.body) = (0.0, 0.0, None);
        for quiet in [Doing::Walking, Doing::Pause(0.1), Doing::Carrying, Doing::Football] {
            p.doing = quiet;
            assert_eq!(mark(&p), None, "{quiet:?}");
        }
        p.doing = Doing::Reeling(0.1);
        assert_eq!(mark(&p), Some((Mark::Fright, 0.1)));
        p.doing = Doing::Reeling(2.0);
        assert_eq!(mark(&p), None);
        // Whatever comes out has shrunk to nothing by the time it is taken away.
        for (mark, long) in [(Mark::Fright, FRIGHT), (Mark::Stars, DIZZY.1 - DIZZY.0), (Mark::Drop, SWEAT.1), (Mark::Vein, GRUDGE), (Mark::Sparkle, JOY), (Mark::Gloom, SORRY.1 - SORRY.0)] {
            let size = |t: f32| (0..PIECES).filter_map(|n| piece(mark, n, t)).map(|p| p.size).fold(0.0, f32::max);
            assert!(size(0.0) < 0.05 && size(0.15) > 0.2 && size(long - 0.001) < 0.05, "{mark:?}: {} {} {}", size(0.0), size(0.15), size(long - 0.001));
        }
    }

    #[test]
    fn every_mark_is_drawn_facing_whoever_is_looking() {
        for mark in ALL {
            let skin = draw(mark);
            for f in skin.faces.chunks_exact(3) {
                let [a, b, c] = [f[0], f[1], f[2]].map(|i| skin.points[i as usize]);
                assert!((b - a).cross(c - a).z > -1e-3, "{mark:?} has a face turned away");
            }
        }
    }
}
