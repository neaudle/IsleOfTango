//! The dice cups as someone watching sees them (`sim_core::cups`).

use sim_core::{
    Content,
    cups::{CupsGame, Phase, bid_words},
};

use crate::Feed;

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// The chair a player of a game that is on sits in, by seat.
pub fn seated(feed: &Feed, who: usize) -> Option<usize> {
    let game = feed.view.cups.as_ref()?;
    let seat = game.seat_of(who)?;
    let pose = feed.view.poses.get(who)?;
    (pose.act == sim_core::Act::Personal && pose.room == game.room && seat < 4).then_some(seat)
}

/// Where that chair is in the world, and which way its sitter faces.
pub fn seat(feed: &Feed, who: usize) -> Option<(bevy::prelude::Vec3, f64)> {
    use bevy::prelude::Vec3;
    use crate::furniture::{DICE_SEAT_OFFSET, DICE_TABLE};
    let slot = seated(feed, who)?;
    let room = feed.view.poses[who].room;
    // Round the table: left, right, front, back.
    let angle = [std::f64::consts::PI, 0., std::f64::consts::FRAC_PI_2, -std::f64::consts::FRAC_PI_2][slot];
    let local = Vec3::new(
        DICE_TABLE.x + angle.cos() as f32 * DICE_SEAT_OFFSET,
        0.,
        DICE_TABLE.y + angle.sin() as f32 * DICE_SEAT_OFFSET,
    );
    let at = crate::center(&feed.data.rooms[room]) + crate::scene::facing(&feed.data, room) * local;
    Some((at, -feed.data.yaw(room) + angle + std::f64::consts::PI))
}

/// The line over the table in the world: who is playing, and the bid that
/// stands.
pub fn caption(data: &Content, game: &CupsGame) -> (String, String) {
    let name = |i: usize| first(data.people[i].name.as_str());
    let names: Vec<&str> = game.seats.iter().map(|s| name(s.who)).collect();
    let summary = format!("Dice cups: {}", names.join(", "));
    let detail = match game.phase {
        Phase::Waiting => "Waiting for company".to_string(),
        Phase::Gathering => "Sitting down".to_string(),
        Phase::Bidding => match game.bid() {
            Some(b) => format!(
                "{} says {} · {} to answer",
                name(game.seats[b.by].who),
                bid_words(b.count, b.face),
                name(game.seats[game.turn].who)
            ),
            None => format!("Round {} · {} to open", game.round, name(game.seats[game.turn].who)),
        },
        Phase::Over => match game.winner {
            Some(w) => format!("{} won", name(w)),
            None => "Put away".to_string(),
        },
    };
    (summary, detail)
}
