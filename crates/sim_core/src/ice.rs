//! Ice: what a hard frost does to still water and to a trodden lane.
//!
//! The island's winters are mild, and most of the cold season is rain. A
//! cold snap is the exception, and while it lasts two things happen that
//! happen at no other time.
//!
//! **Still water freezes.** How thick the ice lies on a pond is a pure
//! function of the seed and the clock, like the snow: it grows by the
//! freezing degree-days behind it (fast while it is thin, slower as it
//! thickens, the way real ice does) and goes by the thawing ones. High
//! tarns freeze first and hold longest.
//!
//! **Somebody makes a slide.** Trodden snow on a lane can be polished into
//! a strip of ice by anyone with boots and patience, and children have
//! both. The first one out after school stamps a strip flat; from then on
//! everybody who comes takes a run at it, and each go is worked out from
//! what it is made of: how fast those legs can run, how slick the strip
//! has been worn, how far that speed carries that weight over that ice,
//! and whether that body keeps its feet. A slide is short when it is new.
//! Whoever runs off the end of it at speed lengthens it, so the far end is
//! always where the best of them got to. Polish makes it faster, and
//! faster makes more of them fall. Too many waiting and somebody goes
//! before the one in front is up, and then there are two on the ground.
//!
//! A slide is also in the lane. A grown-up walking through with their mind
//! elsewhere may find it with one foot. What they do then is their own:
//! laugh, take a run at it themselves, or come back by way of it with the
//! ash pan from the stove. Ash ends a slide until the children have
//! scraped it off, and they know whose ash it was.
//!
//! It goes with the thaw.
//!
//! What must stay true:
//! - Nothing here changes the weather; it only reads it.
//! - Every go belongs to somebody who walked to the slide and is there.
//! - The island's account of a go is whole when it is written. The picture
//!   (`sim_preview::ice`) plays the same speed over the same ice to the
//!   same end; it decides nothing.
//! - Nobody is hurt beyond a bruise and their dignity.
use super::*;
use crate::dialogue::Line;
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "ice";
pub const SLIDE_KIND: &str = "ice-slide";
/// The provider name of going to the slide.
pub(crate) const OFFER: &str = "ice slide";
/// Lying snow, in centimetres, that can be trodden into a strip, and the
/// depth below which a slide has gone.
const TREAD_FROM_CM: f64 = 3.0;
const GONE_BELOW_CM: f64 = 0.8;
/// A new slide, and the longest one gets.
pub const NEW_METRES: f32 = 4.0;
pub const LONGEST_METRES: f32 = 18.0;
/// Slider-minutes of stamping before there is anything to slide on.
const STAMPING: u16 = 5;
/// How many goes and slips the island keeps for the picture.
const KEPT_GOES: usize = 64;
const KEPT_SLIPS: usize = 24;
const KEPT_SLIDES: usize = 12;
/// The quiet between two passers-by finding the same slide with a foot.
const SLIP_APART: Minute = 180;
const G: f32 = 9.81;

/// How one go came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    /// On both feet to wherever the speed ran out.
    Clean,
    /// Arms going like a windmill, and still up at the end of it.
    Wobble,
    /// Came round backwards and finished facing the queue.
    Spun,
    /// Sat down part way and did the rest sitting.
    Sat,
    /// Feet went one way.
    Sprawl,
    /// Ran off the far end still going and met what was there.
    Drift,
    /// Went before the one in front was up, and found them.
    Skittled,
}

impl How {
    /// Whether the slider finished it standing.
    pub fn stood(self) -> bool {
        matches!(self, How::Clean | How::Wobble | How::Spun)
    }
    /// Whether they ended on the ground.
    pub fn down(self) -> bool {
        matches!(self, How::Sprawl | How::Drift | How::Skittled)
    }
}

/// One run at the slide.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Go {
    pub serial: u32,
    pub slide: u32,
    pub who: Id,
    /// The minute, and how many seconds into it the run-up begins.
    pub at: Minute,
    pub second: f32,
    /// Metres a second at the near end of the ice.
    pub speed: f32,
    /// What the ice gives back: the slowing is this times a body's weight.
    pub mu: f32,
    /// How long the strip was.
    pub length: f32,
    /// Metres from the near end to where this body stopped being a slider:
    /// where the speed ran out, where the feet went, or the far end.
    pub reached: f32,
    pub how: How,
    /// Whoever was still on the ice in the way.
    #[serde(default)]
    pub into: Option<Id>,
    /// The event that tells it, for a go worth telling.
    #[serde(default)]
    pub event: Option<u64>,
}

/// What a passer-by's body made of finding the slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Took {
    /// One foot went and came back.
    Skated,
    /// Three fast steps and both arms.
    Scrambled,
    /// Down.
    Floored,
}

/// What they did about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Manner {
    /// Laughed, or as good as.
    Laughed,
    /// Went back and took a run at it.
    HadAGo,
    /// Said what they thought of slides in lanes.
    Sore,
    /// Said nothing, and will be back with the ash pan.
    Ash,
}

/// Somebody walking through who found the slide with a foot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slip {
    pub serial: u32,
    pub slide: u32,
    pub who: Id,
    pub at: Minute,
    pub took: Took,
    pub manner: Manner,
    pub event: u64,
}

/// A strip of ice on a lane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    pub serial: u32,
    pub room: Id,
    /// Who stamped it out, and when they began.
    pub by: Id,
    pub made: Minute,
    /// Slider-minutes of stamping so far; it is a slide at `STAMPING`.
    #[serde(default)]
    pub stamped: u16,
    /// The event that says it was made.
    #[serde(default)]
    pub event: Option<u64>,
    /// How worn to a shine, 0..1.
    pub polish: f32,
    pub length: f32,
    pub goes: u32,
    /// Goes still to be had before a fresh fall is worn off it.
    #[serde(default)]
    pub dusted: u8,
    /// The furthest anyone has got on their feet: who, metres, the event.
    #[serde(default)]
    pub best: Option<(Id, f32, u64)>,
    /// Ash on it: whose, since when, and how much is left to scrape (0..1).
    #[serde(default)]
    pub ash: Option<(Id, Minute, f32)>,
    /// Somebody who means to ash it, and whether they have been home for
    /// the pan since.
    #[serde(default)]
    pub grudge: Option<(Id, bool)>,
    /// Goes each slider has had on it.
    #[serde(default)]
    pub had: BTreeMap<Id, u16>,
    /// The minute the thaw took it.
    #[serde(default)]
    pub gone: Option<Minute>,
    /// Each event of it as it was written and said.
    #[serde(default)]
    pub tale: Vec<(u64, String)>,
}

impl Slide {
    /// Whether there is ice to slide on yet.
    pub fn open(&self) -> bool {
        self.gone.is_none() && self.stamped >= STAMPING
    }
    pub fn ashed(&self) -> bool {
        self.ash.is_some()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ice {
    #[serde(default)]
    pub slides: Vec<Slide>,
    #[serde(default)]
    pub goes: Vec<Go>,
    #[serde(default)]
    pub slips: Vec<Slip>,
    #[serde(default)]
    next_slide: u32,
    #[serde(default)]
    next_go: u32,
    #[serde(default)]
    next_slip: u32,
}

impl Ice {
    pub fn is_empty(&self) -> bool {
        self.slides.is_empty() && self.goes.is_empty() && self.slips.is_empty() && self.next_slide == 0
    }
}

/// A body at the top of a slide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slider {
    /// The speed these legs bring to the ice, metres a second.
    pub legs: f32,
    /// How well this body keeps its feet, 0..1.
    pub poise: f32,
}

/// What the strip gives back. New trodden snow drags; a shine does not;
/// a fresh fall on top is slow until it is worn off; ash is a doormat.
pub fn friction(polish: f32, dusted: bool, ash: f32) -> f32 {
    let ice = 0.17 - 0.12 * polish.clamp(0., 1.) + if dusted { 0.08 } else { 0. };
    ice + (0.6 - ice) * ash.clamp(0., 1.)
}

/// How far a body arriving at `speed` slides before it stops by itself.
pub fn glide(speed: f32, mu: f32) -> f32 {
    speed * speed / (2. * mu.max(0.01) * G)
}

/// The speed left after `metres` of it.
pub fn speed_after(speed: f32, mu: f32, metres: f32) -> f32 {
    (speed * speed - 2. * mu * G * metres).max(0.).sqrt()
}

/// Seconds to cover `metres` of ice from `speed`, or to stop if that
/// comes first.
pub fn seconds_to(speed: f32, mu: f32, metres: f32) -> f32 {
    let slowing = mu.max(0.01) * G;
    (speed - speed_after(speed, mu, metres.min(glide(speed, mu)))) / slowing
}

/// The chance in a thousand that a go is anything but clean: more for
/// speed, more for a shine, less for a body that knows where its feet are.
pub fn trouble(s: Slider, speed: f32, polish: f32) -> u64 {
    let p = 0.05 + 0.09 * (speed - 3.).max(0.) + 0.55 * (0.62 - s.poise) + 0.14 * polish;
    (p.clamp(0.03, 0.85) * 1000.) as u64
}

/// Millimetres of ice after one four-hour sample at `c` degrees.
fn frost_step(mm: f64, c: f64) -> f64 {
    let hours = crate::conditions::SNOW_SAMPLE_MINUTES as f64 / 60.;
    if c < 0. {
        // Stefan's law: thickness goes with the root of the freezing
        // degree-days, so thin ice thickens fastest.
        let degree_days = -c * hours / 24.;
        mm + 365. / mm.max(5.) * degree_days
    } else {
        (mm - 5. * c * hours / 24.).max(0.)
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn metres(x: f32) -> String {
    let whole = x.round() as i32;
    match whole {
        ..=1 => "a metre".into(),
        2 => "two metres".into(),
        3 => "three metres".into(),
        4 => "four metres".into(),
        5 => "five metres".into(),
        6 => "six metres".into(),
        7 => "seven metres".into(),
        8 => "eight metres".into(),
        9 => "nine metres".into(),
        10 => "ten metres".into(),
        n => format!("{n} metres"),
    }
}

impl Sim {
    /// Millimetres of ice on still fresh water at this minute and height.
    pub fn ice_mm_at(&self, now: Minute, elevation_m: f64) -> f64 {
        let step = crate::conditions::SNOW_SAMPLE_MINUTES;
        let mut t = now.saturating_sub(21 * 1440) / step * step;
        let mut mm = 0.0f64;
        while t <= now {
            mm = frost_step(mm, self.celsius_at(t, elevation_m));
            t += step;
        }
        mm
    }

    /// Ice on still water now, at sea level and at 100, 250 and 500 metres.
    pub fn ice_mm(&self) -> [f32; 4] {
        let now = self.s.clock.now;
        // Not one sample of the last three weeks was near freezing in the
        // warm half of the year; do not walk them to find that out.
        let day = now / 1440 % 365;
        if (110..300).contains(&day) {
            return [0.; 4];
        }
        [0., 100., 250., 500.].map(|z| self.ice_mm_at(now, z) as f32)
    }

    /// Every slide the island remembers, oldest first.
    pub fn slides(&self) -> &[Slide] {
        &self.s.ice.slides
    }

    /// The goes and the slips the island still has by it.
    pub fn slide_goes(&self) -> &[Go] {
        &self.s.ice.goes
    }
    pub fn slide_slips(&self) -> &[Slip] {
        &self.s.ice.slips
    }

    /// Whether a resident is at a slide to slide on it.
    pub fn sliding(&self, j: Id) -> bool {
        let a = self.get(j);
        a.act == Personal && a.chore_run.is_some_and(|k| self.s.data.chores[k].kind == SLIDE_KIND)
    }

    /// Whether there is snow lying to tread into a strip. The island's
    /// cold snaps are short, and the snow outlasts the frost by days:
    /// packed and polished, it is as slick in the thaw as it was before.
    fn slick(&self) -> bool {
        self.town_snow_cm() >= TREAD_FROM_CM
    }

    /// The slide there is to go to in a settlement.
    fn slide_in(&self, district: Id) -> Option<usize> {
        let d = &self.s.data;
        self.s.ice.slides.iter().position(|s| s.gone.is_none() && d.district(s.room) == district)
    }

    /// Where a child of this house would stamp one out: the nearest open
    /// ground that is nobody's, and is not a landing or a yard at work.
    fn slide_ground(&self, i: Id) -> Option<Id> {
        let d = &self.s.data;
        let home = &d.rooms[d.people[i].home];
        let local = d.district(d.people[i].home);
        const NOT: [&str; 15] = [
            "pier", "harbor", "strand", "rocks", "landing", "range", "airstrip", "apron", "ferry", "lookout",
            "headland", "point", "trail", "step", "hall-yard",
        ];
        (0..d.rooms.len())
            .filter(|&r| {
                let room = &d.rooms[r];
                room.outdoor
                    && !room.private
                    && room.ferry.is_none()
                    && room.restricted != Some(true)
                    && room.width.min(room.depth) >= 14.
                    && room.width.max(room.depth) >= 20.
                    && d.district(r) == local
                    && !NOT.iter().any(|w| room.key.contains(w))
                    && d.route_for(i, self.get(i).room, r).is_some()
            })
            .min_by(|&a, &b| {
                let far = |r: Id| (d.rooms[r].x - home.x).hypot(d.rooms[r].y - home.y);
                far(a).total_cmp(&far(b)).then(a.cmp(&b))
            })
    }

    /// The slide chore, where it is, and how much this resident wants to
    /// go: children whenever they are let, and a grown-up now and then,
    /// more readily when somebody they like is already there.
    pub(crate) fn slide_offer(&self, i: Id) -> Option<(Id, Id, i32)> {
        let d = &self.s.data;
        let k = d.chores.iter().position(|c| c.kind == SLIDE_KIND)?;
        if !self.slick() || self.weather().precip || self.snowed_in(i) {
            return None;
        }
        let c = &d.chores[k];
        let p = &d.people[i];
        let a = self.get(i);
        let now = self.s.clock.now;
        let minute = now % 1440;
        if p.machine.is_some()
            || p.age < 6
            || a.task.is_some()
            || a.hunger >= 300
            || a.fatigue > 850
            || minute < c.from
            || minute + c.minutes > c.until
            || a.chores.get(&k).is_some_and(|&(_, last)| now < last + 150)
            || !self.on_foot(i)
        {
            return None;
        }
        let child = self.is_child(i);
        let local = d.district(a.room);
        let slide = self.slide_in(local).map(|n| &self.s.ice.slides[n]);
        let there: Vec<Id> = slide
            .map(|s| self.present[s.room].iter().copied().filter(|&j| j != i && self.sliding(j)).collect())
            .unwrap_or_default();
        let want = if child {
            if !self.free_day() && minute < crate::school::HOME_TIME {
                return None;
            }
            // Ash on it is a job, and somebody has to start.
            let ash = slide.is_some_and(Slide::ashed);
            150 + 12 * there.len().min(4) as i32 - if ash { 25 } else { 0 }
        } else {
            // Nobody grown makes one, or scrapes one.
            let s = slide.filter(|s| s.open() && !s.ashed())?;
            if self.on_shift(i) || p.age >= 72 || there.is_empty() {
                return None;
            }
            let liked = there.iter().map(|&j| self.regard(i, j)).max().unwrap_or(0);
            let whim = draw(self.s.seed, 8831 + i, now / 1440) % 100;
            let odds = 7 + if liked >= 20 { 14 } else { 0 } + if s.had.contains_key(&i) { 10 } else { 0 };
            if whim >= odds {
                return None;
            }
            88 + liked.clamp(0, 30) / 2
        };
        let room = match slide {
            Some(s) => s.room,
            None if child => self.slide_ground(i)?,
            None => return None,
        };
        if d.route_for(i, a.room, room).is_none() {
            return None;
        }
        Some((k, room, want))
    }

    /// The chore's minutes are up.
    pub(crate) fn settle_slide(&mut self, i: Id, here: Id) -> String {
        let Some(n) = self.s.ice.slides.iter().position(|s| s.gone.is_none() && s.room == here) else {
            return "found the snow too soft to make a slide of".into();
        };
        let s = &self.s.ice.slides[n];
        let had = s.had.get(&i).copied().unwrap_or(0);
        if s.ashed() {
            "scraped ash off the slide".into()
        } else if !s.open() {
            "stamped a strip of snow flat for a slide".into()
        } else {
            format!("had {had} goes on the slide so far")
        }
    }

    /// What this body brings to the top of a slide.
    pub fn slider(&self, i: Id, goes_had: u16) -> Slider {
        let d = &self.s.data;
        let p = &d.people[i];
        let (legs, poise): (f32, f32) = match p.age {
            0..=7 => (2.7, 0.5),
            8..=14 => (3.3 + 0.08 * (p.age - 8) as f32, 0.74),
            15..=25 => (4.3, 0.7),
            26..=45 => (4.0, 0.56),
            46..=64 => (3.5, 0.44),
            _ => (2.6, 0.3),
        };
        let kind = match d.bodies[p.body].key.as_str() {
            // Low and solid; a cat; a brush to steer with; a tail that
            // keeps going when the feet have stopped; flippers.
            "engineered-otter" => 0.08,
            "engineered-lynx" => 0.12,
            "engineered-fox" => 0.05,
            "engineered-dragon" => -0.06,
            "engineered-seal" => -0.1,
            _ => 0.,
        };
        let practice = 0.025 * f32::from(goes_had.min(8));
        let full = if self.armful(i) > 0 { 0.25 } else { 0. };
        Slider { legs, poise: (poise + kind + practice - full).clamp(0.05, 0.98) }
    }

    /// Each minute: a slide the thaw has had is gone; whoever is at one
    /// stamps, scrapes or slides.
    pub(crate) fn update_slides(&mut self) {
        if self.s.ice.slides.iter().all(|s| s.gone.is_some()) && !self.slick() {
            return;
        }
        let now = self.s.clock.now;
        let lying = self.town_snow_cm();
        for n in 0..self.s.ice.slides.len() {
            if self.s.ice.slides[n].gone.is_some() {
                continue;
            }
            if lying < GONE_BELOW_CM {
                self.thaw_slide(n);
                continue;
            }
            let room = self.s.ice.slides[n].room;
            let mut here: Vec<Id> = self.present[room].iter().copied().filter(|&j| self.sliding(j)).collect();
            if here.is_empty() {
                continue;
            }
            here.sort_by_key(|&j| (self.get(j).start, j));
            if self.s.ice.slides[n].stamped < STAMPING {
                self.stamp_slide(n, &here);
            } else if self.s.ice.slides[n].ashed() {
                self.scrape_slide(n, &here);
            } else {
                if self.precip_kind(now, 0.) == Precip::Snow {
                    self.s.ice.slides[n].dusted = 6;
                }
                self.run_slide(n, &here);
            }
        }
        // A child with nowhere to slide who has come out to a bare lane
        // begins one.
        for i in 0..self.agents.len() {
            let a = self.get(i);
            if !self.sliding(i) || !self.s.data.rooms[a.room].outdoor {
                continue;
            }
            let room = a.room;
            let local = self.s.data.district(room);
            if self.slide_in(local).is_some() {
                continue;
            }
            let serial = self.s.ice.next_slide;
            self.s.ice.next_slide += 1;
            self.s.ice.slides.push(Slide {
                serial,
                room,
                by: i,
                made: now,
                stamped: 0,
                event: None,
                polish: 0.12,
                length: NEW_METRES,
                goes: 0,
                dusted: 0,
                best: None,
                ash: None,
                grudge: None,
                had: BTreeMap::new(),
                gone: None,
                tale: vec![],
            });
            if self.s.ice.slides.len() > KEPT_SLIDES {
                self.s.ice.slides.remove(0);
            }
        }
        let keep = now.saturating_sub(6);
        if self.s.ice.goes.len() > KEPT_GOES {
            let over = self.s.ice.goes.len() - KEPT_GOES;
            self.s.ice.goes.drain(..over);
        }
        self.s.ice.goes.retain(|g| g.at >= keep || g.event.is_some());
        if self.s.ice.slips.len() > KEPT_SLIPS {
            self.s.ice.slips.remove(0);
        }
    }

    fn slide_tale(&mut self, n: usize, event: u64) {
        let Some(e) = self.s.event(event) else { return };
        let mut text = e.detail.clone();
        for line in &e.said {
            write!(text, " “{}”", line.text).unwrap();
        }
        self.s.ice.slides[n].tale.push((event, text));
    }

    fn slide_said(&mut self, event: u64, said: Vec<Line>) {
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
    }

    fn stamp_slide(&mut self, n: usize, here: &[Id]) {
        let s = &mut self.s.ice.slides[n];
        s.stamped += here.len() as u16;
        if s.stamped < STAMPING {
            return;
        }
        s.stamped = STAMPING;
        let (by, room, serial) = (s.by, s.room, s.serial);
        let now = self.s.clock.now;
        let d = &self.s.data;
        let place = d.rooms[room].spoken();
        let cm = self.town_snow_cm().round() as i32;
        let helpers: Vec<Id> = here.iter().copied().filter(|&j| j != by).take(2).collect();
        let mut detail = format!(
            "{} stamped a strip of the {cm} cm of snow in {place} flat and ran at it until it shone: {} of slide.",
            d.people[by].name,
            metres(NEW_METRES)
        );
        if let Some(&h) = helpers.first() {
            write!(detail, " {} helped with both feet.", d.people[h].name).unwrap();
        }
        let pick = (draw(self.s.seed, by * 61 + 3, now) % 4) as usize;
        let said = vec![Line {
            who: by,
            text: ["It goes! Look, it goes!", "Nobody walk on it. It's a slide now.", "Shortest slide on the island. For now.", "First go's mine. I made it."][pick].into(),
        }];
        let event = self.log(by, SYSTEM, "slide made", helpers.first().copied(), detail, Payload::Slide { serial }, vec![]);
        self.slide_said(event, said);
        self.s.ice.slides[n].event = Some(event);
        self.slide_tale(n, event);
        self.remember(by, event, format!("I made a slide in {place}."));
    }

    fn scrape_slide(&mut self, n: usize, here: &[Id]) {
        let now = self.s.clock.now;
        let Some((whose, since, left)) = self.s.ice.slides[n].ash else { return };
        let left = left - 0.1 * here.len() as f32;
        if left > 0. {
            self.s.ice.slides[n].ash = Some((whose, since, left));
            return;
        }
        let s = &mut self.s.ice.slides[n];
        s.ash = None;
        s.polish = 0.3;
        let (room, serial) = (s.room, s.serial);
        let lead = here[0];
        let d = &self.s.data;
        let place = d.rooms[room].spoken();
        let names: Vec<String> = here.iter().take(3).map(|&j| first(&d.people[j].name).to_string()).collect();
        let who = match names.as_slice() {
            [a] => a.clone(),
            [a, b] => format!("{a} and {b}"),
            [a, b, ..] => format!("{a}, {b} and the rest"),
            [] => String::new(),
        };
        let detail = format!(
            "{who} scraped {}'s ash off the slide in {place} with boot heels and a bit of slate, and polished it back.",
            d.people[whose].name
        );
        let pick = (draw(self.s.seed, lead * 67 + 1, now) % 4) as usize;
        let said = vec![Line {
            who: lead,
            text: [
                format!("There. {} can walk round.", first(&d.people[whose].name)),
                "Ash! On a slide! Who does that?".to_string(),
                "It's slower. It'll come back.".to_string(),
                "Don't anybody tell where the slate came from.".to_string(),
            ][pick]
                .clone(),
        }];
        let event = self.log(lead, SYSTEM, "slide scraped", Some(whose), detail, Payload::Slide { serial }, vec![]);
        self.slide_said(event, said);
        self.slide_tale(n, event);
        for &j in here {
            let b = self.edit(j).bonds.entry(whose).or_default();
            b.rivalry = (b.rivalry + 1).min(40);
            self.remember(j, event, format!("We scraped {}'s ash off our slide.", first(&self.s.data.people[whose].name)));
        }
    }

    /// One minute at an open slide: each of them has a go, in the order
    /// they came, as far apart as the minute lets them be.
    fn run_slide(&mut self, n: usize, here: &[Id]) {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        // More than four and they take turns by the minute.
        let turn: Vec<Id> = if here.len() > 4 {
            let half = (now % 2) as usize;
            here.iter().copied().enumerate().filter(|(k, _)| k % 2 == half).map(|(_, j)| j).collect()
        } else {
            here.to_vec()
        };
        let gap = (56. / turn.len().max(1) as f32).min(16.);
        let mut second = 1.5;
        // Who is on the ice, down, and since which second.
        let mut down: Option<(Id, f32, f32)> = None;
        for (k, &i) in turn.iter().enumerate() {
            let roll = |salt: usize, m: u64| draw(seed, i * 71 + salt, now * 5 + k as u64) % m;
            if k > 0 {
                // Somebody who cannot wait goes on the heels of the one
                // in front.
                let eager = self.is_child(i) && roll(1, 100) < if turn.len() >= 4 { 30 } else { 12 };
                second += if eager { 4.5 } else { gap };
            }
            let s = &self.s.ice.slides[n];
            let (serial_of, length, polish) = (s.serial, s.length, s.polish);
            let had = s.had.get(&i).copied().unwrap_or(0);
            let body = self.slider(i, had);
            // A first go is taken carefully, and a child shows off.
            let child = self.is_child(i);
            let nerve = if child { (0.86 + 0.05 * f32::from(had)).min(1.08) } else { (0.7 + 0.08 * f32::from(had)).min(1.) };
            let speed = body.legs * nerve * (0.93 + roll(2, 150) as f32 / 1000.);
            let mu = friction(polish, s.dusted > 0, 0.);
            let far = glide(speed, mu);
            let p = trouble(body, speed, polish);
            let r = roll(3, 1000);
            let mut how = if r < p * 35 / 100 {
                How::Sprawl
            } else if r < p * 58 / 100 {
                How::Sat
            } else if r < p * 78 / 100 {
                How::Spun
            } else if r < p {
                How::Wobble
            } else {
                How::Clean
            };
            let mut reached = match how {
                How::Sprawl => far.min(length) * (0.25 + roll(4, 45) as f32 / 100.),
                How::Sat => (far * 0.8).min(length),
                _ => far.min(length),
            };
            // Somebody still down on the ice in front, and no stopping.
            let mut into = None;
            if let Some((them, where_, since)) = down
                && second - since < 13.
                && reached > where_ - 0.4
            {
                how = How::Skittled;
                reached = (where_ - 0.3).max(0.5);
                into = Some(them);
            }
            // Off the far end with speed to spare: the snow there stops
            // the feet and not the rest.
            let left = speed_after(speed, mu, length);
            if how.stood() && far > length && left > 1.6 {
                how = if left > 2.6 || roll(5, 100) < 45 { How::Drift } else { how };
            }
            let go_serial = self.s.ice.next_go;
            self.s.ice.next_go += 1;
            let mut go = Go { serial: go_serial, slide: serial_of, who: i, at: now, second, speed, mu, length, reached, how, into, event: None };
            if how.down() {
                down = Some((i, reached, second + seconds_to(speed, mu, reached)));
            }
            go.event = self.tell_go(n, &go, had, here);
            let s = &mut self.s.ice.slides[n];
            s.goes += 1;
            s.dusted = s.dusted.saturating_sub(1);
            s.polish = (s.polish + 0.011).min(1.);
            *s.had.entry(i).or_default() += 1;
            // Whoever went off the end made it that much longer.
            if far > length {
                s.length = (length + 0.5 + (far - length).min(2.) * 0.25).min(LONGEST_METRES);
            }
            let mood = match how {
                How::Clean | How::Spun => 3,
                How::Wobble | How::Sat => 2,
                How::Drift => 1,
                How::Sprawl | How::Skittled => -3,
            };
            let a = self.edit(i);
            a.emotion = (a.emotion + mood).clamp(-1000, 1000);
            self.s.ice.goes.push(go);
        }
    }

    /// Write the go down if it is one anybody would mention.
    fn tell_go(&mut self, n: usize, go: &Go, had: u16, here: &[Id]) -> Option<u64> {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let i = go.who;
        let d = &self.s.data;
        let s = &self.s.ice.slides[n];
        let (serial, room) = (s.serial, s.room);
        let place = d.rooms[room].spoken();
        let name = d.people[i].name.clone();
        let short = first(&name).to_string();
        let child = self.is_child(i);
        let pick = (draw(seed, i * 73 + 7, now + u64::from(go.serial)) % 4) as usize;
        let watching = here.len().saturating_sub(1);
        let stood_to = go.reached.min(go.length);
        // A mark is news when it is somebody else's that was beaten, and
        // not every few minutes.
        let further = go.how.stood() && stood_to >= 6. && s.best.is_none_or(|(_, best, _)| stood_to >= best + 0.5);
        let record = further
            && s.goes >= 6
            && s.best.is_some_and(|(them, _, event)| {
                them != i && self.s.event(event).is_none_or(|e| e.kind != "furthest yet" || e.time + 45 <= now)
            });
        if further && !record {
            // Their own mark, or one beaten too soon to say so again:
            // moved on without a word.
            if let Some((them, _, event)) = s.best {
                let holder = if self.s.event(event).is_some_and(|e| e.kind == "furthest yet") { them } else { i };
                self.s.ice.slides[n].best = Some((holder, stood_to, event));
            }
        }
        let s = &self.s.ice.slides[n];
        // Somebody who has been down already this visit is not news again.
        let fell_before = s.tale.iter().rev().take(6).any(|(e, _)| {
            self.s.event(*e).is_some_and(|e| e.actor == i && e.kind == "went down" && e.time + 25 > now)
        });
        let mut said: Vec<Line> = vec![];
        let (kind, peer, detail) = match go.how {
            How::Skittled => {
                let them = go.into?;
                said.push(Line {
                    who: them,
                    text: ["I was getting UP!", "Wait your turn! Ow.", "Oof. That's my leg you're on.", "One at a time! One!"][pick].into(),
                });
                let friends = self.regard(i, them) >= 15;
                said.push(Line {
                    who: i,
                    text: if friends {
                        ["You make a good stop.", "Couldn't steer. Nobody can steer.", "Sorry! Sorry. Ha.", "Now we're both down."][pick]
                    } else {
                        ["You were in the way.", "Then get up faster.", "I'd started. Can't stop on ice.", "Sorry. Mostly."][pick]
                    }
                    .into(),
                });
                (
                    "pile-up",
                    Some(them),
                    format!(
                        "{name} went down the slide in {place} before {} was off it, arrived at {} with nowhere else to go, and the two of them finished in one heap.",
                        d.people[them].name,
                        metres(go.reached)
                    ),
                )
            }
            How::Sprawl if !fell_before || !child => {
                said.push(Line {
                    who: i,
                    text: if child {
                        ["Ow. That counted. I got halfway.", "I meant to do that.", "Who moved the ice?", "Again! I'm going again."][pick]
                    } else {
                        ["Nobody saw that.", "Oof. I used to be good at this.", "The ground came up. It did.", "That's my go. That's all of my goes."][pick]
                    }
                    .into(),
                });
                let seen = match watching {
                    0 => String::new(),
                    1 => " One person saw it.".into(),
                    w => format!(" {} people saw it.", ["No", "One", "Two", "Three", "Four", "Five", "Six"].get(w).unwrap_or(&"A crowd of")),
                };
                (
                    "went down",
                    None,
                    match pick {
                        0 | 1 => format!(
                            "{name} took a run at the slide in {place}, and at {} both feet went forward and the rest of {short} stayed where it was.{seen}",
                            metres(go.reached)
                        ),
                        2 => format!(
                            "{name} got {} down the slide in {place} leaning further and further back, and then there was no further back to lean.{seen}",
                            metres(go.reached)
                        ),
                        _ => format!(
                            "{name} came down the slide in {place} with one leg going faster than the other, and at {} they parted company.{seen}",
                            metres(go.reached)
                        ),
                    },
                )
            }
            How::Drift => {
                let deep = self.town_snow_cm() >= 10.;
                said.push(Line {
                    who: i,
                    text: ["Pfff. Snow. Up my sleeves.", "It's longer now! I made it longer!", "Too fast. Is that a thing? Too fast.", "Did you SEE how far?"][pick].into(),
                });
                (
                    "off the end",
                    None,
                    format!(
                        "{name} came down all {} of the slide in {place} still going, ran out of ice, and {}.",
                        metres(go.length),
                        if deep { "went head first into the bank at the end of it" } else { "took four enormous steps and sat down" }
                    ),
                )
            }
            _ if record => {
                let was = s.best;
                said.push(Line {
                    who: i,
                    text: ["Mark it! Somebody mark it!", "Furthest. That's furthest.", "Beat that.", "Standing! The whole way standing!"][pick].into(),
                });
                let over = match was {
                    Some((them, _, _)) if them != i => format!(", past {}'s mark", first(&d.people[them].name)),
                    Some(_) => ", past their own mark".into(),
                    None => String::new(),
                };
                (
                    "furthest yet",
                    was.map(|(them, ..)| them).filter(|&them| them != i),
                    format!("{name} went {} down the slide in {place} standing up{over}: the furthest anybody has.", metres(stood_to)),
                )
            }
            _ if !child && had == 0 => {
                said.push(Line {
                    who: i,
                    text: match go.how {
                        How::Sat => ["That still counts.", "I sat down on purpose. Lower is faster.", "Hm. Dignified.", "Don't tell them at work."][pick],
                        How::Spun => ["I meant to face this way.", "Whoa. Whoa. There.", "Round we go.", "Which way's the end?"][pick],
                        _ if d.people[i].age >= 40 => {
                            ["Ha! Still got it.", "Thirty years since I did that.", "Again. Don't look at me. Again.", "Well. That works."][pick]
                        }
                        _ => ["Ha! Still got it.", "Same as it ever was.", "Again. Don't look at me. Again.", "Well. That works."][pick],
                    }
                    .into(),
                });
                (
                    "had a go",
                    here.iter().copied().find(|&j| j != i),
                    format!(
                        "{name}, who is {}, took a run at the children's slide in {place} and {}.",
                        d.people[i].age,
                        match go.how {
                            How::Sat => "did the second half of it sitting down".to_string(),
                            How::Spun => "finished it going backwards".to_string(),
                            How::Wobble => format!("got {} with both arms going", metres(stood_to)),
                            _ => format!("went {} without a wobble", metres(stood_to)),
                        }
                    ),
                )
            }
            _ => return None,
        };
        let event = self.log(i, SYSTEM, kind, peer, detail, Payload::Slide { serial }, vec![]);
        self.slide_said(event, said);
        self.slide_tale(n, event);
        let place = self.s.data.rooms[room].spoken();
        match go.how {
            How::Skittled => {
                let them = go.into.unwrap_or(i);
                let friends = self.regard(i, them) >= 15;
                if !friends {
                    let b = self.edit(them).bonds.entry(i).or_default();
                    b.rivalry = (b.rivalry + 1).min(40);
                }
                let a = self.edit(them);
                a.emotion = (a.emotion - 3).max(-1000);
                self.remember(them, event, format!("{short} came down the slide into me before I was up."));
                self.remember(i, event, format!("I went down the slide into {}.", first(&self.s.data.people[them].name)));
            }
            _ if kind == "furthest yet" => {
                self.s.ice.slides[n].best = Some((i, stood_to, event));
                self.remember(i, event, format!("I went {} on the slide in {place}. Furthest anybody has.", metres(stood_to)));
            }
            How::Sprawl => self.remember(i, event, format!("I went flat on the slide in {place}.")),
            How::Drift => self.remember(i, event, format!("I went off the end of the slide in {place}.")),
            _ => self.remember(i, event, format!("I had a go on the children's slide in {place}.")),
        }
        if self.s.ice.slides[n].best.is_none() && go.how.stood() {
            self.s.ice.slides[n].best = Some((i, stood_to, event));
        }
        Some(event)
    }

    /// After everyone due this minute has gone on to the next thing:
    /// someone walking through a place with a slide in it may find it,
    /// and someone with a grudge and an ash pan may use it.
    pub(crate) fn slide_on_crossing(&mut self) {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        for n in 0..self.s.ice.slides.len() {
            let s = &self.s.ice.slides[n];
            if !s.open() {
                continue;
            }
            let room = s.room;
            // The grudge: home for the pan, then back by way of the slide.
            if let Some((who, armed)) = s.grudge {
                let a = self.get(who);
                let home = self.s.data.people[who].home;
                if !armed {
                    if a.room == home && a.act != Travel {
                        self.s.ice.slides[n].grudge = Some((who, true));
                    }
                } else if a.act == Travel && a.start == now && (a.room == room || a.target == room) && self.on_foot(who) && !s.ashed() {
                    self.ash_slide(n, who);
                    continue;
                }
            }
            let s = &self.s.ice.slides[n];
            if s.ashed() || self.s.ice.slips.iter().any(|x| x.slide == s.serial && now < x.at + SLIP_APART) {
                continue;
            }
            let polish = s.polish;
            for i in 0..self.agents.len() {
                let a = self.get(i);
                if a.act != Travel || a.start != now || a.room == a.target || (a.room != room && a.target != room) {
                    continue;
                }
                if self.is_child(i) || !self.on_foot(i) || self.s.ice.slides[n].had.contains_key(&i) {
                    continue;
                }
                let minute = now % 1440;
                let dark = !(480..1020).contains(&minute);
                let full = self.armful(i) >= crate::spill::BLIND;
                // In a thousand, for this walk through.
                let mut chance = 12. + 30. * polish;
                if dark {
                    chance *= 1.8;
                }
                if full {
                    chance *= 1.6;
                }
                if draw(seed, i * 79 + 11, now) % 1000 >= chance as u64 {
                    continue;
                }
                self.slip_on(n, i);
                break;
            }
        }
    }

    fn slip_on(&mut self, n: usize, i: Id) {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let serial = self.s.ice.next_slip;
        let roll = |salt: usize, m: u64| draw(seed, i * 83 + salt, now + u64::from(serial) * 11) % m;
        let s = &self.s.ice.slides[n];
        let (slide, room, by) = (s.serial, s.room, s.by);
        let d = &self.s.data;
        let p = &d.people[i];
        let body = self.slider(i, 0);
        let r = roll(1, 100) as f32 / 100.;
        let took = if r > body.poise + 0.25 {
            Took::Floored
        } else if r > body.poise - 0.15 {
            Took::Scrambled
        } else {
            Took::Skated
        };
        let children: Vec<Id> = self.present[room].iter().copied().filter(|&j| self.sliding(j)).collect();
        let playful = p.social >= 55 || p.age <= 35;
        let m = roll(2, 100);
        let manner = match took {
            Took::Floored if p.age >= 45 && m < 55 => Manner::Ash,
            Took::Floored if m < 75 => Manner::Sore,
            Took::Floored => Manner::Laughed,
            Took::Scrambled if p.age >= 55 && m < 25 => Manner::Ash,
            Took::Scrambled if m < 40 => Manner::Sore,
            _ if playful && p.age < 68 && m >= 55 && !self.on_shift(i) => Manner::HadAGo,
            _ => Manner::Laughed,
        };
        let place = d.rooms[room].spoken();
        let name = p.name.clone();
        let short = first(&name).to_string();
        let maker = d.people[by].name.clone();
        let mut detail = format!("{name} was walking through {place} and found the slide {maker} made with one foot.");
        write!(
            detail,
            " {}",
            match took {
                Took::Skated => format!("The foot went a yard on its own and {short} went with it and stayed up."),
                Took::Scrambled => format!("{short} took three steps where one was meant and both arms came out."),
                Took::Floored => format!("{short} sat down in the lane a good deal faster than anyone sits down."),
            }
        )
        .unwrap();
        let pick = roll(3, 4) as usize;
        let mut said = vec![Line {
            who: i,
            text: match (took, manner) {
                (Took::Floored, Manner::Laughed) => ["Ha! Oh. Ow. Ha.", "Well made. Too well made.", "That's a good slide. I can tell you that for nothing.", "I'm all right! Don't all rush."][pick],
                (Took::Floored, _) => ["Who put a slide in the LANE?", "Ow! This is where people walk!", "Right. Right. I see.", "Every winter. Every single winter."][pick],
                (_, Manner::HadAGo) => ["Oh, is that what this is?", "Hold my bag.", "How far's the record?", "Move over. Let me show you."][pick],
                (_, Manner::Sore | Manner::Ash) => ["Mind where you make those!", "Somebody'll break a hip on that.", "Hm. A slide. In the lane.", "That wants ash on it."][pick],
                _ => ["Whoa! Ha. Nearly.", "Good slide. Nearly had me.", "Hup! Still up.", "I saw nothing. You saw nothing."][pick],
            }
            .into(),
        }];
        if let Some(&kid) = children.first() {
            said.push(Line {
                who: kid,
                text: match took {
                    Took::Floored => ["That's not how you do it.", "You have to run at it!", "Are you all right? ... Can we keep it?", "Ooh."][pick],
                    _ => ["You went further than Odo.", "That's the slide. You're on the slide.", "You're meant to run at it.", "Nearly!"][pick],
                }
                .into(),
            });
        }
        if manner == Manner::Ash {
            write!(
                detail,
                " {short} {}, looked at it for a while, and said nothing more.",
                if took == Took::Floored { "got up" } else { "stood" }
            )
            .unwrap();
        }
        let event = self.log(i, SYSTEM, "found the slide", Some(by), detail, Payload::Slide { serial: slide }, vec![]);
        self.slide_said(event, said);
        // Someone who only skated a yard is not part of the slide's story.
        if took == Took::Floored || manner != Manner::Laughed {
            self.slide_tale(n, event);
        }
        let hard = match took {
            Took::Floored => 14,
            Took::Scrambled => 5,
            Took::Skated => 0,
        };
        let a = self.edit(i);
        a.emotion = (a.emotion - if manner == Manner::Laughed || manner == Manner::HadAGo { hard / 3 } else { hard }).max(-1000);
        self.remember(i, event, format!("I found {}'s slide in {place} with one foot.", first(&maker)));
        if matches!(manner, Manner::Sore | Manner::Ash) {
            let b = self.edit(i).bonds.entry(by).or_default();
            b.rivalry = (b.rivalry + 1).min(40);
        }
        if manner == Manner::Ash {
            self.s.ice.slides[n].grudge = Some((i, false));
        }
        self.s.ice.next_slip += 1;
        self.s.ice.slips.push(Slip { serial, slide, who: i, at: now, took, manner, event });
        if manner == Manner::HadAGo {
            // Back to the top of it, and a run.
            let s = &self.s.ice.slides[n];
            let speed = body.legs * 0.78;
            let mu = friction(s.polish, s.dusted > 0, 0.);
            let far = glide(speed, mu);
            let p = trouble(body, speed, s.polish);
            let r = roll(4, 1000);
            let how = if r < p * 35 / 100 {
                How::Sprawl
            } else if r < p * 58 / 100 {
                How::Sat
            } else if r < p * 78 / 100 {
                How::Spun
            } else if r < p {
                How::Wobble
            } else {
                How::Clean
            };
            let length = s.length;
            let reached = match how {
                How::Sprawl => far.min(length) * 0.5,
                How::Sat => (far * 0.8).min(length),
                _ => far.min(length),
            };
            let go_serial = self.s.ice.next_go;
            self.s.ice.next_go += 1;
            let mut go = Go { serial: go_serial, slide, who: i, at: now, second: 14., speed, mu, length, reached, how, into: None, event: None };
            let here: Vec<Id> = children.iter().copied().chain([i]).collect();
            go.event = self.tell_go(n, &go, 0, &here);
            let s = &mut self.s.ice.slides[n];
            s.goes += 1;
            *s.had.entry(i).or_default() += 1;
            self.s.ice.goes.push(go);
        }
    }

    fn ash_slide(&mut self, n: usize, who: Id) {
        let now = self.s.clock.now;
        let s = &mut self.s.ice.slides[n];
        s.ash = Some((who, now, 1.));
        s.grudge = None;
        s.polish = 0.;
        let (serial, room, by) = (s.serial, s.room, s.by);
        let d = &self.s.data;
        let place = d.rooms[room].spoken();
        let name = d.people[who].name.clone();
        let watching: Vec<Id> = self.present[room].iter().copied().filter(|&j| self.sliding(j)).collect();
        let mut detail = format!(
            "{name} came back through {place} with the ash pan from the stove and shook it out along the whole of {}'s slide, end to end.",
            d.people[by].name
        );
        let pick = (draw(self.s.seed, who * 89 + 5, now) % 4) as usize;
        let mut said = vec![Line {
            who,
            text: ["There. Now it's a lane again.", "Slide in the yard, if you must. Not here.", "I've a hip to think of.", "You'll thank me when your gran comes by."][pick].into(),
        }];
        if let Some(&kid) = watching.first() {
            write!(detail, " {} watched every shake of it.", d.people[kid].name).unwrap();
            said.push(Line {
                who: kid,
                text: ["That took us ALL DAY.", "It comes off, you know.", "We'll only make it again.", "...That's not fair."][pick].into(),
            });
        }
        let event = self.log(who, SYSTEM, "slide ashed", Some(by), detail, Payload::Slide { serial }, vec![]);
        self.slide_said(event, said);
        self.slide_tale(n, event);
        self.remember(who, event, format!("I put ash on the slide in {place}. Somebody had to."));
        let short = first(&name).to_string();
        for j in watching.into_iter().chain([by]) {
            let b = self.edit(j).bonds.entry(who).or_default();
            b.rivalry = (b.rivalry + 2).min(40);
            self.remember(j, event, format!("{short} put ash all down our slide."));
        }
    }

    fn thaw_slide(&mut self, n: usize) {
        let now = self.s.clock.now;
        let s = &mut self.s.ice.slides[n];
        s.gone = Some(now);
        if !s.open() || s.goes < 4 {
            return;
        }
        let (serial, room, by, goes, length, best) = (s.serial, s.room, s.by, s.goes, s.length, s.best);
        let d = &self.s.data;
        let place = d.rooms[room].spoken();
        let mut detail = format!(
            "The thaw took the slide in {place}: {} of it by the end, after {goes} goes. There is a long wet mark where it was.",
            metres(length)
        );
        if let Some((who, far, _)) = best {
            write!(detail, " Nobody beat {}'s {}.", d.people[who].name, metres(far)).unwrap();
        }
        let event = self.log(by, SYSTEM, "slide gone", best.map(|b| b.0).filter(|&w| w != by), detail, Payload::Slide { serial }, vec![]);
        self.slide_tale(n, event);
    }

    /// The Chronicle's account of each slide that came to something.
    pub fn ice_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.s
            .ice
            .slides
            .iter()
            .filter(|s| s.tale.len() >= 2)
            .filter_map(|s| {
                let name = |i: Id| first(&d.people[i].name).to_string();
                let place = d.rooms[s.room].spoken();
                let cited: Vec<u64> = s.tale.iter().map(|(event, _)| *event).collect();
                let story = s.tale.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(" ");
                let &last = cited.last()?;
                let kinds: Vec<&str> = cited.iter().filter_map(|&e| self.s.event(e).map(|e| e.kind.as_str())).collect();
                let headline = if let Some((who, ..)) = s.ash {
                    format!("{} put ash on {}'s slide", name(who), name(s.by))
                } else if kinds.contains(&"slide scraped") {
                    format!("{}'s slide was ashed, and scraped clean again", name(s.by))
                } else if kinds.contains(&"pile-up") {
                    format!("Two in a heap on {}'s slide", name(s.by))
                } else if kinds.contains(&"had a go") {
                    format!("A grown-up had a go on {}'s slide", name(s.by))
                } else if let Some((who, far, _)) = s.best.filter(|b| b.1 >= 8.) {
                    format!("{} went {} standing on the slide in {place}", name(who), metres(far))
                } else {
                    format!("{} made a slide in {place}", name(s.by))
                };
                if !story.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) && !place.to_lowercase().contains(needle) {
                    return None;
                }
                let mut people = vec![s.by];
                for &e in &cited {
                    if let Some(e) = self.s.event(e) {
                        for who in [Some(e.actor), e.peer].into_iter().flatten() {
                            if !people.contains(&who) {
                                people.push(who);
                            }
                        }
                    }
                }
                people.truncate(6);
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                let day = self.s.event(last).map_or(s.made, |e| e.time) / 1440;
                Some(Told {
                    opening: s.event.unwrap_or(cited[0]),
                    last,
                    day,
                    category: "Ice",
                    headline,
                    story: crate::stories::brief(&story, &names),
                    cited,
                    people,
                    rooms: vec![s.room],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "a probe: prints when things happen on seed 42's first slide"]
    fn when_things_happen() {
        let mut sim = Sim::new(42, EVERYONE);
        let mut told = 0;
        for minute in 6 * 1440 + 480..9 * 1440 {
            sim.advance(minute);
            let Some(s) = sim.slides().first() else { continue };
            let here = sim.present[s.room].iter().filter(|&&j| sim.sliding(j)).count();
            if s.tale.len() > told {
                for (_, text) in &s.tale[told..] {
                    let room = &sim.s.data.rooms[s.room];
                    println!("minute {minute} day {} {:02}:{:02} sliders {here} len {:.1} at {} {}: {}", minute / 1440, minute % 1440 / 60, minute % 60, s.length, room.x, room.y, &text[..text.len().min(90)]);
                }
                told = s.tale.len();
            }
        }
    }

    #[test]
    fn a_shine_carries_a_body_further_and_ash_stops_it() {
        // A ten-year-old at a run, on a new strip and on a worn one.
        let new = glide(3.4, friction(0.12, false, 0.));
        let worn = glide(3.4, friction(0.9, false, 0.));
        assert!((3. ..5.).contains(&new), "{new}");
        assert!(worn > new * 2. && worn < LONGEST_METRES, "{worn}");
        // A fresh fall slows it; ash is the end of it.
        assert!(glide(3.4, friction(0.9, true, 0.)) < worn * 0.6);
        assert!(glide(3.4, friction(0.9, false, 1.)) < 1.2);
        // The speed left at the end of the ice and the time to get there
        // are the same motion.
        let mu = friction(0.5, false, 0.);
        let t = seconds_to(4., mu, 6.);
        let covered = 4. * t - 0.5 * mu * G * t * t;
        assert!((covered - 6.).abs() < 0.01, "{covered}");
        assert!((speed_after(4., mu, 6.) - (4. - mu * G * t)).abs() < 0.01);
        assert_eq!(speed_after(2., mu, 50.), 0.);
    }

    #[test]
    fn a_child_keeps_their_feet_more_often_than_their_elders() {
        let child = Slider { legs: 3.4, poise: 0.74 };
        let adult = Slider { legs: 4.0, poise: 0.56 };
        let old = Slider { legs: 2.6, poise: 0.3 };
        let p = |s: Slider| trouble(s, s.legs * 0.9, 0.6);
        assert!(p(child) < 150, "{}", p(child));
        assert!(p(adult) > p(child) + 80, "{}", p(adult));
        assert!(p(old) > p(adult), "{}", p(old));
        // The same child on a faster slide at a faster run is in more of it.
        assert!(trouble(child, 4.4, 1.0) > p(child) + 100);
    }

    #[test]
    fn water_freezes_in_a_cold_snap_and_not_in_summer() {
        let sim = Sim::new(42, 40);
        let thickest = (0..365u64).map(|d| sim.ice_mm_at(d * 1440 + 480, 0.)).fold(0., f64::max);
        assert!(thickest >= 25., "the hardest frost of the year left {thickest} mm");
        assert!(thickest <= 400., "{thickest}");
        assert!((120..290u64).all(|d| sim.ice_mm_at(d * 1440 + 480, 0.) == 0.), "no ice in summer");
        let days = (0..365u64).filter(|d| sim.ice_mm_at(d * 1440 + 480, 0.) >= 10.).count();
        assert!((3..120).contains(&days), "{days} days of ice at sea level");
        // A tarn up the hill has more of it for longer.
        let high = (0..365u64).filter(|d| sim.ice_mm_at(d * 1440 + 480, 400.) >= 10.).count();
        assert!(high > days, "{high} against {days}");
    }

    /// Seed 42's first cold snap leaves a foot of snow on day 5. By the
    /// end of the week a child has made a slide and it has been used.
    #[test]
    fn children_make_a_slide_in_a_cold_snap_and_it_goes_with_the_thaw() {
        let mut sim = Sim::new(42, EVERYONE);
        sim.advance(12 * 1440);
        let slides = sim.slides();
        assert!(!slides.is_empty(), "nobody made a slide in twelve days with a snowstorm in them");
        let s = slides.iter().max_by_key(|s| s.goes).unwrap();
        assert!(sim.is_child(s.by), "{} made it", sim.state().data.people[s.by].name);
        assert!(s.goes >= 10, "{} goes", s.goes);
        assert!(s.length >= NEW_METRES && s.length <= LONGEST_METRES);
        assert!(s.polish > 0.12 || s.ashed());
        let room = &sim.state().data.rooms[s.room];
        assert!(room.outdoor && !room.private, "{}", room.key);
        // Every go was somebody's who had come to slide, and went as far
        // as that speed goes on that ice and no further.
        for g in sim.slide_goes() {
            assert!(g.reached <= g.length + 0.01 && g.reached <= glide(g.speed, g.mu) + 0.01, "{g:?}");
            // A short-legged grown-up's careful first go is under two.
            assert!((1.6..6.).contains(&g.speed), "{g:?}");
            assert_eq!(g.how == How::Skittled, g.into.is_some());
        }
        println!("{} goes, {} m, polish {:.2}, best {:?}", s.goes, s.length, s.polish, s.best);
        for (_, text) in &s.tale {
            println!("{text}");
        }
        sim.advance(40 * 1440);
        if sim.town_snow_cm() < GONE_BELOW_CM {
            assert!(sim.slides().iter().all(|s| s.gone.is_some()), "a slide outlived its snow");
        }
    }
}
