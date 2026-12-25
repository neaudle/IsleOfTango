//! An open mouth for the generated humans. Their lips are modelled as a
//! closed line, so the dark of an open mouth is made here from that line
//! once its mesh has loaded: an oval hanging from the middle of the lips.
//! It is hidden while the mouth is shut, opens and closes in syllables
//! while its owner has the floor in a talk, and stays wide for a laugh.
use super::eyes;
use crate::bridge::Feed;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use sim_core::Act;

/// The colour a design's lips were modelled with, which names their primitive.
pub(crate) fn lips(key: &str) -> Option<u32> {
    Some(match key {
        "human" | "human-c" | "human-d" => 0x7a3f3a,
        "human-b" => 0x9a4a48,
        _ => return None,
    })
}

/// The open mouth of resident `.0`.
#[derive(Component)]
pub(crate) struct Mouth(pub usize);

/// A mouth still waiting for the lips it is shaped from.
#[derive(Component)]
pub(crate) struct Unshaped {
    key: &'static str,
    lips: Handle<Mesh>,
}

/// The oval of each design and where its top edge hangs.
#[derive(Resource, Default)]
pub(crate) struct Mouths(HashMap<&'static str, (Handle<Mesh>, Vec3)>);

pub(crate) fn spawn(
    lip: &mut ChildSpawnerCommands,
    id: usize,
    key: &'static str,
    lips: &Handle<Mesh>,
    ink: &Handle<StandardMaterial>,
) {
    lip.spawn((
        Mouth(id),
        Unshaped {
            key,
            lips: lips.clone(),
        },
        MeshMaterial3d(ink.clone()),
        Transform::IDENTITY,
        Visibility::Hidden,
        NotShadowCaster,
    ));
}

/// Half the width of the open mouth, in half widths of the lip line, and
/// its full height in half widths of itself.
const WIDE: f32 = 0.6;
const TALL: f32 = 1.15;
/// How far the oval stands in front of the lips, in metres.
const PROUD: f32 = 0.0015;
const RIM: usize = 20;

/// The oval under the lip line `positions`: where its top hangs, and its
/// points about that. The face curves away to the sides as the lips do.
fn oval(positions: &[[f32; 3]]) -> Option<(Vec3, Vec<[f32; 3]>)> {
    if positions.is_empty() {
        return None;
    }
    let points: Vec<Vec3> = positions.iter().map(|p| Vec3::from_array(*p)).collect();
    let middle = points.iter().map(|p| p.x).sum::<f32>() / points.len() as f32;
    let reach = points.iter().map(|p| (p.x - middle).abs()).fold(1e-4, f32::max);
    let band = |from: f32, to: f32| {
        let own: Vec<&Vec3> = points
            .iter()
            .filter(|p| (from..=to).contains(&((p.x - middle).abs() / reach)))
            .collect();
        let n = own.len().max(1) as f32;
        (
            own.iter().map(|p| p.y).sum::<f32>() / n,
            own.iter().map(|p| p.z).sum::<f32>() / n,
            own.iter().map(|p| p.z).fold(f32::MIN, f32::max),
        )
    };
    let (y, z, front) = band(0., 0.25);
    let (_, side, _) = band(0.75, 1.);
    // The lips fall back by `curve` per squared metre from the middle.
    let curve = ((z - side) / (0.875 * reach).powi(2)).max(0.);
    let hang = Vec3::new(middle, y, front + PROUD);
    let (a, b) = (WIDE * reach, WIDE * reach * TALL * 0.5);
    let mut at = vec![[0., -b, 0.]];
    for i in 0..RIM {
        let turn = i as f32 / RIM as f32 * std::f32::consts::TAU;
        let x = a * turn.cos();
        at.push([x, -b + b * turn.sin(), -curve * x * x]);
    }
    Some((hang, at))
}

fn shaped(source: &Mesh) -> Option<(Mesh, Vec3)> {
    let positions = source.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let (hang, at) = oval(positions)?;
    let order: Vec<u32> = (0..RIM as u32)
        .flat_map(|i| [0, 1 + i, 1 + (i + 1) % RIM as u32])
        .collect();
    let normals = vec![[0., 0., 1.]; at.len()];
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(order));
    Some((mesh, hang))
}

/// Give each waiting mouth its mesh once the lips it hangs from have loaded.
pub(crate) fn shape(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mouths: ResMut<Mouths>,
    waiting: Query<(Entity, &Unshaped)>,
) {
    for (entity, wait) in &waiting {
        let (mesh, hang) = match mouths.0.get(wait.key) {
            Some(made) => made.clone(),
            None => {
                let Some(source) = meshes.get(&wait.lips) else {
                    continue;
                };
                let Some((mesh, hang)) = shaped(source) else {
                    commands.entity(entity).remove::<Unshaped>();
                    continue;
                };
                let made = (meshes.add(mesh), hang);
                mouths.0.insert(wait.key, made.clone());
                made
            }
        };
        commands
            .entity(entity)
            .insert((Mesh3d(mesh), Transform::from_translation(hang)))
            .remove::<Unshaped>();
    }
}

/// Under this much opening the mouth is shut.
const SHUT: f32 = 0.12;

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

pub(crate) fn speak(
    feed: Res<Feed>,
    time: Res<Time<Real>>,
    mut contexts: bevy_egui::EguiContexts,
    mut mouths: Query<(&Mouth, &mut Visibility, &mut Transform), Without<Unshaped>>,
) {
    let now = time.elapsed_secs();
    let ctx = contexts.ctx_mut().ok();
    for (&Mouth(id), mut visibility, mut transform) in &mut mouths {
        let Some(pose) = feed.view.poses.get(id) else {
            continue;
        };
        // The partner of a talk, when they are talking back.
        let with = pose.partner.filter(|&other| {
            pose.act == Act::Talk
                && feed
                    .view
                    .poses
                    .get(other)
                    .is_some_and(|p| p.act == Act::Talk && p.partner == Some(id))
        });
        // The line on screen, when the player is reading this talk: theirs
        // to say, or the partner's to listen to.
        let cue = ctx.as_deref().and_then(|ctx| cue(ctx, id, pose.partner));
        let open = open(pose.act, pose.pleased, now, id, with, cue);
        let want = if open > SHUT {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
        if open > SHUT {
            transform.scale = Vec3::new(0.8 + 0.2 * open, open, 1.);
        }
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

    /// A smiling lip line on a face that curves away to the sides.
    fn line() -> Vec<[f32; 3]> {
        (0..=40)
            .flat_map(|i| {
                let t = i as f32 / 20. - 1.;
                let (x, y, z) = (0.03 * t, 1.5 + 0.008 * t * t, 0.1 - 0.012 * t * t);
                [[x, y + 0.001, z], [x, y - 0.001, z], [x, y, z + 0.001]]
            })
            .collect()
    }

    #[test]
    fn the_open_mouth_hangs_under_the_middle_of_the_lips_in_front_of_the_face() {
        let (hang, at) = oval(&line()).unwrap();
        assert!(hang.x.abs() < 1e-4 && (hang.y - 1.5).abs() < 0.002, "{hang}");
        assert!(hang.z > 0.101);
        assert_eq!(at.len(), RIM + 1);
        for p in &at {
            // Under the lip line, narrower than it, and never behind the
            // face, which falls back 0.012 at the corners of the lips.
            assert!(p[1] <= 1e-6 && p[1] > -0.03 * WIDE * TALL - 1e-5,"{p:?}");
            assert!(p[0].abs() <= 0.03 * WIDE + 1e-5);
            let t = p[0] / 0.03;
            assert!(hang.z + p[2] > 0.1 - 0.012 * t * t, "{p:?}");
            assert!(p[2] <= 0. && p[2] > -0.005);
        }
        assert!(oval(&[]).is_none());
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
