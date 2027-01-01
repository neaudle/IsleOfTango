// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What people say to the rover, in so many words, and what its driver has written down of it.
//!
//! Nothing here decides who wants what. The words go with what somebody is doing already: asking
//! (`asking.rs`), making something of what they are shown (`showing.rs`), waving to an empty trailer
//! (`outings.rs`) or thanking (`people/thanks.rs`). All of them are true of the island as it stands.
//!
//! Whoever has had something put right also passes on something they know (`Game::passes_on`): where a
//! part for the rover was left, or who else is short of something. Places are told by name and by what
//! is near them, as people do. Finding the way there is the driver's.

use crate::cargo::{Item, ItemKind};
use crate::game::{DAY, Game};
use crate::island::{self, moor};
use crate::pasts::{Event, Hand};
use crate::people::Doing;
use crate::people::ask::{Beat, Plea, Sense};
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};

/// How long a line stays up: to notice it, s, and then for each letter.
const NOTICE: f32 = 1.5;
const LETTER: f32 = 0.05;
/// How long one that goes with a gesture outlasts it, s.
const LINGERS: f32 = 1.0;
/// A gap after a call, and a longer respite at the same stop after a conversation.
const BREATH: f32 = 12.0;
const STOP: f32 = 24.0;
const REST: f32 = 90.0;
/// How near the rover has to be to be spoken to, m.
const EARSHOT: f32 = 20.0;
/// Waving from further off than this is only waving, m.
const CALLS: f32 = 40.0;
/// Thanks that nobody has been near enough to hear for this long are not worth coming back to, island seconds.
const STALE: f64 = 2.0 * DAY;
/// Something done is still worth reading about for so long, island seconds.
const FRESH: f64 = 0.5 * DAY;
/// Near enough to a thing to say it is there, m.
const THERE: f32 = 45.0;
const DOORSTEP: f32 = 16.0;
/// That near their own house, as they say it and as it is written down.
const OWN_DOOR: &str = "right by my house";
const THEIR_DOOR: &str = "right by the house";

/// A part somebody left on the island, and what there is to say of it. In the order they are
/// worth having, near ones and easy ones first.
struct Lead {
    tag: &'static str,
    /// What is called to mind, and where it is. The place is one with a name on the signposts.
    says: &'static [&'static str],
    place: &'static str,
    /// What goes in the notebook.
    what: &'static str,
    note: &'static str,
}

const LEADS: [Lead; 10] = [
    Lead {
        tag: "bill-leg-a",
        says: &[
            "Kit wants to see a rover head the ball. There's a pair of spring legs at Bill Saddle.",
            "Take Rise Road to Bill Track. There's a bench at the top to fit them on.",
        ],
        place: "Bill Saddle",
        what: "Spring legs on Bill Saddle",
        note: "Above Hagg End. Take Rise Road to Bill Track. Fit a pair at the bench to jump.",
    },
    Lead {
        tag: "leg-a",
        says: &[
            "See that contraption they call the Fling? Two of its old spring legs are lying in the grass behind it.",
            "One on each side and you'd hop like a hare. Put on just the one and, well, I'd want to watch.",
        ],
        place: "The Fling",
        what: "Two spring legs",
        note: "In the grass behind the Fling. Hold to squash them, let go to leap.",
    },
    Lead {
        tag: "bush-wheel-a",
        says: &[
            "You've earned this. Somebody left four bush wheels up at the Shoulder, under a flag.",
            "Lugs like a bear's claws. They'd take you up banks your own wheels only polish. Follow the signs.",
        ],
        place: "The Shoulder",
        what: "Four bush wheels",
        note: "At the Shoulder, under a flag. They climb mud, turf and snow.",
    },
    Lead {
        tag: "wing-a",
        says: &[
            "Ever seen a gull take off from the Mantel? There’s a pair of wings up by the workbench.",
            "One on each side, a good run at the edge… Oh, do come back and tell me what the roofs look like.",
        ],
        place: "The Mantel",
        what: "Gull wings",
        note: "By the workbench on the Mantel. Fit both and spread them at speed to glide.",
    },
    Lead {
        tag: "ladder-frame",
        says: &[
            "You could carry twice that. There's a spare frame by the tarn on the Mantel, above the falls.",
            "Hooks on behind you. Pick the yellow wheels for the new hubs and you can turn in my kitchen.",
        ],
        place: "The Mantel",
        what: "A ladder frame",
        note: "By the tarn on the Mantel, above the village. Extra bed. Yellow wheels steer the tail.",
    },
    Lead {
        tag: "wind-up-motor",
        says: &[
            "Do you like a toy? There's a wind-up motor lying past the Jetty, by the heap of earth.",
            "Roll backwards and it winds. Then hang on to your hat.",
        ],
        place: "Saltgrass Jetty",
        what: "A wind-up motor",
        note: "East of the Jetty, by the heap of earth. Rolling back winds it up.",
    },
    Lead {
        tag: "float-a",
        says: &[
            "There's a pair of floats out at the Nab, by the lookout. Bolt those on and you'd swim.",
            "Mind the bridge over the Gut. It's short of planks, so take a few boards along.",
        ],
        place: "The Nab",
        what: "A pair of floats",
        note: "At the Nab, past the Gut. The bridge there is missing planks: bring boards.",
    },
    Lead {
        tag: "paddle-a",
        says: &[
            "See that rock off the Nab? The Button. There’s a pair of paddle wheels up there.",
            "With floats you could paddle south to Selkie Landing. They play football just up the hill.",
        ],
        place: "The Button",
        what: "Paddle wheels",
        note: "On the Button. Launch from Button Brae with floats. Follow the skerries south to Selkie Landing.",
    },
    Lead {
        tag: "rally-motor",
        says: &[
            "Somebody hauled a rally motor to the top of the old volcano and never brought it down. The Lid, we call it.",
            "There's snow on the rim. You'll want bush wheels for that, or a great deal of patience.",
        ],
        place: "The Lid",
        what: "A rally motor",
        note: "On the Lid, the top of the volcano. Snow on the way: take bush wheels.",
    },
    Lead {
        tag: "jet-a",
        says: &[
            "I shouldn't tell you this. There are two pulsejets out on the Hook, at the end of the longest road we've got.",
            "They're out there because of the noise. Don't light them by my washing.",
        ],
        place: "The Hook",
        what: "Two pulsejets",
        note: "On the Hook, at the far west end of the road. Loud.",
    },
];

/// What somebody is saying.
#[derive(Clone, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Said {
    pub who: usize,
    pub text: String,
    /// Seconds of it left.
    left: f32,
    /// Keep the words fixed while the same gesture plays out.
    #[serde(default)]
    gesture: Option<Beat>,
}

/// What a line in the notebook is about.
#[derive(Clone, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum About {
    /// Something wanted here.
    Want { what: ItemKind, goes: Vec3 },
    /// A part, by its tag.
    Part(String),
}

#[derive(Clone, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Note {
    /// Whose wish it is, or who told the driver.
    pub who: String,
    pub about: About,
    /// Where they said there was one.
    seen: String,
    /// When it was put right, or found.
    pub done: Option<f64>,
}

/// Somebody with something to say as soon as the rover is about.
#[derive(Clone, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Owed {
    who: String,
    house: usize,
    event: Event,
    since: f64,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Quiet {
    seconds: f32,
    stop: Option<Vec2>,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Talk {
    pub now: Option<Said>,
    /// What they will say after that.
    next: Vec<String>,
    /// The notebook, the latest last.
    pub notes: Vec<Note>,
    owed: Vec<Owed>,
    /// Whoever has called out to the rover, and does not need to say it twice.
    #[serde(default)]
    called: Option<usize>,
    /// Where the driver last heard someone, and seconds of quiet since.
    #[serde(default)]
    quiet: Option<Quiet>,
    /// How many times somebody has passed something on.
    told: u32,
    /// Somebody is at the wheel. The first neighbour only crosses the road for a rover that will hear them.
    #[serde(skip)]
    pub attended: bool,
}

impl Talk {
    /// Whether this household has thanks to give for any of these.
    pub(crate) fn owes(&self, house: usize, events: &[Event]) -> bool {
        self.owed.iter().any(|o| o.house == house && events.contains(&o.event))
    }

    /// Passing a wave buys a short break. After stopping for a conversation
    /// let the driver move on, or stay parked a while without starting another.
    fn rest(&mut self, dt: f32, at: Vec2) {
        if let Some(line) = &self.now {
            let hail = self.called == Some(line.who) && line.gesture.is_none();
            self.quiet = Some(Quiet { seconds: 0.0, stop: (!hail).then_some(at) });
        } else if let Some(q) = &mut self.quiet {
            q.seconds += dt;
            if q.seconds >= REST || (q.seconds >= BREATH && q.stop.is_none_or(|p| p.distance(at) > STOP)) {
                self.quiet = None;
            }
        }
    }

    /// Nobody has told the driver anything yet.
    pub(crate) fn stranger(&self) -> bool {
        self.attended && self.notes.is_empty()
    }

    fn line(&mut self, who: usize, text: String) {
        let left = NOTICE + text.chars().count() as f32 * LETTER;
        self.now = Some(Said { who, text, left, gesture: None });
    }

    /// One after another.
    fn says(&mut self, who: usize, lines: Vec<String>) {
        let mut lines = lines.into_iter();
        let Some(first) = lines.next() else { return };
        self.line(who, first);
        self.next = lines.collect();
    }

    fn write_down(&mut self, note: Note) {
        self.notes.retain(|n| n.about != note.about);
        self.notes.push(note);
    }

    fn knows(&self, about: &About) -> bool {
        self.notes.iter().any(|n| n.about == *about)
    }

    /// How long all of this takes to say, s.
    fn takes(lines: &[String]) -> f32 {
        lines.iter().map(|l| NOTICE + l.chars().count() as f32 * LETTER).sum()
    }

    /// Everything that lasts since the game changed.
    pub(crate) fn follow(&mut self, was: Talk) {
        self.notes = was.notes;
        self.told = was.told;
    }
}

/// "the Shoulder" in the middle of a sentence.
fn spoken(place: &str) -> String {
    place.strip_prefix("The ").map_or_else(|| place.to_owned(), |rest| format!("the {rest}"))
}

fn bearing(d: Vec2) -> &'static str {
    let eighth = (d.x.atan2(-d.y) / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.0) as usize;
    ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"][eighth.min(7)]
}

fn count(n: usize) -> String {
    ["no", "one", "two", "three", "four", "five", "six"].get(n).map_or_else(|| n.to_string(), |s| (*s).to_owned())
}

fn capital(text: &str) -> String {
    let mut all = text.chars();
    all.next().map_or(String::new(), |c| c.to_uppercase().chain(all).collect())
}

/// The named place nearest to this.
fn nearest(world: &World, at: Vec2) -> Option<(&'static str, Vec2)> {
    let all = world.places.iter().filter(|p| island::moor::same_shore(p.pos, at));
    all.min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at))).map(|p| (p.name, at - p.pos))
}

impl Game {
    /// Whoever speaks for a house.
    fn owner(&self, house: usize) -> Option<&'static str> {
        self.people.iter().filter(|p| p.lives_at() == Some(house)).min_by_key(|p| p.young).map(|p| p.name)
    }

    /// Whose door this is by, leaving out the speaker's own.
    fn by_whose(&self, at: Vec2, but: Option<usize>) -> Option<&'static str> {
        let far = |h: usize| self.world.obstacles[h].centre.xz().distance(at);
        let houses: std::collections::BTreeSet<usize> = self.people.iter().filter_map(|p| p.lives_at()).filter(|h| Some(*h) != but).collect();
        houses.into_iter().filter(|&h| far(h) < DOORSTEP).min_by(|&a, &b| far(a).total_cmp(&far(b))).and_then(|h| self.owner(h))
    }

    /// Where that is, the way somebody standing here would say it.
    fn where_is(&self, who: usize, at: Vec2) -> String {
        let p = &self.people[who];
        let home = p.lives_at();
        if home.is_some_and(|h| self.world.obstacles[h].centre.xz().distance(at) < DOORSTEP) {
            return OWN_DOOR.into();
        }
        if at.distance(moor::TABLE) < 6.0 {
            return "by the table at Hagg End".into();
        }
        if at.distance(moor::BOAT) < 7.0 {
            return "by the boat at Creel Yard".into();
        }
        if at.distance(island::START) < 30.0 {
            return "in the depot yard".into();
        }
        if let Some(name) = self.by_whose(at, home) {
            return format!("by {name}'s house");
        }
        match nearest(&self.world, at) {
            Some((name, off)) if off.length() < THERE => format!("by {}", spoken(name)),
            Some((name, off)) => format!("{} of {}", bearing(off), spoken(name)),
            None => "a long way off".into(),
        }
    }

    /// What is wanted here, to somebody who has not been told.
    fn wanted_for(&self, what: ItemKind, goes: Vec3) -> String {
        match what {
            ItemKind::Plank => {
                let bay = self.siding.open().map(|g| &self.siding.bays[g.bay]).find(|b| b.put.at.distance(goes) < 0.1);
                let boat = self.boats.all.iter().find(|b| b.pos.distance(goes) < 1.0);
                match (bay.and_then(|b| self.owner(b.house)), boat.and_then(|b| self.owner(b.house?))) {
                    (Some(name), _) => format!("{name}'s wall"),
                    (_, Some(name)) if goes.xz() == moor::BOAT => format!("{name}'s boat at Creel Yard"),
                    (_, Some(name)) => format!("{name}'s boat, on the shore by the Jetty"),
                    _ => match nearest(&self.world, goes.xz()) {
                        Some((name, _)) => format!("the bridge at {}", spoken(name)),
                        None => "a bridge".into(),
                    },
                }
            }
            ItemKind::Timber if goes.xz() == moor::TABLE => "the last bench at the Hagg End green".into(),
            ItemKind::Timber => "the long table they're making on the Quay".into(),
            ItemKind::Engine => "the boat on the shore by the Jetty".into(),
            ItemKind::Ball if goes.xz() == moor::GREEN => "the green at Hagg End, up Kit's Cut".into(),
            ItemKind::Ball => "the green. They'll be missing it".into(),
            ItemKind::Lamb => "Hedda's flock, at Woolgather. That's Biscuit, that is".into(),
            ItemKind::GlassFloat => "a hook by somebody's door".into(),
            ItemKind::Basket => "salmonberries to share at supper".into(),
            ItemKind::Fish => "supper, if you leave it at a door".into(),
            ItemKind::Cookpot => "the table, before it's cold".into(),
            _ => "the depot yard".into(),
        }
    }

    /// How many more of these it takes here.
    fn short_of(&self, what: ItemKind, goes: Vec3) -> usize {
        let none = |all: &[Option<usize>]| all.iter().filter(|p| p.is_none()).count();
        match what {
            ItemKind::Plank => match self.boats.all.iter().find(|b| b.pos.distance(goes) < 1.0) {
                Some(b) => none(&b.boards),
                None => self.siding.open().filter(|g| self.siding.bays[g.bay].put.at.distance(goes) < 0.1).count(),
            },
            ItemKind::Timber => self.makings.all.iter().filter(|m| m.goes(&self.world).distance(goes) < 0.5).map(|m| none(&m.pieces)).sum(),
            ItemKind::Engine => self.boats.all.iter().filter(|b| b.at_berth().pad == goes.xz() && b.engine.is_none()).count(),
            ItemKind::Lamb => self.stray_lamb().is_some() as usize,
            ItemKind::Ball => self.balls_missed().iter().filter(|(_, at)| at.distance(goes.xz()) < 1.0).count(),
            _ => 0,
        }
    }

    /// The words that go with what somebody is showing the rover.
    fn words_for(&self, who: usize, plea: &Plea, beat: Beat) -> String {
        let n = self.short_of(plea.what, plea.goes);
        let boat = plea.what == ItemKind::Plank && self.boats.all.iter().any(|b| b.pos.distance(plea.goes) < 1.0);
        if let Some(shown) = plea.shown {
            return match (beat, shown.sense) {
                (Beat::Look, _) => "What have you got there?".into(),
                (_, Sense::Goes) => format!("That would do for {}.", self.wanted_for(plea.what, plea.goes)),
                (_, Sense::Funny) => "Ha! Very smart. Is there a party?".into(),
                (_, Sense::NoIdea) => "Couldn't tell you what that's for, I'm afraid.".into(),
            };
        }
        match beat {
            Beat::Shape(_) => match plea.what {
                ItemKind::Plank if plea.goes.xz() == moor::BOAT => "One board short of a fishing boat. I've been eating potatoes all week.".into(),
                ItemKind::Timber if plea.goes.xz() == moor::TABLE => "I made a table to watch the match from. Bit hard to see through it sitting on the grass.".into(),
                ItemKind::Ball if plea.goes.xz() == moor::GREEN => "I said boot it. I didn't mean off the hill! Can you fetch our ball?".into(),
                ItemKind::Plank if boat => format!("Three summers I've meant to get this boat back in the water. She wants {} more {}.", count(n), if n == 1 { "board" } else { "boards" }),
                ItemKind::Plank => "I can feel the wind round my ankles in the kitchen. Could you fetch a board?".into(),
                ItemKind::Timber => format!("I'm making a long table, for anybody who's hungry. I need {} more {}.", count(n), if n == 1 { "timber" } else { "timbers" }),
                ItemKind::Engine => "She rows beautifully. I don't. Could you bring me her engine?".into(),
                ItemKind::Lamb => "Biscuit's wandered off again! About so high, no sense at all. Could you fetch my lamb home?".into(),
                ItemKind::Ball => "Our ball's gone! Can you get it back?".into(),
                _ => "Could you bring me something?".into(),
            },
            Beat::Goes if plea.brought => match plea.what {
                ItemKind::Lamb => "There's my Biscuit! Up to Woolgather with you both, and go easy on the bends.".into(),
                ItemKind::Ball if plea.goes.xz() == moor::GREEN => "You got it! Pass it in between the posts at Hagg End!".into(),
                ItemKind::Ball => "You've got it! Put it on the green!".into(),
                ItemKind::Plank if plea.goes.xz() == moor::BOAT => "Perfect! Down by the boat at Creel Yard, please.".into(),
                ItemKind::Timber if plea.goes.xz() == moor::TABLE => "That's the bench! Leave it by the table on the green.".into(),
                _ => "Oh, you've got one! It goes just there. Set it down and I'll do the nailing.".into(),
            },
            Beat::Goes => match plea.what {
                ItemKind::Plank if plea.goes.xz() == moor::BOAT => "Leave a short board by the hull at Creel Yard. I'll nail it on.".into(),
                ItemKind::Timber if plea.goes.xz() == moor::TABLE => "Bring a long timber to the table at Hagg End. I'll make us a bench.".into(),
                ItemKind::Ball if plea.goes.xz() == moor::GREEN => "Right here on the Hagg End green. You can play too!".into(),
                ItemKind::Plank if boat => "Any old boards will do. Leave them by the hull and I'll nail them on.".into(),
                ItemKind::Plank => {
                    let way = plea.goes.xz() - self.rover.pos.xz();
                    if way.length() > 12.0 {
                        format!("My house is {} of here. Leave it by the wall and I'll nail it up.", bearing(way))
                    } else {
                        "Just there. Any colour. Leave it by the wall and I'll nail it up.".into()
                    }
                }
                ItemKind::Timber => "Just there, where you can see the bay. Set them down beside it.".into(),
                ItemKind::Engine => "Set it down by the boat and I'll hang it on.".into(),
                ItemKind::Lamb => "Set Biscuit down near the others at Woolgather, off the Saddle Road. The old ewe will see to the rest.".into(),
                _ => "We play just there, on the green.".into(),
            },
            Beat::Seen => {
                let at = self.where_is(who, plea.seen.unwrap_or_default().xz());
                match plea.what {
                    ItemKind::Plank if plea.goes.xz() == moor::BOAT => format!("I saw a good offcut {at}."),
                    ItemKind::Timber if plea.goes.xz() == moor::TABLE => format!("I left a length {at}."),
                    ItemKind::Ball => format!("It went {at}."),
                    ItemKind::Lamb => format!("Somebody saw a lamb {at}, looking pleased with itself."),
                    ItemKind::Engine => format!("Last I saw it, it was lying {at}. Mind the tide."),
                    _ => format!("I saw one lying {at}."),
                }
            }
            Beat::Unknown => match plea.what {
                ItemKind::Ball => "We don't know where it went.".into(),
                _ => "I couldn't say where there is one. The sea brings them in, after a gale.".into(),
            },
            Beat::Look => String::new(),
        }
    }

    /// Favors, rides and invitations share the same opening, including the time
    /// somebody spends walking over and the pauses between gestures.
    pub(crate) fn open_to_invitation(&self) -> bool {
        self.asking.now.is_none() && self.hailing().is_none()
            && self.talk.now.is_none() && self.talk.quiet.is_none()
    }

    fn hailing(&self) -> Option<usize> {
        self.outings.now.filter(|o| o.stage == crate::outings::Stage::Hailing).map(|o| o.who)
    }

    fn say_gesture(&mut self) -> bool {
        let Some(ask) = self.asking.now.filter(|a| a.telling) else { return false };
        let who = ask.who;
        let p = &self.people[who];
        let Some(plea) = p.plea.as_ref() else { return false };
        let laughs = plea.shown.is_some_and(|s| s.sense == Sense::Funny) && matches!(p.doing, Doing::Asking(t) if t > 1.0);
        let Some(beat) = p.beat().or(laughs.then_some(Beat::Unknown)) else { return false };
        if let Some(said) = &mut self.talk.now
            && said.who == who
            && said.gesture.is_some_and(|was| std::mem::discriminant(&was) == std::mem::discriminant(&beat))
        {
            said.left = LINGERS;
        } else {
            let text = self.words_for(who, plea, beat);
            self.talk.next.clear();
            self.talk.now = Some(Said { who, text, left: LINGERS, gesture: Some(beat) });
            self.note_what_is_asked(who);
        }
        true
    }

    /// Somebody would like the rover to stop.
    fn calls(&self, who: usize) -> Option<String> {
        let p = &self.people[who];
        if !p.outdoors() || p.pos.distance(self.rover.pos) >= CALLS {
            return None;
        }
        if self.asking.busy(who) {
            let words = if self.talk.stranger() { "Oh! There's somebody in there. Hold on, I'm coming over!" } else if p.young { "Hey! Rover! Over here!" } else { "Hello, rover! Have you got a minute?" };
            return Some(words.into());
        }
        let out = self.outings.now?;
        let view = self.view_at(out.to)?;
        Some(format!("Is that seat free? I've always wanted to see {}.", spoken(view.name)))
    }

    // One invitation per leg. Wait for a gap in conversation.
    fn hear_picker(&mut self) {
        use crate::berries::Leg;
        for (i, trip) in self.berries.trips.iter().copied().enumerate() {
            let p = &self.people[trip.who];
            if trip.heard == Some(trip.leg) || p.body.is_some() || !p.outdoors() || p.pos.distance(self.rover.pos) > EARSHOT {
                continue;
            }
            let words = match trip.leg {
                Leg::Out if self.open_to_invitation() && p.carrying == Some(trip.basket) && p.news.rover() != Some(false) && p.at().distance(self.berries.thickets[trip.thicket].at) > crate::people::lift::NEAR =>
                    "Going for salmonberries! Pull up beside me with an empty bed and I'll show you the patch.",
                Leg::Picking if p.news.rover() != Some(false) && self.rack_free(None) && p.door.distance(p.at()) > 65.0 =>
                    "Park close to the basket and I'll load you up when it's full.",
                Leg::Rack => "Hold still! Take these back to a village doorstep. Easy on the bends!",
                _ => continue,
            };
            self.berries.trips[i].heard = Some(trip.leg);
            self.talk.line(trip.who, words.into());
            return;
        }
    }

    /// Ten times a second, after everybody has made up their minds.
    pub(crate) fn step_talk(&mut self, dt: f32) {
        self.keep_the_notebook();
        let mut thanked = None;
        for (who, p) in self.people.iter_mut().enumerate() {
            if p.news.take_word() && p.pos.distance(self.rover.pos) < EARSHOT {
                thanked.get_or_insert(who);
            }
        }
        self.talk.rest(dt, self.rover.pos.xz());
        if self.say_gesture() {
            return;
        }
        let caller = self.asking.now.filter(|a| !a.telling && a.shown.is_none()).map(|a| a.who).or_else(|| self.hailing());
        self.talk.called = self.talk.called.filter(|&who| Some(who) == caller);
        if let Some(said) = &mut self.talk.now {
            said.left -= dt;
            let who = said.who;
            let heard = self.people.get(who).is_some_and(|p| p.outdoors() && p.body.is_none() && p.pos.distance(self.rover.pos) < CALLS);
            if heard && said.left > 0.0 {
                return;
            }
            let next = (heard && !self.talk.next.is_empty()).then(|| self.talk.next.remove(0));
            self.talk.now = None;
            match next {
                Some(text) => return self.talk.line(who, text),
                None => self.talk.next.clear(),
            }
        }
        if let Some(who) = caller
            && self.talk.called.is_none()
            && let Some(text) = self.calls(who)
        {
            self.talk.called = Some(who);
            return self.talk.line(who, text);
        }
        if self.asking.now.is_some() || self.hailing().is_some() {
            return;
        }
        if self.pays_its_thanks() {
            return;
        }
        if let Some(who) = thanked {
            let p = &self.people[who];
            let ways: &[&str] = if p.young { &["Thank you!", "You're the best rover!", "Again! Again!"] } else { &["Thank you, little one.", "That's kind of you.", "Much obliged, rover.", "You're a good neighbour."] };
            let text = ways[(who + (self.clock / 600.0) as usize) % ways.len()].to_owned();
            self.talk.line(who, text);
        } else {
            self.hear_picker();
        }
    }

    /// It goes in the notebook as soon as they have begun to ask.
    fn note_what_is_asked(&mut self, who: usize) {
        let p = &self.people[who];
        let Some(plea) = p.plea.filter(|plea| plea.shown.is_none() && matches!(p.doing, Doing::Asking(_))) else { return };
        let about = About::Want { what: plea.what, goes: plea.goes };
        let seen = plea.seen.map(|at| self.where_is(who, at.xz()).replace(OWN_DOOR, THEIR_DOOR)).unwrap_or_default();
        if self.talk.notes.iter().any(|n| n.about == about && n.seen == seen && n.who == p.name) {
            return;
        }
        // They have told the driver of the place, so it has a name on the map.
        if let Some((name, off)) = plea.seen.and_then(|at| nearest(&self.world, at.xz()))
            && seen.ends_with(&spoken(name))
            && off.is_finite()
        {
            self.atlas.learn(name);
        }
        if plea.goes.xz() == moor::GREEN || plea.goes.xz() == moor::TABLE {
            self.atlas.learn(moor::HAGG);
        } else if plea.goes.xz() == moor::BOAT {
            self.atlas.learn(moor::CREEL);
        }
        let who = self.people[who].name.to_owned();
        self.talk.write_down(Note { who, about, seen, done: None });
    }

    /// Somebody has just nailed on what the rover brought.
    pub(crate) fn owe_a_word(&mut self, house: usize, by: Hand, event: Event) {
        if let Hand::Person(who) = by
            && matches!(event, Event::Mended | Event::Planked | Event::Made | Event::Engine | Event::Found | Event::Folded)
        {
            let who = self.people[who].name.to_owned();
            self.talk.owed.retain(|o| o.house != house || o.event != event);
            self.talk.owed.push(Owed { who, house, event, since: self.clock });
        }
    }

    /// Whoever had something put right says so once the rover is by, and passes something on.
    fn pays_its_thanks(&mut self) -> bool {
        let clock = self.clock;
        self.talk.owed.retain(|o| clock - o.since < STALE);
        let ready = |o: &Owed| {
            let who = self.people.iter().position(|p| p.name == o.who)?;
            let p = &self.people[who];
            let free = p.outdoors() && p.body.is_none() && p.talk.is_none() && !matches!(p.doing, Doing::Asking(_) | Doing::Boating);
            (free && p.pos.distance(self.rover.pos) < EARSHOT && p.news.rover() != Some(false)).then_some(who)
        };
        let Some((k, who)) = self.talk.owed.iter().enumerate().find_map(|(k, o)| Some((k, ready(o)?))) else { return false };
        let Owed { house, event, .. } = self.talk.owed.remove(k);
        let left = match event {
            Event::Mended => self.siding.state(&self.world, house).0,
            Event::Planked => self.boats.all.iter().filter(|b| b.house == Some(house)).map(|b| b.boards.iter().filter(|p| p.is_none()).count()).sum(),
            Event::Made => self.makings.all.iter().filter(|m| m.is_of(Some(house))).map(|m| m.pieces.iter().filter(|p| p.is_none()).count()).sum(),
            _ => 0usize,
        };
        let done = left == 0;
        let mut lines: Vec<String> = vec![match event {
            Event::Mended if !done => "That's one hole plugged. Thanks for the board!".into(),
            Event::Mended if self.siding.state(&self.world, house).1 > 0 =>
                "I rather like that little patch. I'll leave it that colour. Thank you!".into(),
            Event::Mended => "Look at that. Even the paint matches! My ankles thank you.".into(),
            Event::Found => "Biscuit's home! And smelling of rover. If you've the patience, see the whole flock into the fold. They need shearing.".into(),
            Event::Folded => "All of them in the fold, and nobody up a tree! I'll get the shears. Come and see them after, you'll laugh.".into(),
            Event::Planked if done && self.boats.all.iter().any(|b| b.house == Some(house) && b.at_berth().pad == moor::BOAT) =>
                "No more bailing with my boots! Soon as it's calm I'll try for a fish for supper.".into(),
            Event::Made if done && self.makings.all.iter().any(|m| m.is_of(Some(house)) && m.plan().at == moor::TABLE) =>
                "Room for four! Five if you park underneath. If there's fish we'll eat here at five.".into(),
            Event::Planked if done => "That's her whole again! A coat of paint, a dry day, and she's going in the water.".into(),
            Event::Made if done => "That's the last of it. Come by at supper time and see who's sitting here!".into(),
            Event::Planked | Event::Made => format!("That's another one on. {} to go, if you come across any.", capital(&count(left))),
            _ => "Listen to that! We could go right over the sound. Thank you!".into(),
        }];
        if event == Event::Engine {
            self.atlas.learn(island::sound::LANDING);
            self.atlas.learn(moor::HAGG);
            lines.push("Fancy a game at Hagg End? Take floats south from the Nab to Selkie Landing.".into());
        } else if done {
            lines.extend(self.passes_on(who));
        }
        // Long enough to say it to the rover's face.
        let p = &mut self.people[who];
        if matches!(p.doing, Doing::Walking | Doing::Pause(_)) && p.carrying.is_none() {
            p.doing = Doing::Pause(1.4 - Talk::takes(&lines).min(16.0));
        }
        self.talk.says(who, lines);
        true
    }

    /// Something worth knowing: a part lying about, or else a neighbour who could do with the rover,
    /// turn and turn about. It goes in the notebook.
    fn passes_on(&mut self, who: usize) -> Vec<String> {
        let told = self.talk.told;
        self.talk.told += 1;
        let part = |game: &mut Game| {
            let there = |l: &&Lead| {
                let about = About::Part(l.tag.into());
                let lies = |it: &Item| it.fitted.is_none() && it.favour == 0.0 && !it.brought && it.pos.y > game.world.tide();
                let local = game.world.place_named(l.place).is_some_and(|k| moor::same_shore(game.world.places[k].pos, game.people[who].door));
                local && !game.talk.knows(&about) && island::tagged(&game.items, l.tag).is_some_and(|i| lies(&game.items[i]) && !game.aboard(i))
            };
            let lead = LEADS.iter().find(there)?;
            let name = game.people[who].name.to_owned();
            game.atlas.learn(lead.place);
            if lead.tag == "paddle-a" {
                game.atlas.learn(island::sound::LANDING);
            }
            game.talk.write_down(Note { who: name, about: About::Part(lead.tag.into()), seen: String::new(), done: None });
            Some(lead.says.iter().map(|s| (*s).to_owned()).collect())
        };
        let neighbour = |game: &mut Game| {
            let (name, what, goes) = game.somebody_short(who)?;
            let text = match what {
                ItemKind::Timber if goes.xz() == moor::TABLE => {
                    game.atlas.learn(moor::HAGG);
                    format!("{name} needs one long timber for the table on Hagg End green.")
                }
                ItemKind::Plank if goes.xz() == moor::BOAT => {
                    game.atlas.learn(moor::CREEL);
                    format!("{name} needs a short board for the boat at Creel Yard. We could have fresh fish here!")
                }
                ItemKind::Timber => format!("If you've a while, {name} is making a long table on the Quay and can't shift the timbers alone."),
                ItemKind::Engine => format!("{name} could do with a hand, down by the Jetty. That boat's engine is lying out past the Strand."),
                _ if game.boats.all.iter().any(|b| b.pos.distance(goes) < 1.0) => format!("You should call on {name}, down by the Jetty. There's a boat there that's wanted boards for three summers."),
                _ => format!("The gale was at {name}'s wall too. I expect a board would be welcome."),
            };
            let mut lines = vec![text];
            let mut seen = String::new();
            if (goes.xz() == moor::TABLE || goes.xz() == moor::BOAT)
                && let Some(at) = game.recalls(who, what, None, goes)
            {
                seen = game.where_is(who, at.xz()).replace(OWN_DOOR, THEIR_DOOR);
                lines.push(format!("I saw one {seen}."));
            }
            game.talk.write_down(Note { who: name.into(), about: About::Want { what, goes }, seen, done: None });
            Some(lines)
        };
        // Over the sound it's a short round trip with a load each way.
        let found = if told % 2 == 0 && self.people[who].door.y <= island::sound::SHORE {
            part(self).or_else(|| neighbour(self))
        } else {
            neighbour(self).or_else(|| part(self))
        };
        found.unwrap_or_default()
    }

    /// Somebody in the same village wants something the driver has not heard of, the big jobs first.
    fn somebody_short(&self, teller: usize) -> Option<(&'static str, ItemKind, Vec3)> {
        let p = &self.people[teller];
        let boats = self.boats_want_boards().into_iter().map(|(house, goes)| (house, ItemKind::Plank, goes));
        let engines = self.boats_want_engines().into_iter().map(|(house, goes)| (house, ItemKind::Engine, goes));
        let walls = self.wants_boards().into_iter().map(|(house, goes)| (house, ItemKind::Plank, goes));
        let all = boats.chain(self.makings_want()).chain(engines).chain(walls);
        let new = |&(house, what, goes): &(usize, ItemKind, Vec3)| {
            Some(house) != p.lives_at() && island::moor::same_shore(p.door, goes.xz()) && !self.talk.knows(&About::Want { what, goes })
        };
        all.filter(new).find_map(|(house, what, goes)| Some((self.owner(house)?, what, goes)))
    }

    /// Cross off what has been seen to, and leave out what was seen to long ago.
    fn keep_the_notebook(&mut self) {
        let clock = self.clock;
        let mut notes = std::mem::take(&mut self.talk.notes);
        for n in notes.iter_mut().filter(|n| n.done.is_none()) {
            let over = match &n.about {
                About::Want { what, goes } => self.short_of(*what, *goes) == 0,
                About::Part(tag) => island::tagged(&self.items, tag).is_none_or(|i| self.items[i].fitted.is_some() || self.aboard(i)),
            };
            n.done = over.then_some(clock);
        }
        // Parts stay in it, crossed off, so that nobody is told of them again.
        notes.retain(|n| matches!(n.about, About::Part(_)) || n.done.is_none_or(|t| clock - t < FRESH));
        self.talk.notes = notes;
    }

    /// The notebook as it reads: a heading, the rest of it and whether it is crossed off. What there
    /// is still to do comes first, the latest at the top.
    pub fn notebook(&self) -> Vec<(String, String, bool)> {
        let read = |n: &Note| {
            let (head, rest) = match &n.about {
                About::Part(tag) => {
                    let lead = LEADS.iter().find(|l| l.tag == tag)?;
                    (lead.what.to_owned(), if n.done.is_some() { "Found.".into() } else { format!("{} Told by {}.", lead.note, n.who) })
                }
                About::Want { what, goes } => {
                    let left = self.short_of(*what, *goes);
                    let boat = self.boats.all.iter().any(|b| b.pos.distance(*goes) < 1.0);
                    let (wants, after) = match what {
                        ItemKind::Plank if goes.xz() == moor::BOAT => ("A board for the boat at Creel Yard.".into(), "The fishing boat is patched."),
                        ItemKind::Timber if goes.xz() == moor::TABLE => ("A timber for the bench on Hagg End green.".into(), "The seats are on. Supper on the green if there's fish."),
                        ItemKind::Ball if goes.xz() == moor::GREEN => ("Return the ball to Hagg End green.".into(), "The ball's back in play."),
                        ItemKind::Plank if boat => (format!("{} board{} for the boat by the Jetty.", capital(&count(left)), if left == 1 { "" } else { "s" }), "The boat is whole."),
                        ItemKind::Plank => ("A board for the wall.".into(), "The wall is mended."),
                        ItemKind::Timber => (format!("{} timber{} for the long table on the Quay.", capital(&count(left)), if left == 1 { "" } else { "s" }), "The long table is finished."),
                        ItemKind::Engine => ("The engine for the boat by the Jetty.".into(), "The boat has its engine."),
                        ItemKind::Lamb => ("Biscuit the lamb, home to Woolgather.".into(), "Biscuit is home."),
                        ItemKind::Ball => ("The ball, back on the green.".into(), "They have their ball back."),
                        _ => ("Something brought.".into(), "Done."),
                    };
                    let seen = if n.seen.is_empty() { String::new() } else { format!(" One was seen {}.", n.seen) };
                    (n.who.clone(), if n.done.is_some() { after.to_owned() } else { wants + &seen })
                }
            };
            Some((head, rest, n.done.is_some()))
        };
        let (open, over): (Vec<&Note>, Vec<&Note>) = self.talk.notes.iter().rev().partition(|n| n.done.is_none());
        let lately = over.into_iter().filter(|n| n.done.is_some_and(|t| self.clock - t < FRESH));
        let mut all: Vec<(String, String, bool)> = Vec::new();
        for line in open.into_iter().chain(lately).filter_map(read) {
            // Two boards off one wall read the same, and once is enough.
            if !all.contains(&line) {
                all.push(line);
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lead_is_to_something_that_is_there() {
        let game = crate::test_island::new_game();
        for lead in &LEADS {
            let i = island::tagged(&game.items, lead.tag).unwrap_or_else(|| panic!("no {}", lead.tag));
            let place = game.world.places.iter().find(|p| p.name == lead.place).unwrap_or_else(|| panic!("no {}", lead.place));
            let off = game.items[i].pos.xz().distance(place.pos);
            assert!(off < 80.0, "{} is {off} m from {}", lead.tag, lead.place);
        }
    }
}
