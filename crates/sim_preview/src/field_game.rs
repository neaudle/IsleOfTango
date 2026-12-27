//! Football at Hill path, as it is seen.
//!
//! The island plays the match (`sim_core::field_game::play`) a minute at a
//! time. Between minutes the picture steps a copy of the same state, so the
//! ball and every player are where the island will say they were.
pub(crate) mod broadcast;
use crate::{Feed, center};
use bevy::prelude::*;
use sim_core::{
    Act, Content, Id,
    field_game::{
        FieldGame, FieldPhase, SIDES, VENUE,
        play::{self, Habit, Happening, How, MINUTE, Play, Stage, Strike},
    },
};
use std::sync::Mutex;

pub const HALF_LENGTH: f32 = play::HALF_LENGTH;
pub const HALF_WIDTH: f32 = play::HALF_WIDTH;
/// The rough ground a ball can run onto, levelled with the pitch.
pub const APRON: Vec2 = Vec2::new(play::APRON.x + 1., play::APRON.z + 1.);
const GOAL_HALF: f32 = play::GOAL_HALF;
const GOAL_HEIGHT: f32 = play::GOAL_HEIGHT;
const GOAL_SHELF: f32 = 0.7;
const GOAL_DEPTH: f32 = play::GOAL_DEPTH;
const POST: f32 = 0.13;
const TUBE: f32 = 0.06;
const NET_SQUARE: f32 = 0.16;
pub const TEAM_COLORS: [u32; 2] = [0xfcb01c, 0x2491ff];
pub const TURF: f32 = 0.035;
const AREA: f32 = 5.5;
const AREA_HALF: f32 = 6.;
/// Drawn a little over size, so it can be followed from the touchline.
pub(crate) const BALL: f32 = 0.15;

pub fn pitch(data: &Content, room: Id) -> Vec3 {
    // The Hill path anchor is a road junction. Keep both goals clear of traffic.
    center(&data.rooms[room]) + Vec3::new(33., 0., 16.)
}

fn direction(side: usize) -> f32 {
    if side == 0 { 1. } else { -1. }
}

/// The match stepped on from the island's last minute to the moment on screen.
struct Stepped {
    base: Play,
    before: Play,
    now: Play,
}

static STEPPED: Mutex<Option<Stepped>> = Mutex::new(None);
/// Ticks a still is taken past its minute (`rehearse.txt`, `pitch=SECONDS`):
/// a frozen capture otherwise only ever sees the pitch on the minute.
/// Anyone knocked over in the second and a half before it is shown going
/// down; `sim_core`'s ignored `field_game::tests::where_to_look` lists the
/// minutes and seconds of trips, tails and fouls.
static AHEAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn ahead(seconds: f32) {
    let ticks = (seconds.clamp(0., 59.) * play::TICKS as f32) as u32;
    AHEAD.store(ticks, std::sync::atomic::Ordering::Relaxed);
}
/// The same for anything else stepped between minutes (the rope on the green).
pub fn ahead_ticks() -> u32 {
    AHEAD.load(std::sync::atomic::Ordering::Relaxed)
}
/// Collisions the picture has reached and not yet shown: slot and push.
static KNOCKS: Mutex<Vec<(usize, Vec2)>> = Mutex::new(Vec::new());

/// The play one tick either side of the moment on screen, and how far between.
fn seen<R>(feed: &Feed, game: &FieldGame, f: impl FnOnce(&Play, &Play, f32) -> R) -> R {
    if !game.phase.running() {
        return f(&game.play, &game.play, 0.);
    }
    let ahead = f64::from(AHEAD.load(std::sync::atomic::Ordering::Relaxed));
    let ticks = ((feed.view.visual_time() - game.opened as f64) * f64::from(MINUTE) + ahead)
        .clamp(f64::from(game.play.tick), f64::from(game.play.tick + MINUTE));
    let whole = ticks.floor();
    let (target, blend) = (whole as u32, (ticks - whole) as f32);
    let mut cache = STEPPED.lock().unwrap_or_else(|e| e.into_inner());
    let stale = cache
        .as_ref()
        .is_none_or(|c| c.base != game.play || c.before.tick > target);
    if stale {
        *cache = Some(Stepped { base: game.play, before: game.play, now: game.play });
    }
    let c = cache.as_mut().unwrap();
    while c.now.tick <= target {
        c.before = c.now;
        c.now.step();
        let tick = c.now.tick;
        // Stepping a long way at once (a staged still), only what has just happened.
        let fresh = c.now.men.iter().enumerate().filter(|(_, m)| m.on && m.hit.0 == tick && tick + 45 > target);
        if let Ok(mut knocks) = KNOCKS.lock() {
            knocks.extend(fresh.map(|(slot, m)| (slot, Vec2::new(m.hit.1.x, m.hit.1.z))));
        }
    }
    f(&c.before, &c.now, blend)
}

fn flat(p: play::P2) -> Vec3 {
    Vec3::new(p.x, 0., p.z)
}

pub fn player(frame: &crate::bridge::Frame, who: Id) -> Option<(FieldGame, usize)> {
    let game = frame.field_game.as_ref()?;
    let slot = game.players.iter().position(|&p| p == Some(who))?;
    let pose = &frame.poses[who];
    (pose.act == Act::Personal && pose.room == game.room && pose.start == game.started[slot])
        .then_some((*game, slot))
}

/// The side someone is playing for, once sides are picked.
pub fn side(frame: &crate::bridge::Frame, who: Id) -> Option<usize> {
    let (game, slot) = player(frame, who)?;
    matches!(game.phase, FieldPhase::Play | FieldPhase::Finished).then(|| game.side(slot))
}

#[derive(Clone, Copy)]
pub(crate) struct Kick {
    pub side: f32,
    backswing: f32,
    drive: f32,
    pub knee: f32,
}

fn interval(u: f32, start: f32, end: f32) -> f32 {
    ((u - start) / (end - start)).clamp(0., 1.)
}

fn ease(t: f32, from: f32, to: f32) -> f32 {
    let u = interval(t, from, to);
    u * u * (3. - 2. * u)
}

/// Ticks of follow-through drawn after the boot meets the ball.
const FOLLOW: f32 = 9.;

impl Kick {
    /// A swing at `t`: -1 as the leg goes back, 0 at the ball, 1 when it is over.
    fn at(t: f32, power: f32, side: f32) -> Self {
        // The thigh leads. Unfold the shin just before impact so the
        // foot is still accelerating as the ball leaves.
        let swing = ease(t, -0.32, 0.32);
        let load = ease(t, -1., -0.32) * (1. - swing);
        let drive = swing * (1. - ease(t, 0.32, 1.));
        let knee = power * ease(t, -1., -0.25) * (1. - ease(t, -0.25, 0.));
        Self { side, backswing: power * (load - drive), drive, knee }
    }

    fn of(man: &play::Man, blend: f32) -> Option<Self> {
        let t = if man.swing > 0 {
            -(f32::from(man.swing) - blend) / f32::from(man.windup.max(1))
        } else if f32::from(man.swung) < FOLLOW {
            (f32::from(man.swung) + blend) / FOLLOW
        } else {
            return None;
        };
        let power = match man.kind {
            Strike::Shot => 1.,
            Strike::Clear => 0.9,
            Strike::Pass => 0.62,
        };
        Some(Self::at(t.clamp(-1., 1.), power, if man.left_footed { -1. } else { 1. }))
    }

    pub fn thigh(self, hip: f32) -> f32 {
        // At contact the swing is halfway through its arc. Solve the
        // angle for this player's leg length so short legs reach too.
        let contact = -(0.36 / hip).clamp(0., 0.65).asin();
        contact * (2. * self.drive) + 0.22 * self.backswing
    }

    // A boot rolls over its toe as the heel comes up. Use the straight
    // leg as a conservative bound (the paw's knee is farther forward).
    pub fn lift(self, hip: f32, thigh: f32) -> f32 {
        let shin = thigh + self.knee;
        let rise = hip * (1. - 0.5 * (thigh.cos() + shin.cos()));
        (0.23 * shin.sin() - rise).max(0.)
    }

    pub fn balance(self) -> f32 {
        -self.backswing
    }
}

pub(crate) fn kick(feed: &Feed, who: Id) -> Option<Kick> {
    let (game, slot) = player(&feed.view, who)?;
    seen(feed, &game, |_, now, blend| Kick::of(&now.men[slot], blend))
}

/// How far the hips have thrown this player's tail off its line, radians
/// about the upright in the figure's own frame (positive is to the left).
pub fn lash(feed: &Feed, who: Id) -> f32 {
    let Some((game, slot)) = player(&feed.view, who) else { return 0. };
    seen(feed, &game, |before, now, blend| {
        let (a, b) = (before.lash(slot), now.lash(slot));
        let turn = b - a;
        // A heading grows from x toward z, the other way from a turn about the upright.
        -(a + turn.sin().atan2(turn.cos()) * blend).clamp(-1.5, 1.5) * 0.8
    })
}

/// The shoulders go the way the ball is not going.
pub fn lean(feed: &Feed, who: Id) -> Option<f32> {
    let (game, slot) = player(&feed.view, who)?;
    seen(feed, &game, |_, now, blend| {
        let feint = f32::from(now.men[slot].feint);
        (feint != 0.).then(|| {
            let left = (feint.abs() - blend).max(0.) / 8.;
            // In, hold, and out of it.
            0.42 * feint.signum() * (left * (1. - left) * 4.).min(1.)
        })
    })
}

/// What shows of someone's game from the touchline, if anything does.
pub fn habit(game: &FieldGame, slot: usize) -> Option<&'static str> {
    match game.play.men[slot].ways.habit() {
        Habit::Hog => Some("keeps the ball"),
        Habit::Hanger => Some("waits up the pitch"),
        Habit::Grafter => Some("chases everything"),
        Habit::Trickster => Some("full of tricks"),
        Habit::Clogger => Some("hard on shins"),
        Habit::Plain => None,
    }
}

/// Bring the palms together in the plane of the ball throughout the lift.
pub fn throw_arm(feed: &Feed, who: Id, side: f32) -> Option<Quat> {
    let (game, slot) = player(&feed.view, who)?;
    seen(feed, &game, |before, now, blend| {
        let end = now.throw_arms(slot)?;
        let start = before.throw_arms(slot).unwrap_or(end);
        let pitch = start + (end - start) * blend;
        let inward = -side * 0.23 * (-pitch).min(1.);
        Some(Quat::from_rotation_x(pitch) * Quat::from_rotation_z(inward))
    })
}

pub fn arms(feed: &Feed, who: Id, side: f32) -> Option<f32> {
    let (game, slot) = player(&feed.view, who)?;
    seen(feed, &game, |_, now, blend| {
        let man = &now.men[slot];
        if man.dazed > 0 {
            return None;
        }
        if now.appealing(slot) {
            let shake = 0.2 * (now.tick as f32 * 0.7 + slot as f32).sin();
            return match now.said {
                // A paw up: mine.
                Some((_, Happening::Given { by, owned: true, .. })) if by as usize == slot => {
                    (side > 0.).then_some(-2.7)
                }
                // Both arms out at whoever will look.
                _ => Some(-1.75 + shake * side.signum()),
            };
        }
        if side > 0. && now.calling(slot) {
            return Some(-2.55 + 0.2 * (now.tick as f32 * 0.4 + slot as f32).sin());
        }
        if side > 0. && now.asking_for_throw(slot) {
            return Some(-2.4 + 0.24 * (now.tick as f32 * 0.36).sin());
        }
        if let Some(kick) = Kick::of(man, blend) {
            return Some(0.85 * side * kick.side * kick.balance());
        }
        let wave = || -2.25 + 0.32 * (now.tick as f32 * 0.5 + slot as f32).sin();
        if now.held == Some(slot as u8) {
            // Clutched to the chest.
            return Some(-1.2);
        }
        if man.dive > 0 {
            // Both hands thrown at the ball.
            return Some(-2.7);
        }
        if now.keeper(slot) && man.wait > 8 && now.last == Some(slot as u8) {
            // The arm comes through after a throw.
            return Some(-2.5 * f32::from(man.wait - 8) / 12.);
        }
        if let Some(r) = now.rite.filter(|_| game.phase == FieldPhase::Finished) {
            return rite_arms(now, &r, slot, side, wave);
        }
        match now.stage {
            Stage::Goal { side: scored, since, .. }
                if !now.kickabout && now.tick - since < 100 && scored == man.side =>
            {
                Some(wave())
            }
            _ if game.phase == FieldPhase::Finished
                && game.winner().is_none_or(|w| w == usize::from(man.side))
                && now.tick % (30 * 4) < 70 =>
            {
                Some(wave())
            }
            _ => None,
        }
    })
}

/// What the arms are doing in whatever Hill path does after the whistle.
fn rite_arms(now: &Play, r: &play::Rite, slot: usize, side: f32, wave: impl Fn() -> f32) -> Option<f32> {
    use play::{Act as Rite, Beat, End};
    let t = now.tick as f32;
    let me = &now.men[slot];
    let subject = &now.men[r.subject as usize];
    let mine = slot == r.subject as usize;
    let there = r.there(slot, now.tick);
    let near = (subject.at - me.at).len();
    let glad = matches!(r.end, End::Kept | End::Scored) && now.tick - r.since < 5 * play::TICKS;
    match (r.act, r.beat) {
        (_, Beat::Done) if glad && (there || mine) => Some(wave()),
        (Rite::LastKick, Beat::Done) if r.end == End::Saved && slot == r.keeper as usize => Some(wave()),
        // Hands on head.
        (Rite::LastKick, Beat::Done) if r.end == End::Missed && mine => Some(-2.9),
        (_, Beat::Done) => None,
        // In the air: arms and legs anywhere.
        (Rite::Toss, Beat::Aloft | Beat::Dropped) if mine => {
            Some(-2.1 + 0.7 * (t * 0.45 + side).sin())
        }
        (Rite::Toss, Beat::Hoist | Beat::Caught | Beat::Lower) if mine => Some(-1.9),
        (Rite::Toss, Beat::Gather) if there && near < 1.6 => Some(-1.1),
        (Rite::Toss, Beat::Dropped) if there => Some(-0.9),
        // Straight up under the weight, and reaching after it.
        (Rite::Toss, _) if there && r.lifting() && near < 1.4 => {
            Some(-2.85 + 0.12 * (subject.air - play::HELD).clamp(-1., 1.))
        }
        (Rite::Heap, Beat::Chase) if there => Some(-1.35),
        (Rite::Heap, Beat::Chase) if mine => Some(-0.5 * side.signum() * (t * 0.6).sin()),
        // Clapping, and a slap on the back as they pass.
        (Rite::Tunnel, Beat::Gather | Beat::Walk) if there => Some(if near < 1.3 && r.beat == Beat::Walk {
            -2.0 + 0.5 * (t * 0.9 + slot as f32).sin()
        } else {
            -1.05 + 0.22 * (t * 0.8 + slot as f32).sin() * side.signum()
        }),
        // Whoever only watches claps along, some of them.
        (Rite::Toss | Rite::Tunnel, Beat::Aloft | Beat::Caught | Beat::Walk) if !there && !mine && slot % 3 != 0 => {
            Some(-1.0 + 0.2 * (t * 0.7 + slot as f32 * 1.3).sin() * side.signum())
        }
        _ => None,
    }
}

/// How high other people's hands have somebody, and how far onto their
/// back they have gone (0 upright, 1 flat).
pub fn aloft(feed: &Feed, who: Id) -> Option<(f32, f32)> {
    let (game, slot) = player(&feed.view, who)?;
    if game.phase != FieldPhase::Finished {
        return None;
    }
    seen(feed, &game, |before, now, blend| {
        let r = now.rite.filter(|r| r.subject as usize == slot && r.act == play::Act::Toss)?;
        let (a, b) = (before.men[slot].air, now.men[slot].air);
        let air = a + (b - a) * blend;
        let down = r.beat == play::Beat::Dropped;
        (air > 0.01 && !down || air > 0.5).then(|| (air, (air / play::HELD).clamp(0., 1.)))
    })
}

pub fn pose(feed: &Feed, who: Id) -> Option<(Vec3, f64, bool)> {
    let game = feed.view.field_game.as_ref()?;
    let pose = &feed.view.poses[who];
    if pose.room == game.room && pose.act == Act::Personal
        && let Some(place) = game.touchline.iter().position(|v| {
            v.is_some_and(|(adult, _, start)| adult == who && start == pose.start)
        })
    {
        // Leave the halfway line clear for substitutes.
        let x = (2.6 + (place / 2) as f32 * 2.3) * if place % 2 == 0 { -1. } else { 1. };
        let at = Vec3::new(x, 0., -play::HALF_WIDTH - 2.3 - 0.3 * (place % 3) as f32);
        let toward = ball(feed, game) - at;
        return Some((pitch(&feed.data, game.room) + at, f64::from(toward.z.atan2(toward.x)), false));
    }
    if game.waiting == Some((who, pose.start)) && pose.room == game.room && pose.act == Act::Personal {
        let at = Vec3::new(0., 0., -play::HALF_WIDTH - 2.);
        let toward = ball(feed, game) - at;
        return Some((pitch(&feed.data, game.room) + at, f64::from(toward.z.atan2(toward.x)), false));
    }
    let (game, slot) = player(&feed.view, who)?;
    let (at, heading, moving) = seen(feed, &game, |before, now, blend| {
        let (a, b) = (&before.men[slot], &now.men[slot]);
        let turn = b.face - a.face;
        let face = a.face + turn.sin().atan2(turn.cos()) * blend;
        (flat(a.at.lerp(b.at, blend)), face, b.vel.len() > 0.5)
    });
    Some((pitch(&feed.data, game.room) + at, f64::from(heading), moving))
}

/// Where the ball is, from the turf up to its centre.
pub(crate) fn ball(feed: &Feed, game: &FieldGame) -> Vec3 {
    seen(feed, game, |before, now, blend| {
        flat(before.ball.lerp(now.ball, blend))
            + Vec3::Y * (before.height + (now.height - before.height) * blend - play::BALL)
    })
}

#[derive(Component)]
pub enum FieldProp {
    Ball,
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    feed: Res<Feed>,
) {
    let Some(room) = feed.data.rooms.iter().position(|r| r.key == VENUE) else {
        return;
    };
    let at = pitch(&feed.data, room);
    let chalk = materials.add(Color::srgb(0.91, 0.89, 0.73));
    let grass = materials.add(Color::srgb(0.26, 0.38, 0.14));
    let colors = TEAM_COLORS.map(|c| materials.add(crate::style::color(c)));
    let mut marking = |offset: Vec3, size: Vec3, material: Handle<StandardMaterial>| {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(material),
            Transform::from_translation(at + offset),
        ));
    };
    marking(
        Vec3::Y * (TURF - 0.02),
        Vec3::new(2. * HALF_LENGTH, 0.04, 2. * HALF_WIDTH),
        grass,
    );
    for z in [-HALF_WIDTH, HALF_WIDTH] {
        marking(
            Vec3::new(0., 0.06, z),
            Vec3::new(2. * HALF_LENGTH, 0.05, 0.25),
            chalk.clone(),
        );
    }
    for x in [-HALF_LENGTH, 0., HALF_LENGTH] {
        marking(
            Vec3::new(x, 0.06, 0.),
            Vec3::new(0.25, 0.05, 2. * HALF_WIDTH),
            chalk.clone(),
        );
    }
    // Goal areas and the centre spot.
    for side in [-1., 1.] {
        let x = side * (HALF_LENGTH - AREA);
        marking(
            Vec3::new(x, 0.06, 0.),
            Vec3::new(0.2, 0.05, 2. * AREA_HALF),
            chalk.clone(),
        );
        for z in [-AREA_HALF, AREA_HALF] {
            marking(
                Vec3::new(side * (HALF_LENGTH - AREA / 2.), 0.06, z),
                Vec3::new(AREA, 0.05, 0.2),
                chalk.clone(),
            );
        }
    }
    marking(Vec3::Y * 0.06, Vec3::new(0.5, 0.05, 0.5), chalk.clone());

    // Each goal: a painted frame, a steel back frame and a net hung over it.
    let paint = materials.add(StandardMaterial {
        base_color: Color::srgb(0.93, 0.92, 0.86),
        perceptual_roughness: 0.6,
        ..default()
    });
    let steel = materials.add(Color::srgb(0.42, 0.44, 0.45));
    let net = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(netting())),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 1.,
        ..default()
    });
    let net_mesh = meshes.add(net_mesh());
    let slope = Vec2::new(GOAL_DEPTH - GOAL_SHELF, GOAL_HEIGHT);
    for (side, color) in colors.iter().enumerate() {
        // `out` points from the goal line away from the pitch.
        let out = -direction(side);
        let turn = Quat::from_rotation_y(if out > 0. { 0. } else { std::f32::consts::PI });
        let mut bar = |local: Vec3, size: Vec3, tilt: f32, material: &Handle<StandardMaterial>| {
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::from_size(size))),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(at + Vec3::X * out * HALF_LENGTH + turn * local)
                    .with_rotation(turn * Quat::from_rotation_z(tilt)),
            ));
        };
        for z in [-GOAL_HALF, GOAL_HALF] {
            bar(Vec3::new(0., GOAL_HEIGHT / 2., z), Vec3::new(POST, GOAL_HEIGHT, POST), 0., &paint);
            // A band in the colour of the side defending this goal.
            bar(Vec3::new(0., 0.35, z), Vec3::new(POST + 0.02, 0.3, POST + 0.02), 0., color);
            bar(Vec3::new(GOAL_SHELF / 2., GOAL_HEIGHT, z), Vec3::new(GOAL_SHELF, TUBE, TUBE), 0., &steel);
            bar(
                Vec3::new((GOAL_SHELF + GOAL_DEPTH) / 2., GOAL_HEIGHT / 2., z),
                Vec3::new(TUBE, slope.length(), TUBE),
                slope.x.atan2(slope.y),
                &steel,
            );
            bar(Vec3::new(GOAL_DEPTH / 2., TUBE / 2., z), Vec3::new(GOAL_DEPTH, TUBE, TUBE), 0., &steel);
        }
        bar(
            Vec3::new(0., GOAL_HEIGHT, 0.),
            Vec3::new(POST, POST, 2. * GOAL_HALF + POST),
            0.,
            &paint,
        );
        bar(Vec3::new(GOAL_SHELF, GOAL_HEIGHT, 0.), Vec3::new(TUBE, TUBE, 2. * GOAL_HALF), 0., &steel);
        bar(Vec3::new(GOAL_DEPTH, TUBE / 2., 0.), Vec3::new(TUBE, TUBE, 2. * GOAL_HALF), 0., &steel);
        commands.spawn((
            Mesh3d(net_mesh.clone()),
            MeshMaterial3d(net.clone()),
            Transform::from_translation(at + Vec3::X * out * HALF_LENGTH).with_rotation(turn),
        ));
    }

    let ball = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(patches())),
        emissive: LinearRgba::rgb(0.1, 0.09, 0.07),
        perceptual_roughness: 0.7,
        ..default()
    });
    commands.spawn((
        FieldProp::Ball,
        Mesh3d(meshes.add(Sphere::new(BALL).mesh().uv(24, 12))),
        MeshMaterial3d(ball),
        Transform::default(),
        Visibility::Hidden,
    ));
}

/// The net of one goal standing at the origin with its mouth facing -X:
/// a roof shelf, a sloping back and two sides, with texture coordinates in
/// net squares so the knotted mesh keeps one size on every panel.
fn net_mesh() -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let (h, w, shelf, depth) = (GOAL_HEIGHT, GOAL_HALF, GOAL_SHELF, GOAL_DEPTH);
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut nor: Vec<[f32; 3]> = Vec::new();
    let mut uv: Vec<[f32; 2]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    // Corners in order around the panel, with each corner's place on the cloth in metres.
    let mut panel = |corners: [(Vec3, Vec2); 4]| {
        let base = pos.len() as u32;
        let n = (corners[1].0 - corners[0].0)
            .cross(corners[2].0 - corners[0].0)
            .normalize();
        for (p, t) in corners {
            pos.push(p.to_array());
            nor.push(n.to_array());
            uv.push((t / NET_SQUARE).to_array());
        }
        idx.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    };
    let fall = Vec2::new(depth - shelf, h).length();
    panel([
        (Vec3::new(0., h, -w), Vec2::new(0., 0.)),
        (Vec3::new(0., h, w), Vec2::new(2. * w, 0.)),
        (Vec3::new(shelf, h, w), Vec2::new(2. * w, shelf)),
        (Vec3::new(shelf, h, -w), Vec2::new(0., shelf)),
    ]);
    panel([
        (Vec3::new(shelf, h, -w), Vec2::new(0., 0.)),
        (Vec3::new(shelf, h, w), Vec2::new(2. * w, 0.)),
        (Vec3::new(depth, 0., w), Vec2::new(2. * w, fall)),
        (Vec3::new(depth, 0., -w), Vec2::new(0., fall)),
    ]);
    for z in [-w, w] {
        panel([
            (Vec3::new(0., 0., z), Vec2::new(0., 0.)),
            (Vec3::new(0., h, z), Vec2::new(0., h)),
            (Vec3::new(shelf, h, z), Vec2::new(shelf, h)),
            (Vec3::new(depth, 0., z), Vec2::new(depth, 0.)),
        ]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

/// One square of knotted cord: pale strands round a nearly clear opening.
/// The opening keeps a faint veil so the net still reads from across the pitch.
fn netting() -> Image {
    use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    const N: u32 = 32;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let cord = x < 4 || y < 4;
            data.extend([236, 234, 222, if cord { 235 } else { 34 }]);
        }
    }
    let mut image = Image::new(
        Extent3d { width: N, height: N, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// Pale leather with twelve dark patches, so a rolling ball visibly turns.
fn patches() -> Image {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    const W: u32 = 96;
    const H: u32 = 48;
    let phi = (1. + 5f32.sqrt()) / 2.;
    let mut spots = Vec::new();
    for a in [-1., 1.] {
        for b in [-phi, phi] {
            spots.extend(
                [Vec3::new(0., a, b), Vec3::new(a, b, 0.), Vec3::new(b, 0., a)].map(Vec3::normalize),
            );
        }
    }
    let mut data = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        let lat = (y as f32 + 0.5) / H as f32 * std::f32::consts::PI;
        for x in 0..W {
            let lon = (x as f32 + 0.5) / W as f32 * std::f32::consts::TAU;
            let dir = Vec3::new(lat.sin() * lon.cos(), lat.cos(), lat.sin() * lon.sin());
            let dark = spots.iter().any(|s| s.dot(dir) > 0.93);
            data.extend(if dark { [52, 44, 40, 255] } else { [244, 234, 208, 255] });
        }
    }
    Image::new(
        Extent3d { width: W, height: H, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    )
}

pub fn show(
    feed: Res<Feed>,
    v: Res<crate::View>,
    mut props: Query<(&FieldProp, &mut Transform, &mut Visibility)>,
) {
    // Seen from far off the residents are drawn larger; the ball keeps pace with them.
    let size = crate::cast::ground_scale(1., v.span, false, v.follow);
    let game = feed
        .view
        .field_game
        .filter(|game| !matches!(game.phase, FieldPhase::RainedOff | FieldPhase::Interrupted));
    for (prop, mut tr, mut visibility) in &mut props {
        let point = game.map(|game| {
            let at = pitch(&feed.data, game.room);
            at + match *prop {
                FieldProp::Ball => {
                    let p = ball(&feed, &game);
                    Vec3::new(p.x, p.y * size + BALL * size + TURF, p.z)
                }
            }
        });
        if let Some(point) = point {
            if matches!(prop, FieldProp::Ball) {
                // Roll: turn about the axis across the direction of travel.
                let moved = (point - tr.translation).with_y(0.);
                let far = moved.length();
                if far > 1e-4 && far < 6. {
                    let turn =
                        Quat::from_axis_angle(Vec3::Y.cross(moved / far), far / (BALL * size));
                    tr.rotation = (turn * tr.rotation).normalize();
                }
                tr.scale = Vec3::splat(size);
            }
            tr.translation = point;
        }
        visibility.set_if_neq(if point.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    // Someone clattered goes over the way anyone pushed does. Only at a
    // pace where a fall can be watched.
    let knocks: Vec<_> = KNOCKS.lock().map(|mut k| std::mem::take(&mut *k)).unwrap_or_default();
    if let Some(game) = game.filter(|_| feed.view.speed <= 4 || ahead_ticks() > 0) {
        for (slot, push) in knocks {
            let Some(who) = game.players[slot] else { continue };
            let at = crate::sample_pose(&feed, who).0;
            let dv = Vec3::new(push.x, 0., push.y);
            crate::tumble::push(&feed, who, dv, at - dv.normalize_or_zero());
        }
    }
}

/// What Hill path is doing after the whistle, in a line.
fn rite_caption(data: &Content, game: &FieldGame, now: &Play) -> Option<String> {
    use play::{Act as Rite, Beat, End};
    let (called, r) = (game.called?, now.rite?);
    let short = |i: Id| data.people[i].name.split(' ').next().unwrap_or_default();
    let (lead, me) = (short(called.lead), short(called.subject));
    let keeper = game.players[r.keeper as usize].map_or("the keeper", short);
    let what = match (r.act, r.beat, r.end) {
        (Rite::Toss, Beat::Gather, _) => format!("{lead}: “Up with {me}!”"),
        (Rite::Toss, Beat::Dropped, _) | (Rite::Toss, _, End::Dropped) => format!("{me} is dropped"),
        (Rite::Toss, _, End::Kept) => format!("{me} caught every time"),
        (Rite::Toss, _, End::Open) => {
            format!("{me} goes up · {} of {}", (r.done + 1).min(r.want), r.want)
        }
        (Rite::Toss, ..) => "Not enough hands to throw anybody".into(),
        (Rite::Heap, Beat::Gather, _) => format!("{lead}: “Get {me}!”"),
        (Rite::Heap, Beat::Chase, _) => format!("{me} runs for it"),
        (Rite::Heap, _, End::Away) => format!("Nobody can catch {me}"),
        (Rite::Heap, ..) => format!("{me} is under {}", r.done),
        (Rite::LastKick, _, End::Scored) if r.switched => {
            format!("{keeper} goes early · {me} switches corners and scores")
        }
        (Rite::LastKick, _, End::Scored) => format!("{me} puts the last kick away"),
        (Rite::LastKick, _, End::Saved) => format!("{keeper} keeps out {me}’s last kick"),
        (Rite::LastKick, _, End::Missed) => format!("{me}’s last kick goes wide"),
        (Rite::LastKick, ..) => format!("One more kick for {me}, against {keeper}"),
        (Rite::Tunnel, _, End::Kept) => format!("{me} is clapped through"),
        (Rite::Tunnel, _, End::Fizzled) => "Nobody lines up".into(),
        (Rite::Tunnel, ..) => format!("Two lines for {me}"),
    };
    Some(if called.founding {
        format!("{what} · a first for Hill path")
    } else {
        format!("{what} · done here since day {}", called.born + 1)
    })
}

pub fn caption(feed: &Feed, game: FieldGame) -> (String, String) {
    let data = &feed.data;
    let name = |slot: u8| {
        game.players[slot as usize].map_or("Someone", |i| data.people[i].name.as_str())
    };
    let here = game.count();
    match game.phase {
        FieldPhase::Gathering => (
            "Hill path soccer".into(),
            if here < 4 {
                format!("A kick-about · {here} here, sides at four")
            } else {
                format!("A kick-about · {here} here, picking sides soon")
            },
        ),
        FieldPhase::Practice => (
            "Soccer kick-about".into(),
            "Too few came for sides".into(),
        ),
        FieldPhase::Play => seen(feed, &game, |_, now, _| {
            let [gold, blue] = now.score;
            let played = (feed.view.visual_time() - game.phase_start as f64).max(0.) as u64 + 1;
            let clock = if game.extra { "next goal wins".into() } else { format!("{played}′") };
            let score = format!("Gold {gold}–{blue} Blue · {clock}");
            let recent = now.said.filter(|&(tick, _)| now.tick - tick < 6 * play::TICKS);
            let detail = match recent {
                Some((_, Happening::Goal { own: true, scorer, .. })) => {
                    format!("{} puts it in their own net", name(scorer))
                }
                Some((_, Happening::Goal { side, scorer, assist, .. })) => match assist {
                    Some(from) => format!(
                        "{} scores for {} from {}",
                        name(scorer),
                        SIDES[side as usize],
                        name(from)
                    ),
                    None => format!("{} scores for {}!", name(scorer), SIDES[side as usize]),
                },
                Some((_, Happening::Save { keeper, shooter })) => {
                    format!("{} keeps out {}", name(keeper), name(shooter))
                }
                Some((_, Happening::Post { shooter })) => {
                    format!("{} hits the woodwork", name(shooter))
                }
                Some((_, Happening::Knock { down, .. })) => {
                    format!("{} is sent sprawling", name(down))
                }
                Some((_, Happening::Trip { down, over })) if down == over => {
                    format!("{} trips over their own tail", name(down))
                }
                Some((_, Happening::Trip { down, over })) => {
                    format!("{} goes over {}’s tail", name(down), name(over))
                }
                Some((_, Happening::Clobber { down, by })) => {
                    format!("{}’s tail takes {}’s legs", name(by), name(down))
                }
                Some((_, Happening::Juke { by, on, down: true })) => {
                    format!("{} sits {} down", name(by), name(on))
                }
                Some((_, Happening::Juke { by, on, .. })) => {
                    format!("{} goes past {}", name(by), name(on))
                }
                Some((_, Happening::Foul { by, on, how })) => match how {
                    How::Sweep => format!("{} is down · {}’s tail", name(on), name(by)),
                    How::Barge => format!("{} is down · {} went through them", name(on), name(by)),
                    How::Dive => format!("{} is down · arm up", name(on)),
                },
                Some((_, Happening::Given { side, by, how, owned, third, .. })) => {
                    let team = SIDES[side as usize];
                    match (how, owned, third) {
                        (How::Dive, ..) => format!("Free kick to {team} · {} never touched them", name(by)),
                        (_, _, true) => format!("Free kick to {team} · three fouls, {} in goal", name(by)),
                        (_, true, _) => format!("Free kick to {team} · {} owns up", name(by)),
                        _ => format!("Free kick to {team} · {} shouted down", name(by)),
                    }
                }
                Some((_, Happening::PlayOn { on, how, .. })) => match how {
                    How::Dive => format!("“Get up.” · nobody near {}", name(on)),
                    _ => format!("Play on · nobody gives {} the foul", name(on)),
                },
                None => match (now.held, now.last, now.stage) {
                    (Some(keeper), ..) => format!("{} has it in their hands", name(keeper)),
                    (_, _, Stage::Out { side, .. }) => {
                        format!("{} {}", SIDES[side as usize], now.restart_name())
                    }
                    (_, Some(last), _) => {
                        let side = SIDES[usize::from(now.men[last as usize].side)];
                        match habit(&game, last as usize) {
                            Some(habit) => format!("{side} · {} · {habit}", name(last)),
                            None => format!("{side} · {}", name(last)),
                        }
                    }
                    _ => format!("{} against {}", now.count(0), now.count(1)),
                },
            };
            (score, detail)
        }),
        FieldPhase::Finished => {
            let [gold, blue] = game.score();
            let score = format!("Gold {gold}–{blue} Blue");
            let after = seen(feed, &game, |_, now, _| rite_caption(data, &game, now))
                .unwrap_or_else(|| "Handshakes in the middle".into());
            match game.winner() {
                Some(winner) => (format!("{} wins · {score}", SIDES[winner]), after),
                None => (format!("Draw · {score}"), after),
            }
        }
        FieldPhase::RainedOff => (
            "Soccer called off".into(),
            "Rain or strong wind closes the pitch".into(),
        ),
        FieldPhase::Interrupted => ("Soccer called off".into(), "Too many had to leave".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{Sim, VILLAGE};

    /// The first minute of a match on the village fixture, whatever day it falls on.
    fn kickoff() -> (Sim, u64) {
        let mut sim = Sim::new(5, VILLAGE);
        for minute in 1..=10 * 1440 {
            sim.advance(minute);
            if sim.field_game().is_some_and(|g| g.phase == FieldPhase::Play) {
                return (sim, minute);
            }
        }
        panic!("no match in ten days");
    }

    #[test]
    fn the_picture_steps_the_match_the_island_plays() {
        let (mut sim, start) = kickoff();
        let mut compared = 0;
        for minute in start + 1..start + 9 {
            let before = sim.field_game().unwrap();
            sim.advance(minute);
            let Some(after) = sim.field_game() else { break };
            // Someone arriving or leaving on the minute is the island's doing.
            if after.players != before.players || after.phase != before.phase {
                continue;
            }
            let mut ahead = before.play;
            for _ in 0..MINUTE {
                ahead.step();
            }
            ahead.wind = after.play.wind;
            assert_eq!(ahead, after.play, "minute {minute}");
            compared += 1;
        }
        assert!(compared >= 4, "only {compared} minutes could be compared");
    }

    #[test]
    fn school_supporters_face_play_from_outside_the_lines() {
        let mut sim = Sim::new(42, sim_core::EVERYONE);
        for minute in 900..1440 * 24 {
            sim.advance(minute);
            let Some(game) = sim.field_game() else { continue };
            if game.phase != FieldPhase::Play || game.touchline.iter().all(Option::is_none) {
                continue;
            }
            let feed = Feed::from_sim(42, sim, minute);
            let origin = pitch(&feed.data, game.room);
            let mut places = Vec::new();
            for (adult, child, _) in game.touchline.into_iter().flatten() {
                let (at, heading, moving) = pose(&feed, adult).unwrap();
                let local = at - origin;
                let toward = ball(&feed, &game) - local;
                assert!(!moving && local.z.abs() > HALF_WIDTH);
                assert!((heading as f32 - toward.z.atan2(toward.x)).abs() < 0.01);
                assert!(places.iter().all(|&other| at.distance(other) > 1.5));
                places.push(at);
                assert_eq!(side(&feed.view, adult), None);
                eprintln!("{} watching {} at {minute}, local {local:?}",
                    feed.data.people[adult].name, feed.data.people[child].name);
            }
            return;
        }
        panic!("no school supporters in twenty-four days");
    }

    #[test]
    fn players_are_drawn_where_the_match_has_them() {
        let (_, start) = kickoff();
        let feed = Feed::at(5, start + 2);
        let game = feed.view.field_game.expect("the match is on");
        assert_eq!(game.phase, FieldPhase::Play);
        let origin = pitch(&feed.data, game.room);
        let mut sides = [0; 2];
        for who in game.players.into_iter().flatten() {
            let (at, _, _) = pose(&feed, who).expect("a player has a place on the pitch");
            let local = at - origin;
            assert!(local.x.abs() <= HALF_LENGTH + APRON.x && local.z.abs() <= HALF_WIDTH + APRON.y);
            sides[side(&feed.view, who).unwrap()] += 1;
        }
        assert!(sides[0] >= 2 && sides[1] >= 2, "{sides:?}");
        let b = ball(&feed, &game);
        assert!(b.x.abs() <= HALF_LENGTH + APRON.x && b.y >= -1e-3);
        let (score, detail) = caption(&feed, game);
        assert!(score.starts_with("Gold ") && !detail.is_empty(), "{score} / {detail}");
    }

    #[test]
    fn a_swing_goes_back_meets_the_ball_and_follows_through() {
        let back = Kick::at(-0.6, 1., 1.);
        let contact = Kick::at(0., 1., 1.);
        let through = Kick::at(0.5, 1., 1.);
        // The thigh is behind the hip before the ball and ahead of it after.
        assert!(back.thigh(0.8) > 0. && through.thigh(0.8) < contact.thigh(0.8).min(-0.1));
        // The toe never goes through the turf.
        for step in -20..=20 {
            let k = Kick::at(step as f32 / 20., 1., 1.);
            for hip in [0.64, 0.9] {
                assert!(k.lift(hip, k.thigh(hip)) >= 0.);
            }
        }
        assert!(Kick::at(1., 1., 1.).thigh(0.8).abs() < 1e-3);
    }
}
