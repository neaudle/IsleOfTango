//! Tanny's body acts.
//!
//! A Sunbeam's face is an opaque visor, so what it feels is told by
//! everything else. The crest of solar blades fans up in sunshine, lies
//! back in rain, wind and the dark, and jumps when Tanny starts to speak or
//! is spoken to sharply. The solar leaves on the back open to bask when it
//! stands in daylight and fold to walk. The lower beak works with the
//! words. The head moves as a bird's does: it snaps to whoever it is
//! talking with, cocks to one side to listen, and turns up to the visitor
//! when Tanny speaks down the link or is picked out to be followed.
//!
//! The visor's display is normally off to save power. It lights while Tanny
//! talks, listens or notices you, with one of six faces: open, wide, an arch
//! for pleasure, half shut at ease, cut level in disapproval, and a bar for a
//! blink. It blinks on and blinks off.
//!
//! Presentation only: every input is read from the island as it stands.
//! The parts and their places come from `assets/blender-tanny.py`.
use crate::cast::acting::{Part, Stage, Tone};
use crate::{Feed, View, scene};
use bevy::prelude::*;
use sim_core::Act;
use std::collections::HashMap;

const NECK: Vec3 = Vec3::new(0.000, 2.140, 0.050);
const HINGE: Vec3 = Vec3::new(0.000, 2.152, 0.143);
const CROWN: Vec3 = Vec3::new(0.000, 2.558, -0.031);
const MOUNT: Vec3 = Vec3::new(0.130, 1.600, -0.270);

const FILE: &str = "models/tango/cast/tanny.glb";
const BLADE: (usize, &[u32]) = (6, &[0x252254, 0x279e80, 0x293a43, 0x9aa4e6]);
const JAW: (usize, &[u32]) = (13, &[0x0e1f21, 0x9beac0, 0xe07161]);
const PANEL: (usize, &[u32]) = (14, &[0x252254, 0x293a43, 0x494498, 0x9aa4e6]);
const FACES: [(Face, usize, &[u32]); 6] = [
    (Face::Happy, 7, &[0x9beac0]),
    (Face::Open, 8, &[0x9beac0, 0xe07161]),
    (Face::Shut, 9, &[0x9beac0]),
    (Face::Soft, 10, &[0x9beac0, 0xe07161]),
    (Face::Stern, 11, &[0x9beac0, 0xe07161]),
    (Face::Wide, 12, &[0x9beac0, 0xe07161]),
];

/// How far the beak is turned aside to look at someone with one eye.
const ONE_EYE: f32 = 0.34;
const BLADES: usize = 5;
const LEAVES: usize = 3;
/// Seconds the display stays lit after the last word.
const LINGER: f32 = 2.6;
/// Seconds the bar shows as the display comes on, goes off or blinks.
const BLINK: f32 = 0.11;

/// What the visor display shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Face {
    Off,
    Open,
    Wide,
    Happy,
    Soft,
    Stern,
    Shut,
}

#[derive(Component)]
pub(crate) struct Jaw(usize);
#[derive(Component)]
pub(crate) struct Blade(usize, usize);
/// A leaf of the back fan: whose, which side, which of the three.
#[derive(Component)]
pub(crate) struct Leaf(usize, f32, usize);
#[derive(Component)]
pub(crate) struct Glyph(usize, Face);
/// One lit shape of the display, waiting for a material that glows.
#[derive(Component)]
pub(crate) struct Lamp(u32);

type Prims = Vec<(Handle<Mesh>, Handle<StandardMaterial>)>;

/// The meshes of Tanny's own moving parts, painted.
pub(crate) struct Kit {
    blade: Prims,
    jaw: Prims,
    panel: Prims,
    faces: Vec<(Face, Vec<(Handle<Mesh>, Handle<StandardMaterial>, u32)>)>,
}

impl Kit {
    pub(crate) fn load(
        server: &AssetServer,
        mat: &mut dyn FnMut(u32) -> Handle<StandardMaterial>,
    ) -> Self {
        let mut prims = |(mesh, paints): (usize, &[u32])| -> Prims {
            paints
                .iter()
                .enumerate()
                .map(|(primitive, &c)| {
                    let label = bevy::gltf::GltfAssetLabel::Primitive { mesh, primitive };
                    (server.load(label.from_asset(FILE)), mat(c))
                })
                .collect()
        };
        let blade = prims(BLADE);
        let jaw = prims(JAW);
        let panel = prims(PANEL);
        let faces = FACES
            .iter()
            .map(|&(face, mesh, paints)| {
                let lit = prims((mesh, paints))
                    .into_iter()
                    .zip(paints)
                    .map(|((mesh, material), &c)| (mesh, material, c))
                    .collect();
                (face, lit)
            })
            .collect();
        Self { blade, jaw, panel, faces }
    }

    /// What hangs from the head: the lower beak, the crest and the display.
    pub(crate) fn head(&self, head: &mut ChildSpawnerCommands, id: usize) {
        let part = |parent: &mut ChildSpawnerCommands, prims: &Prims| {
            for (mesh, material) in prims {
                parent.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
            }
        };
        head.spawn((Jaw(id), Transform::from_translation(HINGE - NECK), Visibility::default()))
            .with_children(|jaw| part(jaw, &self.jaw));
        for k in 0..BLADES {
            head.spawn((
                Blade(id, k),
                Transform::from_translation(CROWN - NECK).with_rotation(blade_turn(k, 0.45, 0.)),
                Visibility::default(),
            ))
            .with_children(|blade| part(blade, &self.blade));
        }
        for (face, lit) in &self.faces {
            head.spawn((Glyph(id, *face), Transform::default(), Visibility::Hidden))
                .with_children(|glyph| {
                    for (mesh, material, colour) in lit {
                        glyph.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            Lamp(*colour),
                            bevy::light::NotShadowCaster,
                        ));
                    }
                });
        }
    }

    /// The solar fan on the back.
    pub(crate) fn back(&self, body: &mut ChildSpawnerCommands, id: usize) {
        for side in [-1., 1.] {
            for k in 0..LEAVES {
                body.spawn((
                    Leaf(id, side, k),
                    Transform::from_translation(Vec3::new(side * MOUNT.x, MOUNT.y, MOUNT.z))
                        .with_rotation(leaf_turn(side, k, 0.)),
                    Visibility::default(),
                ))
                .with_children(|leaf| {
                    for (mesh, material) in &self.panel {
                        leaf.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                    }
                });
            }
        }
    }
}

/// How blade `k` of the crest sits: `lift` raises the whole fan from lying
/// back along the skull (0) to standing (about 1.3), and the fan opens as it
/// comes up. `tremble` is a small turn of this blade alone.
fn blade_turn(k: usize, lift: f32, tremble: f32) -> Quat {
    let across = k as f32 - (BLADES as f32 - 1.) / 2.;
    let open = 0.13 + 0.25 * (lift / 1.1).clamp(0., 1.2);
    // The outer blades sit a little lower, as a bird's crest does.
    let own = lift - 0.07 * across.abs() + tremble;
    Quat::from_rotation_x(own) * Quat::from_rotation_y(across * open)
}

/// How leaf `k` on `side` sits with the fan `open` from 0 (folded down the
/// back) to 1 (spread to the sun).
fn leaf_turn(side: f32, k: usize, open: f32) -> Quat {
    let folded = -1.32 + 0.09 * k as f32;
    let spread = (k as f32 - 1.) * 0.56 + 0.12;
    let roll = folded + (spread - folded) * open;
    // Folded leaves lie back against the coat rather than out to the side.
    let sweep = (1. - open) * 0.5;
    let turn = Quat::from_rotation_y(sweep) * Quat::from_rotation_z(roll);
    if side > 0. {
        turn
    } else {
        // The same turn seen in a mirror, on a leaf faced the other way.
        Quat::from_xyzw(turn.x, -turn.y, -turn.z, turn.w) * Quat::from_rotation_y(std::f32::consts::PI)
    }
}

/// The face for a line between Tanny and a neighbour.
pub(crate) fn face_for(part: Part, tone: Tone) -> Face {
    match (part, tone) {
        (Part::Hearing, Tone::Cross | Tone::Refuse) => Face::Wide,
        (Part::Hearing, Tone::Sorry | Tone::Worry | Tone::Weary) => Face::Soft,
        (Part::Hearing, Tone::Merry) => Face::Happy,
        (Part::Hearing, _) => Face::Open,
        (_, Tone::Warm | Tone::Merry) => Face::Happy,
        (_, Tone::Cross | Tone::Refuse | Tone::Gripe) => Face::Stern,
        (_, Tone::Sorry | Tone::Weary | Tone::Worry) => Face::Soft,
        (_, Tone::Ask) => Face::Wide,
        // A greeting is glad; the other gestures keep the plain face.
        (_, Tone::Greet) => Face::Happy,
        (_, _) => Face::Open,
    }
}

/// The face for something said to the visitor, read from the words.
pub(crate) fn face_for_words(text: &str) -> Face {
    let lower = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if has(&["falling-out", "quarrel", "not speaking", "not, at present, speaking","careful", "mind the", "knocked", "ran into", "hit ", "won't", "cross with"]) {
        Face::Stern
    } else if has(&["sorry", "afraid", "miss", "alone", "worr", "tired", "lost", "hungry", "cold"]) {
        Face::Soft
    } else if has(&["glad", "lovely", "good", "friend", "fond", "well done", "thank", "birthday", "welcome", "you're through", "delivered"]) {
        Face::Happy
    } else if text.trim_end().ends_with('?') {
        Face::Wide
    } else {
        Face::Open
    }
}

/// How far the crest stands for a feeling, on top of the weather's share.
fn bristle(part: Part, tone: Tone) -> f32 {
    match (part, tone) {
        (Part::Hearing, Tone::Cross | Tone::Refuse) => 0.4,
        (_, Tone::Cross | Tone::Refuse) => 0.45,
        (_, Tone::Merry | Tone::Warm) => 0.25,
        (_, Tone::Ask) => 0.15,
        (_, Tone::Sorry | Tone::Weary | Tone::Worry) => -0.3,
        _ => 0.,
    }
}

/// Where the crest and the fan rest for the sky Tanny stands under:
/// (crest lift, fan opening).
pub(crate) fn weather_rest(sun: f32, precip: bool, fog: bool, wind_kmh: u64, outdoors: bool, walking: bool, asleep: bool) -> (f32, f32) {
    if asleep {
        return (0.06, 0.);
    }
    let wet = precip || wind_kmh > 48;
    let basking = outdoors && !wet && !fog && sun > 0.12;
    let crest = if wet && outdoors {
        0.1
    } else if basking {
        // Higher the higher the sun.
        0.62 + 0.4 * (sun / 0.6).clamp(0., 1.)
    } else if sun < -0.05 {
        0.2
    } else {
        0.42
    };
    let fan = match (basking, walking) {
        (true, false) => 1.,
        (true, true) => 0.32,
        _ => 0.,
    };
    (crest, fan)
}

/// A spring that overshoots a little and settles: a part driven by a
/// hydraulic ram rather than eased by a curve.
#[derive(Clone, Copy, Default)]
pub(crate) struct Ram {
    at: f32,
    speed: f32,
}

impl Ram {
    fn drive(&mut self, to: f32, stiffness: f32, damping: f32, dt: f32) -> f32 {
        // Two half steps keep a long frame from throwing the part about.
        for _ in 0..2 {
            let h = dt * 0.5;
            self.speed += ((to - self.at) * stiffness - self.speed * damping) * h;
            self.at += self.speed * h;
        }
        self.at
    }
}

#[derive(Default)]
pub(crate) struct Body {
    fresh: bool,
    crest: Ram,
    fan: Ram,
    jaw: Ram,
    yaw: Ram,
    pitch: Ram,
    roll: Ram,
    /// The face on the display and when it was put up.
    face: Option<Face>,
    since: f32,
    /// The last moment there was a reason for the display to be lit.
    wanted: f32,
    speaking: bool,
    /// When the crest was last startled upright.
    flick: f32,
    /// Where the eyes rest between glances, and when they next move.
    glance: (f32, f32, f32),
    noticed: bool,
}

/// What Tanny is attending to this frame.
#[derive(Clone, Copy)]
struct Attention {
    face: Face,
    /// Mouth opening asked for, 0 to 1.
    mouth: f32,
    speaking: bool,
    bristle: f32,
    /// Where to look, in the world, and whether the head cocks to listen.
    look: Option<Vec3>,
    cock: bool,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn act(
    feed: Res<Feed>,
    view: Res<View>,
    time: Res<Time<Real>>,
    stage: Res<Stage>,
    faces: Res<crate::cast::face::Faces>,
    walk: Res<crate::activity::Walking>,
    presence: Res<crate::presence::Presence>,
    camera: Single<&Transform, (With<scene::MainCam>, Without<scene::Figure>)>,
    figures: Query<(&scene::Figure, &Transform), Without<scene::MainCam>>,
    mut bodies: Local<HashMap<usize, Body>>,
    mut heads: Query<
        (&scene::Sway, &mut Transform),
        (With<scene::SunbeamHead>, Without<scene::Figure>, Without<scene::MainCam>),
    >,
    mut jaws: Query<
        (&Jaw, &mut Transform),
        (Without<scene::Sway>, Without<scene::Figure>, Without<scene::MainCam>, Without<Blade>, Without<Leaf>),
    >,
    mut blades: Query<
        (&Blade, &mut Transform),
        (Without<scene::Sway>, Without<scene::Figure>, Without<scene::MainCam>, Without<Jaw>, Without<Leaf>),
    >,
    mut leaves: Query<
        (&Leaf, &mut Transform),
        (Without<scene::Sway>, Without<scene::Figure>, Without<scene::MainCam>, Without<Jaw>, Without<Blade>),
    >,
    mut glyphs: Query<(&Glyph, &mut Visibility)>,
) {
    let now = time.elapsed_secs();
    let dt = time.delta_secs().min(0.05);
    let f = &feed.view;
    let sun = scene::solar_elevation(f.minute);
    let said = presence.voice(time.elapsed_secs_f64());
    for (sway, mut head) in &mut heads {
        let id = sway.id;
        let Some(pose) = f.poses.get(id) else { continue };
        let Some((_, root)) = figures.iter().find(|(figure, _)| figure.0 == id) else {
            continue;
        };
        let body = bodies.entry(id).or_default();
        let walking = walk.0.get(id).copied().unwrap_or(false);
        let asleep = matches!(pose.act, Act::Sleep);
        let outdoors = feed.data.rooms.get(pose.room).is_some_and(|room| room.outdoor);
        let (crest_rest, fan_rest) =
            weather_rest(sun, f.weather.precip, f.weather.fog, f.weather.wind_kmh, outdoors, walking, asleep);

        // Whom Tanny is with, and what is being said.
        let partner = pose.partner.filter(|_| matches!(pose.act, Act::Talk | Act::Assist));
        let partner_at = partner
            .and_then(|other| figures.iter().find(|(figure, _)| figure.0 == other))
            .map(|(_, at)| at.translation + Vec3::Y * 1.5);
        let picked = view.follow && view.selected == id;
        let attention = if let Some((_, age, typing, text)) = said.filter(|said| said.0 == id) {
            // Down the link to the visitor: the beak works while the words arrive.
            let greeting = age < 1.4;
            Attention {
                face: if greeting { Face::Happy } else { face_for_words(text) },
                mouth: if typing { 0.35 + 0.65 * (now * 13.).sin().abs() * (0.6 + 0.4 * (now * 3.1).sin().abs()) } else { 0. },
                speaking: typing,
                bristle: if greeting { 0.3 } else { 0.1 },
                look: Some(camera.translation),
                cock: !typing,
            }
        } else if let Some(cue) = stage.cue(id) {
            let speaking = cue.part == Part::Speaking;
            Attention {
                face: face_for(cue.part, cue.tone),
                mouth: if speaking { faces.of(id).open.max(0.25 + 0.5 * (now * 12.).sin().abs()) } else { 0. },
                speaking,
                bristle: bristle(cue.part, cue.tone),
                look: partner_at.or(Some(camera.translation)),
                cock: cue.part == Part::Hearing,
            }
        } else if partner_at.is_some() && !asleep {
            // In company with no line on screen: attentive, at ease.
            Attention { face: Face::Soft, mouth: 0., speaking: false, bristle: 0.08, look: partner_at, cock: false }
        } else if picked && !asleep {
            // Picked out by the visitor: Tanny notices, then goes back to its day.
            let fresh = !body.noticed;
            if fresh {
                body.noticed = true;
                body.wanted = now + 3.5;
                body.flick = now;
            }
            let looking = now < body.wanted;
            Attention {
                face: if looking { Face::Open } else { Face::Off },
                mouth: 0.,
                speaking: false,
                bristle: 0.,
                look: looking.then_some(camera.translation),
                cock: looking && now + 2.2 > body.wanted,
            }
        } else {
            Attention { face: Face::Off, mouth: 0., speaking: false, bristle: 0., look: None, cock: false }
        };
        if !picked {
            body.noticed = false;
        }

        // The display: lit with a reason, a moment more, then dark again.
        if attention.face != Face::Off {
            body.wanted = body.wanted.max(now);
        }
        let lit = now - body.wanted < LINGER && !asleep;
        let want = match (attention.face, lit) {
            (Face::Off, true) => body.face.filter(|face| *face != Face::Shut).or(Some(Face::Soft)),
            (Face::Off, false) => None,
            (face, _) => Some(face),
        };
        if want != body.face {
            body.face = want;
            body.since = now;
        }
        // A bar as it comes on or changes, and a blink every few seconds.
        let age = now - body.since;
        let phase = (now + id as f32 * 0.73) % 4.3;
        let shown = match body.face {
            None if age < BLINK && !body.fresh => Some(Face::Shut),
            None => None,
            Some(_) if age < BLINK || phase < BLINK => Some(Face::Shut),
            Some(face) => Some(face),
        };
        for (glyph, mut visibility) in &mut glyphs {
            if glyph.0 == id {
                visibility.set_if_neq(if shown == Some(glyph.1) { Visibility::Inherited } else { Visibility::Hidden });
            }
        }

        // The crest: the weather's share, the feeling's, and a start.
        if attention.speaking && !body.speaking {
            body.flick = now;
        }
        body.speaking = attention.speaking;
        let start = (1. - (now - body.flick) / 0.5).clamp(0., 1.) * 0.5;
        let crest_to = (crest_rest + attention.bristle + start).clamp(0.04, 1.32);
        let fan_to = if attention.bristle < 0. { fan_rest * 0.5 } else { fan_rest };
        if !body.fresh {
            // Nothing springs open the first time Tanny is seen.
            body.fresh = true;
            body.crest.at = crest_to;
            body.fan.at = fan_to;
            body.flick = f32::MIN;
        }
        let crest = body.crest.drive(crest_to, 130., 11., dt);
        let fan = body.fan.drive(fan_to, 38., 8.5, dt);
        let jaw = body.jaw.drive(attention.mouth * 0.3, 420., 30., dt).clamp(0., 0.42);

        // The head. With nothing to look at it keeps watch in short glances.
        let (yaw_to, pitch_to, roll_to) = match attention.look {
            Some(at) => {
                let neck = root.transform_point(NECK);
                let local = root.rotation.inverse() * (at - neck);
                let yaw = local.x.atan2(local.z).clamp(-1.15, 1.15);
                let flat = local.x.hypot(local.z).max(0.2);
                let pitch = (-local.y).atan2(flat).clamp(-0.6, 0.55);
                let nod = if attention.speaking { 0.045 * (now * 5.2).sin() } else { 0. };
                // A raven looks with one eye. The beak goes past whoever it
                // is, the lit cheek is turned to them, and every few
                // seconds it changes eyes.
                let side = if ((now + id as f32 * 1.9) / 5.3) as usize % 2 == 0 { 1. } else { -1. };
                let cock = if attention.cock { side * 0.24 } else { 0. };
                ((yaw - side * ONE_EYE).clamp(-1.3, 1.3), pitch * 0.8 + nod, cock)
            }
            None => {
                if now >= body.glance.2 {
                    let turn = |salt: f32| ((now * 0.618 + id as f32 * 1.37 + salt).sin() * 43_758.547).fract();
                    let scan = crate::activity::sunbeam_watch(&feed.data, pose, id);
                    let reach = if asleep { 0. } else if scan { 0.75 } else { 0.28 };
                    body.glance = (turn(0.) * reach, 0.04 + turn(1.) * 0.07, now + 1.6 + turn(2.).abs() * 2.6);
                }
                let drop = if asleep { 0.42 } else { 0. };
                (body.glance.0, body.glance.1 + drop, 0.)
            }
        };
        let yaw = body.yaw.drive(yaw_to, 150., 19., dt);
        let pitch = body.pitch.drive(pitch_to, 150., 19., dt);
        let roll = body.roll.drive(roll_to, 110., 15., dt);
        head.translation = sway.home;
        head.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll);

        for (part, mut turn) in &mut jaws {
            if part.0 == id {
                turn.rotation = Quat::from_rotation_x(jaw);
            }
        }
        let gust = (f.weather.wind_kmh as f32 / 60.).min(1.);
        for (part, mut turn) in &mut blades {
            if part.0 == id {
                let tremble = gust * 0.05 * (now * (5.3 + part.1 as f32 * 0.9) + part.1 as f32 * 2.1).sin();
                turn.rotation = blade_turn(part.1, crest, tremble);
            }
        }
        for (part, mut turn) in &mut leaves {
            if part.0 == id {
                turn.rotation = leaf_turn(part.1, part.2, fan.clamp(-0.05, 1.08));
            }
        }
    }
}

/// Gives each newly made shape of the display a material that glows, so the
/// face reads in sunshine and at night.
pub(crate) fn kindle(
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut made: Local<HashMap<u32, Handle<StandardMaterial>>>,
    mut lamps: Query<(&Lamp, &mut MeshMaterial3d<StandardMaterial>), Added<Lamp>>,
) {
    for (lamp, mut material) in &mut lamps {
        let handle = made.entry(lamp.0).or_insert_with(|| {
            let colour = scene::color(lamp.0);
            materials.add(StandardMaterial {
                base_color: colour,
                emissive: LinearRgba::from(colour) * 2.4,
                unlit: true,
                ..default()
            })
        });
        material.0 = handle.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crest_stands_in_sunshine_and_lies_back_in_rain_and_the_dark() {
        let noon = weather_rest(0.5, false, false, 10, true, false, false);
        let rain = weather_rest(0.5, true, false, 10, true, false, false);
        let gale = weather_rest(0.5, false, false, 60, true, false, false);
        let night = weather_rest(-0.4, false, false, 10, true, false, false);
        let indoors = weather_rest(0.5, false, false, 10, false, false, false);
        let asleep = weather_rest(0.5, false, false, 10, true, false, true);
        assert!(noon.0 > 0.9 && noon.1 == 1., "{noon:?}");
        assert!(rain.0 < 0.2 && rain.1 == 0., "{rain:?}");
        assert_eq!(rain, gale);
        assert!(night.0 < noon.0 * 0.4 && night.1 == 0., "{night:?}");
        assert!(indoors.0 < noon.0 && indoors.1 == 0., "{indoors:?}");
        assert!(asleep.0 < rain.0);
        // The fan folds most of the way to walk, and the crest keeps its sun.
        let walking = weather_rest(0.5, false, false, 10, true, true, false);
        assert!(walking.1 < 0.5 && walking.1 > 0. && walking.0 == noon.0);
    }

    #[test]
    fn the_display_answers_the_feeling_of_a_line() {
        assert_eq!(face_for(Part::Speaking, Tone::Merry), Face::Happy);
        assert_eq!(face_for(Part::Speaking, Tone::Cross), Face::Stern);
        assert_eq!(face_for(Part::Spoke, Tone::Sorry), Face::Soft);
        assert_eq!(face_for(Part::Speaking, Tone::Ask), Face::Wide);
        // Shouted at, Tanny is startled rather than cross in return.
        assert_eq!(face_for(Part::Hearing, Tone::Cross), Face::Wide);
        assert_eq!(face_for(Part::Hearing, Tone::Plain), Face::Open);
        assert_eq!(face_for_words("We are not, at present, speaking. My fault, probably."), Face::Stern);
        assert_eq!(face_for_words("Tanny here. You're through, and the picture's holding."), Face::Happy);
        assert_eq!(face_for_words("Shall I show you?"), Face::Wide);
        assert_eq!(face_for_words("That is Pearl. She mends nets."), Face::Open);
    }

    #[test]
    fn a_ram_overshoots_once_and_settles() {
        let mut ram = Ram::default();
        let mut peak: f32 = 0.;
        for _ in 0..240 {
            peak = peak.max(ram.drive(1., 130., 11., 1. / 60.));
        }
        assert!(peak > 1.02 && peak < 1.35, "{peak}");
        assert!((ram.at - 1.).abs() < 0.01, "{}", ram.at);
    }

    #[test]
    fn the_crest_opens_as_it_rises_and_the_fan_is_the_same_on_both_sides() {
        let tip = |k: usize, lift: f32| blade_turn(k, lift, 0.) * Vec3::NEG_Z;
        // Lying back, the blades point behind; raised, they stand.
        assert!(tip(2, 0.05).z < -0.95);
        assert!(tip(2, 1.2).y > 0.9);
        let flat = (tip(0, 0.05) - tip(4, 0.05)).length();
        let up = (tip(0, 1.1) - tip(4, 1.1)).length();
        assert!(up > flat * 1.8, "{flat} {up}");
        for k in 0..LEAVES {
            for open in [0., 0.5, 1.] {
                let right = leaf_turn(1., k, open) * Vec3::X;
                let left = leaf_turn(-1., k, open) * Vec3::X;
                assert!((right.x + left.x).abs() < 1e-4 && (right.y - left.y).abs() < 1e-4 && (right.z - left.z).abs() < 1e-4,
                    "{k} {open}: {right} {left}");
            }
            // Spread, a leaf reaches out; folded, it hangs behind.
            assert!((leaf_turn(1., k, 1.) * Vec3::X).x > 0.75);
            let folded = leaf_turn(1., k, 0.) * Vec3::X;
            assert!(folded.y < -0.8 && folded.z <= 0.01, "{folded}");
        }
    }
}
