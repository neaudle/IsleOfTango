// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the driver has scribbled on the chart: a small picture wherever
//! something worth remembering happened to the rover. They are read out of
//! the island's own ledger, so the chart, a neighbour's card and the
//! rover's card all tell the same story.

use super::hand::Picture;
use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::inspect::stamp;
use tango_core::ledger::Deed;

pub(super) struct Note {
    pub at: Vec2,
    pub picture: Picture,
    /// What happened there, newest first.
    pub lines: Vec<String>,
}

/// How close two of a kind have to be to share a picture, m.
const SAME: f32 = 90.0;
/// The most the paper has room for.
const ROOM: usize = 28;

fn drawn(deed: Deed) -> Option<Picture> {
    Some(match deed {
        Deed::Tipped => Picture::Over,
        Deed::Flooded => Picture::Drowned,
        Deed::Broke(..) => Picture::Wall,
        // A parcel sliding off at a standstill is not a story.
        Deed::Fell(_, v) if v >= 2.0 => Picture::Spill,
        Deed::Righted(_) | Deed::Charged(_) | Deed::Pushed(_) | Deed::Marched(_) | Deed::Threw(_) | Deed::Upended(_) => Picture::Hand,
        Deed::MetFlock | Deed::Followed | Deed::Herded(_) => Picture::Sheep,
        Deed::MetOtters | Deed::OtterCame => Picture::Otter,
        _ => return None,
    })
}

pub(super) fn notes(game: &Game) -> Vec<Note> {
    let mut out: Vec<Note> = Vec::new();
    for entry in game.ledger.entries.iter().rev() {
        let Some(picture) = drawn(entry.deed) else { continue };
        let at = Vec2::from(entry.at);
        let line = || format!("{}  {}", stamp(entry.t), entry.told(game));
        let room = out.len() < ROOM;
        match out.iter_mut().find(|n| n.picture == picture && n.at.distance(at) < SAME) {
            Some(n) if n.lines.len() < 3 => n.lines.push(line()),
            Some(_) => {}
            None if room => out.push(Note { at, picture, lines: vec![line()] }),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mishap_is_noted_where_it_happened_and_once() {
        let mut game = Game::new(42);
        assert!(notes(&game).is_empty());
        let hill = Vec2::new(2700.0, 1900.0);
        game.ledger.write(1000.0, hill, Deed::Tipped);
        game.ledger.write(1010.0, hill + Vec2::X * 3.0, Deed::Righted(tango_core::island::MARO));
        game.ledger.write(2000.0, hill + Vec2::X * 20.0, Deed::Tipped);
        game.ledger.write(2000.0, hill, Deed::Fell(0, 0.5));
        let all = notes(&game);
        assert_eq!(all.len(), 2, "one for going over and one for the hand up");
        let over = all.iter().find(|n| n.picture == Picture::Over).unwrap();
        assert_eq!(over.lines.len(), 2);
        assert!(over.lines[0].contains(&stamp(2000.0)) && over.lines[0].contains("You went over"), "{:?}", over.lines);
        // Going over again on the far side of the island is another matter.
        game.ledger.write(3000.0, Vec2::new(1300.0, 2700.0), Deed::Tipped);
        assert_eq!(notes(&game).len(), 3);
    }
}
