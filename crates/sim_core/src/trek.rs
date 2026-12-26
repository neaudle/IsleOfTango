//! Trips together: a night away at a far place, from the idea to the walk home.
//!
//! Midweek somebody gets an idea: the Hot Springs, the old gun battery, the
//! top of Needle Peak. They ask the friends they happen to be standing next
//! to, and each friend answers for themselves: yes; yes if a rope comes too;
//! not there but somewhere else; or no, with the true reason (a cold, a
//! promise to someone, a child at home, the forecast, a person already going).
//! The evening before, the one whose idea it was packs. What a party can carry
//! is limited, so a tent, a stove, a rope, a lamp, a mending kit, a tarp, a
//! handline and food are weighed against each other and against room to bring
//! something home.
//!
//! On the morning they meet, wait a while for whoever is late, and walk. On
//! the trail the weather and the ground have their say, and what was packed
//! decides how that goes. They spend the afternoon, camp, sleep, and walk
//! home. Someone who turns an ankle may be strapped up and walked out slowly,
//! or wait while another goes for help, or wait to be missed; then people
//! from the settlement come up for them.
//!
//! Every trip is kept as a [`Trek`] in `State::treks`, with what happened in
//! plain sentences. The observer can put a word in the ear of whoever leads
//! ([`Sim::trek_advise`]); it is weighed like anyone's advice and may be
//! refused.
use super::*;
use crate::dialogue::Line;
use crate::kitchen::clock;
use std::fmt::Write;

mod camp;
pub use camp::{Camp, Cover, PITCHING, Scene};

/// Every event of a trip is logged under this system.
pub const SYSTEM: &str = "journey";
/// How many trips the island remembers.
const KEPT: usize = 48;
/// The most who go together.
const PARTY: usize = 4;
/// How long those who came wait for those who did not.
const LATE: Minute = 30;
/// What one pair of shoulders carries without being slowed.
const FAIR_LOAD: u32 = 9;
/// What one pair of shoulders carries at all, in half units.
const FULL_LOAD: u32 = 12;

/// Something that can be packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Gear {
    Tent,
    Stove,
    Rope,
    Lamp,
    Kit,
    Tarp,
    Handline,
}

impl Gear {
    pub const ALL: [Gear; 7] = [
        Gear::Tent,
        Gear::Stove,
        Gear::Kit,
        Gear::Lamp,
        Gear::Tarp,
        Gear::Rope,
        Gear::Handline,
    ];

    /// As it is named in a sentence.
    pub fn name(self) -> &'static str {
        match self {
            Gear::Tent => "the tent",
            Gear::Stove => "the stove",
            Gear::Rope => "a rope",
            Gear::Lamp => "a lamp",
            Gear::Kit => "the mending kit",
            Gear::Tarp => "a tarp",
            Gear::Handline => "a handline",
        }
    }

    /// One or two words for a button.
    pub fn label(self) -> &'static str {
        match self {
            Gear::Tent => "Tent",
            Gear::Stove => "Stove",
            Gear::Rope => "Rope",
            Gear::Lamp => "Lamp",
            Gear::Kit => "Mending kit",
            Gear::Tarp => "Tarp",
            Gear::Handline => "Handline",
        }
    }

    /// What it is for, for whoever is deciding.
    pub fn purpose(self) -> &'static str {
        match self {
            Gear::Tent => "a dry night in any weather",
            Gear::Stove => "a hot supper",
            Gear::Rope => "a safe crossing when the burn is high",
            Gear::Lamp => "walking after dark and finding the trail in fog",
            Gear::Kit => "strapping an ankle, mending a strap",
            Gear::Tarp => "somewhere to sit out the rain",
            Gear::Handline => "fresh fish where there is water",
        }
    }

    /// Weight in half units of a load.
    pub fn weight(self) -> u32 {
        match self {
            Gear::Tent => 8,
            Gear::Stove => 4,
            Gear::Rope => 4,
            Gear::Lamp => 2,
            Gear::Kit => 2,
            Gear::Tarp => 3,
            Gear::Handline => 1,
        }
    }
}

/// What the observer can suggest to whoever leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Advice {
    /// Before packing: take this.
    Bring(Gear),
    /// Before packing: leave this.
    Leave(Gear),
    /// When someone is hurt: send one for help.
    FetchHelp,
    /// When someone is hurt or the wind is up: stay where you are.
    SitTight,
    /// When someone is hurt or the wind is up: walk out.
    WalkOut,
}

impl Advice {
    pub fn words(self) -> String {
        match self {
            Advice::Bring(g) => format!("take {}", g.name()),
            Advice::Leave(g) => format!("leave {} behind", g.name()),
            Advice::FetchHelp => "send someone for help".into(),
            Advice::SitTight => "stay put".into(),
            Advice::WalkOut => "walk out".into(),
        }
    }
}

/// What a far place is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Soak,
    Summit,
    Lake,
    Shore,
    Rocks,
    Ruins,
}

/// A far place worth a night: its room key, why someone wants to go, what
/// the afternoon there is like, what is to be found out about it, and what
/// can be carried home from it.
struct Spot {
    key: &'static str,
    kind: Kind,
    wish: &'static str,
    afternoon: &'static str,
    lore: [&'static str; 3],
    haul: Option<&'static str>,
    /// Scree and height: ankles and wind.
    steep: bool,
    /// A roof already stands there.
    roof: bool,
}

const SPOTS: &[Spot] = &[
    Spot {
        key: crate::thermal::SPRINGS_ROOM,
        kind: Kind::Soak,
        wish: "wanted a long soak at the Hot Springs",
        afternoon: "They had the top pool to themselves and stayed in until their fingers wrinkled.",
        lore: [
            "The changing hut is the end of an old military hut, and someone long ago painted a fox on its door.",
            "Below the bottom pool the stream runs warm for a hundred paces, and the grass there stays green into the snow.",
            "Names and dates are scratched into the bench by the middle pool, the oldest too worn to read.",
        ],
        haul: None,
        steep: false,
        roof: true,
    },
    Spot {
        key: "outpost-needle-peak",
        kind: Kind::Summit,
        wish: "wanted to stand on Needle Peak and see the whole island at once",
        afternoon: "From the top the settlements were no bigger than crumbs, and the surf drew a white line right round the island.",
        lore: [
            "A cairn on the summit holds a tin with a notebook in it. They read every name and added their own.",
            "A ring of rusted bolts in the rock is all that is left of a lookout post.",
            "On the north side old snow lies in the gullies all year, grey with blown grit.",
        ],
        haul: None,
        steep: true,
        roof: false,
    },
    Spot {
        key: "outpost-crater-lake",
        kind: Kind::Lake,
        wish: "wanted to camp by Crater Lake",
        afternoon: "The lake lay flat and dark in its bowl and threw their voices back at them.",
        lore: [
            "An upturned boat lies in the grass on the east shore, too heavy to have been carried up by anyone sensible.",
            "At one corner the water is warm, where bubbles come up through the gravel.",
            "Somebody built a stone windbreak there years ago, and every party since has added a course. They added theirs.",
        ],
        haul: Some("a can of crowberries"),
        steep: true,
        roof: false,
    },
    Spot {
        key: "outpost-west-stack",
        kind: Kind::Shore,
        wish: "wanted to see the birds on West Stack",
        afternoon: "They lay in the grass at the cliff edge and watched the birds come and go from the stack.",
        lore: [
            "The stack is white with birds from top to tide line, and the noise of it carries a mile inland.",
            "A rusted winch stands above the landing, its cable long gone.",
            "Burrows riddle the turf at the cliff top, and it gives underfoot like a mattress.",
        ],
        haul: Some("a bag of gulls' eggs"),
        steep: false,
        roof: false,
    },
    Spot {
        key: "outpost-south-shoals",
        kind: Kind::Shore,
        wish: "wanted a night on the beach at South Shoals",
        afternoon: "At low water they walked out over the shoals turning stones.",
        lore: [
            "The ribs of a wooden boat stand out of the sand there at low water.",
            "Glass floats still wash in after a southerly, green and thick as bottle ends.",
            "Seals haul out on the far bar and watch anyone who watches them.",
        ],
        haul: Some("a sack of mussels"),
        steep: false,
        roof: false,
    },
    Spot {
        key: "outpost-basalt-cut",
        kind: Kind::Rocks,
        wish: "wanted to walk through Basalt Cut",
        afternoon: "They walked the length of the cut between columns as regular as organ pipes.",
        lore: [
            "Drill holes run in a line along one wall, where somebody once meant to quarry it.",
            "The cut holds the cold: there was old snow in the bottom of it.",
            "Halfway along, a spring comes out of the wall and vanishes into the scree.",
        ],
        haul: None,
        steep: true,
        roof: false,
    },
    Spot {
        key: "outpost-cape-gun-battery",
        kind: Kind::Ruins,
        wish: "had wondered for years what was left of the gun battery on the Cape",
        afternoon: "They went through the gun pits one by one.",
        lore: [
            "Turf has grown over the rails the shells once ran on, and sheep shelter in the pits.",
            "A stencilled arrow on the concrete still points to a shelter that fell in long ago.",
            "In the lee of the last pit somebody keeps a neat woodpile and a kettle. They never saw who.",
        ],
        haul: Some("a length of good copper cable"),
        steep: false,
        roof: true,
    },
    Spot {
        key: "outpost-radar-mast-hill",
        kind: Kind::Ruins,
        wish: "wanted to climb to the old mast on Radar Mast Hill",
        afternoon: "They ate on the concrete floor of the mast hut with the whole west coast below them.",
        lore: [
            "The mast lies where it fell, and its stays have been coiled and hung up tidily by someone.",
            "The hut floor still has the bolt holes of the equipment racks, in rows.",
            "From the hill the freighter can be seen an hour before it reaches harbor.",
        ],
        haul: Some("a coil of wire rope"),
        steep: true,
        roof: false,
    },
    Spot {
        key: "outpost-magazine-tunnels",
        kind: Kind::Ruins,
        wish: "wanted to see how far back the Magazine Tunnels go",
        afternoon: "They went in as far as the daylight reached, and a little further.",
        lore: [
            "The tunnels breathe: cold air comes out of them on a warm day.",
            "A number is painted over each bay, and one bay is bricked up.",
            "Somebody has stored potatoes in the first bay, in neat sacks, not long ago.",
        ],
        haul: Some("an armful of sound timber"),
        steep: false,
        roof: true,
    },
    Spot {
        key: "outpost-old-airstrip",
        kind: Kind::Ruins,
        wish: "wanted to walk the Old Airstrip from end to end",
        afternoon: "They paced the strip from one end to the other, arguing about how long it was.",
        lore: [
            "Lupins have split the surface into plates, and each plate has its own puddle.",
            "A windsock frame still turns on its post with nothing on it.",
            "At the far end the tail of an aeroplane stands in the grass, and the gulls use it.",
        ],
        haul: Some("a sheet of aluminium"),
        steep: false,
        roof: false,
    },
    Spot {
        key: "outpost-south-pillbox-line",
        kind: Kind::Ruins,
        wish: "wanted to follow the pillbox line along the south shore",
        afternoon: "They walked the line from the first pillbox to where the sea has taken the last two.",
        lore: [
            "Each pillbox looks at the next along the shore, like people in a queue.",
            "One has a door hung on rope hinges and a bunk inside, swept clean.",
            "Initials and a date were cut into the concrete of the third while it was still wet.",
        ],
        haul: Some("a net float and a good length of line"),
        steep: false,
        roof: true,
    },
    Spot {
        key: "outpost-ribbon-beds",
        kind: Kind::Shore,
        wish: "wanted a night on the shore above the Ribbon Beds",
        afternoon: "They sat on the shingle and watched the swell pass under the kelp without breaking.",
        lore: [
            "The kelp lies so thick there that a gull can stand on it.",
            "Drying racks stand above the tide line, grey with age and still in use.",
            "A row of stones marks where somebody hauls a boat up, though no boat was there.",
        ],
        haul: Some("a bundle of dried kelp"),
        steep: false,
        roof: false,
    },
    Spot {
        key: "mast-yard",
        kind: Kind::Shore,
        wish: "wanted to walk over to Mast Landing and see who lives out there",
        afternoon: "They were given soup at the landing kitchen and shown round the old magazines.",
        lore: [
            "One magazine is lit violet day and night, and green leaves grow in it in trays; the next is shut, and the third was bricked up before anyone now living came.",
            "Two rusted rails run from the yard down into the sand, where the mast for the hill was hauled ashore a length at a time.",
            "The relay keeper logs the hour the freighter shows off the west coast, and has every one written down since the old mast fell.",
        ],
        haul: Some("a crate of bunker greens"),
        steep: false,
        roof: true,
    },
];

fn spot(key: &str) -> Option<&'static Spot> {
    SPOTS.iter().find(|s| s.key == key)
}

/// Why a friend said no.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum No {
    Ill,
    Promised(Id),
    Going(Id),
    Feud(Id),
    Child,
    Forecast,
    Tired,
    NotKeen,
    /// They asked for something to be packed and were refused.
    Unheard(Gear),
    /// They wanted another place and the asker would not change.
    Elsewhere(Id),
}

/// What a friend answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reply {
    Yes,
    /// Yes, and this is packed because they asked.
    YesWith(Gear),
    /// Yes, and the whole trip now goes to the place they named.
    Moved(Id),
    No(No),
}

/// How far a trip has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Planning,
    Muster,
    Out,
    There,
    Night,
    /// Held at the far place: someone hurt, or the weather.
    Held,
    Back,
    Done,
}

/// How it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    /// Came home under their own power.
    Home,
    /// Came home with the people who went up for them.
    Fetched,
    /// Never left: nobody would come, or the weather, or the asker fell ill.
    Shelved,
}

/// People who went up for a party that did not come down.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Search {
    pub by: Id,
    pub raised: Minute,
    pub who: Vec<Id>,
    pub set_out: Minute,
    #[serde(default)]
    pub walking: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<Minute>,
}

/// One trip and what came of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trek {
    pub serial: u32,
    pub made: Minute,
    /// Whose idea it was.
    pub leader: Id,
    /// A friend the trip is meant to cheer up, if that is why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cheer: Option<Id>,
    /// Everyone going, the asker first.
    pub party: Vec<Id>,
    /// Friends the asker means to ask, best first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wanted: Vec<Id>,
    pub asked: Vec<(Id, Reply)>,
    /// The far place.
    pub place: Id,
    /// Where they meet and where they come home to.
    pub muster: Id,
    pub leave: Minute,
    pub stage: Stage,
    /// Gear a friend made a condition of coming.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub must: Vec<Gear>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pack: Vec<Gear>,
    /// Meals carried, each enough for the whole party.
    #[serde(default)]
    pub meals: u8,
    #[serde(default)]
    pub packed: bool,
    /// Whoever cannot walk properly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hurt: Option<Id>,
    /// The one sent down for help.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<Search>,
    /// What the observer suggested, and whether it was taken.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub advice: Vec<(Minute, Advice, bool)>,
    /// What went wrong, counted, for how the homecoming is told.
    #[serde(default)]
    pub trouble: u8,
    /// What they brought down, when there was room for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub haul: Option<String>,
    /// Two who fell out at the camp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<(Id, Id)>,
    /// Beats already told at the far place, and on each walk.
    #[serde(default)]
    beats: u16,
    /// When the stage began.
    #[serde(default)]
    since: Minute,
    #[serde(default)]
    next: Minute,
    /// When the trip is next looked at.
    #[serde(default)]
    tick: Minute,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<(Minute, End)>,
    /// What happened, in order, in plain sentences.
    pub steps: Vec<(Minute, String)>,
    /// The kind of each step, in step with `steps`.
    #[serde(default)]
    pub marks: Vec<String>,
    /// The events that wrote them.
    pub events: Vec<u64>,
}

impl Trek {
    /// Whether anyone is out on it now.
    pub fn under_way(&self) -> bool {
        !matches!(self.stage, Stage::Planning | Stage::Done)
    }

    pub fn has(&self, g: Gear) -> bool {
        self.pack.contains(&g)
    }

    /// The load on each pair of shoulders, in half units.
    pub fn load(&self) -> u32 {
        let n = self.party.len().max(1) as u32;
        let gear: u32 = self.pack.iter().map(|g| g.weight()).sum();
        (gear + u32::from(self.meals) * n).div_ceil(n)
    }

    pub fn heavy(&self) -> bool {
        self.load() > FAIR_LOAD
    }

    /// One line for a list: who, where and how far along.
    pub fn summary(&self, sim: &Sim) -> String {
        let place = sim.trek_place(self.place);
        let who = sim.trek_names(&self.party);
        match self.stage {
            Stage::Planning => format!(
                "{who} {} planning a night at {place}",
                if self.party.len() == 1 { "is" } else { "are" }
            ),
            Stage::Muster => format!("{who}: meeting to leave for {place}"),
            Stage::Out => format!("{who}: on the way to {place}"),
            Stage::There => format!("{who}: at {place}"),
            Stage::Night => format!("{who}: camped at {place}"),
            Stage::Held => format!("{who}: held up at {place}"),
            Stage::Back => format!("{who}: walking home from {place}"),
            Stage::Done => match self.end {
                Some((_, End::Shelved)) => format!("{who}: a night at {place} that never happened"),
                Some((_, End::Fetched)) => format!(
                    "{who} {} fetched down from {place}",
                    if self.party.len() == 1 { "was" } else { "were" }
                ),
                _ => format!("{who}: a night at {place}"),
            },
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Treks {
    #[serde(default)]
    pub made: VecDeque<Trek>,
    #[serde(default)]
    serial: u32,
    /// Everyone a trip has hold of right now, by the trip.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    of: BTreeMap<Id, u32>,
    /// The day ideas were last had.
    #[serde(default)]
    idea_day: u64,
    /// Far places each resident has slept at: they know the way.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    been: BTreeSet<(Id, Id)>,
    /// The last trip each resident led.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    led: BTreeMap<Id, Minute>,
    /// Test rig: 1 forces a turned ankle, 2 forbids the kit and the clever
    /// splint, 4 keeps anyone from going down for help.
    #[serde(skip)]
    pub(crate) rig: u8,
}

impl State {
    /// The far place a resident is camped at tonight, where they may sleep.
    pub(super) fn camp_sleep_room(&self, i: Id) -> Option<Id> {
        let serial = self.treks.of.get(&i)?;
        let t = self.treks.made.iter().rev().find(|t| t.serial == *serial)?;
        matches!(t.stage, Stage::There | Stage::Night | Stage::Held).then_some(t.place)
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn number(n: usize) -> &'static str {
    ["no", "one", "two", "three", "four", "five", "six"]
        .get(n)
        .copied()
        .unwrap_or("several")
}

impl Sim {
    /// Every trip the island remembers, oldest first.
    pub fn treks(&self) -> &VecDeque<Trek> {
        &self.s.treks.made
    }

    /// The trip that has hold of this resident now.
    pub fn trek_of(&self, i: Id) -> Option<&Trek> {
        let serial = *self.s.treks.of.get(&i)?;
        self.trek(serial)
    }

    pub fn trek(&self, serial: u32) -> Option<&Trek> {
        self.s.treks.made.iter().rev().find(|t| t.serial == serial)
    }

    fn trek_mut(&mut self, serial: u32) -> Option<&mut Trek> {
        self.s
            .treks
            .made
            .iter_mut()
            .rev()
            .find(|t| t.serial == serial)
    }

    /// "Kira Dunn, Niko Reed and Oona Baird".
    pub fn trek_names(&self, who: &[Id]) -> String {
        list(&who.iter().map(|&i| self.name(i)).collect::<Vec<_>>())
    }

    /// What a far place is called inside a sentence: "the Hot Springs".
    pub fn trek_place(&self, room: Id) -> String {
        let r = &self.s.data.rooms[room];
        match r.key.as_str() {
            crate::thermal::SPRINGS_ROOM
            | "outpost-magazine-tunnels"
            | "outpost-old-airstrip"
            | "outpost-south-pillbox-line"
            | "outpost-ribbon-beds" => format!("the {}", r.name),
            "mast-yard" => "Mast Landing".into(),
            _ => r.spoken(),
        }
    }

    fn trek_spot(&self, room: Id) -> &'static Spot {
        spot(&self.s.data.rooms[room].key).unwrap_or(&SPOTS[0])
    }

    fn trek_draw(&self, serial: u32, salt: u64) -> u64 {
        draw(self.s.seed, serial as usize * 131 + 17, 90_000 + salt)
    }

    /// 0 to 100: how much a night out of doors appeals.
    fn trek_keen(&self, i: Id) -> i32 {
        let p = &self.s.data.people[i];
        let outdoors = matches!(
            p.likes.as_str(),
            "hiking"
                | "walks"
                | "birding"
                | "fishing"
                | "rowing"
                | "sailing"
                | "swimming"
                | "kites"
                | "sketching"
                | "painting"
                | "gardening"
        );
        // Someone who has been wanting a night out says yes to one (`wishes.rs`).
        let wished = self.wish(i).is_some_and(|w| w.want == crate::wishes::Want::NightOut);
        ((draw(self.s.seed, i, 7711) % 60) as i32
            + if outdoors { 25 } else { 0 }
            + if wished { 30 } else { 0 }
            + p.social / 6)
            .clamp(0, 100)
    }

    /// 0 to 100: how much they would rather be safe than sorry.
    fn trek_caution(&self, i: Id) -> i32 {
        let p = &self.s.data.people[i];
        (p.duty / 3 + (draw(self.s.seed, i, 7712) % 70) as i32).clamp(0, 100)
    }

    fn may_trek(&self, i: Id) -> bool {
        self.active_resident(i)
            .is_some_and(|p| p.machine.is_none() && p.born_at.is_none() && p.age >= 16)
            && self.get(i).ill_until <= self.s.clock.now
    }

    fn trek_busy(&self, i: Id) -> Option<&Trek> {
        self.s.treks.made.iter().rev().find(|t| {
            t.stage != Stage::Done
                && (t.party.contains(&i) || t.search.as_ref().is_some_and(|s| s.who.contains(&i)))
        })
    }

    /// Whether this resident is the only one at home who looks after a small child.
    fn trek_minding(&self, i: Id) -> bool {
        let d = &self.s.data;
        d.people.iter().any(|c| {
            c.is_active()
                && c.age < 10
                && c.home == d.people[i].home
                && c.family.caregivers.contains(&i)
                && !c
                    .family
                    .caregivers
                    .iter()
                    .any(|&k| k != i && self.trek_busy(k).is_none())
        })
    }

    /// Write one beat of a trip: an event, and the same sentence in its journal.
    fn trek_note(
        &mut self,
        serial: u32,
        actor: Id,
        kind: &str,
        peer: Option<Id>,
        text: String,
    ) -> u64 {
        let parent = self.trek(serial).and_then(|t| t.events.last().copied());
        let now = self.s.clock.now;
        let event = self.log(
            actor,
            SYSTEM,
            kind,
            peer,
            text.clone(),
            Payload::Journey { serial },
            parent.into_iter().collect(),
        );
        if let Some(t) = self.trek_mut(serial) {
            t.steps.push((now, text));
            t.marks.push(kind.into());
            t.events.push(event);
        }
        event
    }

    fn trek_say(&mut self, event: u64, lines: Vec<(Id, String)>) {
        if let Some(e) = self.s.event_mut(event) {
            e.said = lines
                .into_iter()
                .map(|(who, text)| Line { who, text })
                .collect();
        }
    }

    fn trek_walk(&mut self, i: Id, to: Id) {
        self.edit(i).plan = None;
        self.run_activity_plan(
            i,
            Plan {
                act: Rest,
                to,
                peer: None,
                score: 0,
                visit: None,
                packed: None,
                errand: None,
                chore: None,
                why: None,
            },
        );
    }

    /// Put down whatever they are at, so the trip can have them this minute.
    fn trek_stir(&mut self, i: Id) {
        let now = self.s.clock.now;
        let a = self.get(i);
        if a.act == Travel || a.end <= now + 1 {
            return;
        }
        if a.act == Talk {
            self.account_for_interrupted_chat(i, now);
        }
        let room = self.get(i).room;
        self.start(i, Wait, room, 1);
    }

    /// Lengthen the walk a resident is on, keeping them where they are on it.
    fn trek_delay(&mut self, i: Id, extra: Minute) {
        let now = self.s.clock.now;
        let a = self.get(i);
        if a.act != Travel || a.end <= now || extra == 0 {
            return;
        }
        let (start, end) = (a.start, a.end);
        let until = end + extra;
        let f = (now - start) as f64 / (end - start).max(1) as f64;
        let began = if f < 0.98 {
            ((now as f64 - f * until as f64) / (1.0 - f))
                .floor()
                .max(0.0) as u64
        } else {
            start
        };
        self.s.clock.queue.remove(&(end, i));
        self.s.clock.schedule(until, i);
        let a = self.edit(i);
        a.end = until;
        a.start = began.min(now);
    }

    /// Whether they are on foot on the long last leg to `to`.
    fn trek_on_trail(&self, i: Id, to: Id) -> Option<f64> {
        let a = self.get(i);
        let now = self.s.clock.now;
        (a.act == Travel
            && a.target == to
            && a.end > now
            && a.end - a.start >= 40
            && self.shared_ride(i).is_none())
        .then(|| (now - a.start) as f64 / (a.end - a.start) as f64)
    }

    fn trek_at(&self, i: Id, room: Id) -> bool {
        let a = self.get(i);
        a.room == room && !(a.act == Travel && a.end > self.s.clock.now && a.target != room)
    }

    fn trek_feed(&mut self, who: &[Id], amount: i32) {
        for &i in who {
            let a = self.edit(i);
            a.hunger = (a.hunger - amount).max(0);
        }
    }

    fn trek_cheer(&mut self, who: &[Id], mood: i32, emotion: i32) {
        for &i in who {
            let a = self.edit(i);
            a.mood = (a.mood + mood).clamp(0, 100);
            a.emotion = (a.emotion + emotion).clamp(0, 1000);
        }
    }

    fn trek_bond(&mut self, x: Id, y: Id, trust: i32, event: u64) {
        let b = self.edit(x).bonds.entry(y).or_default();
        b.familiar += 2;
        b.trust = (b.trust + trust).clamp(-40, 40);
        if b.cause == 0 {
            b.cause = event;
        }
    }

    // ----- the idea ---------------------------------------------------------

    /// Far places a party from this meeting room can reach in a morning's walk.
    fn trek_reach(&self, i: Id, muster: Id) -> Vec<(Id, Minute)> {
        let d = &self.s.data;
        let c = self.weather().celsius;
        let saturday = (self.s.clock.now / 1440 / 7 * 7 + 5) * 1440;
        let taken: Vec<Id> = self
            .s
            .treks
            .made
            .iter()
            .filter(|t| t.stage != Stage::Done && t.leave / 1440 == saturday / 1440)
            .map(|t| t.place)
            .collect();
        SPOTS
            .iter()
            .filter(|s| match s.kind {
                Kind::Soak => true,
                Kind::Summit | Kind::Lake => c >= 1,
                _ => c >= -5,
            })
            .filter(|s| !taken.iter().any(|&r| d.rooms[r].key == s.key))
            .filter_map(|s| {
                let room = d.rooms.iter().position(|r| r.key == s.key)?;
                let walk = self.walk_estimate(i, muster, room)?;
                (60..=300).contains(&walk).then_some((room, walk))
            })
            .collect()
    }

    fn trek_ideas(&mut self) {
        let now = self.s.clock.now;
        let day = now / 1440;
        if self.s.treks.idea_day == day + 1 || now % 1440 < 11 * 60 || !(1..=3).contains(&(day % 7))
        {
            return;
        }
        self.s.treks.idea_day = day + 1;
        // No ideas with hard weather forecast for the weekend.
        let saturday = (day - day % 7 + 5) * 1440;
        if (0..4).any(|k| storms::spell_at(self.s.seed, saturday + 480 + k * 480).is_some()) {
            return;
        }
        let planned = self
            .s
            .treks
            .made
            .iter()
            .filter(|t| t.leave / 1440 == saturday / 1440)
            .count();
        let room = (self.s.data.people.len() / 70).clamp(1, 5);
        if planned >= room {
            return;
        }
        let mut found: Vec<(u64, Id)> = (0..self.s.data.people.len())
            .filter(|&i| self.may_trek(i) && self.trek_busy(i).is_none())
            .filter(|&i| {
                self.s
                    .treks
                    .led
                    .get(&i)
                    .is_none_or(|&at| now >= at + 20 * 1440)
                    && self.trek_keen(i) >= 45
                    && !self.trek_minding(i)
            })
            .map(|i| {
                (
                    draw(self.s.seed, i, 7720 + day) % 1000 + 6 * (100 - self.trek_keen(i)) as u64,
                    i,
                )
            })
            .collect();
        found.sort_unstable();
        let mut made = 0;
        for (_, i) in found {
            if made >= 2 || planned + made >= room {
                break;
            }
            // One party at a time from each settlement keeps every trip its own story.
            let home = self.s.data.district(self.s.data.people[i].home);
            if self.s.treks.made.iter().any(|t| {
                t.leave / 1440 == saturday / 1440
                    && self.s.data.district(self.s.data.people[t.leader].home) == home
                    && self.settlement_size(home) < 60
            }) {
                continue;
            }
            if self.trek_begin(i, saturday).is_some() {
                made += 1;
            }
        }
    }

    /// The resident has the idea. `None` when there is nowhere to go or nobody to ask.
    fn trek_begin(&mut self, leader: Id, saturday: Minute) -> Option<u32> {
        let d = &self.s.data;
        let home = d.people[leader].home;
        let town = d.district(home);
        let muster = d.index.towns[town].gather;
        let reach = self.trek_reach(leader, muster);
        if reach.is_empty() {
            return None;
        }
        let now = self.s.clock.now;
        let mut wanted: Vec<(i32, Id)> = self
            .get(leader)
            .bonds
            .iter()
            .filter(|&(&j, b)| {
                j != leader
                    && self.may_trek(j)
                    && self.s.data.district(self.s.data.people[j].home) == town
                    && b.feud.is_none()
                    && b.rift.is_none()
                    && (b.friends.is_some() || self.regard(leader, j) >= 10)
            })
            .map(|(&j, _)| (-self.regard(leader, j), j))
            .collect();
        wanted.sort_unstable();
        wanted.truncate(7);
        if wanted.len() < 2 {
            return None;
        }
        let wanted: Vec<Id> = wanted.into_iter().map(|(_, j)| j).collect();
        // A friend who has been low is a reason of its own.
        let cheer = wanted
            .iter()
            .copied()
            .take(3)
            .find(|&j| self.get(j).mood < 22 && self.regard(leader, j) >= 14)
            .filter(|_| draw(self.s.seed, leader, 7731 + now / 1440) % 3 == 0);
        let pick = reach[(draw(self.s.seed, leader, 7730 + now / 1440) as usize) % reach.len()];
        let (place, walk) = if cheer.is_some() {
            reach
                .iter()
                .copied()
                .find(|&(r, _)| self.trek_spot(r).kind == Kind::Soak)
                .unwrap_or(pick)
        } else {
            pick
        };
        let leave = saturday + if walk > 200 { 7 * 60 + 30 } else { 8 * 60 + 30 };
        self.s.treks.serial += 1;
        let serial = self.s.treks.serial;
        self.s.treks.led.insert(leader, now);
        self.s.treks.made.push_back(Trek {
            serial,
            made: now,
            leader,
            cheer,
            party: vec![leader],
            wanted,
            asked: vec![],
            place,
            muster,
            leave,
            stage: Stage::Planning,
            must: vec![],
            pack: vec![],
            meals: 0,
            packed: false,
            hurt: None,
            runner: None,
            search: None,
            advice: vec![],
            trouble: 0,
            haul: None,
            row: None,
            beats: 0,
            since: now,
            next: now + 10,
            tick: 0,
            end: None,
            steps: vec![],
            marks: vec![],
            events: vec![],
        });
        while self.s.treks.made.len() > KEPT
            && self
                .s
                .treks
                .made
                .front()
                .is_some_and(|t| t.stage == Stage::Done)
        {
            self.s.treks.made.pop_front();
        }
        let name = self.name(leader);
        let s = self.trek_spot(place);
        let text = match cheer {
            Some(j) => format!(
                "{name} thought {} had been low all week, and that a night at {} would do them both good.",
                self.name(j),
                self.trek_place(place)
            ),
            None => format!(
                "{name} {}, and meant to go on Saturday and take friends.",
                s.wish
            ),
        };
        self.trek_note(serial, leader, "idea", cheer, text);
        Some(serial)
    }

    // ----- asking -----------------------------------------------------------

    fn trek_can_talk(&self, i: Id) -> bool {
        let a = self.get(i);
        !matches!(a.act, Sleep | Travel) && a.ill_until <= self.s.clock.now
    }

    fn trek_ask(&mut self, serial: u32) {
        let Some(t) = self.trek(serial).cloned() else {
            return;
        };
        let leader = t.leader;
        if t.party.len() >= PARTY
            || !self.trek_can_talk(leader)
            || !(7 * 60..22 * 60).contains(&(self.s.clock.now % 1440))
        {
            return;
        }
        let room = self.get(leader).room;
        let Some(j) = t.wanted.iter().copied().find(|&j| {
            !t.asked.iter().any(|x| x.0 == j) && self.get(j).room == room && self.trek_can_talk(j)
        }) else {
            return;
        };
        let now = self.s.clock.now;
        let d = &self.s.data;
        let (ln, jn) = (self.name(leader), self.name(j));
        let (lf, jf) = (first(&ln).to_string(), first(&jn).to_string());
        let place = self.trek_place(t.place);
        let s = self.trek_spot(t.place);
        let opening = if t.cheer == Some(j) {
            format!(
                "You need to get out of town, {jf}. {}, Saturday, back Sunday. Come with me.",
                capital(&place)
            )
        } else if t.party.len() > 1 {
            format!(
                "{} and I are going out to {place} on Saturday, back Sunday. Come with us?",
                self.trek_first_names(&t.party[1..])
            )
        } else {
            match s.kind {
                Kind::Soak => format!(
                    "I'm walking out to {place} on Saturday for a soak, back Sunday. Come with me?"
                ),
                Kind::Summit => format!(
                    "I'm going up {place} on Saturday, sleeping out, back Sunday. Come with me?"
                ),
                Kind::Ruins => format!(
                    "I want to see what's left at {place}. Saturday, sleep out, back Sunday. Come with me?"
                ),
                _ => format!(
                    "I'm going out to {place} on Saturday, sleeping out, back Sunday. Come with me?"
                ),
            }
        };
        let mut lines = vec![(leader, opening)];
        let reply = self.trek_reply(&t, j);
        let mut moved = None;
        let (reply, text) = match reply {
            Reply::No(no) => {
                let (said, told) = self.trek_no(&t, j, no);
                lines.push((j, said));
                (
                    Reply::No(no),
                    format!("{ln} asked {jn} to come to {place}. {told}"),
                )
            }
            Reply::YesWith(g) => {
                lines.push((
                    j,
                    format!(
                        "I'll come if we take {}. I'm not going out there without it.",
                        g.name()
                    ),
                ));
                // A bold asker with a full load may refuse.
                let refuses = self.trek_caution(leader) < 22 && g.weight() >= 4;
                if refuses {
                    lines.push((
                        leader,
                        format!("We are not carrying {} all that way.", g.name()),
                    ));
                    if self.trek_caution(j) > 70 {
                        lines.push((j, "Then you are not carrying me either.".into()));
                        (
                            Reply::No(No::Unheard(g)),
                            format!(
                                "{ln} asked {jn} to come to {place}. {jf} would only come if they took {}; {lf} would not carry it, so {jf} stayed.",
                                g.name()
                            ),
                        )
                    } else {
                        lines.push((j, "On your head be it. I'll come.".into()));
                        (
                            Reply::Yes,
                            format!(
                                "{ln} asked {jn} to come to {place}. {jf} wanted {} along; {lf} would not carry it, and {jf} came anyway.",
                                g.name()
                            ),
                        )
                    }
                } else {
                    lines.push((leader, "Then we take it.".into()));
                    (
                        Reply::YesWith(g),
                        format!(
                            "{ln} asked {jn} to come to {place}. {jf} said yes on condition they took {}, and {lf} agreed.",
                            g.name()
                        ),
                    )
                }
            }
            Reply::Moved(other) => {
                let there = self.trek_place(other);
                lines.push((j, format!("Not {place}. I'd come if it were {there}.")));
                let gives = t.party.len() == 1
                    && t.cheer.is_none()
                    && (self.regard(leader, j) >= 16 || d.people[leader].community >= 55);
                if gives {
                    lines.push((
                        leader,
                        format!("{}, then. I only wanted to get out.", capital(&there)),
                    ));
                    moved = Some(other);
                    (
                        Reply::Moved(other),
                        format!(
                            "{ln} asked {jn} to come to {place}. {jf} would rather see {there}, and {lf} changed the plan.",
                        ),
                    )
                } else {
                    lines.push((leader, format!("It's {place} I want.")));
                    if self.trek_keen(j) + 2 * self.regard(j, leader) >= 95 {
                        lines.push((j, "Oh, all right. Next time it's my turn to choose.".into()));
                        (
                            Reply::Yes,
                            format!(
                                "{ln} asked {jn} to come to {place}. {jf} argued for {there}, lost, and came anyway.",
                            ),
                        )
                    } else {
                        lines.push((j, "Then go and see it. Tell me about it after.".into()));
                        (
                            Reply::No(No::Elsewhere(other)),
                            format!(
                                "{ln} asked {jn} to come to {place}. {jf} wanted {there} instead, {lf} would not change, and {jf} stayed home.",
                            ),
                        )
                    }
                }
            }
            Reply::Yes => {
                let said = [
                    "I'll get my boots.",
                    "Yes. I've been wanting to get out of town.",
                    "Try and stop me.",
                    "Saturday. I'll be there.",
                ][(self.trek_draw(serial, 100 + j as u64) % 4) as usize];
                lines.push((j, said.into()));
                (
                    Reply::Yes,
                    format!("{ln} asked {jn} to come to {place}, and {jf} said yes."),
                )
            }
        };
        let came = !matches!(reply, Reply::No(_));
        let kind = match reply {
            Reply::No(_) => "declined",
            Reply::Moved(_) => "changed plans",
            _ => "joined",
        };
        let event = self.trek_note(serial, leader, kind, Some(j), text);
        self.trek_say(event, lines);
        for x in [leader, j] {
            self.edit(x).last_chat = now;
        }
        let t = self.trek_mut(serial).unwrap();
        t.asked.push((j, reply));
        t.next = now + 25;
        if came {
            t.party.push(j);
        }
        if let Reply::YesWith(g) = reply
            && !t.must.contains(&g)
        {
            t.must.push(g);
        }
        if let Some(other) = moved {
            t.place = other;
        }
    }

    fn trek_first_names(&self, who: &[Id]) -> String {
        list(
            &who.iter()
                .map(|&i| first(&self.name(i)).to_string())
                .collect::<Vec<_>>(),
        )
    }

    /// What this friend makes of the invitation: their own answer.
    fn trek_reply(&self, t: &Trek, j: Id) -> Reply {
        let now = self.s.clock.now;
        let a = self.get(j);
        let d = &self.s.data;
        let back = t.leave + 32 * 60;
        if a.ill_until > now {
            return Reply::No(No::Ill);
        }
        if let Some(m) = a.meetup
            && (t.leave.saturating_sub(120)..back).contains(&m.at)
        {
            return Reply::No(No::Promised(m.with));
        }
        if let Some(other) = self.trek_busy(j) {
            return Reply::No(No::Going(other.leader));
        }
        if let Some(&k) = t
            .party
            .iter()
            .find(|&&k| self.feuding(j, k) || a.bonds.get(&k).is_some_and(|b| b.rift.is_some()))
        {
            return Reply::No(No::Feud(k));
        }
        if self.trek_minding(j) {
            return Reply::No(No::Child);
        }
        let caution = self.trek_caution(j);
        let keen = self.trek_keen(j);
        let regard = self.regard(j, t.leader);
        // What the bulletin says of the two days themselves, as far as it can see.
        let seen = t.leave.saturating_sub(now) <= 3 * 1440;
        let hours: Vec<Weather> = (0..8).map(|k| self.weather_at(t.leave + k * 240)).collect();
        let wet = hours.iter().filter(|w| w.precip).count();
        let blow = hours.iter().map(|w| w.wind_kmh).max().unwrap_or(0);
        if caution > 62 && seen && (blow >= 58 || wet >= 6) {
            return Reply::No(No::Forecast);
        }
        let roll = draw(self.s.seed, j, 7740 + u64::from(t.serial)) % 100;
        if roll < 9 {
            return Reply::No(No::Tired);
        }
        let asked_for = if t.cheer == Some(j) { 25 } else { 0 };
        if keen + 2 * regard + asked_for < 50 {
            return Reply::No(No::NotKeen);
        }
        let s = self.trek_spot(t.place);
        if caution > 58 {
            let want = if s.steep {
                Gear::Rope
            } else if !s.roof {
                Gear::Tent
            } else {
                Gear::Kit
            };
            if !t.must.contains(&want) && roll % 3 != 0 {
                return Reply::YesWith(want);
            }
        }
        if roll >= 88 && regard >= 8 {
            let reach = self.trek_reach(j, t.muster);
            let other = reach
                .iter()
                .map(|&(r, _)| r)
                .filter(|&r| r != t.place && !self.s.treks.been.contains(&(j, r)))
                .nth(roll as usize % reach.len().max(1) % 3);
            if let Some(other) = other
                && d.rooms[other].key != d.rooms[t.place].key
            {
                return Reply::Moved(other);
            }
        }
        Reply::Yes
    }

    /// What they say, and how it is told.
    fn trek_no(&self, t: &Trek, j: Id, no: No) -> (String, String) {
        let jf = first(&self.name(j)).to_string();
        let lf = first(&self.name(t.leader)).to_string();
        match no {
            No::Ill => (
                "Look at me. I'm going nowhere but bed.".into(),
                format!("{jf} had a cold and stayed in bed."),
            ),
            No::Promised(k) => {
                let k = self.name(k);
                (
                    format!(
                        "I told {} I'd meet them on Saturday, and I'm not leaving anyone waiting.",
                        first(&k)
                    ),
                    format!("{jf} had already promised Saturday to {k}."),
                )
            }
            No::Going(k) => {
                let k = self.name(k);
                (
                    format!("I'm already going out with {} that day.", first(&k)),
                    format!("{jf} was already going out with {k}."),
                )
            }
            No::Feud(k) => {
                let k = self.name(k);
                (
                    format!("Not if {} is going.", first(&k)),
                    format!("{jf} would not go anywhere {k} was going."),
                )
            }
            No::Child => (
                "I can't leave the little one overnight. Bring me back a story.".into(),
                format!("{jf} could not leave a small child overnight."),
            ),
            No::Forecast => (
                "Have you heard the forecast? Not for anything.".into(),
                format!("{jf} had heard the forecast and said so."),
            ),
            No::Tired => (
                "I've nothing left in my legs this week. Ask me next time.".into(),
                format!("{jf} was worn out and asked to be asked again."),
            ),
            No::NotKeen => (
                "A night on the ground? I like my bed. Bring me back a story.".into(),
                format!("{jf} preferred a bed, and told {lf} to bring back a story."),
            ),
            No::Unheard(_) | No::Elsewhere(_) => (String::new(), String::new()),
        }
    }

    // ----- packing ----------------------------------------------------------

    /// What the party would be wise to have at this place, most wanted first.
    fn trek_wishes(&self, t: &Trek) -> Vec<Gear> {
        let s = self.trek_spot(t.place);
        let water = matches!(s.kind, Kind::Shore | Kind::Lake);
        Gear::ALL
            .into_iter()
            .filter(|&g| match g {
                Gear::Tent => !s.roof,
                Gear::Handline => water,
                Gear::Rope => s.steep || !s.roof,
                _ => true,
            })
            .collect()
    }

    // Preview the same decisions that will be made the evening before departure.
    fn plan_pack(&self, t: &mut Trek) -> Vec<Gear> {
        let caution = self.trek_caution(t.leader);
        let limit = if caution < 35 {
            6
        } else if caution > 65 {
            FULL_LOAD
        } else {
            FAIR_LOAD
        };
        t.meals = if caution < 35 {
            2
        } else if caution > 65 {
            4
        } else {
            3
        };
        t.pack = t.must.clone();
        let taken: Vec<Gear> = t
            .advice
            .iter()
            .filter_map(|&(_, a, ok)| match a {
                Advice::Bring(g) if ok => Some(g),
                _ => None,
            })
            .collect();
        let refused: Vec<Gear> = t
            .advice
            .iter()
            .filter_map(|&(_, a, ok)| match a {
                Advice::Leave(g) if ok => Some(g),
                _ => None,
            })
            .collect();
        for g in taken {
            if !t.pack.contains(&g) {
                t.pack.push(g);
            }
        }
        let mut left = vec![];
        for g in self.trek_wishes(t) {
            if t.pack.contains(&g) {
                continue;
            }
            if refused.contains(&g) {
                left.push(g);
                continue;
            }
            t.pack.push(g);
            if t.load() > limit {
                t.pack.pop();
                left.push(g);
            }
        }
        t.pack.sort_unstable();
        left
    }

    fn trek_pack(&mut self, serial: u32) {
        let Some(mut t) = self.trek(serial).cloned() else {
            return;
        };
        let leader = t.leader;
        let caution = self.trek_caution(leader);
        if t.party.len() == 1 && caution > 45 {
            let place = self.trek_place(t.place);
            let name = self.name(leader);
            let asked = t.asked.len();
            return self.trek_shelve(
                serial,
                if asked == 0 {
                    format!("{name} never found the moment to ask anyone about {place}, and did not care to go alone. Another week.")
                } else {
                    format!("Nobody would come to {place}, and {name} did not care to go alone. Another week.")
                },
            );
        }
        let left = self.plan_pack(&mut t);
        t.packed = true;
        let name = self.name(leader);
        let me = first(&name).to_string();
        let gear: Vec<String> = t.pack.iter().map(|g| g.name().to_string()).collect();
        let mut text = format!(
            "{name} packed for {}: {}food for {} meals.",
            number(t.party.len()),
            if gear.is_empty() {
                String::new()
            } else {
                format!("{}, and ", gear.join(", "))
            },
            number(t.meals as usize),
        );
        let missed: Vec<Gear> = left
            .iter()
            .copied()
            .filter(|g| !matches!(g, Gear::Handline))
            .take(2)
            .collect();
        if !missed.is_empty() {
            let names: Vec<String> = missed.iter().map(|g| g.name().to_string()).collect();
            let why = if caution < 35 {
                "to travel light"
            } else if t.heavy() {
                "because the packs were heavy already"
            } else {
                "to leave room to carry something home"
            };
            write!(text, " {me} left {} behind {why}.", list(&names)).unwrap();
        }
        if t.heavy() {
            text.push_str(" It made a heavy load.");
        }
        let (pack, meals) = (t.pack.clone(), t.meals);
        let tm = self.trek_mut(serial).unwrap();
        tm.pack = pack;
        tm.meals = meals;
        tm.packed = true;
        self.trek_note(serial, leader, "packed", None, text);
    }

    // ----- leaving ----------------------------------------------------------

    fn trek_close(&mut self, serial: u32, end: End) {
        let now = self.s.clock.now;
        let Some(t) = self.trek_mut(serial) else {
            return;
        };
        t.stage = Stage::Done;
        t.end = Some((now, end));
        self.s.treks.of.retain(|_, s| *s != serial);
    }

    fn trek_shelve(&mut self, serial: u32, text: String) {
        let leader = self.trek(serial).unwrap().leader;
        self.trek_note(serial, leader, "shelved", None, text);
        self.trek_close(serial, End::Shelved);
    }

    fn trek_stage(&mut self, serial: u32, stage: Stage) {
        let now = self.s.clock.now;
        if let Some(t) = self.trek_mut(serial) {
            t.stage = stage;
            t.since = now;
            t.beats = 0;
            t.next = now;
        }
    }

    fn trek_muster(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        let leader = t.leader;
        let now = self.s.clock.now;
        let name = self.name(leader);
        if self.get(leader).ill_until > now {
            return self.trek_shelve(
                serial,
                format!("{name} woke with a cold on the morning, and the trip was off."),
            );
        }
        self.trek_stage(serial, Stage::Muster);
        for &i in &t.party {
            // One in nine sleeps through the alarm.
            let overslept = self.get(i).act == Sleep
                && i != leader
                && draw(self.s.seed, i, 7750 + u64::from(serial)) % 9 == 0;
            self.s.treks.of.insert(i, serial);
            if !overslept {
                self.trek_stir(i);
            }
        }
    }

    fn trek_depart(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        let now = self.s.clock.now;
        let here: Vec<Id> = t
            .party
            .iter()
            .copied()
            .filter(|&i| self.trek_at(i, t.muster))
            .collect();
        let all = here.len() == t.party.len();
        if !all && now < t.leave + LATE {
            return;
        }
        if now < t.leave {
            return;
        }
        let leader = t.leader;
        let name = self.name(leader);
        let place = self.trek_place(t.place);
        let yard = self.s.data.rooms[t.muster].spoken();
        if !here.contains(&leader) && now < t.leave + 2 * LATE {
            return;
        }
        if !here.contains(&leader) {
            return self.trek_shelve(
                serial,
                format!("{name} never reached {yard} on the morning, and the trip to {place} came to nothing."),
            );
        }
        let w = self.weather();
        if storms::spell_at(self.s.seed, now).is_some() || w.wind_kmh >= 60 {
            return self.trek_shelve(
                serial,
                format!(
                    "{} met at {yard} with their packs, looked at the sky, and went home again. {place} would keep.",
                    self.trek_names(&here),
                    place = capital(&place),
                ),
            );
        }
        // Those who did not come.
        let mut late = vec![];
        for &i in &t.party {
            if here.contains(&i) {
                continue;
            }
            let a = self.get(i);
            let why = if a.ill_until > now {
                "was in bed with a cold"
            } else if a.act == Sleep {
                "slept through it"
            } else {
                "did not turn up"
            };
            late.push(format!("{} {why}", self.name(i)));
            self.s.treks.of.remove(&i);
            self.edit(i).mood = (self.get(i).mood - 4).max(0);
            for &k in &here {
                let b = self.edit(k).bonds.entry(i).or_default();
                b.trust = (b.trust - 1).max(-40);
            }
        }
        if here.len() == 1 && t.party.len() > 1 && self.trek_caution(leader) > 30 {
            return self.trek_shelve(
                serial,
                format!(
                    "{name} waited half an hour at {yard}. {}. {} went home.",
                    capital(&list(&late)),
                    first(&name)
                ),
            );
        }
        let sky = if w.fog {
            "in fog"
        } else if w.precip {
            "in the rain"
        } else if w.wind_kmh >= 35 {
            "into a stiff wind"
        } else if w.celsius <= 2 {
            "on a cold clear morning"
        } else {
            "on a fair morning"
        };
        let mut text = format!(
            "{} left {yard} for {place} at {} {sky}.",
            self.trek_names(&here),
            clock(now)
        );
        if !late.is_empty() {
            write!(text, " They had waited half an hour: {}.", list(&late)).unwrap();
        }
        if here.len() == 1 {
            text = format!(
                "{name} left {yard} for {place} alone at {} {sky}.",
                clock(now)
            );
        }
        {
            let tm = self.trek_mut(serial).unwrap();
            tm.party = here.clone();
            // Whatever was packed for more mouths goes further.
        }
        self.trek_stage(serial, Stage::Out);
        self.trek_note(serial, leader, "set out", here.get(1).copied(), text);
        for &i in &here {
            self.trek_stir(i);
        }
    }

    // ----- the trail --------------------------------------------------------

    /// What the trail does to a party on the way out, once.
    fn trek_trail(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        if t.beats & 1 != 0 {
            return;
        }
        let Some(f) = self.trek_on_trail(t.leader, t.place) else {
            return;
        };
        if f < 0.45 {
            return;
        }
        self.trek_mut(serial).unwrap().beats |= 1;
        let on: Vec<Id> = t
            .party
            .iter()
            .copied()
            .filter(|&i| self.trek_on_trail(i, t.place).is_some())
            .collect();
        let now = self.s.clock.now;
        let w = self.weather();
        let s = self.trek_spot(t.place);
        let place = self.trek_place(t.place);
        let leader = t.leader;
        let ln = self.name(leader);
        let roll = draw(
            self.s.seed ^ 0x51ab,
            leader * 977 + serial as usize,
            now / 7,
        ) % 100;
        let rig = self.s.treks.rig;
        let wet = w.precip || self.weather_at(now.saturating_sub(300)).precip;
        let knows = t
            .party
            .iter()
            .copied()
            .find(|&i| self.s.treks.been.contains(&(i, t.place)));
        let ankle = 9
            + if t.heavy() { 10 } else { 0 }
            + if s.steep { 8 } else { 0 }
            + if wet { 5 } else { 0 };
        let (text, delay, trouble): (String, Minute, u8) = if rig & 1 != 0 || roll < ankle {
            let h = on[(self.trek_draw(serial, 2) as usize) % on.len()];
            let hn = self.name(h);
            self.trek_mut(serial).unwrap().hurt = Some(h);
            let how = if s.steep {
                "on the scree"
            } else if wet {
                "on wet rock"
            } else {
                "in a hole in the turf"
            };
            let load = if t.heavy() { " under a heavy pack" } else { "" };
            (
                if on.len() > 1 {
                    format!(
                        "{hn} turned an ankle {how}{load}, halfway to {place}. It was nearer to go on than back, so they went on, slowly."
                    )
                } else {
                    format!(
                        "{hn} turned an ankle {how}{load}, halfway to {place}, with nobody to lean on. It was nearer to go on than back."
                    )
                },
                45,
                2,
            )
        } else if w.fog && roll < 60 {
            match (knows, t.has(Gear::Lamp)) {
                (Some(k), _) => (
                    format!(
                        "Fog came down on the trail to {place}. {} had been that way before and found the cairns one by one.",
                        self.name(k)
                    ),
                    10,
                    0,
                ),
                (None, true) => (
                    format!(
                        "Fog came down on the trail to {place}. They lit the lamp and went from cairn to cairn by it."
                    ),
                    20,
                    0,
                ),
                (None, false) => (
                    format!(
                        "Fog came down on the trail to {place} and they lost it. It cost them the best part of an hour and some sharp words."
                    ),
                    50,
                    1,
                ),
            }
        } else if wet && roll < 55 {
            if t.has(Gear::Rope) {
                (
                    format!(
                        "The burn below {place} was running high. They put the rope across and went over one at a time."
                    ),
                    15,
                    0,
                )
            } else if self.trek_caution(leader) < 45 {
                let lost = t
                    .pack
                    .iter()
                    .copied()
                    .filter(|g| !matches!(g, Gear::Tent))
                    .nth((roll % 3) as usize);
                match lost {
                    Some(g) if roll % 2 == 0 => {
                        self.trek_mut(serial).unwrap().pack.retain(|x| *x != g);
                        (
                            format!(
                                "The burn below {place} was running high and they had no rope. {ln} said wade it. {} went in to the waist, and {} went down the burn.",
                                self.name(on[on.len() - 1]),
                                g.name()
                            ),
                            20,
                            1,
                        )
                    }
                    _ => (
                        format!(
                            "The burn below {place} was running high and they had no rope. {ln} said wade it, and they did, boots round their necks."
                        ),
                        15,
                        0,
                    ),
                }
            } else {
                (
                    format!(
                        "The burn below {place} was running high and they had no rope. {ln} would not risk it; they walked upstream to where it braids, and lost an hour."
                    ),
                    55,
                    0,
                )
            }
        } else if w.precip && roll < 80 {
            if t.has(Gear::Tarp) {
                (
                    format!(
                        "Rain caught them on the open ground before {place}. They sat it out under the tarp, passing the biscuits."
                    ),
                    20,
                    0,
                )
            } else {
                self.trek_cheer(&on, -5, -10);
                (
                    format!(
                        "Rain caught them on the open ground before {place} with nothing to get under. They walked on wet through."
                    ),
                    0,
                    1,
                )
            }
        } else if knows.is_none() && self.trek_caution(leader) < 30 && roll >= 88 {
            (
                format!(
                    "Where the trail forks {ln} was sure of the left. It was the right. They found that out forty minutes later."
                ),
                40,
                1,
            )
        } else {
            return;
        };
        let event = self.trek_note(
            serial,
            leader,
            "on the trail",
            t.hurt.or(on.get(1).copied()),
            text,
        );
        let _ = event;
        let heavy = if t.heavy() { 15 } else { 0 };
        for &i in &on {
            self.trek_delay(i, delay + heavy);
        }
        self.trek_mut(serial).unwrap().trouble += trouble;
    }

    fn trek_arrive(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        let now = self.s.clock.now;
        let here: Vec<Id> = t
            .party
            .iter()
            .copied()
            .filter(|&i| self.trek_at(i, t.place))
            .collect();
        if here.is_empty() {
            // Nobody has made it in half a day: the trail is shut to them.
            if now > t.since + 12 * 60 {
                let text = format!(
                    "{} could not get through to {} and turned for home.",
                    self.trek_names(&t.party),
                    self.trek_place(t.place)
                );
                self.trek_note(serial, t.leader, "turned back", None, text);
                self.trek_close(serial, End::Shelved);
            }
            return;
        }
        if here.len() < t.party.len() && now < t.since + 9 * 60 {
            return;
        }
        for &i in &t.party {
            if !here.contains(&i) {
                self.s.treks.of.remove(&i);
            }
        }
        let leader = if here.contains(&t.leader) {
            t.leader
        } else {
            here[0]
        };
        let s = self.trek_spot(t.place);
        let place = self.trek_place(t.place);
        let took = now.saturating_sub(t.since);
        let mut text = format!(
            "{} reached {place} at {}, {} after setting out.",
            self.trek_names(&here),
            clock(now),
            hours(took)
        );
        if t.heavy() {
            text.push_str(" The packs had felt heavier every mile.");
        }
        // Whoever else is there.
        let others: Vec<Id> = self.present[t.place]
            .iter()
            .copied()
            .filter(|i| !here.contains(i) && self.may_trek(*i) && self.get(*i).act != Travel)
            .take(2)
            .collect();
        if !others.is_empty() {
            let d = &self.s.data;
            let whence = d.settlements[d.district(d.people[others[0]].home)]
                .name
                .clone();
            write!(
                text,
                " {} from {whence} {} there already, and made room.",
                self.trek_names(&others),
                if others.len() == 1 { "was" } else { "were" }
            )
            .unwrap();
        }
        {
            let tm = self.trek_mut(serial).unwrap();
            tm.party = here.clone();
            tm.leader = leader;
        }
        self.trek_stage(serial, Stage::There);
        let event = self.trek_note(
            serial,
            leader,
            "arrived",
            others.first().copied().or(here.get(1).copied()),
            text,
        );
        for &o in &others {
            for &i in &here {
                self.trek_bond(i, o, 1, event);
                self.trek_bond(o, i, 1, event);
            }
        }
        // Bread and cheese on arrival comes out of pockets, not the packed meals.
        self.trek_feed(&here, 90);
        let _ = s;
        for &i in &here {
            self.trek_stir(i);
        }
    }

    // ----- at the far place -------------------------------------------------

    fn trek_camp(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        let now = self.s.clock.now;
        let minute = now % 1440;
        let s = self.trek_spot(t.place);
        let place = self.trek_place(t.place);
        let leader = t.leader;
        let party = t.party.clone();
        let w = self.weather();
        let beat = |n: u16| t.beats & (1 << n) == 0;
        let mark = |sim: &mut Sim, n: u16| sim.trek_mut(serial).unwrap().beats |= 1 << n;
        // The afternoon, and something found out about the place.
        if beat(1) && now >= t.since + 25 {
            mark(self, 1);
            let lore = s.lore[(self.trek_draw(serial, 3) % 3) as usize];
            let crowded = self.present[t.place]
                .iter()
                .any(|i| !party.contains(i) && self.may_trek(*i));
            let afternoon = if s.kind == Kind::Soak && crowded {
                "They shared the top pool with whoever else had walked out, and stayed in until their fingers wrinkled."
            } else {
                s.afternoon
            };
            let text = if party.len() == 1 {
                let me = self.name(leader);
                format!(
                    "{} {lore}",
                    afternoon
                        .replace("They ", &format!("{me} "))
                        .replace(" their ", " the ")
                        .replace(" them.", " alone.")
                )
            } else {
                format!("{afternoon} {lore}")
            };
            self.trek_note(serial, leader, "explored", party.get(1).copied(), text);
            self.trek_cheer(&party, 6, 20);
            return;
        }
        // Camp is made as the light goes, or two hours after a late arrival.
        let jitter = self.trek_draw(serial, 9) % 45;
        let pitch_at = (16 * 60 + 40 + jitter).max((t.since % 1440) + 100);
        if beat(2) && minute >= pitch_at.min(20 * 60) {
            mark(self, 2);
            let n = party.len();
            let text = if s.roof && !t.has(Gear::Tent) {
                format!(
                    "{} spread {} blankets under the roof that stands at {place}.",
                    if n == 1 {
                        self.name(leader)
                    } else {
                        "They".into()
                    },
                    if n == 1 { "the" } else { "their" }
                )
            } else if t.has(Gear::Tent) {
                if w.wind_kmh >= 50 {
                    format!(
                        "It took all of them and some language to get the tent up in that wind."
                    )
                } else {
                    format!(
                        "They pitched the tent in the lee of the rocks at {place} while the light lasted."
                    )
                }
            } else {
                let k = party[(self.trek_draw(serial, 4) as usize) % n];
                format!(
                    "They had brought no tent. {} built a windbreak of stones and turf, and they laid their blankets behind it.",
                    self.name(k)
                )
            };
            self.trek_note(serial, leader, "made camp", party.get(1).copied(), text);
            return;
        }
        if beat(3) && minute >= (pitch_at + 60).min(20 * 60 + 30) {
            mark(self, 3);
            let cook = party[(self.trek_draw(serial, 5) as usize) % party.len()];
            let cn = self.name(cook);
            let water = matches!(s.kind, Kind::Shore | Kind::Lake);
            let fish = t.has(Gear::Handline) && water && self.trek_draw(serial, 6) % 3 != 0;
            let text = if fish && t.has(Gear::Stove) {
                self.trek_feed(&party, 240);
                self.trek_cheer(&party, 5, 15);
                format!(
                    "{cn} put the handline out and had enough fish for everyone by dusk. They fried them on the stove and kept the packed supper for another day."
                )
            } else if fish {
                self.trek_feed(&party, 200);
                format!(
                    "{cn} put the handline out and had enough fish for everyone by dusk. With no stove they cooked them on flat stones round a driftwood fire, and it took most of the evening."
                )
            } else if t.meals == 0 {
                self.trek_cheer(&party, -8, -20);
                self.trek_mut(serial).unwrap().trouble += 1;
                format!(
                    "There was nothing left to eat. They shared out what was in their pockets and talked about breakfast."
                )
            } else if t.has(Gear::Stove) {
                self.trek_mut(serial).unwrap().meals -= 1;
                self.trek_feed(&party, 230);
                self.trek_cheer(&party, 3, 10);
                [
                    format!("{cn} cooked rice and tinned meat on the stove, and nobody left any."),
                    format!("{cn} made a stew of everything that would go in one pot. It was better than it had any right to be."),
                    format!("{cn} burned the rice a little and was told it was the best rice on the island."),
                    format!("{cn} cooked while the others fetched water, and they ate out of the pot lids."),
                ][(self.trek_draw(serial, 12) % 4) as usize]
                    .clone()
            } else {
                self.trek_mut(serial).unwrap().meals -= 1;
                self.trek_feed(&party, 200);
                format!(
                    "With no stove, supper was cold rice balls and smoked cod, eaten with their gloves on."
                )
            };
            self.trek_note(
                serial,
                cook,
                "supper",
                party.iter().copied().find(|&i| i != cook),
                text,
            );
            return;
        }
        if beat(4) && minute >= (pitch_at + 150).min(21 * 60 + 15) {
            mark(self, 4);
            self.trek_evening(serial);
            return;
        }
        if minute >= 21 * 60 + 40 || minute < 4 * 60 {
            self.trek_stage(serial, Stage::Night);
            for &i in &party {
                self.trek_stir(i);
            }
        }
    }

    /// What the evening round the stove is remembered for.
    fn trek_evening(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        let party = t.party.clone();
        let w = self.weather();
        let leader = t.leader;
        if party.len() == 1 {
            let name = self.name(leader);
            let text = if w.precip || w.fog {
                format!(
                    "{name} sat up a while listening to the weather, and thought it was good to be the only one for miles."
                )
            } else {
                format!(
                    "{name} sat up late under more stars than the settlement ever shows, and thought it was good to be the only one for miles."
                )
            };
            self.trek_note(serial, leader, "evening", None, text);
            self.trek_cheer(&party, 4, 20);
            return;
        }
        // The pair who think least of each other, if the day has gone badly.
        let mut worst: Option<(i32, Id, Id)> = None;
        for (n, &x) in party.iter().enumerate() {
            for &y in &party[n + 1..] {
                let r = self.regard(x, y) + self.regard(y, x);
                if worst.is_none_or(|(b, ..)| r < b) {
                    worst = Some((r, x, y));
                }
            }
        }
        let roll = self.trek_draw(serial, 7) % 100;
        if let Some((r, x, y)) = worst
            && t.trouble >= 1
            && (r < 0 || roll < 22)
        {
            let (xn, yn) = (self.name(x), self.name(y));
            let over = if t.hurt.is_some() {
                "whose fault the pace had been"
            } else if t.meals == 0 {
                "who had packed the food"
            } else {
                "whose idea the short way had been"
            };
            let text = format!(
                "{xn} and {yn} had words about {over}, and went to their blankets not speaking."
            );
            let event = self.trek_note(serial, x, "fell out", Some(y), text);
            self.trek_say(
                event,
                vec![
                    (
                        x,
                        "I am only saying we would have been here by three.".into(),
                    ),
                    (y, "You have only been saying it since noon.".into()),
                ],
            );
            self.trek_bond(x, y, -3, event);
            self.trek_bond(y, x, -3, event);
            self.trek_mut(serial).unwrap().row = Some((x, y));
            return;
        }
        let text = if let Some(c) = t.cheer.filter(|c| party.contains(c)) {
            self.trek_cheer(&[c], 15, 40);
            format!(
                "{} laughed properly that evening for the first time in a week. {} noticed and said nothing.",
                self.name(c),
                self.name(leader)
            )
        } else if !(w.precip || w.fog) && roll < 50 {
            "The sky cleared after dark. They lay out counting satellites until the cold drove them under the blankets.".to_string()
        } else {
            let k = party[(roll as usize) % party.len()];
            let kn = self.name(k);
            let kf = first(&kn).to_string();
            let o = self.name(party[(roll as usize + 1) % party.len()]);
            match self.trek_draw(serial, 13) % 6 {
                0 => format!("{kn} sang that evening. Nobody had known {kf} could."),
                1 => format!(
                    "They talked until late about who had lived out here and why they left. {kn} knew more of it than anyone expected."
                ),
                2 => format!(
                    "{kn} had carried a pack of cards all that way and said nothing. They played by the stove until {o} had lost three days' washing-up."
                ),
                3 => format!(
                    "{kn} told the one about the freighter cook and the seal, which {o} had heard before and laughed at anyway."
                ),
                4 => format!(
                    "{kn} owned up to having been afraid of the dark out here as a child. {o} said everyone was, and still is."
                ),
                _ => format!(
                    "They argued about nothing in particular until the lamp guttered, and {kn} fell asleep in the middle of a sentence."
                ),
            }
        };
        self.trek_note(serial, leader, "evening", party.get(1).copied(), text);
        self.trek_cheer(&party, 6, 25);
    }

    fn trek_night(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        let now = self.s.clock.now;
        let minute = now % 1440;
        let s = self.trek_spot(t.place);
        let party = t.party.clone();
        let w = self.weather();
        let small_hours = 90 + self.trek_draw(serial, 10) % 120;
        if t.beats & 2 == 0 && (small_hours..4 * 60).contains(&minute) {
            self.trek_mut(serial).unwrap().beats |= 2;
            let sheltered = s.roof || t.has(Gear::Tent);
            let text = if w.wind_kmh >= 55 && t.has(Gear::Tent) && !s.roof {
                self.trek_mut(serial).unwrap().trouble += 1;
                self.trek_cheer(&party, -6, -10);
                Some(format!("The wind got up in the small hours and {}. They slept the rest of the night lying on it.", camp::BLOWN))
            } else if (w.precip || w.wind_kmh >= 45) && !sheltered {
                self.trek_mut(serial).unwrap().trouble += 1;
                self.trek_cheer(&party, -10, -20);
                for &i in &party {
                    let a = self.edit(i);
                    a.fatigue += 120;
                }
                Some(if w.precip {
                    "It rained from two o'clock. With no tent there was nothing to do but sit under their blankets and wait for light.".to_string()
                } else {
                    "The wind got up at two. With no tent they sat with their backs to it and waited for light.".to_string()
                })
            } else if w.precip && sheltered {
                Some(
                    [
                        "Rain drummed overhead all night and they stayed dry.",
                        "It rained in the night. Nobody woke enough to care.",
                        "Rain came through in the small hours, and somebody moved the boots in without being asked.",
                    ][(self.trek_draw(serial, 14) % 3) as usize]
                        .to_string(),
                )
            } else {
                None
            };
            if let Some(text) = text {
                self.trek_note(serial, t.leader, "night", party.get(1).copied(), text);
            }
            return;
        }
        if (7 * 60 + self.trek_draw(serial, 11) % 70..12 * 60).contains(&minute) {
            self.trek_morning(serial);
        }
    }

    /// Whether the asker takes the observer's word for it, decided once.
    fn trek_heeds(&self, t: &Trek, n: usize) -> bool {
        let trusting = self.s.data.people[t.leader].community;
        (self.trek_draw(t.serial, 40 + n as u64) % 100) < (35 + trusting / 2).clamp(20, 85) as u64
    }

    fn trek_advised(&self, t: &Trek) -> Option<Advice> {
        t.advice
            .iter()
            .rev()
            .find(|(_, a, ok)| {
                *ok && matches!(a, Advice::FetchHelp | Advice::SitTight | Advice::WalkOut)
            })
            .map(|x| x.1)
    }

    fn trek_morning(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        let now = self.s.clock.now;
        let party = t.party.clone();
        let leader = t.leader;
        let place = self.trek_place(t.place);
        let w = self.weather();
        for &i in &party {
            self.s.treks.been.insert((i, t.place));
        }
        // Breakfast.
        let mut text = if t.meals > 0 {
            self.trek_mut(serial).unwrap().meals -= 1;
            self.trek_feed(&party, 180);
            if t.has(Gear::Stove) {
                [
                    "Breakfast was tea and porridge off the stove.",
                    "They had tea going before anyone was properly awake.",
                    "Breakfast was porridge, eaten standing up to keep warm.",
                ][(self.trek_draw(serial, 15) % 3) as usize]
                    .to_string()
            } else {
                "Breakfast was cold, and quick.".to_string()
            }
        } else {
            self.trek_mut(serial).unwrap().trouble += 1;
            "There was no breakfast: the food was finished.".to_string()
        };
        if let Some((x, y)) = t.row {
            let mended = self.regard(x, y) + self.regard(y, x) >= 0;
            if mended {
                write!(
                    text,
                    " {} passed {} the first mug without being asked, and that was that.",
                    self.name(x),
                    self.name(y)
                )
                .unwrap();
                let e = t.events.last().copied().unwrap_or(0);
                self.trek_bond(x, y, 2, e);
                self.trek_bond(y, x, 2, e);
            } else {
                write!(
                    text,
                    " {} and {} were still not speaking.",
                    self.name(x),
                    self.name(y)
                )
                .unwrap();
            }
        }
        let advised = self.trek_advised(&t);
        let rig = self.s.treks.rig;
        if let Some(h) = t.hurt.filter(|h| party.contains(h)) {
            let hn = self.name(h);
            let hf = first(&hn).to_string();
            let fit: Vec<Id> = party.iter().copied().filter(|&i| i != h).collect();
            let kit = t.has(Gear::Kit) && rig & 2 == 0;
            let clever = fit.iter().copied().find(|&k| {
                rig & 2 == 0 && draw(self.s.seed, k, 7760 + u64::from(serial)) % 100 < 28
            });
            let can_walk = kit || clever.is_some() || fit.is_empty();
            let can_send = !fit.is_empty()
                && rig & 4 == 0
                && (fit.len() >= 2 || self.trek_caution(fit[0]) < 50);
            let choice = match advised {
                Some(Advice::WalkOut) if can_walk => Advice::WalkOut,
                Some(Advice::FetchHelp) if can_send || (!fit.is_empty() && rig & 4 == 0) => {
                    Advice::FetchHelp
                }
                Some(Advice::SitTight) if !fit.is_empty() => Advice::SitTight,
                _ if can_walk => Advice::WalkOut,
                _ if can_send => Advice::FetchHelp,
                _ => Advice::SitTight,
            };
            match choice {
                Advice::WalkOut => {
                    if fit.is_empty() {
                        write!(text, " The ankle was the size of a turnip and there was nobody to send. {hn} cut a stick and started down on one leg at {}.", clock(now)).unwrap();
                    } else if kit {
                        write!(text, " {} strapped {hf}'s ankle from the mending kit and cut a stick. They started down at {}, slowly.", self.name(fit[0]), clock(now)).unwrap();
                    } else {
                        let k = clever.unwrap_or(fit[0]);
                        let from = if t.has(Gear::Tent) {
                            "a tent pole"
                        } else {
                            "a length of driftwood"
                        };
                        let with = if t.has(Gear::Handline) {
                            "the handline"
                        } else {
                            "two bootlaces"
                        };
                        write!(text, " {hf}'s ankle would not take weight and nobody had packed the kit. {} split {from} for a splint and bound it on with {with}. They started down at {}, slowly.", self.name(k), clock(now)).unwrap();
                        self.trek_mut(serial).unwrap().trouble += 1;
                    }
                    self.trek_stage(serial, Stage::Back);
                    self.trek_note(serial, leader, "started home", Some(h), text);
                }
                Advice::FetchHelp => {
                    let r = fit
                        .iter()
                        .copied()
                        .max_by_key(|&k| {
                            (
                                self.s.data.bodies[self.s.data.people[k].body].pace,
                                std::cmp::Reverse(k),
                            )
                        })
                        .unwrap();
                    let rn = self.name(r);
                    let stay: Vec<Id> = fit.iter().copied().filter(|&k| k != r).collect();
                    let town = self.s.data.settlements[self.s.data.district(t.muster)]
                        .name
                        .clone();
                    if stay.is_empty() {
                        write!(text, " {hf} could not put the foot down. {rn} left {hf} the blankets and the food and set off alone for {town} to fetch help.").unwrap();
                    } else {
                        write!(text, " {hf} could not put the foot down. {rn} set off alone for {town} to fetch help; {} stayed with {hf}.", self.trek_names(&stay)).unwrap();
                    }
                    self.trek_mut(serial).unwrap().runner = Some(r);
                    self.trek_mut(serial).unwrap().trouble += 2;
                    self.trek_stage(serial, Stage::Held);
                    self.trek_note(serial, r, "went for help", Some(h), text);
                    self.trek_stir(r);
                }
                _ => {
                    let meals = self.trek(serial).unwrap().meals as usize;
                    let k = fit[0];
                    write!(
                        text,
                        " {hf} could not walk on it and {} would not leave {hf} alone up there. They had food for {} more meal{} and settled down to wait until they were missed.",
                        self.name(k),
                        number(meals),
                        if meals == 1 { "" } else { "s" }
                    )
                    .unwrap();
                    self.trek_mut(serial).unwrap().trouble += 2;
                    self.trek_stage(serial, Stage::Held);
                    self.trek_note(serial, leader, "held up", Some(h), text);
                }
            }
            return;
        }
        // The weather.
        let blowing = storms::spell_at(self.s.seed, now).is_some() || w.wind_kmh >= 62;
        if blowing {
            let meals = self.trek(serial).unwrap().meals as usize;
            let sit = match advised {
                Some(Advice::SitTight) => true,
                Some(Advice::WalkOut) => false,
                _ => meals >= 1 && self.trek_caution(leader) >= 30,
            };
            if sit {
                write!(text, " It was blowing too hard to walk the open ground. They had food for {} more meal{} and sat tight.", number(meals), if meals == 1 { "" } else { "s" }).unwrap();
                self.trek_mut(serial).unwrap().trouble += 1;
                self.trek_stage(serial, Stage::Held);
                self.trek_note(serial, leader, "held up", party.get(1).copied(), text);
                return;
            }
            write!(
                text,
                " It was blowing hard, and they walked out into it at {} all the same.",
                clock(now)
            )
            .unwrap();
            self.trek_mut(serial).unwrap().trouble += 1;
        } else {
            write!(text, " They started for home at {}.", clock(now)).unwrap();
        }
        // What comes home with them, if there is room on their backs.
        let s = self.trek_spot(t.place);
        if let Some(haul) = s.haul {
            let tm = self.trek(serial).unwrap();
            let room = tm.load() + 3 <= FAIR_LOAD;
            if room {
                write!(
                    text,
                    " There was room in the packs for {haul} from {place}."
                )
                .unwrap();
                self.trek_mut(serial).unwrap().haul = Some(haul.to_string());
            } else {
                write!(text, " They would have liked to bring down {haul}, but the packs were full of their own gear.").unwrap();
            }
        }
        self.trek_stage(serial, Stage::Back);
        self.trek_note(serial, leader, "started home", party.get(1).copied(), text);
        for &i in &party {
            self.trek_stir(i);
        }
    }

    // ----- held, missed, fetched --------------------------------------------

    fn trek_held(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        let now = self.s.clock.now;
        let minute = now % 1440;
        let party: Vec<Id> = t
            .party
            .iter()
            .copied()
            .filter(|&i| Some(i) != t.runner)
            .collect();
        // Meals come round while the food lasts.
        if now >= t.next {
            self.trek_mut(serial).unwrap().next = now + 6 * 60;
            if now > t.since + 60 {
                if t.meals > 0 {
                    self.trek_mut(serial).unwrap().meals -= 1;
                    self.trek_feed(&party, 200);
                } else if t.beats & 4 == 0 {
                    self.trek_mut(serial).unwrap().beats |= 4;
                    let text = format!(
                        "The food was finished at {}. {} shared out the last of the tea.",
                        self.trek_place(t.place),
                        self.trek_names(&party)
                    );
                    self.trek_note(serial, party[0], "food gone", party.get(1).copied(), text);
                    self.trek_cheer(&party, -8, -20);
                }
            }
        }
        // A failed route or an unavailable search party must never hold
        // residents indefinitely. Release them to their own route planners.
        if now >= t.since + 2 * 1440 {
            let text = format!(
                "After two days at {}, {} gave up waiting for help and set out for home.",
                self.trek_place(t.place),
                self.trek_names(&party)
            );
            self.trek_note(serial, t.leader, "started home", None, text);
            if let Some(s) = &t.search {
                for k in &s.who {
                    self.s.treks.of.remove(k);
                }
            }
            self.trek_stage(serial, Stage::Back);
            for &i in &party {
                self.trek_stir(i);
            }
            return;
        }
        // The runner reaches the settlement.
        if let Some(r) = t.runner
            && t.search.is_none()
            && self.trek_at(r, t.muster)
        {
            self.trek_alarm(serial, r, true);
            return;
        }
        // The search has reached them.
        if let Some(search) = &t.search
            && search.found.is_none()
            && search.walking
            && search.who.iter().any(|&k| self.trek_at(k, t.place))
        {
            self.trek_found(serial);
            return;
        }
        if let Some(search) = &t.search
            && !search.walking
            && now >= search.set_out
        {
            self.trek_search_leaves(serial);
            return;
        }
        if t.hurt.is_some() {
            // Missed: by the evening they were due, someone goes to the door.
            let due = (t.leave / 1440 + 1) * 1440 + 20 * 60;
            if t.search.is_none() && t.runner.is_none() && now >= due {
                let by = self.trek_misser(&t);
                self.trek_alarm(serial, by, false);
            }
            return;
        }
        // Weather-bound: go when it drops, at a walking hour.
        let w = self.weather();
        let calm = storms::spell_at(self.s.seed, now).is_none() && w.wind_kmh < 50;
        let hungry = t.meals == 0 && now > t.since + 8 * 60;
        if (6 * 60..15 * 60).contains(&minute) && now > t.since + 90 && (calm || hungry) {
            let text = if calm {
                format!(
                    "The wind dropped. {} started for home at {}.",
                    self.trek_names(&party),
                    clock(now)
                )
            } else {
                format!(
                    "With nothing left to eat, {} walked out into the wind at {}.",
                    self.trek_names(&party),
                    clock(now)
                )
            };
            self.trek_stage(serial, Stage::Back);
            self.trek_note(
                serial,
                t.leader,
                "started home",
                party.get(1).copied(),
                text,
            );
            for &i in &party {
                self.trek_stir(i);
            }
        }
    }

    /// Whoever at home cares most about someone in the party.
    fn trek_misser(&self, t: &Trek) -> Id {
        let d = &self.s.data;
        let town = d.district(t.muster);
        (0..d.people.len())
            .filter(|&k| {
                self.may_trek(k)
                    && self.trek_busy(k).is_none()
                    && d.district(d.people[k].home) == town
            })
            .max_by_key(|&k| {
                let housemate = t
                    .party
                    .iter()
                    .any(|&i| d.people[i].home == d.people[k].home);
                let care: i32 = t
                    .party
                    .iter()
                    .map(|&i| self.regard(k, i))
                    .max()
                    .unwrap_or(0);
                (care + if housemate { 30 } else { 0 }, std::cmp::Reverse(k))
            })
            .unwrap_or(t.leader)
    }

    fn trek_alarm(&mut self, serial: u32, by: Id, runner: bool) {
        let t = self.trek(serial).cloned().unwrap();
        let now = self.s.clock.now;
        let d = &self.s.data;
        let town = d.district(t.muster);
        let stranded: Vec<Id> = t
            .party
            .iter()
            .copied()
            .filter(|&i| Some(i) != t.runner)
            .collect();
        let mut helpers: Vec<(i32, Id)> = (0..d.people.len())
            .filter(|&k| {
                k != by
                    && self.may_trek(k)
                    && self.trek_busy(k).is_none()
                    && d.district(d.people[k].home) == town
                    && !self.trek_minding(k)
            })
            .map(|k| {
                let care: i32 = stranded
                    .iter()
                    .map(|&i| self.regard(k, i))
                    .max()
                    .unwrap_or(0);
                (-(care * 3 + self.trek_keen(k)), k)
            })
            .collect();
        helpers.sort_unstable();
        let mut who: Vec<Id> = helpers.into_iter().take(2).map(|(_, k)| k).collect();
        // Someone who raised the alarm from home goes up too; a runner has done enough.
        if !runner && self.trek_busy(by).is_none() && !self.trek_minding(by) {
            who.insert(0, by);
            who.truncate(2);
        }
        let minute = now % 1440;
        let set_out = if (5 * 60..15 * 60).contains(&minute) {
            now + 20
        } else {
            (now / 1440 + u64::from(minute >= 5 * 60)) * 1440 + 6 * 60
        };
        let place = self.trek_place(t.place);
        let yard = d.rooms[t.muster].spoken();
        let bn = self.name(by);
        let names = self.trek_names(&who);
        let when = if set_out <= now + 30 {
            "left what they were doing and started up with blankets and a flask".to_string()
        } else {
            "said they would start up at first light".to_string()
        };
        let text = if runner {
            format!(
                "{bn} came into {yard} at {} with the news that {} was hurt at {place}. {names} {when}.",
                clock(now),
                t.hurt.map_or("someone".into(), |h| self.name(h))
            )
        } else {
            format!(
                "By {} {} had not come home from {place}, and {bn} had been to the door twice. {bn} raised it at {yard}. {names} {when}.",
                clock(now),
                self.trek_names(&stranded),
            )
        };
        let tm = self.trek_mut(serial).unwrap();
        tm.search = Some(Search {
            by,
            raised: now,
            who: who.clone(),
            set_out,
            walking: false,
            found: None,
        });
        if runner {
            // The runner is home and has done their part.
            tm.party.retain(|&i| i != by);
            tm.runner = None;
            self.s.treks.of.remove(&by);
        }
        self.trek_note(serial, by, "alarm raised", who.first().copied(), text);
    }

    fn trek_search_leaves(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        let Some(search) = t.search.clone() else {
            return;
        };
        let who: Vec<Id> = search
            .who
            .iter()
            .copied()
            .filter(|&k| self.may_trek(k) && self.get(k).act != Travel)
            .collect();
        if who.is_empty() {
            // Try again in an hour with whoever is free then.
            if let Some(s) = self.trek_mut(serial).unwrap().search.as_mut() {
                s.set_out += 60;
            }
            return;
        }
        if let Some(s) = self.trek_mut(serial).unwrap().search.as_mut() {
            s.who = who.clone();
            s.walking = true;
        }
        let text = format!(
            "{} set out from {} for {} at {}.",
            self.trek_names(&who),
            self.s.data.rooms[t.muster].spoken(),
            self.trek_place(t.place),
            clock(self.s.clock.now)
        );
        for &k in &who {
            self.s.treks.of.insert(k, serial);
            self.trek_stir(k);
        }
        self.trek_note(serial, who[0], "search set out", who.get(1).copied(), text);
    }

    fn trek_found(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        let now = self.s.clock.now;
        let search = t.search.clone().unwrap();
        let place = self.trek_place(t.place);
        let stranded = t.party.clone();
        let h = t.hurt.unwrap_or(stranded[0]);
        let hn = self.name(h);
        let state = if t.meals == 0 {
            "cold, hungry and very glad to see them"
        } else {
            "cold, cheerful and very glad to see them"
        };
        let text = format!(
            "{} reached {place} at {}. {hn} was sitting up against the wall, {state}. They strapped the ankle, made tea, and started down together.",
            self.trek_names(&search.who),
            clock(now)
        );
        if let Some(s) = self.trek_mut(serial).unwrap().search.as_mut() {
            s.found = Some(now);
        }
        self.trek_stage(serial, Stage::Back);
        let event = self.trek_note(serial, search.who[0], "found", Some(h), text);
        self.trek_feed(&stranded, 160);
        self.trek_cheer(&stranded, 12, 40);
        for &i in &stranded {
            for &k in &search.who {
                self.fabric_owe(i, k, 6);
                self.trek_bond(i, k, 3, event);
                self.trek_bond(k, i, 2, event);
            }
        }
        for &i in stranded.iter().chain(&search.who) {
            self.trek_stir(i);
        }
    }

    // ----- home -------------------------------------------------------------

    fn trek_back(&mut self, serial: u32) {
        let t = self.trek(serial).cloned().unwrap();
        let now = self.s.clock.now;
        let helpers: Vec<Id> = t
            .search
            .as_ref()
            .filter(|s| s.found.is_some())
            .map_or(vec![], |s| s.who.clone());
        let all: Vec<Id> = t.party.iter().chain(&helpers).copied().collect();
        // A bad ankle sets the pace for everyone on the way down.
        if t.beats & 1 == 0 && t.hurt.is_some() {
            let on: Vec<Id> = all
                .iter()
                .copied()
                .filter(|&i| self.trek_on_trail(i, t.muster).is_some() || self.get(i).act == Travel)
                .collect();
            if on.len() == all.len() {
                self.trek_mut(serial).unwrap().beats |= 1;
                for &i in &on {
                    let a = self.get(i);
                    let extra = (a.end.saturating_sub(now)) * 6 / 10;
                    self.trek_delay(i, extra);
                }
            }
        }
        let home: Vec<Id> = all
            .iter()
            .copied()
            .filter(|&i| self.trek_at(i, t.muster))
            .collect();
        if home.len() < all.len() {
            if now >= t.since + 14 * 60 {
                let text = format!(
                    "The party split up on the way back from {}. They never all made it to {} together.",
                    self.trek_place(t.place),
                    self.s.data.rooms[t.muster].spoken()
                );
                self.trek_note(serial, t.leader, "turned back", None, text);
                self.trek_close(serial, End::Shelved);
            }
            return;
        }
        let leader = if home.contains(&t.leader) {
            t.leader
        } else {
            home.first().copied().unwrap_or(t.leader)
        };
        let place = self.trek_place(t.place);
        let yard = self.s.data.rooms[t.muster].spoken();
        let fetched = !helpers.is_empty();
        let names = self.trek_names(&t.party);
        let n = t.party.len();
        let mut text = if fetched {
            format!(
                "{} brought {names} down to {yard} at {}. Half the street came out to see them in.",
                self.trek_names(&helpers),
                clock(now)
            )
        } else if t.hurt.is_some() {
            format!(
                "{names} came into {yard} at {}, {} on a stick and all of them done in. They had got themselves home.",
                clock(now),
                t.hurt
                    .map_or(String::new(), |h| first(&self.name(h)).to_string())
            )
        } else if t.trouble >= 3 {
            format!(
                "{names} came home to {yard} at {}, wet, tired and already making it a better story than it was.",
                clock(now)
            )
        } else if t.trouble >= 1 {
            format!(
                "{names} came home to {yard} at {}, footsore and pleased with {}.",
                clock(now),
                if n == 1 { "it all" } else { "themselves" }
            )
        } else {
            format!(
                "{names} came home to {yard} from {place} at {}, {} and in no hurry to go indoors.",
                clock(now),
                if self.weather().precip {
                    "damp"
                } else if self.weather().celsius >= 12 {
                    "sunburnt"
                } else {
                    "red in the face from the wind"
                }
            )
        };
        if n == 1 && t.hurt.is_some() && !fetched {
            text = format!(
                "{names} came into {yard} at {} on a stick, one step at a time, and would not be helped the last few yards.",
                clock(now)
            );
        }
        if let Some(haul) = &t.haul {
            write!(
                text,
                " {} brought back {haul}.",
                if n == 1 { first(&names) } else { "They" }
            )
            .unwrap();
        }
        let event = self.trek_note(
            serial,
            leader,
            "came home",
            t.party.iter().copied().find(|&i| i != leader),
            text,
        );
        // What a night out together does.
        let gain = if t.trouble >= 2 { 3 } else { 2 };
        for &x in &t.party {
            for &y in &t.party {
                if x != y
                    && t.row
                        .is_none_or(|(a, b)| !((a, b) == (x, y) || (a, b) == (y, x)))
                {
                    self.trek_bond(x, y, gain, event);
                }
            }
            let me = if n == 1 {
                format!("I spent a night alone at {place}.")
            } else {
                format!(
                    "I spent a night at {place} with {}.",
                    self.trek_first_names(
                        &t.party
                            .iter()
                            .copied()
                            .filter(|&y| y != x)
                            .collect::<Vec<_>>()
                    )
                )
            };
            self.remember(x, event, me);
        }
        self.trek_cheer(&t.party, if t.trouble >= 3 { 2 } else { 8 }, 40);
        self.trek_close(serial, if fetched { End::Fetched } else { End::Home });
    }

    // ----- the clock --------------------------------------------------------

    /// Move every trip on. Called once for every batch of residents.
    pub(super) fn update_treks(&mut self) {
        self.trek_ideas();
        let now = self.s.clock.now;
        let live: Vec<(u32, Stage)> = self
            .s
            .treks
            .made
            .iter_mut()
            .filter(|t| t.stage != Stage::Done && now >= t.tick)
            .map(|t| {
                t.tick = now + 2;
                (t.serial, t.stage)
            })
            .collect();
        for (serial, stage) in live {
            let t = self.trek(serial).unwrap();
            match stage {
                Stage::Planning => {
                    let (leave, packed, next) = (t.leave, t.packed, t.next);
                    if now + 75 >= leave {
                        if !packed {
                            self.trek_pack(serial);
                        }
                        self.trek_muster(serial);
                    } else if !packed && now + 14 * 60 >= leave {
                        self.trek_pack(serial);
                    } else if !packed && now >= next {
                        self.trek_ask(serial);
                    }
                }
                Stage::Muster => self.trek_depart(serial),
                Stage::Out => {
                    self.trek_trail(serial);
                    self.trek_arrive(serial);
                }
                Stage::There => self.trek_camp(serial),
                Stage::Night => self.trek_night(serial),
                Stage::Held => self.trek_held(serial),
                Stage::Back => self.trek_back(serial),
                Stage::Done => {}
            }
        }
    }

    /// What a resident on a trip does next. True while the trip has them.
    pub(super) fn continue_trek(&mut self, i: Id) -> bool {
        let Some(&serial) = self.s.treks.of.get(&i) else {
            return false;
        };
        let Some(t) = self.trek(serial) else {
            self.s.treks.of.remove(&i);
            return false;
        };
        let (stage, place, muster, runner) = (t.stage, t.place, t.muster, t.runner);
        let searching = t.search.as_ref().is_some_and(|s| s.who.contains(&i));
        let found = t.search.as_ref().is_some_and(|s| s.found.is_some());
        let now = self.s.clock.now;
        let here = self.get(i).room;
        let minute = now % 1440;
        let to = match stage {
            Stage::Planning | Stage::Done => {
                self.s.treks.of.remove(&i);
                return false;
            }
            Stage::Muster => muster,
            Stage::Back => muster,
            Stage::Held if runner == Some(i) => muster,
            Stage::Held if searching && !found => place,
            _ => place,
        };
        if here != to {
            self.trek_walk(i, to);
            return true;
        }
        let night = !(6 * 60 + 30..21 * 60 + 40).contains(&minute);
        match stage {
            Stage::Night | Stage::Held if night && to == place && !searching => {
                let until = if minute < 6 * 60 + 30 {
                    6 * 60 + 30 - minute
                } else {
                    1440 - minute + 6 * 60 + 30
                };
                self.edit(i).plan = None;
                self.start(i, Sleep, here, until.max(5));
            }
            Stage::There | Stage::Held if to == place => {
                self.edit(i).plan = None;
                self.start(i, Rest, here, 20);
            }
            _ => {
                self.edit(i).plan = None;
                self.start(i, Wait, here, 4);
            }
        }
        true
    }

    /// The observer puts a word in the ear of whoever leads a trip. Returns
    /// what came of it in a sentence, or why it cannot be said now.
    pub fn trek_advise(&mut self, serial: u32, advice: Advice) -> Result<String, String> {
        let t = self.trek(serial).cloned().ok_or("That trip is over.")?;
        if t.stage == Stage::Done {
            return Err("That trip is over.".into());
        }
        let name = self.name(t.leader);
        let me = first(&name).to_string();
        match advice {
            Advice::Bring(_) | Advice::Leave(_) if t.packed => {
                return Err(format!("{me} has already packed."));
            }
            Advice::Leave(g) if t.must.contains(&g) => {
                return Err(format!("{me} promised a friend to take {}.", g.name()));
            }
            Advice::FetchHelp | Advice::SitTight | Advice::WalkOut
                if !matches!(t.stage, Stage::Out | Stage::There | Stage::Night) =>
            {
                return Err(match t.stage {
                    Stage::Planning | Stage::Muster => format!("{me} has not left yet."),
                    _ => format!("{me} has already decided."),
                });
            }
            _ => {}
        }
        if let Advice::Bring(g) = advice {
            let mut trial = t.clone();
            trial.advice.push((self.s.clock.now, advice, true));
            self.plan_pack(&mut trial);
            if trial.load() > FULL_LOAD {
                return Err(format!("{me} cannot carry {} as well.", g.name()));
            }
        }
        if t.advice.iter().any(|x| x.1 == advice) {
            return Err(format!("{me} has heard that already."));
        }
        let heeds = self.trek_heeds(&t, t.advice.len());
        let now = self.s.clock.now;
        self.trek_mut(serial)
            .unwrap()
            .advice
            .push((now, advice, heeds));
        let text = if heeds {
            format!(
                "A thought came to {name}: {}. {me} decided it was a good one.",
                advice.words()
            )
        } else {
            format!(
                "A thought came to {name}: {}. {me} shook it off; {me} knew better.",
                advice.words()
            )
        };
        self.trek_note(
            serial,
            t.leader,
            if heeds {
                "took advice"
            } else {
                "ignored advice"
            },
            None,
            text.clone(),
        );
        Ok(text)
    }

    /// What the asker would pack if nothing more were said, for whoever is
    /// thinking of saying something: each thing, and whether it is going.
    pub fn trek_packing(&self, serial: u32) -> Vec<(Gear, bool)> {
        let Some(t) = self.trek(serial) else {
            return vec![];
        };
        if t.packed {
            return Gear::ALL.into_iter().map(|g| (g, t.has(g))).collect();
        }
        let mut trial = t.clone();
        self.plan_pack(&mut trial);
        Gear::ALL.into_iter().map(|g| (g, trial.has(g))).collect()
    }
}

impl Sim {
    /// Each trip as the Chronicle tells it: the beats that made it a story,
    /// in order, under a headline that says how it came out.
    pub fn trek_told(&self, needle: &str) -> Vec<crate::stories::Told> {
        let d = &self.s.data;
        let mut out = vec![];
        for t in &self.s.treks.made {
            let Some(&(at, _)) = t.steps.last() else {
                continue;
            };
            let asked = t.asked.len();
            let refusals = t
                .asked
                .iter()
                .filter(|x| matches!(x.1, Reply::No(_)))
                .count();
            let ended = t.end.map(|e| e.1);
            let went = t.marks.iter().any(|m| m == "set out");
            // A plan nobody was asked about is not a story.
            if ended == Some(End::Shelved) && asked < 2 && !went {
                continue;
            }
            let place = self.trek_place(t.place);
            let who = self.trek_names(&t.party);
            let leader = self.name(t.leader);
            let one = t.party.len() == 1;
            let were = if one { "was" } else { "were" };
            let helpers = t.search.as_ref().map_or(vec![], |s| s.who.clone());
            let headline = match (t.stage, ended) {
                (_, Some(End::Fetched)) => format!("{who} {were} fetched down from {place}"),
                (_, Some(End::Shelved)) if t.marks.iter().any(|m| m == "turned back") => {
                    format!("{who} turned back from {place}")
                }
                (_, Some(End::Shelved)) if refusals >= 2 && one => {
                    format!("Nobody would go to {place} with {leader}")
                }
                (_, Some(End::Shelved)) => format!("{leader}'s night at {place} came to nothing"),
                (_, Some(End::Home)) if t.hurt.is_some() => {
                    format!("{who} limped home from {place}")
                }
                (_, Some(End::Home)) if t.row.is_some() => {
                    let (x, y) = t.row.unwrap();
                    format!("{} and {} fell out at {place}", self.name(x), self.name(y))
                }
                (_, Some(End::Home)) if t.trouble >= 2 => {
                    format!("{who} had a hard night at {place}")
                }
                (_, Some(End::Home)) if one => format!("{who} spent a night alone at {place}"),
                (_, Some(End::Home)) => format!("{who} spent a night at {place}"),
                (Stage::Planning, _) => format!("{leader} is getting up a party for {place}"),
                (Stage::Held, _) if t.search.is_some() => {
                    format!("People have gone up to {place} for {who}")
                }
                (Stage::Held, _) => format!(
                    "{who} {were} due back from {place} and {} not come",
                    if one { "has" } else { "have" }
                ),
                _ => format!("{who} {} away at {place}", if one { "is" } else { "are" }),
            };
            // The plain yeses are left to the headline; the answers with a
            // person in them are kept.
            let plain_yes = t.asked.iter().filter(|x| x.1 == Reply::Yes).count();
            let mut story = String::new();
            let mut joined = 0;
            for ((_, text), mark) in t.steps.iter().zip(&t.marks) {
                let keep = match mark.as_str() {
                    "joined" => {
                        joined += 1;
                        text.contains("condition")
                            || text.contains("anyway")
                            || plain_yes <= 1
                            || joined == 1
                    }
                    "declined" => refusals <= 2 || !text.contains("preferred a bed"),
                    "packed" => text.contains("behind") || text.contains("heavy"),
                    "arrived" => text.contains("already") || text.contains("heavier"),
                    _ => true,
                };
                if keep {
                    if !story.is_empty() {
                        story.push(' ');
                    }
                    story.push_str(text);
                }
            }
            if !needle.is_empty()
                && !story.to_lowercase().contains(needle)
                && !headline.to_lowercase().contains(needle)
            {
                continue;
            }
            let mut people = t.party.clone();
            for &(j, _) in &t.asked {
                if !people.contains(&j) {
                    people.push(j);
                }
            }
            for k in helpers {
                if !people.contains(&k) {
                    people.push(k);
                }
            }
            if !people.contains(&t.leader) {
                people.insert(0, t.leader);
            }
            let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
            let last = t.events.last().copied().unwrap_or(0);
            out.push(crate::stories::Told {
                opening: t.events.first().copied().unwrap_or(last),
                last,
                day: at / 1440,
                category: "Journeys",
                headline,
                story: crate::stories::brief(&story, &names),
                cited: t.events.clone(),
                people,
                rooms: vec![t.muster, t.place],
            });
        }
        out
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// "three hours and a quarter", near enough.
fn hours(minutes: Minute) -> String {
    let h = (minutes + 15) / 60;
    let part = (minutes + 15) % 60 / 30;
    match (h, part) {
        (0, _) => "half an hour".into(),
        (1, 0) => "an hour".into(),
        (1, _) => "an hour and a half".into(),
        (h, 0) => format!("{} hours", number(h as usize)),
        (h, _) => format!("{} and a half hours", number(h as usize)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(seed: u64, days: u64, rig: u8) -> Sim {
        let mut sim = Sim::new(seed, crate::ISLAND);
        sim.s.treks.rig = rig;
        sim.advance(days * 1440);
        sim
    }

    fn print(sim: &Sim) {
        for t in sim.treks() {
            println!(
                "\n== {} [{:?} {:?}] pack {:?} meals {} load {}",
                t.summary(sim),
                t.stage,
                t.end,
                t.pack,
                t.meals,
                t.load()
            );
            for (at, text) in &t.steps {
                println!("  d{} {} {text}", at / 1440, clock(*at));
            }
        }
    }

    #[test]
    fn promised_gear_and_advice_survive_packing() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let people: Vec<_> = (0..sim.s.data.people.len())
            .filter(|&i| sim.may_trek(i))
            .collect();
        let id = people
            .iter()
            .find_map(|&leader| {
                for &j in &people {
                    if leader != j {
                        sim.edit(leader).bonds.entry(j).or_default().trust = 20;
                    }
                }
                sim.trek_begin(leader, 5 * 1440)
            })
            .unwrap();
        let t = sim.trek_mut(id).unwrap();
        t.party.push(t.wanted[0]);
        t.must.push(Gear::Rope);
        assert!(sim.trek_advise(id, Advice::Leave(Gear::Rope)).is_err());
        let tip = Advice::Bring(Gear::Kit);
        sim.trek_advise(id, tip).unwrap();
        assert!(sim.trek_advise(id, tip).is_err());
        let plan = sim.trek_packing(id);
        sim.trek_pack(id);
        assert_eq!(plan, sim.trek_packing(id));
        assert!(sim.trek(id).unwrap().has(Gear::Rope));
        assert!(sim.trek_advise(id, Advice::Bring(Gear::Tent)).is_err());
    }

    #[test]
    #[ignore = "two full island weeks including a missed return"]
    fn overdue_party_is_found_and_released() {
        let sim = run(42, 15, 7);
        assert!(sim.audit().is_empty());
        assert!(sim.s.treks.of.is_empty());
        let stories = sim.trek_told("");
        let t = sim
            .treks()
            .iter()
            .find(|t| matches!(t.end, Some((_, End::Fetched))))
            .unwrap();
        assert!(t.search.as_ref().unwrap().found.is_some());
        assert!(t.marks.iter().any(|m| m == "alarm raised"));
        assert_eq!(t.events.len(), t.steps.len());
        assert!(stories.iter().any(|s| s.cited == t.events));
    }

    /// Reading aid: every trip of two weeks.
    #[test]
    #[ignore]
    fn journals() {
        let seed = std::env::var("TREK_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(42);
        let days = std::env::var("TREK_DAYS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(14);
        let rig = std::env::var("TREK_RIG")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let sim = run(seed, days, rig);
        print(&sim);
        println!("audit {:?}", sim.audit());
        println!("held by a trip: {:?}", sim.s.treks.of);
    }
}
