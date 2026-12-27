//! Pointing something out.
//!
//! The island gets into small trouble all day and mostly gets itself out
//! of it: a kitchen's bot sticks on a step until somebody near enough
//! notices, a rope laid out on the green waits for a second pair of hands.
//! Whether anybody comes is a matter of who happens to be passing.
//!
//! The visitor cannot push a bot or hold a rope from where they are. What
//! they can do is see the trouble and draw one particular person's eye to
//! it. Which person is the whole of the choice: someone close who has
//! pushed that bot out three times already, or someone further off who
//! has not; the friend of whoever is waiting by the rope, or the one who
//! fell out with them last week. The one asked answers for themselves,
//! out loud, from who they are and how their day is going. They may come.
//! They may not, and say why. They may shout for somebody else instead.
//!
//! Nothing new is made to happen to anybody. A trouble is read off what
//! the island is already doing (`troubles`), and someone who comes does
//! exactly what a passer-by would have done: the bot is pushed free by
//! the same hands and words (`town_bots.rs`, `bot_shift.rs`), the rope's
//! other end is taken up by an ordinary walk to the green (`tug.rs`).
//! Left alone, every trouble ends as it always did.
//!
//! What must stay true:
//! - Only someone awake, near and free to put down what they are doing
//!   can be asked, and nobody is asked twice about the same thing.
//! - A refusal costs nothing but the asking: the next person asked the
//!   same day is a little shorter with whoever keeps putting ideas in
//!   people's heads.
use super::*;
use crate::dialogue::Line;
use crate::town_bots::{BotErrand, town_bot_pose};

/// How many askings the island remembers.
const KEPT: usize = 32;
/// How long a trouble goes on before it is anybody else's business.
const A_WHILE: Minute = 3;
/// How far off someone can be and still have a stuck bot pointed out.
const CALL: f64 = 130.;
/// The longest walk to the green anyone is asked to make for a rope.
const STROLL: Minute = 12;
/// How many people are offered for one trouble.
const OFFERED: usize = 4;

/// The kind of fix somebody is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fix {
    /// A rope on the green and nobody on the other end.
    Rope,
    /// One of the island's own bots, stuck with nobody coming.
    Bot(u8),
    /// The visitor's own bot, stuck while out working alone.
    Own,
}

/// Something going wrong for somebody right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub fix: Fix,
    /// Whose trouble it is: who laid the rope out, who the plate is for.
    pub who: Option<Id>,
    pub at: [f64; 3],
    pub since: Minute,
    /// "Hal is waiting by a rope on the green"
    pub title: String,
    /// What it is costing, in a sentence that is true this minute.
    pub hint: String,
}

/// Someone who could have it pointed out to them.
#[derive(Clone, Debug, PartialEq)]
pub struct Near {
    pub who: Id,
    pub metres: u32,
    /// The one thing worth knowing about them and this trouble.
    pub hint: String,
}

/// What the one asked did about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Comes,
    Refuses,
    /// Would not go, and called somebody else who did.
    Sends(Id),
}

/// One asking and what came of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub serial: u32,
    pub at: Minute,
    pub fix: Fix,
    /// When the trouble began: one trouble, however many are asked.
    pub since: Minute,
    pub troubled: Option<Id>,
    pub whom: Id,
    pub answer: Answer,
    pub event: u64,
    /// What was said, in order.
    pub said: Vec<Line>,
    /// The event in which it came right, once it has.
    #[serde(default)]
    pub done: Option<u64>,
    /// Still waiting to see whether whoever set off gets there.
    #[serde(default)]
    pub open: bool,
}

impl Asked {
    /// Whoever set off for it, if anyone did.
    pub fn comer(&self) -> Option<Id> {
        match self.answer {
            Answer::Comes => Some(self.whom),
            Answer::Sends(other) => Some(other),
            Answer::Refuses => None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Pointing {
    #[serde(default)]
    pub asked: VecDeque<Asked>,
    #[serde(default)]
    count: u32,
}

impl Pointing {
    pub fn is_empty(&self) -> bool {
        self.asked.is_empty() && self.count == 0
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn metres(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Sim {
    /// Every asking the island still remembers, oldest first.
    pub fn pointed(&self) -> &VecDeque<Asked> {
        &self.s.pointing.asked
    }

    /// Whether this resident has been asked to the rope and is on the way.
    pub(super) fn called_to_rope(&self, i: Id) -> bool {
        self.s.pointing.asked.iter().any(|a| a.open && a.fix == Fix::Rope && a.comer() == Some(i))
    }

    /// What is going wrong on the island this minute that one more person
    /// could put right, longest-standing first.
    pub fn troubles(&self) -> Vec<Trouble> {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let mut all = vec![];
        if let Some(g) = self.tug().filter(|g| {
            g.phase == tug::TugPhase::Gathering && (g.pull.count(0) == 0 || g.pull.count(1) == 0) && g.deadline > now + 2
        }) && let Some(who) = g.pullers.into_iter().flatten().next()
        {
            let waited = now - g.phase_start;
            all.push(Trouble {
                fix: Fix::Rope,
                who: Some(who),
                at: self.position(who).xyz,
                since: g.phase_start,
                title: format!("{} is waiting by a rope on the green", first(&d.people[who].name)),
                hint: format!(
                    "Nobody has taken the other end in {waited} minutes. {} will coil it up at {:02}:{:02}.",
                    first(&d.people[who].name),
                    g.deadline % 1440 / 60,
                    g.deadline % 60
                ),
            });
        }
        for (k, bot) in self.s.town_bots.iter().enumerate() {
            let Some(trip) = &bot.trip else { continue };
            let Some(snag) = trip.stuck(now).filter(|s| s.helper.is_none()) else { continue };
            let at = town_bot_pose(d, bot, now as f64).xyz;
            let place = trip.hop_at(snag.at).map_or_else(|| d.rooms[trip.to].spoken(), |h| d.rooms[h.to].spoken());
            let waited = now - snag.at;
            let (who, hint) = match (trip.errand, bot.plate) {
                (BotErrand::Deliver { to }, Some(meal)) => (
                    Some(to),
                    format!(
                        "{}’s {} for {} has been going cold under its lid for {waited} minutes.",
                        first(&d.people[meal.cook].name),
                        crate::kitchen::dish_name(d, meal.dish),
                        first(&d.people[to].name)
                    ),
                ),
                _ => (None, format!("It has sat there {waited} minutes with its wheels turning.")),
            };
            all.push(Trouble { fix: Fix::Bot(k as u8), who, at, since: snag.at, title: format!("{} is stuck by {place}", bot.name), hint });
        }
        if let Some(s) = self.s.rover_shift.as_ref().filter(|s| s.working())
            && let Some(trip) = &s.trip
            && let Some(snag) = trip.stuck(now).filter(|g| g.helper.is_none())
        {
            let at = crate::bot_shift::shift_pose(d, s, now as f64).xyz;
            let place = trip.hop_at(snag.at).map_or_else(|| d.rooms[trip.to].spoken(), |h| d.rooms[h.to].spoken());
            let waited = now - snag.at;
            all.push(Trouble {
                fix: Fix::Own,
                who: None,
                at,
                since: snag.at,
                title: format!("Your bot is stuck by {place}"),
                hint: format!("It has been there {waited} minutes and nobody has noticed."),
            });
        }
        all.retain(|t| now >= t.since + A_WHILE);
        all.sort_by_key(|t| t.since);
        all
    }

    fn trouble(&self, fix: Fix) -> Option<Trouble> {
        self.troubles().into_iter().find(|t| t.fix == fix)
    }

    /// Whether `j` has already been asked about this very trouble.
    fn asked_already(&self, t: &Trouble, j: Id) -> bool {
        self.s.pointing.asked.iter().any(|a| a.fix == t.fix && a.since == t.since && (a.whom == j || a.comer() == Some(j)))
    }

    fn could_be_asked(&self, t: &Trouble, j: Id) -> Option<f64> {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let p = self.active_resident(j)?;
        let a = self.get(j);
        if Some(j) == t.who
            || p.born_at.is_some()
            || p.age < 9
            || a.partner.is_some()
            || a.whisper.is_some()
            || self.shared_ride(j).is_some()
            || self.asked_already(t, j)
        {
            return None;
        }
        match t.fix {
            Fix::Rope => {
                let g = self.tug()?;
                if p.machine.is_some()
                    || !self.can_interrupt_routine(j)
                    || d.district(a.room) != d.district(g.room)
                    || a.room == g.room && self.on_rope(j)
                {
                    return None;
                }
                let walk = self.walk_estimate(j, a.room, g.room)?;
                (walk <= STROLL && now + walk + 1 < g.deadline).then(|| metres(self.position(j).xyz, t.at).max(walk as f64))
            }
            Fix::Bot(_) | Fix::Own => {
                // As for anyone who might have noticed by themselves, only
                // further off: out of doors, on foot or at something that
                // can be put down.
                let out = a.act == Travel || d.rooms[a.room].outdoor;
                if !out || !matches!(a.act, Travel | Rest | Personal | Work | Wait) || a.act != Travel && a.end <= now + town_bots::PUSH {
                    return None;
                }
                let at = self.position(j).xyz;
                let gap = metres(at, t.at);
                (gap < CALL && (at[2] - t.at[2]).abs() < 8.).then_some(gap)
            }
        }
    }

    /// The nearest few who could have this pointed out to them, with the
    /// one thing about each that bears on whether they will go.
    pub fn within_call(&self, fix: Fix) -> Vec<Near> {
        let Some(t) = self.trouble(fix) else { return vec![] };
        let mut near: Vec<(f64, Id)> =
            self.active_residents().map(|p| p.id).filter_map(|j| Some((self.could_be_asked(&t, j)?, j))).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        near.truncate(OFFERED);
        near.into_iter()
            .map(|(gap, j)| Near { who: j, metres: gap.round() as u32, hint: self.bears_on(&t, j) })
            .collect()
    }

    /// What is known about `j` that bears on this trouble.
    fn bears_on(&self, t: &Trouble, j: Id) -> String {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let (p, a) = (&d.people[j], self.get(j));
        let bond = t.who.and_then(|w| a.bonds.get(&w).map(|b| (w, b)));
        let them = t.who.map(|w| first(&d.people[w].name).to_string()).unwrap_or_default();
        if a.ill_until > now {
            return "Has a cold.".into();
        }
        if let Some((_, b)) = bond
            && (b.feud.is_some() || b.rift.is_some())
        {
            return format!("Has fallen out with {them}.");
        }
        match t.fix {
            Fix::Rope if p.dislikes == tug::OFFER => return "Cannot stand tug of war.".into(),
            Fix::Rope if p.likes == tug::OFFER => return "Loves a tug of war.".into(),
            Fix::Bot(k) => {
                let bot = &self.s.town_bots[k as usize];
                if bot.plate.is_some_and(|m| m.cook == j) {
                    return "Cooked what is under the lid.".into();
                }
                match bot.friends.iter().find(|f| f.who == j).map_or(0, |f| f.pushed) {
                    0 => {}
                    1 => return format!("Has pushed {} out once before.", bot.name),
                    n => return format!("Has pushed {} out {n} times already.", bot.name),
                }
            }
            Fix::Own => {
                if self.rover_shunned(j) {
                    return "Has not forgiven your bot.".into();
                }
                if self.s.rover_meals.iter().any(|r| r.who == j) || self.s.rover_favors.iter().any(|r| r.who == j) {
                    return "Your bot has done them a good turn.".into();
                }
            }
            _ => {}
        }
        if let Some((w, b)) = bond {
            if p.friend == w || b.friends.is_some() {
                return format!("A friend of {them}.");
            }
            if b.rivalry >= 8 {
                return format!("No friend of {them}.");
            }
        }
        if a.fatigue >= 850 {
            return "Worn out.".into();
        }
        if a.hunger >= 300 {
            return "Has not eaten.".into();
        }
        if self.on_shift(j) && a.act == Work {
            return "In the middle of a shift.".into();
        }
        if p.is_child() {
            return "A child, with nothing better to do.".into();
        }
        if p.machine.is_some() {
            return "An Icon. Bots are small cousins.".into();
        }
        // Nothing between them and this: only what sort they are.
        let sort = match p.community {
            75.. => "Never walks past anything",
            ..35 => "Keeps to their own business",
            _ if a.mood <= -20 => "Out of temper today",
            _ if a.mood >= 25 => "In a good mood",
            _ => "",
        };
        let doing = match a.act {
            Travel => format!("on the way to {}", d.rooms[a.target].spoken()),
            Work => "at work".to_string(),
            _ => "at a loose end".to_string(),
        };
        if sort.is_empty() {
            let mut doing = doing;
            doing[..1].make_ascii_uppercase();
            format!("{doing}.")
        } else {
            format!("{sort}; {doing}.")
        }
    }

    /// How likely `j` is to go, in a hundred, and what most holds them back.
    fn willing(&self, t: &Trouble, j: Id) -> (i32, Option<&'static str>) {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let (p, a) = (&d.people[j], self.get(j));
        let mut bonus = 0;
        let mut score = 58 + p.community / 4 + a.mood / 4;
        let mut worst: (i32, Option<&'static str>) = (0, None);
        let mut against = |cost: i32, why: &'static str| {
            score -= cost;
            if cost > worst.0 {
                worst = (cost, Some(why));
            }
        };
        if let Some(b) = t.who.and_then(|w| a.bonds.get(&w)) {
            bonus += b.trust / 2;
            if b.feud.is_some() || b.rift.is_some() {
                against(60, "quarrel");
            } else if b.rivalry >= 8 {
                against(b.rivalry * 2, "rival");
            }
        }
        if t.who.is_some_and(|w| p.friend == w) {
            bonus += 15;
        }
        if a.ill_until > now {
            against(50, "ill");
        }
        if a.hunger >= 300 {
            against(25, "hungry");
        }
        if a.fatigue >= 850 {
            against(30, "tired");
        }
        if self.on_shift(j) && a.act == Work {
            against((p.duty / 5).clamp(5, 20), "work");
        }
        match t.fix {
            Fix::Rope => {
                if p.dislikes == tug::OFFER {
                    against(55, "ropes");
                } else if p.likes == tug::OFFER {
                    bonus += 25;
                }
                if a.act == Travel {
                    against(15, "busy");
                }
            }
            Fix::Bot(k) => {
                if self.s.town_bots[k as usize].plate.is_some_and(|m| m.cook == j) {
                    // Their own cooking going cold.
                    bonus += 35;
                } else if p.is_child() || p.machine.is_some() {
                    bonus += 30;
                } else if self.s.town_bots[k as usize].friends.iter().any(|f| f.who == j && f.pushed >= 2) {
                    against(22, "again");
                }
            }
            Fix::Own => {
                if self.rover_shunned(j) {
                    against(60, "grudge");
                } else if self.s.rover_meals.iter().any(|r| r.who == j) || self.s.rover_favors.iter().any(|r| r.who == j) {
                    bonus += 25;
                } else if p.is_child() {
                    bonus += 30;
                }
            }
        }
        // Whoever keeps having ideas put in their head gets short with it.
        let lately = self.s.pointing.asked.iter().filter(|x| x.whom == j && now < x.at + 1440).count() as i32;
        if lately > 0 {
            against(lately * 18, "nagged");
        }
        ((score + bonus).clamp(6, 96), worst.1)
    }

    /// Draw `whom`'s eye to the trouble. `Err` says why it cannot be done
    /// at all; otherwise the answer is theirs.
    pub fn point_out(&mut self, fix: Fix, whom: Id) -> Result<Answer, String> {
        let now = self.s.clock.now;
        let Some(t) = self.trouble(fix) else { return Err("That has sorted itself out.".into()) };
        if self.could_be_asked(&t, whom).is_none() {
            return Err(format!("{} cannot be asked just now.", first(&self.name(whom))));
        }
        let (chance, against) = self.willing(&t, whom);
        let roll = (draw(self.s.seed, whom * 53 + 11, now + t.since) % 100) as i32;
        let d = &self.s.data;
        let me = d.people[whom].name.clone();
        let them = t.who.map(|w| first(&d.people[w].name).to_string());
        let thing = match fix {
            Fix::Rope => "the rope".to_string(),
            Fix::Bot(k) => self.s.town_bots[k as usize].name.clone(),
            Fix::Own => "the visiting bot".to_string(),
        };
        let pick = (draw(self.s.seed, whom * 59 + 3, now) % 3) as usize;
        let mut said: Vec<Line> = vec![];
        let mut answer = if roll < chance { Answer::Comes } else { Answer::Refuses };
        if answer == Answer::Refuses {
            // Someone who will not go may know who would: a friend in
            // earshot of them who is also in reach of the trouble.
            let here = self.position(whom).xyz;
            let a = self.get(whom);
            let other = self
                .within_call(fix)
                .into_iter()
                .map(|n| n.who)
                .filter(|&j| j != whom && metres(self.position(j).xyz, here) < 40.)
                .filter(|&j| {
                    d.people[whom].friend == j
                        || d.people[whom].home == d.people[j].home
                        || a.bonds.get(&j).is_some_and(|b| b.trust >= 4 && b.feud.is_none())
                })
                .find(|&j| self.willing(&t, j).0 >= 55);
            if let Some(j) = other.filter(|_| !matches!(against, Some("quarrel" | "grudge" | "nagged"))) {
                answer = Answer::Sends(j);
            }
        }
        let reason: String = match against {
            Some("quarrel") => format!("{} can wait.", them.clone().unwrap_or_else(|| "They".into())),
            Some("rival") => format!("Let {} find somebody who likes them.", them.clone().unwrap_or_else(|| "them".into())),
            Some("ill") => ["With this cold? No.", "I can hardly stand up myself.", "Not today. My head’s full of wool."][pick].into(),
            Some("hungry") => ["After I’ve eaten.", "Not on an empty stomach.", "Supper first. Then the world."][pick].into(),
            Some("tired") => ["I’ve nothing left in my legs.", "Tomorrow. I’m done for today.", "Somebody younger can."][pick].into(),
            Some("work") if !d.people[whom].task.is_empty() => format!("Who’s going to {} if I go?", d.people[whom].task),
            Some("work") => "I’ve this to finish.".into(),
            Some("ropes") => ["A rope? Me? No.", "I’ve seen how that ends. In the mud.", "Not for anything."][pick].into(),
            Some("again") => [
                format!("{thing} again? Not this time. Let it think about what it’s done."),
                format!("I pushed {thing} out last time. And the time before."),
                format!("Somebody else’s turn with {thing}."),
            ][pick]
                .clone(),
            Some("grudge") => "That thing? After what it did? Let it sit.".into(),
            Some("nagged") => ["What now? I’ve only the two paws.", "Why is it always me that notices things today?", "No. Whatever it is, no."][pick].into(),
            Some("busy") => "I’m expected somewhere.".into(),
            _ => match fix {
                Fix::Rope => ["Not tonight.", "I’d only lose.", "Somebody will come."][pick].into(),
                _ => ["Somebody will see to it.", "It’ll sort itself out. It always does.", "Not my bot."][pick].into(),
            },
        };
        let indoors = self.get(whom).act != Travel && !d.rooms[self.get(whom).room].outdoor;
        let detail = match (answer, fix) {
            (Answer::Comes, Fix::Rope) if indoors => format!(
                "{me} looked up as if someone had spoken, thought of {} alone by the rope on the green, and went out.",
                them.as_deref().unwrap_or("somebody")
            ),
            (Answer::Comes, Fix::Rope) => format!(
                "{me} looked up, saw {} standing alone by the rope on the green, and went over.",
                them.as_deref().unwrap_or("somebody")
            ),
            (Answer::Comes, _) => format!("{me} looked round as if someone had tapped a shoulder, and saw {thing} stuck."),
            (Answer::Refuses, Fix::Rope) if indoors => format!(
                "{me} thought of {} out on the green with a rope and nobody on the other end, and stayed in.",
                them.as_deref().unwrap_or("somebody")
            ),
            (Answer::Refuses, Fix::Rope) => format!(
                "{me} looked over at {} waiting by the rope on the green, and stayed put.",
                them.as_deref().unwrap_or("somebody")
            ),
            (Answer::Refuses, _) => format!("{me} looked over at {thing}, stuck, and left it where it was."),
            (Answer::Sends(j), Fix::Rope) => format!(
                "{me} looked over at {} waiting by the rope, would not go, and called {} instead.",
                them.as_deref().unwrap_or("somebody"),
                d.people[j].name
            ),
            (Answer::Sends(j), _) => format!("{me} looked over at {thing}, stuck, would not go, and called {} instead.", d.people[j].name),
        };
        match answer {
            Answer::Comes if fix == Fix::Rope => said.push(Line {
                who: whom,
                text: match them.as_deref() {
                    Some(them) if d.people[whom].likes == tug::OFFER => format!("Is that {them} with a rope? Hold on. Hold on!"),
                    Some(them) => [
                        format!("{them}’s out there on their own. Oh, go on then."),
                        format!("Nobody’s taken {them}’s rope? I’ll regret this."),
                        format!("Look at {them} stood there. Somebody has to."),
                    ][pick]
                        .clone(),
                    None => "Somebody has to.".into(),
                },
            }),
            // What they say over the bot is said when they get to it
            // (`bot_found`); this is the moment of seeing it.
            Answer::Comes => said.push(Line {
                who: whom,
                text: match fix {
                    Fix::Bot(k) if self.s.town_bots[k as usize].plate.is_some_and(|m| m.cook == whom) => {
                        [format!("That’s mine going cold in there! {thing}!"), format!("My cooking, sat in the road. Hold on, {thing}."), "Oh, you are not letting that go cold.".to_string()]
                            [pick]
                            .clone()
                    }
                    Fix::Own => ["That’s the visitor’s bot. Nobody with it? Hang on.", "Look at it, all on its own. I’m coming.", "Somebody’s left their bot out. Right."][pick].to_string(),
                    _ if d.people[whom].is_child() => format!("{thing}’s stuck! I’ll get it!"),
                    _ => [format!("Is that {thing}? Hang on."), format!("Oh, look at it. All right, {thing}, I’m coming."), format!("{thing}. Stay there. Well. You will.")][pick].clone(),
                },
            }),
            Answer::Refuses => said.push(Line { who: whom, text: reason.clone() }),
            Answer::Sends(j) => {
                let you = first(&d.people[j].name).to_string();
                said.push(Line {
                    who: whom,
                    text: match fix {
                        Fix::Rope => format!("{reason} {you}! {} wants somebody on the other end!", them.as_deref().unwrap_or("Somebody")),
                        _ => format!("{reason} {you}! {thing}’s stuck again!"),
                    },
                });
                said.push(Line {
                    who: j,
                    text: match fix {
                        Fix::Rope => ["Me? ...All right. All right!", "Why me? Fine.", "You’re coming to watch, then."][pick].into(),
                        _ => ["I’m going, I’m going.", "Why is it never you?", "Fine. Hold this."][pick].into(),
                    },
                });
            }
        }
        let kind = match answer {
            Answer::Comes => "pointed out",
            Answer::Refuses => "let it be",
            Answer::Sends(_) => "sent another",
        };
        let peer = match answer {
            Answer::Sends(j) => Some(j),
            _ => t.who,
        };
        let event = self.log(whom, "spirit", kind, peer, detail, Payload::Whisper, vec![]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said.clone();
        }
        self.s.pointing.count += 1;
        let serial = self.s.pointing.count;
        let mut asked = Asked {
            serial,
            at: now,
            fix,
            since: t.since,
            troubled: t.who,
            whom,
            answer,
            event,
            said,
            done: None,
            open: false,
        };
        if let Some(comer) = asked.comer() {
            match fix {
                Fix::Rope => {
                    asked.open = true;
                    self.s.pointing.asked.push_back(asked.clone());
                    self.send_to_rope(comer);
                }
                Fix::Bot(k) => {
                    self.bot_found(k as usize, comer);
                    asked.done = self.unseen_hand(comer, "pushed the bot free");
                    self.s.pointing.asked.push_back(asked);
                }
                Fix::Own => {
                    self.shift_found(comer);
                    asked.done = self.unseen_hand(comer, "pushed the bot free");
                    self.s.pointing.asked.push_back(asked);
                }
            }
        } else {
            self.remember(whom, event, format!("I saw {thing} wanted somebody and left it to somebody else."));
            self.s.pointing.asked.push_back(asked);
        }
        while self.s.pointing.asked.len() > KEPT {
            self.s.pointing.asked.pop_front();
        }
        Ok(answer)
    }

    /// The rescue that has just been written came of an asking: say so.
    fn unseen_hand(&mut self, by: Id, kind: &str) -> Option<u64> {
        let now = self.s.clock.now;
        let e = self.s.events.iter_mut().rev().take(6).find(|e| e.time == now && e.actor == by && e.kind == kind)?;
        e.detail.push_str(" Somebody unseen had pointed it out.");
        Some(e.id)
    }

    /// Put down what they are at and walk to the green.
    fn send_to_rope(&mut self, i: Id) {
        let now = self.s.clock.now;
        let Some(g) = self.tug() else { return };
        let last = self.get(i).last_chat;
        self.account_for_interrupted_chat(i, now);
        self.edit(i).last_chat = last;
        let plan = Plan {
            visit: None,
            packed: None,
            act: Personal,
            to: g.room,
            peer: None,
            score: 900,
            errand: None,
            chore: None,
            why: Some(Reason { provider: tug::OFFER.into(), need: Need::Play, base: 900, ..Reason::default() }),
        };
        self.run_plan(i, plan);
        self.sync_things();
    }

    /// Each trouble the visitor pointed out, told whole: everyone who was
    /// asked, what each said, and how it came out.
    pub fn pointing_told(&self, needle: &str) -> Vec<crate::stories::Told> {
        let d = &self.s.data;
        let asked = &self.s.pointing.asked;
        let mut rows = vec![];
        for (k, head) in asked.iter().enumerate() {
            // One account for one trouble, at the first asking about it.
            if asked.iter().take(k).any(|a| a.fix == head.fix && a.since == head.since) {
                continue;
            }
            let all: Vec<&Asked> = asked.iter().filter(|a| a.fix == head.fix && a.since == head.since).collect();
            if all.iter().any(|a| a.open) {
                continue;
            }
            let name = |i: Id| first(&d.people[i].name).to_string();
            let thing = match head.fix {
                Fix::Rope => format!("{}’s rope", head.troubled.map_or_else(|| "the".to_string(), name)),
                Fix::Bot(k) => self.s.town_bots.get(k as usize).map_or_else(|| "the bot".to_string(), |b| b.name.clone()),
                Fix::Own => "the visiting bot".to_string(),
            };
            let mut cited = vec![];
            let mut story = String::new();
            let mut people: Vec<Id> = head.troubled.into_iter().collect();
            let mut rooms = vec![];
            let mut tell = |event: u64| {
                let Some(e) = self.s.event(event) else { return };
                if cited.contains(&event) {
                    return;
                }
                cited.push(event);
                if !story.is_empty() {
                    story.push(' ');
                }
                story.push_str(&e.detail);
                for line in &e.said {
                    story.push_str(&format!(" “{}”", line.text));
                }
                if !rooms.contains(&e.room) {
                    rooms.push(e.room);
                }
            };
            for a in &all {
                tell(a.event);
                for who in [Some(a.whom), a.comer()].into_iter().flatten() {
                    if !people.contains(&who) {
                        people.push(who);
                    }
                }
            }
            let came = all.iter().find(|a| a.done.is_some());
            if let Some(done) = came.and_then(|a| a.done) {
                tell(done);
            }
            let Some(&last) = cited.last() else { continue };
            let stayed: Vec<Id> = all.iter().filter(|a| a.answer != Answer::Comes).map(|a| a.whom).collect();
            let headline = match (came.and_then(|a| a.comer()), stayed.first()) {
                (Some(by), Some(&no)) => format!("{} would not go to {thing}; {} did", name(no), name(by)),
                (Some(by), None) => format!("{} was shown {thing} and went", name(by)),
                (None, Some(&no)) if stayed.len() == 1 => format!("{} was shown {thing} and let it be", name(no)),
                (None, _) => format!("Nobody who was shown {thing} would go"),
            };
            if !story.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) {
                continue;
            }
            let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
            let day = self.s.event(last).map_or(head.at, |e| e.time) / 1440;
            rows.push(crate::stories::Told {
                opening: head.event,
                last,
                day,
                category: "Pointed out",
                headline,
                story: crate::stories::brief(&story, &names),
                cited,
                people,
                rooms,
            });
        }
        rows
    }

    /// Each minute: whoever set off for the rope either has hold of it, or
    /// the rope has gone.
    pub(super) fn update_pointing(&mut self) {
        let Some(k) = self.s.pointing.asked.iter().position(|a| a.open) else { return };
        let asked = self.s.pointing.asked[k].clone();
        let Some(comer) = asked.comer() else { return };
        let game = self.tug();
        if game.is_some_and(|g| g.phase.live() && g.pullers.contains(&Some(comer))) {
            let d = &self.s.data;
            let (name, opener) = (d.people[comer].name.clone(), asked.troubled);
            let waited = game.map_or(0, |g| self.s.clock.now - g.phase_start);
            let host = opener.map(|w| first(&d.people[w].name).to_string()).unwrap_or_else(|| "somebody".into());
            let pick = (draw(self.s.seed, comer * 61 + 7, asked.at) % 3) as usize;
            let detail = format!(
                "{name} came over to the green and took the other end of {host}’s rope, {waited} minutes after it was laid out. Somebody unseen had pointed it out."
            );
            let event = self.log(comer, "spirit", "took the other end", opener, detail, Payload::Whisper, vec![asked.event]);
            let mut said = vec![];
            if let Some(w) = opener {
                said.push(Line {
                    who: w,
                    text: [
                        "I’d nearly coiled it up. Which end do you want?".to_string(),
                        format!("{}! I was starting to feel a fool.", first(&name)),
                        "You came. Sea end’s yours. Mind the soft patch.".to_string(),
                    ][pick]
                        .clone(),
                });
                said.push(Line {
                    who: comer,
                    text: ["Whichever one wins.", "You looked it. Go on, take the strain.", "Don’t thank me yet."][pick].into(),
                });
                for (x, y, by) in [(w, comer, 2), (comer, w, 1)] {
                    let b = self.edit(x).bonds.entry(y).or_default();
                    b.trust = (b.trust + by).min(40).max(b.trust);
                    b.familiar += 1;
                }
                self.remember(w, event, format!("{} came and took the other end when I had nearly given the rope up.", first(&name)));
            }
            if let Some(e) = self.s.event_mut(event) {
                e.said = said;
            }
            let a = &mut self.s.pointing.asked[k];
            a.open = false;
            a.done = Some(event);
        } else if game.is_none_or(|g| !g.phase.live() || g.pull.count(0) > 0 && g.pull.count(1) > 0)
            || self.s.clock.now > asked.at + STROLL + 3
        {
            // Too late, or somebody else got there first.
            self.s.pointing.asked[k].open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a week of troubles looks like, and what people say when asked:
    /// cargo test -p sim_core --lib a_week_of_troubles -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_week_of_troubles() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut minutes = [0u32; 3];
        for minute in 1..=7 * 1440 {
            sim.advance(minute);
            for t in sim.troubles() {
                let slot = match t.fix {
                    Fix::Rope => 0,
                    Fix::Bot(_) => 1,
                    Fix::Own => 2,
                };
                minutes[slot] += 1;
                let near = sim.within_call(t.fix);
                if minute % 3 == 0
                    && let Some(n) = near.last()
                {
                    let who = n.who;
                    let answer = sim.point_out(t.fix, who);
                    let e = sim.state().events.back().unwrap();
                    println!(
                        "day {} {:02}:{:02} {} | {} | asked {} ({} m, {}) -> {:?}",
                        minute / 1440,
                        minute % 1440 / 60,
                        minute % 60,
                        t.title,
                        t.hint,
                        sim.name(who),
                        n.metres,
                        n.hint,
                        answer
                    );
                    println!("    {} {:?}", e.detail, e.said.iter().map(|l| l.text.as_str()).collect::<Vec<_>>());
                }
            }
        }
        println!("trouble-minutes: rope {} bots {} own {}", minutes[0], minutes[1], minutes[2]);
        let count = |f: fn(&Answer) -> bool| sim.pointed().iter().filter(|a| f(&a.answer)).count();
        println!(
            "comes {} refuses {} sends {}",
            count(|a| *a == Answer::Comes),
            count(|a| *a == Answer::Refuses),
            count(|a| matches!(a, Answer::Sends(_)))
        );
        for a in sim.pointed() {
            println!("{:?}", (a.serial, a.fix, a.answer, a.done.is_some(), a.open));
        }
    }

    /// Minutes at which a still would catch a trouble with somebody near
    /// enough to be told, and where: for taking pictures.
    #[test]
    #[ignore]
    fn minutes_with_a_trouble() {
        let mut sim = Sim::new(42, EVERYONE);
        for minute in 1..=3 * 1440 {
            sim.advance(minute);
            for t in sim.troubles() {
                let near = sim.within_call(t.fix);
                if near.is_empty() {
                    continue;
                }
                println!(
                    "minute {minute} day {} {:02}:{:02} {} at x {:.0} z {:.0} | {} | {:?}",
                    minute / 1440,
                    minute % 1440 / 60,
                    minute % 60,
                    t.title,
                    t.at[0],
                    t.at[1],
                    t.hint,
                    near.iter().map(|n| (sim.name(n.who), n.metres, n.hint.clone())).collect::<Vec<_>>()
                );
            }
        }
    }

    #[test]
    fn someone_shown_a_stuck_bot_answers_for_themselves() {
        let mut sim = Sim::new(42, EVERYONE);
        let (mut came, mut stayed) = (0, 0);
        for minute in 1..=14 * 1440 {
            sim.advance(minute);
            let Some(t) = sim.troubles().into_iter().find(|t| matches!(t.fix, Fix::Bot(_))) else { continue };
            let Fix::Bot(k) = t.fix else { unreachable!() };
            assert!(minute >= t.since + A_WHILE);
            let near = sim.within_call(t.fix);
            assert!(near.len() <= OFFERED && near.windows(2).all(|w| w[0].metres <= w[1].metres));
            let Some(n) = near.last() else { continue };
            let who = n.who;
            assert!(n.metres as f64 <= CALL && !n.hint.is_empty());
            let before = sim.state().events.back().unwrap().id;
            match sim.point_out(t.fix, who).unwrap() {
                Answer::Refuses => {
                    stayed += 1;
                    // The bot is still where it was, and they are not asked again.
                    assert!(sim.town_bots()[k as usize].trip.as_ref().unwrap().stuck(minute).unwrap().helper.is_none());
                    assert!(sim.within_call(t.fix).iter().all(|n| n.who != who));
                    assert!(sim.point_out(t.fix, who).is_err());
                    let e = sim.state().events.back().unwrap();
                    assert!(e.id > before && e.kind == "let it be" && e.said.len() == 1 && e.said[0].who == who);
                }
                answer => {
                    came += 1;
                    let comer = if let Answer::Sends(j) = answer { j } else { who };
                    let snag = sim.town_bots()[k as usize].trip.as_ref().unwrap().stuck(minute).unwrap();
                    assert_eq!(snag.helper, Some((comer, minute)));
                    let asked = sim.pointed().back().unwrap().clone();
                    let done = asked.done.expect("the rescue is the island's own");
                    let told = sim.pointing_told("");
                    let row = told.iter().find(|t| t.cited.contains(&done)).expect("it is told");
                    assert!(row.category == "Pointed out" && row.people.contains(&comer) && row.story.contains("pointed it out"));
                    let e = sim.state().events.iter().find(|e| e.id == done).unwrap();
                    assert!(e.kind == "pushed the bot free" && e.actor == comer && e.detail.ends_with("pointed it out."));
                    // No trouble left to point at.
                    assert!(sim.troubles().iter().all(|x| x.fix != t.fix));
                }
            }
            if came >= 3 && stayed >= 2 {
                return;
            }
        }
        panic!("a fortnight: {came} came and {stayed} stayed");
    }

    #[test]
    fn someone_shown_a_lonely_rope_may_walk_over_and_take_the_end() {
        for seed in [5, 42, 7, 11] {
            let mut sim = Sim::new(seed, VILLAGE);
            let mut sent: Option<(Id, u64)> = None;
            for minute in 1..=14 * 1440 {
                sim.advance(minute);
                if let Some((comer, at)) = sent {
                    let asked = sim.pointed().iter().rev().find(|a| a.fix == Fix::Rope && a.comer() == Some(comer)).unwrap().clone();
                    if let Some(done) = asked.done {
                        let g = sim.tug().unwrap();
                        assert!(g.pullers.contains(&Some(comer)) && g.pull.count(0) > 0 && g.pull.count(1) > 0);
                        let e = sim.state().events.iter().find(|e| e.id == done).unwrap();
                        assert!(e.kind == "took the other end" && e.said.len() == 2);
                        assert!(minute <= at + STROLL + 3);
                        return;
                    }
                    if !asked.open {
                        // Somebody else got there first, or the rope went.
                        sent = None;
                    }
                    continue;
                }
                if sim.troubles().iter().all(|t| t.fix != Fix::Rope) {
                    continue;
                }
                for n in sim.within_call(Fix::Rope) {
                    match sim.point_out(Fix::Rope, n.who).unwrap() {
                        Answer::Refuses => {}
                        Answer::Comes => sent = Some((n.who, minute)),
                        Answer::Sends(j) => sent = Some((j, minute)),
                    }
                    if sent.is_some() {
                        break;
                    }
                }
            }
        }
        panic!("nobody shown a lonely rope ever took the other end");
    }
}
