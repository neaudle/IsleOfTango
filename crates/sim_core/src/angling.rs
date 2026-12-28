//! Rod fishing from the shore beside Reach Harbor.
//!
//! A resident with a free hour takes a rod down to the dry bank and fishes
//! the way anyone fishes: cast, wait for a bite, strike, reel, and sometimes
//! lose it. Every step is a [`Phase`] the resident really stands through, and
//! every fish is a [`Fish`] with a kind, a weight and a fight in it. What is
//! landed goes into the creel, the creel is walked up to the kitchen the
//! boats land for, and from there it is cooked and eaten like any other
//! catch (`kitchen.rs` names whoever brought it in).

pub mod fight;
use fight::Reel;
use super::*;
use crate::dialogue::Line;
use geography::ground::Ground;

/// The provider of the outing itself.
pub const OFFER: &str = "shore fishing";
/// The provider of the walk up to the kitchen with what was caught.
pub const CREEL: &str = "catch to the kitchen";
/// Every event of an outing is logged under this system.
pub const SYSTEM: &str = "fishing";

/// How many may fish the bank at once: one per surveyed stand.
pub const STANDS: usize = 5;
/// After dark people still fish by lantern, until this late.
const EVENING: std::ops::Range<Minute> = 15 * 60..21 * 60;
/// Fish in the creel at which anyone calls it a day.
const ENOUGH: usize = 4;
/// Minutes to tie on a new hook after the line parts.
const RIG: Minute = 5;
/// A catch not carried up in this long is taken home instead.
const KEEPS: Minute = 5 * 60;
/// Grams from which a fish is worth telling people about.
pub const BIG: u32 = 2500;

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// Where one angler stands and where their float sits.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub stand: Waypoint,
    pub float: Waypoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Greenling,
    Sculpin,
    Rockfish,
    Flounder,
    Char,
    Cod,
}

impl Kind {
    const ALL: [(Kind, u64); 6] = [
        (Kind::Greenling, 30),
        (Kind::Sculpin, 18),
        (Kind::Rockfish, 20),
        (Kind::Flounder, 14),
        (Kind::Char, 10),
        (Kind::Cod, 8),
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Greenling => "rock greenling",
            Kind::Sculpin => "sculpin",
            Kind::Rockfish => "black rockfish",
            Kind::Flounder => "starry flounder",
            Kind::Char => "sea-run char",
            Kind::Cod => "cod",
        }
    }

    /// Lightest and heaviest, in grams.
    fn range(self) -> (u32, u32) {
        match self {
            Kind::Greenling => (300, 1300),
            Kind::Sculpin => (250, 1500),
            Kind::Rockfish => (600, 2800),
            Kind::Flounder => (500, 3200),
            Kind::Char => (400, 2400),
            Kind::Cod => (1400, 7000),
        }
    }

    /// How hard the smallest of the kind pulls, out of 100.
    fn spirit(self) -> u32 {
        match self {
            Kind::Greenling => 18,
            Kind::Sculpin => 10,
            Kind::Rockfish => 30,
            Kind::Flounder => 24,
            Kind::Char => 46,
            Kind::Cod => 40,
        }
    }
}

/// One fish on the hook or in the creel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fish {
    pub kind: Kind,
    pub grams: u32,
    /// How hard it fights, 5 to 95.
    pub fight: u8,
    /// Seeds its runs, so the same fish pulls the same way for anyone.
    pub seed: u64,
}

impl Fish {
    fn at_cast(seed: u64) -> Fish {
        let weights = Kind::ALL;
        let total: u64 = weights.iter().map(|k| k.1).sum();
        let mut pick = seed % total;
        let mut kind = Kind::Greenling;
        for (k, w) in weights {
            if pick < w {
                kind = k;
                break;
            }
            pick -= w;
        }
        let (lo, hi) = kind.range();
        // Most fish of any kind are small ones.
        let u = ((seed >> 16) % 1000) as u32;
        let v = ((seed >> 32) % 1000) as u32;
        let skew = u * v / 1000;
        let grams = (lo + (hi - lo) * skew / 1000) / 10 * 10;
        let fight = (kind.spirit() + 45 * (grams - lo) / (hi - lo)).clamp(5, 95) as u8;
        Fish { kind, grams, fight, seed }
    }

    /// "a 1.4 kg rock greenling", "a 450 g sculpin".
    pub fn words(&self) -> String {
        format!("{} {}", sized(self.grams), self.kind.name())
    }

    pub fn big(&self) -> bool {
        self.grams >= BIG
    }
}

/// "a 450 g", "an 860 g", "an 8.2 kg".
fn sized(grams: u32) -> String {
    let w = weight(grams);
    if w.starts_with('8') {
        format!("an {w}")
    } else {
        format!("a {w}")
    }
}

/// "450 g", "1.4 kg".
pub fn weight(grams: u32) -> String {
    if grams < 1000 {
        format!("{grams} g")
    } else {
        format!("{}.{} kg", grams / 1000, grams % 1000 / 100)
    }
}

/// How a fish got away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slip {
    /// Struck at a nibble and pulled the bait away.
    Early,
    /// Struck after it had already let go.
    Late,
    /// Too much strain: the line parted, and the hook went with the fish.
    Snapped,
    /// Too little: it shook the hook on a slack line.
    Slack,
}

impl Slip {
    fn tail(self) -> &'static str {
        match self {
            Slip::Early => "struck too soon and pulled the bait away from it",
            Slip::Late => "struck too late; it had taken the bait and gone",
            Slip::Snapped => "held it too hard, and the line parted",
            Slip::Slack => "gave it slack, and it shook the hook",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// The rod goes back and the float goes out.
    Cast,
    /// Float on the water, nothing yet.
    Wait,
    /// The float is going under: now is the moment to strike.
    Bite,
    /// A fish on, coming in.
    Reel,
    /// On the bank, off the hook and into the creel.
    Landed,
    /// Gone, and a moment to take that in.
    Lost,
    /// Tying on a new hook.
    Rig,
    /// Winding in for the day.
    Pack,
}

impl Phase {
    pub fn caption(self) -> &'static str {
        match self {
            Phase::Cast => "Casting",
            Phase::Wait => "Watching the float",
            Phase::Bite => "A bite",
            Phase::Reel => "Reeling one in",
            Phase::Landed => "Landed one",
            Phase::Lost => "Lost it",
            Phase::Rig => "Tying on a new hook",
            Phase::Pack => "Packing up the rod",
        }
    }
}

/// One outing with the rod, from the first cast to winding in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Angling {
    pub spot: Spot,
    pub stand: u8,
    pub phase: Phase,
    /// What is on the hook, from the bite until it is landed or lost.
    pub fish: Option<Fish>,
    #[serde(default)]
    pub reel: Option<Reel>,
    /// How the last one got away, while that still shows.
    pub slip: Option<Slip>,
    /// When they mean to wind in.
    pub until: Minute,
    pub casts: u16,
    pub landed: u8,
    pub lost: u8,
    snapped: u8,
    event: u64,
}

/// A resident's whole life with a rod.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RodLog {
    pub outings: u32,
    pub landed: u32,
    pub lost: u32,
    /// The heaviest fish they ever landed, and the day.
    pub best: Option<(Fish, Minute)>,
    /// The heaviest that got away, and the day.
    pub away: Option<(Fish, Minute)>,
    pub(crate) last_day: Option<Minute>,
}

impl RodLog {
    pub fn is_empty(&self) -> bool {
        *self == RodLog::default()
    }
}

/// How a fight on the line ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    /// Brought it to the bank.
    Landed,
    /// Lost it on the way in: `Snapped` or `Slack`.
    Lost(Slip),
}

/// What the water is like for fishing just now, for anyone who asks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Water {
    /// Minutes a float usually sits before a bite.
    pub wait: Minute,
    /// The reasons, good first: "the tide is coming in".
    pub signs: Vec<&'static str>,
}

pub(super) fn venue(seed: u64, data: &Content) -> Option<(Id, Vec<Spot>)> {
    let room = data
        .rooms
        .iter()
        .position(|r| r.key == "reach-harbor" && r.outdoor)?;
    let r = &data.rooms[room];
    let ground = Ground::new(seed, data);
    // East of the pier, past where the swimmers go in, a rod's length apart.
    let spots: Vec<Spot> = (0..=16)
        .map(|k| r.x + 44. + 7. * f64::from(k))
        .filter_map(|x| stand(&ground, x, r.y))
        .take(STANDS)
        .collect();
    (!spots.is_empty()).then_some((room, spots))
}

/// A dry place to stand on the bank south of the harbor, and water deep
/// enough for a float within a cast of it.
fn stand(ground: &Ground, x: f64, start: f64) -> Option<Spot> {
    let level = geography::ground::SEA_LEVEL;
    let height = |y| ground.height(x, y);
    let wet = (0..=400)
        .map(|m| start + f64::from(m))
        .find(|&y| height(y) < level - 0.9)?;
    let dry = (1..=40)
        .map(|m| wet - f64::from(m))
        .find(|&y| height(y) >= level + 0.9)?;
    if dry < start || (0..=((dry - start) as i32)).any(|m| height(start + f64::from(m)) < level + 0.8)
    {
        return None;
    }
    let float = wet + 4.;
    (float - dry <= 40.).then_some(Spot {
        stand: [x, dry, height(dry)],
        float: [x, float, level],
    })
}

const HAIL: [(&str, &str); 6] = [
    ("Any luck?", "Ask me in an hour."),
    ("What are they taking?", "Whatever I am not using."),
    ("Catching anything?", "Patience, mostly."),
    ("Is that supper?", "It will be, if you stand a little further off."),
    ("Room for one more to watch?", "Watch all you like. Quietly."),
    ("They biting?", "They are thinking about it."),
];

const LANDED: [&str; 7] = [
    "There you are.",
    "Got you.",
    "Ha! Look at that.",
    "That's supper for somebody.",
    "Come on in, then.",
    "Worth the wait.",
    "Steady... there.",
];

const LANDED_BIG: [&str; 5] = [
    "Would you look at the size of that!",
    "Oh, you beauty.",
    "Nobody is going to believe this one.",
    "That is the biggest I have ever had on.",
    "My arms. Worth it.",
];

const CHEER: [&str; 6] = [
    "Nice one!",
    "That's a proper fish.",
    "You made that look easy.",
    "Save me a bowl of whatever that turns into.",
    "Well played.",
    "I saw the whole thing!",
];

const LOST: [&str; 6] = [
    "No, no, no...",
    "Gone.",
    "That one had my name on it.",
    "Ah, well. It earned that.",
    "Next time.",
    "I felt that one go.",
];

const LOST_BIG: [&str; 4] = [
    "That was the big one. That was the one.",
    "Did you see that? Tell me somebody saw that.",
    "It was as long as my arm, I swear.",
    "I'll be thinking about that fish all week.",
];

const CONSOLE: [&str; 5] = [
    "I saw it. It was huge.",
    "It will be bigger every time you tell it.",
    "Bad luck.",
    "It'll still be there tomorrow.",
    "You had it right up to the end.",
];

impl Sim {
    /// The shore stands, when the island has a harbor to fish beside.
    #[cfg(test)]
    fn angling_spots(&self) -> &[Spot] {
        self.angle_venue.as_ref().map_or(&[], |(_, spots)| spots)
    }

    /// Who is fishing the bank just now.
    pub fn anglers(&self) -> Vec<Id> {
        let Some((room, _)) = &self.angle_venue else {
            return vec![];
        };
        self.present[*room]
            .iter()
            .copied()
            .filter(|&j| self.get(j).angling.is_some())
            .collect()
    }

    fn cod(&self) -> Option<Id> {
        self.s.data.resources.iter().position(|r| r.key == "cod")
    }

    /// How the fishing is: the usual wait for a bite and why.
    pub fn fishing_water(&self) -> Water {
        let mut wait: f64 = 13.;
        let mut signs = vec![];
        let rising = self.tide_state() == crate::tides::TideState::Rising;
        if rising {
            wait *= 0.7;
            signs.push("the tide is coming in");
        }
        let sun = self.sun_altitude();
        if sun < -4. {
            wait *= 0.9;
            signs.push("the fish come in close after dark");
        } else if sun < 14. {
            wait *= 0.75;
            signs.push("the light is low");
        }
        let w = self.weather();
        if w.precip {
            wait *= 0.85;
            signs.push("rain is dimpling the water");
        }
        let plenty = crate::ecology::stock_of("cod")
            .map_or(100, |k| self.s.ecology.stock_abundance(k, self.ecology_doy()));
        if plenty >= 110 {
            wait *= 0.8;
            signs.push("the shoals are thick this season");
        } else if plenty < 80 {
            wait *= 1.4;
            signs.push("the shoals are thin this season");
        }
        if !rising {
            wait *= 1.15;
            signs.push("the tide is going out");
        }
        if w.wind_kmh >= 22 {
            wait *= 1.3;
            signs.push("the wind is chopping the water");
        }
        if sun > 40. {
            wait *= 1.15;
            signs.push("the sun is high and bright");
        }
        Water { wait: wait.round().max(3.) as Minute, signs }
    }

    /// Whether anyone on the bank needs a lantern to see their float.
    pub fn lantern_hour(&self) -> bool {
        self.sun_altitude() < -2.
    }

    fn likes_fishing(&self, i: Id) -> bool {
        self.s.data.people[i].likes == "fishing"
    }

    /// How sure a hand they are with a rod, out of 100.
    fn rod_skill(&self, i: Id) -> u32 {
        let log = &self.get(i).rod;
        (50 + if self.likes_fishing(i) { 22 } else { 0 } + log.landed.min(12) * 3 + log.outings.min(8))
            .min(92)
    }

    /// Why this resident could not go down with a rod just now whatever
    /// their mood, in plain words. None when they could.
    pub fn angle_bar(&self, i: Id) -> Option<String> {
        let Some((room, spots)) = self.angle_venue.as_ref() else {
            return Some("There is no shore to fish from.".into());
        };
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let now = self.s.clock.now;
        let w = self.weather();
        let free = self.free_daytime(i, now % 1440)
            || self
                .leisure_hour(i)
                .is_some_and(|from| (from..1200).contains(&(now % 1440)));
        let bar = if p.machine.is_some() {
            "Icons do not fish."
        } else if p.age < 12 {
            "Too young to be down at the water with a hook."
        } else if self.s.data.district(p.home) != self.s.data.district(*room) {
            "They live too far from the Reach shore."
        } else if a.angling.is_some() {
            "They are already fishing."
        } else if !a.creel.is_empty() {
            "They still have a catch to carry up to the kitchen."
        } else if self.sun_altitude() < -4. && !EVENING.contains(&(now % 1440)) {
            "It is the middle of the night."
        } else if w.wind_kmh >= 42 {
            "It is blowing too hard to cast."
        } else if w.celsius < -8 {
            "It is too cold to stand on the shore."
        } else if a.ill_until > now || self.clinic_recovery_pending(i) {
            "They are not well enough."
        } else if a.boat.is_some() {
            "They are out on the water already."
        } else if self.on_shift(i) {
            "They are at work."
        } else if !free {
            "They have no free hour just now."
        } else if a.hunger >= 300 {
            "They are too hungry to stand and wait for a fish."
        } else if a.fatigue >= 820 {
            "They are too tired."
        } else if self.anglers().len() >= spots.len() {
            "Every stand on the bank is taken."
        } else {
            return None;
        };
        Some(bar.into())
    }

    /// The harbor room and how much the outing appeals, when this resident
    /// could go down with a rod now.
    pub(super) fn angle_offer(&self, i: Id) -> Option<(Id, i32)> {
        let room = self.angle_venue.as_ref()?.0;
        if self.angle_bar(i).is_some() {
            return None;
        }
        let a = self.get(i);
        let now = self.s.clock.now;
        let keen = self.likes_fishing(i);
        if a.rod.last_day == Some(now / 1440)
            || a.hunger >= 190
            || a.fatigue >= 600
            || (self.weather().precip && !keen && a.rod.landed == 0)
        {
            return None;
        }
        // Not everyone owns the patience. A day's draw decides who feels
        // like it; those who love it feel like it most days.
        let whim = draw(self.s.seed, i, now / 1440 + 70901) % 100;
        let odds = if keen {
            95
        } else if a.rod.landed > 0 {
            65
        } else {
            45
        };
        if whim >= odds {
            return None;
        }
        let water = self.fishing_water();
        let appeal = if keen { 70 } else { 30 } + (13 - water.wait as i32) * 3;
        Some((room, appeal))
    }

    pub(super) fn start_angling(&mut self, i: Id, room: Id) {
        let Some((venue, spots)) = self.angle_venue.clone() else {
            self.start(i, Wait, room, 8);
            return;
        };
        if room != venue || self.angle_offer(i).is_none() {
            self.start(i, Wait, room, 8);
            return;
        }
        let taken: Vec<u8> = self
            .anglers()
            .iter()
            .filter_map(|&j| self.get(j).angling.map(|g| g.stand))
            .collect();
        let Some(stand) = (0..spots.len() as u8).find(|k| !taken.contains(k)) else {
            self.start(i, Wait, room, 8);
            return;
        };
        let now = self.s.clock.now;
        let name = self.name(i);
        let water = self.fishing_water();
        let because = water
            .signs
            .first()
            .filter(|_| water.wait < 13)
            .map_or(String::new(), |s| format!(" while {s}"));
        let event = self.log(
            i,
            SYSTEM,
            "went fishing",
            None,
            format!("{name} took a rod down to the shore beside Reach Harbor{because}."),
            Payload::Fishing,
            vec![],
        );
        let length = 65 + draw(self.s.seed, i, now + 70913) % 50;
        self.start(i, Wait, room, 1);
        let a = self.edit(i);
        a.rod.outings += 1;
        a.rod.last_day = Some(now / 1440);
        a.angling = Some(Angling {
            spot: spots[stand as usize],
            stand,
            phase: Phase::Cast,
            fish: None,
            reel: None,
            slip: None,
            until: now + length,
            casts: 1,
            landed: 0,
            lost: 0,
            snapped: 0,
            event,
        });
    }

    fn set_phase(&mut self, i: Id, mut g: Angling, phase: Phase, minutes: Minute) {
        g.phase = phase;
        if phase != Phase::Reel {
            g.reel = None;
        }
        let room = self.get(i).room;
        self.start(i, Wait, room, minutes);
        self.edit(i).angling = Some(g);
    }

    /// The next step of an outing whose current step just ended. False when
    /// the resident is free to choose again.
    pub(super) fn continue_angling(&mut self, i: Id) -> bool {
        let a = self.get(i);
        let Some(mut g) = a.angling else {
            return false;
        };
        let room = a.room;
        let now = self.s.clock.now;
        // Called away by something stronger than a float: the rod is left.
        if self.angle_venue.as_ref().map(|v| v.0) != Some(room) || a.act != Wait {
            self.edit(i).angling = None;
            return false;
        }
        match g.phase {
            Phase::Cast | Phase::Rig => {
                let usual = self.fishing_water().wait;
                // Half to half as long again as usual, one draw per cast.
                let spread = draw(self.s.seed, i, now + 70919) % 100;
                let wait = (usual * (50 + spread) / 100).max(2);
                if g.phase == Phase::Rig {
                    g.casts += 1;
                }
                self.set_phase(i, g, Phase::Wait, wait);
            }
            Phase::Wait => {
                let weary = self.get(i).hunger >= 330 || self.get(i).fatigue >= 880;
                if now >= g.until || weary || (self.sun_altitude() < -4. && !EVENING.contains(&(now % 1440))) {
                    self.set_phase(i, g, Phase::Pack, 2);
                } else {
                    g.fish = Some(Fish::at_cast(draw(self.s.seed, i, now + 70921)));
                    self.set_phase(i, g, Phase::Bite, 1);
                }
            }
            Phase::Bite => {
                let fish = g.fish.expect("a bite has a fish");
                let roll = (draw(self.s.seed, i, now + 70927) % 100) as u32;
                let skill = self.rod_skill(i);
                if roll < skill.saturating_sub(u32::from(fish.fight) / 6) {
                    self.hook(i, g, 1. - roll as f32 / skill as f32);
                } else {
                    let slip = if roll % 2 == 0 { Slip::Early } else { Slip::Late };
                    self.lose(i, g, slip);
                }
            }
            Phase::Reel => {
                let mut reel = g.reel.unwrap_or_else(|| self.start_reel(i, &g, 0.5));
                let result = reel.fish_for(1.);
                g.reel = Some(reel);
                match result {
                    Some(Play::Landed) => self.land(i, g),
                    Some(Play::Lost(slip)) => self.lose(i, g, slip),
                    None => self.set_phase(i, g, Phase::Reel, 1),
                }
            }
            Phase::Landed | Phase::Lost => {
                let snapped = g.slip == Some(Slip::Snapped);
                g.fish = None;
                g.slip = None;
                let done = usize::from(g.landed) >= ENOUGH || g.snapped >= 2 || now >= g.until;
                if done {
                    self.set_phase(i, g, Phase::Pack, 2);
                } else if snapped {
                    self.set_phase(i, g, Phase::Rig, RIG);
                } else {
                    g.casts += 1;
                    self.set_phase(i, g, Phase::Cast, 1);
                }
            }
            Phase::Pack => {
                self.pack_up(i, g);
                return false;
            }
        }
        true
    }

    fn start_reel(&self, i: Id, g: &Angling, set: f32) -> Reel {
        let kelp = fight::kelp_side(g.stand);
        let mut reel = Reel::new(&g.fish.expect("a fish to hook"), kelp, set);
        reel.resident(self.rod_skill(i));
        reel
    }

    fn hook(&mut self, i: Id, mut g: Angling, set: f32) {
        g.reel = Some(self.start_reel(i, &g, set));
        self.set_phase(i, g, Phase::Reel, 1);
    }

    /// Someone else on the bank or the harbor front, awake and at leisure
    /// to look, the closest friend first.
    fn onlooker(&self, i: Id) -> Option<Id> {
        let room = self.get(i).room;
        let now = self.s.clock.now;
        self.present[room]
            .iter()
            .copied()
            .filter(|&j| {
                let b = self.get(j);
                j != i
                    && self.s.data.people[j].machine.is_none()
                    && b.boat.is_none()
                    && b.act != Sleep
                    && b.act != Travel
                    && b.end > now
            })
            .max_by_key(|&j| {
                (
                    self.get(j).angling.is_some(),
                    self.get(i).bonds.get(&j).map_or(0, |b| b.trust),
                    std::cmp::Reverse(j),
                )
            })
    }

    fn pick<'a>(&self, i: Id, salt: u64, lines: &[&'a str]) -> &'a str {
        let turn = self.get(i).rod.landed + self.get(i).rod.lost;
        lines[((draw(self.s.seed, i, salt) + u64::from(turn)) % lines.len() as u64) as usize]
    }

    fn land(&mut self, i: Id, mut g: Angling) {
        let fish = g.fish.expect("a fish to land");
        let now = self.s.clock.now;
        let name = self.name(i);
        let best = self.get(i).rod.best;
        let record = best.is_some_and(|(b, _)| fish.grams > b.grams) && fish.grams >= 1200;
        // Most grown islanders have held a rod before the story starts.
        let maiden = self.get(i).rod.landed == 0
            && !self.likes_fishing(i)
            && (self.s.data.people[i].age < 20 || draw(self.s.seed, i, 70979) % 100 < 30);
        let mut detail = format!(
            "{name} landed {} from the shore beside Reach Harbor",
            fish.words()
        );
        if maiden {
            detail.push_str(", the first fish they ever caught on a rod");
        } else if record {
            detail.push_str(", the biggest they have ever landed");
        }
        detail.push('.');
        let close_call = match g.reel {
            Some(r) if r.caught_in_weed && !r.in_kelp() => Some((
                " The line came free of the kelp just in time.",
                "For a minute there I was bringing in the whole kelp bed.",
            )),
            Some(r) if r.turns >= 2 => Some((
                " Twice the fish ran and twice the rod turned it back.",
                "That second run nearly had me.",
            )),
            _ => None,
        };
        if let Some((story, _)) = close_call {
            detail.push_str(story);
        }
        let watcher = self.onlooker(i);
        let notable = fish.big() || record || maiden;
        let event = self.log(
            i,
            SYSTEM,
            if notable { "landed a big one" } else { "landed a fish" },
            watcher.filter(|_| notable),
            detail,
            Payload::Fishing,
            vec![g.event],
        );
        let mut said = vec![Line {
            who: i,
            text: close_call.map_or_else(
                || self.pick(i, 70949, if fish.big() { &LANDED_BIG } else { &LANDED }),
                |(_, line)| line,
            ).to_string(),
        }];
        if let Some(j) = watcher.filter(|_| notable) {
            said.push(Line { who: j, text: self.pick(j, 70951, &CHEER).to_string() });
            let me = first(&name).to_string();
            self.remember(j, event, format!("I watched {me} land {}.", fish.words()));
            for (x, y) in [(i, j), (j, i)] {
                let bond = self.edit(x).bonds.entry(y).or_default();
                bond.familiar += 1;
                bond.trust = (bond.trust + 1).min(40);
                if bond.cause == 0 {
                    bond.cause = event;
                }
            }
        }
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        if notable {
            self.remember(i, event, format!("I landed {} off the shore.", fish.words()));
        }
        g.landed += 1;
        g.slip = None;
        let a = self.edit(i);
        a.rod.landed += 1;
        if best.is_none_or(|(b, _)| fish.grams > b.grams) {
            a.rod.best = Some((fish, now));
        }
        a.creel.push(fish);
        a.creel_at = now;
        a.mood = (a.mood + if fish.big() { 14 } else { 6 }).min(100);
        a.emotion += if fish.big() { 8 } else { 3 };
        self.set_phase(i, g, Phase::Landed, 2);
    }

    fn lose(&mut self, i: Id, mut g: Angling, slip: Slip) {
        let fish = g.fish.expect("a fish to lose");
        let now = self.s.clock.now;
        let felt = matches!(slip, Slip::Snapped | Slip::Slack);
        g.lost += u8::from(felt);
        g.slip = Some(slip);
        g.snapped += u8::from(slip == Slip::Snapped);
        self.edit(i).rod.lost += u32::from(felt);
        let ending = if slip == Slip::Snapped && g.reel.is_some_and(|r| r.in_kelp()) {
            "lost the line in the kelp"
        } else {
            slip.tail()
        };
        // A missed nibble is fishing. A good fish felt on the line and lost
        // is something to tell.
        if felt && fish.big() {
            let name = self.name(i);
            let watcher = self.onlooker(i);
            let event = self.log(
                i,
                SYSTEM,
                "lost a big one",
                watcher,
                format!(
                    "{name} had {} on beside Reach Harbor and {}.",
                    fish.words(),
                    ending
                ),
                Payload::Fishing,
                vec![g.event],
            );
            let mut said = vec![Line { who: i, text: self.pick(i, 70957, &LOST_BIG).to_string() }];
            if let Some(j) = watcher {
                said.push(Line { who: j, text: self.pick(j, 70963, &CONSOLE).to_string() });
            }
            if let Some(e) = self.s.event_mut(event) {
                e.said = said;
            }
            self.remember(
                i,
                event,
                format!("I lost {} off the shore. I {}.", fish.words(), ending),
            );
            let a = self.edit(i);
            a.mood = (a.mood - 6).max(0);
            if a.rod.away.is_none_or(|(b, _)| fish.grams > b.grams) {
                a.rod.away = Some((fish, now));
            }
        } else if felt {
            let name = self.name(i);
            let event = self.log(
                i,
                SYSTEM,
                "lost a fish",
                None,
                format!(
                    "{name} had a fish on beside Reach Harbor and {}.",
                    ending
                ),
                Payload::Fishing,
                vec![g.event],
            );
            let text = self.pick(i, 70957, &LOST).to_string();
            if let Some(e) = self.s.event_mut(event) {
                e.said = vec![Line { who: i, text }];
            }
        }
        self.set_phase(i, g, Phase::Lost, if felt { 2 } else { 1 });
    }

    fn pack_up(&mut self, i: Id, g: Angling) {
        let name = self.name(i);
        let creel = self.get(i).creel.clone();
        let got = usize::from(g.landed).min(creel.len());
        let mine = &creel[creel.len() - got..];
        let detail = if mine.is_empty() {
            match g.lost {
                0 => format!("{name} wound in with nothing; not one bite came to anything."),
                1 => format!("{name} wound in with nothing; the only one they had on got away."),
                n => format!("{name} wound in with nothing; {} got away.", count(n.into())),
            }
        } else {
            let grams: u32 = mine.iter().map(|f| f.grams).sum();
            let mut s = format!("{name} wound in with {} in the creel", tally(mine));
            if mine.len() > 1 {
                s.push_str(&format!(", {} in all", weight(grams)));
            }
            if g.lost > 0 {
                s.push_str(&format!("; {} got away", count(g.lost.into())));
            }
            s.push('.');
            s
        };
        let watcher = self.onlooker(i).filter(|&j| self.get(j).angling.is_none());
        let event = self.log(i, SYSTEM, "packed up", watcher, detail, Payload::Fishing, vec![g.event]);
        if let Some(j) = watcher {
            let (ask, answer) = HAIL[(draw(self.s.seed, i, self.s.clock.now + 70969) % 6) as usize];
            let answer = if mine.is_empty() {
                match g.lost {
                    0 => "Not a touch all afternoon.".to_string(),
                    _ => "The ones that got away were enormous. Naturally.".to_string(),
                }
            } else if ask == "Is that supper?" {
                format!("{}. Come by the café later.", capital(&tally(mine)))
            } else if got == 1 {
                format!("One. {}.", capital(&mine[0].words()))
            } else {
                let _ = answer;
                format!("{}. They'll be in the pot tonight.", capital(&tally(mine)))
            };
            let ask = if ask == "Is that supper?" && mine.is_empty() {
                "Any luck?"
            } else {
                ask
            };
            if let Some(e) = self.s.event_mut(event) {
                e.said = vec![
                    Line { who: j, text: ask.to_string() },
                    Line { who: i, text: answer },
                ];
            }
            self.edit(i).last_chat = self.s.clock.now;
        }
        let a = self.edit(i);
        a.angling = None;
        if mine.is_empty() {
            a.mood = (a.mood + 2).min(100);
        }
    }

    /// Where a creel goes: the kitchen the island's cod is landed for.
    pub(super) fn creel_goal(&self, i: Id) -> Option<Id> {
        let a = self.get(i);
        if a.creel.is_empty() || a.angling.is_some() {
            return None;
        }
        self.s.data.resources[self.cod()?].destination_room
    }

    /// At the kitchen door with the creel: the fish join the day's catch.
    pub(super) fn land_creel(&mut self, i: Id, room: Id) {
        let creel = std::mem::take(&mut self.edit(i).creel);
        let Some(j) = self.cod().filter(|_| !creel.is_empty()) else {
            self.start(i, Wait, room, 3);
            return;
        };
        let grams: u32 = creel.iter().map(|f| f.grams).sum();
        let kg = ((grams as usize + 500) / 1000).max(1);
        let name = self.name(i);
        let place = self.s.data.rooms[room].name.clone();
        self.s.ecology.taken += kg as u32;
        let r = &mut self.s.resources[j];
        r.source = r.source.saturating_sub(kg);
        if let Some(service) = self.s.data.resources[j].service {
            self.s.stock[service] += kg;
        } else {
            self.s.resources[j].gathered += kg;
        }
        self.s.stats.harvested[j] += kg;
        let site = self.s.data.resources[j].site;
        let event = self.log(
            i,
            SYSTEM,
            "brought in",
            None,
            if creel.len() > 1 {
                format!(
                    "{name} carried {} up from the shore to the {place} kitchen, {} of fish caught on a rod.",
                    tally(&creel),
                    weight(grams)
                )
            } else {
                format!(
                    "{name} carried {} up from the shore to the {place} kitchen, caught on a rod.",
                    tally(&creel)
                )
            },
            Payload::Harvest {
                site,
                resource: Some(j),
                kg,
                destination: Some(room),
                tool: None,
                uses_remaining: None,
                tool_container: None,
                boat: None,
            },
            vec![],
        );
        self.note_landing(i, j, kg, event);
        self.remember(i, event, format!("I brought {} to {place}.", tally(&creel)));
        self.edit(i).mood = (self.get(i).mood + 4).min(100);
        self.start(i, Wait, room, 4);
    }

    /// A creel left too long goes home with whoever caught it.
    pub(super) fn update_creels(&mut self) {
        let now = self.s.clock.now;
        if now % 30 != 0 {
            return;
        }
        for i in 0..self.s.data.people.len() {
            let a = self.get(i);
            if a.creel.is_empty() || a.angling.is_some() || now < a.creel_at + KEEPS {
                continue;
            }
            let creel = std::mem::take(&mut self.edit(i).creel);
            let name = self.name(i);
            self.log(
                i,
                SYSTEM,
                "kept the catch",
                None,
                format!(
                    "{name} never got the catch up to the kitchen, and took {} home instead.",
                    tally(&creel)
                ),
                Payload::Fishing,
                vec![],
            );
        }
    }
}

fn count(n: usize) -> String {
    match n {
        1 => "one".into(),
        2 => "two".into(),
        3 => "three".into(),
        4 => "four".into(),
        5 => "five".into(),
        n => n.to_string(),
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// "a 1.4 kg cod", "two rock greenling and a 2.3 kg cod".
pub fn tally(fish: &[Fish]) -> String {
    let mut groups: Vec<(Kind, Vec<u32>)> = vec![];
    for f in fish {
        match groups.iter_mut().find(|(k, _)| *k == f.kind) {
            Some((_, w)) => w.push(f.grams),
            None => groups.push((f.kind, vec![f.grams])),
        }
    }
    let parts: Vec<String> = groups
        .iter()
        .map(|(kind, w)| {
            if w.len() == 1 {
                format!("{} {}", sized(w[0]), kind.name())
            } else {
                format!("{} {}", count(w.len()), kind.name())
            }
        })
        .collect();
    match parts.len() {
        0 => "nothing".into(),
        1 => parts[0].clone(),
        n => format!("{} and {}", parts[..n - 1].join(", "), parts[n - 1]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fish_are_plausible() {
        let mut kinds = std::collections::BTreeMap::new();
        for k in 0..4000u64 {
            let f = Fish::at_cast(draw(7, 3, k));
            let (lo, hi) = f.kind.range();
            assert!((lo..=hi).contains(&f.grams), "{f:?}");
            assert!((5..=95).contains(&f.fight));
            *kinds.entry(f.kind.name()).or_insert(0) += 1;
        }
        assert_eq!(kinds.len(), 6);
        assert!(kinds["cod"] < kinds["rock greenling"]);
    }

    #[test]
    fn words() {
        let f = |kind, grams| Fish { kind, grams, fight: 20, seed: 0 };
        assert_eq!(weight(450), "450 g");
        assert_eq!(weight(2340), "2.3 kg");
        assert_eq!(
            tally(&[f(Kind::Greenling, 500), f(Kind::Cod, 2300), f(Kind::Greenling, 700)]),
            "two rock greenling and a 2.3 kg cod"
        );
        assert_eq!(tally(&[f(Kind::Char, 860)]), "an 860 g sea-run char");
    }

    /// Reading aid: every outing of eight days on five seeds.
    #[test]
    #[ignore]
    fn outings() {
        for seed in [42, 3, 5, 7, 11] {
            let mut sim = Sim::new(seed, crate::ISLAND);
            let mut seen = 0;
            let mut offered = 0;
            let mut gates = std::collections::BTreeMap::new();
            let (mut out, mut fish, mut big, mut lost, mut brought, mut kept, mut pots) =
                (0, 0, 0, 0, 0, 0, 0);
            while sim.s.clock.now < 8 * 1440 {
                sim.advance(sim.s.clock.now + 30);
                for i in 0..sim.s.data.people.len() {
                    let why = sim.angle_bar(i).unwrap_or_else(|| "open".into());
                    *gates.entry(why).or_insert(0usize) += 1;
                }
                offered += (0..sim.s.data.people.len())
                    .filter(|&i| sim.angle_offer(i).is_some())
                    .count();
                for e in sim.s.events.iter().filter(|e| e.id > seen) {
                    if e.system == SYSTEM {
                        match e.kind.as_str() {
                            "went fishing" => out += 1,
                            "landed a fish" => fish += 1,
                            "landed a big one" => {
                                fish += 1;
                                big += 1
                            }
                            "lost a fish" | "lost a big one" => lost += 1,
                            "brought in" => brought += 1,
                            "kept the catch" => kept += 1,
                            _ => {}
                        }
                        if seed == 42 {
                            println!(
                                "d{} {:02}:{:02} [{}] {}",
                                e.time / 1440,
                                e.time % 1440 / 60,
                                e.time % 60,
                                e.kind,
                                e.detail
                            );
                            for l in &e.said {
                                println!("      {}: \"{}\"", sim.name(l.who), l.text);
                            }
                        }
                    }
                    if e.system == "kitchen" && e.kind == "pot on" && e.detail.contains("brought in")
                    {
                        pots += 1;
                        if seed == 42 {
                            println!("d{} POT {}", e.time / 1440, e.detail);
                        }
                    }
                }
                seen = sim.s.events.back().map_or(seen, |e| e.id);
            }
            println!(
                "seed {seed}: {} stands; gates {gates:?}; {offered} offers at half-hour looks, {out} outings, {fish} landed ({big} notable), {lost} felt and lost, {brought} creels brought in, {kept} kept, {pots} pots from a named catch, audit {:?}",
                sim.angling_spots().len(),
                sim.audit()
            );
        }
    }
}
