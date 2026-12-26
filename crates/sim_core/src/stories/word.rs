//! Word going round: one falling-out followed from mouth to mouth.
//!
//! The kernel already keeps news private (`affairs.rs`): each resident holds
//! the version they saw or were told, a retelling can turn the blame round,
//! and a listener may not believe it. Here those tellings are read back as
//! one account: who told whom, whose version it was by then, who would not
//! have it, and who still holds the old version after the two made it up.
//! Every sentence stands on a `social/told` event or on what a resident
//! holds now. Nothing here says who was really in the wrong: the two who
//! fell out each have their own view, and that is all there is.
use super::*;
use std::collections::VecDeque;

const DAY: Minute = 1440;
/// Conversations kept until the news passed in them is logged.
const TALKS: usize = 96;
/// A quarrel nobody has spoken of in this long is let go.
const QUIET: Minute = 28 * DAY;
/// Tellings told one by one; the rest are counted.
const NAMED: usize = 4;

/// One passing-on of the news, with the conversation it was said in.
struct Telling {
    told: Event,
    talk: Option<Event>,
}

struct Rumour {
    quarrel: Event,
    tellings: Vec<Telling>,
    mend: Option<Event>,
}

#[derive(Default)]
pub(super) struct Word {
    talks: VecDeque<Event>,
    rumours: BTreeMap<u64, Rumour>,
}

/// What makes a rumour worth an account, strongest first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Turn {
    /// A retelling turned the blame round.
    Garbled = 1,
    /// The two each told it their own way, and both versions are out.
    TwoSides,
    /// Somebody would not believe it.
    Doubted,
    /// They made it up, and somebody still holds the old version.
    Stale,
    /// It simply travelled: second-hand, to three or more.
    Travelled,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

impl Word {
    pub(super) fn observe(&mut self, e: &Event) {
        if !e.said.is_empty() && e.peer.is_some() {
            self.talks.push_back(e.clone());
            if self.talks.len() > TALKS {
                self.talks.pop_front();
            }
        }
        match &e.payload {
            Payload::Quarrel { .. } if e.kind == "quarrel" => {
                self.rumours.retain(|_, r| {
                    let last = r.tellings.last().map_or(r.quarrel.time, |t| t.told.time);
                    last + QUIET >= e.time
                });
                self.rumours.insert(
                    e.id,
                    Rumour {
                        quarrel: e.clone(),
                        tellings: vec![],
                        mend: None,
                    },
                );
            }
            Payload::Tell {
                tale: Tale::Quarrel,
                origin,
                ..
            } => {
                let talk = e
                    .parents
                    .get(1)
                    .and_then(|id| self.talks.iter().rev().find(|t| t.id == *id))
                    .cloned();
                if let Some(r) = self.rumours.get_mut(origin) {
                    r.tellings.push(Telling {
                        told: e.clone(),
                        talk,
                    });
                }
            }
            Payload::Amends { quarrel, .. } => {
                if let Some(r) = self.rumours.get_mut(quarrel) {
                    r.mend = Some(e.clone());
                }
            }
            _ => {}
        }
    }

    /// The accounts worth telling. With `every`, each one that matches
    /// `needle`; otherwise the fullest of each turn in its week.
    pub(super) fn told(&self, sim: &Sim, needle: &str, every: bool) -> Vec<Told> {
        let mut best: BTreeMap<(u64, Turn), (u64, Told)> = BTreeMap::new();
        let mut out = vec![];
        for r in self.rumours.values() {
            let Some((turn, rank, told)) = r.account(sim) else {
                continue;
            };
            let d = &sim.state().data;
            let near = told.rooms.iter().any(|&room| {
                d.rooms[room].name.to_lowercase().contains(needle)
                    || d.settlements[d.district(room)]
                        .name
                        .to_lowercase()
                        .contains(needle)
            });
            if !near
                && !told.story.to_lowercase().contains(needle)
                && !told.headline.to_lowercase().contains(needle)
            {
                continue;
            }
            if every {
                out.push(told);
                continue;
            }
            let key = (told.day / 7, turn);
            if best.get(&key).is_none_or(|(held, _)| rank > *held) {
                best.insert(key, (rank, told));
            }
        }
        out.extend(best.into_values().map(|(_, told)| told));
        out
    }
}

impl Rumour {
    fn account(&self, sim: &Sim) -> Option<(Turn, u64, Told)> {
        let Payload::Quarrel { over, blame, .. } = self.quarrel.payload else {
            return None;
        };
        if self.tellings.len() < 2 {
            return None;
        }
        let d = &sim.state().data;
        let people = d.people.len();
        let (a, b) = (self.quarrel.actor, self.quarrel.peer?);
        if a >= people || b >= people {
            return None;
        }
        let full = |i: Id| d.people[i].name.as_str();
        let name = |i: Id| first(full(i));

        // Each telling as the kernel wrote it.
        struct Heard<'a> {
            t: &'a Telling,
            teller: Id,
            listener: Id,
            blame: Option<Id>,
            hops: u8,
            believed: bool,
            garbled: bool,
            soured: Option<Id>,
        }
        let heard: Vec<Heard> = self
            .tellings
            .iter()
            .filter_map(|t| {
                let Payload::Tell {
                    blame,
                    hops,
                    believed,
                    garbled,
                    ref moved,
                    ..
                } = t.told.payload
                else {
                    return None;
                };
                let listener = t.told.peer?;
                (t.told.actor < people && listener < people).then(|| Heard {
                    t,
                    teller: t.told.actor,
                    listener,
                    blame,
                    hops,
                    believed,
                    garbled,
                    soured: blame.filter(|x| moved.iter().any(|&(y, by)| y == *x && by < 0)),
                })
            })
            .collect();
        if heard.len() < 2 {
            return None;
        }

        // What each listener holds now, in their own tidings.
        let holds = |who: Id| {
            sim.get(who)
                .tidings
                .iter()
                .find(|k| k.tale == Tale::Quarrel && k.origin == self.quarrel.id)
                .map(|k| k.blame)
        };
        let mut listeners: Vec<Id> = vec![];
        for h in heard.iter().filter(|h| h.believed) {
            if !listeners.contains(&h.listener) {
                listeners.push(h.listener);
            }
        }
        let holding = |x: Id| {
            listeners
                .iter()
                .copied()
                .filter(|&l| holds(l) == Some(Some(x)))
                .collect::<Vec<Id>>()
        };
        let (on_a, on_b) = (holding(a), holding(b));

        let garbled = heard.iter().find(|h| h.garbled && h.believed);
        let doubted = heard.iter().find(|h| !h.believed);
        let sides = heard.iter().any(|h| h.believed && h.blame == Some(a))
            && heard.iter().any(|h| h.believed && h.blame == Some(b));
        let stale: Vec<Id> = if self.mend.is_some() {
            on_a.iter().chain(&on_b).copied().collect()
        } else {
            vec![]
        };
        let far = heard.iter().any(|h| h.hops >= 2) && listeners.len() >= 3;
        let (turn, headline) = if let Some(h) = garbled {
            let x = h.blame.unwrap_or(a);
            (
                Turn::Garbled,
                format!(
                    "By the time it reached {}, {} was the one in the wrong",
                    full(h.listener),
                    name(x)
                ),
            )
        } else if sides && !on_a.is_empty() && !on_b.is_empty() {
            (
                Turn::TwoSides,
                if blame[0] == a && blame[1] == b {
                    format!("{} and {} each tell it as their own fault", full(a), full(b))
                } else {
                    format!(
                        "Two versions of {} and {}'s quarrel are going round",
                        full(a),
                        full(b)
                    )
                },
            )
        } else if let Some(h) = doubted {
            (
                Turn::Doubted,
                match h.blame {
                    Some(x) if x != h.teller => format!(
                        "{} would not believe it of {}",
                        full(h.listener),
                        full(x)
                    ),
                    _ => format!(
                        "{} would not take {}'s word for it",
                        full(h.listener),
                        full(h.teller)
                    ),
                },
            )
        } else if let Some(&l) = stale.first() {
            (
                Turn::Stale,
                format!(
                    "{} has not heard that {} and {} made it up",
                    full(l),
                    name(a),
                    name(b)
                ),
            )
        } else if far {
            (
                Turn::Travelled,
                format!(
                    "Word of {} and {}'s quarrel got as far as {}",
                    full(a),
                    full(b),
                    full(heard.last()?.listener)
                ),
            )
        } else {
            return None;
        };

        // The quarrel, and how each of the two saw it.
        let mut story = format!(
            "{} and {} fell out at {} over {}.",
            full(a),
            full(b),
            d.rooms[self.quarrel.room].spoken(),
            match over {
                Over::Words => "sharp words",
                Over::Unpaid => "a favour never returned",
            }
        );
        story += &match (blame[0] == a, blame[1] == b) {
            (false, false) => " Each held the other in the wrong.".to_string(),
            (true, true) => " Each took the blame on themselves, and said nothing of it to the other.".to_string(),
            (true, false) => format!(" Both put it down to {}.", name(a)),
            (false, true) => format!(" Both put it down to {}.", name(b)),
        };
        let mut cited: Vec<&Event> = vec![];
        // What was said is given as it was said: the account stands a mark
        // in for each line until its own names have been cut down, so a
        // name inside a quotation is left alone.
        let mut quotes: Vec<String> = vec![];
        let keep = |quotes: &mut Vec<String>, text: &str| {
            quotes.push(text.to_string());
            format!("\u{1}{}\u{1}", quotes.len() - 1)
        };
        if let Some(l) = self.quarrel.said.last() {
            write!(story, " {} had the last word, “{}”",name(l.who.min(people - 1)), keep(&mut quotes, &l.text)).unwrap();
            cited.push(&self.quarrel);
        }

        // Which tellings are told one by one: the turns first, then the
        // earliest, in the order they happened.
        let mut pick: Vec<usize> = (0..heard.len())
            .filter(|&k| heard[k].garbled || !heard[k].believed)
            .collect();
        pick.truncate(NAMED - 2);
        // Whoever the headline names is in the account.
        let key = match turn {
            Turn::Stale => heard.iter().rposition(|h| h.believed && Some(&h.listener) == stale.first()),
            Turn::Travelled => Some(heard.len() - 1),
            _ => None,
        };
        pick.extend(key.filter(|k| !pick.contains(k)));
        // How whoever turned it round, or was not believed, came by it.
        for at in 0..pick.len() {
            let k = pick[at];
            let from = |blamed: bool| {
                (0..k).rev().find(|&j| {
                    heard[j].listener == heard[k].teller && heard[j].believed && (!blamed || heard[j].blame.is_some())
                })
            };
            if let Some(j) = from(true).or_else(|| from(false))
                && !pick.contains(&j)
                && pick.len() < NAMED
            {
                pick.push(j);
            }
        }
        // Then each teller's first telling, so nobody says it five times:
        // the two themselves, and anybody whose own hearing of it has been
        // told. Somebody who only saw it is named when there is little else.
        for onlookers in [false, true] {
            for k in 0..heard.len() {
                if pick.len() >= if onlookers { 2 } else { NAMED } {
                    break;
                }
                let h = &heard[k];
                let known = onlookers
                    || [a, b].contains(&h.teller)
                    || pick.iter().any(|&p| p < k && heard[p].listener == h.teller);
                if known && !pick.iter().any(|&p| heard[p].teller == h.teller) {
                    pick.push(k);
                }
            }
        }
        pick.truncate(NAMED);
        pick.sort_unstable();
        let mut day = self.quarrel.time / DAY;
        let mut voiced = false;
        for &k in &pick {
            let h = &heard[k];
            let (t, l) = (name(h.teller), full(h.listener));
            let on = h.t.told.time / DAY;
            let when = match on - day.min(on) {
                0 => String::new(),
                1 => "The next day ".into(),
                n => format!("{n} days on "),
            };
            day = on;
            let party = h.teller == a || h.teller == b;
            let other = if h.teller == a { b } else { a };
            // What was actually said, where the talk was kept. The first
            // telling is quoted, and after it only the ones that were not a
            // party's own: the rest say the same words again.
            let again = party && voiced && h.believed;
            let spoken = h.t.talk.as_ref().filter(|_| !again).and_then(|talk| {
                let at = talk
                    .said
                    .iter()
                    .position(|s| s.who == h.teller && s.text.contains("fallen out"))?;
                Some((talk, at))
            });
            let turned = match h.blame {
                Some(x) if h.garbled => format!(", and by then it was {} who had been in the wrong", name(x)),
                _ => String::new(),
            };
            if let Some((talk, at)) = spoken {
                // The words carry whose doing it was; the account need not.
                voiced = true;
                let verb = if party || h.hops <= 1 { "told" } else { "passed it on to" };
                write!(story, " {when}{t} {verb} {l}{turned}: “{}”", keep(&mut quotes, &talk.said[at].text)).unwrap();
                if let Some(reply) = talk.said.get(at + 1).filter(|s| s.who == h.listener && !h.believed) {
                    write!(story, " {} said, “{}”", name(h.listener), keep(&mut quotes, &reply.text)).unwrap();
                }
                if !cited.iter().any(|e| e.id == talk.id) {
                    cited.push(talk);
                }
            } else {
                let line = match (party, h.hops, h.blame) {
                    (true, _, Some(x)) if x == h.teller => format!("{t} told {l}, and took the blame"),
                    (true, _, Some(_)) => format!("{t} told {l}, and put it on {}", name(other)),
                    (true, _, None) => format!("{t} told {l}, and could not say who began it"),
                    (false, _, Some(_)) if h.garbled => format!("{t} passed it on to {l}{turned}"),
                    (false, 1, Some(x)) => format!("{t}, who had been in the room, told {l} it was {}'s doing", name(x)),
                    (false, 1, None) => format!("{t}, who had been in the room, told {l} as much as could be seen"),
                    (false, _, Some(x)) => format!("{t} passed it on to {l} as it came: {}'s doing", name(x)),
                    (false, _, None) => format!("{t} passed it on to {l}, with nobody to blame"),
                };
                write!(story, " {when}{line}.").unwrap();
            }
            if !h.believed {
                write!(story, " {} did not believe it.", name(h.listener)).unwrap();
            } else if let Some(x) = h.soured.filter(|_| h.garbled) {
                write!(story, " {} has thought the less of {} since.", name(h.listener), name(x)).unwrap();
            }
        }

        // How it stands now.
        let list = |who: &[Id]| match who {
            [] => String::new(),
            [x] => full(*x).to_string(),
            [x, y] => format!("{} and {}", full(*x), full(*y)),
            [x, y, rest @ ..] => format!("{}, {} and {}", full(*x), full(*y), count(rest.len(), "other", "others")),
        };
        let verb = |who: &[Id], one: &'static str, many: &'static str| if who.len() == 1 { one } else { many };
        // Everyone who holds a version holds the same one.
        let one_sided = |story: &mut String, on: &[Id], x: Id, owns: bool| {
            write!(
                story,
                " As it stands {} {} {} in the wrong. {}",
                list(on),
                verb(on, "holds", "hold"),
                name(x),
                if owns {
                    format!("{} would not argue with them.", name(x))
                } else {
                    format!("Nobody has asked {}.", name(x))
                }
            )
            .unwrap()
        };
        match (&self.mend, on_a.is_empty(), on_b.is_empty()) {
            (Some(m), ea, eb) => {
                let Payload::Amends { days, .. } = m.payload else { return None };
                write!(
                    story,
                    " {} and {} made it up after {}.",
                    name(a),
                    name(b),
                    count(days.max(1) as usize, "day", "days")
                )
                .unwrap();
                if !ea {
                    write!(story, " {} {} not heard, and still {} {} in the wrong.", list(&on_a), verb(&on_a, "has", "have"), verb(&on_a, "holds", "hold"), name(a)).unwrap();
                }
                if !eb {
                    write!(story, " {} {} not heard, and still {} {} in the wrong.", list(&on_b), verb(&on_b, "has", "have"), verb(&on_b, "holds", "hold"), name(b)).unwrap();
                }
                if ea && eb {
                    story += " The news of that got round too.";
                }
            }
            (None, false, false) => write!(
                story,
                " As it stands {} {} {} in the wrong, and {} {} {}. The two have not made it up.",
                list(&on_a),
                verb(&on_a, "holds", "hold"),
                name(a),
                list(&on_b),
                verb(&on_b, "holds", "hold"),
                name(b)
            )
            .unwrap(),
            (None, false, true) => one_sided(&mut story, &on_a, a, blame[0] == a),
            (None, true, false) => one_sided(&mut story, &on_b, b, blame[1] == b),
            (None, true, true) => story += " The two have not made it up.",
        }

        let last = self
            .mend
            .iter()
            .chain(heard.iter().map(|h| &h.t.told))
            .max_by_key(|e| e.id)?;
        let filmed = cited.len() as u64;
        let mut more: Vec<Id> = vec![a, b];
        for h in &heard {
            more.extend([h.teller, h.listener]);
        }
        let mut told = Told::of(
            d,
            last.id,
            last.time / DAY,
            "Word going round",
            headline,
            story,
            &cited,
            &more,
        );
        for (k, said) in quotes.iter().enumerate() {
            told.story = told.story.replace(&format!("\u{1}{k}\u{1}"), said);
        }
        told.opening = self.quarrel.id;
        if !told.rooms.contains(&self.quarrel.room) {
            told.rooms.push(self.quarrel.room);
        }
        let rank = 10 * u64::from(garbled.is_some())
            + 6 * u64::from(doubted.is_some())
            + 4 * u64::from(sides)
            + 3 * u64::from(!stale.is_empty())
            + 2 * filmed
            + heard.len() as u64;
        Some((turn, rank, told))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fortnight of the real island has rumours in it, and what is told of
    /// each agrees with the kernel's own record of the tellings.
    #[test]
    fn a_quarrel_is_followed_from_mouth_to_mouth() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let mut stories = Stories::default();
        let mut seen = 0;
        let mut turned = 0;
        for day in 1..=14 {
            for hour in 0..24 {
                sim.advance((day - 1) * DAY + (hour + 1) * 60);
                for e in sim.state().events.iter().filter(|e| e.id > seen) {
                    stories.observe(e);
                    if matches!(e.payload, Payload::Tell { tale: Tale::Quarrel, garbled: true, believed: true, .. }) {
                        turned += 1;
                    }
                }
                seen = sim.state().events.back().map_or(seen, |e| e.id);
            }
        }
        let all = stories.word.told(&sim, "", true);
        assert!(!all.is_empty(), "no rumour worth telling in a fortnight");
        let d = &sim.state().data;
        for t in &all {
            assert_eq!(t.category, "Word going round");
            let r = &stories.word.rumours[&t.opening];
            // Everyone named in it took part in the quarrel or a telling.
            for &who in &t.people {
                let part = [r.quarrel.actor, r.quarrel.peer.unwrap()].contains(&who)
                    || r.tellings.iter().any(|x| x.told.actor == who || x.told.peer == Some(who))
                    || r.quarrel.said.iter().any(|l| l.who == who);
                assert!(part, "{} is in “{}” without a part in it", d.people[who].name, t.headline);
            }
            // A quoted telling is a line the kept conversation really has.
            for e in &t.cited {
                assert!(*e == r.quarrel.id || r.tellings.iter().any(|x| x.talk.as_ref().is_some_and(|k| k.id == *e)));
            }
            assert!(!t.story.contains("  ") && t.story.ends_with('.'), "{}", t.story);
        }
        // A blame turned round in the telling leads its account.
        if turned > 0 {
            assert!(all.iter().any(|t| t.headline.starts_with("By the time it reached")), "{turned} turned tellings and no account of one");
        }
        // The Chronicle's own page takes at most one of each turn a week.
        let page = stories.word.told(&sim, "", false);
        assert!(!page.is_empty() && page.len() <= all.len() && page.len() <= 10);
    }
}
