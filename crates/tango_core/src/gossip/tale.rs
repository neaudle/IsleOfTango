// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Stories told to a whole room. Of an evening at the Slack Tide somebody
//! gets up by the stove every so often and tells the rest of them something:
//! what they saw the rover do, if there is news of it worth the breath, or
//! one of the old ones if not. Everybody leaves off talking to listen,
//! somebody calls out in the middle, and it ends in a laugh. By the last
//! line of a piece of news the whole room knows it, and takes it home.

use super::{Take, about_rover, draw, party, take};
use crate::game::Game;
use crate::icon::Icon;
use crate::kit::part;
use crate::ledger::Entry;
use crate::people::{Tale, rooms};
use glam::Vec3;

/// How far off a voice meant for a whole room carries, m.
pub const CARRIES: f32 = 14.0;
/// How often somebody gets up, island seconds.
const EVERY: f64 = 32.0 * 60.0;
/// Nobody gets up for fewer than this many.
const HOUSE: usize = 4;
/// How many tellings back a room minds hearing again.
const HEARD: usize = 6;

/// What somebody has got up to tell.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Telling {
    News(Entry),
    /// One of the old ones, by its place in the list.
    Yarn(usize),
}

/// The third line is somebody else's.
struct Yarn {
    lines: [&'static str; Tale::LINES as usize],
    icons: [Icon; Tale::LINES as usize],
}

const YARNS: [Yarn; 11] = [
    Yarn {
        lines: ["I shouted my own name up the Long Sound.", "It came back off the mountain, clear as you like.", "They always do that.", "It said, \"She's not in.\"", "I left a message."],
        icons: [Icon::Water, Icon::Peak, Icon::Laugh, Icon::Exclaim, Icon::Heart],
    },
    Yarn {
        lines: ["I had my sandwiches on Gannet Neck.", "One boot in the sound and one in the ocean.", "Nobody's legs are that long!", "They were by the time I'd finished.", "I've had to let my trousers down."],
        icons: [Icon::Water, Icon::Exclaim, Icon::Bang, Icon::Laugh, Icon::Heart],
    },
    Yarn {
        lines: ["You know the Long Bar, over past Ramsfold?", "I walked out there all day. Dying for a pint.", "Oh, you never.", "Four hundred metres of sand, and not a stool on it.", "Lovely view, mind. Terrible service."],
        icons: [Icon::Water, Icon::Question, Icon::Laugh, Icon::Bang, Icon::Heart],
    },
    Yarn {
        lines: ["I dropped my good spoon in Mirror Tarn once.", "So I leaned right out to look for it.", "You never went in!", "I'd say the tarn came up and got me.", "And I climbed out with two spoons."],
        icons: [Icon::Water, Icon::Exclaim, Icon::Laugh, Icon::Water, Icon::Heart],
    },
    Yarn {
        lines: ["There's a hum out at Lantern Point, under the old mast.", "I sat up a whole night to find out what it was.", "Was it the wind?", "It was me. I hum.", "Nobody had ever said."],
        icons: [Icon::Mast, Icon::Question, Icon::Rain, Icon::Exclaim, Icon::Laugh],
    },
    Yarn {
        lines: ["I wore a new hat up to Windy Saddle.", "The wind had it before I'd sat down.", "Did you ever get it back?", "A fortnight on. It came down my chimney.", "Fits better than it did."],
        icons: [Icon::Peak, Icon::Bang, Icon::Question, Icon::Flame, Icon::Heart],
    },
    Yarn {
        lines: ["I found a boot on Cinder Strand. Good boot.", "Next week, there's the other one. Same size.", "Did they fit?", "Lovely. Week after that, a bottle, with a note in it.", "\"Please send back boots.\""],
        icons: [Icon::Water, Icon::Exclaim, Icon::Question, Icon::Parcel, Icon::Laugh],
    },
    Yarn {
        lines: ["I got lost in the fog, and came on Halfway Hut.", "Burned the wood, so I split more for whoever was next.", "And who was next?", "Me. I'd gone round in a circle.", "Best laid stove I ever walked in on."],
        icons: [Icon::Hut, Icon::Flame, Icon::Question, Icon::Exclaim, Icon::Heart],
    },
    Yarn {
        lines: ["My gran said you must never be rude to the Kettle.", "So I went up there and called it a bucket.", "You did not!", "Down came the cloud. I walked home backwards.", "I call it sir now."],
        icons: [Icon::Peak, Icon::Exclaim, Icon::Bang, Icon::Rain, Icon::Laugh],
    },
    Yarn {
        lines: ["An otter had my lunch, down on the jetty.", "So the next day I took two lunches.", "Soft, that's what you are.", "It brought another otter.", "I'm making four now. I don't get any."],
        icons: [Icon::Jetty, Icon::Fish, Icon::Laugh, Icon::Exclaim, Icon::Heart],
    },
    Yarn {
        lines: ["I gave up my seat on the ferry for a ewe.", "She sat down in it. I swear to you, she sat.", "What did they say on deck?", "\"Evening, madam.\" To her, mind, not me.", "I stood the whole way over."],
        icons: [Icon::Boat, Icon::Sheep, Icon::Question, Icon::Heart, Icon::Laugh],
    },
];

/// How a part for the rover came to be lying where it is, by the part's key.
/// Nobody tells one once the part has been brought home.
const LOST: [(&str, Yarn); 6] = [
    ("front-shafts", Yarn {
        lines: ["My uncle took a cart up past Crag Foot.", "The back wheels said yes. The front wheels said no.", "Who won?", "The hill. He left the shafts where they dropped.", "They're by the track yet. Still arguing."],
        icons: [Icon::Peak, Icon::Exclaim, Icon::Question, Icon::Bang, Icon::Laugh],
    }),
    ("hot-motor", Yarn {
        lines: ["There was a red motor went up the Kettle once.", "Fastest thing on the island. Did the last bit on fire.", "It never got there!", "It got to the lake, sat down, and that was that.", "Best view a motor ever had. It's up there still."],
        icons: [Icon::Peak, Icon::Flame, Icon::Exclaim, Icon::Water, Icon::Heart],
    }),
    ("winch-motor", Yarn {
        lines: ["I hitched a winch to a stump up by Halfway Hut.", "Slow? I had my dinner while it took up the slack.", "Did it get the stump out?", "No. It got me, the cart and the dinner to the stump.", "I left it by the post there. It had won."],
        icons: [Icon::Hut, Icon::Mug, Icon::Question, Icon::Timber, Icon::Laugh],
    }),
    ("long-legs", Yarn {
        lines: ["My cousin built a cooler with six wheels.", "Up Windy Saddle, loaded like a cart. Never even slowed.", "And down again?", "Down the Goat Track it bounced clean off its own springs.", "They're lying under the steep bit yet."],
        icons: [Icon::Rover, Icon::Peak, Icon::Question, Icon::Bang, Icon::Laugh],
    }),
    ("balloon-tyres", Yarn {
        lines: ["I met some seals on Cinder Strand. Big fat black ones.", "So I said good morning, as you do.", "And what did they say?", "Nothing. Turns out they were tyres.", "I still say good morning. They've not moved."],
        icons: [Icon::Water, Icon::Exclaim, Icon::Question, Icon::Bang, Icon::Laugh],
    }),
    ("big-pack", Yarn {
        lines: ["They had a battery out on Tern Holm the size of a ewe.", "New one came for the light, so the old one got left on the shore.", "Is there any go in it?", "I patted it. My hair stood up for a week.", "You can walk out there at low water. Wear a hat."],
        icons: [Icon::Lamp, Icon::Sheep, Icon::Question, Icon::Bolt, Icon::Laugh],
    }),
];

/// The old ones, and after them the ones about parts.
fn yarn(y: usize) -> &'static Yarn {
    YARNS.get(y).unwrap_or_else(|| &LOST[y - YARNS.len()].1)
}

impl Game {
    /// Somebody gets up, gets on with it, and the room takes it in.
    pub(super) fn step_tales(&mut self) {
        if let Some(i) = self.people.iter().position(|p| p.tale.is_some()) {
            return self.take_in(i);
        }
        let round = (self.clock / EVERY) as u64;
        if self.gossip.round == round {
            return;
        }
        let settled = |i: &usize| self.people[*i].out_for_the_evening() && self.people[*i].act().is_some();
        let room: Vec<usize> = (0..self.people.len()).filter(settled).collect();
        if room.len() < HOUSE {
            return;
        }
        self.gossip.round = round;
        let Some((teller, what)) = self.next_tale(&room) else { return };
        let others: Vec<usize> = room.into_iter().filter(|&k| k != teller).collect();
        let other = others[(draw(teller, 0, self.clock, 31) * others.len() as f32) as usize % others.len()];
        let told = &mut self.gossip.told;
        if told.len() >= HEARD {
            told.remove(0);
        }
        told.push((teller, what));
        self.people[teller].tale = Some(Tale { what, other, t: 0.0, look: None });
    }

    /// Who gets up next in a room of these people, and with what.
    fn next_tale(&self, room: &[usize]) -> Option<(usize, Telling)> {
        let told = &self.gossip.told;
        // Two pieces of news running, and somebody wants one of the old ones.
        let fed_up = told.len() >= 2 && told.iter().rev().take(2).all(|(_, w)| matches!(w, Telling::News(_)));
        let mut best: Option<(f32, usize, Telling)> = None;
        for n in self.gossip.news.iter().filter(|_| !fed_up) {
            let what = Telling::News(n.entry);
            let age = (self.clock - n.entry.t) / super::STALE;
            if !matches!(take(&n.entry.deed), Some(Take::Funny | Take::Good)) || age > 1.0 || told.iter().any(|(_, w)| *w == what) || !self.still_so(&n.entry) {
                continue;
            }
            let fresh = room.iter().filter(|&&k| !n.known_to(k)).count() as f32;
            for &i in room.iter().filter(|&&i| n.known_to(i)) {
                // It is best from whoever it happened to.
                let own = if party(&n.entry.deed) == Some(i) { 4.0 } else { 0.0 };
                let worth = fresh + own + 3.0 * (1.0 - age as f32) + draw(i, 1, self.clock, 32);
                if fresh > 0.0 && best.is_none_or(|(w, ..)| worth > w) {
                    best = Some((worth, i, what));
                }
            }
        }
        if let Some((_, i, what)) = best {
            return Some((i, what));
        }
        let last = told.last().map(|(i, _)| *i);
        let up: Vec<usize> = room.iter().copied().filter(|i| Some(*i) != last).collect();
        let left: Vec<usize> = (0..YARNS.len() + LOST.len()).filter(|&y| self.still_lost(y) && !told.iter().any(|(_, w)| *w == Telling::Yarn(y))).collect();
        let of = |n: usize, salt: u32| (draw(room.len(), 2, self.clock, salt) * n as f32) as usize % n.max(1);
        Some((*up.get(of(up.len(), 33))?, Telling::Yarn(*left.get(of(left.len(), 34))?)))
    }

    /// A yarn is worth telling, unless it is about a part the player has.
    fn still_lost(&self, y: usize) -> bool {
        y.checked_sub(YARNS.len()).and_then(|k| part(LOST[k].0)).is_none_or(|p| !self.parts.known(p))
    }

    /// What the room, and a rover at the window, get out of it as it goes.
    fn take_in(&mut self, i: usize) {
        let Some(tale) = self.people[i].tale.filter(|_| self.people[i].telling()) else { return };
        let Some(house) = self.people[i].under() else { return };
        let lens = self.rover.pos + Vec3::Y * 0.3;
        let by = lens.distance(self.people[i].pos) < CARRIES && !self.rover.flooded;
        match tale.what {
            Telling::News(entry) => {
                if tale.beat() > Tale::ANSWER
                    && let Some(n) = self.gossip.news.iter_mut().find(|n| n.entry == entry)
                {
                    for (k, q) in self.people.iter().enumerate() {
                        if q.under() == Some(house) && !q.outdoors() && !n.known_to(k) {
                            n.knows.push((k, Some(i)));
                        }
                    }
                }
                // Speak of it, and there it is.
                let seen = by && about_rover(&entry.deed) && rooms::sees_in(&self.world.obstacles[house], lens, self.people[i].face_at());
                let look = (seen && tale.beat() == Tale::LINES - 1).then_some(lens);
                if look.is_some() && tale.look.is_none() {
                    for q in self.people.iter_mut().filter(|q| q.under() == Some(house) && q.in_sight() && !q.outdoors()) {
                        q.wave = 2.6;
                    }
                }
                if let Some(t) = &mut self.people[i].tale {
                    t.look = look;
                }
            }
            Telling::Yarn(_) => {}
        }
    }

    /// The story this one has a line of just now, and who is telling it:
    /// it is theirs, or they are the one calling out in the middle.
    pub fn voice(&self, i: usize) -> Option<(usize, Tale)> {
        let p = self.people.get(i)?;
        let teller = self.people.iter().position(|q| q.telling() && q.under() == p.under())?;
        let tale = self.people[teller].tale?;
        let theirs = if tale.beat() == Tale::ANSWER { tale.other == i && p.act().is_some() && !p.outdoors() } else { teller == i };
        (theirs && !tale.laughing()).then_some((teller, tale))
    }

    pub(super) fn tale_pictures(&self, tale: Tale) -> Vec<Icon> {
        let beat = tale.beat() as usize;
        match tale.what {
            Telling::Yarn(y) => vec![yarn(y).icons[beat.min(yarn(y).icons.len() - 1)]],
            Telling::News(e) => match beat {
                0 => self.news_pictures(&e.deed),
                1 => vec![Icon::Exclaim],
                2 => vec![Icon::Question],
                4 if tale.look.is_some() => vec![Icon::Rover, Icon::Exclaim],
                _ => vec![if take(&e.deed) == Some(Take::Funny) { Icon::Laugh } else { Icon::Heart }],
            },
        }
    }

    pub(super) fn tale_words(&self, teller: usize, tale: Tale) -> Option<String> {
        let beat = tale.beat() as usize;
        let e = match tale.what {
            Telling::Yarn(y) => return yarn(y).lines.get(beat).map(|l| l.to_string()),
            Telling::News(e) => e,
        };
        let funny = take(&e.deed) == Some(Take::Funny);
        // The same words for as long as the line is up.
        let one_of = |lines: &[&str]| lines[(draw(teller, tale.other, e.t, beat as u32) * lines.len() as f32) as usize % lines.len()].to_string();
        Some(match beat {
            0 => format!("Listen. {}", self.headline(teller, usize::MAX, &e.deed)?),
            1 => self.source(teller, &e),
            2 if funny => one_of(&["It never did!", "And then what?", "Oh, the poor thing!"]),
            2 => one_of(&["Go on!", "All by itself?", "Did it really?"]),
            3 if funny => one_of(&["Didn't make a fuss. It never does.", "And you know what? Off it goes again.", "I didn't know where to look."]),
            3 => one_of(&["Never says a word about it, either.", "You'd miss it if it wasn't there.", "And nobody even had to ask twice."]),
            _ if tale.look.is_some() => "And there it is! Look! At the window!".into(),
            _ if about_rover(&e.deed) => "So here's to that little rover.".into(),
            _ => "So here's to that.".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::DAY;
    use crate::kit::PARTS;
    use crate::ledger::Deed;
    use crate::people::{self, taproom};
    use crate::rover::Controls;
    use glam::Vec2;

    fn pub_at(hour: f64) -> (Game, usize) {
        let mut game = Game::new(42);
        game.clock = 2.0 * DAY + hour * 3600.0;
        people::settle(&mut game.people, &game.world, game.clock);
        game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
        let house = taproom::find(&game.world).expect("Saltgrass has a pub");
        (game, house)
    }

    #[test]
    fn news_told_to_the_room_is_known_to_the_room_and_a_rover_at_the_window_is_pointed_out() {
        let (mut game, house) = pub_at(21.2);
        let teller = game.people.iter().position(|p| p.name == "Petra").unwrap();
        let entry = Entry { t: game.clock - 3600.0, at: [2600.0, 2400.0], deed: Deed::Tipped };
        game.gossip.news.push(super::super::News { entry, knows: vec![(teller, None)] });
        let ob = game.world.obstacles[house];
        let inside = |game: &Game| -> Vec<usize> { (0..game.people.len()).filter(|&i| game.people[i].out_for_the_evening()).collect() };
        assert!(inside(&game).len() >= 8, "a full house at ten past nine");
        let (mut lines, mut laughed, mut waved) = (Vec::new(), 0, false);
        for _ in 0..(60 * 60) {
            // Out in front, nose to the glass.
            let at = rooms::outside(&ob, rooms::out(&ob, Vec2::X, 0.0), 2.6);
            game.place_rover(at, people::heading_to(rooms::outside(&ob, rooms::out(&ob, Vec2::X, 0.0), 0.0) - at));
            game.tick(&Controls::default(), 1.0 / 60.0);
            if let Some(line) = (0..game.people.len()).find_map(|i| game.voice(i).and_then(|_| game.words(i)))
                && lines.last() != Some(&line)
            {
                lines.push(line);
            }
            laughed = laughed.max(game.people.iter().filter(|p| p.merry()).count());
            waved |= game.people.iter().any(|p| p.tale.is_some_and(|t| t.look.is_some()) && p.wave > 0.0);
        }
        assert!(lines.len() >= Tale::LINES as usize && lines[0].contains("went right over"), "Petra tells it: {lines:?}");
        assert!(lines.iter().any(|l| l.contains("At the window")) && waved, "and there it is: {lines:?}");
        assert!(laughed >= 8, "everybody laughs: {laughed}");
        let news = &game.gossip.news[0];
        assert!(inside(&game).iter().all(|&i| news.known_to(i)), "everybody in there has heard it");
    }

    #[test]
    fn there_is_a_yarn_about_each_part_out_on_the_island_until_it_is_home() {
        let mut game = Game::new(42);
        let about = |game: &Game| (YARNS.len()..YARNS.len() + LOST.len()).filter(|&y| game.still_lost(y)).count();
        assert!(PARTS.iter().filter(|p| !p.at_home).all(|p| LOST.iter().any(|l| l.0 == p.key)));
        assert_eq!(about(&game), LOST.len());
        game.rig(&[part("hot-motor").unwrap()]);
        assert_eq!(about(&game), LOST.len() - 1);
    }
}
