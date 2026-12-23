//! The social ledger: falling-outs, the news of them, friendships and the
//! groups they make, told only from events the kernel wrote.
//!
//! Every line is a typed event (`Quarrel`, `Tell`, `Urged`, `Amends`,
//! `Friends`) joined to the quarrel or friendship it belongs to by the
//! kernel's own origin ids. Nothing is inferred from two residents being in
//! one room. The ledger reads the island's bonds only to report where things
//! stand now; what any resident believes stays in the resident's own tidings.
use sim_core::{Event, Id, Minute, Over, Payload, Sim, Tale};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write;

struct Telling {
    time: Minute,
    teller: Id,
    listener: Id,
    hops: u8,
    confidence: i32,
    believed: bool,
    garbled: bool,
    blame: Option<Id>,
    moved: Vec<(Id, i32)>,
}

struct Feud {
    id: u64,
    time: Minute,
    room: Id,
    a: Id,
    b: Id,
    over: Over,
    blame: [Id; 2],
    /// What the sharp words were, when the exchange before it is known.
    intent: Option<String>,
    urged: Vec<(Minute, Id, Id)>,
    amends: Option<(Minute, u64, Option<Id>)>,
}

struct Friendship {
    id: u64,
    time: Minute,
    a: Id,
    b: Id,
    trust: [i32; 2],
}

/// A shared moment that bears on a pair, kept so a friendship can say what led to it.
struct Moment {
    time: Minute,
    text: String,
}

#[derive(Default)]
pub(super) struct Social {
    feuds: BTreeMap<u64, Feud>,
    tellings: BTreeMap<u64, Vec<Telling>>,
    friendships: Vec<Friendship>,
    history: BTreeMap<(Id, Id), Vec<Moment>>,
    recent: VecDeque<(u64, String)>,
    tells: u64,
    /// Everyone with a tale of any kind about them, by teller, for the temperament table.
    by_teller: BTreeMap<Id, u64>,
    by_quarrel: BTreeMap<Id, u64>,
}

fn pair(a: Id, b: Id) -> (Id, Id) {
    (a.min(b), a.max(b))
}

fn when(t: Minute) -> String {
    format!("day {} {:02}:{:02}", t / 1440 + 1, t % 1440 / 60, t % 60)
}

impl Social {
    pub fn observe(&mut self, e: &Event) {
        let peer = e.peer.unwrap_or(e.actor);
        match &e.payload {
            Payload::Exchange { intent, aid, .. } => {
                self.recent.push_back((e.id, intent.clone()));
                if self.recent.len() > 64 {
                    self.recent.pop_front();
                }
                if let Some(aid) = aid {
                    let text = if aid.repayment {
                        format!("#{} returned a favor to #{}", aid.helper, aid.recipient)
                    } else {
                        format!("#{} helped #{}", aid.helper, aid.recipient)
                    };
                    self.moment(aid.helper, aid.recipient, e.time, text);
                }
            }
            Payload::Gift {
                giver, receiver, ..
            } => self.moment(
                *giver,
                *receiver,
                e.time,
                format!("#{giver} gave #{receiver} a keepsake"),
            ),
            Payload::Stranded { .. } => self.moment(
                e.actor,
                peer,
                e.time,
                "were turned back at the quay together".into(),
            ),
            Payload::Quarrel { over, blame, .. } => {
                let intent = e
                    .parents
                    .iter()
                    .find_map(|p| self.recent.iter().find(|(id, _)| id == p))
                    .map(|(_, intent)| intent.clone());
                self.feuds.insert(
                    e.id,
                    Feud {
                        id: e.id,
                        time: e.time,
                        room: e.room,
                        a: e.actor,
                        b: peer,
                        over: *over,
                        blame: *blame,
                        intent,
                        urged: vec![],
                        amends: None,
                    },
                );
                *self.by_quarrel.entry(e.actor).or_default() += 1;
                *self.by_quarrel.entry(peer).or_default() += 1;
                self.moment(e.actor, peer, e.time, "fell out".into());
            }
            Payload::Urged { quarrel, .. } => {
                if let Some(f) = self.feuds.get_mut(quarrel) {
                    f.urged.push((e.time, e.actor, peer));
                }
            }
            Payload::Amends {
                quarrel,
                days,
                mediator,
            } => {
                if let Some(f) = self.feuds.get_mut(quarrel) {
                    f.amends = Some((e.time, *days, *mediator));
                }
                self.moment(e.actor, peer, e.time, "made it up".into());
            }
            Payload::Friends { trust } => self.friendships.push(Friendship {
                id: e.id,
                time: e.time,
                a: e.actor,
                b: peer,
                trust: *trust,
            }),
            Payload::Tell {
                origin,
                hops,
                confidence,
                believed,
                garbled,
                blame,
                moved,
                ..
            } => {
                self.tells += 1;
                *self.by_teller.entry(e.actor).or_default() += 1;
                self.tellings.entry(*origin).or_default().push(Telling {
                    time: e.time,
                    teller: e.actor,
                    listener: peer,
                    hops: *hops,
                    confidence: *confidence,
                    believed: *believed,
                    garbled: *garbled,
                    blame: *blame,
                    moved: moved.clone(),
                });
            }
            _ => {}
        }
    }

    fn moment(&mut self, a: Id, b: Id, time: Minute, text: String) {
        let list = self.history.entry(pair(a, b)).or_default();
        list.push(Moment { time, text });
        if list.len() > 24 {
            list.remove(0);
        }
    }

    pub fn render(&self, sim: &Sim, follow: Option<&str>, limit: usize) -> String {
        let data = &sim.state().data;
        let name = |id: Id| data.people[id].name.as_str();
        let place = |id: Id| {
            format!(
                "{}, {}",
                data.rooms[id].name,
                data.settlements[data.district(id)].name
            )
        };
        let want = follow.map(str::to_lowercase);
        let about = |ids: &[Id]| {
            want.as_ref()
                .is_none_or(|w| ids.iter().any(|&i| name(i).to_lowercase().contains(w)))
        };
        let mut out = String::new();
        let stats = &sim.state().stats;
        let _ = writeln!(
            out,
            "\n== Social ledger: {} falling-outs, {} made up, {} friendships, {} tidings passed on ==",
            self.feuds.len(),
            self.feuds.values().filter(|f| f.amends.is_some()).count(),
            self.friendships.len(),
            self.tells
        );
        let _ = stats;

        // The falling-outs worth reading: the most talked about first.
        let mut feuds: Vec<&Feud> = self
            .feuds
            .values()
            .filter(|f| {
                let heard = self.tellings.get(&f.id).map_or(Vec::new(), |t| {
                    t.iter().flat_map(|t| [t.teller, t.listener]).collect()
                });
                about(&[f.a, f.b]) || (want.is_some() && about(&heard))
            })
            .collect();
        feuds.sort_by_key(|f| {
            let told = self.tellings.get(&f.id).map_or(0, Vec::len);
            (
                std::cmp::Reverse(told + 6 * f.urged.len() + 4 * f.amends.is_some() as usize),
                f.time,
            )
        });
        let _ = writeln!(out, "-- Falling-outs --");
        for f in feuds.iter().take(limit) {
            let _ = writeln!(
                out,
                "{}: {} and {} fell out at {} {} (#{}).",
                when(f.time),
                name(f.a),
                name(f.b),
                place(f.room),
                match (f.over, f.intent.as_deref()) {
                    (Over::Unpaid, _) =>
                        "over a favor that had gone unreturned for a week".to_string(),
                    (Over::Words, Some("complain")) => "after a complaint turned sharp".to_string(),
                    (Over::Words, Some("disagree")) => "after a disagreement".to_string(),
                    (Over::Words, _) => "over sharp words".to_string(),
                },
                f.id
            );
            let view = |me: Id, blamed: Id| {
                if blamed == me {
                    format!("{} took the fault on themself", name(me))
                } else {
                    format!("{} blamed {}", name(me), name(blamed))
                }
            };
            let _ = writeln!(
                out,
                "    {}; {}.",
                view(f.a, f.blame[0]),
                view(f.b, f.blame[1])
            );
            let mut events: Vec<(Minute, String)> = vec![];
            for t in self.tellings.get(&f.id).into_iter().flatten() {
                let how = match t.hops {
                    0 | 1 => "first-hand".to_string(),
                    2 => "second-hand".to_string(),
                    3 => "third-hand".to_string(),
                    n => format!("{n} mouths removed"),
                };
                let verdict = if t.believed {
                    let swayed: Vec<String> = t
                        .moved
                        .iter()
                        .map(|&(x, d)| {
                            format!(
                                "{}'s opinion of {} {} by {}",
                                name(t.listener),
                                name(x),
                                if d < 0 { "fell" } else { "rose" },
                                d.abs()
                            )
                        })
                        .collect();
                    format!("{}% sure; {}", t.confidence, swayed.join(", "))
                } else {
                    "and did not believe it".to_string()
                };
                let blame = match t.blame {
                    Some(b) => format!(", saying {} was in the wrong", name(b)),
                    None => String::new(),
                };
                let turned = if t.garbled {
                    " (the telling had turned the blame round)"
                } else {
                    ""
                };
                events.push((
                    t.time,
                    format!(
                        "{} told {}{blame}{turned}: {how}, {verdict}.",
                        name(t.teller),
                        name(t.listener)
                    ),
                ));
            }
            for &(time, by, to) in &f.urged {
                events.push((
                    time,
                    format!(
                        "{} urged {} to make it up with {}.",
                        name(by),
                        name(to),
                        name(if to == f.a { f.b } else { f.a })
                    ),
                ));
            }
            events.sort();
            let shown = events.len().min(6);
            for (time, text) in events.iter().take(shown) {
                let _ = writeln!(out, "    {}: {text}", when(*time));
            }
            if events.len() > shown {
                let _ = writeln!(out, "    ... and {} more tellings.", events.len() - shown);
            }
            let (ab, ba) = (sim.get(f.a).bonds.get(&f.b), sim.get(f.b).bonds.get(&f.a));
            let trust = |b: Option<&sim_core::Bond>| b.map_or(0, |b| b.trust);
            match f.amends {
                Some((time, days, mediator)) => {
                    let _ = writeln!(
                        out,
                        "    {}: {} and {} made it up after {days} days{}. They now trust each other {} and {}.",
                        when(time),
                        name(f.a),
                        name(f.b),
                        mediator.map_or(String::new(), |m| format!(", with {} urging it", name(m))),
                        trust(ab),
                        trust(ba)
                    );
                }
                None => {
                    let _ = writeln!(
                        out,
                        "    Still not made up at {}: they trust each other {} and {}.",
                        when(sim.state().clock.now),
                        trust(ab),
                        trust(ba)
                    );
                }
            }
        }
        if feuds.len() > limit {
            let _ = writeln!(
                out,
                "    ... {} more falling-outs not shown.",
                feuds.len() - limit
            );
        }

        let _ = writeln!(out, "-- Friendships --");
        let friendships: Vec<_> = self
            .friendships
            .iter()
            .filter(|f| about(&[f.a, f.b]))
            .collect();
        for f in friendships.iter().take(limit) {
            let past: Vec<String> = self
                .history
                .get(&pair(f.a, f.b))
                .into_iter()
                .flatten()
                .filter(|m| m.time <= f.time)
                .map(|m| {
                    format!(
                        "{} (day {})",
                        m.text
                            .replace(&format!("#{}", f.a), name(f.a))
                            .replace(&format!("#{}", f.b), name(f.b)),
                        m.time / 1440 + 1
                    )
                })
                .collect();
            let _ = writeln!(
                out,
                "{}: {} and {} became friends (trust {} and {}, #{}).{}",
                when(f.time),
                name(f.a),
                name(f.b),
                f.trust[0],
                f.trust[1],
                f.id,
                if past.is_empty() {
                    " Nothing out of the ordinary came before: many ordinary talks.".to_string()
                } else {
                    format!(" Before it: {}.", past.join("; "))
                }
            );
        }
        if friendships.len() > limit {
            let _ = writeln!(
                out,
                "    ... {} more friendships not shown.",
                friendships.len() - limit
            );
        }

        // Groups of friends as they stand now.
        let _ = writeln!(out, "-- Circles of friends now --");
        let n = data.people.len();
        let mut parent: Vec<usize> = (0..n).collect();
        fn root(p: &mut Vec<usize>, x: usize) -> usize {
            if p[x] != x {
                let r = root(p, p[x]);
                p[x] = r;
            }
            p[x]
        }
        for i in 0..n {
            for (&j, b) in &sim.get(i).bonds {
                if b.friends.is_some() {
                    let (x, y) = (root(&mut parent, i), root(&mut parent, j));
                    parent[x] = y;
                }
            }
        }
        let mut groups: BTreeMap<usize, BTreeSet<Id>> = BTreeMap::new();
        for i in 0..n {
            if sim.get(i).bonds.values().any(|b| b.friends.is_some()) {
                let r = root(&mut parent, i);
                groups.entry(r).or_default().insert(i);
            }
        }
        let mut groups: Vec<_> = groups
            .into_values()
            .filter(|g| g.len() >= 3 && g.iter().any(|&i| about(&[i])))
            .collect();
        groups.sort_by_key(|g| std::cmp::Reverse(g.len()));
        if groups.is_empty() {
            let _ = writeln!(out, "No circle of three or more friends has formed yet.");
        }
        for g in groups.iter().take(limit) {
            let ties = g
                .iter()
                .flat_map(|&i| {
                    sim.get(i)
                        .bonds
                        .iter()
                        .filter(move |(j, b)| i < **j && b.friends.is_some() && g.contains(j))
                })
                .count();
            let started = g
                .iter()
                .flat_map(|&i| sim.get(i).bonds.values().filter_map(|b| b.friends))
                .filter_map(|id| self.friendships.iter().find(|f| f.id == id).map(|f| f.time))
                .min();
            let towns: BTreeSet<&str> = g
                .iter()
                .map(|&i| {
                    data.settlements[data.district(data.people[i].home)]
                        .name
                        .as_str()
                })
                .collect();
            let _ = writeln!(
                out,
                "{} friends in {}, {ties} ties, the first formed {}: {}.",
                g.len(),
                towns.into_iter().collect::<Vec<_>>().join(" and "),
                started.map_or("before this run".into(), when),
                g.iter().map(|&i| name(i)).collect::<Vec<_>>().join(", ")
            );
        }

        if let Some(w) = &want {
            // One resident's own side of it: what they hold to be true.
            for i in (0..n).filter(|&i| name(i).to_lowercase().contains(w.as_str())) {
                let a = sim.get(i);
                let _ = writeln!(out, "-- {} now --", name(i));
                let friends: Vec<_> = a
                    .bonds
                    .iter()
                    .filter(|(_, b)| b.friends.is_some())
                    .map(|(&j, _)| name(j))
                    .collect();
                let rifts: Vec<_> = a
                    .bonds
                    .iter()
                    .filter(|(_, b)| b.rift.is_some())
                    .map(|(&j, _)| name(j))
                    .collect();
                let _ = writeln!(
                    out,
                    "Friends: {}. Not speaking to: {}. Holds {} pieces of news.",
                    if friends.is_empty() {
                        "none yet".into()
                    } else {
                        friends.join(", ")
                    },
                    if rifts.is_empty() {
                        "nobody".into()
                    } else {
                        rifts.join(", ")
                    },
                    a.tidings.len()
                );
                for t in &a.tidings {
                    let _ = writeln!(
                        out,
                        "    believes ({}% sure, {}): {}",
                        t.confidence,
                        if t.hops == 0 {
                            "saw it".to_string()
                        } else {
                            format!("told by {}", name(t.from))
                        },
                        sentence(data, t.tale, t.who, t.other, t.blame)
                    );
                }
            }
        }

        // What temperament does: the numbers behind "recognizably different".
        let _ = writeln!(out, "-- Temperament --");
        let quarter = |key: &dyn Fn(Id) -> i32, tally: &BTreeMap<Id, u64>| {
            let mut order: Vec<Id> = (0..n)
                .filter(|&i| data.people[i].machine.is_none())
                .collect();
            order.sort_by_key(|&i| (key(i), i));
            let q = order.len() / 4;
            let mean = |ids: &[Id]| {
                ids.iter().map(|i| *tally.get(i).unwrap_or(&0)).sum::<u64>() as f64
                    / ids.len().max(1) as f64
            };
            (mean(&order[..q]), mean(&order[order.len() - q..]))
        };
        let (low, high) = quarter(&|i| data.people[i].social, &self.by_teller);
        let _ = writeln!(
            out,
            "Tidings passed on per resident: {low:.1} among the least sociable quarter, {high:.1} among the most."
        );
        let (low, high) = quarter(&|i| data.people[i].community, &self.by_quarrel);
        let _ = writeln!(
            out,
            "Falling-outs per resident: {low:.1} among the least community-minded quarter, {high:.1} among the most."
        );
        out
    }
}

fn sentence(data: &sim_core::Content, tale: Tale, who: Id, other: Id, blame: Option<Id>) -> String {
    let n = |i: Id| data.people[i].name.as_str();
    match tale {
        Tale::Helped => format!("{} helped {}", n(who), n(other)),
        Tale::Repaid => format!("{} returned a favor to {}", n(who), n(other)),
        Tale::Gift => format!("{} gave {} a keepsake", n(who), n(other)),
        Tale::Friends => format!("{} and {} became friends", n(who), n(other)),
        Tale::Amends => format!("{} and {} made it up", n(who), n(other)),
        Tale::Quarrel => match blame {
            Some(b) => format!(
                "{} and {} fell out and {} was in the wrong",
                n(who),
                n(other),
                n(b)
            ),
            None => format!("{} and {} fell out", n(who), n(other)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::VILLAGE;

    fn run(seed: u64, days: u64) -> (Sim, Social, Vec<Event>) {
        let mut sim = Sim::new(seed, VILLAGE);
        let (mut social, mut all, mut prior) = (Social::default(), vec![], 0);
        let end = 1440 * days;
        while sim.state().clock.now < end {
            sim.advance((sim.state().clock.now + 60).min(end));
            for e in sim.state().events.iter().filter(|e| e.id > prior) {
                social.observe(e);
                all.push(e.clone());
            }
            prior = sim.state().stats.events;
        }
        (sim, social, all)
    }

    /// Criterion 7: every line of the ledger is a recorded event, and the
    /// state it says things stand in is the state the island is in.
    #[test]
    fn the_ledger_says_only_what_the_kernel_recorded() {
        // Sharp words now need a repeat within a week to open a rift.
        // Sample three months to cover enough quarrels and reconciliations.
        let (sim, social, events) = run(42, 90);
        let data = &sim.state().data;
        let name = |i: Id| data.people[i].name.clone();
        let text = social.render(&sim, None, usize::MAX);
        let count = |f: &dyn Fn(&Payload) -> bool| events.iter().filter(|e| f(&e.payload)).count();
        let quarrels = count(&|p| matches!(p, Payload::Quarrel { .. }));
        let amends = count(&|p| matches!(p, Payload::Amends { .. }));
        let friends = count(&|p| matches!(p, Payload::Friends { .. }));
        let told = count(&|p| matches!(p, Payload::Tell { .. }));
        assert!(quarrels >= 20 && amends >= 10 && friends >= 10 && told >= 200);
        assert!(
            text.contains(&format!(
                "{quarrels} falling-outs, {amends} made up, {friends} friendships, {told} tidings passed on"
            )),
            "{}",
            text.lines().nth(1).unwrap_or("")
        );
        let (mut open, mut closed, mut lines) = (0, 0, 0);
        for q in events
            .iter()
            .filter(|e| matches!(e.payload, Payload::Quarrel { .. }))
        {
            let (a, b) = (q.actor, q.peer.unwrap());
            let at = text
                .find(&format!("(#{}).", q.id))
                .expect("every quarrel is told");
            let block = &text[at..];
            let block = &block[..block.find("\nday ").unwrap_or(block.len())];
            assert!(
                block.contains(&format!("{} blamed", name(a)))
                    || block.contains(&format!("{} took the fault", name(a)))
            );
            let made = events
                .iter()
                .find(|e| matches!(e.payload, Payload::Amends { quarrel, .. } if quarrel == q.id));
            match made {
                Some(m) => {
                    let Payload::Amends { days, .. } = m.payload else {
                        unreachable!()
                    };
                    assert!(block.contains(&format!("made it up after {days} days")));
                    closed += 1;
                }
                None => {
                    assert!(block.contains("Still not made up"));
                    // Both sides really do still hold this very quarrel open.
                    assert_eq!(sim.get(a).bonds[&b].rift.map(|r| r.event), Some(q.id));
                    assert_eq!(sim.get(b).bonds[&a].rift.map(|r| r.event), Some(q.id));
                    open += 1;
                }
            }
            // Each telling shown is a recorded one, in its words.
            for line in block.lines().filter(|l| l.contains(" told ")) {
                let hit = events.iter().find(|e| {
                    let Payload::Tell {
                        origin,
                        believed,
                        garbled,
                        ..
                    } = &e.payload
                    else {
                        return false;
                    };
                    *origin == q.id
                        && line.contains(&format!(
                            "{}: {} told {}",
                            when(e.time),
                            name(e.actor),
                            name(e.peer.unwrap())
                        ))
                        && line.contains("did not believe") == !believed
                        && line.contains("turned the blame round") == *garbled
                });
                assert!(hit.is_some(), "no such telling: {line}");
                lines += 1;
            }
        }
        assert!(open > 0 && closed > 0 && lines > 50);
        // One resident's own side matches their bonds.
        let who = (0..VILLAGE)
            .find(|&i| sim.get(i).bonds.values().any(|b| b.rift.is_some()))
            .unwrap();
        let view = social.render(&sim, Some(&name(who)), 3);
        for (&j, b) in &sim.get(who).bonds {
            if b.rift.is_some() {
                assert!(view.contains(&name(j)), "{view}");
            }
        }
    }

    /// Criterion 8: a month saved as JSON and resumed lives the same month.
    #[test]
    fn a_saved_month_resumes_into_the_same_social_life() {
        let mut whole = Sim::new(42, VILLAGE);
        whole.advance(14 * 1440);
        let bytes = serde_json::to_vec(&whole.save_view()).unwrap();
        let mut resumed = crate::storage::load(&bytes).unwrap();
        whole.advance(30 * 1440);
        resumed.advance(30 * 1440);
        assert!(whole.state().stats.quarrels > 0 && whole.state().stats.told > 0);
        assert!(
            serde_json::to_vec(&whole.save_view()).unwrap()
                == serde_json::to_vec(&resumed.save_view()).unwrap()
        );
    }
}
