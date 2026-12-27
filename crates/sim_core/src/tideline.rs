//! What somebody sets down on the sand, and the tide that comes for it.
//!
//! A strand shelves into the sea (`geography::ground::Strand`), so the
//! water's edge walks up and down it twice a day. Someone who comes down to
//! work the pools, comb the wrack or drop a line sets their pail down by
//! the water as it stood when they arrived, a little above it: how far above
//! is how well they know the sea, and how careful the last one they lost
//! made them. Then they turn their back on it and get on.
//!
//! Nothing chooses whose it is. The tide is the island's own; on a falling
//! tide the pail sits on drying sand all hour, and on a rising one the water
//! reaches the height it was left at when it reaches it. From that minute
//! it is afloat and leaving at the pace of the wind. Whoever is on the
//! strand may see it: the owner, head down, less quickly than someone idle.
//! A neighbourly body goes in for it themselves; another only shouts. How
//! deep they must go is how far it has got: the knees, the waist, or a swim
//! that only some will make. Past that it is gone, and so is the hour's
//! gathering that was in it.
//!
//! What is kept is what happened: who saw, who went in and came out wet,
//! and what it leaves between two people who may never have spoken. A pail
//! the sea took comes back in on a later tide, and whoever next combs that
//! sand with any luck finds it, knows the mark on it and carries it home to
//! its owner when they next meet.
//!
//! What must stay true:
//! - Nothing is made. The pail is not goods; what it costs is the errand's
//!   own yield, which `complete_errand` withholds.
//! - Everything is settled the minute the water reaches it. The picture
//!   (`sim_preview::tideline`) plays the same people and the same minutes;
//!   it decides nothing.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "street";
/// How many the island keeps.
const KEPT: usize = 40;
/// Metres of water an adult will wade into; past it, it is a swim.
pub const WADE: f32 = 1.0;
/// The same for a child.
const WADE_CHILD: f32 = 0.55;
/// Minutes a thing may float before nobody on the strand can come up with it.
const PATIENCE: u64 = 9;
/// How long somebody who has lost one to the sea sets the next one higher.
const CAREFUL: Minute = 14 * 1440;
/// The soonest a thing the sea took can come back in, and the latest.
const ASHORE: Minute = 6 * 60;
const DRIFTED: Minute = 6 * 1440;

/// What was set down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum What {
    Pail,
    Sack,
    Basket,
    /// A swimmer's clothes, folded on the sand.
    Clothes,
    /// A watcher's bag: flask, book and something to sit on.
    Bag,
}

impl What {
    pub fn noun(self) -> &'static str {
        match self {
            What::Pail => "pail",
            What::Sack => "sack",
            What::Basket => "fish basket",
            What::Clothes => "clothes",
            What::Bag => "bag",
        }
    }
    fn holding(self) -> &'static str {
        match self {
            What::Pail => "a pail of mussels",
            What::Sack => "a sack of the morning's finds",
            What::Basket => "a basket with the line and the bait in it",
            What::Clothes => "a folded heap of clothes",
            What::Bag => "a bag with the flask in it",
        }
    }
    /// "it" or "them".
    fn it(self) -> &'static str {
        if self == What::Clothes { "them" } else { "it" }
    }
    fn was(self) -> &'static str {
        if self == What::Clothes { "were" } else { "was" }
    }
}

/// How deep whoever went in had to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Depth {
    Knees,
    Waist,
    Swam,
}

/// How it came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    /// Brought back out of the water, by this resident.
    Saved(Id, Depth),
    /// Followed in and given up: out of anyone's depth.
    Lost(Id),
    /// Nobody saw it go.
    Unseen,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetDown {
    pub serial: u32,
    pub who: Id,
    pub room: Id,
    pub what: What,
    /// When it was set down, and when its owner means to pick it up.
    pub at: Minute,
    pub until: Minute,
    /// The tide (metres about mean sea) that floats it, and where along the
    /// strand it stands (metres either way of the middle).
    pub level: f32,
    pub along: f32,
    /// The minute the water reached it, and the event that says so.
    #[serde(default)]
    pub afloat: Option<(Minute, u64)>,
    /// Metres a minute it leaves at, out and along.
    #[serde(default)]
    pub drift: [f32; 2],
    /// Who saw it first and how many minutes after it floated.
    #[serde(default)]
    pub seen: Option<(Id, u64)>,
    /// How many minutes after it floated it was in somebody's hands, or
    /// given up.
    #[serde(default)]
    pub over: u64,
    #[serde(default)]
    pub end: Option<End>,
    /// The event that closed it.
    #[serde(default)]
    pub closed: Option<u64>,
    /// Who found it washed up, and the event; then the event that gave it back.
    #[serde(default)]
    pub found: Option<(Id, u64)>,
    #[serde(default)]
    pub returned: Option<u64>,
}

impl SetDown {
    /// Whether the sea has it for good, or had it until someone found it.
    pub fn taken(&self) -> bool {
        matches!(self.end, Some(End::Lost(_) | End::Unseen))
    }
    /// The one who went in, if anyone did.
    pub fn wader(&self) -> Option<Id> {
        match self.end? {
            End::Saved(i, _) | End::Lost(i) => Some(i),
            End::Unseen => None,
        }
    }
    /// The minute it is over on the sand, once it has floated.
    pub fn done(&self) -> Option<Minute> {
        self.afloat.map(|(at, _)| at + self.over + 1)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tidelines {
    #[serde(default)]
    pub all: Vec<SetDown>,
    #[serde(default)]
    next: u32,
    /// The rooms that are strands with the sea on them, found once.
    #[serde(skip)]
    strands: std::sync::OnceLock<Vec<Id>>,
}

impl Tidelines {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.next == 0
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

impl Sim {
    /// Every set-down the island still remembers, oldest first.
    pub fn tidelines(&self) -> &[SetDown] {
        &self.s.tidelines.all
    }

    fn strand_rooms(&self) -> &[Id] {
        self.s.tidelines.strands.get_or_init(|| {
            crate::geography::ground::Ground::new(self.s.seed, &self.s.data)
                .strands()
                .iter()
                .map(|s| s.room)
                .collect()
        })
    }

    /// Whether the sea has the gathering this resident's errand would have
    /// brought home.
    pub(crate) fn tide_took(&self, i: Id) -> bool {
        let now = self.s.clock.now;
        self.s
            .tidelines
            .all
            .iter()
            .any(|t| t.who == i && t.until == now && t.afloat.is_some() && !matches!(t.end, Some(End::Saved(..))))
    }

    /// Each minute: things are set down, the water reaches them, what came
    /// of it is written, and a thing found is carried home.
    pub(crate) fn update_tidelines(&mut self) {
        let now = self.s.clock.now;
        let tide = tide_height(now) as f32;
        for room in self.strand_rooms().to_vec() {
            let here: Vec<Id> = self.occupants(room).iter().copied().collect();
            for i in here {
                let a = self.get(i);
                if a.act != Personal || a.end <= now + 5 || self.s.data.people[i].machine.is_some() {
                    continue;
                }
                // An errand on the shore, or an hour of one's own at the
                // water: either way something is put down first.
                let what = if let Some(k) = a.errand {
                    let e = &self.s.data.errands[k];
                    if e.venue != "shore" || e.storm {
                        continue;
                    }
                    match e.key.as_str() {
                        "beachcombing" => What::Sack,
                        "evening-line" => What::Basket,
                        _ => What::Pail,
                    }
                } else if let Some(h) = a.hobby {
                    let h = self.s.data.hobby(h);
                    if h.venue != "shore" || h.indoor {
                        continue;
                    }
                    if h.key == "swimming" { What::Clothes } else { What::Bag }
                } else {
                    continue;
                };
                let until = a.end;
                if self.s.tidelines.all.iter().any(|t| t.who == i && t.until == until) {
                    continue;
                }
                // How far above the water it is left: a hand's breadth by
                // someone new to the shore, well up the sand by an old hand
                // or by anyone the sea has had one off lately.
                let skill = (self.skill_level(i, Domain::Sea) as u64).saturating_sub(LEVELS).min(10) as f32;
                let roll = (draw(self.s.seed, i, now ^ 0x71de) % 100) as f32 / 100.;
                // Wet feet teach as well as a loss does.
                let bitten = self.s.tidelines.all.iter().any(|t| t.who == i && t.afloat.is_some() && now < t.at + CAREFUL);
                let lift = 0.06 + 0.26 * roll + 0.05 * skill + if bitten { 0.35 } else { 0. };
                let along = (draw(self.s.seed, i, now ^ 0xa10) % 280) as f32 / 10. - 14.;
                let serial = self.s.tidelines.next;
                self.s.tidelines.next += 1;
                self.s.tidelines.all.push(SetDown {
                    serial,
                    who: i,
                    room,
                    what,
                    at: now,
                    until,
                    level: tide + lift,
                    along,
                    afloat: None,
                    drift: [0., 0.],
                    seen: None,
                    over: 0,
                    end: None,
                    closed: None,
                    found: None,
                    returned: None,
                });
            }
        }
        for k in 0..self.s.tidelines.all.len() {
            let t = &self.s.tidelines.all[k];
            if t.afloat.is_none() && now < t.until && tide >= t.level && self.get(t.who).room == t.room {
                self.float_off(k);
            }
            let t = &self.s.tidelines.all[k];
            if t.closed.is_none() && t.done().is_some_and(|done| now >= done) {
                self.close_tideline(k);
            }
            let t = &self.s.tidelines.all[k];
            if let (Some((finder, found)), None) = (t.found, t.returned) {
                let (a, b) = (self.get(finder), self.get(t.who));
                if a.room == b.room && a.act != Sleep && b.act != Sleep && self.s.event(found).is_some_and(|e| e.time < now) {
                    self.give_back(k);
                }
            }
        }
        // What stayed dry all hour is nothing to keep.
        self.s.tidelines.all.retain(|t| t.afloat.is_some() || now < t.until);
        while self.s.tidelines.all.len() > KEPT {
            // A thing still at sea, or in a finder's hands, is kept longest.
            let all = &self.s.tidelines.all;
            let settled = |t: &SetDown| {
                t.closed.is_some() && (!t.taken() || t.returned.is_some() || t.afloat.is_some_and(|(at, _)| now >= at + DRIFTED) && t.found.is_none())
            };
            let k = all.iter().position(settled).unwrap_or(0);
            self.s.tidelines.all.remove(k);
        }
    }

    /// The water has reached it. Who sees, who goes in and how far it gets
    /// are all settled here, from who is on the sand this minute.
    fn float_off(&mut self, k: usize) {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let t = self.s.tidelines.all[k].clone();
        let d = &self.s.data;
        let weather = self.weather();
        let roll = |i: Id, salt: u64| draw(seed, i, now ^ salt ^ (t.serial as u64) << 20);
        // It leaves at the pace of the wind, a little along the shore.
        let out = 0.8 + weather.wind_kmh as f32 * 0.035;
        let side = if roll(t.who, 1) % 2 == 0 { 1. } else { -1. } * (0.4 + weather.wind_kmh as f32 * 0.03);
        // Who sees it, and how soon. The owner has their head down.
        let mut seen: Option<(Id, u64)> = None;
        for &i in self.occupants(t.room) {
            let a = self.get(i);
            let p = &d.people[i];
            if p.machine.is_some() || p.born_at.is_some() || p.age < 5 || a.act == Sleep {
                continue;
            }
            let after = if i == t.who {
                2 + roll(i, 2) % 9
            } else {
                // Someone with nothing in their hands looks about them; a
                // child misses nothing that floats.
                1 + roll(i, 3) % if p.age <= 12 { 3 } else if a.errand.is_some() { 12 } else { 6 }
            };
            if seen.is_none_or(|(_, best)| after < best) {
                seen = Some((i, after));
            }
        }
        let seen = seen.filter(|&(_, after)| after <= PATIENCE && now + after < t.until + 3);
        // Who goes in: the one who saw, if it is theirs or they are the kind
        // to; otherwise they shout and its owner turns round.
        let (end, over) = match seen {
            None => (End::Unseen, PATIENCE.min(t.until.saturating_sub(now)).max(2)),
            Some((seer, after)) => {
                let trust = self.get(seer).bonds.get(&t.who).map_or(0, |b| b.trust - b.rivalry * 2);
                let goes = seer == t.who || d.people[seer].community + trust * 2 >= 55;
                let (wader, start) = if goes { (seer, after) } else { (t.who, after + 1) };
                let p = &d.people[wader];
                // One more minute to get down the sand and into it.
                let over = start + 1;
                let depth = crate::geography::ground::STRAND_FALL as f32 * out * over as f32;
                let limit = if p.age <= 12 { WADE_CHILD } else { WADE };
                let end = if depth <= 0.45 {
                    End::Saved(wader, Depth::Knees)
                } else if depth <= limit {
                    End::Saved(wader, Depth::Waist)
                } else if p.age > 12 && depth <= 2.2 && roll(wader, 4) % 100 < 25 + (d.people[wader].community.clamp(0, 100) as u64) / 4 {
                    // These are people who swim channels.
                    End::Saved(wader, Depth::Swam)
                } else {
                    End::Lost(wader)
                };
                (end, over)
            }
        };
        let name = d.people[t.who].name.clone();
        let place = d.rooms[t.room].spoken();
        let detail = format!(
            "The tide came up {place} to where {} had left {} and lifted {} off the sand.",
            first(&name),
            t.what.holding(),
            t.what.it()
        );
        let peer = seen.map(|(i, _)| i).filter(|&i| i != t.who);
        let event = self.log(t.who, SYSTEM, "the tide took it", peer, detail, Payload::Tideline { serial: t.serial }, vec![]);
        let s = &mut self.s.tidelines.all[k];
        s.afloat = Some((now, event));
        s.drift = [out, side];
        s.seen = seen;
        s.over = over;
        s.end = Some(end);
    }

    /// It is in somebody's hands again, or it is not coming back today.
    fn close_tideline(&mut self, k: usize) {
        let t = self.s.tidelines.all[k].clone();
        let (Some((at, opened)), Some(end)) = (t.afloat, t.end) else { return };
        let d = &self.s.data;
        let who = first(&d.people[t.who].name).to_string();
        let noun = t.what.noun();
        let pick = (draw(self.s.seed, t.who, at ^ 0x5eed) % 3) as usize;
        let shouted = t.seen.map(|(i, _)| i).filter(|&i| i != t.who && Some(i) != t.wader());
        let mut said: Vec<Line> = vec![];
        let mut say = |who: Id, text: String| said.push(Line { who, text });
        let (it, was) = (t.what.it(), t.what.was());
        let bare = t.what == What::Clothes;
        if let Some(j) = shouted {
            say(j, [format!("{who}! Your {noun}!"), format!("Behind you! Your {noun}!"), format!("{who}! The tide's got {it}!")][pick].clone());
        }
        let how = |depth: Depth| match depth {
            Depth::Knees => "waded in to the knees",
            Depth::Waist => "went in to the waist",
            Depth::Swam => "swam out",
        };
        let (kind, detail) = match end {
            End::Saved(by, depth) if by == t.who => {
                say(
                    by,
                    match depth {
                        _ if bare => ["I am not walking home like this.", "Those were dry. Those were my dry things.", "Nobody look."][pick].to_string(),
                        Depth::Knees => [format!("That was dry sand when I put {it} down."), "Every time. Every single time.".to_string(), "Come back here, you.".to_string()][pick].clone(),
                        Depth::Waist => [format!("Got {it}. Just."), "That water is not warm.".to_string(), "Nothing lost. Only my dignity.".to_string()][pick].clone(),
                        Depth::Swam => [format!("I was not going home without {it}."), "Don't. Don't say anything.".to_string(), "Cold. Cold. Worth it.".to_string()][pick].clone(),
                    },
                );
                let lead = match shouted {
                    Some(j) => format!("{} shouted from up the sand and {who}", first(&d.people[j].name)),
                    None => format!("{who} looked up, saw {it} going and"),
                };
                ("got it back", format!("{lead} {} after the {noun}.", how(depth)))
            }
            End::Saved(by, depth) => {
                let helper = first(&d.people[by].name).to_string();
                let known = self.get(by).bonds.get(&t.who).is_some_and(|b| b.familiar > 2);
                say(
                    by,
                    if known {
                        [format!("Yours, {who}. Leaving without you."), "You want to put that higher up.".to_string(), format!("Here. Mind now, {who}, the tide's making.")][pick].clone()
                    } else {
                        [format!("Yours? {} leaving.", if bare { "They were" } else { "It was" }), format!("Your {noun} {was} off to see the world."), "Going out to sea, this. Yours?".to_string()][pick].clone()
                    },
                );
                say(
                    t.who,
                    match depth {
                        _ if bare => ["Thank you. Would you look the other way.", "Oh, thank you. I'd have gone home in weed.", "You've saved me a long walk in nothing."][pick].to_string(),
                        Depth::Knees => [format!("Oh! I never saw {it} go. Thank you."), "That was dry sand a minute ago. Thank you.".to_string(), "You've saved my whole morning.".to_string()][pick].clone(),
                        Depth::Waist => [format!("You're soaked. For a {noun}. Thank you."), "You went in to the waist for that?".to_string(), "Thank you. Come up out of the wind.".to_string()][pick].clone(),
                        Depth::Swam => [format!("You swam. You swam for my {noun}."), "Come up by the rocks, you're blue.".to_string(), "I don't know what to say. Here, take my coat.".to_string()][pick].clone(),
                    },
                );
                ("brought it back", format!("{helper} {} and brought {who}'s {noun} back.", how(depth)))
            }
            End::Lost(by) => {
                let wader = first(&d.people[by].name).to_string();
                say(
                    t.who,
                    if bare {
                        ["Well. It's a long way home.", "Has anybody a blanket. Anybody.", "Nobody is to tell this at the Hall."][pick].to_string()
                    } else {
                        ["That had the whole hour in it.".to_string(), "Well. Somebody's supper, down the coast.".to_string(), format!("Goodbye, {noun}.")][pick].clone()
                    },
                );
                if by != t.who {
                    say(by, ["Past the rocks before I was wet. Sorry.", "Too far out. I'm sorry.", "A minute sooner and I'd have had hold."][pick].to_string());
                }
                (
                    "the sea kept it",
                    if by == t.who {
                        format!("{who} got in as far as the waist and stopped. The {noun} went on out past the rocks.")
                    } else {
                        format!("{wader} got in as far as the waist after {who}'s {noun} and stopped. The {noun} went on out past the rocks.")
                    },
                )
            }
            End::Unseen => {
                say(t.who, [format!("I put {it} right here."), format!("Where's my {noun}?"), "Right here. The sand was here.".to_string()][pick].clone());
                ("the sea kept it", format!("Nobody saw {it} go. {who} turned round to wet sand where the {noun} had been."))
            }
        };
        let peer = t.wader().filter(|&i| i != t.who).or(shouted);
        let event = self.log(t.who, SYSTEM, kind, peer, detail, Payload::Tideline { serial: t.serial }, vec![opened]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        self.s.tidelines.all[k].closed = Some(event);
        let place = self.s.data.rooms[t.room].spoken();
        // What it leaves between them, and in each.
        let thank = |sim: &mut Sim, helper: Id, much: i32| {
            for (x, y, by) in [(t.who, helper, much), (helper, t.who, 1)] {
                let b = sim.edit(x).bonds.entry(y).or_default();
                b.trust = (b.trust + by).min(40);
                b.familiar += 1;
            }
        };
        if let Some(j) = shouted {
            thank(self, j, 1);
        }
        match end {
            End::Saved(by, depth) => {
                let wet = match depth {
                    Depth::Knees => 8,
                    Depth::Waist => 22,
                    Depth::Swam => 40,
                };
                if by != t.who {
                    thank(self, by, 2 + wet / 10);
                    let b = self.edit(by);
                    b.emotion = (b.emotion + 30 - wet).clamp(-1000, 1000);
                    self.remember(by, event, format!("I went into the sea {place} after {who}'s {noun}."));
                    self.remember(t.who, event, format!("{} went into the sea after my {noun}.", first(&self.s.data.people[by].name)));
                    let a = self.edit(t.who);
                    a.emotion = (a.emotion + 40).clamp(-1000, 1000);
                } else {
                    let a = self.edit(t.who);
                    a.emotion = (a.emotion + 10 - wet).clamp(-1000, 1000);
                    self.remember(t.who, event, format!("The tide nearly had my {noun} {place}."));
                }
            }
            End::Lost(by) => {
                if by != t.who {
                    thank(self, by, 2);
                    let b = self.edit(by);
                    b.emotion = (b.emotion - 20).clamp(-1000, 1000);
                }
                let a = self.edit(t.who);
                a.emotion = (a.emotion - 60).clamp(-1000, 1000);
                self.remember(t.who, event, format!("The sea took my {noun} {place}, and the hour's work in it."));
            }
            End::Unseen => {
                let a = self.edit(t.who);
                a.emotion = (a.emotion - 45).clamp(-1000, 1000);
                self.remember(t.who, event, format!("I lost my {noun} to the tide {place} and never saw it go."));
            }
        }
    }

    /// Someone combing this sand with any luck finds what the sea took off
    /// it on an earlier tide.
    pub(crate) fn find_washed_up(&mut self, finder: Id, room: Id) {
        let now = self.s.clock.now;
        let Some(k) = self.s.tidelines.all.iter().position(|t| {
            t.room == room
                && t.who != finder
                && t.taken()
                && t.found.is_none()
                && t.afloat.is_some_and(|(at, _)| now >= at + ASHORE && now < at + DRIFTED)
        }) else {
            return;
        };
        let t = self.s.tidelines.all[k].clone();
        let d = &self.s.data;
        let (owner, name) = (first(&d.people[t.who].name).to_string(), first(&d.people[finder].name).to_string());
        let place = d.rooms[room].spoken();
        let noun = t.what.noun();
        let detail = format!("{name} found {owner}'s {noun} in the wrack on {place}, where a later tide had left {}.", t.what.it());
        let because = t.closed.into_iter().collect();
        let event = self.log(finder, SYSTEM, "found it washed up", Some(t.who), detail, Payload::Tideline { serial: t.serial }, because);
        self.remember(finder, event, format!("I found {owner}'s {noun} washed up on {place}."));
        self.s.tidelines.all[k].found = Some((finder, event));
    }

    fn give_back(&mut self, k: usize) {
        let t = self.s.tidelines.all[k].clone();
        let Some((finder, found)) = t.found else { return };
        let d = &self.s.data;
        let (owner, name) = (first(&d.people[t.who].name).to_string(), first(&d.people[finder].name).to_string());
        let noun = t.what.noun();
        let pick = (draw(self.s.seed, finder, t.at ^ 0xbac) % 3) as usize;
        let said = vec![
            Line {
                who: finder,
                text: [
                    "This came in on the tide. I knew whose the moment I saw.".to_string(),
                    format!("{owner}, is this your {noun}? All in among the weed."),
                    "The sea sent this back. Yours, I think.".to_string(),
                ][pick]
                    .clone(),
            },
            Line {
                who: t.who,
                text: ["I'd given that up for gone! Where?", "That's been to sea and back. Thank you.", "Still smells of the sea. Thank you, truly."][pick].to_string(),
            },
        ];
        let detail = format!("{name} brought {owner} the {noun} the sea had taken.");
        let event = self.log(finder, SYSTEM, "brought it home", Some(t.who), detail, Payload::Tideline { serial: t.serial }, vec![found]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        for (x, y, by) in [(t.who, finder, 4), (finder, t.who, 2)] {
            let b = self.edit(x).bonds.entry(y).or_default();
            b.trust = (b.trust + by).min(40);
            b.familiar += 1;
        }
        let a = self.edit(t.who);
        a.emotion = (a.emotion + 50).clamp(-1000, 1000);
        self.remember(t.who, event, format!("{name} brought back the {noun} I lost to the tide."));
        self.remember(finder, event, format!("I took {owner} the {noun} the sea had taken."));
        self.s.tidelines.all[k].returned = Some(event);
    }

    /// The Chronicle's account of each thing the tide came for.
    pub fn tideline_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.s
            .tidelines
            .all
            .iter()
            .filter_map(|t| {
                let (_, opened) = t.afloat?;
                let closed = t.closed?;
                let end = t.end?;
                let name = |i: Id| first(&d.people[i].name).to_string();
                let (who, noun, place) = (name(t.who), t.what.noun(), d.rooms[t.room].spoken());
                let mut cited = vec![opened, closed];
                cited.extend(t.found.map(|(_, e)| e));
                cited.extend(t.returned);
                let mut story = String::new();
                for &event in &cited {
                    let Some(e) = self.s.event(event) else { continue };
                    if !story.is_empty() {
                        story.push(' ');
                    }
                    story.push_str(&e.detail);
                    for line in &e.said {
                        write!(story, " “{}”", line.text).unwrap();
                    }
                }
                if story.is_empty() {
                    return None;
                }
                let headline = match (t.returned, t.found, end) {
                    (Some(_), Some((finder, _)), _) => format!("The sea took {who}'s {noun} and {} brought {} home", name(finder), t.what.it()),
                    (_, Some((finder, _)), _) => format!("{} found the {noun} the sea took from {who}", name(finder)),
                    (_, _, End::Saved(by, Depth::Swam)) if by != t.who => format!("{} swam out after {who}'s {noun}", name(by)),
                    (_, _, End::Saved(by, _)) if by != t.who => format!("{} went into the sea for {who}'s {noun}", name(by)),
                    (_, _, End::Saved(..)) => format!("The tide nearly had {who}'s {noun}"),
                    (_, _, End::Lost(_)) => format!("{who}'s {noun} went out with the tide"),
                    (_, _, End::Unseen) => format!("{who} turned round and the {noun} was gone"),
                };
                if !story.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) && !place.to_lowercase().contains(needle) {
                    return None;
                }
                let mut people = vec![t.who];
                for i in t.seen.map(|(i, _)| i).into_iter().chain(t.wader()).chain(t.found.map(|(i, _)| i)) {
                    if !people.contains(&i) {
                        people.push(i);
                    }
                }
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                let last = *cited.last().unwrap();
                let day = self.s.event(last).map_or(t.at, |e| e.time) / 1440;
                Some(Told {
                    opening: opened,
                    last,
                    day,
                    category: "At the water's edge",
                    headline,
                    story: crate::stories::brief(&story, &names),
                    cited,
                    people,
                    rooms: vec![t.room],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Thirty days of the whole island: the tide comes for some of what is
    /// set down, never for what was never there, and every one it floats
    /// is closed with somebody's word on it.
    #[test]
    fn the_tide_comes_for_what_is_left_below_it() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut seen: BTreeMap<u32, SetDown> = BTreeMap::new();
        let mut stories: BTreeMap<u64, String> = BTreeMap::new();
        let mut set = 0;
        let mut last = 0;
        for minute in 0..30 * 1440 {
            sim.advance(minute);
            let all = sim.tidelines();
            if let Some(t) = all.last()
                && t.serial + 1 > last
            {
                set += (t.serial + 1 - last) as usize;
                last = t.serial + 1;
            }
            let mut news = false;
            for t in all.iter().filter(|t| t.afloat.is_some()) {
                news |= seen.insert(t.serial, t.clone()).is_none_or(|old| old != *t);
            }
            if news {
                for told in sim.tideline_told("") {
                    stories.insert(told.opening, format!("# {}\n  {}", told.headline, told.story));
                }
            }
        }
        for story in stories.values() {
            println!("{story}");
        }
        println!("set down {set}, floated {}", seen.len());
        for t in seen.values() {
            let name = |i: Id| sim.s.data.people[i].name.clone();
            println!(
                "afloat {} set {} {} day {} {:02}:{:02} {} {:?} end {:?} seen {:?} over {} found {:?} returned {}",
                t.afloat.unwrap().0,
                t.at,
                sim.s.data.rooms[t.room].key,
                t.at / 1440,
                t.at % 1440 / 60,
                t.at % 60,
                name(t.who),
                t.what,
                t.end,
                t.seen.map(|(i, m)| (name(i), m)),
                t.over,
                t.found.map(|(i, _)| name(i)),
                t.returned.is_some()
            );
        }
        assert!(set > 0, "nobody set anything down on a strand in thirty days");
        assert!(!seen.is_empty(), "the tide never came for anything");
        assert!(seen.len() < set, "everything set down floats");
        for t in seen.values() {
            assert!(t.level > -1.0 && t.level < 1.2);
            let (at, _) = t.afloat.unwrap();
            assert!(at >= t.at && at < t.until, "it floated while its owner was there");
            assert!((tide_height(at) as f32) >= t.level, "the water was up to it");
            assert!(t.end.is_some());
            if sim.s.clock.now > at + t.over + 2 {
                assert!(t.closed.is_some(), "{t:?} was never closed");
            }
        }
    }
}
