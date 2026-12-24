//! Craft: what a resident is good at, what they believe they can do, and what
//! they do for its own sake.
//!
//! Three layers the source games keep apart, kept apart here too.
//!
//! *A skill* is stored as minutes of practice, not as a score. It grows while
//! the work is being done, slower the better the resident already is, and it
//! settles overnight. Nothing spends it, so nothing can drain it.
//!
//! *Self-efficacy* is a belief about the same skill. It grows from doing the
//! thing, from watching somebody nearby do it, and from arriving in good
//! heart; it fades while the resident avoids the thing. It colours what the
//! resident chooses and how the effort leaves them feeling, and it is spent by
//! nothing.
//!
//! *Leisure* is the only unscheduled time of a day. What a resident spends it
//! on comes from content (`content/craft/`), as does the venue it needs, so
//! the island keeps no hobby table of its own. A pastime names the skill family
//! it feeds, the kind of room it wants, and what it leaves in the body.
//!
//! Sources: RimWorld (skills learned by doing the work, learning slowing with
//! mastery, decay on long disuse, passions weighting a pastime); The Sims
//! (leisure plays at a venue, a hobby grows by doing it); Dwarf Fortress
//! (occupations emerge from the labours actually done). All three treat the
//! body as the thing that is tired, which is what `content/bodies/` is for.

use super::*;

/// Skill families the island recognises, and the width of every skill row.
/// Content names the family of each trade and each leisure activity.
pub const SKILLS: usize = 6;
/// Minutes of practice behind the first level of a skill.
pub const PRACTICE_CAP: u64 = 40_000;
/// Practice a free minute is worth, before mastery slows the learning down.
pub const SPEND_PER_MINUTE: u64 = 22;
/// How far a resident believes in their own skill, in hundredths.
pub const EFFICACY_MAX: u64 = 1000;
/// The levels a skill is reported in, the way the source games count them.
pub const LEVELS: u64 = 10;
/// On a free day the resident's own pastime is open from ten, after
/// breakfast, until four, when supper and the evening take over.
pub const FREE_PASTIME_FROM: u64 = 10 * 60;
pub const FREE_PASTIME_UNTIL: u64 = 16 * 60;
/// The most of a free day's daytime a pastime takes before the rest of the
/// day goes back to meals, chores and company.
pub const FREE_PASTIME_MINUTES: u32 = 150;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Domain {
    Sea,
    Land,
    Craft,
    Care,
    Mind,
    Social,
}

impl Domain {
    pub const ALL: [Domain; SKILLS] = [
        Domain::Sea,
        Domain::Land,
        Domain::Craft,
        Domain::Care,
        Domain::Mind,
        Domain::Social,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Domain::Sea => "sea",
            Domain::Land => "land",
            Domain::Craft => "craft",
            Domain::Care => "care",
            Domain::Mind => "mind",
            Domain::Social => "social",
        }
    }
    pub fn parse(key: &str) -> Option<Domain> {
        Some(match key {
            "sea" => Domain::Sea,
            "land" => Domain::Land,
            "craft" => Domain::Craft,
            "care" => Domain::Care,
            "mind" => Domain::Mind,
            "social" => Domain::Social,
            _ => return None,
        })
    }
    pub fn index(self) -> usize {
        Domain::ALL
            .iter()
            .position(|&d| d == self)
            .expect("every domain is listed")
    }
}

/// Whole-island craft history: the minutes of practice behind each skill
/// family, and the minutes spent away from it.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct SkillLedger {
    pub gained: [u64; SKILLS],
    pub spent: [u64; SKILLS],
}

/// The leisure activities the island offers, and the trades of its people, are
/// both content's business: `content/craft/` names the skill family each
/// trade builds, so the island keeps no trade table of its own.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkillFamily {
    pub key: String,
    pub skills: Vec<String>,
}

/// A task only trained hands can do, from `content/craft/`. Recipes name
/// the specialty their maker must hold. A resident who lacks it learns it only
/// by working beside a holder, for `teach_minutes` of shared work.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Specialty {
    pub key: String,
    pub name: String,
    pub teach_minutes: u32,
}

/// A leisure activity from `content/craft/`. Its venue is a kind of room in
/// the settlement content, so the island decides where its people take
/// pleasure.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hobby {
    pub key: String,
    pub name: String,
    pub domain: String,
    pub venue: String,
    pub indoor: bool,
    pub rest: u32,
    pub social: u32,
    pub mood: i32,
    #[serde(default)]
    pub room: Option<String>,
    #[serde(skip, default)]
    pub domain_index: usize,
    /// The venue room in each settlement, resolved from `venue`.
    #[serde(skip, default)]
    pub venue_room: Vec<Id>,
}

impl Content {
    /// The skill family of a trade named in `content/people/`.
    pub fn domain_of(&self, skill: &str) -> Option<Domain> {
        self.skill_domains
            .get(skill)
            .and_then(|key| Domain::parse(key))
    }
    /// The leisure activity a resident's `likes` line names, if the island
    /// offers one. A liking with no entry is a plain liking: no venue, no
    /// craft, and no reason to leave the house.
    pub fn leisure(&self, likes: &str) -> Option<Id> {
        self.hobbies.get(likes).copied()
    }
    /// A specialty by its content key.
    pub fn specialty_id(&self, key: &str) -> Option<Id> {
        self.specialties.iter().position(|s| s.key == key)
    }
    pub fn hobby(&self, id: Id) -> &Hobby {
        &self.hobby_list[id]
    }
    /// What a workplace is a place for.
    pub fn work_domain(&self, room: Id) -> Option<Domain> {
        self.rooms[room].domain.as_deref().and_then(Domain::parse)
    }
}

impl Sim {
    pub(crate) fn free_day(&self) -> bool {
        self.s.clock.now / 1440 % 7 >= 5
    }

    pub(crate) fn on_shift(&self, i: Id) -> bool {
        let p = &self.s.data.people[i];
        if p.born_at.is_some() || p.is_tourist() || self.free_day() {
            return false;
        }
        let (open, minutes) = self.workday(i);
        let minute = self.s.clock.now % 1440;
        (minute + 1440 - open % 1440) % 1440 < minutes
    }

    /// The working hours the resident is written into today: when the shift
    /// begins and how much of the day it keeps them. Content names the shifts
    /// in `content/craft/`. The third entry describes free days.
    pub fn workday(&self, i: Id) -> (u64, u64) {
        self.s.data.work_schedule(i, self.free_day())
    }
}

impl Content {
    pub fn work_schedule(&self, i: Id, off: bool) -> (u64, u64) {
        let data = self;
        if data.people[i].born_at.is_some() {
            return (0, 0);
        }
        let hours = data.people[i].hours;
        let shift = if hours == [0; 3] {
            let key = if off { "off" } else { "day" };
            data.hours.iter().find(|s| s.key == key)
        } else {
            let index = if off {
                hours[2]
            } else {
                hours[0].min(hours[1])
            };
            data.hours.get(index)
        };
        shift.map(|s| (s.open, s.minutes)).unwrap_or((480, 480))
    }
}

impl Sim {
    /// The level a resident's skill has settled at, from one to ten.
    pub fn skill_level(&self, i: Id, domain: Domain) -> u32 {
        let points = self.get(i).practice[domain.index()] as u64 * SPEND_PER_MINUTE;
        (LEVELS + points / PRACTICE_CAP).min(LEVELS * 10) as u32
    }
    /// What the resident believes they can pull off with it, in hundredths.
    pub fn self_efficacy(&self, i: Id, domain: Domain) -> u32 {
        self.get(i).efficacy[domain.index()] as u32
    }
    /// Minutes of practice the resident has put into the family.
    pub fn practice_minutes(&self, i: Id, domain: Domain) -> u32 {
        self.get(i).practice[domain.index()] as u32
    }
    /// The leisure activity the resident was written with, if the island has
    /// one to offer them.
    /// The pastime the resident is taking up right now, if the day has reached
    /// the hours it is kept in. A body with nowhere in particular to go is not
    /// at its pastime: the island's own leisure hours are the island's, and a
    /// morning spent mending a net at home belongs to the net, not to the
    /// drumming the resident takes up in the evening.
    pub fn leisure_of(&self, i: Id) -> Option<Id> {
        self.leisure_offer(i).map(|(hobby, ..)| hobby)
    }
    /// Whether the resident holds the specialty.
    pub fn has_specialty(&self, i: Id, specialty: Id) -> bool {
        self.get(i).known.contains(&specialty)
    }
    /// Names of the specialties the resident holds.
    pub fn specialty_names(&self, i: Id) -> Vec<&str> {
        self.get(i)
            .known
            .iter()
            .map(|&s| self.s.data.specialties[s].name.as_str())
            .collect()
    }
    /// Whether the resident may make this recipe.
    pub(crate) fn may_make(&self, i: Id, recipe: &Recipe) -> bool {
        recipe.specialty_id.is_none_or(|s| self.has_specialty(i, s))
    }
    pub(super) fn apprentice_peer(
        &self,
        i: Id,
        room: Id,
        eligible: impl Fn(Id) -> bool,
    ) -> Option<Id> {
        self.present[room]
            .iter()
            .copied()
            .find(|&peer| peer != i && eligible(peer))
    }

    /// Working in a room beside a holder teaches the specialties its recipes
    /// need, slowly: only minutes worked with a holder present count, and the
    /// holder loses nothing by it.
    pub(crate) fn apprentice(&mut self, i: Id, room: Id, minutes: u64) {
        if self.s.data.people[i].machine.is_some() {
            return;
        }
        let mut wanted: Vec<Id> = self
            .s
            .data
            .recipes
            .iter()
            .filter(|r| r.work_room == room)
            .filter_map(|r| r.specialty_id)
            .filter(|&s| !self.has_specialty(i, s) && !self.is_tool_training(s, room))
            .collect();
        wanted.sort();
        wanted.dedup();
        for s in wanted {
            let requested = self.get(i).request.filter(|ask| ask.specialty == s);
            let teacher = self.apprentice_peer(i, room, |p| {
                requested.is_none_or(|ask| ask.teacher == p) && self.has_specialty(p, s)
            });
            let Some(teacher) = teacher else { continue };
            self.credit_lesson(i, teacher, s, minutes, vec![]);
        }
    }

    pub(super) fn credit_lesson(
        &mut self,
        i: Id,
        teacher: Id,
        s: Id,
        minutes: Minute,
        parents: Vec<u64>,
    ) {
        let need = self.s.data.specialties[s].teach_minutes;
        let learned = {
            let a = self.edit(i);
            let got = a.lessons.entry(s).or_default();
            *got = got.saturating_add(minutes as u32);
            *got >= need
        };
        if learned {
            {
                let a = self.edit(i);
                a.lessons.remove(&s);
                a.known.push(s);
                a.known.sort();
                if a.request.is_some_and(|ask| ask.specialty == s) {
                    a.request = None;
                }
            }
            let note = format!(
                "Learned {} from {}",
                self.s.data.specialties[s].name, self.s.data.people[teacher].name
            );
            let lesson = self.log(
                i,
                "skills",
                "learned",
                Some(teacher),
                note,
                Payload::Learned { specialty: s },
                parents,
            );
            self.ask_for_more(i, teacher, s, lesson);
        }
    }
    /// The minute a craft lands, the hands that taught it are asked to show one
    /// more: the first craft they hold that these hands do not, named by the
    /// content that names it. One ask at a time, no ask of hands that have one
    /// standing already, and no craft invented for the asking - the island's
    /// recipes and its people's `known` list are the whole menu.
    pub(crate) fn ask_for_more(&mut self, pupil: Id, teacher: Id, gained: Id, lesson: u64) {
        if self.get(pupil).request.is_some() {
            return;
        }
        // The hands asked are the ones that just taught, and the craft asked for
        // is one of theirs the learner has not been shown yet. `known` is sorted
        // and deduped where it is written, so the ask is one and the same craft
        // every time, not the one a draw happens to land on.
        let asked = {
            let known = self.get(teacher).known.clone();
            known
                .into_iter()
                .find(|&k| k != gained && !self.has_specialty(pupil, k))
        };
        let Some(craft) = asked else { return };
        let detail = format!(
            "Asked {} to show them {} next",
            self.s.data.people[teacher].name, self.s.data.specialties[craft].name
        );
        let id = self.log(
            pupil,
            "skills",
            "asked",
            Some(teacher),
            detail.clone(),
            Payload::AskedSpecialty { specialty: craft },
            vec![lesson],
        );
        let now = self.s.clock.now;
        self.edit(pupil).request = Some(Request {
            teacher,
            specialty: craft,
            lesson,
            asked: now,
        });
        self.s.stats.asks += 1;
        self.remember(pupil, id, format!("asked to be shown: {detail}"));
    }
    /// Whether the resident's standing ask is being answered right now: the
    /// hands they asked are in this room, and they hold the very craft that was
    /// asked to be shown. A shift spent with them is a shift being shown it.
    pub(crate) fn taught_by_ask(&self, i: Id, room: Id) -> bool {
        let Some(ask) = self.get(i).request else {
            return false;
        };
        self.present[room]
            .iter()
            .copied()
            .any(|p| p == ask.teacher && self.has_specialty(p, ask.specialty))
    }
    /// The skill family the resident's trade builds.
    pub fn work_domain(&self, i: Id) -> Option<Domain> {
        self.s.data.domain_of(&self.s.data.people[i].skill)
    }
    /// The trade line of a resident, as the report shows it.
    pub fn trade_name(&self, i: Id) -> Option<&str> {
        self.work_domain(i).map(|d| d.name())
    }
    /// The leisure activity a resident was written with, by name.
    pub fn leisure_name(&self, i: Id) -> Option<&str> {
        Some(&self.s.data.hobby(self.get(i).hobby?).name)
    }
    /// How the resident stands at the moment, centred on nothing: a hundredth
    /// of feeling at a time, above and below the plain.
    fn mood_of(&self, i: Id) -> i64 {
        self.get(i).mood as i64 - 500
    }
    /// The minute of the day from which its hours are the resident's own. The
    /// shift the day asks for comes first, and so do the walk home and the
    /// meal: a body takes a pastime up when the island's own working day is
    /// done at five, and keeps the supper hour and the lamp out of it. A shift
    /// that runs into the evening leaves no pastime at all, because the lamp
    /// goes out at eleven and a body that is tired goes to bed. An Icon is on
    /// the island's hours all day, so it keeps the hours the island gives it.
    pub fn leisure_hour(&self, i: Id) -> Option<u64> {
        if self.s.data.people[i].machine.is_some() {
            return None;
        }
        let (open, shift) = self.workday(i);
        (open + shift + 120 < 1380).then_some((open + shift + 120).clamp(1020, 1260))
    }
    /// Whether this minute falls in the daytime a free day leaves the
    /// resident for their own pastime, and they have not yet spent it.
    /// Chores and errands already take a free day from nine; before this the
    /// pastime still waited for five o'clock, so a day off went to idle hours
    /// "of their own" at the hall or the café. Meals still win when due
    /// (`Leisure` caps the appeal) and sleep is untouched.
    pub(crate) fn free_daytime(&self, i: Id, minute: u64) -> bool {
        let (day, spent) = self.get(i).pastime_today;
        self.free_day()
            && (FREE_PASTIME_FROM..FREE_PASTIME_UNTIL).contains(&minute)
            && (day != self.s.clock.now / 1440 || spent < FREE_PASTIME_MINUTES)
    }
    /// Whether `room` is where this pastime is meant to be done for this
    /// resident: the settlement's venue for it, or, for a pastime done at
    /// home (knitting, chess, carving at the table), their own home.
    pub(crate) fn pastime_venue(&self, i: Id, hobby: Id, room: Id) -> bool {
        let h = self.s.data.hobby(hobby);
        if h.venue == "home" {
            room == self.s.data.people[i].home
        } else {
            h.venue_room.contains(&room)
        }
    }
    fn household_comic(&self, i: Id, home: Id) -> Option<u32> {
        self.things_at(Place::Room(home))
            .into_iter()
            .find(|&serial| {
                self.item_of(serial)
                    .is_some_and(|item| item.key == "comic-book")
                    && self.thing(serial).is_some_and(|book| {
                        book.owner == Owner::Household(home)
                            && book.loan.is_none()
                            && book.user.is_none()
                    })
                    && !self.spoken_for(serial)
                    && self.can_hold(i, serial)
            })
    }

    /// The household copy currently in use, identified by its object serial.
    pub fn reading_book(&self, i: Id) -> Option<u32> {
        if self
            .get(i)
            .session
            .is_none_or(|h| self.s.data.hobby(h).key != "comics")
        {
            return None;
        }
        self.loans_held(i).into_iter().find(|&serial| {
            self.item_of(serial)
                .is_some_and(|item| item.key == "comic-book")
        })
    }

    pub(super) fn borrow_comic(&mut self, i: Id, home: Id, minutes: u64) -> bool {
        if self.get(i).room != home {
            return false;
        }
        let Some(serial) = self.household_comic(i, home) else {
            return false;
        };
        let from = Place::Room(home);
        if !self.transfer_thing(serial, from, Place::Carried(i), i) {
            return false;
        }
        let now = self.s.clock.now;
        self.set_loan(
            serial,
            Some(Loan {
                to: i,
                since: now,
                due: now + minutes,
                asked: 0,
                trip: None,
            }),
        );
        let title = self.item_of(serial).unwrap().name.clone();
        self.log_object(
            i,
            None,
            "borrow",
            serial,
            from,
            ObjectAct::Lent,
            format!(
                "{} borrowed {title} and sat down to read at home.",
                self.s.data.people[i].name
            ),
        );
        true
    }

    pub(super) fn return_comic(&mut self, i: Id) {
        let Some(serial) = self.reading_book(i) else {
            return;
        };
        let home = self.s.data.people[i].home;
        let from = Place::Carried(i);
        if self.return_thing_to(serial, i, Place::Room(home), i) {
            let title = self.item_of(serial).unwrap().name.clone();
            self.log_object(
                i,
                None,
                "return",
                serial,
                from,
                ObjectAct::Returned,
                format!("{} put {title} back at home.", self.s.data.people[i].name),
            );
        }
    }

    /// What the resident can take up in the time they have: the activity, the
    /// room to be in, the minutes it takes, and why they want it. A pastime at
    /// home needs no venue, no crowd and no weather, which is why it is always
    /// available and rarely enough.
    pub fn leisure_offer(&self, i: Id) -> Option<(Id, Id, u32, i64)> {
        let hobby_id = self.get(i).hobby?;
        // The island owns a working day until the shift is done: a pastime is
        // taken up in the hours the day leaves over, not in the hours the
        // island owns. A free day also leaves part of the late morning and
        // afternoon (`free_daytime`). It never eats the night's sleep: the
        // lamp goes out at eleven.
        let evening = self.leisure_hour(i)?;
        let day = self.s.clock.now % 1440;
        if day < evening && !self.free_daytime(i, day) {
            return None;
        }
        let mut minutes = self
            .free_minutes(i)
            .min(60)
            .min((1380i64.saturating_sub(day as i64) / 2) as u32);
        if day < evening {
            // By day on a free day, only what is left of the morning's worth.
            let (on, spent) = self.get(i).pastime_today;
            let spent = if on == self.s.clock.now / 1440 {
                spent
            } else {
                0
            };
            minutes = minutes.min(FREE_PASTIME_MINUTES.saturating_sub(spent));
        }
        let (room, at_venue, rest) = {
            let hobby = self.s.data.hobby(hobby_id);
            let (room, at_venue) = self.leisure_room(i, hobby);
            (
                room,
                at_venue,
                hobby.rest + hobby.social * self.present[room].len().min(6) as u32 / 4,
            )
        };
        if self.s.data.hobby(hobby_id).key == "comics" {
            let light = self.daylight();
            let sunset = u64::from(light.sunset?);
            if day < u64::from(light.sunrise?)
                || self.present[room].iter().filter(|&&j| j != i).count() >= 3
                || self.household_comic(i, room).is_none()
            {
                return None;
            }
            minutes = minutes.min(sunset.saturating_sub(day) as u32);
        }
        let appeal = self.leisure_appeal(i, hobby_id, room, at_venue);
        // Nobody starts a pastime they have no hours for, and no tired body
        // starts one it cannot finish.
        if minutes == 0 || appeal <= 8 || self.get(i).fatigue.saturating_add(rest as i32) > 1000 {
            return None;
        }
        Some((hobby_id, room, minutes, appeal))
    }
    /// The minutes a free body has in hand today, after the night's sleep and
    /// the shift the day asks for. Morning is the island's own: the hours
    /// between the shift ending and the lamp going out are the only ones a
    /// body calls its own, and a body that works the daylight hours has only
    /// the evening left.
    pub fn free_minutes(&self, i: Id) -> u32 {
        let p = &self.s.data.people[i];
        if p.machine.is_some() {
            return 0;
        }
        let sleep = self.s.data.bodies[p.body].sleep as i64;
        let (open, minutes) = self.workday(i);
        (1380 - (sleep + open as i64 + minutes as i64)).clamp(45, 240) as u32
    }
    /// The activity of a resident with nothing particular to do.
    pub fn leisure_plan(&self, i: Id) -> Option<(Id, Id, u32)> {
        self.leisure_offer(i)
            .map(|(k, room, minutes, _)| (k, room, minutes))
    }
    /// The room the resident's leisure is done in: the venue the activity needs
    /// in this settlement, or the room the resident is standing in when the
    /// activity is one that can be done anywhere, or when the settlement keeps
    /// no room its people may enter.
    fn leisure_room(&self, i: Id, hobby: &Hobby) -> (Id, bool) {
        let here = self.get(i).room;
        // A pastime done at home is done at the resident's own table, where
        // the Preview seats them with it, not wherever they happen to stand.
        // It still bids as a pastime with no venue: always available and
        // rarely enough. Counting home as its venue lifted every home
        // pastime by the full off-venue penalty, enough to outbid supper,
        // the salt errand and a friend's return visit.
        if hobby.venue == "home" {
            return (self.s.data.people[i].home, false);
        }
        let town = self.s.data.district(here);
        let Some(&venue) = hobby.venue_room.get(town) else {
            return (here, false);
        };
        // A settlement that keeps no room of the kind its people may enter
        // leaves them to take their pleasure where they find it.
        let room = &self.s.data.rooms[venue];
        if room.private || room.rule() != Entry::Public {
            (here, false)
        } else if matches!(room.portal, Portal::Sea) && !self.fit_to_sail(i, venue) {
            (here, false)
        } else {
            (venue, true)
        }
    }
    /// Whether a pastime on the water is sensible now: the sea is not running
    /// high, the sail out and back fits under the body's hunger, and the boat
    /// is home before dark.
    fn fit_to_sail(&self, i: Id, water: Id) -> bool {
        let out = self.travel_minutes(i, self.get(i).room, water);
        let back = self.travel_minutes(i, water, self.s.data.people[i].home);
        let now = self.s.clock.now % 1440;
        let harbor = self.s.data.rooms[water].parent;
        !self.rough_water(water, self.ready_boat_for(harbor, true))
            && !self.bulletin_warns_of_sea(i, out + 60 + back)
            && self.boat_free_at(harbor)
            && self.get(i).hunger as u64 + out + 60 + back < 380
            && now + out + 60 + back <= 21 * 60
    }
    /// Why the resident takes this pastime up over sitting down: the liking
    /// they were written with, the pull of a hobby they have taken to, the
    /// belief that they can do it, the company the venue keeps, and the sky.
    /// A pastime away from its venue rests the body and nothing else, which is
    /// why people keep walking to the good room.
    pub(super) fn leisure_appeal(&self, i: Id, hobby_id: Id, room: Id, at_venue: bool) -> i64 {
        let hobby = self.s.data.hobby(hobby_id);
        let a = self.get(i);
        let domain = hobby.domain_index;
        let body = &self.s.data.bodies[self.s.data.people[i].body];
        let weather = self.weather();
        let wet = weather.precip && !hobby.indoor && !self.construction_shelters(room);
        let crowd = self.present[room].len().min(8) as i64;
        let reach = (100 - body.reach).max(0) as i64;
        let chill = (self.temperature(room) - (body.ideal + body.warm)).abs() as i64;
        let storm = weather.wind_kmh as i64 / 12 + weather.fog as i64 * 4;
        let rest = hobby.rest as i64 * body.pace as i64 / 20;
        (a.interest[domain] as i64 / 8
            + self.skill_level(i, Domain::ALL[domain]) as i64 * 6
            + a.efficacy[domain] as i64 / 32
            + self.mood_of(i) / 4
            + hobby.mood as i64
            + crowd * hobby.social as i64 / 4
            + self.audience(i, room) * hobby.social as i64 / 2
            + rest
            + self.free_minutes(i) as i64 / 8
            - 6)
            - if at_venue { 0 } else { 120 }
            - if hobby.indoor {
                0
            } else if wet {
                60 + storm
            } else {
                0
            }
            - if hobby.indoor {
                0
            } else {
                chill / 4 + storm / 2
            }
            - reach / 2
            - a.fatigue as i64 / 45
            // A bright moon over a still evening draws people out of doors.
            + if !hobby.indoor
                && !weather.precip
                && !weather.fog
                && weather.wind_kmh < 30
                && (18..22).contains(&(self.s.clock.now % 1440 / 60))
                && self.moon_illumination() > 0.8
            {
                12
            } else {
                0
            }
    }
    /// How many capable people are already in this room: the reason a novice
    /// stands in a good workshop, a shop floor or a hall rather than at home.
    /// The island's people take a pastime up where the craft of it is plain.
    fn audience(&self, i: Id, room: Id) -> i64 {
        let Some(domain) = self.get(i).hobby.map(|k| self.s.data.hobby(k).domain_index) else {
            return 0;
        };
        self.present[room]
            .iter()
            .filter(|&&peer| {
                peer != i
                    && self.get(peer).efficacy[domain] > 550
                    && self.s.data.people[peer].machine.is_none()
            })
            .count() as i64
    }
    /// Practice is only ever added, and only while the thing is being done. A
    /// trade already well learned teaches the one working at it slower.
    pub(crate) fn practise(&mut self, i: Id, domain: usize, minutes: u64) {
        if minutes == 0 {
            return;
        }
        let level = self.skill_level(i, Domain::ALL[domain]) as u64;
        let points = minutes * SPEND_PER_MINUTE * 10 / (6 + level);
        let a = self.edit(i);
        a.practice[domain] = (a.practice[domain] as u64 + points).min(PRACTICE_CAP) as u32;
        self.s.stats.skills.gained[domain] += minutes;
    }
    /// The belief a stretch of doing the thing builds: the doing itself, the
    /// example of the neighbour who copes with it best, and the heart the
    /// resident brought to it. A resident already certain of a skill learns the
    /// least from more of the same, so a good day at work steadies a belief
    /// without inflating it.
    pub(crate) fn mastery(&mut self, i: Id, domain: usize, minutes: u64, taught: bool) {
        if minutes == 0 {
            return;
        }
        let family = Domain::ALL[domain];
        let mut gain = minutes as i64 * 3 / (12 + self.skill_level(i, family) as i64);
        if taught {
            gain += minutes as i64 / 4;
            if let Some(peer) = self.nearest_in(i, family) {
                gain += minutes as i64 * self.self_efficacy(peer, family) as i64 / 2400;
            }
        }
        gain += (self.mood_of(i) / 40).clamp(-12, 12) * minutes as i64 / 60;
        let a = self.edit(i);
        a.efficacy[domain] =
            (a.efficacy[domain] as i64 + gain).clamp(0, EFFICACY_MAX as i64) as u16;
    }
    /// The neighbour in the same room who believes in this skill the most:
    /// the one a resident learns the knack of the thing from.
    fn nearest_in(&self, i: Id, domain: Domain) -> Option<Id> {
        let room = self.get(i).room;
        self.present[room]
            .iter()
            .filter(|&&peer| peer != i && self.s.data.people[peer].machine.is_none())
            .max_by_key(|&&peer| self.self_efficacy(peer, domain))
            .copied()
    }
    /// A belief left alone sours, and a skill rusters once nobody works at it:
    /// the family the resident spent the hours on, and on nothing else.
    pub(crate) fn decay(&mut self, i: Id, domain: usize, minutes: u64) {
        if minutes == 0 {
            return;
        }
        let family = Domain::ALL[domain];
        let belief = self.self_efficacy(i, family) as i64;
        let lost = minutes as i64
            * (2 * (EFFICACY_MAX as i64 - belief) + self.practice_minutes(i, family) as i64 / 50)
            / 30_000;
        let a = self.edit(i);
        a.efficacy[domain] = (a.efficacy[domain] as i64 - lost).max(0) as u16;
        a.idle[domain] = a.idle[domain].saturating_add(minutes as u32);
        self.s.stats.skills.spent[domain] += minutes;
    }
    /// Settle accumulated idle time once at each midnight, before finishing actions.
    pub(super) fn settle_skills(&mut self) {
        for (p, a) in self.s.data.people.iter().zip(&mut self.agents) {
            if !p.is_active() {
                continue;
            }
            for (domain, idle) in a.idle.iter_mut().enumerate() {
                let blocks = (*idle / 480).min(7);
                if blocks > 0 {
                    a.practice[domain] = a.practice[domain].saturating_sub(blocks * 120);
                    a.efficacy[domain] = a.efficacy[domain].saturating_sub((blocks * 8) as u16);
                    *idle = 0;
                }
            }
        }
    }
    /// The interest a leisure activity holds grows while the resident is at it,
    /// and thins while they are not: a hobby taken up opens a venue up, and a
    /// hobby left off stops calling them out of the house.
    pub(crate) fn take_up(&mut self, i: Id, domain: usize, minutes: u64) {
        let a = self.edit(i);
        a.interest[domain] =
            (a.interest[domain] as i64 + minutes as i64 / 2).clamp(0, EFFICACY_MAX as i64) as u16;
    }
    pub(crate) fn neglect(&mut self, i: Id, domain: usize, minutes: u64) {
        let a = self.edit(i);
        a.interest[domain] = (a.interest[domain] as i64 - minutes as i64 / 12).max(0) as u16;
    }
    /// Interest in a skill family is not a wish: the more of it the resident
    /// carries, the more they want of the thing, and the harder it is to sit
    /// the evening out at home.
    pub fn interest_of(&self, i: Id, domain: Domain) -> u32 {
        self.get(i).interest[domain.index()] as u32
    }
}
