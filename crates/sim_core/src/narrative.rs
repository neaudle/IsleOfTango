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
        if let Some(n) = beat.notes.iter_mut().find(|n| same(&n.key)) {
            n.count += 1;
            n.text = text;
            n.event = e.id;
            n.bad |= bad;
            n.other = other.or(n.other);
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
        if let Some(o) = other {
            day.met.insert(o);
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
                    self.note(e, text, false, Some(e.actor))
                }
                _ => self.note(
                    e,
                    format!("{them}: {} ({})", e.detail, e.kind),
                    false,
                    Some(e.actor),
                ),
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
                self.beats.push(Beat {
                    act: Some(plan.act),
                    time: e.time,
                    head,
                    why: plan.why.as_ref().map(reasoning).unwrap_or_default(),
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
            (system, kind, _) => {
                let bad = e.outcome.went_wrong();
                // Borrowed, not cloned: this runs for every event of every resident.
                let my_name = sim
                    .state()
                    .data
                    .people
                    .get(me)
                    .map_or("somebody", |p| p.name.as_str());
                let detail = e.detail.strip_prefix(my_name).unwrap_or(&e.detail).trim();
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
                self.note(e, text, bad, other)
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
            let h: Vec<_> = day
                .shape
                .iter()
                .map(|(w, m)| format!("{}h{:02} {w}", m / 60, m % 60))
                .collect();
            if !h.is_empty() {
                out.push_str(&format!(
                    "By the clock, they spent: {} (walks included).\n",
                    h.join(", ")
                ));
            }
            if self.days.contains_key(&day.index) {
                let needs: Vec<_> = day
                    .needs
                    .iter()
                    .take(3)
                    .map(|(k, v)| format!("{k} x{v}"))
                    .collect();
                let mut met: Vec<_> = day.met.iter().map(|&o| Self::name(sim, o)).collect();
                met.sort();
                let choices = match day.decisions {
                    0 => "No choices recorded".to_string(),
                    1 => "1 choice".to_string(),
                    n => format!("{n} choices"),
                };
                let reasons = if needs.is_empty() {
                    if day.decisions == 0 {
                        "No decision reasons were recorded.".to_string()
                    } else {
                        "The record gives no motive for those choices.".to_string()
                    }
                } else {
                    format!("Most often for: {}.", needs.join(", "))
                };
                let journeys = match day.legs {
                    0 => "No journeys recorded".to_string(),
                    1 => "1 journey".to_string(),
                    n => format!("{n} journeys"),
                };
                let wages = match day.wages {
                    0 => "No pay arrived".to_string(),
                    1 => "Pay arrived once".to_string(),
                    n => format!("Pay arrived {n} times"),
                };
                let setbacks = match day.wrong {
                    0 => "No recorded setbacks".to_string(),
                    1 => "1 setback".to_string(),
                    n => format!("{n} setbacks"),
                };
                let met = if met.is_empty() {
                    "No meetings recorded".to_string()
                } else {
                    format!("Met {}", met.join(", "))
                };
                out.push_str(&format!(
                    "{choices}. {reasons} {journeys}. {wages}. {setbacks}. {met}.\n\n"
                ));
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

impl Beat {
    /// The stretch as one line: when, what, how often, why and the walk.
    pub fn line(&self) -> String {
        let mut line = format!("{}  {}", hm(self.time), capital(&self.head));
        if self.repeats > 1 {
            line.push_str(&format!(
                " (chose it {} times running, until {})",
                self.repeats,
                hm(self.done)
            ));
        }
        if !self.why.is_empty() {
            line.push_str(&format!(" — {}", self.why));
        }
        line.push('.');
        if self.legs > 0 {
            line.push_str(&format!(
                " Walked {} stretch{}, there by {}.",
                self.legs,
                if self.legs == 1 { "" } else { "es" },
                hm(self.arrived)
            ));
        }
        line
    }

    /// The stretch's sentence without its clock: what and how often.
    pub fn title(&self) -> String {
        let mut t = capital(&self.head);
        if self.repeats > 1 {
            t.push_str(&format!(
                " (chose it {} times running, until {})",
                self.repeats,
                hm(self.done)
            ));
        }
        t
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
        let times = if self.count > 1 {
            format!(" (x{}, last shown)", self.count)
        } else {
            String::new()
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

/// A resident's day as the Preview opens it from their inspector: stretches
/// folded from the same events `--follow` reads, and the longer stories
/// `--stories` tells, linked to the people and events behind them.
#[cfg(test)]
mod resident_life_story {
    use super::*;
    use crate::stories::Stories;

    const DAY: Minute = 1440;

    fn choose(id: u64, time: Minute, act: Act, to: Id, why: Option<Reason>) -> Event {
        Event {
            payload: Payload::Decision(Plan {
                visit: None,
                packed: None,
                act,
                to,
                peer: None,
                score: 0,
                errand: None,
                chore: None,
                why,
            }),
            id,
            time,
            actor: 0,
            room: 0,
            peer: None,
            kind: "choose".into(),
            detail: String::new(),
            parents: vec![],
            links: vec![],
            system: "utility".into(),
            outcome: Outcome::Fine,
        }
    }

    fn failed(id: u64, time: Minute) -> Event {
        Event {
            payload: Payload::Failure,
            id,
            time,
            actor: 0,
            room: 0,
            peer: None,
            kind: "failed".into(),
            detail: "the stove was cold".into(),
            parents: vec![],
            links: vec![],
            system: "activity".into(),
            outcome: Outcome::of("activity", "failed"),
        }
    }

    #[test]
    fn repeated_choices_fold_into_one_stretch_until_something_goes_wrong() {
        let sim = Sim::new(42, VILLAGE);
        let mut f = Follow::of(0);
        for (k, t) in [480, 500, 520].into_iter().enumerate() {
            f.observe(&sim, &choose(k as u64 + 1, t, Act::Eat, 1, None));
        }
        f.observe(&sim, &failed(4, 530));
        // The same choice after a setback starts a new stretch: the setback
        // stays visible instead of being folded away.
        f.observe(&sim, &choose(5, 540, Act::Eat, 1, None));
        let days = f.account(&sim);
        assert_eq!(days.len(), 1);
        let beats = &days[0].beats;
        assert_eq!(beats.len(), 2, "{beats:?}");
        assert_eq!(beats[0].repeats, 3);
        assert_eq!(beats[0].event, Some(1), "linked to the first choice");
        assert_eq!(beats[0].place, Some(1));
        assert!(
            beats[0]
                .title()
                .contains("chose it 3 times running, until 08:50")
        );
        assert!(beats[0].troubled());
        assert_eq!(beats[0].notes[0].event, 4);
        assert!(beats[0].notes[0].line().starts_with("! It went wrong"));
        assert_eq!(beats[1].repeats, 1);
        assert_eq!(days[0].decisions, 4);
        assert_eq!(days[0].wrong, 1);
        // The CLI prints the same stretches.
        let text = f.render(&sim);
        assert!(text.contains(&beats[0].line()), "{text}");
    }

    #[test]
    fn day_boundaries_split_stretches_and_tallies() {
        let sim = Sim::new(42, VILLAGE);
        let mut f = Follow::of(0);
        f.observe(&sim, &choose(1, DAY - 10, Act::Sleep, 1, None));
        f.observe(&sim, &choose(2, DAY + 10, Act::Sleep, 1, None));
        f.observe(&sim, &choose(3, 2 * DAY + 400, Act::Eat, 1, None));
        let days = f.account(&sim);
        let index: Vec<u64> = days.iter().map(|d| d.index).collect();
        assert_eq!(
            index,
            [0, 1, 2],
            "the same choice does not run past midnight"
        );
        for d in &days {
            assert!(d.beats.iter().all(|b| b.time / DAY == d.index));
            assert_eq!(d.decisions, 1);
        }
        let first_day = f.render(&sim);
        assert!(first_day.contains("## Day 1\n"));
        assert!(!first_day.contains("## Day 0\n"));
        f.forget_before(1);
        let index: Vec<u64> = f.account(&sim).iter().map(|d| d.index).collect();
        assert_eq!(index, [1, 2]);
        assert!(f.render(&sim).contains("## Day 2\n"));
        assert!(!f.render(&sim).contains("## Day 0\n"));
    }

    #[test]
    fn recorded_reasons_are_told_and_absent_reasons_are_not_invented() {
        let sim = Sim::new(42, VILLAGE);
        let mut f = Follow::of(0);
        let why = Reason {
            provider: "the kitchen".into(),
            need: Need::Food,
            urgency: 80,
            factors: vec![("an old friend there".into(), 12), ("rain".into(), -15)],
            interrupted: Some(Need::Purpose),
            ..Default::default()
        };
        f.observe(&sim, &choose(1, 600, Act::Eat, 1, Some(why)));
        f.observe(&sim, &choose(2, 700, Act::Rest, 1, None));
        let days = f.account(&sim);
        let [told, bare] = &days[0].beats[..] else {
            panic!("two stretches")
        };
        for part in [
            "badly hungry (80%)",
            "offered by the kitchen",
            "an old friend there counted for it (+12)",
            "rain counted against (-15)",
            "dropped purpose for this",
        ] {
            assert!(told.why.contains(part), "{part}: {}", told.why);
        }
        assert!(bare.why.is_empty(), "no reason recorded, none told");
        assert!(!bare.line().contains(" — "), "{}", bare.line());
        assert_eq!(days[0].needs, [("food".to_string(), 1)]);
    }

    #[test]
    fn linked_story_outcomes_name_everyone_and_cite_their_events() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.state().data;
        let mut s = Stories::default();
        let social = |s: &mut Stories, id: u64, time: Minute, kind: &str, payload: Payload| {
            s.observe(
                &sim,
                &Event {
                    outcome: Outcome::of("social", kind),
                    payload,
                    id,
                    time,
                    actor: 0,
                    room: 3,
                    peer: Some(1),
                    kind: kind.into(),
                    detail: String::new(),
                    parents: vec![],
                    links: vec![],
                    system: "social".into(),
                },
            );
        };
        let standing = |shift| Payload::Standing {
            teller: 0,
            hearer: 0,
            about: 1,
            shift,
        };
        let quarrel = Payload::Quarrel {
            over: Over::Words,
            blame: [1, 0],
            trust: 6,
        };
        social(&mut s, 11, 2 * DAY + 600, "quarrel", quarrel);
        social(&mut s, 12, 3 * DAY + 600, "feud", standing(-20));
        social(&mut s, 13, 4 * DAY + 600, "mend", standing(8));
        let told = s.told(&sim, None, usize::MAX);
        let feud = told
            .iter()
            .find(|t| t.category == "Feuds")
            .expect("the feud is told");
        assert_eq!(feud.cited, [11, 12, 13]);
        assert_eq!(feud.people, [0, 1]);
        assert_eq!(feud.rooms, [3]);
        assert_eq!(feud.day, 4);
        assert!(feud.involves(0) && feud.involves(1) && !feud.involves(2));
        let (a, b) = (&d.people[0].name, &d.people[1].name);
        assert!(
            feud.story
                .contains(&format!("{a} let the grudge against {b} go")),
            "the outcome is told: {}",
            feud.story
        );
        assert_eq!(s.render(&sim, None, usize::MAX).trim(), feud.line());
        // The person view reads every story, not only the week's best.
        let every = s.told(&sim, Some(""), usize::MAX);
        assert!(every.iter().any(|t| t == feud));
    }

    #[test]
    fn residents_with_little_history_get_an_honest_short_account() {
        let fresh = Sim::new(42, VILLAGE);
        let lives = Lives::new(&fresh);
        assert!(lives.account(&fresh, 0).is_empty());
        assert_eq!(lives.missed, 0);
        // A real run read as the Preview reads it, an hour at a time, against
        // the CLI's own follow fed every event.
        let mut sim = Sim::new(42, VILLAGE);
        let mut lives = Lives::new(&sim);
        let who = 3;
        let mut cli = Follow::of(who);
        let mut seen = 0;
        while sim.state().clock.now < DAY + 600 {
            sim.advance(sim.state().clock.now + 60);
            let fresh = (sim.state().stats.events - seen) as usize;
            for e in sim.state().events.iter().rev().take(fresh).rev() {
                cli.observe(&sim, e);
            }
            seen = sim.state().stats.events;
            lives.absorb(&sim);
        }
        assert_eq!(lives.missed, 0);
        assert!(lives.began.is_some_and(|t| t < 60), "read from the start");
        let mine = lives.account(&sim, who);
        assert_eq!(
            mine,
            cli.account(&sim),
            "the Preview tells what --follow tells"
        );
        assert_eq!(
            mine.iter().map(|d| d.index).collect::<Vec<_>>(),
            [0, 1],
            "both days so far"
        );
        assert!(mine.iter().all(|d| !d.beats.is_empty()));
        // Nobody past the roster has an account.
        assert!(lives.account(&sim, usize::MAX).is_empty());
    }
}
