//! What a line asks of the body that says it and of the body that hears it.
//!
//! The words on screen are the only script. Each line is read for the
//! feeling it carries, and the speaker's chest, head, arms and brows take
//! the shape of that feeling while the listener answers it with their own.
//! A plain remark keeps the ordinary talking hands.
use bevy::prelude::*;

/// The feeling a line is said with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tone {
    #[default]
    Plain,
    Ask,
    Warm,
    Merry,
    Weary,
    /// Exasperated at the weather, the work or the day.
    Gripe,
    /// Angry at the person in front of them.
    Cross,
    Sorry,
    Refuse,
    Worry,
    /// A greeting or a goodbye: a hand goes up.
    Greet,
    /// Agreement, with the head.
    Yes,
    /// A plain no, without the retreat of a refusal.
    No,
    /// Not knowing, or not minding.
    Shrug,
    /// Turning something over before saying it.
    Think,
    /// Naming a place that is somewhere else.
    Point,
    /// Numbers and turns, told off on the fingers.
    Count,
    /// Passing on news of somebody else, close and low.
    Confide,
    /// Not having it: arms folded, chin up, a look down the nose.
    Doubt,
}

impl Tone {
    pub(crate) const ALL: [Tone; 19] = [
        Tone::Plain, Tone::Ask, Tone::Warm, Tone::Merry, Tone::Weary, Tone::Gripe, Tone::Cross,
        Tone::Sorry, Tone::Refuse, Tone::Worry, Tone::Greet, Tone::Yes, Tone::No, Tone::Shrug,
        Tone::Think, Tone::Point, Tone::Count, Tone::Confide, Tone::Doubt,
    ];

    /// A line that is said with a gesture more than with a feeling: the
    /// face and the feet stay as they are for a plain remark.
    pub(crate) fn gesture(self) -> bool {
        matches!(
            self,
            Tone::Greet | Tone::Yes | Tone::No | Tone::Shrug | Tone::Think | Tone::Point | Tone::Count
        )
    }

    /// The feeling the face and feet act: a gesture has none of its own.
    pub(crate) fn feeling(self) -> Tone {
        if self.gesture() { Tone::Plain } else { self }
    }
}

fn any(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text.contains(w))
}

/// Read a spoken line for its feeling. The order matters: an apology that
/// ends in a question is still an apology.
pub(crate) fn tone(line: &str) -> Tone {
    let text = line.to_lowercase();
    let text = text.as_str();
    if any(text, &["apology accepted", "it's forgotten", "let's leave it there"]) {
        return Tone::Warm;
    }
    // A falling-out told by one of the two: indignant, or owning it.
    if text.contains("not the one who owes") {
        return Tone::Gripe;
    }
    // News of other people, and the answer of somebody who will not have it.
    if any(text, &[
        "i'll believe that when", "is that so. i'd want to hear", "so they say", "if you say so",
    ]) {
        return Tone::Doubt;
    }
    if any(text, &[
        "did you hear", "by all accounts", "have fallen out. nobody can say", "have made it up at last",
        "between you and me", "all over the island by",
    ]) {
        return Tone::Confide;
    }
    if any(text, &[
        "sorry", "apolog", "my fault", "my doing", "out of line", "i forgot", "forgive", "decent excuse",
        "it was cruel", "left you waiting", "kept you waiting", "i still owe you",
    ]) {
        return Tone::Sorry;
    }
    if any(text, &[
        "don't ask me", "not speaking", "how dare", "leave me", "go away", "buzz off",
        "none of your", "not you.", "forget it", "cheap shot", "mind your own", "take personally",
        "get out", "i nearly told you", "can't work beside you", "spoiled it", "so that's why you're here",
        "stay out of", "i've heard enough", "don't you",
    ]) {
        return Tone::Cross;
    }
    if any(text, &[
        "sick of", "i hate", "had enough", "had my fill", "can't take", "can't stand",
        "walk into the sea", "it's me again", "nothing's gone right", "one of those days",
        "nothing dries", "gets into everything", "don't remind me", "tired of",
    ]) {
        return Tone::Gripe;
    }
    if any(text, &[
        "tired", "starving", "hungry", "dead on my feet", "dropping", "sore", "my back",
        "my arms", "my shoulders", "long one", "long day", "worn out", "exhausted",
        "could sleep", "can't sleep", "can't get warm", "goes right through me",
        "couldn't settle", "flagging", "on fumes", "had better days", "can't think straight",
        "nothing left in me", "too much in my head", "just about awake",
    ]) {
        return Tone::Weary;
    }
    if any(text, &[
        "worried", "afraid", "poor thing", "all right?", "all well", "be careful", "mind the",
        "what if", "nervous", "don't laugh", "won't tell everyone", "i had to ask",
        "hold on to your hat", "laid up", "with a cold", "with this cold",
    ]) {
        return Tone::Worry;
    }
    if any(text, &[
        "not today", "not now", "i can't", "i won't stay", "i'd rather", "another day",
        "another time", "a little longer", "some time", "leave it by me", "thanks, though",
        "count me out", "could we leave it", "i can't stop",
    ]) {
        return Tone::Refuse;
    }
    if text.trim_end().ends_with('?') {
        return Tone::Ask;
    }
    if any(text, &[
        "thank", "glad", "good to see", "missed", "i like", "love", "for seeing you",
        "favourite", "welcome", "good of you", "kind of you", "what you're worth",
        "lost if you", "without you", "like you", "as well as you", "i do notice",
        "look for in a crowd", "what a relief", "easy to", "i haven't forgotten that you",
        "a good turn", "come and join me", "name the evening", "let's fix that",
    ]) {
        return Tone::Warm;
    }
    if any(text, &[
        "hello", "good morning", "morning,", "morning.", "morning!", "good evening", "evening,",
        "good night", "goodbye", "see you then", "see you at", "see you.", "see you,", "see you tomorrow", "we've met", "welcome back", "there you are",
        "you came", "you made it",
    ]) {
        return Tone::Greet;
    }
    if text.contains('!') || any(text, &["funny", "laugh", "thick as thieves", "eat the table", "ha,"]) {
        return Tone::Merry;
    }
    if any(text, &[
        "don't know", "wouldn't know", "who knows", "no idea", "couldn't say", "can't say",
        "search me", "no telling", "if you like", "suit yourself", "either way",
        "what can you do", "same as ever", "same as yesterday", "no occasion", "nothing much",
        "not much", "there it is", "it's said now", "there, i've said it", "can't be helped",
    ]) {
        return Tone::Shrug;
    }
    if any(text, &[
        "i wonder", "wondering", "wondered", "let me think", "time to think", "i suppose",
        "perhaps", "maybe", "not sure", "wasn't sure", "i think", "thinking", "hm,", "hm.",
        "come to think", "trying to think", "i'd noticed", "in my head", "how to say",
    ]) {
        return Tone::Think;
    }
    let first = text.trim_start();
    if ["no,", "no.", "not really", "never", "i didn't", "i haven't", "i wasn't", "nothing"]
        .iter()
        .any(|w| first.starts_with(w))
    {
        return Tone::No;
    }
    if ["yes", "aye", "i know", "of course", "that's right", "so it is", "true", "all right",
        "agreed", "right", "i do.", "i have.", "don't i know it", "sure", "good to know",
        "getting there", "i'll be there", "both,", "so i", "it is", "it does", "it was"]
        .iter()
        .any(|w| first.starts_with(w))
    {
        return Tone::Yes;
    }
    if any(text, &[
        " first", "first,", "twice", " two ", " three", " both", " second ", " third", " four ",
        " five ", " half ", "one more", " dozen", "take turns", " each ",
    ]) {
        return Tone::Count;
    }
    if any(text, &[
        "over in ", "over at ", "over there", "out at ", "up at ", "down at ", "down by ",
        "back at ", "out there", "that way", "the whole way", " at the ", " from the ",
        " to the ", "out past ", "up the ", "down the ",
    ]) {
        return Tone::Point;
    }
    Tone::Plain
}

/// Where someone stands in the line that is up on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// Saying it now.
    Speaking,
    /// Said it; the words are still up and the feeling has not left.
    Spoke,
    /// Hearing it.
    Hearing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cue {
    pub part: Part,
    pub tone: Tone,
    /// Real seconds since the line began.
    pub age: f32,
    /// Whom the line is between, even when the simulation pairs nobody.
    pub with: Option<usize>,
}

/// Every resident's place in the lines on screen this frame.
#[derive(Resource, Default)]
pub(crate) struct Stage(pub Vec<Option<Cue>>);

impl Stage {
    pub(crate) fn cue(&self, id: usize) -> Option<Cue> {
        self.0.get(id).copied().flatten()
    }

}

pub(crate) fn read(
    feed: Res<crate::bridge::Feed>,
    mut contexts: bevy_egui::EguiContexts,
    mut stage: ResMut<Stage>,
    rehearsal: Option<Res<crate::rehearse::Rehearsal>>,
) {
    stage.0.clear();
    stage.0.resize(feed.view.poses.len(), None);
    let Ok(ctx) = contexts.ctx_mut() else { return };
    for (id, cue) in stage.0.iter_mut().enumerate() {
        *cue = crate::panel::line_act(ctx, id, feed.view.poses[id].partner);
    }
    // A remark made to an empty place (`observer::habit`).
    if let Some((who, cue)) = crate::observer::habit::cue(&feed.view)
        && let Some(slot) = stage.0.get_mut(who).filter(|slot| slot.is_none())
    {
        *slot = Some(cue);
    }
    // Two who have stopped for each other in the road have no line on
    // screen, and act as if they had.
    crate::passing::cues(&mut stage.0);
    // So has someone with a gull at their dinner, and whoever saw it.
    crate::snatch::cues(&mut stage.0);
    if let Some(rehearsal) = rehearsal {
        crate::rehearse::cues(&rehearsal, &mut stage.0);
    }
}

/// One arm: the shoulder's raise (negative brings the hand forward), how
/// far the elbow is carried out from the side, how far the upper arm is
/// turned so that the forearm folds across the body, and the elbow's fold.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Limb {
    pub raise: f32,
    pub out: f32,
    pub twist: f32,
    pub fold: f32,
}

impl Limb {
    pub(crate) const REST: Limb = Limb { raise: -0.03, out: 0.02, twist: 0.1, fold: -0.2 };

    fn towards(self, other: Limb, t: f32) -> Limb {
        Limb {
            raise: self.raise + (other.raise - self.raise) * t,
            out: self.out + (other.out - self.out) * t,
            twist: self.twist + (other.twist - self.twist) * t,
            fold: self.fold + (other.fold - self.fold) * t,
        }
    }

    /// The shoulder's turn for the arm on `side` (positive is the +x arm).
    pub(crate) fn shoulder(self, side: f32) -> Quat {
        Quat::from_rotation_z(side * self.out)
            * Quat::from_rotation_x(self.raise)
            * Quat::from_rotation_y(-side * self.twist)
    }
}

/// The whole figure for one moment of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pose {
    /// Chest: forward lean, turn toward the +x shoulder, roll, and rise.
    pub lean: f32,
    pub twist: f32,
    pub roll: f32,
    pub lift: f32,
    /// Head, on top of the look at the partner: chin down, ear to
    /// shoulder, and a turn aside.
    pub nod: f32,
    pub tilt: f32,
    pub turn: f32,
    /// The leading hand and the other one.
    pub lead: Limb,
    pub off: Limb,
    /// Brows: inner ends down when positive, up when negative; and lift.
    pub brow: f32,
    pub brow_lift: f32,
    pub smile: bool,
}

impl Pose {
    /// The arm on `side` of a resident whose leading hand is on `hand`.
    pub(crate) fn arm(&self, side: f32, hand: f32) -> Limb {
        if side * hand > 0. { self.lead } else { self.off }
    }
}

/// Which hand resident `id` leads with.
pub(crate) fn hand(id: usize) -> f32 {
    if id % 3 == 0 { -1. } else { 1. }
}

/// A single rise and fall over `span` seconds from the start of the line.
fn swell(age: f32, span: f32) -> f32 {
    if (0. ..span).contains(&age) {
        (std::f32::consts::PI * age / span).sin()
    } else {
        0.
    }
}

/// How someone holds themselves when their hands have nothing to say:
/// listening, between lines, and under a plain remark. It is theirs for
/// life, so a familiar figure can be known across a yard by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Habit {
    /// Arms hanging.
    Loose,
    /// Arms folded across the chest.
    Folded,
    /// Both fists on the hips.
    Hips,
    /// One fist on the hip, the leading hand free.
    OneHip,
    /// One hand holding the other, low in front.
    Clasp,
    /// Chin in the leading hand, the elbow propped on the other arm.
    Chin,
}

impl Habit {
    #[cfg(test)]
    pub(crate) const ALL: [Habit; 6] = [
        Habit::Loose, Habit::Folded, Habit::Hips, Habit::OneHip, Habit::Clasp, Habit::Chin,
    ];

    /// The shape talked out of by someone standing in `standing`, the
    /// habit their idle hands keep just now (`business`). The resting arms
    /// themselves are drawn from there; this is how the talking hand leaves
    /// them and comes back.
    pub(crate) fn of(standing: Option<crate::business::Habit>) -> Habit {
        use crate::business::Habit as Own;
        match standing {
            None | Some(Own::Nape) => Habit::Loose,
            Some(Own::Folded | Own::Hug) => Habit::Folded,
            Some(Own::Hips) => Habit::Hips,
            Some(Own::Hip) => Habit::OneHip,
            Some(Own::Pouch | Own::Clasped) => Habit::Clasp,
            Some(Own::Chin) => Habit::Chin,
        }
    }
}

const HIP: Limb = Limb { raise: 0.3, out: 0.52, twist: 1.3, fold: -1.45 };
const ACROSS: Limb = Limb { raise: -0.28, out: 0.03, twist: 1.3, fold: -1.5 };
const CHIN: Limb = Limb { raise: -0.58, out: 0.04, twist: 0.9, fold: -1.88 };

/// The two arms of a habit at rest, leading hand first. `phase` gives the
/// held arms the little life of someone breathing and shifting.
fn held(habit: Habit, phase: f32) -> (Limb, Limb) {
    let drift = 0.02 * (phase * 0.7).sin();
    match habit {
        Habit::Loose => (
            Limb { raise: Limb::REST.raise + drift, ..Limb::REST },
            Limb { raise: Limb::REST.raise - drift, ..Limb::REST },
        ),
        Habit::Folded => (
            Limb { raise: -0.44 + drift, out: 0.05, twist: 1.3, fold: -1.62 },
            Limb { raise: -0.3 + drift, out: 0.05, twist: 1.32, fold: -1.5 },
        ),
        Habit::Hips => (HIP, Limb { out: HIP.out + drift, ..HIP }),
        Habit::OneHip => (Limb { raise: Limb::REST.raise + drift, ..Limb::REST }, HIP),
        Habit::Clasp => (
            Limb { raise: -0.2 + drift, out: 0., twist: 0.75, fold: -0.62 },
            Limb { raise: -0.19 + drift, out: 0., twist: 0.75, fold: -0.58 },
        ),
        Habit::Chin => (Limb { fold: CHIN.fold + 2. * drift.abs(), ..CHIN }, ACROSS),
    }
}

/// The hands of a plain remark: each habit talks in its own way.
fn talk(habit: Habit, phase: f32) -> (Limb, Limb) {
    let beat = (phase * 4.1).sin() * (0.6 + 0.4 * (phase * 1.3).sin());
    let open = ((phase * 1.3).sin() * 0.5 + 0.5).powi(2);
    let join = ((phase * 0.55).sin() * 2.).clamp(0., 1.);
    let (_, off) = held(habit, phase);
    // An open hand that marks the words and travels out and back.
    let marking = Limb {
        raise: -0.52 + 0.2 * beat,
        out: 0.1 + 0.28 * open,
        twist: 0.25 - 0.5 * open,
        fold: -0.95 - 0.25 * beat,
    };
    match habit {
        // Both hands: the other joins for some phrases and hangs for the rest.
        Habit::Loose | Habit::Clasp => (
            marking,
            off.towards(
                Limb { raise: -0.4 + 0.15 * beat, out: 0.08 + 0.2 * open, twist: 0.2, fold: -0.9 },
                join,
            ),
        ),
        // One hand comes out of the fold and turns over, the other stays tucked.
        Habit::Folded => (
            Limb {
                raise: -0.5 + 0.08 * beat,
                out: 0.12 + 0.12 * open,
                twist: 0.75 - 0.3 * open,
                fold: -1.4 - 0.15 * beat,
            },
            off,
        ),
        // A fist stays on the hip while the free hand chops the points out.
        Habit::Hips | Habit::OneHip => (
            Limb {
                raise: -0.62 + 0.26 * beat,
                out: 0.14 + 0.1 * open,
                twist: 0.2,
                fold: -0.8 - 0.3 * beat,
            },
            HIP,
        ),
        // The hand leaves the chin and gives the thought away from the elbow.
        Habit::Chin => (
            Limb {
                raise: -0.74,
                out: 0.08 + 0.1 * open,
                twist: 0.6 - 0.3 * open,
                fold: -1.55 + 0.3 * beat,
            },
            off,
        ),
    }
}

/// Standing in a talk while nobody's line is up.
pub(crate) fn idle(habit: Habit, phase: f32) -> Pose {
    let (lead, off) = held(habit, phase);
    Pose { lead, off, ..default() }
}

/// How long a listener takes to answer what they hear with their body.
pub(crate) const TAKE_IN: f32 = 0.35;

fn speak(tone: Tone, age: f32, phase: f32, hand: f32, habit: Habit) -> Pose {
    // The stress of the words, and the slower travel of a phrase.
    let beat = (phase * 4.1).sin() * (0.6 + 0.4 * (phase * 1.3).sin());
    let slow = (phase * 1.3).sin();
    let (talk_lead, talk_off) = talk(habit, phase);
    let (rest_lead, rest_off) = held(habit, phase);
    match tone {
        Tone::Plain => Pose { lead: talk_lead, off: talk_off, ..default() },
        // A hand goes up and waves, then comes down into ordinary talk.
        Tone::Greet => {
            let up = 1. - ((age - 1.5) / 0.8).clamp(0., 1.);
            let wave = (age * 9.5).sin() * up;
            Pose {
                lift: 0.012 * up,
                nod: -0.05 * up,
                tilt: 0.07 * hand * up,
                lead: talk_lead.towards(
                    // The forearm stands up beside the head and wags from the elbow.
                    Limb { raise: -1.25, out: 0.1, twist: -0.45 - 0.28 * wave, fold: -1.4 },
                    up,
                ),
                off: rest_off,
                brow_lift: 0.22 * up,
                smile: age < 1.8,
                ..default()
            }
        }
        // Two or three nods that die away, under ordinary talking hands.
        Tone::Yes => Pose {
            nod: 0.04 + 0.24 * (age * 7.5).sin().max(0.) * (-age * 0.9).exp(),
            lead: talk_lead,
            off: talk_off,
            brow_lift: 0.1,
            ..default()
        },
        // The head goes from side to side and a low flat hand wipes it away.
        Tone::No => {
            let shake = (age * 8.).sin() * (-age * 0.8).exp();
            Pose {
                lean: -0.04,
                nod: 0.03,
                turn: 0.2 * shake,
                lead: Limb { raise: -0.42, out: 0.36 + 0.14 * shake, twist: 0.1, fold: -1.05 },
                off: rest_off,
                brow: 0.1,
                ..default()
            }
        }
        // Shoulders up, both palms turned out and up, the head on one side.
        Tone::Shrug => {
            let up = 0.3 + 0.7 * swell(age, 1.9);
            Pose {
                lift: 0.024 * up,
                roll: 0.02 * hand * up,
                nod: -0.03,
                tilt: 0.14 * hand * up,
                lead: rest_lead
                    .towards(Limb { raise: -0.16, out: 0.3, twist: -1.0, fold: -1.25 }, up),
                off: rest_off
                    .towards(Limb { raise: -0.13, out: 0.28, twist: -1.0, fold: -1.15 }, up),
                brow_lift: 0.35 * up,
                ..default()
            }
        }
        // Chin in the hand, eyes gone off somewhere, a finger tapping.
        Tone::Think => Pose {
            lean: -0.02,
            nod: -0.07,
            tilt: 0.09 * hand,
            turn: 0.2 * hand,
            lead: Limb { fold: CHIN.fold + 0.07 * beat.max(0.), ..CHIN },
            off: ACROSS,
            brow: 0.1,
            brow_lift: 0.08,
            ..default()
        },
        // The whole arm goes out toward the place, and the eyes go after it.
        Tone::Point => {
            let look = swell(age, 1.7);
            let hold = 1. - 0.45 * ((age - 1.7) / 0.9).clamp(0., 1.);
            Pose {
                twist: 0.09 * hand * hold,
                turn: 0.27 * hand * look,
                nod: -0.03,
                lead: rest_lead.towards(
                    Limb { raise: -0.55 + 0.04 * beat, out: 1.15, twist: 0., fold: -0.12 },
                    hold,
                ),
                off: rest_off,
                brow_lift: 0.1,
                ..default()
            }
        }
        // One hand held up, the other telling the fingers off one by one.
        Tone::Count => {
            let tick = if age < 2. { swell(age.rem_euclid(0.6), 0.32) } else { 0. };
            Pose {
                lean: 0.03,
                nod: 0.05 + 0.07 * tick,
                lead: Limb { raise: -0.86, out: 0.1, twist: 0.55, fold: -1.62 + 0.14 * tick },
                off: Limb { raise: -0.62, out: 0., twist: 0.95, fold: -1.32 - 0.14 * tick },
                brow_lift: 0.06,
                ..default()
            }
        }
        // Leaning in with the head on one side and an open hand held out.
        Tone::Ask => Pose {
            lean: 0.07,
            nod: -0.05,
            tilt: 0.15 * hand,
            lead: Limb { raise: -0.58 + 0.06 * beat, out: 0.3, twist: -0.35, fold: -0.8 },
            off: rest_off,
            brow: -0.08,
            brow_lift: 0.3,
            ..default()
        },
        // A hand to the heart, the other open, the head tipped.
        Tone::Warm => Pose {
            lean: 0.05,
            roll: 0.025 * slow,
            nod: 0.03 + 0.05 * (phase * 1.6).sin().max(0.),
            tilt: 0.1 * hand,
            lead: Limb { raise: -0.55, out: 0.06, twist: 1.25, fold: -1.75 },
            off: Limb { raise: -0.3 + 0.05 * beat, out: 0.24, twist: -0.2, fold: -0.55 },
            brow_lift: 0.15,
            smile: age < 1.6,
            ..default()
        },
        // Laughing: head back, shoulders shaking, hands loose and high.
        Tone::Merry => {
            let shake = (phase * 9.).sin();
            Pose {
                lean: -0.06,
                roll: 0.03 * shake,
                lift: 0.018 * shake.abs(),
                nod: -0.12 + 0.05 * shake,
                lead: Limb { raise: -0.4 + 0.2 * beat, out: 0.32, twist: 0., fold: -0.95 },
                off: Limb { raise: -0.3 - 0.15 * beat, out: 0.28, twist: 0., fold: -0.8 },
                brow_lift: 0.25,
                smile: true,
                ..default()
            }
        }
        // Everything hangs: chest, head and both arms, after one sigh.
        Tone::Weary => Pose {
            lean: 0.19,
            lift: -0.012 - 0.02 * swell(age, 1.4),
            nod: 0.3,
            tilt: 0.08 * hand + 0.04 * slow,
            turn: 0.07 * (phase * 1.1).sin(),
            lead: Limb { raise: 0.04, out: 0.03, twist: 0.1, fold: -0.08 },
            off: Limb { raise: 0.04, out: 0.03, twist: 0.1, fold: -0.08 },
            brow: -0.3,
            brow_lift: -0.15,
            ..default()
        },
        // Both hands thrown out at the sky and let fall, the head rolling.
        Tone::Gripe => {
            let throw = 0.45 + 0.55 * swell(age.rem_euclid(2.6), 1.5);
            Pose {
                lean: -0.04,
                nod: -0.1 * throw + 0.04,
                turn: 0.16 * (phase * 1.7).sin(),
                roll: 0.03 * slow,
                lead: Limb { raise: -0.75 * throw, out: 0.55 * throw, twist: -0.5, fold: -0.7 },
                off: Limb { raise: -0.65 * throw, out: 0.5 * throw, twist: -0.5, fold: -0.6 },
                brow: 0.18,
                brow_lift: 0.1,
                ..default()
            }
        }
        // Squared up: one fist on the hip, the other hand jabbing the point home.
        Tone::Cross => {
            let jab = (phase * 5.2).sin().max(0.).powi(2);
            Pose {
                lean: 0.13,
                twist: -0.1 * hand,
                nod: 0.06 - 0.04 * jab,
                lead: Limb { raise: -1.0 - 0.22 * jab, out: 0.06, twist: 0.1, fold: -0.75 + 0.6 * jab },
                off: Limb { raise: 0.3, out: 0.52, twist: 1.3, fold: -1.45 },
                brow: 0.34,
                brow_lift: -0.2,
                ..default()
            }
        }
        // A bow of the head and shoulders, the hands held together low.
        Tone::Sorry => {
            let bow = swell(age, 1.5);
            Pose {
                lean: 0.1 + 0.16 * bow,
                nod: 0.26 + 0.1 * bow,
                tilt: 0.04 * hand,
                lead: Limb { raise: -0.38, out: 0., twist: 0.8, fold: -0.85 },
                off: Limb { raise: -0.36, out: 0., twist: 0.8, fold: -0.8 },
                brow: -0.36,
                brow_lift: -0.05,
                ..default()
            }
        }
        // Drawing back, a flat hand up between them, the head shaking.
        Tone::Refuse => {
            let fade = (-age * 0.8).exp();
            let shake = (age * 8.).sin() * fade;
            Pose {
                lean: -0.07,
                nod: 0.02,
                turn: 0.22 * shake,
                lead: Limb { raise: -0.95, out: 0.12 + 0.07 * shake, twist: 0.15, fold: -1.3 },
                off: rest_off,
                brow: 0.1,
                ..default()
            }
        }
        // Close and low: a glance round first, then the head down toward
        // the other and a hand up beside the mouth to keep it between them.
        Tone::Confide => {
            let glance = swell(age, 0.9);
            let close = ((age - 0.5) / 0.6).clamp(0., 1.);
            Pose {
                lean: 0.05 + 0.13 * close,
                twist: 0.06 * hand * close,
                nod: 0.1 * close - 0.03 * beat.max(0.),
                tilt: 0.1 * hand * close,
                turn: -0.42 * hand * glance,
                lead: rest_lead.towards(
                    Limb { raise: -0.95, out: 0.16, twist: 0.7, fold: -1.95 + 0.06 * beat },
                    close,
                ),
                off: rest_off,
                brow: 0.06,
                brow_lift: 0.2 + 0.15 * glance,
                ..default()
            }
        }
        // Drawn up and back with the arms folded, the head on one side and
        // the chin lifted, looking down the nose at what was said.
        Tone::Doubt => {
            let set = (age / 0.7).clamp(0., 1.);
            Pose {
                lean: -0.09 * set,
                nod: -0.09 * set,
                tilt: 0.16 * hand * set,
                turn: -0.12 * hand * set,
                lead: rest_lead.towards(Limb { raise: -0.44, out: 0.05, twist: 1.3, fold: -1.62 }, set),
                off: rest_off.towards(Limb { raise: -0.3, out: 0.05, twist: 1.32, fold: -1.5 }, set),
                brow: 0.14,
                brow_lift: 0.3,
                ..default()
            }
        }
        // Hands working at each other in front, the head on one side.
        Tone::Worry => {
            let wring = 0.1 * (phase * 3.).sin();
            Pose {
                lean: 0.08,
                nod: 0.08,
                tilt: 0.1 * hand,
                turn: 0.05 * (phase * 0.9).sin(),
                lead: Limb { raise: -0.5 + wring, out: 0., twist: 0.85, fold: -1.15 },
                off: Limb { raise: -0.5 - wring, out: 0., twist: 0.85, fold: -1.15 },
                brow: -0.3,
                brow_lift: 0.1,
                ..default()
            }
        }
    }
}

fn hear(tone: Tone, age: f32, phase: f32, hand: f32, habit: Habit, from: f32) -> Pose {
    let rest = idle(habit, phase);
    if age < TAKE_IN {
        return rest;
    }
    let nod = (phase * 1.6).sin().max(0.).powi(3);
    match tone {
        Tone::Plain | Tone::Count => rest,
        // A hand comes up in answer, lower and later than the one it answers.
        Tone::Greet => {
            let up = swell(age - 0.5, 1.5);
            Pose {
                nod: 0.1 * up,
                lead: rest.lead.towards(Limb { raise: -0.95, out: 0.1, twist: -0.4, fold: -1.45 }, up),
                smile: (0.6..2.2).contains(&age),
                brow_lift: 0.15 * up,
                ..rest
            }
        }
        Tone::Yes => Pose { nod: 0.1 * nod, ..rest },
        Tone::No | Tone::Shrug => Pose { tilt: -0.1 * hand, brow_lift: 0.1, ..rest },
        // Waits it out with the head on one side.
        Tone::Think => Pose { lean: 0.03, tilt: -0.12 * hand, brow_lift: 0.08, ..rest },
        // Looks where the hand is pointing, then back.
        Tone::Point => Pose { turn: -0.28 * from * swell(age - 0.45, 1.8), ..rest },
        Tone::Ask => Pose { lean: 0.04, nod: 0.02, tilt: -0.12 * hand, brow_lift: 0.12, ..rest },
        Tone::Warm => Pose {
            lean: 0.04,
            nod: 0.12 * nod,
            tilt: -0.08 * hand,
            smile: (0.8..2.4).contains(&age),
            brow_lift: 0.12,
            ..rest
        },
        Tone::Merry => {
            let shake = (phase * 9.).sin();
            Pose { lift: 0.01 * shake.abs(), nod: -0.06 + 0.03 * shake, smile: true, brow_lift: 0.2, ..rest }
        }
        Tone::Weary | Tone::Worry => {
            Pose { lean: 0.06, nod: 0.03 + 0.08 * nod, tilt: -0.14 * hand, brow: -0.15, ..rest }
        }
        // A gripe gets a dry look: head on one side, a slow nod.
        Tone::Gripe => Pose { nod: 0.1 * nod, tilt: -0.1 * hand, brow_lift: 0.15, ..rest },
        // Rocked back with the chin tucked, hands coming up, eyes half away.
        Tone::Cross => {
            let guard = Limb { raise: -0.22, out: 0.14, twist: 0.2, fold: -0.6 };
            // Folded arms and fists on hips stand their ground.
            let (lead, off) = match habit {
                Habit::Folded | Habit::Hips => (rest.lead, rest.off),
                _ => (guard, guard),
            };
            Pose {
                lean: -0.1,
                nod: 0.1,
                turn: -0.1 * hand,
                lead,
                off,
                brow: -0.22,
                brow_lift: 0.15,
                ..rest
            }
        }
        // Lets it land before answering with a slow nod.
        Tone::Sorry => Pose {
            nod: 0.05 + if age > 1.6 { 0.12 * nod } else { 0. },
            tilt: -0.06 * hand,
            ..rest
        },
        // Takes the no with a small drop of the head and shoulders.
        Tone::Refuse => Pose { lean: 0.06, lift: -0.012, nod: 0.15, brow: -0.2, ..rest },
        // Leans in to catch it, ear first; then it lands, and the head
        // comes up and back with the brows gone high.
        Tone::Confide => {
            let landed = ((age - 2.2) / 0.35).clamp(0., 1.);
            let settle = 1. - 0.5 * ((age - 3.2) / 1.2).clamp(0., 1.);
            Pose {
                lean: 0.11 * (1. - landed) - 0.07 * landed * settle,
                tilt: -0.16 * hand * (1. - landed),
                turn: 0.14 * hand * (1. - landed),
                nod: 0.04 * (1. - landed) - 0.1 * landed * settle,
                lift: 0.014 * landed * settle,
                brow_lift: 0.1 + 0.4 * landed * settle,
                ..rest
            }
        }
        // Told they are not believed: the palms come up and the head goes
        // over, as much as to say it is only what was heard.
        Tone::Doubt => {
            let up = swell(age - 0.6, 2.4);
            Pose {
                lift: 0.012 * up,
                tilt: -0.1 * hand,
                lead: rest.lead.towards(Limb { raise: -0.16, out: 0.3, twist: -1.0, fold: -1.25 }, up),
                brow_lift: 0.25 * up,
                ..rest
            }
        }
    }
}

/// The figure of resident `id` for their place in the line.
pub(crate) fn pose(cue: Cue, id: usize, phase: f32) -> Pose {
    pose_as(cue, id, phase, Habit::Loose)
}

/// The same, for someone whose habit is not free to them just now.
pub(crate) fn pose_as(cue: Cue, id: usize, phase: f32, habit: Habit) -> Pose {
    let hand = hand(id);
    match cue.part {
        Part::Speaking => speak(cue.tone, cue.age, phase, hand, habit),
        Part::Hearing => {
            let from = cue.with.map_or(1., self::hand);
            hear(cue.tone, cue.age, phase, hand, habit, from)
        }
        Part::Spoke => {
            // The feeling stays in the chest and head; the hands come
            // halfway back to where they live and stop marking words. A
            // gesture is over when it is made.
            let held = speak(cue.tone, 4., 0., hand, habit);
            let rest = idle(habit, phase);
            let back = if cue.tone.gesture() || cue.tone == Tone::Plain { 1. } else { 0.5 };
            Pose {
                lead: if back < 1. { held.lead.towards(rest.lead, back) } else { rest.lead },
                off: if back < 1. { held.off.towards(rest.off, back) } else { rest.off },
                lift: 0.,
                roll: 0.,
                turn: held.turn * (1. - back),
                smile: false,
                ..held
            }
        }
    }
}

/// How far each elbow is taken over by a line, and to what fold.
#[derive(Resource, Default)]
pub(crate) struct Folds(pub Vec<[(f32, f32); 2]>);

impl Folds {
    pub(crate) fn slot(&mut self, id: usize, side: f32) -> &mut (f32, f32) {
        if self.0.len() <= id {
            self.0.resize(id + 1, [(0., 0.); 2]);
        }
        &mut self.0[id][(side > 0.) as usize]
    }

    /// The fold to use in place of the ordinary `loose` one.
    pub(crate) fn blend(&self, id: usize, side: f32, loose: f32) -> f32 {
        match self.0.get(id) {
            Some(pair) => {
                let (fold, weight) = pair[(side > 0.) as usize];
                loose + (fold - loose) * weight
            }
            None => loose,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_lines_are_read_for_their_feeling() {
        for (line, want) in [
            ("I was out of line, Kira. I'm sorry.", Tone::Sorry),
            ("I'm sorry I sent you away, Hana. Can we talk now?", Tone::Sorry),
            ("I forgot. There's no better excuse than that.", Tone::Sorry),
            ("No, you've gone and spoiled it. Apology accepted.", Tone::Warm),
            ("It's forgotten.", Tone::Warm),
            ("Don't ask me about Pell.", Tone::Cross),
            ("We're not speaking, just now.", Tone::Cross),
            ("Not you. Not today.", Tone::Cross),
            ("So that's why you're here. Forget it.", Tone::Cross),
            ("I'm sick of this wind, Luz.", Tone::Gripe),
            ("More snow. I've had enough of it.", Tone::Gripe),
            ("Nobody else will mend nets, so it's me again.", Tone::Gripe),
            ("I'm dead on my feet, Niko.", Tone::Weary),
            ("Not yet, and I'm starving.", Tone::Weary),
            ("I can't get warm today.", Tone::Weary),
            ("Laid up with a cold, poor thing.", Tone::Worry),
            ("I haven't seen Mako in a while. All well at home?", Tone::Worry),
            ("Thanks, but I'd rather finish it myself.", Tone::Refuse),
            ("Not today. I've nothing left in me. Friday at the hall?", Tone::Weary),
            ("I can't do this yet. Please give me some time.", Tone::Refuse),
            ("I can't stop now, Hollis. Leave it by me. I'll have it after.", Tone::Refuse),
            ("What did you do before all this, Pell?", Tone::Ask),
            ("How much do you love me, Luz?", Tone::Ask),
            ("I'd have gone on till I dropped. Thank you, Hana.", Tone::Warm),
            ("It's good to see you, Niko.", Tone::Warm),
            ("You make it look easy to mend nets.", Tone::Warm),
            ("Really? Thank you!", Tone::Warm),
            ("Oh! Sorry. Yes, please.", Tone::Sorry),
            ("No. I'm about ready to eat the table.", Tone::Merry),
            ("You and Pell still thick as thieves?", Tone::Ask),
            ("I worked aboard the ferry.", Tone::Plain),
            ("The nets came in heavy.", Tone::Plain),
            // A line with no feeling to act may still have a gesture in it.
            ("At work, same as ever.", Tone::Shrug),
            ("I don't know how you manage to mend nets.", Tone::Shrug),
            ("Can we start over? Hello, Mako.", Tone::Greet),
            ("I don't think we've met. I'm Luz.", Tone::Greet),
            ("Morning, Pell.", Tone::Greet),
            ("I wonder how Niko is getting on. I'll go see.", Tone::Think),
            ("Give me a little time to think.", Tone::Think),
            ("I know. I do.", Tone::Yes),
            ("Getting there, Hana.", Tone::Yes),
            ("No, the stew.", Tone::No),
            ("I counted them twice and got two answers.", Tone::Count),
            ("How about we take turns? You go first.", Tone::Count),
            ("I saw your note at the Net Loft. I picked up your knife there.", Tone::Point),
            ("I could see you coming the whole way up.", Tone::Point),
            // A feeling still comes before a gesture.
            ("I don't know why, Kira, but I'm sorry.", Tone::Sorry),
            ("Hello! I've missed you.", Tone::Warm),
        ] {
            assert_eq!(tone(line), want, "{line}");
        }
    }

    fn cue(part: Part, tone: Tone, age: f32) -> Cue {
        Cue { part, tone, age, with: None }
    }

    const TONES: [Tone; 16] = [
        Tone::Ask, Tone::Warm, Tone::Merry, Tone::Weary, Tone::Gripe, Tone::Cross, Tone::Sorry,
        Tone::Refuse, Tone::Worry, Tone::Greet, Tone::Yes, Tone::No, Tone::Shrug, Tone::Think,
        Tone::Point, Tone::Count,
    ];

    #[test]
    fn everyone_has_a_way_of_standing_and_keeps_it() {
        // Every habit idle hands keep has a shape to talk out of, and
        // empty hands talk out of hanging arms.
        assert_eq!(Habit::of(None), Habit::Loose);
        for own in crate::business::Habit::OWN {
            assert_ne!(Habit::of(Some(own)), Habit::Loose, "{own:?}");
        }
        // Each is a different shape of the two arms.
        let hands = |h: Habit| {
            let p = idle(h, 0.);
            (reach(p.lead, 1.), reach(p.off, -1.))
        };
        for (i, a) in Habit::ALL.into_iter().enumerate() {
            for b in &Habit::ALL[i + 1..] {
                let apart = (hands(a).0 - hands(*b).0).length() + (hands(a).1 - hands(*b).1).length();
                assert!(apart > 0.2, "{a:?} stands like {b:?}: {apart}");
            }
        }
        // Folded arms are across the chest, fists on the hips are out at
        // the sides and low, clasped hands are behind the spine.
        let (lead, off) = hands(Habit::Folded);
        assert!(lead.x < 0.1 && off.x > -0.1 && lead.z > 0.05 && lead.y > -0.75, "{lead} {off}");
        let (lead, off) = hands(Habit::Hips);
        assert!(lead.z.abs() < 0.3 && off.z.abs() < 0.3 && lead.y < -0.3, "{lead} {off}");
        // The chin hand is the highest of any resting hand.
        assert!(hands(Habit::Chin).0.y > hands(Habit::Folded).0.y);
        // A plain remark moves the leading hand of every habit, and each
        // keeps something of where it rests.
        for h in Habit::ALL {
            let at = |phase: f32| pose_as(cue(Part::Speaking, Tone::Plain, 1.), 1, phase, h);
            let travel = (0..80)
                .map(|k| reach(at(k as f32 * 0.1).lead, 1.))
                .fold((Vec3::splat(9.), Vec3::splat(-9.)), |(lo, hi), p| (lo.min(p), hi.max(p)));
            assert!((travel.1 - travel.0).length() > 0.1, "{h:?}");
            // Listening and between lines it is the habit itself.
            assert_eq!(pose_as(cue(Part::Hearing, Tone::Plain, 1.), 1, 2., h), idle(h, 2.));
            // After a plain line or a gesture the hands go home.
            for tone in [Tone::Plain, Tone::Point, Tone::Greet] {
                let after = pose_as(cue(Part::Spoke, tone, 5.), 1, 2., h);
                assert_eq!((after.lead, after.off), (idle(h, 2.).lead, idle(h, 2.).off), "{h:?} {tone:?}");
            }
        }
    }

    #[test]
    fn a_gesture_is_made_once_and_answered() {
        let said = |tone, age| pose_as(cue(Part::Speaking, tone, age), 1, 1., Habit::Loose);
        // A greeting's hand is up beside the head, then comes down.
        let up = reach(said(Tone::Greet, 0.6).lead, 1.);
        let down = reach(said(Tone::Greet, 3.).lead, 1.);
        assert!(up.y > 0.1 && up.x > 0.1 && up.y > down.y + 0.3, "{up} {down}");
        // Whoever is greeted raises a hand back, later and lower.
        let heard = |tone, age| {
            pose_as(Cue { part: Part::Hearing, tone, age, with: Some(3) }, 1, 1., Habit::Loose)
        };
        let back = reach(heard(Tone::Greet, 1.2).lead, 1.);
        assert!(back.y > -0.3 && back.y < up.y, "{back}");
        assert_eq!(heard(Tone::Greet, 0.2), idle(Habit::Loose, 1.));
        // A pointing arm is nearly straight and well out to its own side.
        let point = said(Tone::Point, 0.8);
        assert!(point.lead.fold > -0.3 && reach(point.lead, 1.).x > 0.4);
        // The speaker looks along it, and the listener looks the same way:
        // resident 3 leads with the other hand, so it is to this one's +x.
        assert!(point.turn > 0.15);
        assert!(heard(Tone::Point, 1.3).turn > 0.15, "{}", heard(Tone::Point, 1.3).turn);
        // A shrug lifts the chest and both hands, and lets them drop.
        let (high, low) = (said(Tone::Shrug, 0.9), said(Tone::Shrug, 4.));
        assert!(high.lift > 0.015 && high.lift > low.lift);
        assert!(reach(high.lead, 1.).y > reach(low.lead, 1.).y + 0.1);
        assert!(reach(high.off, -1.).x < -0.3 && reach(high.lead, 1.).x > 0.3);
        // A yes nods more than once and then stops; a no turns the head both ways.
        let nods = |from: f32| (0..40).map(|k| said(Tone::Yes, from + k as f32 * 0.05).nod).fold(0., f32::max);
        assert!(nods(0.) > 0.2 && nods(4.) < 0.06);
        let turns = (0..40).map(|k| said(Tone::No, k as f32 * 0.05).turn);
        assert!(turns.clone().fold(0., f32::max) > 0.1 && turns.fold(0., f32::min) < -0.1);
        // Thinking takes the eyes off the listener and a hand to the chin.
        let think = said(Tone::Think, 1.);
        assert!(think.turn.abs() > 0.15 && reach(think.lead, 1.).y > -0.2);
        // The face and the feet treat a gesture as a plain remark.
        assert!(TONES[9..].iter().all(|t| t.gesture() && t.feeling() == Tone::Plain));
        assert!(TONES[..9].iter().all(|t| !t.gesture() && t.feeling() == *t));
    }

    /// Where the hand of an arm ends up, from the shoulder, in arm lengths.
    fn reach(limb: Limb, side: f32) -> Vec3 {
        let upper = limb.shoulder(side);
        upper * (Vec3::NEG_Y * 0.5 + Quat::from_rotation_x(limb.fold) * Vec3::NEG_Y * 0.5)
    }

    #[test]
    fn every_feeling_has_its_own_figure_and_none_breaks_the_body() {
        let mut seen: Vec<(Tone, Pose)> = vec![];
        for tone in TONES {
            for id in [1, 3] {
                for step in 0..600 {
                    let (age, phase) = (step as f32 * 0.02, step as f32 * 0.031 + id as f32);
                    for part in [Part::Speaking, Part::Spoke, Part::Hearing] {
                      for habit in Habit::ALL {
                        let p = pose_as(cue(part, tone, age), id, phase, habit);
                        // Nobody folds in half, snaps the neck or bends an elbow backwards.
                        assert!(p.lean.abs() < 0.3 && p.twist.abs() < 0.2 && p.roll.abs() < 0.1, "{tone:?}");
                        assert!(p.nod.abs() < 0.4 && p.tilt.abs() < 0.2 && p.turn.abs() < 0.3, "{tone:?}");
                        assert!(p.lift.abs() < 0.04);
                        for side in [-1., 1.] {
                            let limb = p.arm(side, hand(id));
                            assert!((-1.9..=0.).contains(&limb.fold), "{tone:?} {limb:?}");
                            assert!((-1.4..=0.4).contains(&limb.raise), "{tone:?} {limb:?}");
                            // A hand never passes through the chest to the far side.
                            let hand = reach(limb, side);
                            assert!(hand.x * side > -0.5, "{tone:?} {part:?} {hand}");
                        }
                      }
                    }
                }
            }
            let settled = pose_as(cue(Part::Speaking, tone, 1.), 1, 0., Habit::Loose);
            for (other, figure) in &seen {
                let apart = (settled.lean - figure.lean).abs()
                    + (settled.nod - figure.nod).abs()
                    + (settled.brow - figure.brow).abs()
                    + (reach(settled.lead, 1.) - reach(figure.lead, 1.)).length()
                    + (reach(settled.off, -1.) - reach(figure.off, -1.)).length();
                assert!(apart > 0.25, "{tone:?} looks like {other:?}: {apart}");
            }
            seen.push((tone, settled));
        }
    }

    #[test]
    fn the_body_says_what_the_line_means() {
        let said = |tone| pose(cue(Part::Speaking, tone, 0.75), 1, 1.);
        let heard = |tone| pose(cue(Part::Hearing, tone, 2.), 1, 1.);
        // An apology bows; anger and a question lean in; a refusal and a laugh lean away.
        assert!(said(Tone::Sorry).nod > 0.3 && said(Tone::Sorry).lean > 0.2);
        assert!(said(Tone::Cross).lean > 0.1 && said(Tone::Ask).lean > 0.);
        assert!(said(Tone::Refuse).lean < 0. && said(Tone::Merry).lean < 0.);
        // The hand to the heart is in front of the chest; the jabbing hand is far out ahead.
        let heart = reach(said(Tone::Warm).lead, 1.);
        assert!(heart.x < 0.05 && heart.z > 0.1 && heart.y > -0.6, "{heart}");
        let jab = reach(said(Tone::Cross).lead, 1.);
        assert!(jab.z > 0.6, "{jab}");
        // The fist is beside the hip, behind the jabbing hand.
        let hip = reach(said(Tone::Cross).off, -1.);
        assert!(hip.z < 0.25 && hip.y < -0.3, "{hip}");
        // Brows: knitted in anger, raised at the inner ends in apology.
        assert!(said(Tone::Cross).brow > 0.2 && said(Tone::Sorry).brow < -0.2);
        // Whoever is shouted at rocks back; whoever is refused sags.
        assert!(heard(Tone::Cross).lean < -0.05 && heard(Tone::Refuse).nod > 0.1);
        // A listener takes a moment before reacting at all.
        assert_eq!(pose(cue(Part::Hearing, Tone::Cross, 0.1), 1, 1.).lean, 0.);
        // The feeling outlasts the words, with the hands coming down.
        let after = pose(cue(Part::Spoke, Tone::Sorry, 6.), 1, 9.);
        assert!(after.nod > 0.2 && after.lead.raise > said(Tone::Sorry).lead.raise);
        // The two hands swap with handedness.
        let p = said(Tone::Cross);
        assert_eq!(p.arm(1., 1.), p.arm(-1., -1.));
        assert_ne!(p.arm(1., 1.), p.arm(-1., 1.));
    }
}
