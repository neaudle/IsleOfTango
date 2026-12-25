use crate::{Feed, center};
use bevy::prelude::*;
use sim_core::{
    Act, Content, Id,
    field_game::{FieldGame, FieldPhase, SIDES, VENUE},
};

pub const HALF_LENGTH: f32 = 14.;
pub const HALF_WIDTH: f32 = 9.;
const GOAL_HALF: f32 = 3.;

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

fn formation(slot: usize, attack: usize, end: bool) -> Vec3 {
    let dir = direction(attack);
    let (x, z) = match (slot % 2 == attack, slot < 2) {
        (true, true) => (-3., -3.5),
        (true, false) => (if end { 9. } else { 4. }, 4.),
        (false, true) => (12., if end { 1. } else { -1. }),
        (false, false) => (if end { 6. } else { 2. }, -1.5),
    };
    Vec3::new(dir * x, 0., dir * z)
}

// Leave time to plant a foot before the ball leaves.
const CONTACT: f32 = 0.2;

fn travel(u: f32) -> f32 {
    ((u - CONTACT) / (1. - CONTACT)).max(0.)
}

fn kickoff(side: usize) -> Vec3 {
    formation(side, side, false) + direction(side) * Vec3::new(0.85, 0., 0.5)
}

fn practice_point(slot: usize, u: f32) -> Vec3 {
    let weave = (u * std::f32::consts::TAU).sin();
    Vec3::new(-6. + 12. * u, 0., 2. + weave + slot as f32 * 3.)
}

fn ball(game: FieldGame, u: f32) -> Vec3 {
    let side = game.attack();
    let dir = direction(side);
    let receive = formation(side + 2, side, true) + dir * Vec3::new(0.65, 0., -0.75);
    let shot = |goal| dir * if goal {
        Vec3::new(HALF_LENGTH + 1., 0., -2.)
    } else {
        formation(1, 0, true) + Vec3::new(-0.8, 0., 0.5)
    };
    let t = travel(u);
    match game.phase {
        FieldPhase::Gathering => kickoff(side),
        FieldPhase::Practice => practice_point(0, u) + Vec3::X * 1.25,
        FieldPhase::Pass => kickoff(side).lerp(receive, t),
        FieldPhase::Shot { goal } => receive.lerp(shot(goal), t) + Vec3::Y * (2.8 * t * (1. - t)),
        FieldPhase::Restart { goal } => shot(goal).lerp(kickoff(1 - side), u),
        FieldPhase::Finished { goal } => shot(goal),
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

pub fn kick(feed: &Feed, who: Id) -> Option<f32> {
    let (game, slot) = player(&feed.view, who)?;
    match game.phase {
        FieldPhase::Pass if slot == game.attack() => {}
        FieldPhase::Shot { .. } if slot == game.attack() + 2 => {}
        _ => return None,
    }
    let t = progress(feed, game) / CONTACT;
    (t < 2.).then(|| {
        let swing = (t * std::f32::consts::FRAC_PI_2).sin();
        swing * (1.6 * (1. - t) - 0.85)
    })
}

fn position(game: FieldGame, slot: usize, u: f32) -> (Vec3, bool) {
    let side = game.attack();
    let start = formation(slot, side, false);
    let end = formation(slot, side, true);
    match game.phase {
        FieldPhase::Practice => (practice_point(slot, u), true),
        FieldPhase::Pass if slot == side => (start, false),
        FieldPhase::Pass => (start.lerp(end, u), true),
        FieldPhase::Shot { .. } | FieldPhase::Finished { .. } => (end, false),
        FieldPhase::Restart { .. } => (end.lerp(formation(slot, 1 - side, false), u), true),
        _ => (start, false),
    }
}

pub fn pose(feed: &Feed, who: Id) -> Option<(Vec3, f64, bool)> {
    let (game, slot) = player(&feed.view, who)?;
    let u = progress(feed, game);
    let (point, walking) = position(game, slot, u);
    let look = if walking {
        position(game, slot, (u + 0.01).min(1.)).0 - point
    } else {
        ball(game, u) - point
    };
    let at = pitch(&feed.data, game.room) + point;
    Some((at, f64::from(look.z.atan2(look.x)), walking))
}

#[derive(Component)]
pub enum FieldProp {
    Ball,
    Bib(usize),
    Light,
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let Some(room) = feed.data.rooms.iter().position(|r| r.key == VENUE) else {
        return;
    };
    let at = pitch(&feed.data, room);
    let chalk = materials.add(Color::srgb(0.91, 0.89, 0.73));
    let grass = materials.add(Color::srgb(0.26, 0.38, 0.14));
    let colors = [
        materials.add(Color::srgb(0.99, 0.69, 0.11)),
        materials.add(Color::srgb(0.14, 0.57, 1.0)),
    ];
    let mut marking = |offset: Vec3, size: Vec3, material: Handle<StandardMaterial>| {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(material),
            Transform::from_translation(at + offset),
        ));
    };
    marking(
        Vec3::Y * 0.015,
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
    for (side, material) in colors.iter().enumerate() {
        let x = -direction(side) * HALF_LENGTH;
        for z in [-GOAL_HALF, GOAL_HALF] {
            marking(
                Vec3::new(x, 1.3, z),
                Vec3::new(0.28, 2.6, 0.28),
                material.clone(),
            );
        }
        marking(
            Vec3::new(x, 2.6, 0.),
            Vec3::new(0.28, 0.28, 2. * GOAL_HALF),
            material.clone(),
        );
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
        base_color: Color::srgb(1.0, 0.93, 0.74),
        emissive: LinearRgba::rgb(0.22, 0.17, 0.08),
        ..default()
    });
    commands.spawn((
        FieldProp::Ball,
        Mesh3d(meshes.add(Sphere::new(0.55))),
        MeshMaterial3d(ball),
        Transform::default(),
        Visibility::Hidden,
    ));
    let bib = meshes.add(Cylinder::new(1.05, 0.075));
    for slot in 0..4 {
        commands.spawn((
            FieldProp::Bib(slot),
            Mesh3d(bib.clone()),
            MeshMaterial3d(colors[slot % 2].clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

pub fn show(feed: Res<Feed>, mut props: Query<(&FieldProp, &mut Transform, &mut Visibility)>) {
    for (prop, mut tr, mut visibility) in &mut props {
        let point = feed.view.field_game.and_then(|game| {
            if matches!(game.phase, FieldPhase::RainedOff | FieldPhase::Interrupted) {
                return None;
            }
            let at = pitch(&feed.data, game.room);
            let u = progress(&feed, game);
            Some(at + match *prop {
                FieldProp::Bib(slot) => {
                    player(&feed.view, game.players[slot]?)?;
                    position(game, slot, u).0 + Vec3::Y * 0.11
                }
                FieldProp::Ball => ball(game, u) + Vec3::Y * 0.57,
                FieldProp::Light => Vec3::Y * 12.,
            })
        });
        if let Some(point) = point {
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
