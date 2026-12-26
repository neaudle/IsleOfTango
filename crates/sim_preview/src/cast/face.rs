//! One face per resident, decided in one place.
//!
//! Lids, brows and mouth used to be switched on and off each by their own
//! rule. Here a single `Look` is worked out for every resident each frame
//! from who they are (`Nature`), how they feel, what their hands are doing
//! and the line on screen, and is eased toward so that a face travels from
//! one feeling to the next instead of snapping. The eyes, brows and muzzle
//! only draw it.
use super::acting::{self, Cue, Part, Tone};
use super::{eyes, mouth};
use crate::bridge::Feed;
use bevy::prelude::*;
use sim_core::Act;

/// The shape of a face at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Look {
    /// How far the upper lid of each eye has come down, 0 to 1: the eye on
    /// the -x side first.
    pub lid: [f32; 2],
    /// The slope of the lid's edge: positive drops its inner end (a glare),
    /// negative its outer end (sorrow).
    pub slant: f32,
    /// How far the cheek pushes the lower lid up, 0 to 0.7. With the upper
    /// lid shut on it the eye is the arch of a smile.
    pub cheek: f32,
    /// Brows: inner ends down when positive, up when negative; and the lift
    /// of each, in iris heights.
    pub brow_tilt: f32,
    pub brow_lift: [f32; 2],
    /// The mouth: how far open, the turn of its corners from -1 to 1, and
    /// whether the teeth show, the tongue tip is out.
    pub open: f32,
    pub curve: f32,
    pub teeth: f32,
    pub blep: f32,
}

/// What a resident's face does when nothing is asked of it. Nobody shares
/// all of it with their neighbour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Nature {
    /// Where the lids rest: from wide awake to hooded.
    pub lid: f32,
    /// One lid resting lower than the other: positive is the -x eye.
    pub skew: f32,
    /// The resting turn of the mouth: some faces are dour, some pleasant.
    pub curve: f32,
    /// One brow carried higher than the other, on the -x side.
    pub brow: f32,
    /// Puts the tip of the tongue out when busy with the hands.
    pub blep: bool,
}

fn mix(id: usize) -> usize {
    let x = (id as u64 ^ 0x9e37_79b9).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (x >> 24) as usize
}

pub(crate) fn nature(id: usize) -> Nature {
    let h = mix(id);
    Nature {
        lid: [0.05, 0.12, 0.12, 0.2, 0.28, 0.38][h % 6],
        skew: [0., 0., 0., 0.14, 0., 0., -0.14][(h / 6) % 7],
        curve: [-0.3, 0., 0., 0.15, 0.3][(h / 42) % 5],
        brow: [0., 0., 0.14, 0., 0.][(h / 210) % 5],
        blep: (h / 1050) % 5 == 0,
    }
}

/// What the face is answering to this frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Inputs {
    pub act: Act,
    pub spirits: f32,
    pub drowsy: bool,
    /// Laughing aloud: in good spirits and in one of the spells of it.
    pub laugh: bool,
    pub cue: Option<Cue>,
    /// The syllable in the mouth, 0 to 1 (`mouth::open`).
    pub speech: f32,
    /// In a blink now.
    pub blink: bool,
    /// Knocked about by the bot.
    pub jolt: Option<crate::tumble::Jolt>,
    /// Real seconds, offset per resident.
    pub t: f32,
}

fn swell(age: f32, from: f32, to: f32) -> bool {
    (from..to).contains(&age)
}

/// The face `id` wants for `on`.
pub(crate) fn want(id: usize, on: Inputs) -> Look {
    let n = nature(id);
    if on.act == Act::Sleep {
        return Look { lid: [1.; 2], brow_lift: [-0.22; 2], curve: 0.1, ..default() };
    }
    let (down, up) = ((-on.spirits).max(0.), on.spirits.max(0.));
    let lift = 0.18 * up;
    let mut l = Look {
        lid: [n.lid + n.skew.max(0.), n.lid + (-n.skew).max(0.)],
        slant: -0.32 * down,
        cheek: 0.22 * up,
        brow_tilt: -0.36 * down - 0.09 * up,
        brow_lift: [lift + n.brow, lift],
        open: on.speech,
        curve: (on.spirits * 1.7 + n.curve * (1. - on.spirits.abs())).clamp(-1., 1.),
        ..default()
    };
    if on.drowsy {
        l.lid = l.lid.map(|lid| (lid + 0.36).min(0.72));
        l.slant -= 0.1;
        l.brow_lift = l.brow_lift.map(|b| b - 0.3);
    }
    let talking = on.cue.is_some() || on.act == Act::Talk;
    match on.act {
        // Busy hands narrow the eyes on the work, and some tongues come out.
        Act::Work | Act::MendBoat | Act::Assist if !talking => {
            l.lid = l.lid.map(|lid| lid.max(0.2) + 0.06);
            l.slant += 0.14;
            l.brow_tilt += 0.1;
            if n.blep {
                l.blep = 1.;
            }
        }
        // Chewing: a few bites, then a swallow.
        Act::Eat if !talking && !on.laugh => {
            let bout = (on.t * 0.31).rem_euclid(1.);
            if bout < 0.7 {
                l.open = l.open.max(0.3 * (on.t * 7.5).sin().max(0.));
            }
            l.cheek += 0.1;
        }
        _ => {}
    }
    if on.laugh {
        laugh(&mut l, on.t, 0.85);
    }
    if let Some(cue) = on.cue {
        match cue.part {
            Part::Speaking => said(&mut l, &n, id, cue.tone, cue.age, on.t, true),
            Part::Spoke => said(&mut l, &n, id, cue.tone, 4., on.t, false),
            Part::Hearing if cue.age >= acting::TAKE_IN => heard(&mut l, &n, id, cue.tone, cue.age, on.t),
            Part::Hearing => {}
        }
    }
    if on.blink {
        l.lid = [1.; 2];
    }
    if let Some(jolt) = on.jolt {
        jolted(&mut l, jolt, on.blink);
    }
    l.lid = l.lid.map(|lid| lid.clamp(0., 1.));
    l.cheek = l.cheek.clamp(0., 0.7);
    l.curve = l.curve.clamp(-1., 1.);
    l
}

/// Shoved, floored, and back up with something to say about it. Whatever
/// the face was doing gives way.
fn jolted(l: &mut Look, jolt: crate::tumble::Jolt, blink: bool) {
    use crate::tumble::Jolt;
    l.blep = 0.;
    l.cheek = 0.;
    match jolt {
        // Eyes wide, brows up, a yelp: the more the further over.
        Jolt::Reeling(far) => {
            let far = far.clamp(0.3, 1.);
            l.lid = [0.; 2];
            l.slant = 0.;
            l.brow_tilt = -0.12;
            l.brow_lift = [0.3 + 0.5 * far; 2];
            l.open = 0.25 + 0.6 * far;
            l.curve = -0.4;
            l.teeth = if far > 0.7 { 1. } else { 0. };
        }
        // Screwed shut against the ground, teeth set.
        Jolt::Down => {
            l.lid = [1.; 2];
            l.slant = 0.5;
            l.cheek = 0.45;
            l.brow_tilt = 0.3;
            l.brow_lift = [-0.2; 2];
            l.open = 0.;
            l.curve = -1.;
            l.teeth = 1.;
        }
        // The look: flat for a nudge, a full glare for a fall.
        Jolt::Glaring(fell) => {
            l.lid = if blink { [1.; 2] } else if fell { [0.3; 2] } else { [0.42, 0.3] };
            l.slant = if fell { 0.55 } else { 0.25 };
            l.cheek = if fell { 0.25 } else { 0. };
            l.brow_tilt = if fell { 0.36 } else { 0.2 };
            l.brow_lift = if fell { [-0.22; 2] } else { [-0.1, 0.25] };
            l.open = 0.;
            l.curve = if fell { -1. } else { -0.6 };
            l.teeth = if fell { 1. } else { 0. };
        }
    }
}

/// Eyes shut in arches, the mouth wide and shaking.
fn laugh(l: &mut Look, t: f32, wide: f32) {
    l.lid = [1.; 2];
    l.cheek = 0.62;
    l.curve = 1.;
    l.teeth = 1.;
    l.open = l.open.max(wide - 0.08 + 0.08 * (t * 31.).sin());
    l.brow_lift = l.brow_lift.map(|b| b + 0.25);
    l.brow_tilt = -0.05;
}

/// The eye on the side of the leading hand takes index `lead`.
fn sides(id: usize) -> (usize, usize) {
    if acting::hand(id) > 0. { (1, 0) } else { (0, 1) }
}

fn said(l: &mut Look, n: &Nature, id: usize, tone: Tone, age: f32, t: f32, aloud: bool) {
    let (lead, off) = sides(id);
    match tone {
        Tone::Plain | Tone::Greet | Tone::Yes | Tone::No | Tone::Shrug | Tone::Think | Tone::Point | Tone::Count => {}
        // Eyes wide, one brow well up.
        Tone::Ask => {
            l.lid = l.lid.map(|lid| lid * 0.4);
            l.brow_lift[lead] += 0.5;
            l.brow_lift[off] += 0.18;
            l.brow_tilt -= 0.08;
        }
        // The whole face softens, and the eyes shut over the first of it.
        Tone::Warm => {
            l.cheek = 0.4;
            l.curve = 1.;
            l.slant = -0.08;
            l.brow_tilt = -0.06;
            l.brow_lift = l.brow_lift.map(|b| b + 0.15);
            if aloud && age < 1.6 {
                l.lid = [1.; 2];
                l.cheek = 0.62;
            }
        }
        Tone::Merry => {
            if aloud {
                laugh(l, t, 0.9);
            } else {
                // The grin that is left when the laugh has gone.
                l.lid = l.lid.map(|lid| lid.max(0.3));
                l.cheek = 0.45;
                l.curve = 1.;
                l.teeth = 1.;
                l.brow_lift = l.brow_lift.map(|b| b + 0.2);
            }
        }
        // Lids at half mast, drooping outward; shut over the sigh.
        Tone::Weary => {
            l.lid = l.lid.map(|lid| (lid + 0.3).max(0.55));
            l.slant = -0.3;
            l.curve = l.curve.min(-0.45);
            l.brow_tilt = -0.3;
            l.brow_lift = l.brow_lift.map(|b| b - 0.15);
            if aloud && swell(age, 0.25, 1.2) {
                l.lid = [1.; 2];
            }
        }
        // A flat, lopsided look at the sky.
        Tone::Gripe => {
            l.lid[lead] = 0.3;
            l.lid[off] = 0.5;
            l.slant = 0.2;
            l.curve = -0.7;
            l.brow_tilt = 0.18;
            l.brow_lift[lead] += 0.34;
            l.brow_lift[off] -= 0.08;
        }
        // A glare under knitted brows, the teeth showing.
        Tone::Cross => {
            l.lid = [0.3; 2];
            l.slant = 0.55;
            l.cheek = 0.3;
            l.curve = -1.;
            l.teeth = 1.;
            l.brow_tilt = 0.36;
            l.brow_lift = l.brow_lift.map(|b| b - 0.22);
        }
        // Lids low and sloping away; shut through the bow.
        Tone::Sorry => {
            l.lid = [0.5; 2];
            l.slant = -0.5;
            l.curve = -0.75;
            l.brow_tilt = -0.38;
            l.brow_lift = l.brow_lift.map(|b| b - 0.05);
            if aloud && swell(age, 0.3, 1.3) {
                l.lid = [1.; 2];
            }
        }
        // Eyes shut for the first shake of the head, then level.
        Tone::Refuse => {
            l.lid = l.lid.map(|lid| lid.max(0.36));
            l.slant = 0.12;
            l.curve = l.curve.min(-0.35);
            l.brow_tilt = 0.1;
            if aloud && age < 0.7 {
                l.lid = [1.; 2];
            }
        }
        // Relishing it: one lid well down, the other eye bright, a brow up
        // and half a smile. Wide for the glance round first.
        Tone::Confide => {
            if aloud && age < 0.8 {
                l.lid = [0.05; 2];
                l.brow_lift = l.brow_lift.map(|b| b + 0.3);
            } else {
                l.lid[lead] = 0.55;
                l.lid[off] = 0.22;
                l.slant = 0.1;
                l.cheek = 0.25;
                l.curve = 0.5;
                l.brow_lift[off] += 0.38;
                l.brow_lift[lead] -= 0.05;
            }
        }
        // Down the nose: both lids low and level, one brow high, a flat mouth.
        Tone::Doubt => {
            l.lid = [0.5; 2];
            l.slant = 0.08;
            l.curve = -0.4;
            l.brow_tilt = 0.1;
            l.brow_lift[lead] += 0.5;
            l.brow_lift[off] -= 0.1;
        }
        // Wide eyes under brows drawn up in the middle, the mouth not quite shut.
        Tone::Worry => {
            l.lid = [0.03; 2];
            l.slant = -0.4;
            l.cheek = 0.;
            l.curve = -0.6;
            l.brow_tilt = -0.32;
            l.brow_lift = l.brow_lift.map(|b| b + 0.25);
            if aloud {
                l.open = l.open.max(0.18);
            }
        }
    }
    let _ = n;
}

fn heard(l: &mut Look, n: &Nature, id: usize, tone: Tone, age: f32, t: f32) {
    let (lead, off) = sides(id);
    match tone {
        Tone::Plain | Tone::Greet | Tone::Yes | Tone::No | Tone::Shrug | Tone::Think | Tone::Point | Tone::Count => {}
        Tone::Ask => {
            l.lid = l.lid.map(|lid| lid * 0.5);
            l.brow_lift = l.brow_lift.map(|b| b + 0.15);
        }
        // The smile arrives, and shuts the eyes for a while.
        Tone::Warm => {
            l.cheek = 0.36;
            l.curve = 1.;
            l.brow_lift = l.brow_lift.map(|b| b + 0.12);
            if swell(age, 0.8, 2.4) {
                l.lid = [1.; 2];
                l.cheek = 0.62;
            }
        }
        Tone::Merry => laugh(l, t + 0.4, 0.62),
        // Concern.
        Tone::Weary | Tone::Worry => {
            l.slant = -0.26;
            l.brow_tilt -= 0.16;
            l.curve = l.curve.min(-0.3);
        }
        // The dry look: one lid down, one brow up, a wry mouth.
        Tone::Gripe => {
            l.lid[lead] = 0.52;
            l.lid[off] = 0.26;
            l.slant = 0.;
            l.curve = 0.35;
            l.brow_lift[off] += 0.34;
        }
        // Struck: eyes wide and mouth open, then hurt.
        Tone::Cross => {
            if age < 1.2 {
                l.lid = [0.; 2];
                l.cheek = 0.;
                l.brow_lift = l.brow_lift.map(|b| b + 0.5);
                l.brow_tilt = -0.1;
                l.open = 0.32;
                l.curve = -0.2;
            } else {
                l.lid = l.lid.map(|lid| lid.max(0.25));
                l.slant = -0.42;
                l.curve = -0.85;
                l.brow_tilt = -0.28;
            }
        }
        // Guarded while it lands, then it eases.
        Tone::Sorry => {
            if age < 1.6 {
                l.lid = l.lid.map(|lid| lid.max(0.4));
                l.slant = 0.12;
                l.curve = l.curve.min(-0.2);
            } else {
                l.lid = l.lid.map(|lid| lid.max(n.lid + 0.08));
                l.cheek = 0.2;
                l.curve = l.curve.max(0.45);
            }
        }
        // Narrowed to catch it; then it lands, and the eyes and mouth open.
        Tone::Confide => {
            if age < 2.2 {
                l.lid = l.lid.map(|lid| lid.max(0.3));
                l.brow_tilt += 0.1;
            } else if age < 4.2 {
                l.lid = [0.; 2];
                l.cheek = 0.;
                l.brow_lift = l.brow_lift.map(|b| b + 0.5);
                l.brow_tilt = -0.08;
                l.open = 0.3;
            } else {
                l.lid = l.lid.map(|lid| lid * 0.5);
                l.brow_lift = l.brow_lift.map(|b| b + 0.2);
            }
        }
        // Not believed: the brows go up and the mouth goes wry.
        Tone::Doubt => {
            l.brow_lift = l.brow_lift.map(|b| b + 0.3);
            l.curve = l.curve.min(-0.2);
            l.lid[off] = l.lid[off].max(0.3);
        }
        // Let down: one long blink, and the face falls.
        Tone::Refuse => {
            l.slant = -0.3;
            l.curve = l.curve.min(-0.5);
            l.brow_tilt -= 0.2;
            if swell(age, 0.5, 1.0) {
                l.lid = [1.; 2];
            }
        }
    }
}

/// Every resident's face as it is drawn this frame.
#[derive(Resource, Default)]
pub(crate) struct Faces(pub Vec<Look>);

impl Faces {
    pub(crate) fn of(&self, id: usize) -> Look {
        self.0.get(id).copied().unwrap_or_default()
    }
}

fn toward(from: f32, to: f32, rate: f32, dt: f32) -> f32 {
    from + (to - from) * (1. - (-rate * dt).exp())
}

/// Move `now` toward `want` over `dt` seconds. Lids shut faster than they
/// open, the mouth keeps up with its syllables, and the rest of the face
/// takes a moment to arrive.
pub(crate) fn ease(now: Look, want: Look, dt: f32) -> Look {
    let lid = |a: f32, b: f32| toward(a, b, if b > a { 38. } else { 17. }, dt);
    Look {
        lid: [lid(now.lid[0], want.lid[0]), lid(now.lid[1], want.lid[1])],
        slant: toward(now.slant, want.slant, 8., dt),
        cheek: toward(now.cheek, want.cheek, 10., dt),
        brow_tilt: toward(now.brow_tilt, want.brow_tilt, 7., dt),
        brow_lift: [
            toward(now.brow_lift[0], want.brow_lift[0], 9., dt),
            toward(now.brow_lift[1], want.brow_lift[1], 9., dt),
        ],
        open: toward(now.open, want.open, 30., dt),
        curve: toward(now.curve, want.curve, 6., dt),
        teeth: toward(now.teeth, want.teeth, 12., dt),
        blep: toward(now.blep, want.blep, 5., dt),
    }
}

/// When each resident last began a line of their own.
#[derive(Default)]
pub(crate) struct Turns(Vec<(bool, f32)>);

/// How long the blink lasts that someone starts their own line with, and
/// how long the brows stay up after it.
const TURN_BLINK: f32 = 0.17;
const BROW_HOLD: f32 = 0.7;

pub(crate) fn update(
    feed: Res<Feed>,
    time: Res<Time<Real>>,
    stage: Res<acting::Stage>,
    mut contexts: bevy_egui::EguiContexts,
    mut faces: ResMut<Faces>,
    mut turns: Local<Turns>,
    rehearsal: Option<Res<crate::rehearse::Rehearsal>>,
) {
    let now = time.elapsed_secs();
    let dt = time.delta_secs().min(0.1);
    let poses = &feed.view.poses;
    let fresh = faces.0.len() != poses.len();
    faces.0.resize(poses.len(), Look::default());
    turns.0.resize(poses.len(), (false, f32::MIN));
    let ctx = contexts.ctx_mut().ok();
    let jolts = crate::tumble::jolts(&feed);
    for (id, pose) in poses.iter().enumerate() {
        let staged = stage.cue(id);
        // A rehearsed line moves the mouth of whoever was given it.
        let rehearsed = rehearsal.is_some() && staged.is_some();
        let line = if rehearsed {
            staged.map(|cue| cue.part == Part::Speaking)
        } else if matches!(pose.act, Act::Talk | Act::Assist) {
            ctx.as_deref().and_then(|ctx| mouth::cue(ctx, id, pose.partner))
        } else {
            None
        };
        let with = pose.partner.filter(|&other| {
            pose.act == Act::Talk
                && poses.get(other).is_some_and(|p| p.act == Act::Talk && p.partner == Some(id))
        });
        // A favour asked in the middle of helping is still said aloud.
        let aloud = rehearsed || (pose.act == Act::Assist && line.is_some());
        let act = if aloud { Act::Talk } else { pose.act };
        let speech = mouth::open(act, false, now, id, with, line);
        // People blink as they take their turn, and the brows go up with it.
        let speaking = line == Some(true);
        let turn = &mut turns.0[id];
        if speaking && !turn.0 {
            turn.1 = now;
        }
        turn.0 = speaking;
        let since = if speaking { now - turn.1 } else { f32::MAX };
        let blink = !rehearsed && (eyes::shut(pose.drowsy, now, id, line) || since < TURN_BLINK);
        let mut look = want(id, Inputs {
            act,
            spirits: pose.spirits,
            drowsy: pose.drowsy,
            laugh: pose.pleased && eyes::smiling(now, id) && !rehearsed,
            cue: staged,
            speech,
            blink,
            jolt: jolts.iter().find(|(who, _)| *who == id).map(|(_, jolt)| *jolt),
            t: now + id as f32 * 1.37,
        });
        if pose.act != Act::Sleep {
            let talk = match line {
                Some(true) if since < BROW_HOLD => 0.45,
                Some(true) => 0.16,
                Some(false) => 0.08,
                None => 0.,
            };
            look.brow_lift = look.brow_lift.map(|b| b + talk);
        }
        faces.0[id] = if fresh { look } else { ease(faces.0[id], look, dt) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(act: Act) -> Inputs {
        Inputs { act, spirits: 0., drowsy: false, laugh: false, cue: None, speech: 0., blink: false, jolt: None, t: 3. }
    }

    #[test]
    fn the_bot_shows_in_a_face() {
        use crate::tumble::Jolt;
        let jolt = |jolt| want(7, Inputs { jolt: Some(jolt), spirits: 0.8, laugh: true, ..on(Act::Eat) });
        // Shoved: eyes wide and a yelp, whatever they were laughing at.
        let nudged = jolt(Jolt::Reeling(0.2));
        let going = jolt(Jolt::Reeling(1.));
        assert!(nudged.lid == [0.; 2] && nudged.open > 0.2 && nudged.brow_lift[0] > 0.4);
        assert!(going.open > nudged.open + 0.3 && going.brow_lift[0] > nudged.brow_lift[0]);
        // Down: screwed shut. Up again: a glare for a fall, a flat look for a nudge.
        let down = jolt(Jolt::Down);
        assert!(down.lid == [1.; 2] && down.teeth == 1. && down.open == 0.);
        let (glare, look) = (jolt(Jolt::Glaring(true)), jolt(Jolt::Glaring(false)));
        assert!(glare.slant > 0.5 && glare.teeth == 1. && glare.curve == -1.);
        assert!(look.slant < glare.slant && look.teeth == 0. && look.lid[0] != look.lid[1]);
        assert!([nudged, going, down, glare, look].iter().all(|l| l.cheek < 0.5 && l.curve < 0.));
    }

    fn cue(part: Part, tone: Tone, age: f32) -> Option<Cue> {
        Some(Cue { part, tone, age, with: None })
    }

    #[test]
    fn faces_at_rest_differ_from_one_resident_to_the_next() {
        let looks: Vec<Look> = (0..300).map(|id| want(id, on(Act::Wait))).collect();
        let mut distinct = looks.clone();
        distinct.dedup_by(|a, b| a == b);
        let mut kinds: Vec<String> = looks.iter().map(|l| format!("{l:?}")).collect();
        kinds.sort();
        kinds.dedup();
        assert!(kinds.len() > 40, "{}", kinds.len());
        // Some are hooded, some wide-eyed, some lopsided, some dour; and
        // nobody at rest is shut-eyed, baring teeth or grinning.
        assert!(looks.iter().any(|l| l.lid[0] > 0.35) && looks.iter().any(|l| l.lid[0] < 0.08));
        assert!(looks.iter().any(|l| l.lid[0] != l.lid[1]));
        assert!(looks.iter().any(|l| l.curve < -0.2) && looks.iter().any(|l| l.curve > 0.2));
        assert!(looks.iter().all(|l| l.lid.iter().all(|c| *c < 0.6) && l.teeth == 0. && l.open == 0.));
        let smiling = looks.iter().filter(|l| l.curve > 0.1).count();
        assert!(smiling * 2 < looks.len(), "{smiling}: not every face smiles");
    }

    #[test]
    fn each_feeling_has_its_own_face() {
        let face = |tone, part, age| want(1, Inputs { cue: cue(part, tone, age), speech: 0.5, ..on(Act::Talk) });
        let said = |tone| face(tone, Part::Speaking, 2.);
        // A glare slopes the lids inward and bares the teeth; sorrow slopes them away.
        let cross = said(Tone::Cross);
        assert!(cross.slant > 0.4 && cross.teeth == 1. && cross.curve < -0.8 && cross.brow_tilt > 0.3);
        let sorry = said(Tone::Sorry);
        assert!(sorry.slant < -0.4 && sorry.teeth == 0. && sorry.brow_tilt < -0.3);
        // A laugh shuts the eyes in arches over a wide mouth.
        let merry = said(Tone::Merry);
        assert!(merry.lid == [1.; 2] && merry.cheek > 0.5 && merry.open > 0.7 && merry.curve == 1.);
        // Worry opens the eyes; weariness nearly shuts them.
        assert!(said(Tone::Worry).lid[0] < 0.05 && said(Tone::Weary).lid[0] > 0.5);
        // A question and a gripe are lopsided.
        let ask = said(Tone::Ask);
        assert!((ask.brow_lift[0] - ask.brow_lift[1]).abs() > 0.25);
        let gripe = said(Tone::Gripe);
        assert!(gripe.lid[0] != gripe.lid[1]);
        // The bow of an apology and the sigh are made with the eyes shut.
        assert_eq!(face(Tone::Sorry, Part::Speaking, 0.8).lid, [1.; 2]);
        assert_eq!(face(Tone::Weary, Part::Speaking, 0.8).lid, [1.; 2]);
        // The feeling stays when the words are done, with the mouth shut.
        let after = want(1, Inputs { cue: cue(Part::Spoke, Tone::Cross, 6.), ..on(Act::Talk) });
        assert!(after.slant > 0.4 && after.open == 0. && after.teeth == 1.);
        let grin = want(1, Inputs { cue: cue(Part::Spoke, Tone::Merry, 6.), ..on(Act::Talk) });
        assert!(grin.lid[0] < 0.6 && grin.teeth == 1. && grin.open == 0.);
    }

    #[test]
    fn a_listener_answers_with_their_own_face() {
        let hear = |tone, age| want(2, Inputs { cue: cue(Part::Hearing, tone, age), ..on(Act::Talk) });
        // Nothing before the words have landed.
        assert_eq!(hear(Tone::Cross, 0.1), want(2, on(Act::Talk)));
        // Shouted at: eyes wide and mouth open, then hurt.
        let struck = hear(Tone::Cross, 0.6);
        assert!(struck.lid == [0.; 2] && struck.open > 0.2 && struck.brow_lift[0] > 0.4);
        let hurt = hear(Tone::Cross, 2.5);
        assert!(hurt.slant < -0.3 && hurt.curve < -0.7 && hurt.open == 0.);
        // An apology is weighed before it is accepted.
        assert!(hear(Tone::Sorry, 1.).curve < 0. && hear(Tone::Sorry, 3.).curve > 0.4);
        // A gripe gets one lid and one brow.
        let dry = hear(Tone::Gripe, 2.);
        assert!((dry.lid[0] - dry.lid[1]).abs() > 0.2 && (dry.brow_lift[0] - dry.brow_lift[1]).abs() > 0.3);
        // Laughter is caught.
        assert!(hear(Tone::Merry, 1.).open > 0.4);
    }

    #[test]
    fn work_food_sleep_and_tiredness_show() {
        let rest = want(4, on(Act::Wait));
        let busy = want(4, on(Act::Work));
        assert!(busy.slant > rest.slant && busy.lid[0] > rest.lid[0]);
        // Some tongues come out over the work, and go in again to talk.
        let tongues: Vec<usize> = (0..300).filter(|id| want(*id, on(Act::Work)).blep == 1.).collect();
        assert!((20..120).contains(&tongues.len()), "{}", tongues.len());
        let id = tongues[0];
        assert_eq!(want(id, on(Act::Wait)).blep, 0.);
        assert_eq!(want(id, Inputs { cue: cue(Part::Speaking, Tone::Plain, 1.), ..on(Act::Work) }).blep, 0.);
        // Someone eating chews.
        let chews = (0..400).filter(|s| want(4, Inputs { t: *s as f32 * 0.02, ..on(Act::Eat) }).open > 0.15).count();
        assert!((40..300).contains(&chews), "{chews}");
        assert_eq!(want(4, on(Act::Sleep)).lid, [1.; 2]);
        let tired = want(4, Inputs { drowsy: true, ..on(Act::Wait) });
        assert!(tired.lid[0] > rest.lid[0] + 0.25 && tired.lid[0] < 0.8);
        assert_eq!(want(4, Inputs { blink: true, ..on(Act::Wait) }).lid, [1.; 2]);
    }

    #[test]
    fn a_face_travels_and_arrives() {
        let (from, to) = (want(1, on(Act::Wait)), want(1, Inputs { cue: cue(Part::Speaking, Tone::Cross, 2.), ..on(Act::Talk) }));
        let mut face = from;
        let mut steps = 0;
        while (face.slant - to.slant).abs() > 0.02 {
            let next = ease(face, to, 1. / 60.);
            assert!(next.slant > face.slant && next.slant <= to.slant);
            face = next;
            steps += 1;
        }
        // Between a tenth of a second and three quarters.
        assert!((6..45).contains(&steps), "{steps}");
        // A blink is shut within three frames and takes longer to open.
        let mut lid = 0.1;
        for _ in 0..3 {
            lid = ease(Look { lid: [lid; 2], ..default() }, Look { lid: [1.; 2], ..default() }, 1. / 60.).lid[0];
        }
        assert!(lid > 0.8, "{lid}");
        let open = ease(Look { lid: [1.; 2], ..default() }, Look::default(), 3. / 60.).lid[0];
        assert!(open > 0.3, "{open}");
    }
}
