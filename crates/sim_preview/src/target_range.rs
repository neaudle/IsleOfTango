use crate::{Feed, center};
use bevy::prelude::*;
use sim_core::{
    Act, Content, Id,
    target_range::{RangeVisit, VENUE},
};

/// Half extents of the ground the range stands on.
pub const HALF: Vec3 = Vec3::new(7., 0., 8.);

pub fn point(data: &Content, room: Id) -> Vec3 {
    // The room's own centre is on the hill road. The range stands beside it,
    // and the butts back onto open ground so nobody shoots toward the road.
    center(&data.rooms[room]) + Vec3::new(9., 0., 13.)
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
    let at = point(&feed.data, room);
    let wood = materials.add(Color::srgb(0.29, 0.19, 0.13));
    let cream = materials.add(Color::srgb(0.96, 0.89, 0.72));
    let red = materials.add(Color::srgb(0.72, 0.16, 0.14));
    let mut prop = |offset: Vec3, size, material| {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(material),
            Transform::from_translation(at + offset),
        ));
    };
    prop(
        Vec3::new(0., 1.2, 6.),
        Vec3::new(9., 2.4, 0.35),
        wood.clone(),
    );
    for x in [-2.7, 0., 2.7] {
        prop(
            Vec3::new(x, 1.48, 5.76),
            Vec3::new(1.65, 1.48, 0.15),
            cream.clone(),
        );
        prop(
            Vec3::new(x, 1.48, 5.64),
            Vec3::new(0.8, 0.8, 0.12),
            red.clone(),
        );
        prop(
            Vec3::new(x, 1.48, 5.56),
            Vec3::new(0.34, 0.34, 0.06),
            cream.clone(),
        );
    }
    prop(Vec3::new(4., 0.42, -2.5), Vec3::new(4., 0.35, 0.8), wood);
    prop(Vec3::new(-1., 0.04, 0.), Vec3::new(1.8, 0.08, 1.8), red);
}

pub fn pose(feed: &Feed, who: Id) -> Option<Vec3> {
    let game = feed.view.range_visit?;
    let a = &feed.view.poses[who];
    if a.room != game.room || a.act != Act::Personal {
        return None;
    }
    let offset = if let Some(slot) = game.players.iter().position(|&p| p == Some(who)) {
        if game.result.is_none() && game.players[1].is_some() && game.turns % 2 == slot {
            Vec3::new(-1., 0., 0.)
        } else {
            Vec3::new(slot as f32 * 2., 0., -3.8)
        }
    } else if game.spectator == Some(who) {
        Vec3::new(4., 0., -1.7)
    } else {
        return None;
    };
    Some(point(&feed.data, game.room) + offset)
}

pub fn caption(data: &Content, game: RangeVisit) -> (String, String) {
    let name = |i: Id| data.people[i].name.as_str();
    let host = name(game.players[0].unwrap());
    let Some(guest) = game.players[1].map(name) else {
        return (
            format!("{host} at the target range"),
            game.result
                .map_or("Waiting for company", |r| r.text())
                .into(),
        );
    };
    let [a, b] = game.scores;
    let detail = if let Some(result) = game.result {
        result.text().into()
    } else {
        let current = [host, guest][game.turns % 2];
        let waiting = [guest, host][game.turns % 2];
        format!("{current}'s turn · {waiting} waits")
    };
    let detail = match game.spectator {
        Some(i) => format!("{detail} · {} watches", name(i)),
        None => detail,
    };
    (format!("{host} {a}–{b} {guest}"), detail)
}
