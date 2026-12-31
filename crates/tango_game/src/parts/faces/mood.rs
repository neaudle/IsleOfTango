// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What somebody's face is doing, and why. The game says what is happening
//! to them; `mood` puts a name to how that feels, and `Look::wearing` is how
//! this particular face wears it. Nobody goes about grinning: left alone, a
//! face goes back to its own way of sitting.

use super::sculpt::ease;
use bevy::prelude::*;
use tango_core::fishing::Stage;
use tango_core::people::ask::Beat;
use tango_core::people::news::Deed;
use tango_core::people::{Act, Build, Doing, Resident, Talk};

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
    /// The ground, all at once: eyes screwed up.
    Winded,
    /// Sat there while the island stops going round.
    Dazed,
    /// On their feet again, and they know whose fault it was.
    Cross,
    /// All their weight in it.
    Straining,
    /// Close work.
    Intent,
    /// No idea. Why ask me.
    Doubtful,
    /// Rain in the face, or a long day.
    Glum,
    /// Has the floor.
    Telling,
    /// Had the floor, until somebody yawned.
    Unimpressed,
    /// See `people_view::yawn`: this is only how it ends.
    Yawning,
    /// Feet in hot water. Nothing else matters much.
    Blissful,
}

pub fn mood(p: &Resident) -> Mood {
    match p.doing {
        // Making way is a start, and then a look.
        Doing::Reeling(t) if t > 0.3 && p.stepping_aside() => return Mood::Doubtful,
        Doing::Reeling(_) => return Mood::Shocked,
        // The landing knocks the breath out of them; then they think about it.
        Doing::Sprawled(t) if t < 0.45 => return Mood::Winded,
        Doing::Sprawled(t) if t < 2.2 => return Mood::Dazed,
        // Children bounce. With nobody to blame there is only the embarrassment.
        Doing::Sprawled(_) | Doing::Rising(_) if p.young => return Mood::Warm,
        Doing::Sprawled(_) | Doing::Rising(_) if p.body.as_ref().is_some_and(|b| b.blames()) => return Mood::Cross,
        Doing::Sprawled(_) | Doing::Rising(_) => return Mood::Doubtful,
        Doing::Asking(_) if p.beat() == Some(Beat::Look) => return Mood::Curious,
        Doing::Asking(_) if p.laughs().is_some() => return Mood::Delighted,
        Doing::Asking(_) if p.shrug <= 0.0 => return if p.beat().is_some() { Mood::Telling } else { Mood::Warm },
        Doing::Thanking(_) => return Mood::Delighted,
        Doing::Cheering(_) => return Mood::Delighted,
        // It cannot have. It has.
        Doing::Sunk(t) => return if t < 0.62 { Mood::Shocked } else if (1.1..2.0).contains(&t) { Mood::Winded } else { Mood::Glum },
        Doing::Wrestling(t) => return if t < 0.7 { Mood::Shocked } else { Mood::Straining },
        Doing::Puffing(_) if p.brolly.is_some() => return if p.wave > 0.0 { Mood::Delighted } else { Mood::Straining },
        Doing::Riding => {
            return match p.lift().map(|r| (r.strain(), r.pace())) {
                Some((strain, _)) if strain > 0.3 => Mood::Shocked,
                Some((strain, _)) if strain > 0.08 => Mood::Straining,
                Some((_, pace)) if p.young && pace > 4.0 => Mood::Delighted,
                Some((_, pace)) if pace > 1.0 => Mood::Warm,
                _ => Mood::Rest,
            };
        }
        Doing::Swinging => {
            let pace = p.body.as_ref().map_or(0.0, |b| b.pace().length());
            return match () {
                _ if pace > 6.6 => Mood::Shocked,
                _ if p.laughs().is_some() || pace > if p.young { 2.4 } else { 3.6 } => Mood::Delighted,
                _ => Mood::Warm,
            };
        }
        Doing::Fumbling(_) => return Mood::Shocked,
        Doing::Chasing => return if p.speed > 1.2 { Mood::Shocked } else { Mood::Glum },
        Doing::Scooping(_) => return Mood::Straining,
        Doing::Puffing(_) if p.wave > 0.0 => return Mood::Delighted,
        Doing::Puffing(_) => return Mood::Glum,
        Doing::Kicking(_) => return Mood::Straining,
        Doing::Football if p.shrug <= 0.0 => return if p.speed > 1.5 { Mood::Intent } else { Mood::Warm },
        Doing::Boating if p.rod.is_some_and(|r| !matches!(r.stage, Stage::Slung | Stage::Casting | Stage::Waiting)) => {
            return match p.rod.map(|r| (r.stage, r.t, r.bend)) {
                // Something is there.
                Some((Stage::Playing, t, _)) if t < 0.6 => Mood::Shocked,
                Some((Stage::Playing, _, bend)) => if bend > 0.5 { Mood::Straining } else { Mood::Intent },
                Some((Stage::Landing, ..)) => Mood::Delighted,
                Some((Stage::Lost, t, _)) if t < 0.5 => Mood::Shocked,
                _ => Mood::Glum,
            };
        }
        // That is better.
        Doing::Righting(_) | Doing::Pushing(_) => return Mood::Straining,
        _ => {}
    }
    if p.yawning().is_some() {
        return Mood::Yawning;
    }
    if p.miffed() {
        return Mood::Unimpressed;
    }
    if p.shrug > 0.0 {
        return Mood::Doubtful;
    }
    if p.laughs().is_some() {
        return Mood::Delighted;
    }
    if let Some(talk) = p.talk.filter(|t| !t.passing()) {
        if talk.laughing() {
            return Mood::Delighted;
        }
        if talk.speaking() {
            return Mood::Telling;
        }
        return match talk.tale.map(|n| n.deed) {
            Some(Deed::Knocked | Deed::Broken) => Mood::Doubtful,
            Some(deed) if deed.comic() && !talk.mine => Mood::Curious,
            _ => Mood::Warm,
        };
    }
    if p.wave > 0.0 || p.nod > 0.0 {
        return Mood::Warm;
    }
    match p.doing {
        Doing::At(Act::Soak) if p.crouch > 0.85 => Mood::Blissful,
        // With their eyes open: that is what they came for.
        Doing::At(Act::View | Act::Table | Act::Bench) if p.crouch > 0.85 => Mood::Warm,
        Doing::Lifting(_) | Doing::Setting(_) => Mood::Intent,
        _ if p.sheltering => Mood::Glum,
        _ if p.gaze.is_some() && p.wary() => Mood::Doubtful,
        _ if p.gaze.is_some() => Mood::Curious,
        _ => Mood::Rest,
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
    /// Which way shut eyes curve: 0 asleep, 1 laughing. `SCREWED`, they are
    /// not lids any more but two strokes drawn to a point.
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
        Look { open: 1.0 - 0.72 * b.lids, squint: 0.2 * b.lids, slant: 0.0, joy: 0.0, brow: 0.0, wry: b.face.wry, pupil: 1.0, jaw: 0.0, curl: b.face.rest, ears: 0.15 - 0.3 * b.lids }
    }

    pub fn wearing(b: &Build, mood: Mood) -> Look {
        let own = Look::own(b);
        match mood {
            Mood::Rest => own,
            // One lid lifts. The sleepiest of them only get so far.
            Mood::Curious => Look { open: own.open + 0.22 * (1.2 - own.open), brow: 0.35, pupil: 1.18, ears: 1.0, ..own },
            Mood::Warm => Look { squint: 0.45, slant: -0.12, brow: 0.3, wry: own.wry * 0.4, pupil: 1.2, jaw: 0.1, curl: 0.55 + 0.45 * own.curl.max(0.0), ears: 0.5, ..own },
            Mood::Telling => Look { squint: 0.25, slant: -0.1, brow: 0.5, wry: own.wry * 0.6, pupil: 1.1, curl: 0.35 + 0.4 * own.curl.max(0.0), ears: 0.7, ..own },
            Mood::Delighted => Look { open: 0.0, squint: 1.0, slant: -0.1, joy: 1.0, brow: 0.6, wry: 0.0, jaw: 0.3, curl: 1.0, ears: 0.7, ..own },
            Mood::Shocked => Look { open: 1.25, squint: 0.0, slant: -0.35, joy: 0.0, brow: 1.0, wry: 0.0, pupil: 0.2, jaw: 0.42, curl: -0.35, ears: -0.8 },
            Mood::Winded => Look { open: 0.0, squint: 1.0, slant: 0.5, joy: SCREWED, brow: -0.3, wry: 0.0, pupil: 0.45, jaw: 0.34, curl: -0.6, ears: -1.0 },
            // One eye further open than the other, and neither on anything.
            Mood::Dazed => Look { open: 0.62, squint: 0.1, slant: -0.3, joy: 0.0, brow: 0.3, wry: 2.6, pupil: 0.45, jaw: 0.2, curl: -0.15, ears: -0.6 },
            Mood::Cross => Look { open: 0.42, squint: 0.35, slant: 0.75, joy: 0.0, brow: -0.35, wry: 0.3, pupil: 0.75, jaw: 0.0, curl: -0.8, ears: -0.5 },
            Mood::Straining => Look { open: 0.3, squint: 0.6, slant: 0.6, joy: 0.3, brow: -0.3, wry: 0.0, jaw: 0.12, curl: -0.4, ears: -0.6, ..own },
            Mood::Intent => Look { open: own.open * 0.82, squint: 0.35, slant: 0.3, brow: -0.15, curl: own.curl * 0.4 - 0.1, ears: 0.35, ..own },
            Mood::Doubtful => Look { open: own.open * 0.75, squint: 0.2, slant: -0.2, brow: 0.45, wry: own.wry.max(0.9), curl: -0.45, ears: -0.35, ..own },
            // Not a muscle more than it takes.
            Mood::Unimpressed => Look { open: 0.36, squint: 0.1, slant: 0.0, brow: -0.2, wry: 0.0, pupil: 0.7, jaw: 0.0, curl: -0.15, ears: -0.3, ..own },
            Mood::Yawning => Look { open: 0.4 * own.open, squint: 0.3, slant: -0.25, brow: 0.35, curl: 0.1, ears: -0.2, ..own },
            Mood::Blissful => Look { open: 0.0, squint: 0.35, slant: -0.3, joy: 0.75, brow: 0.45, wry: own.wry * 0.5, jaw: 0.0, curl: 0.7, ears: -0.35, ..own },
            Mood::Glum => Look { open: own.open * 0.7, squint: 0.3, slant: -0.4, brow: 0.0, curl: -0.4, ears: -0.75, ..own },
        }
    }

    /// Legs out and eyes squeezed shut through the rush forward. Catch
    /// sight of the bay just before the ropes turn, then brace coming back.
    pub fn swinging(mut self, angle: f32, rate: f32, reach: f32, young: bool) -> Look {
        let keen = ease(0.1, if young { 0.32 } else { 0.46 }, reach);
        let high = keen * ease(0.7, 0.94, angle / reach.max(0.1));
        let rush = (1.0 - high) * keen * ease(0.32, 0.72, rate / reach.max(0.1));
        let brace = keen * ease(-0.35, -0.95, rate / reach.max(0.1));
        self.open = (self.open + (1.28 - self.open) * high) * (1.0 - rush - 0.46 * brace);
        self.joy = rush;
        self.squint = self.squint * (1.0 - high) + 0.5 * rush;
        self.brow += 0.65 * high + 0.3 * rush - 0.45 * brace;
        self.wry += 0.7 * brace;
        self.jaw += 0.35 * rush + 0.19 * high - 0.1 * brace;
        self.curl += (1.0 - self.curl) * rush - 0.42 * high;
        self.ears += 0.5 * high - 1.12 * rush + 0.36 * brace;
        self
    }

    /// The mouth as wide as it goes with the rest of the face screwed up
    /// behind it, and a look of not being quite back afterwards.
    pub fn gaping(self, gape: f32, smack: f32) -> Look {
        let to = |a: f32, b: f32| a + (b - a) * gape;
        Look {
            open: self.open * (1.0 - (3.0 * gape).min(1.0)),
            squint: to(self.squint, 0.9),
            slant: to(self.slant, -0.5),
            brow: to(self.brow, 0.8),
            wry: to(self.wry, 0.0),
            curl: to(self.curl, -0.3),
            ears: to(self.ears, -0.85),
            jaw: 0.78 * gape + 0.13 * smack,
            ..self
        }
    }

    /// Keep the feeling through the rests between words. The listener
    /// catches the emphasis a little after the speaker gives it.
    pub fn talking(mut self, talk: Talk) -> Look {
        let serious = talk.tale.is_some_and(|n| matches!(n.deed, Deed::Knocked | Deed::Broken));
        let t = talk.turn_time();
        // Two phrases, with the stress early in the story and late in
        // the reply. The last phrase can still fit after a shared laugh.
        let words: &[(f32, f32)] = match talk.beat() {
            0 => &[(0.18, 0.23), (0.49, 0.18), (0.88, 0.44), (1.32, 0.20), (1.96, 0.26), (2.26, 0.35), (2.69, 0.18)],
            1 => &[(0.32, 0.31), (0.74, 0.17), (1.55, 0.2), (1.86, 0.26), (2.24, 0.44)],
            2 => &[(0.12, 0.34), (0.45, 0.21), (0.77, 0.26), (1.46, 0.19), (1.78, 0.31), (2.1, 0.17), (2.65, 0.44)],
            3 => &[(0.26, 0.24), (0.65, 0.32), (1.1, 0.17), (2.23, 0.43), (2.68, 0.21)],
            _ => &[],
        };
        let speaking = talk.speaking();
        let mut accent = 0.0;
        let mut dip = 0.0;
        self.jaw = 0.0;
        for &(at, size) in words {
            if speaking {
                let opening = ease(at - 0.11, at, t) * ease(at + 0.1 + 0.3 * size, at + 0.02, t);
                self.jaw = self.jaw.max(size * opening);
            }
            if size > 0.4 {
                // The biggest opening carries the stress. A listener
                // narrows their eyes first, then pricks their ears.
                let since = t - at - if speaking { -0.08 } else { 0.18 };
                if !speaking {
                    dip = ease(-0.38, -0.2, since) * ease(-0.04, -0.14, since);
                }
                accent = ease(-0.1, 0.0, since) * ease(0.62, 0.22, since);
            }
        }
        if serious {
            self.curl = -0.45;
            self.slant = -0.46;
            self.ears = -0.36;
        }
        self.brow += 0.52 * accent - 0.25 * dip;
        self.open += (1.22 - self.open) * accent - 0.55 * self.open * dip;
        self.squint *= 1.0 - accent;
        self.ears += (1.0 - self.ears) * accent - (self.ears + 0.55) * dip;
        self
    }

    /// Catch their eye, then grin through the last broad sweep. Time from
    /// the end like the wrist so even a short passing wave gets the smile.
    pub fn waving(mut self, left: f32) -> Look {
        let notice = ease(1.13, 1.31, left);
        let grin = ease(1.14, 0.98, left) * ease(0.18, 0.54, left);
        self.open += (1.18 - self.open) * notice - 0.44 * self.open * grin;
        self.squint *= 1.0 - notice;
        self.brow += 0.57 * notice;
        self.ears += 0.5 * notice - 0.43 * grin;
        self.jaw += 0.25 * grin;
        self.curl += (1.0 - self.curl) * grin;
        self.wry += 0.56 * grin;
        self
    }

    /// Part of the way from this to that: lids go first, ears come after.
    pub fn towards(self, to: Look, dt: f32) -> Look {
        let ease = |a: f32, b: f32, rate: f32| {
            let next = a + (b - a) * (1.0 - (-rate * dt).exp());
            if (next - b).abs() < 2e-3 { b } else { next }
        };
        Look {
            open: ease(self.open, to.open, 24.0),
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

/// `joy` for eyes screwed right up.
const SCREWED: f32 = 2.0;

/// What the lids do on top of everything else in the first moment of a new
/// `mood`, `t` seconds in: something sudden shuts them for a frame or two,
/// and they come open further than they mean to stay.
pub fn take(mood: Mood, t: f32) -> f32 {
    let far = match mood {
        Mood::Shocked => 0.35,
        Mood::Dazed | Mood::Cross => 0.2,
        _ => return 1.0,
    };
    if t < 0.05 { 0.0 } else { 1.0 + far * (-(t - 0.05) * 7.0).exp() * ((t - 0.05) * 16.0).cos() }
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
        let mut p = game.people[tango_core::island::MARO].clone();
        p.gaze = None;
        p.wave = 0.0;
        p.doing = Doing::At(tango_core::people::Act::Stand);
        assert_eq!(mood(&p), Mood::Rest);
        p.wave = 1.0;
        assert_eq!(mood(&p), Mood::Warm);
        // A shove outranks a wave.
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
    fn bad_news_stays_serious_through_the_question_and_the_quiet_between_words() {
        use tango_core::people::news::News;
        let game = tango_core::game::Game::new(42);
        let mut p = game.people[tango_core::island::MARO].clone();
        p.doing = Doing::At(tango_core::people::Act::Stand);
        let tale = Some(News { who: 0, deed: Deed::Knocked, at: p.pos, when: game.clock });
        let mut face = |mine, t| {
            let talk = Talk { with: 1, mine, tale, t };
            p.talk = Some(talk);
            Look::wearing(&p.build, mood(&p)).talking(talk)
        };
        for (mine, start) in [(true, 0.0), (false, 3.2)] {
            let mut now = face(mine, start);
            let mut words = 0;
            for frame in 1..192 {
                let t = start + frame as f32 / 60.0;
                let next = now.towards(face(mine, t), 1.0 / 60.0);
                let other = face(!mine, t);
                assert!(next.curl < 0.0 && other.curl < 0.0);
                assert_eq!(other.jaw, 0.0);
                if now.jaw < 0.12 && next.jaw >= 0.12 {
                    words += 1;
                }
                now = next;
            }
            assert!(words >= 3 && now.jaw < 0.02);
        }
        assert_eq!(face(true, 13.0).jaw, 0.0);
    }

    #[test]
    fn a_swing_has_two_different_passes_and_a_breath_at_the_top() {
        let game = tango_core::game::Game::new(42);
        let warm = Look::wearing(&game.people[tango_core::island::MARO].build, Mood::Warm);
        assert_eq!(warm.swinging(0.0, 0.0, 0.0, false), warm);
        let out = warm.swinging(0.0, 0.7, 0.5, false);
        let high = warm.swinging(0.5, 0.0, 0.5, false);
        let back = warm.swinging(0.0, -0.7, 0.5, false);
        assert!(out.open == 0.0 && out.joy == 1.0 && out.jaw > high.jaw);
        assert!(high.open > warm.open && high.ears > out.ears);
        assert!(back.open > out.open && back.open < warm.open && back.jaw < high.jaw);
        assert!(warm.swinging(0.0, 0.42, 0.3, true).joy > warm.swinging(0.0, 0.42, 0.3, false).joy);
    }

    #[test]
    fn a_fall_is_a_story_told_in_the_face() {
        let game = tango_core::game::Game::new(42);
        let mut p = game.people[tango_core::island::MARO].clone();
        p.body = None;
        let mut told = vec![];
        for step in 0..30 {
            p.doing = Doing::Sprawled(step as f32 * 0.1);
            told.push(mood(&p));
        }
        told.dedup();
        // Nobody is to blame for this one.
        assert_eq!(told, [Mood::Winded, Mood::Dazed, Mood::Doubtful]);
        // A start shuts the eyes, throws them wide and lets them settle.
        assert_eq!(take(Mood::Shocked, 0.02), 0.0);
        assert!(take(Mood::Shocked, 0.06) > 1.2 && (take(Mood::Shocked, 1.2) - 1.0).abs() < 0.01);
        assert_eq!(take(Mood::Rest, 0.02), 1.0);
    }

    #[test]
    fn a_wave_catches_the_eye_then_breaks_into_a_grin() {
        let game = tango_core::game::Game::new(42);
        for p in &game.people {
            let warm = Look::wearing(&p.build, Mood::Warm);
            let notice = warm.waving(1.6);
            let grin = warm.waving(0.8);
            assert!(notice.ears > warm.ears && notice.open > warm.open);
            assert!(grin.open > 0.0 && grin.open < warm.open);
            assert!(grin.jaw > warm.jaw && grin.curl >= warm.curl);
            assert_eq!(warm.waving(0.0), warm);
        }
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
