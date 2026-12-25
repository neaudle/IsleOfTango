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

const CELL: f32 = 0.20;
const BOARD_Y: f32 = 0.98;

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
    server: Res<AssetServer>,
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
    let tile = meshes.add(Cuboid::new(0.18, 0.012, 0.18));
    let gold = materials.add(Color::srgb(0.69, 0.53, 0.22));
    let x_mark = server.load::<Scene>("models/tango/fungus/table-game-x.glb#Scene0");
    let o_mark = server.load::<Scene>("models/tango/fungus/table-game-o.glb#Scene0");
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
        commands.spawn((
            Square(cell, Some(1)),
            SceneRoot(o_mark.clone()),
            Transform::from_translation(at + Vec3::Y * 0.007).with_rotation(q),
            Visibility::Hidden,
        ));
        commands.spawn((
            Square(cell, Some(0)),
            SceneRoot(x_mark.clone()),
            Transform::from_translation(at + Vec3::Y * 0.007).with_rotation(q),
            Visibility::Hidden,
        ));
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
            "Tic-tac-toe".into(),
            format!("{} is waiting for a player", names[0]),
        ),
        TableStatus::Playing => {
            let next = names[game.turn];
            let other = names[1 - game.turn];
            let detail = if game.last_move.is_none() {
                format!("{next} goes first")
            } else if (0..9).any(|cell| game.wins_at(game.turn, cell)) {
                format!("{next} can win this turn")
            } else {
                match (0..9)
                    .filter(|&cell| game.wins_at(1 - game.turn, cell))
                    .count()
                {
                    0 => format!("{next} to move"),
                    1 => format!("{next} needs to block {other}"),
                    _ => format!("{next} faces a double threat"),
                }
            };
            (format!("{} (X) vs {} (O)", names[0], names[1]), detail)
        }
        TableStatus::Won { side, .. } => (
            format!("{} wins · Three in a row", names[side]),
            format!(
                "{} grins. {} puts the pieces down.",
                names[side],
                names[1 - side]
            ),
        ),
        TableStatus::Draw => (
            "Draw · Board full".into(),
            format!("{} and {} laugh.", names[0], names[1]),
        ),
        TableStatus::Unfinished => (
            "Tic-tac-toe · Unfinished".into(),
            if game.players[1].is_none() {
                "Nobody joined the table".into()
            } else {
                "A player left the table".into()
            },
        ),
    }
}

#[test]
fn cafe_watch_from_open_chair_through_last_move() {
    use sim_core::pursuits::Pursuit;

    let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
    let mut waiting = false;
    let mut seats = None;
    let mut predicted_winner = None;
    for minute in 1..=4320 {
        sim.advance(minute);
        let Some(game) = sim.table_game() else { continue };
        let players = sim.pursuing(Pursuit::BoardGame);
        let (title, detail) = caption(&sim.state().data, game);
        match game.status {
            TableStatus::Waiting => {
                waiting = true;
                assert!(players.is_empty());
                assert!(detail.contains("waiting"));
            }
            TableStatus::Playing => {
                assert_eq!(players.len(), 2);
                assert_eq!(Some(players[0]), game.players[game.turn]);
                assert_eq!(seats.get_or_insert_with(|| title.clone()), &title);
                predicted_winner = detail.contains("can win this turn").then_some(game.turn);
            }
            TableStatus::Won { .. } | TableStatus::Draw => {
                let winner = match game.status {
                    TableStatus::Won { side, .. } => Some(side),
                    _ => None,
                };
                assert_eq!(predicted_winner, winner);
                assert!(players.is_empty());
                assert!(waiting && seats.is_some());
                return;
            }
            TableStatus::Unfinished => seats = None,
        }
    }
    panic!("no completed café match");
}
