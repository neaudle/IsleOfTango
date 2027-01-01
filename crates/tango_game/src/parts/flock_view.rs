// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sheep as you see them: the models stand on the ground with the nose along -z, and the neck,
//! the head, each leg and the bell turn about their own origins. What each is doing comes from
//! `tango_core::flock`; how it gets from one thing to the next is worked out here. Biscuit is drawn
//! here too while it is off by itself and only cargo.

use crate::models::{Model, model};
use crate::rest::{Settle, in_detail, unseen};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};
use tango_core::flock::{Doing, Flock, Sort};

/// Where the neck leaves the body, how far along it the head and the collar are, and the top of a leg.
const SHOULDERS: Vec3 = Vec3::new(0.0, 0.52, -0.25);
const NAPE: f32 = 0.215;
const COLLAR: f32 = 0.13;
const HIP: Vec3 = Vec3::new(0.105, 0.295, 0.24);
const FORE: f32 = -0.21;
/// How much lower the body is with the legs folded under it.
const DOWN: f32 = 0.24;
/// The one that is not the colour of the others.
const BLACK: usize = 6;
/// What is left on them straight after the shears is not worth drawing.
const BARE: f32 = 0.06;

#[derive(Component)]
struct Woolly {
    which: usize,
    clock: f32,
    /// How far through a stride it is, rad.
    stride: f32,
    /// How steeply the neck goes up and the face looks up, rad, and how far round it looks.
    neck: f32,
    face: f32,
    round: f32,
    /// 0 on its feet .. 1 lying down.
    down: f32,
    /// How fast the bell swings, and how far it is from hanging straight.
    swing: f32,
    hangs: f32,
}

#[derive(Component, Clone, Copy)]
enum Part {
    Body,
    /// The fleece, on the body and on the neck.
    Wool,
    Neck,
    Head,
    /// Fore or hind, and which side.
    Leg(bool, f32),
    Bell,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, pose.in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, play: Res<crate::Play>) {
    let Some(flock) = &play.game.flock else { return };
    for (which, sheep) in flock.all.iter().enumerate() {
        let woolly = Woolly { which, clock: which as f32 * 2.3, stride: which as f32, neck: 0.85, face: -0.25, round: 0.0, down: 0.0, swing: 0.0, hangs: 0.0 };
        let root = commands.spawn((woolly, Transform::from_scale(Vec3::splat(sheep.size)), Visibility::Visible)).id();
        let mut hang = |on: Entity, part: Part, model: Model, at: Transform| commands.spawn((part, model, at, Visibility::Inherited, ChildOf(on))).id();
        let none = Transform::IDENTITY;
        let (fleece, scruff) = if which == BLACK { (model!("sheep-wool-black.glb"), model!("sheep-neck-wool-black.glb")) } else { (model!("sheep-wool.glb"), model!("sheep-neck-wool.glb")) };
        let body = hang(root, Part::Body, model!("sheep-body.glb"), none);
        hang(body, Part::Wool, fleece, none);
        let neck = hang(body, Part::Neck, model!("sheep-neck.glb"), Transform::from_translation(SHOULDERS));
        hang(neck, Part::Wool, scruff, none);
        let head = hang(neck, Part::Head, model!("sheep-head.glb"), none);
        for side in [-1.0, 1.0] {
            hang(body, Part::Leg(true, side), model!("sheep-leg.glb"), none);
            hang(body, Part::Leg(false, side), model!("sheep-leg.glb"), none);
        }
        if sheep.sort == Sort::Bell {
            hang(neck, Part::Bell, model!("sheep-bell.glb"), none);
        }
        let mut still = |on: Entity, model: Model, at: Transform| {
            commands.spawn((model, at, Visibility::Inherited, ChildOf(on)));
        };
        if sheep.sort == Sort::Bell {
            still(neck, model!("sheep-collar.glb"), Transform::from_xyz(0.0, 0.0, -COLLAR).with_scale(Vec3::new(1.5, 1.32, 1.0)));
        }
        if sheep.sort == Sort::Ram {
            still(head, model!("sheep-horns.glb"), Transform::from_scale(Vec3::splat(1.15)));
        }
    }
}

/// How steeply the neck goes up and the face looks up in each thing they do, rad.
fn carriage(doing: Doing) -> (f32, f32) {
    match doing {
        Doing::Grazing => (-0.8, -1.15),
        Doing::Looking => (1.0, -0.12),
        Doing::Walking => (0.62, -0.35),
        Doing::Running => (0.45, -0.1),
        Doing::Lying => (0.8, -0.3),
        // The top of the head first.
        Doing::Pawing => (-0.12, -1.0),
        Doing::Charging => (-0.05, -1.1),
    }
}

fn pose(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut roots: Query<(&mut Woolly, &mut Transform, &Children)>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility, Option<&Children>), Without<Woolly>>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Woolly>, Without<Part>)>,
) {
    let game = &play.game;
    let Some(flock) = &game.flock else { return };
    let dt = time.delta_secs().min(0.1);
    let fleece = flock.fleece(game.clock);
    for (mut w, mut root, children) in &mut roots {
        let Some(s) = flock.all.get(w.which) else { continue };
        let mut doing = s.doing;
        // On somebody's back, or in the claw with nothing under its feet.
        let (mut rides, mut dangles) = (false, false);
        let to = match stray(flock, w.which).then(|| game.stray_lamb()).flatten() {
            Some(i) => {
                let item = &game.items[i];
                (dangles, rides) = (item.carried || item.vel.y.abs() > 1.5, game.aboard(i) || game.on_trailer(i));
                rides &= !dangles;
                doing = Doing::Looking;
                let (pos, rot) = if item.carried || item.asleep { (game.shown(item.pos, Vec3::ZERO), item.rot) } else { game.shown_pose(item.pos, item.rot, item.vel, item.ang) };
                Transform { translation: pos - rot * Vec3::Y * item.half.y, rotation: rot, scale: root.scale }
            }
            None => {
                let at = s.pos + s.vel * game.carried_over();
                let n = game.world.normal(at.x, at.y);
                // Legs go straight down; it is the back that follows the hill, and not all the way.
                let lean = Quat::IDENTITY.slerp(Quat::from_rotation_arc(Vec3::Y, n), if doing == Doing::Lying { 1.0 } else { 0.7 });
                let pos = Vec3::new(at.x, game.world.height(at.x, at.y) + s.up, at.y);
                Transform { translation: pos, rotation: lean * Quat::from_rotation_y(-s.heading), scale: root.scale }
            }
        };
        let near = in_detail(cam.0, cam.1, to.translation, 1.2);
        root.settle_within(to, unseen(cam.0, cam.1, to.translation));
        if !near {
            continue;
        }
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        w.clock += dt;
        let (t, pace) = (w.clock, if dangles || rides { 0.0 } else { s.vel.length() });
        // Longer strides and not only quicker ones.
        w.stride = (w.stride + TAU * pace / ((0.55 + 0.17 * pace) * s.size.sqrt()) * dt) % TAU;
        let (neck, face) = carriage(doing);
        let chews = if doing == Doing::Grazing { 0.05 * (t * 9.0).sin() * (t * 0.9).sin().max(0.0) } else { 0.0 };
        w.neck += (neck - w.neck) * ease(if doing == Doing::Running { 9.0 } else { 4.0 });
        w.face += (face + chews - w.face) * ease(6.0);
        let round = match doing {
            Doing::Looking | Doing::Lying => 0.55 * (t * 0.45 + w.which as f32).sin() * (t * 0.17).sin(),
            Doing::Grazing => 0.3 * (t * 0.5).sin(),
            _ => 0.0,
        };
        w.round += (round - w.round) * ease(3.0);
        w.down += ((doing == Doing::Lying || rides) as u8 as f32 - w.down) * ease(3.0);
        // Left behind by every step, and then it catches up.
        let gallop = ((pace - 1.8) / 1.5).clamp(0.0, 1.0);
        let jog = (w.stride * 2.0).sin() * pace.min(3.0) * 9.0 + if s.up > 0.0 { 14.0 } else { 0.0 } + if chews != 0.0 { chews * 60.0 } else { 0.0 };
        w.swing += (jog - 160.0 * w.hangs - 5.0 * w.swing) * dt;
        w.hangs = (w.hangs + w.swing * dt).clamp(-0.9, 0.9);
        let rock = gallop * 0.13 * w.stride.sin();
        let breath = 1.0 + 0.008 * (t * 2.1).sin();
        let reach = if pace > 0.05 { (0.22 + 0.16 * pace).min(0.75) } else { 0.0 };
        let put = |part: Part, tf: &mut Transform| match part {
            Part::Body => {
                let step = 0.012 * (w.stride * 2.0).cos() * (1.0 - gallop) * pace.min(1.0) + gallop * 0.05 * w.stride.cos();
                tf.translation = Vec3::Y * (step - DOWN * w.down);
                tf.rotation = Quat::from_rotation_x(rock);
            }
            // Grown out evenly, from close to the skin.
            Part::Wool => tf.scale = Vec3::new(breath, 1.0, 1.0) * (0.84 + 0.16 * fleece),
            Part::Neck => {
                tf.translation = SHOULDERS;
                tf.rotation = Quat::from_rotation_y(w.round * 0.5) * Quat::from_rotation_x(w.neck - rock + 0.05 * (w.stride * 2.0).sin() * pace.min(1.0));
            }
            Part::Head => {
                tf.translation = Vec3::NEG_Z * NAPE;
                tf.rotation = Quat::from_rotation_x(-w.neck) * Quat::from_rotation_y(w.round * 0.6) * Quat::from_rotation_x(w.face);
                tf.scale = Vec3::splat(if s.small() { 1.3 } else { 1.0 });
            }
            Part::Leg(fore, side) => {
                let beat = match (fore, side > 0.0) {
                    (true, true) => 0.25,
                    (true, false) => 0.75,
                    (false, true) => 0.0,
                    (false, false) => 0.5,
                };
                // One after another at a walk; flat out, the two in front and then the two behind.
                let bound = if fore { 0.5 } else { 0.0 } + 0.04 * side;
                let step = (w.stride + TAU * beat).sin() * (1.0 - gallop) + (w.stride + TAU * bound).sin() * gallop;
                let paws = if doing == Doing::Pawing && fore && side > 0.0 { 0.45 + 0.5 * (t * 11.0).sin() } else { 0.0 };
                // All four out stiff in the air, and hanging in the claw.
                let air = if s.up > 0.02 { if fore { 0.45 } else { -0.45 } } else { 0.0 };
                let hang = if dangles { 0.12 * (t * 5.0 + side + fore as u8 as f32).sin() } else { 0.0 };
                let folded = if fore { 1.0 } else { 0.9 } * FRAC_PI_2;
                tf.translation = Vec3::new(side * HIP.x, HIP.y + 0.02 * w.down, if fore { FORE + 0.1 * w.down } else { HIP.z - 0.1 * w.down });
                tf.rotation = Quat::from_rotation_x((step * reach + paws + air + hang - rock) * (1.0 - w.down) + folded * w.down);
            }
            Part::Bell => {
                tf.translation = Vec3::new(0.0, -0.15, -COLLAR);
                tf.rotation = Quat::from_rotation_x(-w.neck) * Quat::from_rotation_z(w.hangs) * Quat::from_rotation_x(0.4 * w.hangs);
            }
        };
        let mut below: Vec<Entity> = children.iter().collect();
        while let Some(id) = below.pop() {
            let Ok((part, mut now, mut seen, kids)) = parts.get_mut(id) else { continue };
            let mut tf = *now;
            put(*part, &mut tf);
            now.settle(tf);
            if matches!(part, Part::Wool) {
                seen.set_if_neq(if fleece < BARE && !s.small() { Visibility::Hidden } else { Visibility::Inherited });
            }
            below.extend(kids.into_iter().flat_map(|k| k.iter()));
        }
    }
}

/// Whether this is the one that is off somewhere.
fn stray(flock: &Flock, which: usize) -> bool {
    flock.stray && flock.all[which].sort == Sort::Biscuit
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How high the sole of each hoof and the underneath of the chin are over the ground, by sheep.
    fn stood(doing: Doing) -> Vec<(Sort, Vec<f32>, f32)> {
        let mut play = crate::Play::fresh();
        let eye = play.game.flock.as_ref().unwrap().middle();
        for s in &mut play.game.flock.as_mut().unwrap().all {
            (s.doing, s.vel) = (doing, Vec2::ZERO);
        }
        let high = play.game.world.height(eye.x, eye.y);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).insert_resource(play).add_systems(Startup, setup).add_systems(Update, pose);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(50)));
        app.world_mut().spawn((crate::MainCam, Transform::from_xyz(eye.x, high + 6.0, eye.y), Projection::default()));
        for _ in 0..80 {
            app.update();
        }
        let world = app.world_mut();
        let all: Vec<(Entity, usize)> = world.query::<(Entity, &Woolly)>().iter(world).map(|(e, w)| (e, w.which)).collect();
        let pieces: Vec<(Entity, Part)> = world.query::<(Entity, &Part)>().iter(world).map(|(e, p)| (e, *p)).collect();
        let flock = world.resource::<crate::Play>().game.flock.clone().unwrap();
        let mut out = Vec::new();
        for (root, which) in all {
            if stray(&flock, which) {
                continue;
            }
            let (mut soles, mut chin) = (Vec::new(), 0.0);
            for &(piece, part) in &pieces {
                let mut at = Mat4::IDENTITY;
                let mut on = Some(piece);
                let mut mine = false;
                while let Some(e) = on {
                    at = world.get::<Transform>(e).unwrap().to_matrix() * at;
                    mine |= e == root;
                    on = world.get::<ChildOf>(e).map(|c| c.0);
                }
                let over = |p: Vec3| {
                    let p = at.transform_point3(p);
                    p.y - world.resource::<crate::Play>().game.world.height(p.x, p.z)
                };
                match part {
                    Part::Leg(..) if mine => soles.push(over(Vec3::new(0.0, -0.3, -0.014))),
                    Part::Head if mine => chin = over(Vec3::new(0.0, -0.03, -0.26)),
                    _ => {}
                }
            }
            out.push((flock.all[which].sort, soles, chin));
        }
        out
    }

    #[test]
    fn they_stand_on_the_ground_and_get_their_noses_down_to_it() {
        for (sort, soles, chin) in stood(Doing::Grazing) {
            assert_eq!(soles.len(), 4);
            assert!(soles.iter().all(|y| y.abs() < 0.09), "{sort:?} {soles:?}");
            assert!((-0.06..0.24).contains(&chin), "{sort:?} grazes at {chin} m");
        }
        for (sort, soles, chin) in stood(Doing::Looking) {
            assert!(soles.iter().all(|y| y.abs() < 0.09) && chin > 0.25, "{sort:?} {soles:?} {chin}");
        }
    }
}
