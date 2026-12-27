//! A hole the delivery bot left in somebody's shed, and what comes of it.
//!
//! The preview owns the crash: which wall, where along it, and who was
//! looking. This owns the rest. The hole stays until it is boarded up.
//! Whoever lives there finds it when they are next home, and decides whose
//! doing it was from what they have to go on: someone who saw it, a bot
//! that already carries dents or a bell, paint on the splinters. With
//! nothing to go on they can be wrong, and one of the island's own bots or
//! the weather gets the blame. Blamed, the driver is asked to make it
//! right the next time the bot and the owner meet: pay for the boards and
//! hold them while the owner nails. Each board stays where it was held,
//! level or not, so the mend is the driver's handiwork for good. Refused
//! or forgotten, the owner boards it up alone and is slow to forgive.
use super::*;
use std::fmt::Write;

/// The gap, as the preview draws it and the owner measures it, in
/// centimetres.
pub const HOLE_WIDE: i16 = 180;
pub const HOLE_HIGH: i16 = 130;
/// One patching board, centimetres across its face.
pub const BOARD: i16 = 38;
/// Boards the owner brings to shut one hole.
pub const BOARDS: usize = 4;
/// What the boards cost, in tips, for a first offence.
const COST: u64 = 2;
/// How long a blamed driver has to turn up before the owner gives up.
const PATIENCE: Minute = 48 * 60;
/// How long a hole blamed on something else stands before it is boarded.
const ALONE: Minute = 20 * 60;
/// How long a household that was refused has nothing for the bot.
const SOUR: Minute = 4 * 1440;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blame {
    /// The driver's bot, which is the truth.
    Rover,
    /// One of the island's own bots (`town_bots`), which is not.
    TownBot(u8),
    /// The wind, which is not either.
    Wind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mend {
    /// Nothing settled yet.
    Open,
    /// The owner has named terms to the bot and waits for its answer.
    Asked,
    /// The bot agreed: the boards are bought and wait by the hole.
    Agreed,
    /// The bot swung its arm at the owner.
    Refused,
    /// Boarded up, with the bot holding the boards or without it.
    Patched { helped: bool },
}

/// A board nailed over the hole, as it was held: centimetres from the
/// middle of the hole, centimetres up from the foot of the wall to the
/// board's middle, and degrees off level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plank {
    pub along: i16,
    pub up: i16,
    pub tilt: i8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hole {
    pub id: u32,
    /// The home whose shed it is.
    pub home: Id,
    /// Which wall of the shed, and centimetres along it from its middle.
    pub wall: u8,
    pub along: i16,
    pub at: Minute,
    /// The event everything after hangs from.
    pub root: u64,
    /// Someone who watched it happen.
    pub saw: Option<Id>,
    /// Who of the household has taken it up, once someone has.
    pub owner: Option<Id>,
    pub found: Option<Minute>,
    pub blame: Option<Blame>,
    pub mend: Mend,
    /// When `mend` last changed.
    pub since: Minute,
    /// Tips still owed for the boards by a bot that had none.
    pub owed: u64,
    /// How many times this wall had been gone through before.
    #[serde(default)]
    pub again: u8,
    pub planks: Vec<Plank>,
}

impl Hole {
    /// Still a gap in the wall.
    pub fn open(&self) -> bool {
        !matches!(self.mend, Mend::Patched { .. })
    }

    /// Centimetres of the gap's height no board covers.
    pub fn daylight(&self) -> i16 {
        (0..HOLE_HIGH)
            .filter(|y| !self.planks.iter().any(|p| (p.up - BOARD / 2..p.up + BOARD / 2).contains(y)))
            .count() as i16
    }

    /// The worst board, degrees off level.
    pub fn crooked(&self) -> i16 {
        self.planks.iter().map(|p| i16::from(p.tilt).abs()).max().unwrap_or(0)
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

impl Sim {
    pub fn rover_holes(&self) -> &[Hole] {
        &self.s.rover_holes
    }

    /// Grown people who live in this home and are about.
    fn shed_household(&self, home: Id) -> impl Iterator<Item = Id> + '_ {
        self.active_residents()
            .filter(move |p| p.home == home && p.machine.is_none() && p.born_at.is_none())
            .map(|p| p.id)
    }

    fn shed_hole(&mut self, id: u32) -> Option<&mut Hole> {
        self.s.rover_holes.iter_mut().find(|h| h.id == id)
    }

    fn shed_say(&mut self, event: u64, who: Id, text: String) {
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who, text: text.clone() }];
        }
        let serial = self.s.rover_word.serial + 1;
        self.s.rover_word = RoverWord { serial, who, text, took: false };
    }

    fn shed_roll(&self, who: Id, salt: u64, n: usize) -> usize {
        (draw(self.s.seed, who * 211 + 7, self.s.clock.now + salt * 53) % n as u64) as usize
    }

    /// The bot went through a shed wall. `seen_by` is whoever the preview
    /// found looking. A wall that already has a gap keeps the one it has;
    /// a mended one is broken again.
    pub fn rover_breach(&mut self, home: Id, wall: u8, along: i16, seen_by: Option<Id>) -> bool {
        if home >= self.s.data.rooms.len() || wall > 3 {
            return false;
        }
        if self.s.rover_holes.iter().any(|h| h.home == home && h.wall == wall && h.open()) {
            return false;
        }
        let now = self.s.clock.now;
        let before = self.s.rover_holes.iter().find(|h| h.home == home && h.wall == wall).map(|h| h.again + 1);
        let again = before.is_some();
        self.s.rover_holes.retain(|h| !(h.home == home && h.wall == wall));
        let saw = seen_by.filter(|&w| {
            self.active_resident(w).is_some_and(|p| p.born_at.is_none()) && self.get(w).act != Sleep
        });
        let theirs = self.shed_household(home).min();
        let place = self.s.data.rooms[home].spoken();
        let whose = theirs.map_or_else(|| "an empty house’s".to_string(), |o| format!("{}’s", self.name(o)));
        let mut detail = if again {
            format!("The delivery bot went through the mended wall of {whose} shed at {place}, new boards and all.")
        } else {
            format!("The delivery bot went through the wall of {whose} shed at {place} and left a hole its own size.")
        };
        match saw {
            Some(w) => write!(detail, " {} saw it happen.", self.name(w)).unwrap(),
            None => detail.push_str(" Nobody saw it."),
        }
        let actor = saw.or(theirs).unwrap_or(0);
        let root = self.log(actor, "street", "bot went through a wall", None, detail, Payload::Bot, vec![]);
        let id = self.s.rover_holes.iter().map(|h| h.id).max().map_or(1, |n| n + 1);
        self.s.rover_holes.push(Hole {
            id,
            home,
            wall,
            along,
            at: now,
            root,
            saw,
            owner: None,
            found: None,
            blame: None,
            mend: Mend::Open,
            since: now,
            owed: 0,
            again: before.unwrap_or(0).min(9),
            planks: Vec::new(),
        });
        if let Some(w) = saw {
            let mine = self.s.data.people[w].home == home;
            let machine = self.s.data.people[w].machine.is_some();
            let text = if machine {
                ["That was a wall, small cousin. It is less of one now.", "I saw. So will they."][self.shed_roll(w, 1, 2)]
                    .to_string()
            } else if mine {
                [
                    "MY SHED! You went straight through my shed!",
                    "That’s my wall! That was my wall!",
                    "Oi! Come back here. Look at it. Look what you did!",
                ][self.shed_roll(w, 1, 3)]
                .to_string()
            } else {
                let o = theirs.map_or_else(|| "nobody".to_string(), |o| first(&self.name(o)).to_string());
                [
                    format!("Straight through it! {o} is going to hear about this."),
                    format!("Oh, you’ve done it now. That’s {o}’s shed."),
                    "Did you mean to do that? …You did not mean to do that.".to_string(),
                ][self.shed_roll(w, 1, 3)]
                .clone()
            };
            self.shed_say(root, w, text);
            if !machine {
                self.remember(w, root, "I watched the delivery bot go straight through a shed wall.".to_string());
            }
            if mine && !machine {
                self.shed_found(id, w);
            }
        }
        self.s.stats.changes += 1;
        true
    }

    /// Someone of the house has seen the hole. They decide whose doing it
    /// was from what they have to go on.
    fn shed_found(&mut self, id: u32, owner: Id) {
        let now = self.s.clock.now;
        let Some(h) = self.s.rover_holes.iter().find(|h| h.id == id).cloned() else { return };
        let name = self.name(owner);
        let me = first(&name).to_string();
        let marked = self.s.rover_dents > 0 || self.s.rover_bell.is_some() || !self.s.rover_knocks.is_empty();
        let before = h.again > 0
            || self.s.rover_holes.iter().any(|o| {
                o.id != id && o.home == h.home && o.blame == Some(Blame::Rover) && o.found.is_some()
            });
        let roll = self.shed_roll(owner, u64::from(id), 100);
        let blowing = self.weather().wind_kmh >= 30;
        let town = &self.s.data.rooms[h.home].town;
        let local_bot = self
            .s
            .town_bots
            .iter()
            .position(|b| &self.s.data.rooms[b.home].town == town)
            .or((!self.s.town_bots.is_empty()).then_some(0));
        let (blame, why, text) = match h.saw {
            Some(w) if w == owner => (
                Blame::Rover,
                format!("{me} had watched the delivery bot do it."),
                String::new(),
            ),
            Some(w) => {
                let teller = first(&self.name(w)).to_string();
                (
                    Blame::Rover,
                    format!("{teller} had seen the delivery bot do it and said so."),
                    format!("{teller} saw the whole thing. Blue cooler, cream lid. I know exactly who."),
                )
            }
            None if before => (
                Blame::Rover,
                format!("It was not the first hole that size in {me}’s wall."),
                "Again. The same height, the same width. I know that shape by now.".to_string(),
            ),
            None if marked => (
                Blame::Rover,
                "The delivery bot was going about dented, and the hole was the width of it.".to_string(),
                "A hole the width of a cooler, and a cooler going about with a dent in it. I can add.".to_string(),
            ),
            None if roll < 55 => (
                Blame::Rover,
                "There was blue paint on the splinters.".to_string(),
                "Blue paint on the splinters. There’s one blue thing on wheels on this island.".to_string(),
            ),
            None if roll < 85 || !blowing => match local_bot {
                Some(k) => {
                    let bot = self.s.town_bots[k].name.clone();
                    (
                        Blame::TownBot(k as u8),
                        format!("{me} put it down to {bot}, which had been nowhere near."),
                        format!("That’ll be {bot}. Never looks where it’s going. I’ll be having a word at that kitchen."),
                    )
                }
                None => (
                    Blame::Rover,
                    "Wheel marks ran up to the wall and out the other side.".to_string(),
                    "Wheel marks in, wheel marks out. Something small and in a hurry.".to_string(),
                ),
            },
            None => (
                Blame::Wind,
                format!("{me} put it down to the wind."),
                "That wind last night. Took half the wall with it. Nothing to be done.".to_string(),
            ),
        };
        let detail = if h.saw == Some(owner) {
            format!("{name} went round to look at what was left of the wall.")
        } else {
            format!("{name} found the hole in the shed wall. {why}")
        };
        let event = self.log(owner, "street", "found the hole in the shed", None, detail, Payload::Bot, vec![h.root]);
        if !text.is_empty()
            && let Some(e) = self.s.event_mut(event)
        {
            e.said = vec![Line { who: owner, text }];
        }
        let a = self.edit(owner);
        a.emotion = (a.emotion - 25).max(-1000);
        self.remember(
            owner,
            event,
            match blame {
                Blame::Rover => "The delivery bot put a hole in my shed.".to_string(),
                Blame::TownBot(k) => format!("{} put a hole in my shed.", self.s.town_bots[k as usize].name),
                Blame::Wind => "The wind took a piece out of my shed wall.".to_string(),
            },
        );
        if let Some(h) = self.shed_hole(id) {
            h.owner = Some(owner);
            h.found = Some(now);
            h.blame = Some(blame);
            h.since = now;
        }
        self.s.stats.changes += 1;
    }

    /// What the boards for this hole cost the bot.
    pub fn shed_cost(&self, id: u32) -> u64 {
        let Some(h) = self.s.rover_holes.iter().find(|h| h.id == id) else { return COST };
        let before = self
            .s
            .rover_holes
            .iter()
            .filter(|o| o.id != id && o.home == h.home && o.blame == Some(Blame::Rover))
            .count() as u64;
        (COST + before + u64::from(h.again)).min(4)
    }

    /// The bot and the owner have met. The owner names terms, or, having
    /// blamed something else, says so.
    pub fn rover_shed_meet(&mut self, id: u32) -> bool {
        let Some(h) = self.s.rover_holes.iter().find(|h| h.id == id).cloned() else { return false };
        let (Some(owner), Some(blame)) = (h.owner, h.blame) else { return false };
        if !h.open() || self.active_resident(owner).is_none() || self.get(owner).act == Sleep {
            return false;
        }
        let now = self.s.clock.now;
        let cost = self.shed_cost(id);
        let broke = self.s.rover_kit.tips < cost;
        let roll = self.shed_roll(owner, u64::from(id) + 3, 2);
        let (kind, text) = match (blame, h.mend) {
            (Blame::Rover, Mend::Open | Mend::Asked) => (
                "asked the bot to make it right",
                if broke {
                    [
                        format!("You. My shed. The boards are {cost} and you’ve not got it, have you? Then they come out of your next tips, and you hold every one while I nail. Yes?"),
                        format!("There you are. {cost} for boards. No? Then you owe me it, and you’ll hold them up for me. Well?"),
                    ][roll]
                    .clone()
                } else {
                    [
                        format!("You. My shed. {cost} for the boards, and you hold them while I nail. Well?"),
                        format!("There you are. That hole is yours. {cost} for boards and an hour of that arm. Yes or no?"),
                    ][roll]
                    .clone()
                },
            ),
            (Blame::Rover, Mend::Refused) => (
                "asked the bot to make it right",
                ["Changed your mind? The hole hasn’t.", "Back again. Is that a yes this time?"][roll].to_string(),
            ),
            (Blame::TownBot(k), Mend::Open | Mend::Asked) => {
                let bot = &self.s.town_bots[k as usize].name;
                (
                    "told the bot who did it",
                    format!("Not you, little one. It was {bot} went through my shed. …What? What’s that look?"),
                )
            }
            (Blame::Wind, Mend::Open | Mend::Asked) => (
                "told the bot who did it",
                "Mind the splinters, little one. The wind had my wall. …Why are you looking at it like that?".to_string(),
            ),
            _ => return false,
        };
        let detail = match blame {
            Blame::Rover => format!(
                "{} told the delivery bot what the hole in the shed would cost it: {cost} for boards, and holding them up.",
                self.name(owner)
            ),
            _ => format!("{} told the delivery bot about the hole in the shed, and who had made it.", self.name(owner)),
        };
        if h.mend == Mend::Asked {
            // Said once already: the same again, and nothing new to tell.
            let serial = self.s.rover_word.serial + 1;
            self.s.rover_word = RoverWord { serial, who: owner, text, took: false };
            return true;
        }
        let event = self.log(owner, "street", kind, None, detail, Payload::Bot, vec![h.root]);
        self.shed_say(event, owner, text);
        if let Some(h) = self.shed_hole(id) {
            h.mend = Mend::Asked;
            h.since = now;
        }
        true
    }

    /// The bot answered with its arm: a dip for yes, a swing for no. To an
    /// owner who blamed something else, a dip owns up.
    pub fn rover_shed_answer(&mut self, id: u32, yes: bool) -> bool {
        let Some(h) = self.s.rover_holes.iter().find(|h| h.id == id).cloned() else { return false };
        let (Some(owner), Some(blame)) = (h.owner, h.blame) else { return false };
        if h.mend != Mend::Asked || self.active_resident(owner).is_none() {
            return false;
        }
        let now = self.s.clock.now;
        let name = self.name(owner);
        let roll = self.shed_roll(owner, u64::from(id) + 5, 2);
        if blame != Blame::Rover {
            // They had it wrong. Owning up puts it right; a swing lets it lie.
            if !yes {
                if let Some(h) = self.shed_hole(id) {
                    h.mend = Mend::Open;
                    h.found = Some(now);
                    h.since = now;
                }
                return true;
            }
            let wronged = match blame {
                Blame::TownBot(k) => self.s.town_bots[k as usize].name.clone(),
                _ => "the wind".to_string(),
            };
            let detail = format!(
                "The delivery bot owned up to {name}: the hole in the shed was its doing, not {wronged}’s."
            );
            let event = self.log(owner, "street", "bot owned up", None, detail, Payload::Bot, vec![h.root]);
            let text = [
                format!("It was you? …And I’ve been blaming {wronged}. Well. You said so, and that’s more than most would."),
                format!("You? Not {wronged}? …Huh. Took some nerve to roll up and tell me. Right, then."),
            ][roll]
            .clone();
            self.shed_say(event, owner, text);
            self.remember(owner, event, "The delivery bot owned up to the hole in my shed when I had blamed something else.".to_string());
            let a = self.edit(owner);
            a.emotion = (a.emotion + 10).min(1000);
            if let Some(h) = self.shed_hole(id) {
                h.blame = Some(Blame::Rover);
                h.mend = Mend::Open;
                h.since = now;
            }
            return true;
        }
        if !yes {
            let detail = format!("The delivery bot swung its arm at {name} and would not make the hole in the shed right.");
            let event = self.log(owner, "street", "bot would not mend the wall", None, detail, Payload::Bot, vec![h.root]);
            let text = [
                "No? Then don’t come to my door for anything. Go on.",
                "Suit yourself. I’ll remember which bot it was.",
            ][roll]
            .to_string();
            self.shed_say(event, owner, text);
            self.remember(owner, event, "The delivery bot put a hole in my shed and would not help mend it.".to_string());
            let a = self.edit(owner);
            a.emotion = (a.emotion - 20).max(-1000);
            if let Some(h) = self.shed_hole(id) {
                h.mend = Mend::Refused;
                h.since = now;
            }
            return true;
        }
        let cost = self.shed_cost(id);
        let paid = cost.min(self.s.rover_kit.tips);
        self.s.rover_kit.tips -= paid;
        self.edit(owner).money += paid;
        let owed = cost - paid;
        let detail = if owed == 0 {
            format!("The delivery bot agreed to make the hole in {name}’s shed right, and paid {paid} for the boards.")
        } else {
            format!(
                "The delivery bot agreed to make the hole in {name}’s shed right. It had {paid} of the {cost} for boards; the rest comes out of its next tips."
            )
        };
        let event = self.log(owner, "street", "bot agreed to mend the wall", None, detail, Payload::Bot, vec![h.root]);
        let home_now = self.get(owner).room == h.home;
        let text = if home_now {
            ["Good. Boards are by the wall. Pick one up and hold it across the gap.", "Right. Fetch a board off the stack and hold it where it goes. I’ll do the nails."][roll]
        } else {
            ["Good. Come by the house when I’m home, and bring that arm.", "Right. I’ll have boards by the shed. Find me at home."][roll]
        };
        self.shed_say(event, owner, text.to_string());
        if let Some(h) = self.shed_hole(id) {
            h.mend = Mend::Agreed;
            h.owed = owed;
            h.since = now;
        }
        self.s.stats.changes += 1;
        true
    }

    /// The owner is out by the hole with a hammer, ready for a board.
    pub fn shed_mender(&self, i: Id) -> Option<&Hole> {
        self.s.rover_holes.iter().find(|h| {
            h.owner == Some(i) && h.mend == Mend::Agreed && self.get(i).room == h.home && self.get(i).act != Sleep
        })
    }

    /// The bot held a board across the gap and the owner nailed it where
    /// it was. The last board shuts the hole.
    pub fn rover_shed_board(&mut self, id: u32, plank: Plank) -> bool {
        let Some(h) = self.s.rover_holes.iter().find(|h| h.id == id).cloned() else { return false };
        let Some(owner) = h.owner else { return false };
        if h.planks.len() >= BOARDS || self.shed_mender(owner).is_none_or(|m| m.id != id) {
            return false;
        }
        let plank = Plank {
            along: plank.along.clamp(-HOLE_WIDE / 2, HOLE_WIDE / 2),
            up: plank.up.clamp(0, HOLE_HIGH + BOARD),
            tilt: plank.tilt.clamp(-35, 35),
        };
        let doubled = h.planks.iter().any(|p| (p.up - plank.up).abs() < BOARD / 2);
        let now = self.s.clock.now;
        let n = h.planks.len() + 1;
        if let Some(h) = self.shed_hole(id) {
            h.planks.push(plank);
            h.since = now;
        }
        let roll = self.shed_roll(owner, u64::from(id) * 7 + n as u64, 3);
        if n < BOARDS {
            let text = if plank.tilt.abs() > 12 {
                ["That’s nowhere near level. …It’s in now.", "Crooked. Leave it, it has character.", "Were you holding it or waving it? Nailed, anyway."][roll]
            } else if doubled {
                ["That’s on top of the last one. Fine. Double there.", "Same place twice? The gap’s lower down. Next."][roll % 2]
            } else {
                ["Hold it. …There. Next.", "Steady. …Good. Another.", "That’ll do. Keep them coming."][roll]
            };
            let serial = self.s.rover_word.serial + 1;
            self.s.rover_word = RoverWord { serial, who: owner, text: text.to_string(), took: false };
            return true;
        }
        let done = self.s.rover_holes.iter().find(|h| h.id == id).cloned().unwrap();
        let (gap, crooked) = (done.daylight(), done.crooked());
        let name = self.name(owner);
        let how = if gap >= 25 {
            format!("There is a hand’s width of daylight left in it ({gap} cm).")
        } else if crooked > 12 {
            "Not one board is level.".to_string()
        } else {
            "It is tighter than it was.".to_string()
        };
        let detail = format!(
            "The delivery bot held four boards across the hole in {name}’s shed while {} nailed them. {how}",
            first(&name)
        );
        let event = self.log(owner, "street", "mended the wall together", None, detail, Payload::Bot, vec![h.root]);
        let text = if gap >= 25 {
            ["I can see daylight through that. So can the hens. It’ll do.", "There’s a gap you could post a fish through. Still. It’s shut, near enough."][roll % 2]
        } else if crooked > 12 {
            ["Not one of them level. I’ll know whose work that is every time I pass it.", "Crooked as a dog’s hind leg. …I think I like it."][roll % 2]
        } else {
            ["Tighter than before you came through it. Don’t tell anyone I said so.", "Well. That’s a wall again. Mind it next time, little one."][roll % 2]
        };
        self.shed_say(event, owner, text.to_string());
        self.remember(
            owner,
            event,
            "The delivery bot went through my shed, then came back and held the boards while I nailed them.".to_string(),
        );
        let a = self.edit(owner);
        a.emotion = (a.emotion + 30).min(1000);
        if let Some(h) = self.shed_hole(id) {
            h.mend = Mend::Patched { helped: true };
        }
        self.s.stats.changes += 1;
        true
    }

    /// This person's household has nothing for the bot just now.
    pub fn rover_shunned(&self, who: Id) -> bool {
        let home = self.s.data.people[who].home;
        let now = self.s.clock.now;
        self.s.rover_holes.iter().any(|h| {
            h.home == home
                && h.blame == Some(Blame::Rover)
                && now < h.since + SOUR
                && matches!(h.mend, Mend::Refused | Mend::Patched { helped: false })
        })
    }

    /// Tips owed for boards are paid before the bot keeps any. Returns
    /// what is left of `amount` for the bot.
    pub(super) fn shed_debt(&mut self, amount: u64) -> u64 {
        let mut left = amount;
        for k in 0..self.s.rover_holes.len() {
            let h = &mut self.s.rover_holes[k];
            let pay = h.owed.min(left);
            if pay == 0 {
                continue;
            }
            h.owed -= pay;
            left -= pay;
            if let Some(owner) = h.owner {
                self.edit(owner).money += pay;
            }
        }
        left
    }

    /// The owner boards it up without the bot.
    fn shed_alone(&mut self, id: u32) {
        let Some(h) = self.s.rover_holes.iter().find(|h| h.id == id).cloned() else { return };
        let Some(owner) = h.owner else { return };
        let name = self.name(owner);
        let now = self.s.clock.now;
        let why = match (h.blame, h.mend) {
            (Some(Blame::Rover), Mend::Refused) => "The delivery bot had refused to help.",
            (Some(Blame::Rover), Mend::Agreed) => "The delivery bot had said it would come, and did not.",
            (Some(Blame::Rover), _) => "The delivery bot never came near.",
            (Some(Blame::TownBot(_)), _) => "The bot that got the blame had never been up that lane.",
            _ => "Nobody had told the wind.",
        };
        let detail = format!("{name} boarded up the hole in the shed alone, with a sheet of old roofing and what boards there were. {why}");
        let event = self.log(owner, "street", "mended the wall alone", None, detail, Payload::Bot, vec![h.root]);
        if h.blame == Some(Blame::Rover) {
            self.remember(owner, event, "I boarded up the hole the delivery bot left in my shed by myself.".to_string());
        }
        if let Some(h) = self.shed_hole(id) {
            h.mend = Mend::Patched { helped: false };
            h.since = now;
            h.owed = 0;
        }
        self.s.stats.changes += 1;
    }

    /// Holes get found by whoever comes home to them, and boarded up by
    /// owners who have waited long enough.
    pub(super) fn update_rover_sheds(&mut self) {
        if self.s.rover_holes.iter().all(|h| !h.open()) {
            return;
        }
        let now = self.s.clock.now;
        let day = self.daylight();
        let minute = (now % 1440) as u32;
        let lit = match (day.sunrise, day.sunset) {
            (Some(rise), Some(set)) => (rise..set).contains(&minute),
            _ => (480..1200).contains(&minute),
        };
        for k in 0..self.s.rover_holes.len() {
            let h = self.s.rover_holes[k].clone();
            if !h.open() {
                continue;
            }
            let Some(owner) = h.owner.filter(|&o| self.active_resident(o).is_some()) else {
                // Whoever of the house is next home and up finds it.
                let home = self.shed_household(h.home).find(|&i| {
                    let a = self.get(i);
                    a.room == h.home && a.act != Sleep
                });
                if let Some(i) = home.filter(|_| now > h.at + 5) {
                    self.shed_found(h.id, i);
                }
                continue;
            };
            let at_home = self.get(owner).room == h.home && self.get(owner).act != Sleep;
            let waited = now.saturating_sub(h.since);
            let fed_up = match (h.blame, h.mend) {
                (Some(Blame::Rover), Mend::Refused) => waited >= ALONE,
                (Some(Blame::Rover), _) => waited >= PATIENCE,
                _ => waited >= ALONE,
            };
            if fed_up && at_home && lit {
                self.shed_alone(h.id);
            }
        }
    }

    pub(crate) fn validate_rover_sheds(s: &State) -> Result<(), String> {
        let (people, rooms) = (s.data.people.len(), s.data.rooms.len());
        let bad = s.rover_holes.iter().any(|h| {
            h.home >= rooms
                || h.wall > 3
                || h.at > s.clock.now
                || h.saw.is_some_and(|w| w >= people)
                || h.owner.is_some_and(|w| w >= people)
                || h.planks.len() > BOARDS
                || matches!(h.blame, Some(Blame::TownBot(k)) if usize::from(k) >= s.town_bots.len())
        });
        if bad { Err("invalid shed hole".into()) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A home somebody grown lives in, and that somebody.
    fn lived_in(sim: &Sim) -> (Id, Id) {
        let p = sim
            .active_residents()
            .find(|p| p.machine.is_none() && p.born_at.is_none() && sim.s.data.rooms[p.home].building != "outside")
            .unwrap();
        (p.home, p.id)
    }

    fn bring_home(sim: &mut Sim, who: Id, home: Id) {
        let a = sim.edit(who);
        a.room = home;
        a.act = Rest;
    }

    #[test]
    fn a_hole_stays_until_the_bot_holds_the_boards() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let (home, owner) = lived_in(&sim);
        bring_home(&mut sim, owner, home);
        sim.s.rover_kit.tips = 5;
        assert!(sim.rover_breach(home, 1, 30, Some(owner)));
        assert!(!sim.rover_breach(home, 1, -40, None), "one gap to a wall");
        let id = sim.s.rover_holes[0].id;
        assert_eq!(sim.s.rover_holes[0].blame, Some(Blame::Rover));
        assert!(sim.rover_shed_meet(id));
        assert!(sim.rover_shed_answer(id, true));
        assert_eq!(sim.s.rover_kit.tips, 3);
        assert!(sim.shed_mender(owner).is_some());
        for k in 0..BOARDS as i16 {
            assert!(sim.s.rover_holes[0].open());
            assert!(sim.rover_shed_board(id, Plank { along: 0, up: 18 + k * 34, tilt: 2 }));
        }
        let h = &sim.s.rover_holes[0];
        assert_eq!(h.mend, Mend::Patched { helped: true });
        assert!(h.daylight() < 8, "{}", h.daylight());
        assert!(!sim.rover_shunned(owner));
        assert!(sim.s.events.iter().any(|e| e.kind == "mended the wall together"));
        // Through the mend again: the boards go and the price goes up.
        assert!(sim.rover_breach(home, 1, 0, Some(owner)));
        assert_eq!(sim.s.rover_holes.len(), 1);
        assert!(sim.s.rover_holes[0].planks.is_empty());
        assert_eq!(sim.shed_cost(sim.s.rover_holes[0].id), 3);
        // The Chronicle has it as one story, told to the end.
        let mut stories = crate::stories::Stories::default();
        for e in sim.s.events.iter() {
            stories.observe(e);
        }
        let heads: Vec<_> = stories.told(&sim, None, 20).into_iter().map(|t| (t.category, t.headline, t.story)).collect();
        let mend = heads.iter().find(|(c, h, _)| *c == "The bots" && h.contains("held the boards"));
        let (_, _, story) = mend.unwrap_or_else(|| panic!("{heads:?}"));
        assert!(story.contains("left a hole its own size") && story.contains("said, “"), "{story}");
        println!("{story}");
    }

    #[test]
    fn a_refusal_is_boarded_up_alone_and_remembered() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let (home, owner) = lived_in(&sim);
        bring_home(&mut sim, owner, home);
        assert!(sim.rover_breach(home, 0, 0, Some(owner)));
        let id = sim.s.rover_holes[0].id;
        assert!(sim.rover_shed_meet(id));
        assert!(sim.rover_shed_answer(id, false));
        assert!(sim.rover_shunned(owner));
        assert_eq!(sim.rover_tip(owner, 2, Thanks::Shelf), 0);
        for _ in 0..3 * 144 {
            let now = sim.s.clock.now;
            sim.advance(now + 10);
            if !sim.s.rover_holes[0].open() {
                break;
            }
        }
        assert_eq!(sim.s.rover_holes[0].mend, Mend::Patched { helped: false });
    }

    #[test]
    fn an_unseen_hole_is_found_by_whoever_comes_home_and_a_broke_bot_owes() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let (home, _) = lived_in(&sim);
        sim.s.rover_dents = 1;
        assert!(sim.rover_breach(home, 2, 0, None));
        for _ in 0..2 * 144 {
            let now = sim.s.clock.now;
            sim.advance(now + 10);
            if sim.s.rover_holes[0].found.is_some() {
                break;
            }
        }
        let h = sim.s.rover_holes[0].clone();
        let owner = h.owner.expect("someone came home");
        assert_eq!(h.blame, Some(Blame::Rover));
        bring_home(&mut sim, owner, home);
        sim.s.rover_kit.tips = 0;
        assert!(sim.rover_shed_meet(h.id));
        assert!(sim.rover_shed_answer(h.id, true));
        assert_eq!(sim.s.rover_holes[0].owed, 2);
        assert_eq!(sim.shed_debt(3), 1);
        assert_eq!(sim.s.rover_holes[0].owed, 0);
    }
}
