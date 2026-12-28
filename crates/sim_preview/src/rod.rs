//! Shore fishing as residents do it: the tackle on the water and the
//! fishing lines on a resident's card.

mod catch;
use catch::Catches;
use bevy::{light::NotShadowCaster, prelude::*};
use bevy_egui::egui;
use sim_core::angling::{Angling, Kind, Phase, STANDS, Slip, tally};

use crate::{
    Feed, View,
    scene::world,
    style::raw,
    terrain, water,
};

use sim_core::angling::fight::{Reel, Move, kelp_side, TURN_WINDOW, LIFT};

/// Half the width of water a hooked fish can range over, in metres.
const REACH: f32 = 4.2;

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn water_words(w: &sim_core::angling::Water) -> String {
    let mut s = format!("Bites come about every {} minutes just now", w.wait);
    match w.signs.as_slice() {
        [] => {}
        [one] => s.push_str(&format!(": {one}")),
        [one, two, ..] => s.push_str(&format!(": {one}, and {two}")),
    }
    s.push('.');
    s
}

/// What an angler is doing, for someone only watching.
pub fn watching(name: &str, g: &Angling) -> String {
    let n = first(name);
    match (g.phase, g.fish) {
        (Phase::Cast, _) => format!("{n} is casting out from the bank."),
        (Phase::Wait, _) => format!("{n} is watching the float."),
        (Phase::Bite, _) => format!("{n}'s float is going under!"),
        (Phase::Reel, _) if g.reel.is_some_and(|r| r.in_kelp()) =>
            format!("{n} is trying to pull the line free of the kelp."),
        (Phase::Reel, _) if g.reel.is_some_and(|r| r.belly > 0.) =>
            format!("It's swimming straight at {n}. The line is loose!"),
        (Phase::Reel, _) if g.reel.is_some_and(|r| r.rushing() && r.running()) =>
            format!("It's racing toward {n}!"),
        (Phase::Reel, _) if g.reel.is_some_and(|r| r.on_turn()) =>
            format!("{n} turned it! It's coming in."),
        (Phase::Reel, _) if g.reel.is_some_and(|r| r.running() && r.lateral()) =>
            format!("The fish is taking line from {n}."),
        (Phase::Reel, Some(fish)) if fish.big() => format!("{n} has something heavy on."),
        (Phase::Reel, _) => format!("{n} has a fish on and is reeling it in."),
        (Phase::Landed, Some(fish)) => format!("{n} has landed {}.", fish.words()),
        (Phase::Landed, None) => format!("{n} has landed one."),
        (Phase::Lost, _) => match g.slip {
            Some(Slip::Snapped) => format!("The line parted. {n} lost it."),
            Some(Slip::Slack) => format!("It shook the hook. {n} lost it."),
            Some(Slip::Early) => format!("{n} struck too soon."),
            Some(Slip::Late) | None => format!("{n} struck too late."),
        },
        (Phase::Rig, _) => format!("{n} is tying on a new hook."),
        (Phase::Pack, _) => format!("{n} is winding in for the day."),
    }
}

/// The fishing card on a resident's panel.
pub fn section(ui: &mut egui::Ui, feed: &Feed, i: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let v = &f.fishing;
    let name = d.people[i].name.as_str();
    let n = first(name);
    let angling = f.poses.get(i).and_then(|p| p.angling);
    let keen = d.people[i].likes == "fishing";
    let Some(g) = angling else {
        // Not fishing: say so only where fishing is part of this life.
        let can = v.bar.is_none();
        if !can && v.log.is_empty() && v.creel.is_empty() && !keen {
            return;
        }
        ui.strong("Fishing");
        if !v.creel.is_empty() {
            ui.label(format!(
                "{n} is carrying {} up to the kitchen.",
                tally(&v.creel)
            ));
        }
        log_lines(ui, n, v);
        ui.separator();
        return;
    };
    ui.strong("Fishing from the shore");
    ui.label(watching(name, &g));
    ui.weak(water_words(&v.water));
    if v.creel.is_empty() {
        ui.weak("Nothing in the creel yet.");
    } else {
        ui.label(format!("In the creel: {}.", tally(&v.creel)));
    }
    if g.lost > 0 {
        ui.weak(format!(
            "{} got away this outing.",
            match g.lost {
                1 => "One".to_string(),
                n => format!("{n}"),
            }
        ));
    }
    log_lines(ui, n, v);
    ui.separator();
}

/// A life with a rod in two lines, for those who have one.
fn log_lines(ui: &mut egui::Ui, n: &str, v: &crate::bridge::FishingView) {
    let log = &v.log;
    if log.outings == 0 {
        return;
    }
    let outings = match log.outings {
        1 => "one outing".to_string(),
        k => format!("{k} outings"),
    };
    let mut s = match log.landed {
        0 => format!("{n} has not landed a fish yet in {outings}."),
        1 => format!("{n} has landed one fish in {outings}."),
        k => format!("{n} has landed {k} fish in {outings}."),
    };
    if let Some((best, at)) = log.best {
        s.push_str(&format!(
            " Best: {}, on day {}.",
            best.words(),
            at / 1440 + 1
        ));
    }
    if let Some((away, at)) = log.away {
        s.push_str(&format!(
            " The one that got away: {}, on day {}.",
            away.words(),
            at / 1440 + 1
        ));
    }
    ui.weak(s);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Rod(usize),
    Line(usize),
    Float,
    Cap,
    Catch,
    Tail,
    // A dark plan view on the tidal plane keeps a diving fish visible.
    Shadow(bool),
    Lantern,
    Kelp(usize),
    /// A drop of spray thrown up by a fish at the surface.
    Spray(usize),
    /// A ring spreading from where it broke the water.
    Ring(usize),
}

const DROPS: usize = 16;
const RINGS: usize = 5;

/// Where a fish is breaking the surface, and how hard, 0 to 1.
#[derive(Clone, Copy)]
struct Splash {
    /// Surface velocity imparted by the tail at launch, in metres/sec.
    kick: Vec3,
    at: Vec3,
    force: f32,
    clock: f32,
}

/// A cheap repeatable scatter for the spray.
fn scatter(a: f32, b: f32) -> f32 {
    ((a * 12.9898 + b * 78.233).sin() * 43758.547).fract().abs()
}

impl Splash {
    /// One drop: thrown up and out, falling back in about half a second.
    /// Each drop starts over from wherever the fish is now.
    fn drop(&self, i: usize, size: f32) -> Option<(Vec3, f32)> {
        let turn = self.clock * 1.9 + i as f32 / DROPS as f32;
        let (throw, age) = (turn.floor(), turn.fract());
        let pick = |k: f32| scatter(i as f32 + k, throw);
        // A quiet fish throws only a few.
        if pick(0.3) > self.force * 1.15 {
            return None;
        }
        let angle = pick(1.7) * std::f32::consts::TAU;
        let out = (0.35 + 0.75 * pick(2.9)) * (0.5 + 0.5 * self.force);
        let up = (1.9 + 1.6 * pick(4.1)) * (0.55 + 0.45 * self.force);
        let s = age * 0.52;
        let rise = up * s - 4.9 * s * s;
        (rise > -0.02).then(|| {
            (
                self.at + ((Vec3::new(angle.cos(), 0., angle.sin()) * out + self.kick) * s
                    + Vec3::Y * rise) * size,
                (0.028 + 0.03 * pick(5.3)) * (1. - 0.5 * age) * size,
            )
        })
    }

    /// One ring: its radius in metres and how much of it is left, 1 to 0.
    fn ring(&self, i: usize, size: f32) -> (f32, f32) {
        let age = (self.clock * 0.8 + i as f32 / RINGS as f32).fract();
        ((0.18 + (0.5 + 0.7 * self.force) * age) * size, (1. - age) * (0.35 + 0.65 * self.force))
    }
}

/// Floats of bull kelp marking the bed beside each stand.
const FRONDS: usize = 12;

#[derive(Component)]
pub struct Tackle {
    stand: usize,
    part: Part,
    phase: f32,
    origin: Option<Splash>,
}

impl Tackle {
    // A ripple stays where it started as the fish runs past. Each pooled
    // drop also keeps its launch force until the next stroke.
    fn emission(&mut self, source: Option<Splash>) -> Option<Splash> {
        let (rate, offset) = match self.part {
            Part::Spray(i) => (1.9, i as f32 / DROPS as f32),
            Part::Ring(i) => (0.8, i as f32 / RINGS as f32),
            _ => return None,
        };
        let Some(s) = source else {
            self.origin = None;
            return None;
        };
        let cycle = |t: f32| (t * rate + offset).floor();
        let origin = self.origin.get_or_insert(s);
        if s.clock < origin.clock || cycle(s.clock) != cycle(origin.clock) {
            *origin = s;
        }
        (origin.force > 0.).then_some(Splash { clock: s.clock, ..*origin })
    }
}

const ROD: f32 = 2.7;

/// The line's three colours: easy, straining and about to part.
#[derive(Resource)]
pub(crate) struct Strain([Handle<StandardMaterial>; 3]);

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let stick = meshes.add(Cylinder::new(1., 1.));
    let ball = meshes.add(Sphere::new(1.).mesh().ico(2).unwrap());
    let cane = materials.add(StandardMaterial {
        base_color: raw(0x6b4a2b),
        perceptual_roughness: 0.7,
        ..default()
    });
    let gut = materials.add(StandardMaterial {
        base_color: raw(0xe8eef0),
        unlit: true,
        ..default()
    });
    let cork = materials.add(StandardMaterial {
        base_color: raw(0xf0603c),
        emissive: LinearRgba::rgb(0.35, 0.1, 0.05),
        ..default()
    });
    let scales = materials.add(StandardMaterial {
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 0.25,
        metallic: 0.12,
        ..default()
    });
    let shadow = materials.add(StandardMaterial {
        base_color: raw(0x103638).with_alpha(0.46),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let flame = materials.add(StandardMaterial {
        base_color: raw(0xffd9a0),
        emissive: LinearRgba::rgb(9., 5.5, 2.2),
        ..default()
    });
    let weed = materials.add(StandardMaterial {
        base_color: raw(0x5a5a22),
        perceptual_roughness: 0.35,
        ..default()
    });
    let foam = materials.add(StandardMaterial {
        base_color: raw(0xf4fbff),
        unlit: true,
        ..default()
    });
    // A thin flat hoop, lying on the water.
    let hoop = meshes.add(
        Mesh::from(Annulus::new(0.954, 1.))
            .rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    );
    let catches = Catches::new(&mut meshes);
    for stand in 0..STANDS {
        for (part, mesh, material) in [
            (Part::Cap, &ball, &gut),
            (Part::Float, &ball, &cork),
            (Part::Catch, catches.mesh(Kind::Cod, false), &scales),
            (Part::Tail, catches.mesh(Kind::Cod, true), &scales),
            (Part::Shadow(false), catches.mesh(Kind::Cod, false), &shadow),
            (Part::Shadow(true), catches.mesh(Kind::Cod, true), &shadow),
            (Part::Lantern, &ball, &flame),
        ].into_iter().chain((0..SECTIONS).flat_map(|i| {
            [(Part::Rod(i), &stick, &cane), (Part::Line(i), &stick, &gut)]
        })).chain((0..FRONDS).map(|i| (Part::Kelp(i), &ball, &weed)))
            .chain((0..DROPS).map(|i| (Part::Spray(i), &ball, &foam)))
            .chain((0..RINGS).map(|i| (Part::Ring(i), &hoop, &foam))) {
            let mut e = commands.spawn((
                Tackle { stand, part, phase: 0., origin: None },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ));
            if let Part::Ring(_) = part {
                // Each ring fades on its own.
                e.insert(MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: raw(0xf4fbff),
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    double_sided: true,
                    ..default()
                })));
            }
            if part == Part::Lantern {
                e.with_children(|c| {
                    c.spawn((
                        PointLight {
                            color: Color::srgb(1., 0.72, 0.42),
                            intensity: 30_000.,
                            range: 9.,
                            radius: 0.1,
                            ..default()
                        },
                        Transform::default(),
                    ));
                });
            }
        }
    }
    commands.insert_resource(catches);
    let glow = |colour: u32| StandardMaterial { base_color: raw(colour), unlit: true, ..default() };
    commands.insert_resource(Strain([
        gut,
        materials.add(glow(0xffd072)),
        materials.add(glow(0xff5a4a)),
    ]));
}

fn span(a: Vec3, b: Vec3, radius: f32) -> Transform {
    let d = b - a;
    let length = d.length().max(1e-3);
    Transform {
        translation: (a + b) / 2.,
        rotation: Quat::from_rotation_arc(Vec3::Y, d / length),
        scale: Vec3::new(radius, length, radius),
    }
}

pub fn stand_point(feed: &Feed, g: &Angling) -> Vec3 {
    let at = world(g.spot.stand);
    at.with_y(terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32)
}

const SECTIONS: usize = 8;

// Integrate the angle along the blank so the bend neither stretches the
// rod nor moves the handle out of the angler's grip.
fn blank(hand: Vec3, flat: Vec3, lean: f32, load: f32, size: f32) -> [Vec3; SECTIONS + 1] {
    let axis = |angle: f32| flat * angle.cos() + Vec3::Y * angle.sin();
    let mut point = hand;
    std::array::from_fn(|i| {
        if i == 0 { return hand - axis(lean) * 0.35 * size; }
        let t = (i as f32 - 0.5) / (SECTIONS - 1) as f32;
        if i > 1 {
            point += axis(lean - load * 1.45 * t * t) * (ROD * size / (SECTIONS - 1) as f32);
        }
        point
    })
}

#[derive(Clone, Copy)]
struct Rig {
    fight: Option<Reel>,
    rod: [Vec3; SECTIONS + 1],
    line: [Vec3; SECTIONS + 1],
    float: Vec3,
    lantern: Vec3,
    fish: Option<Quat>,
    /// Where each kelp float rides and which way its blade trails.
    kelp: [Option<(Vec3, Quat)>; FRONDS],
    splash: Option<Splash>,
}

fn tackle(
    feed: &Feed,
    g: &Angling,
    t: f32,
    now: f32,
    size: f32,
) -> Rig {
    let foot = stand_point(feed, g);
    let level = water::surface_height(feed.view.minute);
    let out = world(g.spot.float).with_y(level);
    let flat = (out - foot).with_y(0.).normalize_or_zero();
    let hand = foot + (Vec3::Y * 1.05 + flat * 0.32) * size;
    let side = flat.cross(Vec3::Y);
    let target = out;
    let resident = if g.phase == Phase::Reel {
        g.reel.map(|mut reel| {
            reel.fish_for(t);
            reel
        })
    } else {
        None
    };
    let mut tension = 0.;
    let mut fish = None;
    let mut splash = None;
    let fight: Option<&Reel> = resident.as_ref();
    // The rod swings across the body to put side strain on the fish.
    let aim = fight.map_or(flat, |r| (flat + side * r.lean * 0.6).normalize_or_zero());
    let lean = match g.phase {
        Phase::Reel if let Some(r) = fight => {
            tension = r.tension;
            let nod = if r.turning() || r.running() {
                0.12
            } else {
                0.025
            };
            1.23 - tension * 0.29 + (r.t * 21.).sin() * nod
        }
        // Back over the shoulder, then forward.
        Phase::Cast => 2.2 - 1.5 * crate::style::fade(0.15, 0.6, t),
        Phase::Bite => 0.62 + (now * 9.).sin() * 0.05,
        Phase::Reel => {
            tension = 0.5 + (now * 6.).sin() * 0.25;
            1.23 - tension * 0.29
        }
        Phase::Landed => 1.35,
        Phase::Rig | Phase::Pack => 1.45,
        Phase::Wait | Phase::Lost => 0.7,
    };
    let rod = blank(hand, aim, lean, tension, size);
    let tip = rod[SECTIONS];
    let bob = (now * 2.1 + g.stand as f32).sin() * 0.03;
    let near = foot + flat * 2.4 * size;
    // At ebb the exposed shingle can cover over half the cast. Locate
    // swimmable water along this stand's cast, including enough depth to
    // turn a fish. The last fifth of the retrieve lifts it to the rod.
    let mut shallow = near.with_y(level);
    let mut deep = out;
    for _ in 0..6 {
        let mid = shallow.lerp(deep, 0.5);
        if terrain::surface(&feed.ground, mid.x.into(), mid.z.into()) as f32 > level - 0.65 {
            shallow = mid;
        } else {
            deep = mid;
        }
    }
    let retrieve = |line: f32| {
        let swim = deep.lerp(out, ((line - LIFT) / (1. - LIFT)).max(0.));
        near.with_y(level).lerp(swim, crate::style::fade(0., LIFT, line))
    };
    let float = match g.phase {
        Phase::Cast => {
            let fly = crate::style::fade(0.45, 1., t);
            tip.lerp(target, fly) + Vec3::Y * (fly * (1. - fly) * 9.)
        }
        Phase::Wait => target + Vec3::Y * bob,
        Phase::Bite => {
            splash = Some(Splash { kick: Vec3::ZERO, at: target, force: 0.45, clock: now });
            target - Vec3::Y * (0.1 + 0.08 * (now * 11.).sin().abs())
        }
        Phase::Reel => {
            let (line, clock, k) = match fight {
                Some(r) => (r.distance().clamp(0., 1.), r.t, r.progress()),
                _ => (1. - t, now, ((t - 0.23) / 0.38).clamp(0., 1.)),
            };
            let arc = 4. * k * (1. - k);
            let movement = g.fish.map_or(Move::Dive, |f| Move::of(f.kind));
            let rushing = fight.is_some_and(|r| r.rushing());
            let skimming = fight.is_some_and(|r| r.bank_run || r.rushing());
            let (sweep, height): (f32, f32) = match movement {
                Move::Leap => (0.35, 1.05),
                Move::Dart => (1.7, 0.18),
                Move::Dive => (0.15, -0.48),
            };
            // On a falling tide the bank can extend well beyond the rod.
            // Lift out of the shallows before hauling across the shingle.
            let at = retrieve(line);
            let bed = terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32;
            let lift = crate::style::fade(0.78, 1., 1. - line)
                .max(crate::style::fade(-0.65, 0., bed - level));
            let sway = (clock * 2.8).sin() * (0.38 + if rushing { 0. } else { sweep * arc });
            let height = if skimming { 0.12 } else { height };
            let pitch = if movement == Move::Leap {
                1.54 - (k * std:: f32::consts::TAU).sin() * 0.85
            } else {
                1.54
            };
            let tilt = pitch * (1. - lift);
            // Dragged, it faces the bank. Running, it turns out and along it.
            let bolt = fight.map_or(0., |r| r.bolt());
            // Turn through an angle. Blending opposite vectors could
            // collapse the body during a leap, or flip it when the next
            // run picked a new heading before the previous one settled.
            let toward = if let Some(r) = fight {
                let heading = if r.turning() || r.running() { r.heading() } else { r.last_heading };
                let angle = if skimming || r.spent() { 1.67 } else { 2.08 };
                let yaw = (clock * 2.8).cos() * sweep.atan() * (1. - bolt)
                    + heading * angle * bolt;
                -flat * yaw.cos() + side * yaw.sin()
            } else {
                (-flat + side * (clock * 2.8).cos() * sweep).normalize_or_zero()
            };
            let direction = Vec3::Y * tilt.cos() + toward * tilt.sin();
            let across = toward.cross(Vec3::Y);
            fish = Some(Quat::from_mat3(&Mat3::from_cols(across, direction, across.cross(direction))));
            // The fish is where the fight has put it.
            let across = fight.map_or(sway * line, |r| {
                r.side * REACH * crate::style::fade(0.02, 0.4, line) + sway * 0.25 * line
            });
            // A run yanks the fish along its heading in short hard tugs.
            let tug = toward * bolt * (clock * 17.).sin().max(0.) * 0.16 * size;
            let place = at + side * across * (1. - lift) + tug * (1. - lift);
            // How hard it is breaking the surface: thrashing on a run or in
            // the weed, rolling in the shallows, barely stirring when spent.
            let roll = fight.filter(|r| r.on_turn()).map_or(0., |r| {
                ((r.t - r.end_of_last_run) / TURN_WINDOW * std::f32::consts::PI).sin()
            });
            let force = match fight {
                Some(r) if r.on_turn() => 1. - 0.7 * (r.t - r.end_of_last_run) / TURN_WINDOW,
                Some(r) if r.spent() => 0.22,
                Some(r) if r.in_kelp() => 0.85,
                Some(r) if r.running() => 1.,
                Some(r) => (0.3 + 0.5 * crate::style::fade(0.35, 0.1, r.distance())).max(0.9 * bolt),
                None => 0.35 + 0.65 * arc,
            } * (1. - lift);
            // The takeoff wake stays behind. No fresh spray in midair,
            // then a hard splash where the char actually comes down.
            let leap = movement == Move::Leap && lift < 0.1;
            let airborne = leap && arc > 0.24;
            let force = if airborne {
                0.
            } else if leap && fight.is_some_and(|r| {
                r.recovering() && r.t - r.end_of_last_run < 0.18
            }) {
                1.
            } else {
                force
            };
            if force > 0.02 || airborne {
                // The tail sweeps water back as the fish turns. Droplets
                // already aloft keep going even if the rod stops the run.
                let kick = fight.filter(|r| r.turning() || r.running()).map_or(Vec3::ZERO, |r| {
                    if rushing {
                        return flat * (2.4 * bolt);
                    }
                    -side * r.heading() * bolt * if skimming { 1.9 } else { 0.95 }
                });
                splash = Some(Splash { kick, at: place.with_y(level + 0.02), force, clock });
            }
            // Set the mouth on the surface together with the end of the
            // line, so the coloured flank shows except during a dive.
            let ride = (0.07 + 0.045 * bolt * (clock * 9.).sin()) * size * (1. - lift);
            place
                + Vec3::Y * (bob + ride + (height * arc + 0.26 * roll) * (1. - lift)
                    + lift * (near.y.max(bed) - level + 1.05 * size))
        }
        Phase::Landed => hand + flat * 0.52 * size,
        Phase::Lost | Phase::Rig | Phase::Pack => {
            hand + (flat * 0.25 - Vec3::Y * 0.35) * size
        }
    };
    if g.phase == Phase::Landed {
        fish = Some(Quat::from_rotation_y((now * 3.).sin() * 0.52));
    }
    let sag = match fight {
        Some(r) => (1. - r.tension / 0.25).max(0.) * 0.85,
        _ if g.phase == Phase::Wait => 0.32,
        _ => 0.,
    };
    // The line runs to the fish's mouth at the surface, not down through it.
    let hook = if g.phase == Phase::Reel { float.with_y(float.y.max(level + 0.03)) } else { float };
    let line = std::array::from_fn(|i| {
        let k = i as f32 / SECTIONS as f32;
        let bow = 4. * k * (1. - k) * sag;
        let mut point = tip.lerp(hook, k) + (side * 0.65 - Vec3::Y) * bow;
        if let Some(r) = fight {
            // A loose loop near the mouth stays visible in the close shot.
            let loose = (r.belly * 12.).sqrt().min(1.35);
            let loop_out = (k * k * k * (1. - k) * 9.48) * loose;
            point += side * loop_out * 1.45 - Vec3::Y * loop_out;
            point.y = point.y.max(level + 0.035);
        }
        point
    });
    // The bed runs out along one side of the cast, wherever it is wet.
    let bed = kelp_side(g.stand);
    let kelp = std::array::from_fn(|i| {
        let k = i as f32 / (FRONDS - 1) as f32;
        let wobble = (i as f32 * 2.4 + f32::from(g.stand)).sin();
        let at = retrieve(0.34 + 0.74 * k)
            + side * bed * (REACH * (1.02 + 0.1 * wobble) + 0.5 + 1.4 * (i % 2) as f32);
        let floor = terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32;
        let swell = (now * 1.3 + i as f32 * 1.7).sin();
        (floor < level - 0.25).then(|| {
            (
                at + Vec3::Y * (0.03 * swell - 0.03),
                Quat::from_rotation_y(wobble * 0.9 + swell * 0.12 + bed),
            )
        })
    });
    Rig {
        fight: fight.copied(),
        rod,
        line,
        float,
        fish,
        lantern: foot + (side * 0.7 + Vec3::Y * 0.22) * size,
        kelp,
        splash,
    }
}

pub fn update(
    feed: Res<Feed>,
    view: Res<View>,
    time: Res<Time>,
    catches: Res<Catches>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut parts: Query<(
        &mut Tackle,
        &mut Transform,
        &mut Visibility,
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
    strain: Res<Strain>,
) {
    let f = &feed.view;
    let now = time.elapsed_secs();
    let size = crate::cast::ground_scale(1.24, view.span, false, view.follow);
    // Followed from across thirty metres of water a fish is a speck. Draw
    // it and its spray larger the wider the shot, true to size up close.
    let show = if view.follow { (view.span / 11.).clamp(1., 3.2) } else { 1. };
    let mut stands = [None; STANDS];
    for pose in &f.poses {
        if let Some(g) = &pose.angling
            && let Some(slot) = stands.get_mut(g.stand as usize)
        {
            let t = crate::progress(f, pose) as f32;
            *slot = Some((g, tackle(&feed, g, t, now, size)));
        }
    }
    for (mut piece, mut transform, mut visibility, mut mesh, mut material) in &mut parts {
        let Some((g, rig)) = stands[piece.stand] else {
            piece.origin = None;
            *visibility = Visibility::Hidden;
            continue;
        };
        let Rig {
            rod,
            line,
            float,
            lantern,
            fish,
            kelp,
            splash,
            ref fight,
        } = rig;
        let fight = fight.as_ref();
        let splash = piece.emission(splash);
        let shown = match piece.part {
            Part::Rod(i) => {
                *transform = span(rod[i], rod[i + 1], size * (0.026 - i as f32 * 0.0025));
                true
            }
            Part::Cap => {
                *transform = Transform::from_translation(float + Vec3::Y * 0.105 * size)
                    .with_scale(Vec3::new(0.06, 0.081, 0.06) * size);
                fish.is_none()
            }
            Part::Line(i) => {
                *transform = span(line[i], line[i + 1], 0.006 * size);
                // The line itself shows its strain: pale, then amber, then red.
                let wanted = &strain.0[match fight.map(|r| r.tension) {
                    Some(t) if t > 0.8 => 2,
                    Some(t) if t > 0.6 => 1,
                    _ => 0,
                }];
                if &material.0 != wanted {
                    material.0 = wanted.clone();
                }
                true
            }
            Part::Float => {
                *transform = Transform::from_translation(float)
                    .with_scale(Vec3::new(0.085, 0.16, 0.085) * size);
                fish.is_none()
            }
            Part::Catch | Part::Tail | Part::Shadow(_) => {
                if let (Some(fish), Some(pose)) = (g.fish, fish) {
                    let tail = matches!(piece.part, Part::Tail | Part::Shadow(true));
                    let model = catches.mesh(fish.kind, tail);
                    if &mesh.0 != model { mesh.0 = model.clone(); }
                    let far = if g.phase == Phase::Reel { show } else { 1. };
                    let long = (0.24 + (fish.grams as f32 / 7000.).sqrt() * 0.55) * size * far;
                    // It thrashes on a run, swims steadily when led, and
                    // comes in on its side once it has nothing left.
                    let (rate, swing, roll) = match fight {
                        Some(r) if r.spent() => (5., 0.4, 1.25),
                        Some(r) => {
                            let bank = if r.on_turn() {
                                r.last_heading * ((r.t - r.end_of_last_run) * std::f32::consts::PI / TURN_WINDOW).sin()
                            } else { 0. };
                            (11. + 13. * r.bolt(), 0.8 + 0.7 * r.bolt(), bank)
                        }
                        None => (14., 1., 0.),
                    };
                    // Integrate the beat so changing speed cannot skip a stroke.
                    let beat = piece.phase + time.delta_secs() * rate;
                    piece.phase = beat % std::f32::consts::TAU;
                    let body = pose
                        * Quat::from_rotation_y(roll + (now * 3.1).sin() * 0.12)
                        * Quat::from_rotation_z(beat.sin() * 0.15 * swing);
                    let (mouth, pose, scale) = if matches!(piece.part, Part::Shadow(_)) {
                        let level = water::surface_height(f.minute);
                        let forward = (body * Vec3::Y).with_y(0.).normalize_or_zero();
                        if g.phase != Phase::Reel || float.y > level + 0.48 || forward == Vec3::ZERO {
                            *visibility = Visibility::Hidden;
                            continue;
                        }
                        let flat = Quat::from_mat3(&Mat3::from_cols(
                            forward.cross(Vec3::Y), forward, Vec3::Y,
                        ));
                        (float.with_y(level + 0.009), flat, Vec3::new(1., 1., 0.012))
                    } else {
                        (float, body, Vec3::ONE)
                    };
                    let (at, rotation) = if tail {
                        (mouth - pose * Vec3::Y * long * catch::HINGE,
                         pose * Quat::from_rotation_z(beat.cos() * 0.63 * swing.min(1.2)))
                    } else { (mouth, pose) };
                    *transform = Transform::from_translation(at)
                        .with_rotation(rotation)
                        .with_scale(scale * long);
                    true
                } else { false }
            }
            Part::Kelp(i) => {
                if let Some((at, turn)) = kelp[i] {
                    // A bulb with its blades trailing flat on the surface.
                    *transform = Transform::from_translation(at)
                        .with_rotation(turn)
                        .with_scale(Vec3::new(0.34, 0.07, 1.25));
                }
                kelp[i].is_some()
            }
            Part::Spray(i) => match splash.and_then(|s| s.drop(i, size * show.min(1.25))) {
                Some((at, radius)) => {
                    *transform = Transform::from_translation(at).with_scale(Vec3::splat(radius));
                    true
                }
                None => false,
            },
            Part::Ring(i) => match splash {
                Some(s) => {
                    let (ring_size, strength) = (size * show, 0.8);
                    let (radius, left) = s.ring(i, ring_size);
                    *transform = Transform::from_translation(s.at + Vec3::Y * 0.01 * i as f32)
                        .with_scale(Vec3::new(radius, 1., radius));
                    if let Some(m) = materials.get_mut(&material.0) {
                        m.base_color.set_alpha(left * strength);
                    }
                    true
                }
                None => false,
            },
            Part::Lantern => {
                *transform = Transform::from_translation(lantern)
                    .with_scale(Vec3::splat(0.07 * size));
                f.fishing.lantern
            }
        };
        *visibility = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_rod_bends_without_moving_the_hand_or_stretching() {
        let hand = Vec3::Y;
        let straight = blank(hand, Vec3::X, 1., 0., 1.);
        let bent = blank(hand, Vec3::X, 1., 1., 1.);
        assert_eq!(bent[1], hand);
        assert_eq!(straight[0], bent[0]);
        assert!(bent[SECTIONS].y < straight[SECTIONS].y - 0.5);
        let length: f32 = bent[1..].windows(2).map(|p| p[0].distance(p[1])).sum();
        assert!((length - ROD).abs() < 0.0001);
    }

    #[test]
    fn a_wake_stays_where_the_fish_broke_water() {
        for part in [Part::Ring(0), Part::Spray(0)] {
            let mut piece = Tackle { stand: 0, part, phase: 0., origin: None };
            let start = Splash { kick: Vec3::ZERO, at: Vec3::ZERO, force: 1., clock: 0. };
            piece.emission(Some(start));
            let away = Splash { kick: Vec3::ZERO, at: Vec3::X, force: 0.2, clock: 0.3 };
            let wake = piece.emission(Some(away)).unwrap();
            assert_eq!((wake.at, wake.force, wake.clock), (start.at, start.force, away.clock));
            let next = piece.emission(Some(Splash { clock: 1.3, ..away })).unwrap();
            assert_eq!(next.at, away.at);
        }
    }

    #[test]
    fn a_running_fish_throws_more_spray_than_a_spent_one() {
        let count = |force: f32| {
            (0..200)
                .map(|frame| {
                    let s = Splash { kick: Vec3::ZERO, at: Vec3::new(3., -1., 7.), force, clock: frame as f32 / 60. };
                    (0..DROPS)
                        .filter_map(|i| s.drop(i, 1.))
                        .inspect(|(at, radius)| {
                            // Spray stays over the fish, above the water.
                            assert!(at.y > -1.05 && at.y < 0.2, "{at}");
                            assert!(at.with_y(-1.).distance(s.at) < 0.8, "{at}");
                            assert!(*radius > 0.01 && *radius < 0.07);
                        })
                        .count()
                })
                .sum::<usize>()
        };
        let (quiet, wild) = (count(0.22), count(1.));
        assert!(quiet > 0 && wild > quiet * 3, "{quiet} {wild}");
        let s = Splash { kick: Vec3::ZERO, at: Vec3::ZERO, force: 1., clock: 0.1 };
        for i in 0..RINGS {
            let (radius, left) = s.ring(i, 1.);
            assert!((0.18..1.4).contains(&radius) && (0.0..=1.).contains(&left));
        }
    }
}
