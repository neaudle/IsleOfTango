use crate::{Feed, center};
use bevy::prelude::*;
use sim_core::{
    Act, Content, Id,
    field_game::{FieldGame, FieldPhase, SIDES, VENUE},
};

pub const HALF_LENGTH: f32 = 14.;
pub const HALF_WIDTH: f32 = 9.;
// A small-sided goal: five metres by two, with a net hung from a back frame.
const GOAL_HALF: f32 = 2.5;
const GOAL_HEIGHT: f32 = 2.;
const GOAL_SHELF: f32 = 0.7;
const GOAL_DEPTH: f32 = 1.7;
const POST: f32 = 0.13;
const TUBE: f32 = 0.06;
const NET_SQUARE: f32 = 0.16;
pub const TEAM_COLORS: [u32; 2] = [0xfcb01c, 0x2491ff];
pub const TURF: f32 = 0.035;
const AREA: f32 = 4.;
const AREA_HALF: f32 = 4.5;

pub fn pitch(data: &Content, room: Id) -> Vec3 {
    // The Hill path anchor is a road junction. Keep both goals clear of traffic.
    center(&data.rooms[room]) + Vec3::new(27., 0., 14.)
}

fn progress(feed: &Feed, game: FieldGame) -> f32 {
    ((feed.view.visual_time() - game.phase_start as f64)
        / (game.deadline - game.phase_start) as f64)
        .clamp(0., 1.) as f32
}

fn direction(side: usize) -> f32 {
    if side == 0 { 1. } else { -1. }
}

// Each team switches wings on its second attack.
fn on_pitch(possession: u8, x: f32, z: f32) -> Vec3 {
    let dir = direction(usize::from(possession % 2));
    Vec3::new(dir * x, 0., dir * direction(usize::from(possession / 2)) * z)
}

fn formation(possession: u8, slot: usize) -> Vec3 {
    let (x, z) = match slot ^ usize::from(possession % 2) {
        0 => (-3., -3.5),
        1 => (12.5, -1.),
        2 => (3., 5.),
        _ => (2., -2.5),
    };
    on_pitch(possession, x, z)
}

const PASS: f32 = 0.2;
const SET: f32 = 0.82;
const PUSH_OFF: f32 = 0.09;
const STRIKE: f32 = 0.55;
const RESTART: f32 = 0.2;
const CLEAR: f32 = 0.39;
const SWING: f32 = 0.15;
const STRIKER_RESTART: f32 = 0.37;

fn interval(u: f32, start: f32, end: f32) -> f32 {
    ((u - start) / (end - start)).clamp(0., 1.)
}

// Mirror the whole stance when the team switches wings. In local space
// the ball sits in the striking leg's lane, one toe and a radius beyond
// the extended ankle. The plant foot stays put until the recovery ends.
fn aim(p: u8, shot: bool) -> Vec3 {
    let z = if shot { -1. } else { 0.68 };
    on_pitch(p, 1., z).normalize()
}

fn kick_side(p: u8) -> f32 {
    direction(usize::from(p / 2))
}

fn contact_point(p: u8, shot: bool) -> Vec3 {
    let root = if shot { on_pitch(p, 9., 3.) } else { formation(p, usize::from(p % 2)) };
    let forward = aim(p, shot);
    boot_point(p, root, forward)
}

fn boot_point(p: u8, root: Vec3, forward: Vec3) -> Vec3 {
    root + forward * 0.74 + Vec3::Y.cross(forward) * (0.10 * kick_side(p))
}

fn kickoff(possession: u8) -> Vec3 {
    contact_point(possession, false)
}

// After conceding, step across the mouth of the goal to meet the rebound.
fn missed_save(p: u8) -> Vec3 {
    on_pitch(p, 13.5, 0.6)
}

fn clearance_stance(p: u8) -> Vec3 {
    on_pitch(p, 13.5, -1.45)
}

fn upfield(p: u8) -> Vec3 {
    (kickoff(p + 1) - clearance_stance(p)).normalize()
}

fn receiver(p: u8) -> Vec3 {
    on_pitch(p, 7., 4.5)
}

// Open up across the incoming pass. Meet it on the near corner of
// the raised boot, then let it run diagonally into shooting space.
fn receive_direction(p: u8) -> Vec3 {
    on_pitch(p, -0.35, -1.).normalize()
}

fn first_touch(p: u8) -> Vec3 {
    receiver(p) + on_pitch(p, -0.24, -0.70)
}

fn practice_point(slot: usize, u: f32) -> Vec3 {
    let weave = (u * std::f32::consts::TAU).sin();
    Vec3::new(-6. + 12. * u, 0., 2. + weave + slot as f32 * 3.)
}

/// A real ball is 0.11 m; this one is a little generous so it reads from the touchline.
const BALL: f32 = 0.22;

/// A struck ball leaves the foot fast and slows as it goes.
fn struck(t: f32) -> f32 {
    1. - (1. - t) * (1. - t)
}

/// Height of a lofted ball that comes down, bounces twice and rolls the rest.
fn hop(t: f32, height: f32) -> f32 {
    let arc = |from: f32, to: f32, h: f32| {
        let s = (t - from) / (to - from);
        if (0. ..1.).contains(&s) { 4. * h * s * (1. - s) } else { 0. }
    };
    arc(0., 0.62, height) + arc(0.62, 0.85, height * 0.28) + arc(0.85, 0.96, height * 0.08)
}

const CATCH: f32 = 0.92;
const HOLD: f32 = 0.98;
const RELEASE: f32 = 1.85;

// Catch at full reach, give with the shot, then scoop the ball upfield.
fn save_angle(phase: FieldPhase, u: f32) -> f32 {
    match phase {
        FieldPhase::Shot { .. } => {
            1.32 * ease(u, STRIKE, CATCH - 0.04) - (1.32 - HOLD) * ease(u, CATCH, 1.)
        }
        FieldPhase::Restart { .. } => {
            let swing = HOLD + (RELEASE - HOLD) * ease(u, 0.05, RESTART);
            swing * (1. - ease(u, RESTART, 0.36))
        }
        _ => HOLD,
    }
}

fn keeper_feet(p: u8) -> Vec3 {
    on_pitch(p, 12.7, -1.2)
}

fn save_direction(p: u8, phase: FieldPhase, u: f32) -> Vec3 {
    let feet = keeper_feet(p);
    let incoming = (contact_point(p, true) - feet).normalize();
    let outgoing = (kickoff(p + 1) - feet).normalize();
    match phase {
        FieldPhase::Restart { .. } => incoming.lerp(outgoing, ease(u, 0., 0.14)).normalize(),
        _ => incoming,
    }
}

#[derive(Clone, Copy)]
struct Reach {
    shoulder: Vec3,
    hand: Vec3,
    size: f32,
}

impl Reach {
    fn keeper(feed: &Feed, game: FieldGame, size: f32) -> Self {
        if let Some(id) = game.players[1 - game.attack()] {
            let person = &feed.data.people[id];
            let kind = crate::figure::resident_kind(&feed.data, person);
            if let Some((design, scale)) = crate::cast::design_for(person, kind) {
                return Self {
                    shoulder: Vec3::from_array(design.shoulder()) * scale,
                    hand: Vec3::from_array(design.hand) * scale,
                    size,
                };
            }
        }
        Self { size, ..STANDARD }
    }

    // Ball paths measure height from the bottom of the ball. The palms
    // flank its centre, with the fingers a little behind the equator.
    fn caught(self, game: FieldGame, u: f32) -> Vec3 {
        let hand = self.shoulder + Quat::from_rotation_x(-save_angle(game.phase, u)) * self.hand;
        let forward = save_direction(game.possession, game.phase, u);
        keeper_feet(game.possession)
            + self.size * (forward * (hand.z + 0.07) + Vec3::Y * (hand.y - BALL))
    }
}

const STANDARD: Reach = Reach {
    shoulder: Vec3::new(0.2, 1.27, 0.),
    hand: Vec3::new(0., -0.54, 0.03),
    size: 1.,
};

fn ball(game: FieldGame, u: f32) -> Vec3 {
    trajectory(game, u, STANDARD)
}

fn trajectory(game: FieldGame, u: f32, reach: Reach) -> Vec3 {
    let p = game.possession;
    let receive = first_touch(p);
    // At turf level the centre must be one radius off the sloping mesh.
    let slope = (GOAL_DEPTH - GOAL_SHELF) / GOAL_HEIGHT;
    let depth = GOAL_DEPTH - BALL * (slope + slope.hypot(1.));
    let net = on_pitch(p, HALF_LENGTH + depth, -2.);
    match game.phase {
        FieldPhase::Gathering => kickoff(p),
        FieldPhase::Practice => practice_point(0, u) + Vec3::X * 1.25,
        FieldPhase::Pass => {
            let t = interval(u, PASS, 1.);
            // First attacks go along the ground; the switch of wings is chipped.
            let loft = if p < 2 { 0. } else { 2.2 };
            // Keep some pace all the way to the receiving foot.
            kickoff(p).lerp(receive, 0.7 * struck(t) + 0.3 * t) + Vec3::Y * hop(t, loft)
        }
        FieldPhase::Shot { goal } => {
            let touch = receive.lerp(contact_point(p, true), struck(interval(u, 0., 0.4)));
            let t = interval(u, STRIKE, if goal { 1. } else { CATCH });
            let target = if goal { net } else { reach.caught(game, u.max(CATCH)) };
            let bend = if goal { on_pitch(p, 0., -4.) } else { Vec3::ZERO };
            // Keep enough speed to rebound off the net at the end of the arc.
            let s = if goal { 0.4 * struck(t) + 0.6 * t } else { struck(t) };
            // A saved shot is driven low; a goal curls in under the bar.
            let rise = if goal { 4.4 } else { 1.6 };
            touch.lerp(target, s) + bend * (s * (1. - s)) + Vec3::Y * (rise * t * (1. - t))
        }
        FieldPhase::Restart { goal } => {
            let (from, t) = if goal {
                let drop = boot_point(p, clearance_stance(p), upfield(p));
                if u < CLEAR {
                    // A low bounce out of the net, dying at the keeper's boot.
                    let t = interval(u, 0., CLEAR * 0.5);
                    return net.lerp(drop, struck(t)) + Vec3::Y * hop(t, 0.36);
                }
                (drop, interval(u, CLEAR, 0.94))
            } else {
                (reach.caught(game, u.min(RESTART)), interval(u, RESTART, 0.84))
            };
            from.lerp(kickoff(p + 1), struck(t)).with_y(from.y * (1. - t).powi(3)) + Vec3::Y * hop(t, 2.8)
        }
        FieldPhase::Finished { goal } => if goal { net } else { reach.caught(game, u) },
        _ => Vec3::ZERO,
    }
}

pub fn player(frame: &crate::bridge::Frame, who: Id) -> Option<(FieldGame, usize)> {
    let game = frame.field_game?;
    let slot = game.players.iter().position(|&p| p == Some(who))?;
    let pose = &frame.poses[who];
    (pose.act == Act::Personal && pose.room == game.room && pose.start == game.started[slot])
        .then_some((game, slot))
}

#[derive(Clone, Copy)]
pub(crate) struct Kick {
    pub side: f32,
    backswing: f32,
    drive: f32,
    pub knee: f32,
}

fn ease(t: f32, from: f32, to: f32) -> f32 {
    let u = interval(t, from, to);
    u * u * (3. - 2. * u)
}

impl Kick {
    fn sample(game: FieldGame, slot: usize, u: f32) -> Option<Self> {
        if slot == game.attack() + 2 {
            let reach = match game.phase {
                FieldPhase::Pass if u >= SET => ease(u, SET, 1.),
                FieldPhase::Shot { .. } if u < PUSH_OFF => 1. - ease(u, 0., PUSH_OFF),
                _ => 0.,
            };
            if reach > 0. {
                return Some(Self {
                    side: -kick_side(game.possession),
                    backswing: -0.3 * reach,
                    drive: 0.5 * reach,
                    knee: 0.12 * reach,
                });
            }
        }
        let (contact, power) = match game.phase {
            FieldPhase::Pass if slot == game.attack() => (PASS, 0.68),
            FieldPhase::Shot { .. } if slot == game.attack() + 2 => (STRIKE, 1.),
            FieldPhase::Restart { goal: true } if slot == 1 - game.attack() => (CLEAR, 0.8),
            _ => return None,
        };
        let t = (u - contact) / SWING;
        if t.abs() >= 1. {
            return None;
        }
        // The thigh leads. Unfold the shin just before impact so the
        // foot is still accelerating as the ball leaves.
        let swing = ease(t, -0.32, 0.32);
        let load = ease(t, -1., -0.32) * (1. - swing);
        let drive = swing * (1. - ease(t, 0.32, 1.));
        let knee = power * ease(t, -1., -0.25) * (1. - ease(t, -0.25, 0.));
        Some(Self {
            side: kick_side(game.possession),
            backswing: power * (load - drive),
            drive,
            knee,
        })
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
    Kick::sample(game, slot, progress(feed, game))
}

pub fn arms(feed: &Feed, who: Id, side: f32) -> Option<f32> {
    let (game, slot) = player(&feed.view, who)?;
    let u = progress(feed, game);
    if let Some(kick) = Kick::sample(game, slot, u) {
        return Some(0.85 * side * kick.side * kick.balance());
    }
    match game.phase {
        FieldPhase::Shot { goal: false } | FieldPhase::Restart { goal: false }
            | FieldPhase::Finished { goal: false } if slot == 1 - game.attack() => {
            if matches!(game.phase, FieldPhase::Restart { .. }) && u >= 0.36 {
                return None;
            }
            Some(-save_angle(game.phase, u))
        }
        FieldPhase::Shot { goal: true } if slot == 1 - game.attack() => {
            // Stretch the near hand after the curling shot, then let it fall.
            let reach = if side == -kick_side(game.possession) { 1.95 } else { 0.85 };
            Some(-reach * ease(u, STRIKE, 0.79) * (1. - ease(u, 0.81, 1.)))
        }
        FieldPhase::Restart { goal: true } if slot == game.attack() + 2 => {
            let t = u / STRIKER_RESTART;
            (t < 1.).then(|| -2.3 * (t * std::f32::consts::PI).sin())
        }
        FieldPhase::Finished { .. } => {
            let cheering = game.winner().is_none_or(|winner| winner == slot % 2);
            Some(if cheering { -2.25 + 0.32 * (u * 30.).sin() } else { -0.15 })
        }
        _ => None,
    }
}

fn position(game: FieldGame, slot: usize, u: f32) -> (Vec3, bool) {
    let p = game.possession;
    let start = formation(p, slot);
    let at = |x, z| on_pitch(p, x, z);
    // Swap the sides into passer, keeper, striker, marker order.
    let role = slot ^ game.attack();
    let receive = match role {
        0 => at(0., -4.),
        1 => at(12.5, 1.5),
        2 => receiver(p),
        _ => at(6., 1.5),
    };
    let finish = |goal: bool| match role {
        0 => at(3., -4.),
        1 if !goal => keeper_feet(p),
        1 => missed_save(p),
        2 => at(9., 3.),
        _ => at(8.1, 0.9),
    };
    let run = |from: Vec3, to, begin, end| {
        (from.lerp(to, interval(u, begin, end)), (begin..end).contains(&u))
    };
    match game.phase {
        FieldPhase::Practice => (practice_point(slot, u), true),
        FieldPhase::Pass => match role {
            0 => run(start, receive, 0.4, 1.),
            2 => run(start, receive, 0., SET),
            _ => run(start, receive, 0., 1.),
        },
        FieldPhase::Shot { goal } => match role {
            1 => run(receive, finish(goal), STRIKE + 0.03, if goal { 1. } else { CATCH - 0.04 }),
            2 => run(receive, finish(goal), PUSH_OFF, 0.4),
            _ => run(receive, finish(goal), 0., 0.8),
        },
        FieldPhase::Restart { goal } => {
            if goal && role == 1 {
                let plant = clearance_stance(p);
                return if u < CLEAR {
                    run(finish(goal), plant, 0., CLEAR - SWING)
                } else {
                    run(plant, formation(p + 1, slot), CLEAR + SWING, 1.)
                };
            }
            // Let the marker clear the striker's path before they change ends.
            let begin = match role {
                2 => STRIKER_RESTART,
                1 if !goal => RESTART + 0.04,
                _ => RESTART,
            };
            run(finish(goal), formation(p + 1, slot), begin, 1.)
        }
        FieldPhase::Finished { goal } => (finish(goal), false),
        _ => (start, false),
    }
}

pub fn pose(feed: &Feed, who: Id) -> Option<(Vec3, f64, bool)> {
    let (game, slot) = player(&feed.view, who)?;
    let u = progress(feed, game);
    let (point, walking) = position(game, slot, u);
    let look = facing(game, slot, u, point, walking);
    let at = pitch(&feed.data, game.room) + point;
    Some((at, f64::from(look.z.atan2(look.x)), walking))
}

fn facing(game: FieldGame, slot: usize, u: f32, point: Vec3, walking: bool) -> Vec3 {
    let facing = match (game.phase, slot ^ game.attack()) {
        (FieldPhase::Pass | FieldPhase::Shot { .. }, 1) => 1.,
        _ if walking => 0.,
        _ => 1.,
    };
    let toward_ball = (ball(game, u) - point).with_y(0.).normalize_or_zero();
    let stride = position(game, slot, (u + 0.01).min(1.)).0 - point;
    let look = stride.normalize_or_zero().lerp(toward_ball, facing);
    // Do not pivot on the support foot to chase the departing ball.
    match (game.phase, slot ^ game.attack()) {
        (FieldPhase::Shot { goal: false }, 1) => {
            look.lerp(save_direction(game.possession, game.phase, u), ease(u, STRIKE, CATCH))
        }
        (FieldPhase::Restart { goal: true }, 1) if u < CLEAR + SWING => {
            let p = game.possession;
            let approach = (clearance_stance(p) - missed_save(p)).normalize();
            approach.lerp(upfield(p), ease(u, 0.08, CLEAR - SWING))
        }
        (FieldPhase::Restart { goal: false }, 1) if u <= 0.36 => {
            save_direction(game.possession, game.phase, u).lerp(look, ease(u, RESTART, 0.36))
        }
        (FieldPhase::Pass, 2) => {
            look.lerp(receive_direction(game.possession), ease(u, 0.55, SET))
        }
        (FieldPhase::Pass, 0) => aim(game.possession, false).lerp(look, ease(u, PASS, PASS + 0.15)),
        (FieldPhase::Shot { .. }, 2) => {
            let plant = ease(u, 0.32, 0.4);
            let run = (on_pitch(game.possession, 9., 3.) - receiver(game.possession)).normalize();
            receive_direction(game.possession)
                .lerp(run, ease(u, 0.02, PUSH_OFF))
                .lerp(aim(game.possession, true), plant)
                .lerp(look, ease(u, STRIKE, STRIKE + 0.15))
        }
        _ => look,
    }
}

#[derive(Component)]
pub enum FieldProp {
    Ball,
    Light,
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

    commands.spawn((
        FieldProp::Light,
        PointLight {
            intensity: 2_400_000.,
            range: 32.,
            radius: 1.,
            ..default()
        },
        Transform::default(),
        Visibility::Hidden,
    ));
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
    for (prop, mut tr, mut visibility) in &mut props {
        let point = feed.view.field_game.and_then(|game| {
            if matches!(game.phase, FieldPhase::RainedOff | FieldPhase::Interrupted) {
                return None;
            }
            let at = pitch(&feed.data, game.room);
            let u = progress(&feed, game);
            Some(at + match *prop {
                FieldProp::Ball => {
                    let reach = Reach::keeper(&feed, game, size);
                    trajectory(game, u, reach) + Vec3::Y * (BALL * size + TURF)
                }
                FieldProp::Light => Vec3::Y * 12.,
            })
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
}

pub fn caption(data: &Content, game: FieldGame) -> (String, String) {
    let names = game
        .players
        .map(|p| p.map_or("", |i| data.people[i].name.as_str()));
    let [gold, blue] = game.score;
    let side = game.attack();
    let team = SIDES[side];
    let score = format!("Gold {gold}–{blue} Blue");
    match game.phase {
        FieldPhase::Gathering => (
            "Hill path football".into(),
            format!("Waiting for kickoff · {}/4 here", game.players.iter().flatten().count()),
        ),
        FieldPhase::Practice => (
            "Football practice".into(),
            "Too few players for a match".into(),
        ),
        FieldPhase::Pass => (
            score,
            format!("{team} · {} passes to {}", names[side], names[side + 2]),
        ),
        FieldPhase::Shot { .. } => (score, format!("{} shoots for {team}", names[side + 2])),
        FieldPhase::Restart { goal: true } => {
            (score, format!("{} scores for {team}!", names[side + 2]))
        }
        FieldPhase::Restart { goal: false } => (
            score,
            format!("{} saves for {}", names[1 - side], SIDES[1 - side]),
        ),
        FieldPhase::Finished { .. } => match game.winner() {
            Some(winner) => (
                format!("{} wins · {score}", SIDES[winner]),
                format!(
                    "{} and {} cheer. {} and {} sigh.",
                    names[winner],
                    names[winner + 2],
                    names[1 - winner],
                    names[3 - winner]
                ),
            ),
            None => (format!("Draw · {score}"), "Both sides applaud.".into()),
        },
        FieldPhase::RainedOff => (
            "Football called off".into(),
            "Rain or strong wind closes the pitch".into(),
        ),
        FieldPhase::Interrupted => ("Football called off".into(), "A player had to leave".into()),
    }
}

#[test]
fn football_from_first_arrival_to_final_shot() {
    use sim_core::{Sim, VILLAGE, pursuits::Pursuit};

    let mut sim = Sim::new(5, VILLAGE);
    let mut previous: Option<FieldGame> = None;
    let mut kickoff = None;
    for minute in 1..=1440 {
        sim.advance(minute);
        let Some(game) = sim.field_game() else { continue };
        let players = sim.pursuing(Pursuit::FieldGame);
        if let Some(last) = previous && last.phase != game.phase {
            assert!(ball(last, 1.).distance(ball(game, 0.)) < 0.001);
            for slot in 0..4 {
                assert!(position(last, slot, 1.).0.distance(position(game, slot, 0.).0) < 0.001);
            }
        }
        if game.match_clock().is_some() && game.phase_start == minute {
            if let FieldPhase::Pass | FieldPhase::Shot { .. } = game.phase {
                check_kick(game);
                check_first_touch(game);
                if matches!(game.phase, FieldPhase::Shot { .. }) {
                    check_save(game);
                    if game.possession < 3 {
                        check_clearance(game);
                    }
                }
            }
            let frames = (game.deadline - minute) * 60;
            for frame in 0..=frames {
                let u = frame as f32 / frames as f32;
                let points = [0, 1, 2, 3].map(|slot| position(game, slot, u).0);
                for (i, point) in points.iter().enumerate() {
                    for other in &points[..i] {
                        assert!(point.distance(*other) > 2., "{game:?} at {u}");
                    }
                }
            }
            let side = game.attack();
            let contact = |slot, u| ball(game, u).distance(position(game, slot, u).0) < 1.1;
            match game.phase {
                FieldPhase::Pass => assert!(contact(side + 2, 1.)),
                FieldPhase::Shot { goal } => {
                    assert!(contact(side + 2, STRIKE));
                    assert_eq!(ball(game, 1.).x.abs() > HALF_LENGTH, goal);
                    assert_eq!(contact(1 - side, 1.), !goal);
                }
                _ => {}
            }
        }
        previous = Some(game);
        match game.phase {
            FieldPhase::Gathering => {
                assert!(players.is_empty() && game.match_clock().is_none());
            }
            FieldPhase::Finished { .. } => {
                assert!(players.is_empty() && game.match_clock().is_none());
                assert_eq!(minute, kickoff.unwrap() + 41);
                return;
            }
            _ => {
                assert_eq!(players.len(), 4);
                let start = *kickoff.get_or_insert(minute);
                assert!(game.started[0] < start);
                assert_eq!(game.started[3], start);
                assert_eq!(game.match_clock(), Some(start..start + 41));
            }
        }
    }
    panic!("no complete match");
}

// Short paw and tall boot, measured in the player's local coordinates.
#[cfg(test)]
fn toes(k: Kick) -> [Vec3; 2] {
    [(0.64, 0.41, 0.0544, 0.22), (0.90, 0.5, 0., 0.17)].map(|(hip, split, offset, toe)| {
        let thigh = k.thigh(hip);
        let knee = Vec3::new(0., -hip * split, offset);
        let foot = Vec3::new(0., -hip, toe);
        Vec3::Y * (hip + k.lift(hip, thigh))
            + Quat::from_rotation_x(thigh) * (knee + Quat::from_rotation_x(k.knee) * (foot - knee))
    })
}

#[cfg(test)]
fn check_first_touch(game: FieldGame) {
    let slot = game.attack() + 2;
    let p = game.possession;
    for frame in 0..90 {
        let t = frame as f32 / 1000.;
        let u = if game.phase == FieldPhase::Pass { 1. - t } else { t };
        let forward = facing(game, slot, u, receiver(p), false).normalize();
        let k = Kick::sample(game, slot, u).unwrap();
        assert_eq!(position(game, slot, u), (receiver(p), false));
        for local in toes(k) {
            assert!(local.y >= -1e-5, "toe below turf at {u}: {local:?}");
            let tip = receiver(p) + Vec3::Y.cross(forward) * (0.1 * k.side)
                + forward * local.z + Vec3::Y * local.y;
            let distance = tip.distance(ball(game, u) + Vec3::Y * BALL);
            assert!(distance >= BALL - 0.05, "{game:?} at {u}: {distance}");
            if frame == 0 {
                assert!(distance <= BALL + 0.05, "{game:?} touch: {distance}");
            }
        }
    }
}

#[cfg(test)]
fn check_clearance(mut game: FieldGame) {
    game.phase = FieldPhase::Shot { goal: true };
    let impact = ball(game, 1.);
    let slope = (GOAL_DEPTH - GOAL_SHELF) / GOAL_HEIGHT;
    for frame in 0..=100 {
        let point = ball(game, STRIKE + (1. - STRIKE) * frame as f32 / 100.);
        let gap = (HALF_LENGTH + GOAL_DEPTH - point.x.abs() - slope * (point.y + BALL))
            / slope.hypot(1.);
        assert!(gap >= BALL - 1e-5);
        if frame == 100 {
            assert!((gap - BALL).abs() < 1e-5);
        }
    }
    game.phase = FieldPhase::Restart { goal: true };
    assert!(impact.distance(ball(game, 0.)) < 1e-5);
    let keeper = 1 - game.attack();
    for frame in 0..=390 {
        let u = frame as f32 / 1000.;
        let root = position(game, keeper, u).0;
        assert!(root.distance(ball(game, u).with_y(0.)) > 0.55);
    }
    check_kick(game);
    assert!(ball(game, 1.).distance(kickoff(game.possession + 1)) < 1e-5);
}

#[cfg(test)]
fn check_kick(game: FieldGame) {
    let (slot, contact) = match game.phase {
        FieldPhase::Pass => (game.attack(), PASS),
        FieldPhase::Shot { .. } => (game.attack() + 2, STRIKE),
        FieldPhase::Restart { goal: true } => (1 - game.attack(), CLEAR),
        _ => unreachable!(),
    };
    let plant = position(game, slot, contact).0;
    let forward = facing(game, slot, contact, plant, false).normalize();
    let right = Vec3::Y.cross(forward);
    for frame in -149..150 {
        let u = contact + frame as f32 / 1000.;
        let k = Kick::sample(game, slot, u).unwrap();
        assert_eq!(position(game, slot, u), (plant, false));
        // Short paw and tall boot. Check the toe in world space through
        // the whole arc, including the instant the ball starts moving.
        for local in toes(k) {
            assert!(local.y >= -1e-5, "toe below turf at {u}: {local:?}");
            if frame == 0 {
                let tip = plant + right * (0.1 * k.side) + forward * local.z + Vec3::Y * local.y;
                let distance = tip.distance(ball(game, u) + Vec3::Y * BALL);
                assert!((distance - BALL).abs() < 0.05, "{game:?} toe distance {distance}");
            }
        }
    }
}

#[cfg(test)]
fn check_save(game: FieldGame) {
    // Exercise both outcomes even if this fixture happened to be all goals.
    let mut shot = game;
    shot.phase = FieldPhase::Shot { goal: false };
    let mut restart = game;
    restart.phase = FieldPhase::Restart { goal: false };
    for design in crate::cast::DESIGNS.iter().filter(|d| crate::cast::skin::applies(d.key)) {
        for size in [1., 2.] {
            let reach = Reach {
                shoulder: Vec3::from_array(design.shoulder()),
                hand: Vec3::from_array(design.hand),
                size,
            };
            assert!(trajectory(shot, 1., reach).distance(trajectory(restart, 0., reach)) < 1e-5);
            for (g, start, end) in [(shot, CATCH, 1.), (restart, 0., RESTART)] {
                for frame in 0..=40 {
                    let u = start + (end - start) * frame as f32 / 40.;
                    let (root, running) = position(g, 1 - g.attack(), u);
                    assert!(!running);
                    let forward = save_direction(g.possession, g.phase, u);
                    let centre = trajectory(g, u, reach) + Vec3::Y * BALL * size;
                    let pitch = -save_angle(g.phase, u);
                    assert_eq!(crate::cast::skin::elbow(pitch), 0.);
                    for side in [-1., 1.] {
                        let palm = reach.shoulder + Quat::from_rotation_x(pitch) * reach.hand;
                        let world = root + size * (Vec3::Y * palm.y + forward * palm.z
                            + Vec3::Y.cross(forward) * (side * palm.x));
                        let gap = world.distance(centre) / size - BALL;
                        assert!(gap.abs() < 0.05, "{} gap {gap} at {u}", design.key);
                    }
                }
            }
        }
    }
}
