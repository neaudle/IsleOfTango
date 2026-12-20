use crate::{
    Feed, center,
    furniture::{GAME_SEAT_OFFSET, GAME_TABLE},
    interior::FLOOR,
    scene::facing,
};
use bevy::prelude::*;
use sim_core::{
    Act, Content, Id,
    table_game::{TableGame, TableStatus},
};

const CELL: f32 = 0.61;
const BOARD_Y: f32 = 1.08;

pub fn point(data: &Content, room: Id, offset: Vec3) -> Vec3 {
    center(&data.rooms[room])
        + facing(data, room) * (Vec3::new(GAME_TABLE.x, FLOOR, GAME_TABLE.y) + offset)
}

pub fn seated(feed: &Feed, who: Id) -> Option<usize> {
    let game = feed.view.table_game?;
    let slot = game.players.iter().position(|&p| p == Some(who))?;
    let pose = &feed.view.poses[who];
    (game.status != TableStatus::Unfinished
        && pose.act == Act::Personal
        && pose.room == game.room
        && pose.start == game.started[slot])
        .then_some(slot)
}

pub fn seat(feed: &Feed, who: Id) -> Option<(Vec3, f64)> {
    let slot = seated(feed, who)?;
    let room = feed.view.poses[who].room;
    let at = point(
        &feed.data,
        room,
        Vec3::X
            * if slot == 0 {
                -GAME_SEAT_OFFSET
            } else {
                GAME_SEAT_OFFSET
            },
    );
    let heading = -feed.data.yaw(room) + if slot == 0 { 0. } else { std::f64::consts::PI };
    Some((at - Vec3::Y * FLOOR, heading))
}

#[derive(Component)]
pub struct Square(usize, Option<usize>);

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let Some(room) = feed
        .data
        .rooms
        .iter()
        .position(|r| r.key == sim_core::table_game::VENUE)
    else {
        return;
    };
    let ring = meshes.add(Torus::new(0.11, 0.24));
    let bar = meshes.add(Cuboid::new(0.50, 0.115, 0.13));
    let tile = meshes.add(Cuboid::new(0.55, 0.018, 0.55));
    let red = materials.add(Color::srgb(0.75, 0.19, 0.10));
    let cream = materials.add(Color::srgb(0.96, 0.83, 0.56));
    let gold = materials.add(Color::srgb(0.69, 0.53, 0.22));
    let q = facing(&feed.data, room);
    for cell in 0..9 {
        let x = (cell % 3) as f32 - 1.;
        let z = (cell / 3) as f32 - 1.;
        let at = point(&feed.data, room, Vec3::new(x * CELL, BOARD_Y, z * CELL));
        commands.spawn((
            Square(cell, None),
            Mesh3d(tile.clone()),
            MeshMaterial3d(gold.clone()),
            Transform::from_translation(at).with_rotation(q),
            Visibility::Hidden,
        ));
        let piece = at + Vec3::Y * 0.09;
        commands.spawn((
            Square(cell, Some(1)),
            Mesh3d(ring.clone()),
            MeshMaterial3d(cream.clone()),
            Transform::from_translation(piece).with_rotation(q),
            Visibility::Hidden,
        ));
        for angle in [-std::f32::consts::FRAC_PI_4, std::f32::consts::FRAC_PI_4] {
            commands.spawn((
                Square(cell, Some(0)),
                Mesh3d(bar.clone()),
                MeshMaterial3d(red.clone()),
                Transform::from_translation(piece).with_rotation(q * Quat::from_rotation_y(angle)),
                Visibility::Hidden,
            ));
        }
    }
}

pub fn show(feed: Res<Feed>, mut squares: Query<(&Square, &mut Visibility)>) {
    for (Square(cell, side), mut visibility) in &mut squares {
        let visible = feed.view.table_game.is_some_and(|g| match side {
            Some(_) => g.board[*cell] == *side,
            None => match g.status {
                TableStatus::Won { line, .. } => line.contains(cell),
                _ => g.last_move == Some(*cell),
            },
        });
        visibility.set_if_neq(if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

pub fn caption(data: &Content, game: TableGame) -> (String, String) {
    let names = game
        .players
        .map(|p| p.map_or("", |i| data.people[i].name.as_str()));
    match game.status {
        TableStatus::Waiting => (
            "Noughts and crosses".into(),
            format!("{} is waiting for a player", names[0]),
        ),
        TableStatus::Playing => {
            let next = names[game.turn];
            let detail = game.last_move.map_or_else(
                || format!("{next} goes first"),
                |cell| {
                    let mark = if game.board[cell] == Some(0) {
                        'X'
                    } else {
                        'O'
                    };
                    let square = match cell {
                        4 => "the centre".into(),
                        _ => format!("row {}, column {}", cell / 3 + 1, cell % 3 + 1),
                    };
                    format!("{mark} took {square} · {next} to move")
                },
            );
            (
                format!("{} (X) vs {} (O) · 0–0", names[0], names[1]),
                detail,
            )
        }
        TableStatus::Won { side, .. } => (
            format!("{} wins 1–0 · Three in a row", names[side]),
            format!(
                "{} grins. {} puts the pieces down.",
                names[side],
                names[1 - side]
            ),
        ),
        TableStatus::Draw => (
            "Draw 0–0 · Board full".into(),
            format!("{} and {} laugh.", names[0], names[1]),
        ),
        TableStatus::Unfinished => (
            "Noughts and crosses · Unfinished".into(),
            if game.players[1].is_none() {
                "Nobody joined the table".into()
            } else {
                "A player left the table".into()
            },
        ),
    }
}
