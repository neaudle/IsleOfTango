use crate::{Feed, center};
use bevy::prelude::*;
use sim_core::{
    Act, Content, Id,
    field_game::{FieldGame, FieldPhase, SIDES, VENUE},
};

const HALF_LENGTH: f32 = 14.;
const HALF_WIDTH: f32 = 9.;
const GOAL_HALF: f32 = 3.;

pub fn pitch(data: &Content, room: Id) -> Vec3 {
    center(&data.rooms[room]) + Vec3::Z * 12.5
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
        (true, true) => (if end { 1. } else { -3. }, -3.5),
        (true, false) => (if end { 9. } else { 4. }, 4.),
        (false, true) => (11., if end { 0. } else { -1. }),
        (false, false) => (if end { 6. } else { 2. }, 1.),
    };
    Vec3::new(dir * x, 0., dir * z)
}

fn sideline(slot: usize) -> Vec3 {
    Vec3::new(-7. + slot as f32 * 4., 0., HALF_WIDTH - 1.)
}

fn practice_point(slot: usize, u: f32) -> Vec3 {
    let weave = (u * std::f32::consts::TAU).sin();
    Vec3::new(-6. + 12. * u, 0., 2. + weave + slot as f32 * 3.)
}

fn ball_at(feed: &Feed, game: FieldGame) -> Vec3 {
    let u = progress(feed, game);
    let side = game.attack();
    let dir = direction(side);
    let pass = formation(side, side, false);
    let receiver = formation(side + 2, side, true);
    let shot_end = |goal| Vec3::X * dir * if goal { HALF_LENGTH + 1. } else { 11. };
    let point = match game.phase {
        FieldPhase::Gathering => sideline(0) - Vec3::Z,
        FieldPhase::Practice => practice_point(0, u) + Vec3::X * 1.25,
        FieldPhase::Pass => pass.lerp(receiver, u),
        FieldPhase::Shot { goal } => {
            receiver.lerp(shot_end(goal), u) + Vec3::Y * (2.8 * u * (1. - u))
        }
        FieldPhase::Restart { goal } => {
            shot_end(goal).lerp(formation(1 - side, 1 - side, false), u)
        }
        FieldPhase::Finished { goal } => shot_end(goal),
        _ => Vec3::ZERO,
    };
    pitch(&feed.data, game.room) + point + Vec3::Y * 0.57
}

pub fn slot(feed: &Feed, who: Id) -> Option<usize> {
    let game = feed.view.field_game?;
    let slot = game.players.iter().position(|&p| p == Some(who))?;
    let pose = &feed.view.poses[who];
    (pose.act == Act::Personal && pose.room == game.room && pose.start == game.started[slot])
        .then_some(slot)
}

pub fn pose(feed: &Feed, who: Id) -> Option<(Vec3, f64, bool)> {
    let game = feed.view.field_game?;
    let slot = slot(feed, who)?;
    let side = game.attack();
    let u = progress(feed, game);
    let start = formation(slot, side, false);
    let end = formation(slot, side, true);
    let (point, walking) = match game.phase {
        FieldPhase::Gathering | FieldPhase::RainedOff | FieldPhase::Interrupted => {
            (sideline(slot), false)
        }
        FieldPhase::Practice => (practice_point(slot, u), true),
        FieldPhase::Pass => (start.lerp(end, u), true),
        FieldPhase::Shot { .. } | FieldPhase::Finished { .. } => (end, false),
        FieldPhase::Restart { .. } => (end.lerp(formation(slot, 1 - side, false), u), true),
    };
    let at = pitch(&feed.data, game.room) + point;
    let look = ball_at(feed, game) - at;
    Some((at, f64::from(look.x.atan2(look.z)), walking))
}

#[derive(Component)]
pub struct FieldProp(Option<usize>);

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

    let ball = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.93, 0.74),
        emissive: LinearRgba::rgb(0.22, 0.17, 0.08),
        ..default()
    });
    commands.spawn((
        FieldProp(None),
        Mesh3d(meshes.add(Sphere::new(0.55))),
        MeshMaterial3d(ball),
        Transform::default(),
        Visibility::Hidden,
    ));
    let bib = meshes.add(Cylinder::new(1.05, 0.075));
    for slot in 0..4 {
        commands.spawn((
            FieldProp(Some(slot)),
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
            match prop.0 {
                Some(slot) => pose(&feed, game.players[slot]?).map(|(p, _, _)| p + Vec3::Y * 0.11),
                None => Some(ball_at(&feed, game)),
            }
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
            format!(
                "{} waiting for players · {}/4",
                names[0],
                game.players.iter().flatten().count()
            ),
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
