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
}

impl Tone {
    pub(crate) const ALL: [Tone; 10] = [
        Tone::Plain, Tone::Ask, Tone::Warm, Tone::Merry, Tone::Weary, Tone::Gripe, Tone::Cross,
        Tone::Sorry, Tone::Refuse, Tone::Worry,
    ];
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
    if any(text, &[
        "sorry", "apolog", "my fault", "out of line", "i forgot", "forgive", "decent excuse",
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
    if text.contains('!') || any(text, &["funny", "laugh", "thick as thieves", "eat the table", "ha,"]) {
        return Tone::Merry;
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

    /// The cue, when it asks for more than ordinary talking.
    pub(crate) fn acted(&self, id: usize) -> Option<Cue> {
        self.cue(id).filter(|cue| cue.tone != Tone::Plain)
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

/// How long a listener takes to answer what they hear with their body.
pub(crate) const TAKE_IN: f32 = 0.35;

fn speak(tone: Tone, age: f32, phase: f32, hand: f32) -> Pose {
    // The stress of the words, and the slower travel of a phrase.
    let beat = (phase * 4.1).sin() * (0.6 + 0.4 * (phase * 1.3).sin());
    let slow = (phase * 1.3).sin();
    match tone {
        Tone::Plain => Pose { lead: Limb::REST, off: Limb::REST, ..default() },
        // Leaning in with the head on one side and an open hand held out.
        Tone::Ask => Pose {
            lean: 0.07,
            nod: -0.05,
            tilt: 0.15 * hand,
            lead: Limb { raise: -0.58 + 0.06 * beat, out: 0.3, twist: -0.35, fold: -0.8 },
            off: Limb::REST,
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
                off: Limb::REST,
                brow: 0.1,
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

fn hear(tone: Tone, age: f32, phase: f32, hand: f32) -> Pose {
    let rest = Pose { lead: Limb::REST, off: Limb::REST, ..default() };
    if age < TAKE_IN {
        return rest;
    }
    let nod = (phase * 1.6).sin().max(0.).powi(3);
    match tone {
        Tone::Plain => rest,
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
            Pose {
                lean: -0.1,
                nod: 0.1,
                turn: -0.1 * hand,
                lead: guard,
                off: guard,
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
    }
}

/// The figure of resident `id` for their place in the line.
pub(crate) fn pose(cue: Cue, id: usize, phase: f32) -> Pose {
    let hand = hand(id);
    match cue.part {
        Part::Speaking => speak(cue.tone, cue.age, phase, hand),
        Part::Hearing => hear(cue.tone, cue.age, phase, hand),
        Part::Spoke => {
            // The feeling stays in the chest and head; the hands come
            // halfway down and stop marking words.
            let held = speak(cue.tone, 4., 0., hand);
            Pose {
                lead: held.lead.towards(Limb::REST, 0.5),
                off: held.off.towards(Limb::REST, 0.5),
                lift: 0.,
                roll: 0.,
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
            ("At work, same as ever.", Tone::Plain),
        ] {
            assert_eq!(tone(line), want, "{line}");
        }
    }

    fn cue(part: Part, tone: Tone, age: f32) -> Cue {
        Cue { part, tone, age, with: None }
    }

    const TONES: [Tone; 9] = [
        Tone::Ask, Tone::Warm, Tone::Merry, Tone::Weary, Tone::Gripe, Tone::Cross, Tone::Sorry,
        Tone::Refuse, Tone::Worry,
    ];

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
                        let p = pose(cue(part, tone, age), id, phase);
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
            let settled = pose(cue(Part::Speaking, tone, 2.), 1, 0.);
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
