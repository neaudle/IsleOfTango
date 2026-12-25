//! Speech timing shared by fitted mouths and dragon jaws.
use super::eyes;
use sim_core::Act;

/// The colour a design's lips were modelled with, which names their primitive.
pub(crate) fn lips(key: &str) -> Option<u32> {
    Some(match key {
        "human" | "human-c" | "human-d" => 0x7a3f3a,
        "human-b" => 0x9a4a48,
        _ => return None,
    })
}

/// Under this much opening the mouth is shut.
pub(super) const SHUT: f32 = 0.12;

/// The share of a spoken turn that is speech; the rest is breath.
const SPOKEN: f32 = 0.86;

/// Whether `id` holds the floor at `seconds` in a talk with `other`, and
/// how far through their turn they are. The two take turns of uneven
/// length on one clock, so exactly one of them speaks at a time.
pub(super) fn floor(seconds: f32, id: usize, other: usize) -> Option<f32> {
    let (first, second) = (id.min(other), id.max(other));
    let pair = (first * 31 + second * 17) as f32;
    let every = 5.2 + 0.7 * ((first + second) % 4) as f32;
    let at = (seconds + pair * 0.83) / every;
    let (exchange, phase) = (at.floor(), at.rem_euclid(1.));
    // Where in this exchange the first speaker hands over.
    let hand = 0.5 + 0.2 * (exchange * 2.4 + pair).sin();
    if id == first {
        (phase < hand).then(|| phase / hand)
    } else {
        (phase >= hand).then(|| (phase - hand) / (1. - hand))
    }
}

/// How far open, 0 to 1, the mouth of resident `id` is at real time
/// `seconds`. Someone talking `with` a partner speaks only while the floor
/// is theirs; a lone talker speaks a phrase and then pauses; a laugh holds
/// the mouth wide. When the talk's lines are up on screen, `cue` says
/// whether the line being said is theirs, and the drawn turns give way to it.
pub(crate) fn open(act: Act, pleased: bool, seconds: f32, id: usize, with: Option<usize>, cue: Option<bool>) -> f32 {
    if act == Act::Sleep {
        return 0.;
    }
    if pleased && eyes::smiling(seconds, id) {
        // A laugh shakes a little.
        return 0.85 + 0.15 * (seconds * 31.).sin();
    }
    if act != Act::Talk {
        return 0.;
    }
    match (cue, with) {
        (Some(mine), _) => {
            if !mine {
                return 0.;
            }
        }
        (None, Some(other)) => {
            if floor(seconds, id, other).is_none_or(|turn| turn > SPOKEN) {
                return 0.;
            }
        }
        (None, None) => {
            let every = 3.4 + 0.6 * (id % 4) as f32;
            let phrase = (seconds + id as f32 * 1.91).rem_euclid(every) / every;
            if phrase > 0.58 {
                return 0.;
            }
        }
    }
    let pace = 4.1 + 0.35 * (id % 3) as f32;
    let syllable = (seconds * pace * std::f32::consts::PI + id as f32).sin().abs();
    // Some syllables are wider than others.
    let stress = 0.62 + 0.38 * (seconds * 1.7 + id as f32 * 0.6).sin();
    syllable * stress
}

/// What the lines on screen say of resident `id` in a talk with `partner`:
/// Some(true) while a line of theirs is being said, Some(false) while they
/// listen or their own line has run out, None when the player is not
/// reading this talk.
pub(crate) fn cue(ctx: &bevy_egui::egui::Context, id: usize, partner: Option<usize>) -> Option<bool> {
    let theirs = partner.and_then(|other| crate::panel::line_cue(ctx, other));
    match (crate::panel::line_cue(ctx, id), theirs) {
        (Some(true), _) => Some(true),
        (Some(false), _) | (None, Some(_)) => Some(false),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast::{DESIGNS, Paint, Role, is_human};

    #[test]
    fn every_human_design_has_one_lip_line_on_its_head() {
        for design in DESIGNS {
            let Some(colour) = lips(design.key) else {
                assert!(!is_human(design.key), "{}", design.key);
                continue;
            };
            let head = design.parts.iter().find(|p| p.role == Role::Head).unwrap();
            let count = head.paint.iter().filter(|p| **p == Paint::Hex(colour)).count();
            assert_eq!(count, 1, "{}", design.key);
            assert_ne!(eyes::iris(design.key), Some(colour));
        }
    }

    #[test]
    fn talkers_open_and_shut_their_mouths_and_the_silent_keep_them_shut() {
        for id in 0..40 {
            let at = |s: usize| s as f32 * 0.01;
            let talk: Vec<f32> = (0..20_000).map(|s| open(Act::Talk, false, at(s), id, None, None)).collect();
            assert!(talk.iter().all(|o| (0. ..=1.).contains(o)));
            // Open between a fifth and half of the time, in many syllables.
            let share = talk.iter().filter(|o| **o > SHUT).count() as f32 / talk.len() as f32;
            assert!((0.2..0.55).contains(&share), "{id}: {share}");
            let opens = talk.windows(2).filter(|w| w[0] <= SHUT && w[1] > SHUT).count();
            assert!(opens > 200, "{id}: {opens}");
            assert!(talk.iter().any(|o| *o > 0.8));
            assert!((0..2_000).all(|s| open(Act::Wait, false, at(s), id, None, None) == 0.));
            assert!((0..2_000).all(|s| open(Act::Sleep, true, at(s), id, Some(id + 1), Some(true)) == 0.));
            // A laugh is wide for as long as the eyes smile.
            assert!((0..20_000).all(|s| {
                let wide = open(Act::Eat, true, at(s), id, None, None) > 0.6;
                wide == eyes::smiling(at(s), id)
            }));
        }
        // Two people talking are not in step.
        let both = (0..20_000)
            .filter(|s| {
                let t = *s as f32 * 0.01;
                (open(Act::Talk, false, t, 3, None, None) - open(Act::Talk, false, t, 4, None, None)).abs() > 0.2
            })
            .count();
        assert!(both > 4_000, "{both}");
    }

    #[test]
    fn two_people_talking_take_turns_and_never_speak_at_once() {
        for (a, b) in [(0, 1), (3, 4), (7, 250), (120, 12), (59, 60)] {
            let at = |s: usize| s as f32 * 0.01;
            let (mut one, mut other, mut turns, mut last) = (0, 0, 0, None);
            for s in 0..60_000 {
                let (x, y) = (floor(at(s), a, b), floor(at(s), b, a));
                // The floor is always exactly one person's.
                assert!(x.is_some() != y.is_some(), "{a} {b} {s}");
                let (p, q) = (
                    open(Act::Talk, false, at(s), a, Some(b), None),
                    open(Act::Talk, false, at(s), b, Some(a), None),
                );
                assert!(p <= SHUT || q <= SHUT, "{a} {b} {s}: {p} {q}");
                let speaker = if p > SHUT { Some(a) } else if q > SHUT { Some(b) } else { None };
                one += (speaker == Some(a)) as usize;
                other += (speaker == Some(b)) as usize;
                if speaker.is_some() && speaker != last {
                    turns += 1;
                    last = speaker;
                }
            }
            // Ten minutes: both get a fair say in many turns, none of them
            // shorter than a second or longer than six.
            assert!(one > 12_000 && other > 12_000, "{a} {b}: {one} {other}");
            assert!((150..260).contains(&turns), "{a} {b}: {turns}");
        }
        // A laugh may still cut across the other's turn.
        assert!((0..20_000).any(|s| {
            let t = s as f32 * 0.01;
            floor(t, 3, 4).is_none() && open(Act::Talk, true, t, 3, Some(4), None) > 0.6
        }));
    }

    #[test]
    fn the_line_on_screen_decides_whose_mouth_moves() {
        let at = |s: usize| s as f32 * 0.01;
        // The listener stays shut through their own drawn turn, and the one
        // whose line is up speaks through the other's.
        assert!((0..6_000).all(|s| open(Act::Talk, false, at(s), 3, Some(4), Some(false)) == 0.));
        let said = (0..6_000)
            .filter(|s| open(Act::Talk, false, at(*s), 3, Some(4), Some(true)) > SHUT)
            .count();
        assert!(said > 3_000, "{said}");
        assert!((0..6_000).any(|s| {
            floor(at(s), 3, 4).is_none() && open(Act::Talk, false, at(s), 3, Some(4), Some(true)) > SHUT
        }));
        // A card that lingers after they part moves nobody's mouth.
        assert!((0..2_000).all(|s| open(Act::Wait, false, at(s), 3, None, Some(true)) == 0.));
    }
}
