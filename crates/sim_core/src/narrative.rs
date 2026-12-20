//! One resident's life, told as a day: where they went, what they chose and
//! why, who they met and what went wrong.
//!
//! Everything is folded from the kernel's event stream. The "why" of each
//! beat is the structured `Reason` the decision core attaches to the plan it
//! took; nothing here re-derives a motive. Repeated activity collapses.
use crate::*;
use std::collections::{BTreeMap, BTreeSet};

struct Note {
    key: String,
    text: String,
    count: u32,
    bad: bool,
}

struct Beat {
    act: Option<Act>,
    time: Minute,
    head: String,
    why: String,
    legs: u32,
    arrived: Minute,
    done: Minute,
    repeats: u32,
    notes: Vec<Note>,
}

#[derive(Default)]
struct Tally {
    decisions: u32,
    legs: u32,
    wages: u32,
    wrong: u32,
    met: BTreeSet<String>,
    needs: BTreeMap<String, u32>,
}

pub struct Follow {
    needle: String,
    who: Option<Id>,
    beats: Vec<Beat>,
    days: BTreeMap<u64, Tally>,
}

fn hm(t: Minute) -> String {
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

fn feeling(need: Need, urgency: i32) -> String {
    let very = if urgency >= 75 {
        "badly "
    } else if urgency >= 40 {
        ""
    } else {
        "a little "
    };
    match need {
        Need::Food => format!("{very}hungry"),
        Need::Sleep => format!("{very}tired"),
        Need::Ease => format!("{very}worn and wanting ease"),
        Need::Purpose => "work to be done".to_string(),
        Need::Company => format!("{very}wanting company"),
        Need::Play => format!("{very}wanting some time of their own"),
        other => format!("{other:?} pressing").to_lowercase(),
    }
}

fn deed(act: Act, place: &str, peer: Option<&str>) -> String {
    let with = peer.unwrap_or("someone");
    match act {
        Act::Eat => format!("went to eat at {place}"),
        Act::Sleep => format!("turned in at {place}"),
        Act::Work => format!("went to work at {place}"),
        Act::Rest => format!("rested at {place}"),
        Act::Personal => format!("took time of their own at {place}"),
        Act::Talk => format!("sought out {with} at {place}"),
        Act::Assist => format!("went to help {with} at {place}"),
        Act::Wait => format!("waited at {place}"),
        Act::Fetch => format!("went to fetch materials via {place}"),
        Act::MendBoat => format!("went to mend a grounded skiff at {place}"),
        Act::Supply => format!("went for station parts via {place}"),
        other => format!("{other:?} at {place}").to_lowercase(),
    }
}

fn reasoning(why: &Reason) -> String {
    let mut s = format!(
        "{} ({}%), offered by {}",
        feeling(why.need, why.urgency),
        why.urgency.clamp(0, 100),
        why.provider
    );
    let up = why.factors.iter().filter(|f| f.1 >= 10).max_by_key(|f| f.1);
    let down = why
        .factors
        .iter()
        .filter(|f| f.1 <= -10)
        .min_by_key(|f| f.1);
    if let Some((n, d)) = up {
        s.push_str(&format!("; {n} counted for it ({d:+})"));
    }
    if let Some((n, d)) = down {
        s.push_str(&format!("; {n} counted against ({d:+})"));
    }
    if why.committed {
        s.push_str("; carrying on with what they had set out to do");
    }
    if let Some(n) = why.interrupted.filter(|n| *n != why.need) {
        s.push_str(&format!("; dropped {n:?} for this").to_lowercase());
    }
    s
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

    fn name(sim: &Sim, id: Id) -> String {
        sim.state()
            .data
            .people
            .get(id)
            .map_or("somebody".to_string(), |p| p.name.clone())
    }

    fn place(sim: &Sim, room: Id) -> String {
        let data = &sim.state().data;
        data.rooms.get(room).map_or("somewhere".to_string(), |r| {
            if r.town.is_empty() {
                r.name.clone()
            } else {
                format!("{}, {}", r.name, r.town)
            }
        })
    }

    fn note(&mut self, e: &Event, text: String, bad: bool) {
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
            });
        }
        let beat = self.beats.last_mut().unwrap();
        beat.done = beat.done.max(e.time);
        let key = format!("{}/{}", e.system, e.kind);
        if let Some(n) = beat.notes.iter_mut().find(|n| n.key == key) {
            n.count += 1;
            n.text = text;
        } else {
            beat.notes.push(Note {
                key,
                text,
                count: 1,
                bad,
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
        if !mine && e.peer != Some(me) {
            return;
        }
        let my_name = Self::name(sim, me);
        let other = if mine { e.peer } else { Some(e.actor) }.filter(|p| *p != me);
        let day = self.days.entry(e.time / 1440).or_default();
        if let Some(o) = other {
            day.met.insert(Self::name(sim, o));
        }
        if !mine {
            // Someone else's event that names the followed resident.
            let them = Self::name(sim, e.actor);
            match (&e.payload, e.system.as_str()) {
                (Payload::Decision(plan), _) => {
                    let text = match plan.act {
                        Act::Talk => format!("{them} came looking for a word"),
                        Act::Assist => format!("{them} came to lend a hand"),
                        a => format!("{them} came over ({a:?})").to_lowercase(),
                    };
                    self.note(e, text, false)
                }
                _ => self.note(e, format!("{them}: {} ({})", e.detail, e.kind), false),
            }
            return;
        }
        match (e.system.as_str(), e.kind.as_str(), &e.payload) {
            ("utility", "choose", Payload::Decision(plan)) => {
                day.decisions += 1;
                let peer = plan.peer.map(|p| Self::name(sim, p));
                let place = Self::place(sim, plan.to);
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
                    None => deed(plan.act, &place, peer.as_deref()),
                };
                let why = plan.why.as_ref().map(reasoning).unwrap_or_default();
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
                });
            }
            ("activity", "complete", _) => {
                let travel = e.detail == "Travel";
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
            (system, kind, _) => {
                let bad = e.outcome.went_wrong();
                let detail = e.detail.strip_prefix(&my_name).unwrap_or(&e.detail).trim();
                let text = match (system, kind) {
                    ("social", "feud") => format!(
                        "fell into a feud with {} and will not sit with them",
                        other.map_or("someone".to_string(), |o| Self::name(sim, o))
                    ),
                    ("social", "mend") => format!(
                        "let the grudge against {} go",
                        other.map_or("someone".to_string(), |o| Self::name(sim, o))
                    ),
                    ("social", "gossip") => match e.payload {
                        Payload::Standing {
                            teller,
                            hearer,
                            about,
                            shift,
                        } => format!(
                            "{} spoke {} of {} to {}",
                            Self::name(sim, teller),
                            if shift > 0 { "well" } else { "ill" },
                            Self::name(sim, about),
                            Self::name(sim, hearer)
                        ),
                        _ => detail.to_string(),
                    },
                    ("social", k) => format!(
                        "{} with {} ({k})",
                        detail,
                        other.map_or("someone".to_string(), |o| Self::name(sim, o))
                    ),
                    ("activity", "failed") => format!("it went wrong: {detail}"),
                    ("weather", "heard") => format!("heard the weather {detail}"),
                    ("perception", _) => format!("noticed: {detail}"),
                    _ => detail.to_string(),
                };
                self.note(e, text, bad)
            }
        }
    }

    pub fn render(&self, sim: &Sim) -> String {
        let Some(me) = self.who else {
            return format!("No resident matches {:?}.\n", self.needle);
        };
        let p = &sim.state().data.people[me];
        let mut out = format!("\n# Following {}\n", p.name);
        // The shape of each day: the hours each kind of choice held them.
        let mut shape: BTreeMap<u64, BTreeMap<&str, u64>> = BTreeMap::new();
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
        let mut day = u64::MAX;
        for b in &self.beats {
            let d = b.time / 1440;
            if d != day {
                day = d;
                let t = self.days.get(&d);
                out.push_str(&format!("\n## Day {d}\n"));
                if let Some(h) = shape.get(&d) {
                    let mut h: Vec<_> = h.iter().filter(|(_, m)| **m >= 15).collect();
                    h.sort_by(|a, b| b.1.cmp(a.1));
                    let h: Vec<_> = h
                        .iter()
                        .map(|(w, m)| format!("{}h{:02} {w}", **m / 60, **m % 60))
                        .collect();
                    if !h.is_empty() {
                        out.push_str(&format!(
                            "The shape of it: {} (walks included).\n",
                            h.join(", ")
                        ));
                    }
                }
                if let Some(t) = t {
                    let mut needs: Vec<_> = t.needs.iter().collect();
                    needs.sort_by(|a, b| b.1.cmp(a.1));
                    let needs: Vec<_> = needs
                        .iter()
                        .take(3)
                        .map(|(k, v)| format!("{k} x{v}"))
                        .collect();
                    let met: Vec<_> = t.met.iter().cloned().collect();
                    out.push_str(&format!(
                        "{} choices (mostly {}), {} stretches on foot, paid {} times, {} went wrong. Met: {}.\n\n",
                        t.decisions,
                        if needs.is_empty() { "-".into() } else { needs.join(", ") },
                        t.legs,
                        t.wages,
                        t.wrong,
                        if met.is_empty() { "nobody".into() } else { met.join(", ") },
                    ));
                }
            }
            let mut line = format!("{}  {}", hm(b.time), capital(&b.head));
            if b.repeats > 1 {
                line.push_str(&format!(
                    " (chose it {} times running, until {})",
                    b.repeats,
                    hm(b.done)
                ));
            }
            if !b.why.is_empty() {
                line.push_str(&format!(" — {}", b.why));
            }
            line.push('.');
            if b.legs > 0 {
                line.push_str(&format!(
                    " Walked {} stretch{}, there by {}.",
                    b.legs,
                    if b.legs == 1 { "" } else { "es" },
                    hm(b.arrived)
                ));
            }
            out.push_str(&line);
            out.push('\n');
            for n in &b.notes {
                let mark = if n.bad { "!" } else { "·" };
                let times = if n.count > 1 {
                    format!(" (x{}, last shown)", n.count)
                } else {
                    String::new()
                };
                out.push_str(&format!("         {mark} {}{times}\n", capital(&n.text)));
            }
        }
        // Where the telling leaves them.
        let a = sim.get(me);
        let n = sim.needs(me);
        out.push_str(&format!(
            "\n## Now ({})\nAt {}. Needs: food {} sleep {} ease {} purpose {} company {} play {}.\n",
            hm(sim.state().clock.now),
            Self::place(sim, a.room),
            n.food, n.sleep, n.ease, n.purpose, n.company, n.play
        ));
        if let Some(g) = a.intention {
            out.push_str(&format!(
                "Holding to: {} since {} ({} steps carried on).\n",
                deed(g.act, &Self::place(sim, g.to), None),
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
                .map(|st| deed(st.act, &Self::place(sim, st.to), None))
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

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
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
