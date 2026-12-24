//! One resident's life, told as a day: where they went, what they chose and
//! why, who they met and what went wrong.
//!
//! Everything is folded from the kernel's event stream. The "why" of each
//! beat is the structured `Reason` the decision core attaches to the plan it
//! took; nothing here re-derives a motive. Repeated activity collapses.
use crate::*;
use std::collections::{BTreeMap, BTreeSet};

/// Something that happened during a stretch: a meeting, a setback, a word
/// heard. Repeats of the same kind of event within the stretch are counted,
/// and the latest wording kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    key: String,
    pub text: String,
    pub count: u32,
    /// It went wrong (the event's own outcome says so).
    pub bad: bool,
    /// The latest event it tells.
    pub event: u64,
    /// The other resident the event names, if any.
    pub other: Option<Id>,
}

/// One stretch of a resident's day: a choice they made, how many times
/// running they made it, the reason recorded with it, the walking it took
/// and what happened while it lasted.
#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    pub act: Option<Act>,
    pub time: Minute,
    /// "went to eat at The Kettle, Kettle Reach", or "Woke" for a day that
    /// opens on events before any choice.
    pub head: String,
    /// The recorded reason in words; empty when none was recorded.
    pub why: String,
    pub legs: u32,
    pub arrived: Minute,
    pub done: Minute,
    pub repeats: u32,
    pub notes: Vec<Note>,
    /// The room the choice was for.
    pub place: Option<Id>,
    /// The resident the choice named.
    pub peer: Option<Id>,
    /// The choice event itself (the first, when repeated).
    pub event: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Tally {
    decisions: u32,
    legs: u32,
    wages: u32,
    wrong: u32,
    met: BTreeSet<Id>,
    needs: BTreeMap<String, u32>,
}

/// One day of a resident's life, as recorded: how the hours went, the
/// counts the day's events add up to and its stretches in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    /// The 0-based day.
    pub index: u64,
    /// Minutes spent on each kind of choice, longest first (15 min or more).
    pub shape: Vec<(&'static str, u64)>,
    pub decisions: u32,
    /// The needs behind the day's choices, most frequent first.
    pub needs: Vec<(String, u32)>,
    pub legs: u32,
    pub wages: u32,
    pub wrong: u32,
    /// Everyone met, in id order.
    pub met: Vec<Id>,
    /// The stretches that began this day, oldest first.
    pub beats: Vec<Beat>,
}

/// "a, b and c".
fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

impl Day {
    /// "Working 5h25, on their own time 4h30, over meals 3h15 (walks
    /// included).", or nothing for a day with no hours kept.
    pub fn hours(&self) -> Option<String> {
        let spans: Vec<String> = self
            .shape
            .iter()
            .map(|(what, m)| format!("{what} {}h{:02}", m / 60, m % 60))
            .collect();
        (!spans.is_empty()).then(|| format!("{} (walks included).", capital(&spans.join(", "))))
    }

    /// The day in a few plain sentences: what moved them, how much they
    /// walked, whether they were paid and what went wrong. `met` names the
    /// people they saw; pass none to leave them out.
    pub fn summary(&self, met: &[String]) -> String {
        let mut out = vec![];
        let moved: Vec<String> = self
            .needs
            .iter()
            .take(3)
            .map(|(need, _)| {
                match need.as_str() {
                    "food" => "hunger",
                    "sleep" => "tiredness",
                    "ease" => "the need to rest",
                    "purpose" => "work",
                    "company" => "wanting company",
                    "play" => "their own pleasures",
                    "order" => "keeping house",
                    "upkeep" => "servicing",
                    other => other,
                }
                .to_string()
            })
            .collect();
        match (self.decisions, moved.is_empty()) {
            (0, _) => out.push("A day with no choices on record.".to_string()),
            (1, true) => out.push("They made one choice.".to_string()),
            (n, true) => out.push(format!("They made {n} choices.")),
            (1, false) => out.push(format!("They made one choice, moved by {}.", moved[0])),
            (n, false) => out.push(format!(
                "They made {n} choices, moved most by {}.",
                listed(&moved)
            )),
        }
        let paid = match self.wages {
            0 => None,
            1 => Some("were paid once".to_string()),
            2 => Some("were paid twice".to_string()),
            n => Some(format!("were paid {n} times")),
        };
        let walked = match self.legs {
            0 => None,
            1 => Some("made one journey on foot".to_string()),
            n => Some(format!("made {n} journeys on foot")),
        };
        let did: Vec<String> = [walked, paid].into_iter().flatten().collect();
        if !did.is_empty() {
            out.push(format!("They {}.", listed(&did)));
        }
        match self.wrong {
            0 => {}
            1 => out.push("One thing did not go their way.".to_string()),
            n => out.push(format!("{n} things did not go their way.")),
        }
        match met {
            [] => {}
            [.., _] if met.len() > 8 => out.push(format!(
                "They saw {} and {} others.",
                met[..6].join(", "),
                met.len() - 6
            )),
            _ => out.push(format!("They saw {}.", listed(met))),
        }
        out.join(" ")
    }
}

#[derive(Clone)]
pub struct Follow {
    needle: String,
    who: Option<Id>,
    beats: Vec<Beat>,
    days: BTreeMap<u64, Tally>,
}

/// "14:05" within a day.
pub fn hm(t: Minute) -> String {
    format!("{:02}:{:02}", t % 1440 / 60, t % 60)
}

/// The resident a follow request names, if it names one.
pub fn resident(sim: &Sim, needle: &str) -> Option<Id> {
    let n = needle.to_lowercase();
    let people = &sim.state().data.people;
    people
        .iter()
        .find(|p| p.name.to_lowercase() == n)
        .or_else(|| people.iter().find(|p| p.name.to_lowercase().contains(&n)))
        .map(|p| p.id)
}

/// What an islander calls a meal chosen at this minute of the day. Three
/// meals about six hours apart is the ordinary day; the odd hours get their
/// own names so a watcher can tell a shifted day from a usual one.
pub fn meal_name(minute: Minute) -> &'static str {
    match minute / 30 {
        8..=20 => "breakfast",
        21..=29 => "lunch",
        30..=33 => "late lunch",
        34..=42 => "supper",
        43..=47 => "late supper",
        _ => "night meal",
    }
}

/// The choice in a few words. `place` already reads "home" for the
/// resident's own house; `provider` is who offered the option (`Reason`).
fn deed(act: Act, place: &str, peer: Option<&str>, provider: &str) -> String {
    let with = peer.unwrap_or("someone");
    match act {
        Act::Eat if place == "home" => "ate at home".to_string(),
        Act::Eat => format!("went to eat at {place}"),
        Act::Sleep => format!("turned in at {place}"),
        Act::Work => format!("went to work at {place}"),
        Act::Rest => format!("rested at {place}"),
        Act::Personal => match provider {
            "chores" => format!("saw to chores at {place}"),
            "errands" => format!("ran an errand by way of {place}"),
            crate::angling::OFFER => format!("went down to the shore at {place} with a rod"),
            crate::angling::CREEL => format!("carried the catch up to {place}"),
            crate::cups::OFFER => format!("sat down to the dice cups at {place}"),
            crate::table_game::OFFER => format!("sat down to noughts and crosses at {place}"),
            crate::target_range::OFFER => format!("went up to shoot at {place}"),
            _ => format!("took some time for themselves at {place}"),
        },
        Act::Talk if provider == crate::carried::CARRY => {
            format!("headed to {place}, taking {with} something to eat")
        }
        Act::Talk if provider == crate::meetup::SORRY => {
            format!("went to find {with} at {place}, with an apology to make")
        }
        Act::Talk if provider == crate::meetup::MEETUP => {
            format!("went to {place} to meet {with}, as they had agreed")
        }
        Act::Talk => format!("sought out {with} at {place}"),
        Act::Assist => format!("went to help {with} at {place}"),
        Act::Wait => format!("waited at {place}"),
        Act::Fetch => format!("went to fetch materials from {place}"),
        Act::MendBoat => format!("went to mend a grounded skiff at {place}"),
        Act::Supply => format!("went for station parts by way of {place}"),
        other => format!("{other:?} at {place}").to_lowercase(),
    }
}

/// Why they chose it, when that is worth a line in a diary. The walk and the
/// cost of eating out weigh on nearly every choice, and a meal taken because
/// they were hungry explains itself, so those are left to the event's own
/// page (`Reason::explain`). What is told: a need grown urgent, a pull or a
/// deterrent out of the ordinary, a choice made for an unexpected reason and
/// a meal or sleep given up for it.
fn motive(act: Act, why: &Reason) -> String {
    let mut told = why.clone();
    told.factors.retain(|(name, d)| {
        !matches!(
            name.as_str(),
            "walk"
                | "eating out"
                | "urgency"
                | "appetite"
                | "temperament"
                | "scarcity"
                | "plan"
                | "commitment"
        ) && d.abs() >= 10
    });
    told.interrupted = told
        .interrupted
        .filter(|need| matches!(need, Need::Food | Need::Sleep));
    let expected = matches!(
        (act, told.need),
        (Act::Eat, Need::Food)
            | (Act::Sleep, Need::Sleep)
            | (Act::Rest, Need::Ease)
            | (Act::Talk | Act::Assist, Need::Company)
            | (Act::Personal, Need::Play | Need::Order)
            | (Act::Work | Act::Fetch | Act::Supply | Act::MendBoat, Need::Purpose)
    );
    let pressing = told.urgency >= 80 && told.need != Need::Purpose;
    if expected
        && !pressing
        && told.factors.is_empty()
        && told.interrupted.is_none()
        && !told.committed
    {
        return String::new();
    }
    told.tell()
}

/// "hello", "question": the things one resident brings to another
/// (`social.rs`), as the noun a refusal turns away.
fn overture(intent: &str) -> &'static str {
    match intent {
        "greet" => "hello",
        "chat" => "chat",
        "question" => "question",
        "complain" => "grumbling",
        "appreciate" => "kind word",
        "disagree" => "argument",
        "offer help" => "offer of a hand",
        "request help" => "request for a hand",
        "apologize" => "apology",
        _ => "",
    }
}

fn about(lead: &str, topic: Option<&str>) -> String {
    topic.map_or(String::new(), |t| format!("{lead} having to {t}"))
}

/// A conversation the followed resident opened, in their own diary.
/// `topic` is the job talk turned to ("mark essays"), when there was one.
fn opened(intent: &str, topic: Option<&str>, them: &str, accepted: bool) -> Option<String> {
    Some(match (intent, accepted) {
        ("greet", true) => format!("stopped to say hello to {them}"),
        ("chat", true) => format!("chatted with {them}{}", about(" about", topic)),
        ("question", true) => format!("asked {them}{}", about(" about", topic)),
        ("complain", true) => format!("grumbled to {them}{}", about(" about", topic)),
        ("appreciate", true) => format!("had a kind word for {them}"),
        ("disagree", true) => format!("disagreed with {them}{}", about(" over", topic)),
        ("offer help", true) => format!("offered {them} a hand, and it was taken"),
        ("request help", true) => format!("asked {them} for a hand, and got it"),
        ("apologize", true) => format!("apologized to {them}, and it was accepted"),
        ("greet", false) => format!("said hello to {them}, who had no time to stop"),
        ("chat", false) => format!("tried to chat with {them}, who had no time for it"),
        ("question", false) => format!("had a question for {them}, who had no time for it"),
        ("complain", false) => format!("started grumbling to {them}, who would not hear it"),
        ("appreciate", false) => format!("had a kind word for {them}, who brushed it off"),
        ("disagree", false) => format!("took issue with {them}, who would not be drawn"),
        ("offer help", false) => format!("offered {them} a hand and was turned down"),
        ("request help", false) => format!("asked {them} for a hand and was turned down"),
        ("apologize", false) => format!("apologized to {them}, who was not ready to hear it"),
        _ => return None,
    })
}

/// The same conversation in the diary of the resident it was brought to.
fn received(intent: &str, topic: Option<&str>, them: &str, accepted: bool) -> Option<String> {
    Some(match (intent, accepted) {
        ("greet", true) => format!("{them} stopped to say hello"),
        ("chat", true) => format!("{them} stopped to chat{}", about(" about", topic)),
        ("question", true) => format!("{them} came asking{}", about(" about", topic)),
        ("complain", true) => format!("{them} came grumbling{}", about(" about", topic)),
        ("appreciate", true) => format!("{them} had a kind word for them"),
        ("disagree", true) => format!("{them} disagreed with them{}", about(" over", topic)),
        ("offer help", true) => format!("{them} offered a hand, gladly taken"),
        ("request help", true) => format!("{them} asked for a hand, and got it"),
        ("apologize", true) => format!("{them} apologized, and it was accepted"),
        ("offer help", false) => format!("turned down {them}'s offer of a hand"),
        ("request help", false) => format!("turned down {them}'s request for a hand"),
        ("apologize", false) => format!("was not ready to hear {them}'s apology"),
        (i, false) if !overture(i).is_empty() => {
            format!("had no time for {them}'s {}", overture(i))
        }
        _ => return None,
    })
}

/// Splits "question about mark essays" into the intent and the job.
fn talk(detail: &str) -> (&str, Option<&str>) {
    match detail.split_once(" about ") {
        Some((intent, topic)) => (intent, Some(topic)),
        None => (detail, None),
    }
}

/// Drops "with 3 in hand": the purse is the ledger's business, not the diary's.
fn without_purse(text: &str) -> String {
    let Some(end) = text.find(" in hand") else {
        return text.to_string();
    };
    let Some(start) = text[..end].rfind(" with ") else {
        return text.to_string();
    };
    if !text[start + 6..end].chars().all(|c| c.is_ascii_digit()) {
        return text.to_string();
    }
    let head = text[..start].trim_end_matches(',');
    format!("{head}{}", &text[end + 8..])
}

/// Drops "(120 uses left)": a tool's wear belongs to the tool's own page.
fn without_uses(text: &str) -> String {
    let mut out = text.to_string();
    while let Some(open) = out.find(" (") {
        let Some(close) = out[open..].find(')').map(|k| k + open) else {
            break;
        };
        let inside = &out[open + 2..close];
        if inside.contains(" uses ") {
            out.replace_range(open..=close, "");
        } else {
            break;
        }
    }
    out
}

/// Puts a name where a log line holds a bare "#12" for the other resident.
fn without_ids(text: &str, other: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('#') {
        let digits = rest[at + 1..]
            .chars()
            .take_while(char::is_ascii_digit)
            .count();
        out.push_str(&rest[..at]);
        out.push_str(if digits == 0 { "#" } else { other });
        rest = &rest[at + 1 + digits..];
    }
    out + rest
}

/// A log line written in the present tense, moved into the diary's past.
fn past(text: &str) -> String {
    const VERBS: [(&str, &str); 22] = [
        ("is laid ", "was laid "),
        ("is ill", "fell ill"),
        ("is ", "was "),
        ("are ", "were "),
        ("has been ", "was "),
        ("hauls ", "hauled "),
        ("lays ", "laid "),
        ("shutters ", "shuttered "),
        ("looks ", "looked "),
        ("takes ", "took "),
        ("sets ", "set "),
        ("signs ", "signed "),
        ("joins ", "joined "),
        ("grins ", "grinned "),
        ("appreciates ", "appreciated "),
        ("leaves ", "left "),
        ("spends ", "spent "),
        ("needs ", "needed "),
        ("sits ", "sat "),
        ("waits ", "waited "),
        ("brings ", "brought "),
        ("consumed ", "ate "),
    ];
    let mut out = text.to_string();
    for (now, then) in VERBS {
        if let Some(rest) = text.strip_prefix(now) {
            out = format!("{then}{rest}");
            break;
        }
    }
    out.replace(" and doubles ", " and doubled ")
        .replace(" and waits ", " and waited ")
        .replace(" and cuts ", " and cut ")
}

/// "1 things" and its kin, as the logs count them.
fn counted(text: &str) -> String {
    let mut out = text.to_string();
    for (odd, even) in [
        ("1 things", "1 thing"),
        ("1 suppers", "1 supper"),
        ("1 practice days", "1 practice day"),
        ("1 seed lots", "1 seed lot"),
        ("1 trip(s)", "1 trip"),
    ] {
        // "11 things" keeps its plural.
        let mut from = 0;
        while let Some(at) = out[from..].find(odd).map(|k| k + from) {
            if out[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_digit())
            {
                from = at + odd.len();
            } else {
                out.replace_range(at..at + odd.len(), even);
                from = at + even.len();
            }
        }
    }
    out.replace(" trip(s)", " trips")
}

/// "made rowing skiff from 8 kg of reclaimed steel and 5 kg of tarred rope",
/// out of "rowing-skiff: made rowing skiff using 8 reclaimed steel kg, 5 tarred rope kg".
fn crafted(detail: &str) -> String {
    let body = detail.split_once(": ").map_or(detail, |x| x.1);
    let Some((made, inputs)) = body.split_once(" using ") else {
        return body.to_string();
    };
    let parts: Vec<String> = inputs
        .split(", ")
        .map(|part| {
            let part = part.trim_end_matches(" kg");
            match part.split_once(' ') {
                Some((n, what)) if n.chars().all(|c| c.is_ascii_digit()) => {
                    format!("{n} kg of {what}")
                }
                _ => part.to_string(),
            }
        })
        .collect();
    format!("{made} from {}", listed(&parts))
}

/// Why an activity did not come off, in the resident's own terms.
fn setback(detail: &str) -> String {
    match detail {
        "counter line full" => "found the line at the counter too long to join".into(),
        "partner busy" | "no longer a good time to talk" => {
            "found it was not a good moment for them".into()
        }
        "nothing to fetch" => "found nothing left to fetch".into(),
        "no carried meal" => "found the packed meal gone".into(),
        "no seat or meal" => "found neither a seat nor a meal to be had".into(),
        "full room" => "found the room full".into(),
        "ferry at capacity" => "found the ferry full".into(),
        "gave up waiting for a counter seat" => "gave up waiting for a seat at the counter".into(),
        "no boat ready" => "found no boat ready".into(),
        other => match other.strip_prefix("counter closed: ") {
            Some(why) => format!("was turned away at the counter: {why}"),
            None => format!("it did not come off: {other}"),
        },
    }
}

impl Follow {
    /// The followed resident's recent days, told from the kernel's bounded
    /// event ring: what a live observer can show without keeping a history.
    pub fn recent(sim: &Sim, who: Id) -> String {
        let mut f = Self::new("");
        f.who = Some(who);
        for e in sim.state().events.iter() {
            f.observe(sim, e);
        }
        f.render(sim) + &lore(sim, who)
    }

    pub fn new(needle: &str) -> Self {
        Self {
            needle: needle.to_string(),
            who: None,
            beats: vec![],
            days: BTreeMap::new(),
        }
    }

    /// Follow one resident by id.
    pub fn of(who: Id) -> Self {
        let mut f = Self::new("");
        f.who = Some(who);
        f
    }

    pub fn who(&self) -> Option<Id> {
        self.who
    }

    /// Forget the stretches and counts of days before `day`.
    pub fn forget_before(&mut self, day: u64) {
        self.beats.retain(|b| b.time / 1440 >= day);
        self.days = self.days.split_off(&day);
    }

    fn name(sim: &Sim, id: Id) -> String {
        sim.state()
            .data
            .people
            .get(id)
            .map_or("somebody".to_string(), |p| p.name.clone())
    }

    /// Where, as the resident would say it: "home", a place in their own
    /// settlement by its name alone, and anywhere else with its settlement.
    fn place(sim: &Sim, me: Id, room: Id) -> String {
        let data = &sim.state().data;
        let Some(r) = data.rooms.get(room) else {
            return "somewhere".to_string();
        };
        if let Some(home) = data.people.get(me).map(|p| p.home) {
            if data.household_room(room) == data.household_room(home) {
                return "home".to_string();
            }
            if data.district(room) == data.district(home) {
                return Self::room(sim, room);
            }
        }
        match data.settlements.iter().find(|t| t.key == r.town) {
            Some(town) => format!("{}, {}", Self::room(sim, room), town.name),
            None => Self::room(sim, room),
        }
    }

    /// "the Market", "Keene House": a household's rooms go by name alone.
    fn room(sim: &Sim, room: Id) -> String {
        match sim.state().data.rooms.get(room) {
            Some(r) if r.private || r.name.starts_with("The ") => r.name.clone(),
            Some(r) => format!("the {}", r.name),
            None => "somewhere".to_string(),
        }
    }

    /// The counter a settlement's residents trade word about.
    fn counter(sim: &Sim, near: Id) -> String {
        let data = &sim.state().data;
        let town = &data.index.towns[data.district(near)];
        Self::room(sim, data.objects[town.primary].room)
    }

    /// An event of the followed resident's own, in the diary's words.
    /// `None` leaves it out: it says nothing a reader would miss.
    fn told(sim: &Sim, me: Id, e: &Event, other: Option<Id>) -> Option<String> {
        let data = &sim.state().data;
        let my_name = data.people.get(me).map_or("somebody", |p| p.name.as_str());
        let them = other.map_or("someone".to_string(), |o| Self::name(sim, o));
        let detail = e.detail.strip_prefix(my_name).unwrap_or(&e.detail);
        let detail = detail.trim().trim_start_matches(", ");
        let stuff = |id: Id| {
            data.resources
                .get(id)
                .map_or("material", |r| r.name.as_str())
        };
        let text = match (e.system.as_str(), e.kind.as_str(), &e.payload) {
            // Traffic and the wear of the ground are not the walker's story.
            ("route", "yield", _) | ("roads", "worn", _) | ("trail", _, _) => return None,
            ("objects", "closed umbrella" | "made", _) => return None,
            // The chore that did the shopping says what was bought and from whom.
            ("items", "bought", _) | ("economy", "sale", _) => return None,
            ("items", "take", _) if detail.contains(" larder: taken ") => return None,
            // A bowl from a pot has a cook, and sometimes a catch behind it.
            ("items", "ate", _)
                if e
                    .parents
                    .first()
                    .is_some_and(|&p| sim.kitchens().pot_of(p).is_some()) =>
            {
                let pot = sim.kitchens().pot_of(e.parents[0]).unwrap();
                let dish = crate::kitchen::dish_name(data, pot.dish);
                let place = Self::room(sim, e.room);
                let whose = if pot.cook == me {
                    "their own".to_string()
                } else {
                    format!("{}'s", Self::name(sim, pot.cook))
                };
                let origin = if let Some(share) = pot.from.iter().find(|s| s.who == me) {
                    format!(", made with the {} they had brought in themselves", stuff(share.resource))
                } else {
                    pot.origin(data, e.time)
                        .map_or(String::new(), |o| format!(", made with {o}"))
                };
                return Some(format!("ate {whose} {dish} at {place}{origin}"));
            }
            // A bowl taken for someone and carried over (`carried.rs`).
            ("kitchen", "took a bowl" | "carried a bowl", _) => detail.to_string(),
            // A bowl given up across the table (`last_bowl.rs`).
            ("kitchen", "gave up a bowl" | "offered a bowl" | "split a bowl", _) => detail.to_string(),
            // How a pot came out, and what was said of it (`stove.rs`).
            (
                "kitchen",
                "pot salty" | "pot caught" | "pot fine" | "praised the pot" | "remarked on the pot",
                _,
            ) => detail.to_string(),
            ("meetup", _, _) => detail.to_string(),
            (crate::angling::SYSTEM, _, _) => detail.to_string(),
            ("kitchen", "thanked the cook", _) => {
                let dish = detail
                    .split(" for the ")
                    .nth(1)
                    .and_then(|rest| rest.split(':').next())
                    .unwrap_or("meal");
                format!("thanked {them} for the {dish}")
            }
            ("social", "feud", _) => {
                format!("fell into a feud with {them} and will not sit with them")
            }
            ("social", "mend", _) => format!("let the grudge against {them} go"),
            (
                "social",
                "gossip",
                Payload::Standing {
                    teller,
                    hearer,
                    about,
                    shift,
                },
            ) => format!(
                "{} spoke {} of {} to {}",
                Self::name(sim, *teller),
                if *shift > 0 { "well" } else { "ill" },
                Self::name(sim, *about),
                Self::name(sim, *hearer)
            ),
            ("social", "accepted", Payload::Exchange { intent, .. })
                if detail.starts_with(intent.as_str()) =>
            {
                // Once the words are on record they say what it was about.
                let (_, topic) = talk(detail);
                let topic = topic.filter(|_| e.said.is_empty());
                opened(intent, topic, &them, true).unwrap_or_else(|| detail.to_string())
            }
            ("social", "declined", _) => {
                opened(detail, None, &them, false).unwrap_or_else(|| detail.to_string())
            }
            ("social", "share", Payload::Service { closed, .. }) => format!(
                "told {them} that {} was {}{}",
                Self::counter(sim, e.room),
                if *closed { "shut" } else { "open" },
                if detail.starts_with("Competing") {
                    ", though they had heard otherwise"
                } else {
                    ""
                }
            ),
            ("social", "stranded", _) => {
                let wind = detail.split(" with #").next().unwrap_or(detail);
                format!("was {wind}, alongside {them}")
            }
            ("social", "revisit", _) => format!(
                "went looking for {them} to repay a favor, {}",
                if detail.ends_with("true") {
                    "and found them free"
                } else {
                    "but they were not to be had"
                }
            ),
            ("social", _, _) => {
                let said = past(&without_ids(detail, &them));
                if other.is_none() || said.contains(them.as_str()) {
                    said
                } else {
                    format!("{said} with {them}")
                }
            }
            ("activity", "failed", _) => setback(detail),
            ("weather", "heard", _) => match other {
                Some(_) if detail == "from a neighbour" => {
                    format!("heard the forecast from {them}")
                }
                _ => format!("heard the forecast {detail}"),
            },
            ("weather", "corrected bulletin", _) => {
                format!("read the corrected forecast {detail}")
            }
            ("perception", _, Payload::Service { closed: true, cause, .. }) => {
                let counter = Self::counter(sim, e.room);
                match cause {
                    Some(why) => format!("found {counter} shut: {why}"),
                    None => format!("found {counter} shut"),
                }
            }
            ("perception", _, _) => format!("noticed: {detail}"),
            ("work", "duty" | "tool duty", _) => {
                // "(Walking the perimeter, 95 min)" repeats the sentence before it.
                match detail.rfind(" (") {
                    Some(at) if detail.ends_with(" min)") => detail[..at].to_string(),
                    _ => detail.to_string(),
                }
            }
            ("chore", "begin", _) if detail.starts_with("is ") => {
                let doing = &detail[3..];
                let cut = [" with ", ", using "]
                    .iter()
                    .filter_map(|mark| doing.find(mark))
                    .min()
                    .unwrap_or(doing.len());
                format!("began {}", &doing[..cut])
            }
            (
                "resources",
                "harvest",
                Payload::Harvest {
                    resource: Some(resource),
                    kg,
                    destination,
                    ..
                },
            ) => match (kg, destination) {
                (0, _) => format!("came away without any {}", stuff(*resource)),
                (kg, Some(room)) => format!(
                    "gathered {kg} kg of {} for {}",
                    stuff(*resource),
                    Self::room(sim, *room)
                ),
                (kg, None) => format!("gathered {kg} kg of {}", stuff(*resource)),
            },
            (
                "resources",
                "haul",
                Payload::Haul {
                    resource,
                    kg,
                    destination,
                    ..
                },
            ) => format!(
                "hauled {kg} kg of {} to {}",
                stuff(*resource),
                Self::room(sim, *destination)
            ),
            (
                "resources",
                "fetch",
                Payload::Fetch {
                    resource, kg, from, ..
                },
            ) => {
                if *kg == 0 {
                    format!(
                        "left the {} where it lay at {}",
                        stuff(*resource),
                        Self::room(sim, *from)
                    )
                } else {
                    format!(
                        "picked up {kg} kg of {} at {}",
                        stuff(*resource),
                        Self::room(sim, *from)
                    )
                }
            }
            (
                "resources",
                "deliver",
                Payload::Deliver {
                    resource, kg, to, ..
                },
            ) => format!(
                "carried {kg} kg of {} to {}",
                stuff(*resource),
                Self::room(sim, *to)
            ),
            ("production", "crafted", _) => crafted(detail),
            ("roads", "repair", _) => {
                // "... patched road section 500 to the Market (Lantern Bay) on the day-3 shift ..."
                let to = detail
                    .split_once(" to the ")
                    .and_then(|(_, rest)| rest.split(" (").next())
                    .filter(|name| !name.is_empty());
                match to {
                    Some(name) => format!("patched a worn stretch of the road to the {name}"),
                    None => "patched a worn stretch of road".to_string(),
                }
            }
            ("pastime", kind, _) if detail.contains(" via ") => {
                let (hobby, rest) = detail.split_once(" via ").unwrap_or((detail, ""));
                let via = rest.split(" (").next().unwrap_or("someone");
                if kind == "suggested" {
                    format!("talked about {hobby} with {via}")
                } else {
                    format!("practised {hobby}, which {via} had suggested")
                }
            }
            _ => past(detail),
        };
        // "Eli and Dina baked it" is, in Eli's diary, "With Dina, baked it".
        let text = match text.strip_prefix(&format!("and {them} ")) {
            Some(rest) if other.is_some() => format!("with {them}, {rest}"),
            _ => text,
        };
        // Their own name further on in the line is "they" or "them" here.
        let text = text
            .replace(&format!("how {my_name} "), "how they ")
            .replace(&format!(" and {my_name} "), " and they ")
            .replace(&format!(". {my_name} "), ". They ")
            .replace(&format!("{my_name}'s"), "their")
            .replace(my_name, "them");
        Some(counted(&without_uses(&without_purse(
            text.trim_end_matches('.'),
        ))))
    }

    /// Someone else's event that names the followed resident.
    fn brought(sim: &Sim, me: Id, e: &Event) -> String {
        let them = Self::name(sim, e.actor);
        let my_name = Self::name(sim, me);
        let text = match (e.system.as_str(), e.kind.as_str(), &e.payload) {
            (_, _, Payload::Decision(plan)) => match plan.act {
                Act::Talk => format!("{them} came looking for a word"),
                Act::Assist => format!("{them} came to lend a hand"),
                _ => format!("{them} came over"),
            },
            ("social", "accepted", Payload::Exchange { intent, .. })
                if e.detail.starts_with(intent.as_str()) =>
            {
                let (_, topic) = talk(&e.detail);
                let topic = topic.filter(|_| e.said.is_empty());
                received(intent, topic, &them, true)
                    .unwrap_or_else(|| format!("{them} stopped for a word"))
            }
            ("social", "declined", _) if !overture(&e.detail).is_empty() => {
                received(&e.detail, None, &them, false)
                    .unwrap_or_else(|| format!("had no time for {them}"))
            }
            ("social", "share", Payload::Service { closed, .. }) => format!(
                "heard from {them} that {} was {}{}",
                Self::counter(sim, e.room),
                if *closed { "shut" } else { "open" },
                if e.detail.starts_with("Competing") {
                    ", against what they had heard before"
                } else {
                    ""
                }
            ),
            ("social", "stranded", _) => {
                let wind = e.detail.split(" with #").next().unwrap_or(&e.detail);
                format!("was {wind}, alongside {them}")
            }
            ("social", "revisit", _) => format!("{them} came looking to repay a favor"),
            ("kitchen", "pot on", Payload::Item { item, .. }) => {
                let data = &sim.state().data;
                let stuff = sim
                    .kitchens()
                    .pot_of(e.id)
                    .and_then(|pot| pot.from.iter().find(|s| s.who == me))
                    .map_or("catch", |s| data.resources[s.resource].name.as_str());
                return format!(
                    "{them} cooked {} at {} with the {stuff} they had brought in",
                    crate::kitchen::dish_name(data, *item),
                    Self::room(sim, e.room)
                );
            }
            ("kitchen", "carried a bowl" | "gave up a bowl" | "offered a bowl" | "split a bowl", _) => {
                e.detail.clone()
            }
            (
                "kitchen",
                "pot salty" | "pot caught" | "pot fine" | "praised the pot" | "remarked on the pot",
                _,
            ) => e.detail.clone(),
            // The one who did not come, in their own diary.
            ("meetup", "stood up", _) => format!(
                "left {them} waiting at {}. {}",
                sim.meeting_place(e.room),
                e.detail.split_once(". ").map_or("", |(_, why)| why).trim_end_matches('.')
            ),
            ("meetup", _, _) => e.detail.clone(),
            (crate::angling::SYSTEM, _, _) => e.detail.clone(),
            ("kitchen", "thanked the cook", _) => {
                let dish = e
                    .detail
                    .split(" for the ")
                    .nth(1)
                    .and_then(|rest| rest.split(':').next())
                    .unwrap_or("meal");
                format!("{them} thanked them for the {dish}")
            }
            ("weather", "heard", _) => format!("passed the forecast on to {them}"),
            ("weather", "check_on", _) => format!("{them} looked in ahead of the storm"),
            ("weather", "shelter", _) => format!("{them} took them in for the storm"),
            ("pastime", _, _) if e.detail.contains(" via ") => {
                let hobby = e.detail.split(" via ").next().unwrap_or("a pastime");
                format!("talked about {hobby} with {them}")
            }
            _ => {
                let said = without_ids(&e.detail, &my_name);
                if said.starts_with(them.as_str()) {
                    said
                } else {
                    format!("{them} {}", past(&said))
                }
            }
        };
        let text = text
            .replace(&format!(" and {my_name} "), " and they ")
            .replace(&format!(". {my_name} "), ". They ")
            .replace(&format!("{my_name}'s"), "their")
            .replace(my_name.as_str(), "them");
        counted(&without_uses(&without_purse(text.trim_end_matches('.'))))
    }

    /// A conversation's note with what was said: `Chatted with Bea Orr.
    /// Min: "Still keen on rowing, Bea?" Bea: "Whenever there's a free hour."`
    fn quoted(sim: &Sim, e: &Event, text: String) -> String {
        let talk = match e.system.as_str() {
            "social" => matches!(e.kind.as_str(), "accepted" | "declined"),
            "romance" | "spirit" | "kitchen" | crate::angling::SYSTEM => true,
            crate::target_range::OFFER | crate::cups::OFFER => true,
            "meetup" => e.kind != "made" && e.kind != "said sorry",
            _ => false,
        };
        if e.said.is_empty() || !talk {
            return text;
        }
        let lines: Vec<String> = e
            .said
            .iter()
            .map(|line| {
                let name = Self::name(sim, line.who);
                format!("{}: \"{}\"", name.split(' ').next().unwrap_or(&name), line.text)
            })
            .collect();
        format!("{}. {}", text.trim_end_matches('.'), lines.join(" "))
    }

    fn note(&mut self, e: &Event, text: String, bad: bool, other: Option<Id>) {
        if self.beats.is_empty() {
            self.beats.push(Beat {
                act: None,
                time: e.time,
                head: "Woke".into(),
                why: String::new(),
                legs: 0,
                arrived: e.time,
                done: e.time,
                repeats: 1,
                notes: vec![],
                place: None,
                peer: None,
                event: None,
            });
        }
        let beat = self.beats.last_mut().unwrap();
        beat.done = beat.done.max(e.time);
        // Every resident's days are folded on the simulation thread, so a
        // repeat is matched without building its "system/kind" key.
        let (sys, kind) = (e.system.as_str(), e.kind.as_str());
        let same = |key: &str| {
            key.len() == sys.len() + 1 + kind.len()
                && key.starts_with(sys)
                && key.ends_with(kind)
                && key.as_bytes()[sys.len()] == b'/'
        };
        // Every fish is its own fish.
        let each = sys == crate::angling::SYSTEM;
        if let Some(n) = beat.notes.iter_mut().find(|n| !each && same(&n.key)) {
            n.count += 1;
            n.text = text;
            n.event = e.id;
            n.bad |= bad;
            n.other = other.or(n.other);
        } else if beat.notes.iter().any(|n| n.text == text) {
            // Two systems logged the same thing in the same words.
        } else {
            beat.notes.push(Note {
                key: format!("{sys}/{kind}"),
                text,
                count: 1,
                bad,
                event: e.id,
                other,
            });
        }
        if bad {
            self.days.entry(e.time / 1440).or_default().wrong += 1;
        }
    }

    pub fn observe(&mut self, sim: &Sim, e: &Event) {
        if self.who.is_none() {
            self.who = resident(sim, &self.needle);
        }
        let Some(me) = self.who else { return };
        let mine = e.actor == me;
        if let Payload::FamilyBirth { parents } = e.payload
            && (mine || parents.contains(&me))
        {
            let other = if mine { e.peer } else { Some(e.actor) };
            self.note(e, e.detail.clone(), false, other);
            return;
        }
        let family_member = match e.payload {
            Payload::FamilyGrowth => {
                mine || sim.state().data.people[e.actor]
                    .family
                    .caregivers
                    .contains(&me)
            }
            Payload::FamilyMeal { child, .. } => mine || e.peer == Some(me) || child == me,
            _ => false,
        };
        if family_member {
            self.note(
                e,
                e.detail.clone(),
                false,
                if mine { e.peer } else { Some(e.actor) },
            );
            return;
        }
        if !mine && e.peer != Some(me) {
            return;
        }
        let other = if mine { e.peer } else { Some(e.actor) }.filter(|p| *p != me);
        let day = self.days.entry(e.time / 1440).or_default();
        // A cook using someone's catch has not met them over it.
        let apart = e.system == "kitchen" && e.kind == "pot on";
        if let Some(o) = other.filter(|_| !apart) {
            day.met.insert(o);
        }
        if !mine {
            // Someone else's event that names the followed resident.
            // Someone setting out toward them is told by what came of it.
            let approach = matches!(&e.payload, Payload::Decision(plan) if plan.act != Act::Assist);
            // A thought someone had of them is that someone's own business.
            let private = (e.system == "spirit" && e.kind != "meal")
                || (e.system == "kitchen" && e.kind == "took a bowl");
            if !approach && !private {
                let text = Self::quoted(sim, e, Self::brought(sim, me, e));
                self.note(e, text, false, Some(e.actor));
            }
            return;
        }
        match (e.system.as_str(), e.kind.as_str(), &e.payload) {
            ("utility", "choose", Payload::Decision(plan)) => {
                day.decisions += 1;
                let peer = plan.peer.map(|p| Self::name(sim, p));
                let place = Self::place(sim, me, plan.to);
                let provider = plan.why.as_ref().map_or("", |why| why.provider.as_str());
                // Pottering at home names what they set about.
                let potter = plan
                    .chore
                    .filter(|&k| sim.is_potter(k))
                    .map(|k| &sim.s.data.chores[k]);
                let head = match potter {
                    Some(c) if c.kind == "keepsake" => format!(
                        "pottered at {place}: set about showing {} a keepsake",
                        peer.as_deref().unwrap_or("a housemate")
                    ),
                    Some(c) => format!("pottered at {place}: set about {}", c.verb),
                    None if plan
                        .chore
                        .is_some_and(|k| sim.s.data.chores[k].kind == "shop") =>
                    {
                        format!("went shopping at {place}")
                    }
                    None if plan.act == Act::Eat => {
                        let meal = meal_name(e.time % 1440);
                        let a = if meal.contains(' ') { "a " } else { "" };
                        if place == "home" {
                            format!("had {a}{meal} at home")
                        } else if plan.packed.is_some() {
                            format!("ate a packed {meal} at {place}")
                        } else {
                            format!("went for {a}{meal} at {place}")
                        }
                    }
                    None => deed(plan.act, &place, peer.as_deref(), provider),
                };
                if let Some(r) = &plan.why {
                    *day.needs
                        .entry(format!("{:?}", r.need).to_lowercase())
                        .or_default() += 1;
                }
                if let Some(last) = self.beats.last_mut() {
                    let clean = last.notes.iter().all(|n| !n.bad);
                    if last.head == head && clean && last.time / 1440 == e.time / 1440 {
                        last.repeats += 1;
                        last.done = e.time;
                        return;
                    }
                }
                // A repeat keeps the first choice's reason, so only a new
                // stretch puts its reason into words.
                let why = plan
                    .why
                    .as_ref()
                    // Shopping is told by what was bought.
                    .filter(|_| !head.starts_with("went shopping"))
                    .map(|why| motive(plan.act, why))
                    .unwrap_or_default();
                self.beats.push(Beat {
                    act: Some(plan.act),
                    time: e.time,
                    head,
                    why,
                    legs: 0,
                    arrived: e.time,
                    done: e.time,
                    repeats: 1,
                    notes: vec![],
                    place: Some(plan.to),
                    peer: plan.peer,
                    event: Some(e.id),
                });
            }
            ("activity", "complete", _) => {
                let travel = matches!(
                    e.payload,
                    Payload::Activity {
                        act: Act::Travel,
                        ..
                    }
                );
                if travel {
                    day.legs += 1;
                }
                if let Some(b) = self.beats.last_mut() {
                    b.done = e.time;
                    if travel {
                        b.legs += 1;
                        b.arrived = e.time;
                    }
                }
            }
            ("economy", "wage", _) => day.wages += 1,
            ("objects", "take" | "place", _) => {}
            ("perception", _, _) if e.detail.ends_with("= false") => {}
            _ => {
                if let Some(text) = Self::told(sim, me, e, other) {
                    let text = Self::quoted(sim, e, text);
                    // Once a thing is finished, that it was begun goes without saying.
                    let opening = match (e.system.as_str(), e.kind.as_str()) {
                        ("chore", "done") => "chore/begin",
                        ("home", "wash finished") => "home/wash started",
                        ("exercise", "finished") => "exercise/started",
                        _ => "",
                    };
                    if let Some(beat) = self.beats.last_mut().filter(|_| !opening.is_empty()) {
                        beat.notes.retain(|n| n.key != opening);
                    }
                    self.note(e, text, e.outcome.went_wrong(), other)
                }
            }
        }
    }

    /// The followed resident's days, oldest first, as recorded so far.
    pub fn account(&self, sim: &Sim) -> Vec<Day> {
        // The shape of each day: the hours each kind of choice held them.
        let mut shape: BTreeMap<u64, BTreeMap<&'static str, u64>> = BTreeMap::new();
        let end = sim.state().clock.now;
        for (k, b) in self.beats.iter().enumerate() {
            let until = self.beats.get(k + 1).map_or(end, |n| n.time);
            let word = match b.act {
                Some(Act::Work | Act::Fetch | Act::Supply | Act::MendBoat) => "working",
                Some(Act::Eat) => "over meals",
                Some(Act::Sleep) => "asleep",
                Some(Act::Rest) => "resting",
                Some(Act::Talk | Act::Assist) => "with others",
                Some(Act::Personal) => "on their own time",
                _ => continue,
            };
            // A night's sleep belongs to both days it lies across.
            let mut from = b.time;
            while from < until {
                let to = until.min((from / 1440 + 1) * 1440);
                *shape
                    .entry(from / 1440)
                    .or_default()
                    .entry(word)
                    .or_default() += to - from;
                from = to;
            }
        }
        let mut days: Vec<Day> = vec![];
        for b in &self.beats {
            let d = b.time / 1440;
            if days.last().is_none_or(|x| x.index != d) {
                let t = self.days.get(&d).cloned().unwrap_or_default();
                let mut hours: Vec<(&'static str, u64)> = shape
                    .get(&d)
                    .map(|h| {
                        h.iter()
                            .map(|(w, m)| (*w, *m))
                            .filter(|x| x.1 >= 15)
                            .collect()
                    })
                    .unwrap_or_default();
                hours.sort_by(|a, b| b.1.cmp(&a.1));
                let mut needs: Vec<(String, u32)> = t.needs.into_iter().collect();
                needs.sort_by(|a, b| b.1.cmp(&a.1));
                days.push(Day {
                    index: d,
                    shape: hours,
                    decisions: t.decisions,
                    needs,
                    legs: t.legs,
                    wages: t.wages,
                    wrong: t.wrong,
                    met: t.met.into_iter().collect(),
                    beats: vec![],
                });
            }
            days.last_mut().unwrap().beats.push(b.clone());
        }
        days
    }

    pub fn render(&self, sim: &Sim) -> String {
        let Some(me) = self.who else {
            return format!("No resident matches {:?}.\n", self.needle);
        };
        let p = &sim.state().data.people[me];
        let mut out = format!("\n# Following {}\n", p.name);
        for day in self.account(sim) {
            out.push_str(&format!("\n## Day {}\n", day.index + 1));
            if let Some(hours) = day.hours() {
                out.push_str(&hours);
                out.push('\n');
            }
            if self.days.contains_key(&day.index) {
                let names: Vec<_> = day.met.iter().map(|&o| Self::name(sim, o)).collect();
                out.push_str(&day.summary(&names));
                out.push_str("\n\n");
            }
            for b in &day.beats {
                out.push_str(&b.line());
                out.push('\n');
                for n in &b.notes {
                    out.push_str(&format!("         {}\n", n.line()));
                }
            }
        }
        // Where the telling leaves them.
        let a = sim.get(me);
        let n = sim.needs(me);
        out.push_str(&format!(
            "\n## Now ({})\nAt {}. Needs: food {} sleep {} ease {} purpose {} company {} play {}.\n",
            hm(sim.state().clock.now),
            capital(&Self::place(sim, me, a.room)),
            n.food, n.sleep, n.ease, n.purpose, n.company, n.play
        ));
        if let Some(g) = a.intention {
            out.push_str(&format!(
                "Holding to: {} since {} ({} steps carried on).\n",
                deed(g.act, &Self::place(sim, me, g.to), None, ""),
                hm(g.since),
                g.steps
            ));
        }
        if a.act == Act::Personal
            && let Some(k) = a.chore_run
        {
            let c = &sim.state().data.chores[k];
            let to = a
                .task
                .as_ref()
                .and_then(|t| t.with)
                .filter(|_| c.kind == "keepsake")
                .map(|j| format!(" to {}", Self::name(sim, j)))
                .unwrap_or_default();
            out.push_str(&format!(
                "Doing now: {}{to}, {} min left.\n",
                c.verb,
                a.end.saturating_sub(sim.state().clock.now)
            ));
        }
        if !a.agenda.is_empty() {
            let steps: Vec<_> = a
                .agenda
                .iter()
                .take(4)
                .map(|st| deed(st.act, &Self::place(sim, me, st.to), None, ""))
                .collect();
            out.push_str(&format!("Has in mind next: {}.\n", steps.join("; then ")));
        }
        if a.interruptions > 0 {
            out.push_str(&format!(
                "Pulled off course {} times so far.\n",
                a.interruptions
            ));
        }
        // Who they have come to trust, and who not.
        let mut ties: Vec<_> = a.bonds.iter().filter(|(_, b)| b.trust != 0).collect();
        ties.sort_by_key(|(_, b)| -b.trust);
        let tie = |(o, b): &(&Id, &_)| -> String {
            let b: &Bond = b;
            format!("{} ({:+})", Self::name(sim, **o), b.trust)
        };
        if !ties.is_empty() {
            let warm: Vec<_> = ties
                .iter()
                .filter(|t| t.1.trust > 0)
                .take(4)
                .map(tie)
                .collect();
            let cold: Vec<_> = ties
                .iter()
                .rev()
                .filter(|t| t.1.trust < 0)
                .take(3)
                .map(tie)
                .collect();
            if !warm.is_empty() {
                out.push_str(&format!("Closest to: {}.\n", warm.join(", ")));
            }
            if !cold.is_empty() {
                out.push_str(&format!("At odds with: {}.\n", cold.join(", ")));
            }
        }
        if let Some(w) = sim.why(me) {
            out.push_str(&format!("Last reason: {w}.\n"));
        }
        out
    }
}

impl Beat {
    /// The stretch as one line: when, what, how often, why and the walk.
    pub fn line(&self) -> String {
        let mut line = format!("{}  {}.", hm(self.time), self.title());
        if !self.why.is_empty() {
            line.push_str(&format!(" {}", self.why));
        }
        if let Some(walk) = self.walk() {
            line.push_str(&format!(" {walk}."));
        }
        line
    }

    /// The stretch's sentence without its clock: what, and until when if
    /// they chose the same again.
    pub fn title(&self) -> String {
        let mut t = capital(&self.head);
        // A second choice to eat is a wait for a seat, not a second meal.
        if self.repeats > 1 && self.act != Some(Act::Eat) {
            t.push_str(&format!(", and kept at it until {}", hm(self.done)));
        }
        t
    }

    /// "Walked 7 minutes", when the choice took them somewhere.
    pub fn walk(&self) -> Option<String> {
        (self.legs > 0).then(|| match self.arrived.saturating_sub(self.time) {
            0 | 1 => "Walked a minute".to_string(),
            minutes if minutes >= 90 => {
                format!("Travelled {}h{:02}", minutes / 60, minutes % 60)
            }
            minutes if minutes >= 30 => format!("Travelled {minutes} minutes"),
            minutes => format!("Walked {minutes} minutes"),
        })
    }

    /// Whether anything in the stretch went wrong.
    pub fn troubled(&self) -> bool {
        self.notes.iter().any(|n| n.bad)
    }
}

impl Note {
    /// "· Met Ana (x2, last shown)", or "!" for something that went wrong.
    pub fn line(&self) -> String {
        let mark = if self.bad { "!" } else { "·" };
        format!("{mark} {}", self.text())
    }

    /// The note in words, with its count.
    pub fn text(&self) -> String {
        let times = match self.count {
            0 | 1 => String::new(),
            2 => " (twice)".to_string(),
            n => format!(" ({n} times)"),
        };
        format!("{}{times}", capital(&self.text))
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

/// Every resident's recent days, folded from the event ring as the island
/// runs: what a live observer can open for anyone without re-reading a log
/// that has since moved on. Each event goes to the two residents it names;
/// days older than `keep` are forgotten.
#[derive(Clone)]
pub struct Lives {
    lives: BTreeMap<Id, Follow>,
    /// Events read so far (the kernel's running count).
    seen: u64,
    /// Events written while nobody was reading, so never told.
    pub missed: u64,
    /// The minute of the first event read: earlier hours were not kept.
    pub began: Option<Minute>,
    keep: u64,
    today: u64,
}

impl Lives {
    /// How many days, today included, each resident's account keeps.
    pub const KEEP: u64 = 7;

    /// Start reading at whatever the event ring still holds.
    pub fn new(sim: &Sim) -> Self {
        let mut l = Self {
            lives: BTreeMap::new(),
            seen: sim.state().stats.events - sim.state().events.len() as u64,
            missed: 0,
            began: None,
            keep: Self::KEEP,
            today: 0,
        };
        l.absorb(sim);
        l
    }

    /// Read every event written since the last call. Events the ring has
    /// already dropped are counted in `missed`, never guessed at.
    pub fn absorb(&mut self, sim: &Sim) {
        let st = sim.state();
        let fresh = st.stats.events.saturating_sub(self.seen);
        let held = (st.events.len() as u64).min(fresh);
        self.missed += fresh - held;
        self.seen = st.stats.events;
        for e in st.events.iter().skip(st.events.len() - held as usize) {
            self.began.get_or_insert(e.time);
            let peer = e.peer.filter(|p| *p != e.actor);
            let other_family_member = match e.payload {
                Payload::FamilyBirth { parents } => {
                    parents.into_iter().find(|id| Some(*id) != peer)
                }
                Payload::FamilyGrowth => st.data.people[e.actor]
                    .family
                    .caregivers
                    .iter()
                    .copied()
                    .find(|id| Some(*id) != peer),
                Payload::FamilyMeal { child, .. } => Some(child),
                _ => None,
            };
            for who in [Some(e.actor), peer, other_family_member]
                .into_iter()
                .flatten()
            {
                if who < st.data.people.len() {
                    self.lives
                        .entry(who)
                        .or_insert_with(|| Follow::of(who))
                        .observe(sim, e);
                }
            }
        }
        let today = st.clock.now / 1440;
        if today != self.today {
            self.today = today;
            let from = (today + 1).saturating_sub(self.keep);
            for f in self.lives.values_mut() {
                f.forget_before(from);
            }
        }
    }

    /// One resident's kept days, oldest first; empty if nothing was recorded.
    pub fn account(&self, sim: &Sim, who: Id) -> Vec<Day> {
        self.lives
            .get(&who)
            .map(|f| f.account(sim))
            .unwrap_or_default()
    }
}

/// What the island's memory holds about one resident: the moments they were
/// part of, the places they have come to like or shun, and who they share a past with.
pub fn lore(sim: &Sim, who: Id) -> String {
    use std::fmt::Write;
    let h = sim.history();
    let mut out = String::new();
    let moments: Vec<_> = h.of_person(who).collect();
    if moments.is_empty() {
        return out;
    }
    let _ = writeln!(out, "\n## Remembered");
    for m in moments {
        let _ = writeln!(out, "- {}", sim.tell(m));
    }
    if let Some(felt) = h.felt.get(&who) {
        let mut places: Vec<_> = felt.iter().filter(|(_, f)| f.abs() >= 4).collect();
        places.sort_by_key(|(r, f)| (std::cmp::Reverse(f.abs()), **r));
        for (room, f) in places.into_iter().take(4) {
            let _ = writeln!(
                out,
                "- {} {}",
                if *f > 0 {
                    "is fond of"
                } else {
                    "steers clear of"
                },
                sim.storied_name(*room)
            );
        }
    }
    let people = &sim.state().data.people;
    for other in 0..people.len() {
        if let Some(past) = h.between(who, other).filter(|_| other != who) {
            let n: u32 = past.values().sum();
            if n >= 3 {
                let (k, c) = past
                    .iter()
                    .max_by_key(|&(k, c)| (*c, std::cmp::Reverse(*k)))
                    .unwrap();
                let _ = writeln!(
                    out,
                    "- shares a past with {}: {n} moments, mostly {k:?} x{c}",
                    people[other].name
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn why(need: Need, urgency: i32, factors: &[(&str, i32)]) -> Reason {
        Reason {
            need,
            urgency,
            factors: factors.iter().map(|(n, d)| (n.to_string(), *d)).collect(),
            ..Reason::default()
        }
    }

    #[test]
    fn a_day_asks_for_three_meals_and_names_them() {
        // Sixteen hours awake and eight asleep work up about three plates.
        let day = crate::actions::appetite(0, 960, false) + crate::actions::appetite(960, 1440, true);
        assert!((600..=660).contains(&day), "{day}");
        // Minute by minute adds up to the same as one long stretch.
        let stepped: i32 = (0..960).map(|m| crate::actions::appetite(m, m + 1, false)).sum();
        assert_eq!(stepped, crate::actions::appetite(0, 960, false));
        assert_eq!(meal_name(7 * 60), "breakfast");
        assert_eq!(meal_name(12 * 60 + 30), "lunch");
        assert_eq!(meal_name(16 * 60), "late lunch");
        assert_eq!(meal_name(18 * 60), "supper");
        assert_eq!(meal_name(22 * 60), "late supper");
        assert_eq!(meal_name(2 * 60), "night meal");
    }

    #[test]
    fn an_ordinary_meal_needs_no_reason() {
        let lunch = why(Need::Food, 60, &[("walk", -12), ("eating out", -22), ("appetite", 17)]);
        assert_eq!(motive(Act::Eat, &lunch), "");
        let shift = why(Need::Purpose, 80, &[("plan", 15)]);
        assert_eq!(motive(Act::Work, &shift), "");
    }

    #[test]
    fn an_unusual_reason_is_told() {
        let starving = why(Need::Food, 90, &[("walk", -12)]);
        assert_eq!(motive(Act::Eat, &starving), "They were very hungry.");
        let lonely = why(Need::Company, 50, &[]);
        assert_eq!(motive(Act::Personal, &lonely), "They wanted company.");
        let mut late = why(Need::Company, 50, &[("weather", -14)]);
        late.interrupted = Some(Need::Sleep);
        assert_eq!(
            motive(Act::Talk, &late),
            "They wanted company, though the weather counted against it. It meant setting aside sleep."
        );
    }

    #[test]
    fn talk_reads_from_both_sides() {
        let (intent, topic) = talk("question about mark essays");
        assert_eq!(
            opened(intent, topic, "Bea Orr", true).unwrap(),
            "asked Bea Orr about having to mark essays"
        );
        assert_eq!(
            received(intent, topic, "Bea Orr", true).unwrap(),
            "Bea Orr came asking about having to mark essays"
        );
        assert_eq!(
            opened("offer help", None, "Bea Orr", false).unwrap(),
            "offered Bea Orr a hand and was turned down"
        );
        assert_eq!(
            received("chat", None, "Bea Orr", false).unwrap(),
            "had no time for Bea Orr's chat"
        );
        assert!(opened("offered to split the lifts", None, "Bea Orr", true).is_none());
    }

    #[test]
    fn log_lines_lose_their_bookkeeping() {
        assert_eq!(
            without_purse(", short of cash with 3 in hand, swapped a spare fish"),
            ", short of cash, swapped a spare fish"
        );
        assert_eq!(
            without_purse("found no stove wood for the fire at Lane House, with 5 in hand"),
            "found no stove wood for the fire at Lane House"
        );
        assert_eq!(without_purse("walked with Ana in hand"), "walked with Ana in hand");
        assert_eq!(
            without_ids("told #94 about a driftwood burl", "Kira Pike"),
            "told Kira Pike about a driftwood burl"
        );
        assert_eq!(
            without_uses("restored kelp hook-knife using 1 kg of steel (120 uses left)"),
            "restored kelp hook-knife using 1 kg of steel"
        );
        assert_eq!(counted("1 things away"), "1 thing away");
        assert_eq!(counted("11 things away"), "11 things away");
        assert_eq!(
            crafted("rowing-skiff: made rowing skiff using 8 reclaimed steel kg, 5 tarred rope kg"),
            "made rowing skiff from 8 kg of reclaimed steel and 5 kg of tarred rope"
        );
    }

    #[test]
    fn present_tense_becomes_past() {
        assert_eq!(
            past("hauls the boats up and doubles the lines before the storm"),
            "hauled the boats up and doubled the lines before the storm"
        );
        assert_eq!(past("is ill"), "fell ill");
        assert_eq!(past("is laid low by the storm"), "was laid low by the storm");
        assert_eq!(past("consumed kelp pottage"), "ate kelp pottage");
        assert_eq!(past("simmered kelp"), "simmered kelp");
    }

    #[test]
    fn a_day_is_summed_up_in_sentences() {
        let day = Day {
            index: 0,
            shape: vec![("working", 325), ("over meals", 195)],
            decisions: 24,
            needs: vec![("food".into(), 6), ("order".into(), 5)],
            legs: 22,
            wages: 2,
            wrong: 1,
            met: vec![],
            beats: vec![],
        };
        assert_eq!(
            day.hours().unwrap(),
            "Working 5h25, over meals 3h15 (walks included)."
        );
        assert_eq!(
            day.summary(&["Bea Orr".into(), "Dina Keene".into()]),
            "They made 24 choices, moved most by hunger and keeping house. They made 22 \
             journeys on foot and were paid twice. One thing did not go their way. They saw \
             Bea Orr and Dina Keene."
        );
    }

    #[test]
    fn a_walk_is_told_in_minutes() {
        let mut beat = Beat {
            act: Some(Act::Eat),
            time: 600,
            head: "went to eat at the Market".into(),
            why: String::new(),
            legs: 2,
            arrived: 607,
            done: 640,
            repeats: 2,
            notes: vec![],
            place: None,
            peer: None,
            event: None,
        };
        assert_eq!(beat.line(), "10:00  Went to eat at the Market. Walked 7 minutes.");
        beat.act = Some(Act::Personal);
        beat.head = "saw to chores at home".into();
        beat.legs = 0;
        assert_eq!(
            beat.line(),
            "10:00  Saw to chores at home, and kept at it until 10:40."
        );
    }
}
