// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What somebody's face is doing, and why. The game says what is happening
//! to them; `mood` puts a name to how that feels, and `Look::wearing` is how
//! this particular face wears it. Nobody goes about grinning: left alone, a
//! face goes back to its own way of sitting.

use bevy::prelude::*;
use tango_core::people::pantry::{LINE, Word};
use tango_core::people::{Act, Build, Doing, Resident};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    /// Nothing in particular: their own face.
    Rest,
    /// Something has their eye.
    Curious,
    /// Pleased to see you.
    Warm,
    /// It came! Eyes shut with it.
    Delighted,
    /// Just been hit by a small vehicle.
    Shocked,
    /// It went through the wall.
    Cross,
    /// All their weight in it.
    Straining,
    /// Close work.
    Intent,
    /// No idea. Why ask me.
    Doubtful,
    /// Rain in the face, or a long day.
    Glum,
    /// Pulling the worst face they can.
    Gurning,
    /// Running, for the fun of it.
    Wild,
    /// In the middle of a word.
    Telling,
}

pub const ALL: [(&str, Mood); 13] = [
    ("rest", Mood::Rest),
    ("curious", Mood::Curious),
    ("warm", Mood::Warm),
    ("delighted", Mood::Delighted),
    ("shocked", Mood::Shocked),
    ("cross", Mood::Cross),
    ("straining", Mood::Straining),
    ("intent", Mood::Intent),
    ("doubtful", Mood::Doubtful),
    ("glum", Mood::Glum),
    ("gurning", Mood::Gurning),
    ("wild", Mood::Wild),
    ("telling", Mood::Telling),
];

pub fn mood(p: &Resident) -> Mood {
    match p.doing {
        Doing::Reeling(_) => return Mood::Shocked,
        // The landing knocks the breath out of them; then they think about it.
        Doing::Sprawled(t) if t < 1.1 => return Mood::Shocked,
        Doing::Scattering(_) | Doing::Racing(_) => return Mood::Wild,
        // About to go, and knows it; or going, and going fast.
        Doing::Sledding(_) if p.ride().is_some_and(|r| r.slip > 0.35) => return Mood::Shocked,
        Doing::Sledding(_) => return if p.ride().is_some_and(|r| r.pace > 1.6) { Mood::Wild } else { Mood::Delighted },
        Doing::Boarding(_) => return Mood::Straining,
        // Out in the air with somebody else doing the driving.
        Doing::Aboard if !p.drives && p.brolly.is_none() => return Mood::Warm,
        Doing::Roping(_) => return Mood::Intent,
        Doing::Thanking(_) | Doing::Inviting(_) => return Mood::Delighted,
        Doing::Asking(t) => return asking(p, t),
        Doing::Indoors if let Some(f) = p.fright() => return match (p.startled(), f.lens) {
            (true, _) => Mood::Shocked,
            // You did not see this. Did you.
            (_, true) => Mood::Warm,
            _ if p.act() == Some(Act::Nibble) => Mood::Glum,
            _ => Mood::Doubtful,
        },
        Doing::Cheering(_) => return Mood::Delighted,
        Doing::Wrestling(t) => return if t < 0.7 { Mood::Shocked } else { Mood::Straining },
        Doing::Shielding(_) => return Mood::Warm,
        Doing::Puffing(_) if p.brolly.is_some() => return if p.wave > 0.0 { Mood::Delighted } else { Mood::Straining },
        Doing::Fumbling(_) => return Mood::Shocked,
        Doing::Chasing => return if p.speed > 1.2 { Mood::Shocked } else { Mood::Glum },
        Doing::Scooping(_) => return Mood::Straining,
        Doing::Puffing(_) if p.wave > 0.0 => return Mood::Delighted,
        Doing::Puffing(_) if p.basket.is_none() => return Mood::Glum,
        Doing::Puffing(_) => return Mood::Straining,
        Doing::Choosing(_) => return Mood::Intent,
        Doing::Kicking(_) => return Mood::Straining,
        Doing::Football if p.shrug <= 0.0 => return if p.speed > 1.5 { Mood::Intent } else { Mood::Warm },
        Doing::Showing(_) => return Mood::Warm,
        // Up to the neck in it.
        Doing::Soaking(_) if p.shrug <= 0.0 => return Mood::Warm,
        // That is better.
        Doing::SeeingOff(t) if t > 1.6 => return Mood::Warm,
        Doing::Righting(_) | Doing::Pushing(_) | Doing::Bracing(_) | Doing::Hoisting(_) | Doing::Dumping(_) => return Mood::Straining,
        Doing::Peering(t) => return if t > 1.4 && (t - 1.4).rem_euclid(3.4) < 2.1 { Mood::Gurning } else { Mood::Curious },
        _ => {}
    }
    if p.cross > 0.0 {
        return Mood::Cross;
    }
    // Up telling the whole pub something, or laughing at it: or at what has
    // just become of a rover.
    if p.merry() {
        return Mood::Delighted;
    }
    // Not cross any more, and not friends either.
    if p.shrug > 0.0 || p.sour() && p.gaze.is_some() && p.talk.is_none() {
        return Mood::Doubtful;
    }
    if let Some(talk) = p.talk.filter(|t| !t.passing) {
        // Words come and go in the jaw; whoever is listening just looks pleased.
        return match (talk.laughing(), talk.speaking()) {
            (true, _) => Mood::Delighted,
            (_, true) if (talk.t * 6.3).sin() + (talk.t * 3.7).sin() > 0.0 => Mood::Telling,
            _ => Mood::Warm,
        };
    }
    if let Some(tale) = p.tale().filter(|_| p.telling()) {
        return if (tale.t * 6.3).sin() + (tale.t * 3.7).sin() > 0.0 { Mood::Telling } else { Mood::Warm };
    }
    if p.wave > 0.0 || p.nod > 0.0 || p.out_for_the_evening() && p.act().is_some() {
        return Mood::Warm;
    }
    match p.act().filter(|_| p.room.is_some()) {
        Some(Act::Dance | Act::Play) => return Mood::Delighted,
        Some(Act::Cook | Act::Read) if p.gaze.is_none() => return Mood::Intent,
        Some(_) if p.gaze.is_none() => return Mood::Warm,
        _ => {}
    }
    match p.doing {
        Doing::Lifting(_) | Doing::Setting(_) | Doing::Gifting(_) | Doing::Charging(_) => Mood::Intent,
        Doing::At(Act::Tinker | Act::Mend | Act::Paint | Act::Sand | Act::Listen) if p.gaze.is_none() => Mood::Intent,
        _ if p.sheltering => Mood::Glum,
        _ if p.gaze.is_some() => Mood::Curious,
        _ => Mood::Rest,
    }
}

/// Having something out with the rover about a pie.
fn asking(p: &Resident, t: f32) -> Mood {
    let word = (t * 6.3).sin() + (t * 3.7).sin() > 0.0 && t < LINE;
    match p.word {
        Some(Word::Sore(_)) => Mood::Cross,
        Some(Word::Quiz(_)) if t > LINE => Mood::Curious,
        Some(Word::Quiz(_)) if !word => Mood::Doubtful,
        Some(Word::Answered(_, true)) => Mood::Doubtful,
        Some(Word::Answered(_, false)) => Mood::Delighted,
        _ if word => Mood::Telling,
        _ => Mood::Warm,
    }
}

/// Everything about a face that moves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    /// How far the upper lid is up: 0 shut, 1 open, more is startled.
    pub open: f32,
    /// How far the lower lid is pushed up.
    pub squint: f32,
    /// Brows down to the nose (positive, cross) or up in the middle (worried).
    pub slant: f32,
    /// Which way shut eyes curve: 0 asleep, 1 laughing.
    pub joy: f32,
    pub brow: f32,
    /// How much further one brow is up than the other.
    pub wry: f32,
    pub pupil: f32,
    /// Radians the jaw hangs open.
    pub jaw: f32,
    /// Corners of the mouth, -1 down to 1 up.
    pub curl: f32,
    /// Ears: 1 pricked, 0 easy, -1 laid right back.
    pub ears: f32,
}

impl Look {
    /// How this person looks with nothing going on.
    pub fn own(b: &Build) -> Look {
        Look { open: 1.0 - 0.5 * b.lids, squint: 0.12 * b.lids, slant: 0.0, joy: 0.0, brow: 0.0, wry: b.face.wry, pupil: 1.0, jaw: 0.0, curl: b.face.rest, ears: 0.15 - 0.3 * b.lids }
    }

    pub fn wearing(b: &Build, mood: Mood) -> Look {
        let own = Look::own(b);
        match mood {
            Mood::Rest => own,
            // One lid lifts. The sleepiest of them only get so far.
            Mood::Curious => Look { open: own.open + 0.22 * (1.2 - own.open), brow: 0.35, pupil: 1.18, ears: 1.0, ..own },
            Mood::Warm => Look { squint: 0.45, slant: -0.12, brow: 0.3, wry: own.wry * 0.4, pupil: 1.2, jaw: 0.1, curl: 0.55 + 0.45 * own.curl.max(0.0), ears: 0.5, ..own },
            Mood::Telling => Look { squint: 0.25, slant: -0.1, brow: 0.5, wry: own.wry * 0.6, pupil: 1.1, jaw: 0.34, curl: 0.35 + 0.4 * own.curl.max(0.0), ears: 0.7, ..own },
            Mood::Delighted => Look { open: 0.0, squint: 1.0, slant: -0.1, joy: 1.0, brow: 0.6, wry: 0.0, jaw: 0.3, curl: 1.0, ears: 0.7, ..own },
            Mood::Shocked => Look { open: 1.25, squint: 0.0, slant: -0.35, joy: 0.0, brow: 1.0, wry: 0.0, pupil: 0.45, jaw: 0.42, curl: -0.35, ears: -0.8 },
            Mood::Cross => Look { open: 0.72, squint: 0.4, slant: 0.95, brow: -0.35, wry: 0.0, pupil: 0.7, curl: -0.75, ears: -1.0, ..own },
            Mood::Straining => Look { open: 0.3, squint: 0.6, slant: 0.6, joy: 0.3, brow: -0.3, wry: 0.0, jaw: 0.12, curl: -0.4, ears: -0.6, ..own },
            Mood::Intent => Look { open: own.open * 0.82, squint: 0.35, slant: 0.3, brow: -0.15, curl: own.curl * 0.4 - 0.1, ears: 0.35, ..own },
            Mood::Doubtful => Look { open: own.open * 0.75, squint: 0.2, slant: -0.2, brow: 0.45, wry: own.wry.max(0.9), curl: -0.45, ears: -0.35, ..own },
            Mood::Glum => Look { open: own.open * 0.7, squint: 0.3, slant: -0.4, brow: 0.0, curl: -0.4, ears: -0.75, ..own },
            Mood::Gurning => Look { open: 0.0, squint: 1.0, slant: 0.7, joy: 0.75, brow: -0.2, wry: 0.0, jaw: 0.4, curl: 0.8, ears: -0.4, ..own },
            Mood::Wild => Look { open: 1.15, squint: 0.15, slant: 0.1, brow: 0.7, wry: 0.0, pupil: 1.1, jaw: 0.36, curl: 1.0, ears: -0.2, ..own },
        }
    }

    /// Part of the way from this to that: lids go first, ears come after.
    pub fn towards(self, to: Look, dt: f32) -> Look {
        let ease = |a: f32, b: f32, rate: f32| {
            let next = a + (b - a) * (1.0 - (-rate * dt).exp());
            if (next - b).abs() < 2e-3 { b } else { next }
        };
        Look {
            open: ease(self.open, to.open, 16.0),
            squint: ease(self.squint, to.squint, 13.0),
            slant: ease(self.slant, to.slant, 11.0),
            // Shut eyes only ever turn over while they are shut or opening.
            joy: ease(self.joy, to.joy, 20.0),
            brow: ease(self.brow, to.brow, 11.0),
            wry: ease(self.wry, to.wry, 7.0),
            pupil: ease(self.pupil, to.pupil, 6.0),
            jaw: ease(self.jaw, to.jaw, 13.0),
            curl: ease(self.curl, to.curl, 9.0),
            ears: ease(self.ears, to.ears, 7.0),
        }
    }
}

/// How far a blink has the lids down at `t` seconds, 0 to 1. Everybody
/// blinks to their own time, now and then twice.
pub fn blink(t: f32, who: usize) -> f32 {
    let beat = 3.1 + 0.37 * (who % 7) as f32;
    let n = (t / beat).floor();
    let h = ((n * 12.9898 + who as f32 * 78.233).sin() * 43758.547).rem_euclid(1.0);
    let since = t - n * beat - h * (beat - 0.8);
    let lid = |s: f32| if s < 0.0 { 0.0 } else if s < 0.07 { s / 0.07 } else { (1.0 - (s - 0.1) / 0.13).clamp(0.0, 1.0) };
    lid(since).max(if h > 0.78 { lid(since - 0.3) } else { 0.0 })
}

/// Where the eyes have gone while the head catches up, in eye widths:
/// ahead of a turn, and wandering a little when there is nothing to see.
pub fn glance(p: &Resident, t: f32, who: usize, left: Vec2) -> Vec2 {
    if p.gaze.is_some() {
        return Vec2::new(left.x * 0.7, left.y * 0.6).clamp(Vec2::new(-0.42, -0.24), Vec2::new(0.42, 0.24));
    }
    // Held, then moved on all at once, the way eyes go.
    let n = (t / 1.7 + who as f32 * 0.37).floor();
    let r = |salt: f32| ((n * 41.17 + who as f32 * 17.3 + salt).sin() * 9631.17).rem_euclid(1.0) - 0.5;
    Vec2::new(r(0.0) * 0.45, r(5.1) * 0.16 - 0.03)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_answers_what_happens_and_then_goes_back_to_its_own() {
        let game = tango_core::game::Game::new(42);
        let mut p = game.people[tango_core::island::TOVE].clone();
        p.gaze = None;
        p.wave = 0.0;
        p.doing = Doing::At(Act::Stand);
        assert_eq!(mood(&p), Mood::Rest);
        p.wave = 1.0;
        assert_eq!(mood(&p), Mood::Warm);
        // A shove outranks a wave, and so does a hole in the wall.
        p.cross = 1.0;
        assert_eq!(mood(&p), Mood::Cross);
        p.doing = Doing::Reeling(0.1);
        assert_eq!(mood(&p), Mood::Shocked);

        let own = Look::own(&p.build);
        let mut now = own;
        for _ in 0..30 {
            now = now.towards(Look::wearing(&p.build, Mood::Shocked), 1.0 / 60.0);
        }
        assert!(now.open > own.open + 0.3 && now.jaw > 0.3, "half a second on, still {now:?}");
        for _ in 0..240 {
            now = now.towards(own, 1.0 / 60.0);
        }
        assert_eq!(now, own);
    }

    #[test]
    fn nobody_blinks_in_step_and_eyes_are_mostly_open() {
        let shut = |who| (0..6000).filter(|i| blink(*i as f32 * 0.01, who) > 0.5).count();
        for who in 0..9 {
            assert!((100..600).contains(&shut(who)), "{who}: {}", shut(who));
        }
        let both = (0..6000).filter(|i| blink(*i as f32 * 0.01, 0) > 0.5 && blink(*i as f32 * 0.01, 1) > 0.5).count();
        assert!(both < 100);
    }
}
