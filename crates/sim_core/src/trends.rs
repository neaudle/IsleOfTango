//! An island fashion that passes from person to person, and fades.
//!
//! The first one is the sailcloth neckerchief: a strip cut from the
//! sailcloth the Pavilion works with and knotted at the throat. Someone at
//! work in the Pavilion with cloth in the island's store cuts the first one.
//! From then on it travels only by being seen: when two residents talk, one
//! wearing a neckerchief and one not, the other has seen it. A sociable
//! resident may want one after a single sighting; a reserved one needs to
//! have seen it on two or three different people first. Then their own taste,
//! what they make of the wearer and how common it already is at home decide
//! whether they want one or pass on it, and they say why.
//!
//! Wanting one is not having one. The strip comes out of the same sailcloth
//! store at the Pavilion, so a resident cuts theirs only when their own day
//! brings them within a short walk of it while the cloth lasts. People from
//! other settlements wear one only if they come to the Bay, so a settlement
//! with nobody crossing to it keeps none, and a resident who works at the Bay
//! carries it home where neighbours see it.
//!
//! A neckerchief is kept on while its wearer keeps meeting others who wear
//! one; after some days without that it is folded away at home. The plain
//! oatmeal of undyed sailcloth keeps it on longer for those whose colour that
//! is, and a reserved wearer folds theirs away once half their settlement has
//! one.
//!
//! What must stay true:
//! - Nothing picks adopters. The first is whoever is at work at the cloth's
//!   workplace; everyone else sees it on a named wearer in an accepted talk.
//!   Someone who never talked with a wearer never wants one.
//! - Every neckerchief is a real object, owned and worn, cut from the
//!   island's sailcloth store, which is counted in kilograms: one kilogram
//!   gives `STRIPS` strips. An empty store cuts none.
//! - A resident is never asked again for days after passing on it or folding
//!   it away, so one encounter cannot flip a person back and forth.
//! - The record is saved, so who it came from and why it was folded away can
//!   be told after the event log has moved on.
use super::*;

/// The walk to the cloth store to cut a strip.
pub const CUT: &str = "cut a sailcloth neckerchief";
/// The item a strip becomes.
pub const NECKERCHIEF: &str = "sailcloth-neckerchief";
/// The trend's own key in the record, so a second kind can share it.
pub const NECKERCHIEF_TREND: &str = "neckerchief";
/// The store it is cut from.
const CLOTH: &str = "sailcloth";
/// Undyed sailcloth's colour, as residents name favourite colours.
const COLOUR: &str = "oatmeal";
/// Strips one kilogram of stored sailcloth gives.
const STRIPS: u8 = 6;
/// How long a want lasts before it is let go.
const WANT_FOR: Minute = 5 * 1440;
/// After passing on it or folding it away, not reconsidered for this long.
const SETTLE_GAP: Minute = 6 * 1440;
/// The longest walk a resident takes out of their way to the cloth.
const REACH: Minute = 25;
/// Base days a neckerchief stays on without meeting another wearer.
const HOLD_DAYS: Minute = 4;
/// Records the island keeps.
const KEPT: usize = 240;
/// How often wearers are checked for folding theirs away.
const CHECK_EVERY: Minute = 60;

/// Where one resident stands with a trend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Uptake {
    /// Has seen it on someone, not yet enough to decide.
    Noticed,
    /// Wants one and has not cut it yet.
    Wants,
    /// Wearing one: the event that says when and the object itself.
    Wearing { event: u64, serial: u32 },
    /// Decided it is not for them; `end_note` says why.
    Passed { event: u64 },
    /// Wanted one but never got near the cloth, or found none left.
    LetGo,
    /// Wore one and folded it away; `end_note` says why.
    Folded { worn: u64, event: u64 },
}

/// One resident's history with one trend.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Take {
    pub trend: String,
    pub who: Id,
    /// The wearer they first saw it on; `None` for the one who started it.
    pub from: Option<Id>,
    /// The talk where they first saw it, or the first cut itself.
    pub seen: u64,
    /// The room where they first saw it.
    pub place: Id,
    pub at: Minute,
    /// Different wearers they have seen it on, first first.
    #[serde(default)]
    pub seen_on: Vec<Id>,
    pub stage: Uptake,
    /// The last time they met someone else wearing one.
    #[serde(default)]
    pub kept_up: Minute,
    /// How it reached them, as the island told it then.
    #[serde(default)]
    pub note: String,
    /// Why they passed, let it go or folded it away.
    #[serde(default)]
    pub end_note: String,
}

impl Take {
    pub fn wearing(&self) -> bool {
        matches!(self.stage, Uptake::Wearing { .. })
    }
    /// The event of the cut, once they have worn one.
    pub fn cut(&self) -> Option<u64> {
        match self.stage {
            Uptake::Wearing { event, .. } => Some(event),
            Uptake::Folded { worn, .. } => Some(worn),
            _ => None,
        }
    }
    fn open(&self) -> bool {
        matches!(
            self.stage,
            Uptake::Noticed | Uptake::Wants | Uptake::Wearing { .. }
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trends {
    pub takes: Vec<Take>,
    /// Strips left from the kilogram of sailcloth already cut into.
    pub strips: u8,
    /// When wearers were last checked.
    pub checked: Minute,
}

/// The walk to the cloth a resident could take now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CutOption {
    pub to: Id,
    pub score: i32,
    pub walk: Minute,
}

/// How a settlement stands with a trend right now: for the island view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    pub wearing: usize,
    pub folded: usize,
    pub passed: usize,
    pub adults: usize,
}

impl Sim {
    /// Every trend record kept, oldest first.
    pub fn trend_takes(&self) -> &[Take] {
        &self.s.trends.takes
    }

    /// A resident's latest record with a trend.
    pub fn trend_take(&self, i: Id, trend: &str) -> Option<&Take> {
        self.s
            .trends
            .takes
            .iter()
            .rev()
            .find(|t| t.who == i && t.trend == trend)
    }

    fn take_index(&self, i: Id, trend: &str) -> Option<usize> {
        self.s
            .trends
            .takes
            .iter()
            .rposition(|t| t.who == i && t.trend == trend)
    }

    /// The neckerchief a resident is wearing now, if any.
    pub fn neckerchief_worn(&self, i: Id) -> Option<u32> {
        let item = self.s.data.item_id(NECKERCHIEF)?;
        self.things
            .at(Place::Worn(i))
            .find(|&serial| self.thing_item(serial) == Some(item))
    }

    /// How each settlement stands with a trend, by home settlement. Only
    /// residents with a record count as wearing, folded or passed.
    pub fn trend_reach(&self, trend: &str) -> Vec<Reach> {
        let d = &self.s.data;
        let mut out = vec![Reach::default(); d.settlements.len()];
        for p in d.active_residents() {
            if p.machine.is_none() && !p.tourist && p.age >= 12 {
                out[d.district(p.home)].adults += 1;
            }
        }
        let mut last: BTreeMap<Id, &Take> = BTreeMap::new();
        for t in self.s.trends.takes.iter().filter(|t| t.trend == trend) {
            last.insert(t.who, t);
        }
        for (who, t) in last {
            if self.active_resident(who).is_none() {
                continue;
            }
            let r = &mut out[d.district(d.people[who].home)];
            match t.stage {
                Uptake::Wearing { .. } => r.wearing += 1,
                Uptake::Folded { .. } => r.folded += 1,
                Uptake::Passed { .. } => r.passed += 1,
                _ => {}
            }
        }
        out
    }

    /// The share of a settlement's grown residents wearing one, in percent.
    fn wearing_share(&self, settlement: Id) -> i32 {
        let r = self.trend_reach(NECKERCHIEF_TREND)[settlement];
        if r.adults == 0 {
            return 0;
        }
        (r.wearing * 100 / r.adults) as i32
    }

    fn cloth(&self) -> Option<(Id, Id)> {
        let d = &self.s.data;
        let r = d.resources.iter().position(|r| r.key == CLOTH)?;
        d.item_id(NECKERCHIEF)?;
        Some((r, d.resources[r].work))
    }

    fn cloth_left(&self) -> bool {
        self.cloth()
            .is_some_and(|(r, _)| self.s.trends.strips > 0 || self.s.resources[r].stored > 0)
    }

    /// Who could take this up at all: a grown, island-living person.
    fn could_wear(&self, i: Id) -> bool {
        self.active_resident(i)
            .is_some_and(|p| p.machine.is_none() && !p.tourist && p.age >= 12)
    }

    /// How many different wearers this resident must see it on before they
    /// make up their mind: sociable people need one, reserved ones three.
    fn sightings_needed(&self, i: Id) -> usize {
        match self.s.data.people[i].social {
            s if s >= 70 => 1,
            s if s >= 40 => 2,
            _ => 3,
        }
    }

    /// A talk was accepted between `i` and `j`: each who is not wearing a
    /// neckerchief has now seen one on the other, if the other wears one,
    /// and a wearer who meets another wearer keeps theirs on.
    pub(super) fn trend_talk(&mut self, i: Id, j: Id, event: u64) {
        if self.cloth().is_none() {
            return;
        }
        let worn = [self.neckerchief_worn(i), self.neckerchief_worn(j)];
        let now = self.s.clock.now;
        for (x, y, theirs, mine) in [(i, j, worn[1], worn[0]), (j, i, worn[0], worn[1])] {
            if theirs.is_none() {
                continue;
            }
            if mine.is_some() {
                if let Some(k) = self.take_index(x, NECKERCHIEF_TREND)
                    && self.s.trends.takes[k].wearing()
                {
                    self.s.trends.takes[k].kept_up = now;
                }
                continue;
            }
            self.notice_trend(x, y, event);
        }
    }

    /// `i` saw the neckerchief `wearer` had on, in the talk `event`.
    fn notice_trend(&mut self, i: Id, wearer: Id, event: u64) {
        if !self.could_wear(i) {
            return;
        }
        let now = self.s.clock.now;
        let here = self.get(i).room;
        let k = match self.take_index(i, NECKERCHIEF_TREND) {
            Some(k) if self.s.trends.takes[k].open() => k,
            Some(k) if now < self.settled_at(k) + SETTLE_GAP => return,
            _ => {
                let kept = &mut self.s.trends.takes;
                kept.push(Take {
                    trend: NECKERCHIEF_TREND.into(),
                    who: i,
                    from: Some(wearer),
                    seen: event,
                    place: here,
                    at: now,
                    seen_on: vec![],
                    stage: Uptake::Noticed,
                    kept_up: now,
                    note: String::new(),
                    end_note: String::new(),
                });
                if kept.len() > KEPT {
                    // Drop the oldest closed record; open ones are still in play.
                    if let Some(old) = kept.iter().position(|t| !t.open()) {
                        kept.remove(old);
                    }
                }
                kept.len() - 1
            }
        };
        let needed = self.sightings_needed(i);
        let t = &mut self.s.trends.takes[k];
        if t.stage != Uptake::Noticed || t.seen_on.contains(&wearer) {
            return;
        }
        t.seen_on.push(wearer);
        if t.seen_on.len() < needed {
            return;
        }
        self.decide_on_trend(k, wearer, event);
    }

    /// When a closed record closed, for the gap before reconsidering.
    fn settled_at(&self, k: usize) -> Minute {
        let t = &self.s.trends.takes[k];
        let event = match t.stage {
            Uptake::Passed { event } | Uptake::Folded { event, .. } => Some(event),
            _ => None,
        };
        event.and_then(|e| self.s.event(e)).map_or(t.at, |e| e.time)
    }

    /// Seen it on enough people: want one, or pass on it and say why.
    fn decide_on_trend(&mut self, k: usize, wearer: Id, event: u64) {
        let now = self.s.clock.now;
        let i = self.s.trends.takes[k].who;
        let d = &self.s.data;
        let p = &d.people[i];
        let home = d.district(p.home);
        let town = d.settlements[home].name.clone();
        let share = self.wearing_share(home);
        let regard = self.regard(i, wearer).clamp(-30, 30);
        let mut score = p.social / 2 + regard + (draw(self.s.seed, i, now + 47) % 40) as i32;
        let mut against: Vec<(i32, String)> = vec![];
        let mut pull: Vec<String> = vec![];
        let wearer_name = d.people[wearer].name.clone();
        if p.favorite_colour == COLOUR {
            score += 30;
            pull.push(format!("undyed sailcloth is the {COLOUR} they love"));
        }
        if !p.favorite_fabric.is_empty() {
            score -= 15;
            against.push((15, format!("they only care to wear {}", p.favorite_fabric)));
        }
        if p.dislikes == "clutter" {
            score -= 20;
            against.push((20, "they can't abide clutter, even at the throat".into()));
        }
        if regard < -5 {
            against.push((-regard, format!("it is {wearer_name}'s fashion")));
        } else if regard >= 10 {
            pull.push(format!("they think well of {wearer_name}"));
        }
        if share >= 50 && p.social < 60 {
            score -= 30;
            against.push((30, format!("half of {town} wears one already")));
        }
        let names: Vec<String> = self.s.trends.takes[k]
            .seen_on
            .iter()
            .map(|&x| self.s.data.people[x].name.clone())
            .collect();
        let saw = match names.as_slice() {
            [one] => format!("on {one}"),
            [rest @ .., last] => format!("on {} and {last}", rest.join(", ")),
            [] => String::new(),
        };
        let name = self.s.data.people[i].name.clone();
        let room = self.s.data.rooms[self.get(i).room].name.clone();
        if score >= 45 {
            let mut note = format!(
                "{name} saw the sailcloth neckerchief {saw}, last at {room}, and wants one of their own"
            );
            if !pull.is_empty() {
                note.push_str(&format!(" ({})", pull.join(" and ")));
            }
            note.push('.');
            self.remember(i, event, note.clone());
            let t = &mut self.s.trends.takes[k];
            t.stage = Uptake::Wants;
            t.at = now;
            t.note = note;
            return;
        }
        against.sort_by_key(|(weight, _)| std::cmp::Reverse(*weight));
        let why = against
            .first()
            .map_or("it never caught their eye".to_string(), |(_, w)| w.clone());
        let detail = format!("{name} saw the sailcloth neckerchief {saw} and passed on it: {why}.");
        let ev = self.log(
            i,
            "trend",
            "passed",
            Some(wearer),
            detail.clone(),
            Payload::Trend {
                who: i,
                from: Some(wearer),
                room: self.get(i).room,
            },
            vec![event],
        );
        self.remember(i, ev, detail.clone());
        let t = &mut self.s.trends.takes[k];
        t.stage = Uptake::Passed { event: ev };
        t.end_note = detail;
    }

    /// The walk to the cloth store this resident could take now.
    pub(crate) fn cut_option(&self, i: Id, hour: u64, bedtime: bool) -> Option<CutOption> {
        let (_, room) = self.cloth()?;
        let t = self.trend_take(i, NECKERCHIEF_TREND)?;
        if t.stage != Uptake::Wants
            || bedtime
            || !(8..20).contains(&hour)
            || self.on_shift(i)
            || !self.cloth_left()
        {
            return None;
        }
        let a = self.get(i);
        if a.hunger >= 300 || a.fatigue >= 750 {
            return None;
        }
        let walk = if a.room == room {
            0
        } else {
            self.walk_estimate(i, a.room, room)?
        };
        if walk > REACH {
            return None;
        }
        let p = &self.s.data.people[i];
        let taste = if p.favorite_colour == COLOUR { 15 } else { 0 };
        Some(CutOption {
            to: room,
            score: 55 + p.social / 4 + taste,
            walk,
        })
    }

    /// Arriving on the walk to the cloth. Returns whether the plan was one.
    pub(super) fn finish_trend(&mut self, i: Id, plan: &Plan) -> bool {
        if plan.why.as_ref().map(|why| why.provider.as_str()) != Some(CUT) {
            return false;
        }
        let here = self.get(i).room;
        let k = self.take_index(i, NECKERCHIEF_TREND).filter(|&k| {
            self.s.trends.takes[k].stage == Uptake::Wants
                && self.cloth().is_some_and(|(_, room)| room == here)
        });
        match k {
            Some(k) if self.cloth_left() => {
                let from = self.s.trends.takes[k].from;
                self.cut_neckerchief(i, from, Some(k));
                self.start(i, Personal, here, 10);
            }
            _ => self.start(i, Wait, here, 5),
        }
        true
    }

    /// Cut a strip from the store and put it on. `from` is the wearer it was
    /// first seen on; `None` starts the trend.
    fn cut_neckerchief(&mut self, i: Id, from: Option<Id>, k: Option<usize>) {
        let Some((r, _)) = self.cloth() else { return };
        let Some(item) = self.s.data.item_id(NECKERCHIEF) else {
            return;
        };
        if self.s.trends.strips == 0 {
            if self.s.resources[r].stored == 0 {
                return;
            }
            self.s.resources[r].stored -= 1;
            self.s.trends.strips = STRIPS;
        }
        self.s.trends.strips -= 1;
        let now = self.s.clock.now;
        let here = self.get(i).room;
        let d = &self.s.data;
        let name = &d.people[i].name;
        let room = &d.rooms[here].name;
        let detail = match from {
            None => format!(
                "{name} cut a strip from the sailcloth at {room} and knotted it at the throat."
            ),
            Some(w) => format!(
                "{name} cut a strip of sailcloth at {room} and knotted it at the throat, after seeing one on {}.",
                d.people[w].name
            ),
        };
        let serial = self.spawn_object(item, Owner::Person(i), Place::Worn(i));
        let parents = k
            .map(|k| vec![self.s.trends.takes[k].seen])
            .unwrap_or_default();
        let event = self.log(
            i,
            "trend",
            if from.is_none() { "started" } else { "took up" },
            from,
            detail.clone(),
            Payload::Trend {
                who: i,
                from,
                room: here,
            },
            parents,
        );
        self.log_object_made(i, serial, detail.clone());
        self.remember(i, event, detail.clone());
        let stage = Uptake::Wearing { event, serial };
        match k {
            Some(k) => {
                let t = &mut self.s.trends.takes[k];
                t.stage = stage;
                t.kept_up = now;
                if t.note.is_empty() {
                    t.note = detail;
                } else {
                    t.note = format!("{} {detail}", t.note);
                }
            }
            None => self.s.trends.takes.push(Take {
                trend: NECKERCHIEF_TREND.into(),
                who: i,
                from: None,
                seen: event,
                place: here,
                at: now,
                seen_on: vec![],
                stage,
                kept_up: now,
                note: detail,
                end_note: String::new(),
            }),
        }
    }

    /// How many days without meeting another wearer this one keeps it on.
    fn hold_days(&self, t: &Take) -> Minute {
        let p = &self.s.data.people[t.who];
        let mut days = HOLD_DAYS + (p.social.max(0) / 30) as Minute;
        if p.favorite_colour == COLOUR {
            days += 8;
        }
        if t.from.is_none() {
            days += 4;
        }
        days
    }

    /// Hourly: start the trend when nobody has, let a want go that never
    /// reached the cloth, and fold away a neckerchief nobody keeps up.
    pub(super) fn update_trends(&mut self) {
        let now = self.s.clock.now;
        if now < self.s.trends.checked + CHECK_EVERY {
            return;
        }
        self.s.trends.checked = now;
        let Some((_, workroom)) = self.cloth() else {
            return;
        };
        if self.s.trends.takes.is_empty() && self.cloth_left() {
            // The first strip: someone at work where the cloth is worked.
            let first = self.present[workroom]
                .iter()
                .copied()
                .filter(|&x| self.could_wear(x) && self.get(x).act == Work)
                .max_by_key(|&x| (self.s.data.people[x].social, std::cmp::Reverse(x)));
            if let Some(x) = first {
                self.cut_neckerchief(x, None, None);
            }
            return;
        }
        for k in 0..self.s.trends.takes.len() {
            let t = self.s.trends.takes[k].clone();
            match t.stage {
                Uptake::Wants if now >= t.at + WANT_FOR => {
                    let name = &self.s.data.people[t.who].name;
                    let why = if self.cloth_left() {
                        format!(
                            "{name} wanted a sailcloth neckerchief but never got near the Pavilion's cloth to cut one."
                        )
                    } else {
                        format!(
                            "{name} wanted a sailcloth neckerchief, but the island's sailcloth had run out."
                        )
                    };
                    let rec = &mut self.s.trends.takes[k];
                    rec.stage = Uptake::LetGo;
                    rec.end_note = why;
                }
                Uptake::Noticed if now >= t.at + 3 * WANT_FOR => {
                    // Seen once, too long ago to count towards anything.
                    self.s.trends.takes[k].stage = Uptake::LetGo;
                }
                Uptake::Wearing { event, serial } => {
                    self.check_wearer(k, &t, event, serial);
                }
                _ => {}
            }
        }
    }

    fn check_wearer(&mut self, k: usize, t: &Take, worn: u64, serial: u32) {
        let now = self.s.clock.now;
        let i = t.who;
        let gone = self.active_resident(i).is_none()
            || self.thing(serial).is_none_or(|x| x.place != Place::Worn(i));
        if gone {
            let rec = &mut self.s.trends.takes[k];
            rec.stage = Uptake::Folded { worn, event: worn };
            return;
        }
        let d = &self.s.data;
        let p = &d.people[i];
        let home_town = d.district(p.home);
        let town = d.settlements[home_town].name.clone();
        let hold = self.hold_days(t);
        let why = if p.social < 40 && t.from.is_some() && self.wearing_share(home_town) >= 50 {
            Some(format!("now half of {town} wears one"))
        } else if now >= t.kept_up + hold * 1440 {
            Some(format!(
                "they had gone {hold} days without talking with another wearer"
            ))
        } else {
            None
        };
        let Some(why) = why else { return };
        // Folded away at home when they are there; otherwise next hour.
        let home = p.home;
        if self.get(i).room != home {
            return;
        }
        let name = p.name.clone();
        let detail = format!("{name} folded their sailcloth neckerchief away at home: {why}.");
        let from = self.get(i).room;
        self.set_place(serial, Place::Room(home));
        let event = self.log(
            i,
            "trend",
            "folded",
            t.from,
            detail.clone(),
            Payload::Trend {
                who: i,
                from: t.from,
                room: from,
            },
            vec![worn],
        );
        self.remember(i, event, detail.clone());
        let rec = &mut self.s.trends.takes[k];
        rec.stage = Uptake::Folded { worn, event };
        rec.end_note = detail;
    }
}

#[cfg(test)]
mod tests;
