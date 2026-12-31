// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Neighbours who come across one another. If either knows something the
//! other does not (`news`), they stop and tell it, whether they were passing
//! on the road or sat side by side. Otherwise a nod will do, or nothing at
//! all. What was told is known to both afterwards. It is only ever a layer
//! over what they were doing: anything that wants them, a parcel, a shower, a rover on its
//! side, ends it.

use super::news::{self, News};
use super::*;

/// How near two people pass before either says anything, m.
const HAIL: f32 = 2.5;
/// How near two who are staying put have to be to talk, m.
const EARSHOT: f32 = 3.1;
/// One of them has the floor for about this long, s.
const TURN: f32 = 3.2;
/// One piece of news takes this many turns: told, asked about, gone into, let go.
const BEATS: u32 = 4;
/// And so this long, s.
const TELLING: f32 = BEATS as f32 * TURN + 0.4;
const PUNCHLINE: f32 = (BEATS - 1) as f32 * TURN;
const LAUGH: f32 = 2.0;
/// A nod lasts this long, s, and is enough for so long, island seconds.
const NOD: f32 = 1.6;
const NODDED: f64 = 5400.0;
/// A breath between one piece of news and the next, island seconds.
const BREATH: f64 = 240.0;
/// Stopped for a word on the way somewhere, nobody stops for another for
/// this long, island seconds.
const ONCE: f64 = 3600.0;
/// It happened near enough for anybody to see where, m: no pointing.
const HERE: f32 = 4.0;

/// A word, or a proper stop, with somebody.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Talk {
    pub with: usize,
    /// Seconds so far.
    pub t: f32,
    /// What is being told. Nothing is only a nod on the way by, and nobody breaks step for it.
    pub tale: Option<News>,
    /// This is the one telling it.
    pub mine: bool,
}

impl Talk {
    /// Only a nod.
    pub fn passing(&self) -> bool {
        self.tale.is_none()
    }

    fn lasts(&self) -> f32 {
        if self.passing() { NOD } else { TELLING }
    }

    /// Where they have got to with it.
    pub fn beat(&self) -> u32 {
        (self.t / TURN) as u32
    }

    /// Seconds into this turn, including any laughter before the reply.
    pub fn turn_time(&self) -> f32 {
        self.t - self.beat() as f32 * TURN
    }

    /// Who has the floor. Both fall quiet for a moment before they part.
    pub fn speaking(&self) -> bool {
        !self.passing() && self.beat() < BEATS && !self.punchline() && self.beat().is_multiple_of(2) == self.mine
    }

    // The listener's last turn starts with a laugh instead of words.
    fn punchline(&self) -> bool {
        (PUNCHLINE..PUNCHLINE + LAUGH).contains(&self.t) && self.tale.is_some_and(|n| n.deed.comic())
    }

    /// Progress through one's own laugh. The teller catches it a beat later.
    pub fn laugh(&self) -> Option<f32> {
        if !self.punchline() {
            return None;
        }
        let delay = if self.mine { 0.32 } else { 0.0 };
        let elapsed = self.t - PUNCHLINE - delay;
        (elapsed >= 0.0).then_some(elapsed / (LAUGH - delay))
    }

    pub fn laughing(&self) -> bool {
        self.laugh().is_some()
    }

    /// Where it happened, while the one shows it and then the other looks.
    fn over_there(&self) -> Option<Vec3> {
        let when = if self.mine { 0.7..2.6 } else { 1.3..3.0 };
        self.tale.filter(|_| when.contains(&self.t)).map(|n| n.at)
    }

    /// Time for a look at whatever is going on nearby.
    fn idle(&self) -> bool {
        self.beat() == BEATS - 1 && !self.punchline() && !self.speaking()
    }
}

impl Resident {
    /// Where they are pointing, to show somebody where it was.
    pub fn points(&self) -> Option<Vec3> {
        if let Doing::Showing(t) = self.doing {
            return self.show.filter(|_| (SHOWS.0..SHOWS.1).contains(&t));
        }
        if self.plea.is_some() {
            return self.pleads();
        }
        let at = self.talk.filter(|t| t.mine)?.over_there()?;
        (self.gaze == Some(at)).then_some(at)
    }
}

/// Out, unhurried, and with nothing in particular calling them away.
fn easy(p: &Resident) -> bool {
    p.free() && p.plea.is_none() && p.job.is_none() && !p.sheltering && !p.called_out && p.body.is_none()
}

/// Somewhere to be for a while, rather than on the way there.
fn staying(p: &Resident) -> bool {
    matches!(p.doing, Doing::At(_))
}

fn walled_off(world: &World, a: &Resident, b: &Resident) -> bool {
    [0.3, 0.5, 0.7].into_iter().any(|f| {
        let q = a.pos.lerp(b.pos, f) + Vec3::Y * 1.3;
        world.obstacles_near(q.x, q.z).any(|o| {
            let l = o.to_local(q).abs();
            l.x < o.half.x && l.y < o.half.y && l.z < o.half.z
        })
    })
}

/// Where somebody's eyes are, near enough.
pub(super) fn face(p: &Resident) -> Vec3 {
    if let Some(body) = p.sat(0.0) {
        return body.head();
    }
    p.pos + Vec3::Y * p.build.height * (0.92 - 0.3 * p.crouch)
}

/// These two begin on this, or nod. They have nothing more to say to one another until `rest`
/// after the end of it, island seconds. The end is what comes back.
fn open(people: &mut [Resident], i: usize, k: usize, tale: Option<News>, mine: bool, rest: f64, clock: f64) -> f64 {
    // The one who comes first in the list keeps count for both.
    let (i, k, mine) = if i < k { (i, k, mine) } else { (k, i, !mine) };
    let talk = Talk { with: k, t: 0.0, tale, mine };
    let ends = clock + talk.lasts() as f64 * crate::game::TIME_RATE;
    people[i].spoke.retain(|&(w, t)| w != k && t > clock);
    people[i].spoke.push((k, ends + rest));
    people[i].talk = Some(talk);
    people[k].talk = Some(Talk { with: i, mine: !mine, ..talk });
    ends
}

/// Somebody has come on purpose to say this, or to hear it, whether or not it turns out
/// to be news to the other.
pub(crate) fn begin(people: &mut [Resident], teller: usize, to: usize, tale: News, clock: f64) {
    open(people, teller, to, Some(tale), true, BREATH, clock);
}

/// Whether either of them has anything left to tell the other.
pub(crate) fn more(people: &[Resident], i: usize, k: usize, clock: f64) -> bool {
    let (a, b) = (&people[i], &people[k]);
    news::tell(i, a, k, b, clock).is_some() || news::tell(k, b, i, a, clock).is_some()
}

/// Carry on the conversations of everybody whose turn it is, and let new
/// ones start.
pub(super) fn step(people: &mut [Resident], world: &World, clock: f64) {
    for i in 0..people.len() {
        let dt = people[i].turn.lives;
        if dt == 0.0 {
            continue;
        }
        let Some(mut talk) = people[i].talk else { continue };
        let k = talk.with;
        let both = people.get(k).is_some_and(|q| q.talk.is_some_and(|t| t.with == i));
        let ok = both && easy(&people[i]) && easy(&people[k]) && people[i].pos.distance(people[k].pos) < EARSHOT + 1.4;
        let before = (talk.t / TURN) as u32;
        talk.t += dt;
        if !ok || talk.t >= talk.lasts() {
            // Told to the end, it is known to both.
            if let Some(tale) = talk.tale.filter(|_| ok) {
                let to = if talk.mine { k } else { i };
                people[to].news.learn(tale);
                people[i].news.had_word(k, clock);
                people[k].news.had_word(i, clock);
            }
            // Whichever of them comes first in the list sees it out for both.
            for (a, b) in [(i, k), (k, i)] {
                let Some(p) = people.get_mut(a) else { continue };
                if p.talk.is_some_and(|t| t.with == b) {
                    p.talk = None;
                    if ok && !talk.passing() && !staying(p) {
                        p.wave = p.wave.max(1.1);
                    }
                }
            }
            continue;
        }
        // Nodding along to somebody else's story.
        let turn = (talk.t / TURN) as u32;
        if turn != before && turn < BEATS && !talk.passing() && !talk.speaking() && !talk.punchline() {
            people[i].nod = 1.4;
        }
        people[i].talk = Some(talk);
    }
    for (i, k) in room::pairs(people, EARSHOT) {
        let (a, b) = (&people[i], &people[k]);
        let apart = a.pos.distance(b.pos);
        let settled = staying(a) && staying(b);
        if a.talk.is_some() || b.talk.is_some() || !easy(a) || !easy(b) || apart > if settled { EARSHOT } else { HAIL } {
            continue;
        }
        if a.spoke.iter().any(|&(w, until)| w == k && until > clock) || walled_off(world, a, b) {
            continue;
        }
        // Whoever has the fresher news tells it. Somebody who has
        // stopped for one neighbour already goes by with a nod.
        let hurried = !settled && [a, b].iter().any(|p| !staying(p) && p.held_up > clock);
        let (yours, theirs) = (news::tell(i, a, k, b, clock), news::tell(k, b, i, a, clock));
        let when = |n: Option<News>| n.map_or(f64::MIN, |n| n.when);
        let mine = when(yours) >= when(theirs);
        let some = if mine { yours } else { theirs };
        let tale = some.filter(|_| !hurried);
        let passing = tale.is_none();
        if passing && settled {
            continue;
        }
        let ends = open(people, i, k, tale, mine, if some.is_some() { BREATH } else { NODDED }, clock);
        if !passing {
            for who in [i, k] {
                if !staying(&people[who]) {
                    people[who].held_up = ends + ONCE;
                }
            }
        }
        if passing {
            people[i].nod = 1.4;
            people[k].nod = 1.4;
        }
    }
}

/// Look at whoever they are talking to, with a glance now and then at a
/// rover that has stopped by. `rover` is where it is, if it is near.
pub(super) fn attend(p: &mut Resident, other: Option<Vec3>, rover: Option<Vec3>) {
    let Some(talk) = p.talk else { return };
    if p.wave > 0.0 && rover.is_some() {
        return;
    }
    p.gaze = match rover {
        Some(at) if talk.idle() => Some(at),
        _ => talk.over_there().filter(|at| at.distance(p.pos) > HERE).or(other),
    };
}

/// Stopped for a word: come to a stand and turn to them.
pub(super) fn hold(p: &mut Resident, other: Option<Vec3>, dt: f32) -> bool {
    if p.talk.is_none_or(|t| t.passing()) {
        return false;
    }
    let Some(at) = other else {
        return false;
    };
    p.speed = (p.speed - 5.0 * dt).max(0.0);
    p.turn(heading_to(at.xz() - p.at()), dt * 0.8);
    true
}
