// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Letting the time go by. Held, the control runs the island on until it is
//! let go. Tapped, it opens the dial in the rover's menu (`osd.rs`), set to
//! whatever there is most likely to be to wait for, and the wait then ends by
//! itself. Any control stops it. What goes by in the meantime is the
//! island's own business (`tango_core::game::waiting`).

use crate::osd::{self, Leaf, Tool};
use crate::{CamMode, Play};
use std::time::{Duration, Instant};
use tango_core::game::waiting::TURN;
use tango_core::game::{DAY, DUSK, TIME_RATE, sun_height};
use tango_core::people::Doing;
use tango_core::rover::Controls;
use tango_core::tide;

/// Let go sooner than this it was a tap, s.
const TAP: f32 = 0.3;
/// Seconds it takes to get up to its fastest.
const GATHERS: f32 = 1.4;
/// Island seconds to a real one, at its fastest: an hour in rather over half a second.
const FASTEST: f64 = 6000.0;
/// In Cinema Tango the island is being watched, and no quicker than can be followed.
const WATCHED: f64 = 300.0;
/// It slows as it comes up to the time: this share of what is left, a second.
const EASES: f64 = 4.0;
/// And no slower than this, in island seconds to a real one.
const SLOWEST: f64 = 240.0;
/// The most of a frame the island may take. More than that and the picture
/// would stutter, so on a slow machine a wait takes longer instead.
const SHARE: Duration = Duration::from_millis(22);
/// A visitor this close is worth stopping for, m.
const NEAR: f32 = 12.0;
/// What the dial moves by, island seconds.
const NOTCH: f64 = 1800.0;

#[derive(Default)]
pub struct Waiting {
    pub going: Option<Going>,
    /// Where the dial stands, once it has been touched.
    dial: Option<f64>,
    /// The control is down this frame.
    held: bool,
    /// It was pressed to stop a wait, and does nothing more until it is let go.
    spent: bool,
    /// How long the last wait took to go by, real seconds, and how much did.
    pub last: Option<(f32, f64)>,
}

#[derive(Clone, Copy)]
pub struct Going {
    pub from: f64,
    /// When it ends by itself. Without one it goes on while the control is held.
    pub until: Option<f64>,
    /// What there is to wait for then.
    pub why: Option<&'static str>,
    /// Whoever was on the way over already when it began. The player has
    /// seen them and would sooner wait.
    known: Option<usize>,
    /// Real seconds it has been going.
    t: f32,
    /// Island seconds due that did not make up a whole turn.
    over: f64,
}

/// Something that will happen at a time worth waiting for.
pub fn moments(play: &Play) -> Vec<(f64, &'static str)> {
    let game = &play.game;
    let now = game.clock;
    let next = |minute: f64| now + (minute * 60.0 - now).rem_euclid(DAY);
    let light = |m: i32| sun_height(m as f32) >= DUSK;
    let turns = |rising: bool| (1..1440).find(|&m| light(m) == rising && light(m - 1) != rising).unwrap_or(0) as f64;
    let high = tide::high(tide::next_high(now));
    let low = if high - tide::TURN * 0.5 > now { high - tide::TURN * 0.5 } else { high + tide::TURN * 0.5 };
    let mut all = vec![(next(turns(true)), "FIRST LIGHT"), (next(720.0), "NOON"), (next(turns(false)), "DUSK"), (high, "HIGH WATER"), (low, "LOW WATER")];
    if let Some((at, lands)) = game.ferry_due() {
        all.push((at, if !lands { "FERRY SAILS" } else if game.on_ferry() { "FERRY LANDS" } else { "FERRY COMES IN" }));
    }
    if let Some(at) = game.charged_at() {
        all.push((at, "CHARGED"));
    }
    all.retain(|(at, _)| *at > now + 60.0);
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

/// What the dial comes up at: the thing most likely to be being waited for.
fn usual(play: &Play) -> f64 {
    let all = moments(play);
    let of = |names: &[&str]| all.iter().find(|(_, name)| names.contains(name)).map(|m| m.0);
    let night = (play.game.light() < DUSK).then(|| of(&["FIRST LIGHT"])).flatten();
    of(&["CHARGED"])
        .or(of(&["FERRY LANDS", "FERRY SAILS", "FERRY COMES IN"]))
        .or(night)
        .unwrap_or(((play.game.clock + 3600.0) / NOTCH).ceil() * NOTCH)
}

pub fn target(play: &Play) -> f64 {
    play.wait.dial.filter(|at| *at > play.game.clock + 60.0).unwrap_or_else(|| usual(play))
}

/// What happens at the time on the dial, if it is any of the moments.
pub fn named(play: &Play, at: f64) -> Option<&'static str> {
    moments(play).into_iter().find(|m| (m.0 - at).abs() < 60.0).map(|m| m.1)
}

/// "06:30" for a time on the island's clock, as the clock itself will read then.
pub fn hhmm(clock: f64) -> String {
    tango_core::ferry::hhmm(((clock / 60.0 + 1e-6).floor() as i64).rem_euclid(1440) as f32)
}

/// "2 h 10 min"
pub fn span(seconds: f64) -> String {
    let m = (seconds / 60.0).round() as i64;
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// The dial, half an hour one way or the other.
pub fn turn_dial(play: &mut Play, way: i32) {
    let (at, now) = (target(play) / NOTCH, play.game.clock);
    let to = if way > 0 { at.floor() + 1.0 } else { at.ceil() - 1.0 } * NOTCH;
    play.wait.dial = Some(if to < now + 60.0 { to + NOTCH } else { to.min(now + DAY) });
}

/// Or on to the next thing that happens, or back to the one before.
pub fn turn_moment(play: &mut Play, way: i32) {
    let (at, all) = (target(play), moments(play));
    let to = if way > 0 { all.iter().find(|m| m.0 > at + 60.0).or(all.first()) } else { all.iter().rev().find(|m| m.0 < at - 60.0).or(all.last()) };
    play.wait.dial = to.map(|m| m.0);
}

/// Bring the dial up, afresh.
pub fn show_dial(play: &mut Play) {
    play.wait.dial = None;
    osd::show(play, Tool::Time);
}

fn dialled(play: &Play) -> bool {
    play.osd.open && play.osd.at == Tool::Time && play.osd.leaf == Leaf::About
}

/// Work the tool: the dial first, and with that up, the wait it is set for.
pub fn work(play: &mut Play) {
    if dialled(play) {
        let until = target(play);
        osd::shut(play);
        begin(play, Some(until));
    } else {
        show_dial(play);
    }
}

/// Somebody close by who is coming over with something for the rover.
fn caller(play: &Play) -> Option<usize> {
    let at = play.game.rover.pos;
    play.game.people.iter().position(|p| matches!(p.doing, Doing::ToGift | Doing::ToInvite) && p.pos.distance(at) < NEAR)
}

pub fn begin(play: &mut Play, until: Option<f64>) {
    play.cruise = None;
    play.wait.going = Some(Going { from: play.game.clock, until, why: until.and_then(|at| named(play, at)), known: caller(play), t: 0.0, over: 0.0 });
}

impl Waiting {
    /// It is going by itself, with no hand on the control.
    pub fn set(&self) -> bool {
        self.going.is_some_and(|g| g.until.is_some())
    }

    fn end(&mut self, now: f64) {
        if let Some(g) = self.going.take() {
            self.last = Some((g.t, now - g.from));
        }
    }

    /// A hand has gone back on something. The control that stopped it does
    /// not start another one.
    pub fn stop(&mut self, now: f64) {
        if self.set() {
            self.end(now);
            self.spent = true;
        }
    }
}

/// The control itself, down or not, wherever time can be let go by.
pub fn hands(play: &mut Play, down: bool) {
    play.rate = 1;
    let free = play.game.parked() && play.driver.is_none();
    if !down {
        play.wait.spent = false;
    }
    play.wait.held = down && free && !play.wait.spent;
    if play.wait.held && play.wait.going.is_none() {
        begin(play, None);
    } else if !down && let Some(g) = play.wait.going.filter(|g| g.until.is_none()) {
        play.wait.end(play.game.clock);
        if g.t < TAP && osd::at_the_wheel(play) {
            work(play);
        }
    }
}

/// One frame of it. False if no time is being let go by.
pub fn pass(play: &mut Play, dt: f32) -> bool {
    let held = std::mem::take(&mut play.wait.held);
    let Some(mut g) = play.wait.going else { return false };
    if g.until.is_none() && !held {
        play.wait.end(play.game.clock);
        return false;
    }
    // Somebody has something for the rover, or something has got hold of it.
    let come = caller(play).filter(|who| g.known != Some(*who));
    if come.is_some() || !play.game.parked() {
        let clock = play.game.clock;
        play.wait.end(clock);
        let why = come.map_or("SOMETHING HAS MOVED THE ROVER".to_owned(), |who| format!("{} WANTS YOU", play.game.people[who].name.to_uppercase()));
        play.say(format!("{}  {why}", hhmm(clock)));
        return false;
    }
    g.t += dt;
    let up = ((g.t - TAP) / GATHERS).clamp(0.0, 1.0) as f64;
    let fastest = if play.cam == CamMode::Cinema { WATCHED } else { FASTEST };
    let mut pace = TIME_RATE * (fastest / TIME_RATE).powf(up);
    let left = g.until.map_or(f64::INFINITY, |until| until - play.game.clock);
    pace = pace.min((left * EASES).max(SLOWEST));
    g.over += pace * dt as f64;
    if pace < 4.0 * TIME_RATE {
        // Hardly quicker than life: by the ordinary steps, so it is as smooth.
        play.game.tick(&Controls::default(), (pace / TIME_RATE) as f32 * dt);
        g.over = 0.0;
    } else {
        let start = Instant::now();
        // A playtest has no picture to keep up, and gets the same wait every time.
        while g.over >= TURN && g.until.is_none_or(|until| play.game.clock + TURN < until) && play.game.parked() && caller(play).is_none_or(|who| g.known == Some(who)) {
            play.game.wait_turn();
            g.over -= TURN;
            if play.fixed_dt.is_none() && start.elapsed() > SHARE {
                g.over = 0.0;
            }
        }
    }
    play.wait.going = Some(g);
    if let Some(until) = g.until.filter(|until| play.game.clock + 2.0 * TURN >= *until) {
        play.game.wait_out(until);
        play.wait.end(play.game.clock);
        play.say(g.why.map_or_else(|| hhmm(until), |why| format!("{}  {why}", hhmm(until))));
    }
    true
}
