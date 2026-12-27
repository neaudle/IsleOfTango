//! The step ashore, and the launch that does not hold still for it.
//!
//! A launch lies at a pier on one line and the weight of whoever is
//! aboard. As her people go up the gangway she rides higher and lighter,
//! and what wind there is has more of her; so it is the last one off who
//! finds, with one foot already on the pier, that the other foot is
//! leaving. Nothing chooses who: the chance is the wind, how empty she
//! is, what is in their arms (nobody with shopping up to the chin sees
//! their own feet), and how long their legs are. A dragon's stride takes
//! the gap without noticing it.
//!
//! What happens next is whoever is standing there. Someone ashore takes
//! the line and hauls her back in: a friend at once, a stranger after a
//! look, and somebody the one in the middle has fallen out with after a
//! slightly longer look. How long the one in the middle can stand like
//! that is their own: a tail is a counterweight, an armful is not, and
//! the gap is a share of their reach. With nobody there the swell may
//! bring her back by itself, or they go for it, and land on the pier at
//! the speed the gap asked for. What they were carrying stays in their
//! arms through all of it.
//!
//! It is kept. A haul is a kindness between the two, and one from an
//! enemy takes a little of the edge off. And the third time in a
//! fortnight at one berth, whoever hauled last rigs a spring line there,
//! and the launch lies quieter at that berth until it chafes through.
//!
//! What must stay true:
//! - A gap is only written for someone on a ferry that lands the next
//!   minute, and the one who hauls is ashore at that landing or came on
//!   the same launch.
//! - The island's account is whole when it is written. The picture
//!   (`sim_preview::gangway`) plays the same gap, the same wait and the
//!   same ending; it decides nothing.
//! - Nobody goes in the water and nothing carried is lost.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "harbor";
/// How many the island keeps.
const KEPT: usize = 96;
/// The quiet between two on the whole island.
const APART: Minute = 100;
/// How long someone who has stood over the water looks before stepping.
const WARY: Minute = 9 * 1440;
/// This many at one berth inside this long gets it a spring line.
const LINE_AT: usize = 3;
const LINE_SPAN: Minute = 14 * 1440;
/// How long a spring line lasts before it chafes through.
const LINE_LASTS: Minute = 5 * 1440;
/// The one landing where a fixed walkway reaches the launch.
const BRIDGED: &str = "bay-ferry";
/// Seconds it takes to haul her back in once somebody has the line.
pub const HAUL: f32 = 2.2;
/// Seconds before the swell brings her back with nobody on the line.
const SWELL: f32 = 5.5;

/// How it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Came {
    /// Somebody took the line and brought her back in.
    Hauled,
    /// Nobody about: the swell brought her back.
    Swell,
    /// Went for it, and kept their feet on the pier.
    Jumped,
    /// Went for it, and arrived on the pier lying down.
    Sprawled,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gap {
    pub serial: u32,
    pub event: u64,
    /// Who was in the middle, and who took the line.
    pub who: Id,
    #[serde(default)]
    pub helper: Option<Id>,
    /// The landing she had come in to, and the one she left.
    pub berth: Id,
    pub from: Id,
    /// The minute it was written (the one before she is due to land),
    /// and when it is all over.
    pub at: Minute,
    pub until: Minute,
    /// Metres of water she opened, and the furthest this body can stand
    /// astride.
    pub wide: f32,
    pub reach: f32,
    pub wind: u32,
    /// Units in their arms.
    pub load: u32,
    /// Seconds before the one ashore moved, and seconds the one in the
    /// middle stood there in all.
    pub wait: f32,
    pub held: f32,
    /// The speed they came ashore at if they went for it, metres a second.
    pub leap: f32,
    pub came: Came,
    /// Carried it off as if nothing had happened.
    pub cool: bool,
    /// The one ashore is somebody they have fallen out with.
    pub cold: bool,
    /// Others who were there.
    #[serde(default)]
    pub saw: Vec<Id>,
    /// What was written and said, kept here because the island's own log
    /// does not reach back more than a few hours.
    #[serde(default)]
    pub tale: String,
}

/// A second line somebody rigged at a berth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpringLine {
    pub berth: Id,
    pub by: Id,
    pub at: Minute,
    pub event: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Gangways {
    #[serde(default)]
    pub all: Vec<Gap>,
    #[serde(default)]
    pub lines: Vec<SpringLine>,
    #[serde(default)]
    next: u32,
    #[serde(default)]
    last: Minute,
}

impl Gangways {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.lines.is_empty() && self.next == 0
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// Metres of water a launch opens as the last of `aboard` steps off her
/// in this wind; `roll` is 0 to 1. A spring line holds her to a third.
pub fn opens(wind_kmh: u32, aboard: usize, roll: f32, sprung: bool) -> f32 {
    let light = 1. / (1. + 0.2 * aboard.saturating_sub(1).min(6) as f32);
    let wide = (0.42 + wind_kmh.min(60) as f32 / 60. * 0.5 + roll * 0.3) * (0.7 + 0.3 * light);
    wide * if sprung { 0.34 } else { 1. }
}

/// What someone `tall` metres high steps over without thinking, and the
/// furthest they can stand astride.
pub fn legs(tall: f32, dragon: bool) -> (f32, f32) {
    let long = if dragon { 1.3 } else { 1. };
    (0.36 * tall * long, 0.56 * tall * long)
}

/// Seconds a body can stand astride `wide` of its `reach`: a tail is a
/// counterweight, and an armful or seventy years are not.
pub fn stands(wide: f32, reach: f32, tail_kg: f32, load: u32, age: u32) -> f32 {
    let strain = (wide / reach).clamp(0.5, 1.);
    let old = if age >= 65 { 1.5 } else { 0. };
    ((5.5 + 0.4 * tail_kg.min(14.) - 0.45 * load.min(6) as f32 - old) * (1.75 - strain)).max(1.2)
}

impl Sim {
    /// Every gap the island still remembers, oldest first.
    pub fn gangway_gaps(&self) -> &[Gap] {
        &self.s.gangways.all
    }

    /// The berths with a spring line rigged.
    pub fn spring_lines(&self) -> &[SpringLine] {
        &self.s.gangways.lines
    }

    fn sprung(&self, berth: Id) -> bool {
        self.s.gangways.lines.iter().any(|l| l.berth == berth)
    }

    /// Each minute: a launch that lands the next minute may ease off the
    /// pier under the last one to step off her; a spring line that has
    /// done its time parts.
    pub(crate) fn update_gangways(&mut self) {
        let now = self.s.clock.now;
        for n in (0..self.s.gangways.lines.len()).rev() {
            let line = self.s.gangways.lines[n];
            if now >= line.at + LINE_LASTS {
                self.s.gangways.lines.remove(n);
                let place = self.s.data.rooms[line.berth].spoken();
                let detail = format!("The spring line at {place} chafed through on the pier edge and went in the water. Nobody has rigged another.");
                self.log(line.by, SYSTEM, "spring line parted", None, detail, Payload::Gangway { serial: u32::MAX }, vec![line.event]);
            }
        }
        if self.s.gangways.last > 0 && now < self.s.gangways.last + APART {
            return;
        }
        // Who lands where the next minute, by launch.
        let mut boats: BTreeMap<(Id, Id, Minute), Vec<Id>> = BTreeMap::new();
        for i in 0..self.agents.len() {
            let a = self.get(i);
            if a.act == Travel
                && a.end == now + 1
                && a.start + 3 <= now
                && self.s.data.ferry_between(a.room, a.target).is_some()
                && self.s.data.people[i].machine.is_none()
            {
                boats.entry((a.room, a.target, a.start)).or_default().push(i);
            }
        }
        let seed = self.s.seed;
        let wind = self.weather().wind_kmh as u32;
        for ((from, berth, _), party) in boats {
            // At Lantern Bay she lies under the island walkway, which
            // bridges her to the pier: nothing opens there.
            if self.s.data.rooms[berth].key == BRIDGED {
                continue;
            }
            // With the service stopped she lands her people and is taken
            // straight off to her mooring: there is no lying alongside.
            if matches!(self.ferry_availability(berth, from), Availability::Unavailable(_) | Availability::Unknown) {
                continue;
            }
            // The last one off: the island does not say who that is, so
            // it is whoever the draw says, and the picture keeps them back.
            let i = party[(draw(seed, berth * 31 + 7, now) % party.len() as u64) as usize];
            let p = &self.s.data.people[i];
            let dragon = self.s.data.bodies[p.body].key == "engineered-dragon";
            let load = self.armful(i) as u32;
            let wary = self.s.gangways.all.iter().any(|g| g.who == i && now < g.at + WARY);
            let sprung = self.sprung(berth);
            // In a thousand, for this landing.
            let mut chance = 170. + wind.min(60) as f32 * 5.;
            chance *= match load {
                0 => 1.,
                n if n as usize >= crate::spill::BLIND => 2.4,
                _ => 1.6,
            };
            if wary {
                chance *= 0.3;
            }
            if sprung {
                chance *= 0.5;
            }
            if draw(seed, i * 37 + 3, now) % 1000 >= chance as u64 {
                continue;
            }
            let roll = (draw(seed, i * 37 + 5, now) % 100) as f32 / 100.;
            let wide = opens(wind, party.len(), roll, sprung);
            let (stride, reach) = legs(self.tallness(i), dragon);
            if wide <= stride {
                // A long step, and not worth anybody's notice.
                continue;
            }
            self.gangway_gap(i, from, berth, &party, wide.min(reach * 0.98), reach, wind);
            return;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn gangway_gap(&mut self, i: Id, from: Id, berth: Id, party: &[Id], wide: f32, reach: f32, wind: u32) {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let serial = self.s.gangways.next;
        let roll = |salt: usize, n: u64| draw(seed, i * 61 + salt, now + u64::from(serial) * 17) % n;
        let d = &self.s.data;
        let me = &d.people[i];
        let load = self.armful(i) as u32;
        let tail = self.tail_of(i);
        let can = stands(wide, reach, tail.map_or(0., |t| t.kg), load, me.age);

        // Whoever is ashore: the rest of the launch, and anyone waiting
        // at the landing with their hands free. Each takes their own
        // time to move.
        let bond = |x: Id, y: Id| self.get(x).bonds.get(&y).map_or((0, 0, false, false), |b| (b.trust, b.rivalry, b.feud.is_some(), b.friends.is_some()));
        let mut ashore: Vec<Id> = party.iter().copied().filter(|&j| j != i).collect();
        ashore.extend((0..self.agents.len()).filter(|&j| {
            let a = self.get(j);
            j != i && !party.contains(&j) && a.room == berth && matches!(a.act, Wait | Talk) && a.carrying.is_none()
        }));
        ashore.retain(|&j| d.people[j].machine.is_none() && d.people[j].age >= 10 && self.armful(j) < crate::spill::BLIND);
        let moves = |j: Id| {
            let (trust, rivalry, feud, friends) = bond(j, i);
            let cold = feud || rivalry >= 8;
            let wait = 1.2 + (draw(seed, j * 67 + 9, now) % 16) as f32 / 10.
                + if cold {
                    2.6
                } else if friends || trust >= 5 {
                    -0.8
                } else if trust == 0 {
                    0.6
                } else {
                    0.
                };
            (wait.max(0.5), cold)
        };
        let helper = ashore.iter().map(|&j| (moves(j), j)).min_by(|a, b| a.0.0.total_cmp(&b.0.0));

        // How it ends.
        let leap = wide * 1.5 + 0.12 * load.min(6) as f32;
        let floors = match me.age {
            0..=12 => 1.45,
            13..=64 => 2.2,
            _ => 1.55,
        };
        let jump = || if leap >= floors { Came::Sprawled } else { Came::Jumped };
        let (came, wait, held, cold, by) = match helper {
            Some(((wait, cold), j)) if wait + HAUL <= can => (Came::Hauled, wait, wait + HAUL, cold, Some(j)),
            // Somebody was coming, and not soon enough.
            Some(((wait, cold), j)) => (jump(), wait, can, cold, Some(j)),
            None if can >= SWELL + 1. && (me.age >= 45 || roll(1, 100) < 55) => (Came::Swell, 0., SWELL, false, None),
            None => (jump(), 0., can.min(3.5), false, None),
        };
        let stayed_up = came != Came::Sprawled;
        let cool = stayed_up && (roll(2, 100) as f32) < 35. + if tail.is_some_and(|t| t.kg >= 6.) { 25. } else { 0. } + if load > 0 { 15. } else { 0. };
        let saw: Vec<Id> = ashore.iter().copied().filter(|&j| Some(j) != by).take(2).collect();

        // The account.
        let name = first(&me.name).to_string();
        let place = d.rooms[berth].spoken();
        let carrying = match load {
            0 => String::new(),
            1 => " with a parcel under one arm".to_string(),
            n if n as usize >= crate::spill::BLIND => " with shopping up to the chin".to_string(),
            _ => " with both arms full".to_string(),
        };
        let cm = (wide * 100.).round() as u32 / 5 * 5;
        let mut detail = match roll(3, 3) {
            0 => format!("{} was last off the launch at {place}{carrying}, and she eased off the pier with one of {name}'s feet on it.", me.name),
            1 => format!("{} stepped for the pier at {place}{carrying} just as the launch, lighter by everyone else, went the other way.", me.name),
            _ => format!("The launch at {place} lifted off her line as {} stepped ashore{carrying}: one foot on the pier, one on the gangway, and the two parting company.", me.name),
        };
        write!(detail, " The gap opened to about {cm} centimetres and {name} stood over it.").unwrap();
        let helper_name = by.map(|j| first(&d.people[j].name).to_string()).unwrap_or_default();
        match (came, by) {
            (Came::Hauled, Some(_)) if cold => {
                write!(detail, " {helper_name}, who is not speaking to {name}, watched for a moment longer than was needed, then took the line and hauled her in.").unwrap()
            }
            (Came::Hauled, Some(_)) if wait < 1.3 => write!(detail, " {helper_name} had the line before anyone spoke and walked her back in.").unwrap(),
            (Came::Hauled, Some(_)) => write!(detail, " {helper_name} looked, put down what they were doing, took the line and hauled her back in.").unwrap(),
            (Came::Swell, _) => write!(detail, " There was nobody on the pier. {name} stood astride the harbour until the swell brought her back, and stepped off.").unwrap(),
            (Came::Jumped, Some(_)) => write!(detail, " {helper_name} was still coming for the line when {name} went for it and landed running.").unwrap(),
            (Came::Jumped, None) => write!(detail, " There was nobody on the pier, so {name} went for it and landed running.").unwrap(),
            (Came::Sprawled, Some(_)) => write!(detail, " {helper_name} was still coming for the line when {name} went for it and arrived on the pier lying down.").unwrap(),
            (Came::Sprawled, None) => write!(detail, " There was nobody on the pier, so {name} went for it and arrived on it lying down.").unwrap(),
            (Came::Hauled, None) => {}
        }
        if load > 0 {
            let kept = if came == Came::Sprawled { " Nothing left their arms, which were held up clear of the planks the whole way down." } else { " Nothing left their arms." };
            detail.push_str(kept);
        }

        let (pick, answer, last) = (roll(4, 4) as usize, roll(6, 4) as usize, roll(7, 4) as usize);
        let mut said: Vec<Line> = vec![];
        let mut say = |who: Id, text: &str| said.push(Line { who, text: text.to_string() });
        match came {
            Came::Hauled => {
                let j = by.unwrap();
                if cool {
                    say(i, ["In your own time.", "I'm quite comfortable. No hurry.", "Lovely view from here.", "Whenever you're ready."][pick]);
                } else {
                    say(i, ["Line! The line! Somebody!", "She's going. She's going!", "Ah. Ah. Help?", "I can't. Feet. Line!"][pick]);
                }
                if cold {
                    say(j, ["I'm thinking about it.", "Give me one reason.", "Ask nicely.", "Hm. Comfortable?"][answer]);
                    say(i, ["Thank you. I mean it.", "...Thanks.", "You could have been quicker. Thank you.", "I'd have done it for you."][last]);
                } else {
                    say(j, ["Got her. Step when I say. Now.", "Hold still, I've the line.", "Coming in. Mind your knees.", "There. Both feet on the one thing."][answer]);
                    say(i, ["I owe you a dry pair of boots.", "Thank you. I'd nearly got to like it.", "That's my legs done for the week.", "Thanks. Don't tell anyone."][last]);
                }
            }
            Came::Swell => say(i, ["Nobody saw that.", "Well. That's one way off a boat.", "I meant to do that.", "Every time. Every single time."][pick]),
            Came::Jumped => {
                say(i, ["Hup! Ha. Still got it.", "Hah! Dry.", "Whoa. Whoa. There.", "Not elegant. Dry, though."][pick]);
                if let Some(j) = by {
                    say(j, ["I was coming!", "I had the line in my hand.", "You could have waited.", "Nicely done. Mostly."][answer]);
                }
            }
            Came::Sprawled => {
                say(i, ["Oof. I'm ashore. Technically.", "Ow. Is it all still in my arms?", "Agh. Dry. Dry and flat.", "Oof! Don't help. I'm thinking."][pick]);
                if let Some(j) = by {
                    say(j, ["I had the line! Are you all right?", "Up you come. Nothing wet?", "You never dropped a thing. How?", "Stay there, I'm coming."][answer]);
                }
            }
        }
        let event = self.log(i, SYSTEM, "astride the gap", by, detail, Payload::Gangway { serial }, vec![]);
        let mut tale = self.s.event(event).map(|e| e.detail.clone()).unwrap_or_default();
        for line in &said {
            write!(tale, " “{}”", line.text).unwrap();
        }
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }

        // What it leaves behind.
        let a = self.edit(i);
        a.emotion = match came {
            Came::Hauled if !cold => (a.emotion + 4).min(1000),
            Came::Sprawled => (a.emotion - 12).max(-1000),
            Came::Swell => (a.emotion - 3).max(-1000),
            _ => a.emotion,
        };
        match (came, by) {
            (Came::Hauled, Some(j)) => {
                let b = self.edit(i).bonds.entry(j).or_default();
                b.trust = (b.trust + 2).min(40);
                b.rivalry = (b.rivalry - if cold { 2 } else { 0 }).max(0);
                let b = self.edit(j).bonds.entry(i).or_default();
                b.trust = (b.trust + 1).min(40);
                b.rivalry = (b.rivalry - if cold { 1 } else { 0 }).max(0);
                let a = self.edit(j);
                a.emotion = (a.emotion + 5).min(1000);
                self.remember(i, event, format!("The launch left me standing over the water at {place} and {helper_name} hauled her back in."));
                self.remember(j, event, format!("I hauled the launch back in at {place} with {name} standing astride the gap."));
            }
            (_, Some(j)) => {
                self.remember(i, event, format!("The launch left me over the water at {place} and I jumped for it before {helper_name} got to the line."));
                self.remember(j, event, format!("{name} jumped for the pier at {place} while I was still going for the line."));
            }
            (Came::Swell, None) => self.remember(i, event, format!("I stood astride the gap at {place} with nobody about until the swell brought the launch back.")),
            (_, None) => self.remember(i, event, format!("The launch left me over the water at {place} and I jumped for it.")),
        }

        self.s.gangways.next += 1;
        self.s.gangways.last = now;
        self.s.gangways.all.push(Gap {
            serial,
            event,
            who: i,
            helper: by,
            berth,
            from,
            at: now,
            until: now + 3,
            wide,
            reach,
            wind,
            load,
            wait,
            held,
            leap,
            came,
            cool,
            cold,
            saw,
            tale,
        });
        if self.s.gangways.all.len() > KEPT {
            self.s.gangways.all.remove(0);
        }

        // The third in a fortnight at one berth, and somebody has had
        // enough of it.
        let lately = self.s.gangways.all.iter().filter(|g| g.berth == berth && now < g.at + LINE_SPAN).count();
        if lately >= LINE_AT && !self.sprung(berth) {
            let rigger = by.unwrap_or(i);
            let rname = first(&self.s.data.people[rigger].name).to_string();
            let detail = format!(
                "That made {lately} in a fortnight left standing over the water at {place}. {rname} found a length of old trawl warp, spliced an eye in it and rigged a spring line on the berth, so the launch cannot ease off so far."
            );
            let line = self.log(rigger, SYSTEM, "spring line rigged", None, detail, Payload::Gangway { serial }, vec![event]);
            if let Some(e) = self.s.event_mut(line) {
                e.said = vec![Line {
                    who: rigger,
                    text: ["Three's enough. She can stay where she's put.", "There. Let her try it now.", "I'm not hauling that boat again this month."][roll(5, 3) as usize].into(),
                }];
            }
            self.remember(rigger, line, format!("I rigged a spring line on the berth at {place} after the third one left standing over the water."));
            self.s.gangways.lines.push(SpringLine { berth, by: rigger, at: now, event: line });
            let k = self.s.gangways.all.len() - 1;
            if let Some(e) = self.s.event(line) {
                let mut text = format!(" {}", e.detail);
                for l in &e.said {
                    write!(text, " “{}”", l.text).unwrap();
                }
                self.s.gangways.all[k].tale.push_str(&text);
            }
        }
    }

    /// The gaps worth telling, for the island's stories.
    pub fn gangway_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        let now = self.s.clock.now;
        self.s
            .gangways
            .all
            .iter()
            .filter(|g| now >= g.until)
            .filter_map(|g| {
                let name = |i: Id| first(&d.people[i].name).to_string();
                let who = name(g.who);
                let place = d.rooms[g.berth].spoken();
                let rigged = self.s.gangways.lines.iter().find(|l| g.tale.contains("spring line") && l.berth == g.berth && l.at == g.at);
                let headline = match (g.came, g.helper) {
                    _ if rigged.is_some() => format!("{} rigged a spring line at {place} after {who} stood over the water", name(rigged.unwrap().by)),
                    (Came::Hauled, Some(j)) if g.cold => format!("{} took a moment before hauling {who} off the gap", name(j)),
                    (Came::Hauled, Some(j)) => format!("{} hauled the launch back in under {who}", name(j)),
                    (Came::Swell, _) => format!("{who} stood astride the harbour and waited for the swell"),
                    (Came::Sprawled, _) => format!("{who} jumped the gap and landed flat, with nothing dropped"),
                    _ => format!("{who} jumped the gap at {place}"),
                };
                if !g.tale.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) && !place.to_lowercase().contains(needle) {
                    return None;
                }
                let mut people = vec![g.who];
                people.extend(g.helper);
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                let mut cited = vec![g.event];
                cited.extend(rigged.map(|l| l.event));
                Some(Told {
                    opening: g.event,
                    last: *cited.last().unwrap(),
                    day: g.at / 1440,
                    category: "Harbour",
                    headline,
                    story: crate::stories::brief(&g.tale, &names),
                    cited,
                    people,
                    rooms: vec![g.berth],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_launch_in_a_wind_opens_more_than_a_full_one_in_a_calm() {
        let (calm, blowy) = (opens(5, 6, 0.5, false), opens(45, 1, 0.5, false));
        assert!(calm < 0.6 && blowy > 0.9, "{calm} {blowy}");
        // A spring line keeps her inside anybody's stride.
        assert!(opens(60, 1, 1., true) < legs(1.5, false).0);
    }

    #[test]
    fn a_dragon_steps_what_an_otter_stands_over() {
        let wide = opens(30, 2, 0.5, false);
        let (otter, _) = legs(1.56, false);
        let (dragon, _) = legs(1.9, true);
        assert!(otter < wide && wide < dragon, "{otter} {wide} {dragon}");
    }

    #[test]
    fn a_tail_buys_time_and_an_armful_costs_it() {
        let plain = stands(0.8, 0.95, 0., 0, 30);
        assert!(stands(0.8, 0.95, 10., 0, 30) > plain + 1.);
        assert!(stands(0.8, 0.95, 0., 5, 30) < plain - 1.);
        assert!(stands(0.8, 0.95, 0., 0, 70) < plain);
        // Nearly at full stretch nobody lasts as long as at an easy one.
        assert!(stands(0.94, 0.95, 0., 0, 30) < stands(0.6, 0.95, 0., 0, 30));
    }

    /// Whoever hauls was at that landing or came on the same launch, the
    /// one in the middle was a minute from landing, and it is told.
    #[test]
    fn gaps_are_written_for_real_landings_and_told() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut seen = 0;
        for minute in 0..12 * 1440 {
            sim.advance(minute);
            for g in sim.gangway_gaps().iter().filter(|g| g.at == minute) {
                seen += 1;
                let a = sim.get(g.who);
                assert!(a.act == Travel && a.end == minute + 1 && a.target == g.berth, "{g:?}");
                assert!(g.wide > 0.3 && g.wide <= g.reach && g.held > 0.);
                if let Some(j) = g.helper {
                    let h = sim.get(j);
                    assert!(h.room == g.berth || h.act == Travel && h.target == g.berth && h.end == a.end, "{g:?}");
                }
                assert_eq!(g.came == Came::Hauled, g.helper.is_some() && g.held == g.wait + HAUL);
            }
        }
        assert!(seen >= 2, "only {seen} in twelve days");
        assert!(!sim.gangway_told("").is_empty());
    }

    /// `cargo test -p sim_core --release gangway::tests::when -- --ignored --nocapture`
    /// lists each gap, for pointing a capture.
    #[test]
    #[ignore]
    fn when() {
        for seed in [42, 7] {
            let mut sim = Sim::new(seed, EVERYONE);
            for minute in 0..20 * 1440 {
                sim.advance(minute);
                for g in sim.gangway_gaps().iter().filter(|g| g.at == minute) {
                    println!("seed {seed} minute {minute} berth {} who {} helper {:?} {:?} wide {:.2} wait {:.1} held {:.1} load {} wind {}\n  {}", g.berth, g.who, g.helper, g.came, g.wide, g.wait, g.held, g.load, g.wind, g.tale);
                }
            }
            println!("seed {seed}: {} gaps, {} lines", sim.gangway_gaps().len(), sim.spring_lines().len());
        }
    }
}
