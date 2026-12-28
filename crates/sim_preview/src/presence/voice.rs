//! What Tanny says, read from the island as it stands.
//!
//! Tanny is an old BSR Sunbeam: dry, fond of the village, a gardener and a
//! cook who does not eat, a little inclined to mind other people's business.
//! The voice is understated; the facts are the sim's. Other Icons speak for
//! themselves when they are the one being watched.
use crate::Feed;
use sim_core::{Act, Content, Event, Id, Payload};

/// Where a line offers to take the viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Go {
    Person(usize),
    Room(usize),
}

/// One thing that can be said, with a key so it is not said twice.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fact {
    pub key: u64,
    pub text: String,
    pub go: Option<Go>,
}

const NOBODY: u64 = u32::MAX as u64;

fn key(who: u64, tag: &str, n: u64) -> u64 {
    let mut h: u32 = 0x811c9dc5;
    for b in tag.bytes().chain(n.to_le_bytes()) {
        h = (h ^ b as u32).wrapping_mul(0x01000193);
    }
    who << 32 | h as u64
}

/// Whether a key was made for something said about `who`.
pub(crate) fn belongs(key: u64, who: usize) -> bool {
    key >> 32 == who as u64
}

fn fact(who: usize, tag: &str, n: u64, text: String) -> Fact {
    Fact { key: key(who as u64, tag, n), text, go: None }
}

fn island(tag: &str, n: u64, text: String, go: Option<Go>) -> Fact {
    Fact { key: key(NOBODY, tag, n), text, go }
}

pub(crate) fn tanny(d: &Content) -> Option<usize> {
    d.people.iter().position(|p| p.name == "Tanny" && p.machine.is_some() && p.is_active())
}

fn first(d: &Content, who: usize) -> &str {
    let name = d.people[who].name.as_str();
    name.split(' ').next().unwrap_or(name)
}

fn choose<'a>(salt: u64, options: &[&'a str]) -> &'a str {
    options[(salt.wrapping_mul(0x9e3779b97f4a7c15) >> 33) as usize % options.len()]
}

fn number(n: u64) -> String {
    const ONES: [&str; 20] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    match n {
        0..=19 => ONES[n as usize].into(),
        20..=99 if n % 10 == 0 => TENS[(n / 10) as usize].into(),
        20..=99 => format!("{}-{}", TENS[(n / 10) as usize], ONES[(n % 10) as usize]),
        _ => n.to_string(),
    }
}

fn capital(text: &str) -> String {
    let mut c = text.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn lower(text: &str) -> String {
    let mut c = text.chars();
    c.next().map_or_else(String::new, |f| f.to_lowercase().chain(c).collect())
}

fn list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [a] => (*a).into(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn day(minute: u64) -> u64 {
    minute / 1440
}

/// "today", "yesterday", "on day 5": chronicle days count from one.
fn when(told: u64, now: u64) -> String {
    match now.saturating_sub(told) {
        0 => "today".into(),
        1 => "yesterday".into(),
        _ => format!("on day {}", told + 1),
    }
}

fn weather(feed: &Feed) -> String {
    let w = &feed.view.weather;
    let cold = match w.celsius {
        c if c < 0 => format!("{} below", number(c.unsigned_abs() as u64)),
        0 => "freezing".into(),
        c => format!("{} degrees", number(c as u64)),
    };
    let wind = match w.wind_kmh {
        0..=14 => "hardly a breath of wind",
        15..=34 => "a breeze off the water",
        35..=54 => "a stiff wind",
        _ => "blowing a gale",
    };
    let extra = match (w.fog, w.precip) {
        (true, _) => ", and fog you could lean on",
        (false, true) if w.celsius <= 0 => ", and snow with it",
        (false, true) => ", and wet with it",
        _ => "",
    };
    format!("{cold}, {wind}{extra}")
}

/// What an Icon is doing with itself, to follow "I'm".
fn doing(feed: &Feed, who: usize) -> String {
    let d = &feed.data;
    let Some(pose) = feed.view.poses.get(who) else {
        return "about".into();
    };
    let room = d.rooms[pose.room].spoken();
    match pose.act {
        Act::Work => match pose.duty.map(|duty| d.duties[duty].key.as_str()) {
            Some("reach-lookout-garden") => "in the beds in the old gun ring, weeding".into(),
            Some("reach-lookout-watch") => "keeping the watch. Nothing to report, which is the idea".into(),
            Some("reach-lookout-perimeter") => "walking the Lookout's perimeter, such as it is".into(),
            Some("reach-lookout-optics") => "cleaning the rangefinder. It only looks at birds now".into(),
            Some("reach-lookout-report") => "writing the watch report. Nobody reads it. I write it nicely anyway".into(),
            Some("reach-airstrip-sweep") => "walking the strip for stones".into(),
            Some("reach-airstrip-gear") => "repacking the response gear".into(),
            Some("reach-airstrip-ready") => "writing up the readiness board".into(),
            Some("reach-airstrip-cones") => "setting out the cones".into(),
            Some(_) => format!("at work at {room}"),
            None => format!("at {room}"),
        },
        Act::Sleep | Act::Service | Act::Wake => "on the dock, charging".into(),
        Act::Talk => match pose.partner {
            Some(q) => format!("having a word with {}", first(d, q)),
            None => "having a word with someone".into(),
        },
        Act::Travel => format!("walking over to {}", d.rooms[pose.dest].spoken()),
        Act::Assist => "lending a hand".into(),
        Act::Rest | Act::Personal | Act::Wait => format!("at {room}, doing nothing in particular"),
        _ => format!("at {room}"),
    }
}

pub(crate) fn greeting(feed: &Feed, tanny: usize) -> Fact {
    let hour = feed.view.minute % 1440 / 60;
    let open = choose(feed.seed + day(feed.view.minute), &[
        "Tanny here. You're through, and the picture's holding.",
        "Tanny here. I have you on the link.",
        "Tanny here. Good, you've come through clean.",
    ]);
    let hours = match hour {
        22..=23 | 0..=4 => " Most of the village is asleep, so mind your voice. Figuratively.",
        5..=8 => " The village is just getting up.",
        _ => "",
    };
    island(
        "greeting",
        0,
        format!(
            "{open} It's {}.{hours} I'm {}. Ask if you want anyone explained.",
            weather(feed),
            doing(feed, tanny)
        ),
        None,
    )
}

/// Tanny's own afternoon, when asked with nobody in view.
pub(crate) fn own_day(feed: &Feed, tanny: usize, asked: bool) -> Fact {
    let lead = if asked { "Nothing pressing that I can see." } else { "All quiet." };
    Fact {
        key: key(NOBODY, "own day", feed.view.minute / 30),
        text: format!("{lead} It's {}, and I'm {}. Come up if you like.", weather(feed), doing(feed, tanny)),
        go: Some(Go::Person(tanny)),
    }
}

pub(crate) fn no_more(feed: &Feed, speaker: usize, who: usize) -> Fact {
    let d = &feed.data;
    let text = if speaker != who || d.people[who].machine.is_none() {
        format!(
            "That's all I have on {}. People are entitled to some privacy, even from me.",
            first(d, who)
        )
    } else if d.people[who].name == "Tanny" {
        "That's quite enough about me.".into()
    } else {
        "That's me, more or less. Ask Tanny for the unflattering parts.".into()
    };
    fact(who, "no more", 0, text)
}

pub(crate) fn go_label(feed: &Feed, go: Go) -> String {
    match go {
        Go::Person(who) => format!("Show me {}", first(&feed.data, who)),
        Go::Room(room) => format!("Show me {}", feed.data.rooms[room].spoken()),
    }
}

fn status(feed: &Feed, a: usize, b: usize) -> &'static str {
    feed.view.tales.people.status(a, b)
}

/// Whom `who` holds responsible in an open quarrel with `other`.
fn blame(feed: &Feed, who: usize, other: usize) -> Option<Id> {
    feed.view.tales.people.between(who, other)[0].and_then(|tie| tie.rift).map(|rift| rift.blame)
}

fn friends(feed: &Feed, who: usize) -> Vec<usize> {
    let people = &feed.view.tales.people;
    people
        .bonds
        .get(who)
        .into_iter()
        .flatten()
        .filter(|&(&other, tie)| {
            tie.friends
                && other < feed.data.people.len()
                && feed.data.people[other].is_active()
                && status(feed, who, other) == "Friends"
        })
        .map(|(&other, _)| other)
        .collect()
}

fn estranged(feed: &Feed, who: usize) -> Vec<usize> {
    feed.view
        .tales
        .people
        .bonds
        .get(who)
        .into_iter()
        .flatten()
        .filter(|&(&other, _)| other < feed.data.people.len() && status(feed, who, other) == "Falling-out")
        .map(|(&other, _)| other)
        .collect()
}

/// The two of them, as Tanny would put it to someone who has just arrived.
fn pair(feed: &Feed, a: usize, b: usize) -> String {
    let d = &feed.data;
    let (an, bn) = (first(d, a), first(d, b));
    let salt = (a * 31 + b) as u64;
    let mut text = match status(feed, a, b) {
        "Falling-out" => {
            let fault = match (blame(feed, a, b), blame(feed, b, a)) {
                (Some(x), Some(y)) if x == y => format!(" Both put it down to {}.", first(d, x)),
                (Some(x), Some(y)) => format!(" {an} blames {}; {bn} blames {}.", first(d, x), first(d, y)),
                (Some(x), None) => format!(" {an} still holds {} responsible.", first(d, x)),
                (None, Some(y)) => format!(" {bn} still holds {} responsible.", first(d, y)),
                _ => String::new(),
            };
            format!("{an} and {bn} have fallen out, and haven't mended it.{fault} Watch the shoulders.")
        }
        "Friends" => format!(
            "{an} and {bn} are friends. {}",
            choose(salt, &[
                "Half the village runs on pairs like that.",
                "Proper ones. They'd deny it.",
                "It shows in how little they need to say.",
            ])
        ),
        "Acquaintances" => format!(
            "{an} and {bn} know each other to nod to. {}",
            choose(salt, &["We'll see.", "These things take a winter or two.", "Could go either way."])
        ),
        _ => format!("As far as I know {an} and {bn} have never properly spoken. First times are worth watching."),
    };
    if let Some(told) = feed
        .view
        .tales
        .every
        .iter()
        .rev()
        .find(|t| t.people.contains(&a) && t.people.contains(&b))
    {
        text.push_str(&format!(" For the record, {}: {}.", when(told.day, day(feed.view.minute)), lower_names(&told.headline)));
    }
    text
}

/// A headline as part of a sentence. Headlines open with a name or "The",
/// so only a leading article is lowered.
fn lower_names(headline: &str) -> String {
    let headline = headline.trim_end_matches('.');
    match headline.strip_prefix("The ") {
        Some(rest) => format!("the {rest}"),
        None => match headline.strip_prefix("A ") {
            Some(rest) => format!("a {rest}"),
            None => headline.into(),
        },
    }
}

fn intro(feed: &Feed, tanny: usize, who: usize) -> String {
    let d = &feed.data;
    let p = &d.people[who];
    let salt = who as u64 * 7 + feed.seed;
    let lead = choose(salt, &["That's", "You're looking at", "That one's"]);
    let age = capital(&number(p.age as u64));
    if p.age < 13 {
        let minders: Vec<&str> = p
            .family
            .parents
            .iter()
            .chain(&p.family.caregivers)
            .filter(|&&m| m < d.people.len() && m != who)
            .map(|&m| first(d, m))
            .take(2)
            .collect();
        let whose = if minders.is_empty() { String::new() } else { format!(" {}'s.", list(&minders)) };
        let likes = if p.likes.is_empty() {
            "Into everything.".to_string()
        } else {
            format!("Likes {}; into everything else as well.", p.likes)
        };
        return format!("{lead} {}. {age}.{whose} {likes}", p.name);
    }
    let work = d.rooms[p.job].spoken();
    let role = lower(&p.role);
    let mine = match status(feed, tanny, who) {
        "Friends" => " A friend of mine, as it happens.",
        "Falling-out" => " We are not, at present, speaking. My fault, probably.",
        _ => "",
    };
    let post = if role.is_empty() { format!("works at {work}") } else { format!("{role} at {work}") };
    let taste = match (p.likes.is_empty(), p.dislikes.is_empty()) {
        (false, false) => format!(" Likes {}, no patience for {}.", p.likes, p.dislikes),
        (false, true) => format!(" Likes {}.", p.likes),
        (true, false) => format!(" No patience for {}.", p.dislikes),
        (true, true) => String::new(),
    };
    format!("{lead} {}. {age}; {post}.{taste}{mine}", p.name)
}

/// An Icon found somewhere that is neither its post nor its dock can be
/// asked why. Sometimes there is a reason.
fn abroad(feed: &Feed, who: usize) -> Option<String> {
    let d = &feed.data;
    let p = &d.people[who];
    let pose = feed.view.poses.get(who)?;
    let here = &d.rooms[pose.room];
    if pose.room == p.home || pose.room == p.job || pose.act == Act::Travel {
        return None;
    }
    let place = here.spoken();
    Some(match (pose.act, pose.partner) {
        (Act::Talk, Some(q)) => format!("Why am I at {place}? {} is here. That's reason enough.", first(d, q)),
        (Act::Assist, _) => format!("Why am I at {place}? Somebody wanted a hand, and I have large ones."),
        _ if here.town != d.rooms[p.home].town => {
            format!("Why am I all the way out at {place}? I just felt like walking.")
        }
        _ => format!(
            "Why am I at {place}? {}",
            choose(who as u64 + day(feed.view.minute), &[
                "I just felt like walking.",
                "I like to see who's about. It keeps me civil.",
                "No reason. One is allowed.",
            ])
        ),
    })
}

/// Tanny on Tanny.
fn myself(feed: &Feed, tanny: usize) -> Vec<Fact> {
    let mut facts = myself_lines(feed, tanny);
    if let Some(text) = abroad(feed, tanny) {
        facts.insert(1, fact(tanny, "abroad", day(feed.view.minute), text));
    }
    if let Some(text) = low(feed, tanny) {
        facts.insert(1, fact(tanny, "low", day(feed.view.minute), text));
    }
    facts
}

/// What an Icon in low spirits owns up to. The village's custom is to go up
/// and sit with one who seems withdrawn.
fn low(feed: &Feed, who: usize) -> Option<String> {
    let pose = feed.view.poses.get(who)?;
    if feed.view.quiet.iter().any(|&(i, _)| i == who) {
        return Some(
            "I've stood down for a bit. Nobody's fault. It has been a day without a word in it, and I don't do well on those. Somebody will come. Somebody always does.".into(),
        );
    }
    (pose.spirits < -0.35 && pose.partner.is_none()).then(|| {
        "I'm a little low today, if I'm honest. It passes. Somebody usually comes up and sits a while; you might put the thought in a head.".into()
    })
}

fn myself_lines(feed: &Feed, tanny: usize) -> Vec<Fact> {
    let lines = [
        format!("That's me. Do I really stand like that? I'm {}.", doing(feed, tanny)),
        "I was built to settle arguments from a very long way off. These days I grow kale. I prefer the kale.".into(),
        "I don't eat. I cook anyway. People are polite about it, which is how I know it needs salt.".into(),
        "You come in through me, so I see what you look at. I try not to have opinions. I have opinions.".into(),
        "If I ever go quiet, come and sit at the Perch. People here do that for one of us who has gone a day without a word. Old custom. It works, I'm sorry to say.".into(),
    ];
    lines.into_iter().enumerate().map(|(n, text)| fact(tanny, "myself", n as u64, text)).collect()
}

/// Another Icon, answering for itself.
fn icon(feed: &Feed, who: usize) -> Vec<Fact> {
    let d = &feed.data;
    let p = &d.people[who];
    let now = doing(feed, who);
    let lines: Vec<String> = match p.name.as_str() {
        "Jetty" => vec![
            "Oh! Hello! You're the visitor. I'm Jetty. Tanny said somebody was on the link.".into(),
            format!("I'm {now}. It's more exciting than it looks. Slightly."),
            "I can see you, you know. A sort of shimmer over the grass. It's nice. Stay as long as you like!".into(),
            "If you ever want to see the island quickly, ask me. Tanny says I'm not to offer. So I haven't.".into(),
        ],
        "Spindle" => vec![
            "Visitor. I'm Spindle. Harbour's mine to mind.".into(),
            format!("I'm {now}."),
            "I used to pull wrecks off the rocks. Now I check moorings. Fewer wrecks that way round.".into(),
            "Mind the gulls. They were here before either of us.".into(),
        ],
        "Mica" => vec![
            "Hello, traveller on the wire. I'm Mica. Your signal comes through my yard, so in a sense we've met.".into(),
            format!("I'm {now}. The relays hum when they're content. Today, mostly."),
            "I keep the old voices: recordings, songs, people telling how it was. One day somebody will want them.".into(),
        ],
        _ => vec![
            format!("{}. I see you there, visitor.", p.name),
            format!("I'm {now}."),
            format!("{}. That's the short of me.", p.history),
        ],
    };
    let mut facts: Vec<Fact> =
        lines.into_iter().enumerate().map(|(n, text)| fact(who, "icon", n as u64, text)).collect();
    if let Some(text) = abroad(feed, who) {
        facts.insert(1, fact(who, "abroad", day(feed.view.minute), text));
    }
    facts
}

/// Everything worth saying about `who`, most telling first, and who says it.
pub(crate) fn about(feed: &Feed, tanny: usize, who: usize) -> (usize, Vec<Fact>) {
    let d = &feed.data;
    if who == tanny {
        return (tanny, myself(feed, tanny));
    }
    let p = &d.people[who];
    if p.machine.is_some() {
        return (who, icon(feed, who));
    }
    let name = first(d, who);
    let today = day(feed.view.minute);
    let pose = feed.view.poses.get(who);
    let mut facts = vec![fact(who, "intro", 0, intro(feed, tanny, who))];

    // What they are hoping for, or have just had come true.
    if let Some(g) = feed.view.granted.iter().rev().find(|g| g.who == who && day(g.at) + 2 >= today) {
        facts.push(fact(
            who,
            "granted",
            g.event,
            format!(
                "{name} {} {}. Wanted it since day {}. Look at the walk on them.",
                sim_core::wishes::did(d, g),
                when(day(g.at), today),
                g.wish.since / 1440 + 1
            ),
        ));
    }
    if let Some(w) = feed.view.wishes.get(who).and_then(Option::as_ref) {
        let words = sim_core::wishes::words(d, who, w);
        let how = sim_core::wishes::progress(w).map_or(String::new(), |p| format!(" {p}."));
        let help = match w.want.pursuit().filter(|p| p.playable()) {
            Some(_) => " You could lend a hand next time they're at it. I never said that.",
            None => "",
        };
        facts.push(fact(
            who,
            "wish",
            w.since,
            format!("What {name} wants just now is to {words}.{how}{help}"),
        ));
    }

    // Who they are with, right now.
    if let Some(other) = pose.and_then(|pose| pose.partner).filter(|&q| q != who && q < d.people.len()) {
        // Keyed by day: what lies between two people can change.
        facts.push(fact(who, "pair", (other as u64) << 16 | today, pair(feed, who, other)));
    }
    // Someone they are waiting for, or on the way to meet.
    if let Some((other, waiting)) = pose.and_then(|pose| pose.meeting).filter(|&(q, _)| q < d.people.len()) {
        let text = if waiting {
            format!(
                "{name} is waiting for {}. They agreed a time. Whether {} remembers is another matter.",
                first(d, other),
                first(d, other)
            )
        } else {
            format!("{name} is on the way to meet {}, as arranged. I do like it when people turn up.", first(d, other))
        };
        facts.push(Fact { go: Some(Go::Person(other)), ..fact(who, "meeting", (other as u64) << 16 | today, text) });
    }
    // An errand of the heart, for the one whose mind the inspector can read.
    if feed.view.focus.0 == who
        && let Some(reason) = crate::why::decision_reason(d, who, &feed.view.focus.1)
        && let Some(errand) = reason.strip_prefix("Going to ")
    {
        facts.push(fact(who, "why", feed.view.focus.1.start, format!("{name} is off to {errand}")));
    }
    // Low spirits, and the old custom.
    if pose.is_some_and(|pose| pose.spirits < -0.45 && pose.act != Act::Sleep) {
        facts.push(fact(
            who,
            "low",
            today,
            format!(
                "{name} is having a poor day of it. Company would help. You could put the thought in a friend's head; I'd call that neighbourly."
            ),
        ));
    }
    // Open quarrels.
    for other in estranged(feed, who) {
        if pose.is_some_and(|pose| pose.partner == Some(other)) {
            continue;
        }
        let fault = match blame(feed, who, other) {
            Some(x) if x == who => format!(" {name} knows whose fault it was, to be fair."),
            Some(x) => format!(" {name} puts it on {}.", first(d, x)),
            None => String::new(),
        };
        facts.push(Fact {
            go: Some(Go::Person(other)),
            ..fact(who, "rift", other as u64, format!("{name} and {} are not on terms.{fault}", d.people[other].name))
        });
    }
    // What you have done for them.
    if let Some(favor) = feed.view.rover_favors.iter().find(|f| f.who == who) {
        let runs = match favor.runs {
            1 => "a run".into(),
            n => format!("{} runs", number(n)),
        };
        facts.push(fact(
            who,
            "favor",
            favor.runs,
            format!("You've made {runs} for {name} with that cooler of yours. People here keep count. Kindly, but they keep it."),
        ));
    }
    // The Chronicle's latest about them, newest first.
    // One of each kind, and only those that name them: a storm is everyone's.
    let mut kinds = vec![];
    let told = feed.view.tales.of_person(who);
    let own = told.iter().rev().filter(|t| t.headline.contains(name)).filter(|t| {
        let new = !kinds.contains(&t.category);
        kinds.push(t.category);
        new
    });
    for (n, t) in own.take(3).enumerate() {
        let lead = match n {
            0 => choose(t.opening, &["On the record,", "Worth knowing,", "Local history,"]),
            1 => "Before that,",
            _ => "And",
        };
        facts.push(fact(
            who,
            "story",
            t.opening,
            format!("{lead} {}: {}.", when(t.day, today), lower_names(&t.headline)),
        ));
    }
    // Friends, or the lack of them.
    let close = friends(feed, who);
    if close.is_empty() {
        if p.age >= 16 {
            facts.push(fact(
                who,
                "alone",
                today / 7,
                format!("{name} hasn't anyone close just now, that I can see. It needn't stay that way. It rarely does here."),
            ));
        }
    } else {
        let names: Vec<&str> = close.iter().take(3).map(|&q| first(d, q)).collect();
        let more = if close.len() > 3 { ", among others" } else { "" };
        facts.push(Fact {
            go: Some(Go::Person(close[0])),
            ..fact(who, "friends", close.len() as u64, format!("{name} is close with {}{more}.", list(&names)))
        });
    }
    // Who they live with.
    let house: Vec<usize> = (0..d.people.len())
        .filter(|&q| q != who && d.people[q].home == p.home && d.people[q].is_active())
        .collect();
    let home = d.rooms[p.home].spoken();
    let text = match house.len() {
        0 => format!("{name} lives alone at {home}."),
        1..=3 => {
            let names: Vec<&str> = house.iter().map(|&q| first(d, q)).collect();
            format!("{name} shares {home} with {}.", list(&names))
        }
        n => format!("{name} lives at {home}, {} to the house.", number(n as u64 + 1)),
    };
    facts.push(Fact { go: house.first().map(|&q| Go::Person(q)), ..fact(who, "home", 0, text) });
    // Where they come from and where they mean to get to.
    let past = match (p.history.is_empty(), p.goal.is_empty()) {
        (false, false) => Some(format!(
            "The short version of {name}: {}. Wants to {}, one day.",
            lower(p.history.trim_end_matches('.')),
            p.goal
        )),
        (false, true) => Some(format!("The short version of {name}: {}.", lower(p.history.trim_end_matches('.')))),
        (true, false) => Some(format!("{name} wants to {}, one day. I'd not bet against it.", p.goal)),
        (true, true) => None,
    };
    if let Some(text) = past {
        facts.push(fact(who, "past", 0, text));
    }
    if !p.memory.is_empty() {
        facts.push(fact(who, "memory", 0, format!("And {name} has never forgotten that {}.", lower_first_name(&p.memory))));
    }
    (tanny, facts)
}

/// Content memories open with a name ("Eva forgot a rehearsal"): keep it.
fn lower_first_name(memory: &str) -> String {
    memory.trim_end_matches('.').to_string()
}

/// Things happening now that are worth going to see, best first.
pub(crate) fn around(feed: &Feed, tanny: usize) -> Vec<Fact> {
    let d = &feed.data;
    let v = &feed.view;
    let today = day(v.minute);
    let people = d.people.len().min(v.poses.len());
    let mut facts = vec![];

    // Two people on bad terms, talking.
    for a in 0..people {
        let Some(b) = v.poses[a].partner.filter(|&b| b > a && b < people) else {
            continue;
        };
        if v.poses[a].act == Act::Talk && status(feed, a, b) == "Falling-out" {
            facts.push(island(
                "rift talk",
                (a * 4096 + b) as u64 + today * 1_000_003,
                format!(
                    "{} and {} are talking, and they've not been on terms. I'd listen in. I am.",
                    first(d, a),
                    first(d, b)
                ),
                Some(Go::Person(a)),
            ));
            break;
        }
    }
    // Somebody at the very thing they have been wishing for: the best
    // reason on the island to take a rod or a cup.
    for (pursuit, who) in &v.pursuits {
        if !pursuit.playable() {
            continue;
        }
        let Some((one, w)) = who.iter().find_map(|&i| {
            let w = v.wishes.get(i)?.as_ref()?;
            (w.want.pursuit() == Some(*pursuit)).then_some((i, w))
        }) else {
            continue;
        };
        let how = match sim_core::wishes::progress(w) {
            Some(p) => format!(" {p}."),
            None => String::new(),
        };
        facts.push(island(
            "wish chance",
            one as u64 * 4099 + w.since,
            format!(
                "{} {} and wants to {}.{how}",
                d.people[one].name,
                pursuit.doing(),
                sim_core::wishes::words(d, one, w)
            ),
            Some(Go::Person(one)),
        ));
        break;
    }
    // Somebody sitting with an Icon that had gone quiet, or one still alone.
    if let Some(s) = v.sat.as_ref().filter(|s| s.at + 40 > v.minute && s.who < people && s.icon < people) {
        let text = if s.icon == tanny {
            format!("{} has come to sit with me. Nobody sent them. Come and look, if you like; I'm told I'm better company already.", first(d, s.who))
        } else if d.people[s.who].machine.is_some() {
            format!("{} dropped off the net, so {} has gone over to look. We do that for one another.", first(d, s.icon), first(d, s.who))
        } else {
            format!(
                "{} had gone quiet, and {} has walked over to sit with them. Nobody asked. That's the oldest custom we have; go and see it.",
                first(d, s.icon),
                first(d, s.who)
            )
        };
        facts.push(island("sat with", s.event, text, Some(Go::Person(s.icon))));
    } else if let Some(&(icon, since)) = v.quiet.iter().find(|&&(i, _)| i != tanny && i < people) {
        facts.push(island(
            "gone quiet",
            icon as u64 * 4099 + since,
            format!(
                "{} has gone quiet and stood down at {}. A day without a word does that to us. Somebody will go and sit. Somebody always does.",
                first(d, icon),
                d.rooms[d.people[icon].home].spoken()
            ),
            Some(Go::Person(icon)),
        ));
    }
    // A wish that came true in the last few hours.
    if let Some(g) = v.granted.iter().rev().find(|g| g.at + 240 > v.minute && g.who < people) {
        facts.push(island(
            "wish granted",
            g.event,
            format!(
                "{} {}. Wanted it since day {}. Go and look at the face on them.",
                d.people[g.who].name,
                sim_core::wishes::did(d, g),
                g.wish.since / 1440 + 1
            ),
            Some(Go::Person(g.who)),
        ));
    }
    // Someone standing waiting for someone.
    if let Some((a, b)) = (0..people).find_map(|a| match v.poses[a].meeting {
        Some((b, true)) if b < people => Some((a, b)),
        _ => None,
    }) {
        facts.push(island(
            "waiting",
            (a * 4096 + b) as u64 + today * 1_000_003,
            format!(
                "{} is at {}, waiting for {}. I know where {} is. I'm not telling either of them.",
                first(d, a),
                d.rooms[v.poses[a].room].spoken(),
                first(d, b),
                first(d, b)
            ),
            Some(Go::Person(a)),
        ));
    }
    if let Some(table) = &v.birthday {
        facts.push(island(
            "birthday",
            today,
            format!(
                "It's {}'s birthday. {} is seeing to a supper at {}.",
                first(d, table.celebrant),
                first(d, table.organizer),
                d.rooms[table.venue].spoken()
            ),
            Some(Go::Person(table.celebrant)),
        ));
    }
    if let Some(game) = &v.field_game
        && game.players.iter().flatten().next().is_some()
    {
        let n = game.players.iter().flatten().count();
        facts.push(island(
            "football",
            today * 8 + v.minute % 1440 / 180,
            format!(
                "There's a soccer match at {}: {} of them, next goal wins. It has been next goal wins for some time.",
                d.rooms[game.room].spoken(),
                number(n as u64)
            ),
            Some(Go::Room(game.room)),
        ));
    }
    // The mug, when it has just been blamed or moved (`sim_core::legends`).
    if let Some(l) = v.mug.and_then(|mug| v.legends.iter().find(|l| l.thing == mug))
        && let Some(thing) = v.story_object(l.thing)
    {
        use sim_core::Place;
        let fresh = |at: u64| at + 300 > v.minute && at <= v.minute;
        let (go, place) = match thing.place {
            Place::Carried(who) | Place::Worn(who) => (Go::Person(who), format!("in {}'s hands", first(d, who))),
            Place::Room(room) => (Go::Room(room), format!("at {}", d.rooms[room].spoken())),
            Place::Stored(c) => match d.containers[c].room {
                Some(room) => (Go::Room(room), format!("shut in a cupboard at {}", d.rooms[room].spoken())),
                None => (Go::Room(0), String::new()),
            },
        };
        if !place.is_empty() {
            if let Some(m) = l.marks.back().filter(|m| m.ill && fresh(m.at)) {
                let text = choose(m.event, &[
                    "{by} has just put something down to the Mug That Breaks the World. It was {place}. It is a mug. I have told them it is a mug.",
                    "The Mug is {place}, and {by} says it has done it again. I keep a tally. I don't believe the tally.",
                ])
                .replace("{by}", first(d, m.by))
                .replace("{place}", &place);
                facts.push(island("mug blamed", m.event, text, Some(go)));
            } else if let Some(p) = l.passes.back().filter(|p| fresh(p.at)) {
                let text = if p.took {
                    choose(p.event, &[
                        "{who} has picked up the Mug That Breaks the World and is walking about with it. Everyone is being very casual.",
                        "The Mug is on the move: {who} has it. Watch where it gets put down. People will.",
                    ])
                } else {
                    choose(p.event, &[
                        "{who} has just left the Mug That Breaks the World {place}. Nobody saw anything. Everybody knows.",
                        "The Mug is {place} now. {who} set it down and walked off quite fast.",
                    ])
                }
                .replace("{who}", first(d, p.who))
                .replace("{place}", &place);
                facts.push(island("mug moved", p.event, text, Some(go)));
            } else {
                facts.push(island(
                    "mug",
                    today / 3,
                    format!(
                        "If you want something to keep an eye on: the Mug That Breaks the World is {place}. Ask three people why it's called that. You'll get four answers."
                    ),
                    Some(go),
                ));
            }
        }
    }
    for camp in &v.camps {
        use sim_core::trek::Scene;
        if let (Scene::Pitching | Scene::Settled | Scene::Supper | Scene::Evening, Some(&lead)) =
            (camp.scene, camp.party.first())
        {
            let names: Vec<&str> = camp.party.iter().take(3).map(|&q| first(d, q)).collect();
            facts.push(island(
                "camp",
                camp.serial as u64,
                format!(
                    "{} are camped out at {} tonight. I can just make out the fire from here.",
                    capital(&list(&names)),
                    d.rooms[camp.place].spoken()
                ),
                Some(Go::Person(lead)),
            ));
            break;
        }
    }
    for (pursuit, who) in &v.pursuits {
        use sim_core::pursuits::Pursuit;
        let Some(&one) = who.first() else { continue };
        let text = match pursuit {
            Pursuit::Fishing => format!("{} has a line in the water. Patience of a heron.", first(d, one)),
            Pursuit::Cups => format!("{} is at the dice cups. Somebody is about to be called a liar.", first(d, one)),
            Pursuit::Cooking => format!("{} is at the stove. I could watch that all day. I have.", first(d, one)),
            Pursuit::Range => format!("{} is throwing at the range. Stand well back. Figuratively.", first(d, one)),
            Pursuit::BoardGame => format!("{} has the board out.", first(d, one)),
            Pursuit::Exercise => format!("{} is out running the ridge. In this.", first(d, one)),
            Pursuit::FieldGame | Pursuit::Ring | Pursuit::Conversation => continue,
        };
        facts.push(island("pursuit", *pursuit as u64 * 1009 + today * 8 + v.minute % 1440 / 180, text, Some(Go::Person(one))));
    }
    // Somebody low, whom a visit would help.
    if let Some(low) = (0..people).find(|&i| {
        i != tanny
            && d.people[i].machine.is_none()
            && d.people[i].is_active()
            && d.people[i].age >= 16
            && v.poses[i].spirits < -0.6
            && !matches!(v.poses[i].act, Act::Sleep | Act::Talk)
    }) {
        facts.push(island(
            "low",
            low as u64 + today * 4096,
            format!(
                "{} is low today. Somebody ought to look in. I would, but I'm three metres tall and it alarms the furniture.",
                d.people[low].name
            ),
            Some(Go::Person(low)),
        ));
    }
    // Tanny's own company, or want of it.
    if let Some(pose) = v.poses.get(tanny) {
        if let (Act::Talk, Some(q)) = (pose.act, pose.partner.filter(|&q| q < people)) {
            facts.push(island(
                "company",
                q as u64 + today * 4096,
                format!("{} has come by for a word with me. I'll be with you directly.", first(d, q)),
                Some(Go::Person(tanny)),
            ));
        } else if let Some(text) = low(feed, tanny) {
            facts.push(island("tanny low", today, text, Some(Go::Person(tanny))));
        }
    }
    if v.weather.wind_kmh >= 55 {
        facts.push(island(
            "gale",
            today,
            "It's blowing hard enough to close the crossings. Watch who takes whom in; you learn a lot about a village that way.".into(),
            None,
        ));
    }
    if v.rover_deliveries == 0 && !v.salt_stops.is_empty() {
        facts.push(island(
            "bot",
            0,
            "Your cooler is sitting at the depot, if you want hands. Well, a claw. There are people waiting on salt.".into(),
            None,
        ));
    }
    facts
}

/// What Tanny makes of something the visitor's bot just did.
pub(crate) fn deed(feed: &Feed, e: &Event) -> Option<Fact> {
    // A wish the visitor had a hand in: Tanny saw whose hand it was.
    if matches!(e.payload, Payload::Wish) {
        let g = feed.view.granted.iter().rev().find(|g| g.event == e.id && g.helped)?;
        let name = first(&feed.data, g.who);
        let text = choose(e.id, &[
            "That was your hand in it. {n} {did}, and will tell it as all their own doing. Let them.",
            "{n} {did}. I saw who steadied that. I shan't say a word.",
        ])
        .replace("{n}", name)
        .replace("{did}", &sim_core::wishes::did(&feed.data, g));
        return Some(island("wish helped", e.id, text, Some(Go::Person(g.who))));
    }
    if !matches!(e.payload, Payload::Bot) {
        return None;
    }
    let d = &feed.data;
    let name = first(d, e.actor);
    let text = match e.kind.as_str() {
        "bot bumped" => choose(e.id, &[
            "I felt that from up here. {n} will live. An apology would not go amiss.",
            "That was {n}. {n} was a person the last time I looked.",
            "Steady. You're a guest, and {n} bruises.",
        ])
        .replace("{n}", name),
        "bot scared the seals" => format!(
            "The seals will be back within the hour. {name}'s opinion of you may take a little longer."
        ),
        "saw the bot jump" => match &feed.view.rover_jump {
            Some(jump) => format!(
                "{}.{} metres, wheels off to wheels down, and {name} saw it. I've logged it. Nobody asked me to.",
                jump.decimetres / 10,
                jump.decimetres % 10
            ),
            None => format!("{name} saw that. So did I. Do it again."),
        },
        "decorated the bot" => format!("{name} has put something on your bot. I believe you've been adopted."),
        "wiped the bot down" => format!("{name} is cleaning your bot. You might take the hint about the puddles."),
        "mended the bot" => format!("{name} has beaten the dents out of you. That's a favour. They add up, here."),
        "pushed the bot free" => format!("{name} has pushed you free. We don't leave things stuck on this island. Not even you."),
        "wheeled the bot home" => format!("{name} wheeled your bot home while you were out. I didn't have to ask."),
        "bell came off" => "Your bell has come off. The street will be quieter. I'm of two minds.".into(),
        "bot brought a pile" => format!("A whole pile, delivered standing. {name} counted them twice."),
        "carried the bot’s salt back" => format!("{name} has carried back what you dropped. Do say thank you, in whatever way a cooler can."),
        _ => return None,
    };
    // The kitchens' own bots are pushed free and dressed up under the same
    // names. Those are the town's doing, and no news of the visitor's bot.
    if feed.view.town_bots.iter().any(|b| e.detail.contains(&b.name)) {
        return None;
    }
    Some(island("deed", e.id, text, None))
}

pub(crate) fn delivered(feed: &Feed, runs: u64) -> Fact {
    let text = match runs {
        1 => "First delivery. That's the salt in, and somebody's supper the better for it. Well done.".into(),
        n if n % 5 == 0 => format!("{} deliveries now. They've started to listen for your wheels.", capital(&number(n))),
        n => choose(n + feed.seed, &[
            "That's in. Somebody will salt their fish tonight and not think about why. That's the job.",
            "Delivered. I do like a thing arriving where it's wanted.",
            "In, and dry. Thank you.",
        ])
        .into(),
    };
    island("delivered", runs, text, None)
}

/// Back from a skip that began at minute `from`.
pub(crate) fn returned(feed: &Feed, tanny: usize, from: u64) -> Option<Fact> {
    let now = feed.view.minute;
    let days = day(now).checked_sub(day(from)).filter(|&n| n >= 1)?;
    let gone = match days {
        1 => "a day".into(),
        n => format!("{} days", number(n)),
    };
    let news = feed
        .view
        .tales
        .every
        .iter()
        .rev()
        .find(|t| t.day >= day(from))
        .map(|t| format!(" You missed this, {}: {}.", when(t.day, day(now)), lower_names(&t.headline)))
        .unwrap_or_else(|| " Nothing happened that would make the Chronicle. Those are good days too.".into());
    Some(island(
        "returned",
        now,
        format!("There you are. You were gone {gone}.{news} I'm {}.", doing(feed, tanny)),
        None,
    ))
}
