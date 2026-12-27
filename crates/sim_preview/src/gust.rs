//! A gust and an umbrella, as they are seen.
//!
//! The island plays a gust against an open umbrella a tick at a time
//! (`sim_core::gust::Flight`) and keeps what it started from. This steps
//! the same flight from the same start at the pace of people, whatever
//! speed the island's clock is running at, so the umbrella goes where the
//! island says it went and whoever ran, grabbed, missed, sat down or
//! stopped it does so in the same place on the same tick.
//!
//! Nothing here decides anything. Somebody the flight puts on the ground
//! goes down as anyone pushed over does (`tumble`); when it is over
//! everyone walks back to where the island has them; and an umbrella the
//! island says is still lying on a roof or against a wall is drawn there
//! until somebody takes it home.
use crate::bridge::*;
use bevy::prelude::*;
use sim_core::gust::{Brolly, End, Flight, Gust, HZ, Happening, Mode, V, water};
use std::collections::HashMap;
use std::sync::Mutex;

/// Real seconds one island minute lasts while stories play.
const SECONDS_A_MINUTE: f64 = 6.;
/// One older than this many island minutes is over, seen or not.
const STALE: f64 = 12.;
/// The drawn canopy's rim, and how far down the stick the hand is.
const RIM: f32 = 0.84;
const STICK: f32 = 1.05;
/// How long after it is settled before people go back to their day.
const AFTER: f32 = 1.3;
/// A roof, near enough.
const ROOF: f32 = 3.5;

#[derive(Clone, Copy, Debug)]
struct Actor {
    who: usize,
    at: Vec3,
    face: Vec3,
    walking: bool,
    /// When they came into it (run seconds) and where they were drawn then.
    joined: Option<(f32, Vec3)>,
    down: bool,
    released: bool,
}

struct Run {
    serial: u32,
    seen: f64,
    clock: f32,
    /// Part of a tick not yet stepped.
    owed: f32,
    flight: Flight,
    origin: Vec3,
    actors: Vec<Actor>,
    /// Pushes still to be given: who, the change of speed, and from where.
    pushes: Vec<(usize, Vec3, Vec3)>,
    /// Seconds since the flight was settled.
    after: f32,
    behind: f32,
    done: bool,
}

static RUNS: Mutex<Option<HashMap<u32, Run>>> = Mutex::new(None);
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Hold every gust at this many seconds in, for a rehearsed still.
pub(crate) fn hold(seconds: f32) {
    HELD.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

fn held() -> Option<f32> {
    let held = f32::from_bits(HELD.load(std::sync::atomic::Ordering::Relaxed));
    (!held.is_nan()).then_some(held)
}

fn flat(v: V) -> Vec3 {
    Vec3::new(v.x, 0., v.y)
}

fn ss(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Run {
    fn new(g: &Gust, feed: &Feed, now: f64) -> Self {
        let flight = g.flight(&feed.data);
        let [x, y, _] = g.launch.origin;
        let origin = Vec3::new(x as f32, 0., y as f32);
        let actors = std::iter::once(g.who)
            .chain(g.launch.others.iter().map(|o| o.who))
            .map(|who| Actor { who, at: origin, face: Vec3::X, walking: false, joined: None, down: false, released: false })
            .collect();
        Run { serial: g.serial, seen: now, clock: 0., owed: 0., flight, origin, actors, pushes: vec![], after: 0., behind: 0., done: false }
    }

    /// A place of the flight on the ground as it is drawn.
    fn on_ground(&self, feed: &Feed, p: V) -> Vec3 {
        let q = self.origin + flat(p);
        Vec3::new(q.x, crate::roadbed::ground(feed, f64::from(q.x), f64::from(q.z)), q.z)
    }

    fn step(&mut self, feed: &Feed, dt: f32) {
        self.clock += dt;
        if self.flight.over.is_none() {
            let launch = &self.flight.launch;
            let wet = water(&feed.ground.kernel, launch.origin, launch.sea);
            self.owed += dt * HZ;
            while self.owed >= 1. && self.flight.over.is_none() {
                self.owed -= 1.;
                self.flight.step(&wet);
            }
        } else {
            self.after += dt;
        }
        let settled = self.after > AFTER;
        for k in 0..self.actors.len() {
            let r = self.flight.runners[k];
            let mut a = self.actors[k];
            if a.released {
                continue;
            }
            let in_it = k == 0 || r.mode != Mode::Walking;
            if in_it && a.joined.is_none() {
                a.joined = Some((self.clock, crate::island_base(feed, a.who).0));
            }
            let Some((since, from)) = a.joined else {
                self.actors[k] = a;
                continue;
            };
            if settled {
                // Back to where the island has them, at a walk.
                let (home, heading, _) = crate::island_base(feed, a.who);
                let rate = match feed.view.speed {
                    0 | u32::MAX => 1.,
                    speed => speed.min(20) as f32,
                };
                let gap = (home - a.at).with_y(0.);
                let stride = if gap.length() > 8. { 2.6 } else { 1.5 } * rate * dt;
                if gap.length() <= stride.max(0.25) {
                    a.at = home;
                    if let Some(heading) = heading {
                        a.face = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
                    }
                    a.released = true;
                } else {
                    let step = gap.normalize() * stride;
                    let next = a.at + step;
                    a.at = Vec3::new(next.x, crate::roadbed::ground(feed, f64::from(next.x), f64::from(next.z)), next.z);
                    a.face = gap.normalize();
                    a.walking = true;
                }
            } else {
                let there = self.on_ground(feed, r.at);
                // Someone walking by comes into it from where they are drawn.
                let blend = if k == 0 { 1. } else { ss((self.clock - since) / 0.6) };
                a.at = from.lerp(there, blend);
                a.face = flat(r.facing).normalize_or(a.face);
                a.walking = r.down <= 0. && r.vel.len() > 0.35;
                if r.down > 0. && !a.down {
                    let way = flat(r.vel).normalize_or(a.face);
                    self.pushes.push((a.who, way * 3.6, a.at - way));
                }
                a.down = r.down > 0.;
            }
            self.actors[k] = a;
        }
        self.done = settled && self.actors.iter().all(|a| a.released || a.joined.is_none());
    }

    fn actor(&self, who: usize) -> Option<&Actor> {
        self.actors.iter().find(|a| a.who == who && a.joined.is_some() && !a.released)
    }
}

/// Play every gust the island has under way. Runs before anything asks
/// where anybody is.
pub fn run(feed: Res<Feed>) {
    play(&feed);
}

fn play(feed: &Feed) {
    let speed = feed.view.speed;
    let now = crate::tempo::seconds();
    let clock = feed.view.visual_time();
    let gusts = &feed.view.gusts;
    let frozen = held().is_some();
    let mut first = true;
    loop {
        let mut pushes = vec![];
        let mut more = false;
        let h = 1. / 60.;
        {
            let Ok(mut runs) = RUNS.lock() else { return };
            let runs = runs.get_or_insert_with(HashMap::new);
            if speed != u32::MAX && speed > 20 {
                runs.clear();
                return;
            }
            if first {
                runs.retain(|serial, _| gusts.iter().any(|g| g.serial == *serial));
            }
            for g in gusts.iter() {
                let age = clock - g.at as f64;
                if age < 0. {
                    runs.remove(&g.serial);
                    continue;
                }
                if !runs.contains_key(&g.serial) {
                    if age > STALE || now == 0. && !frozen {
                        continue;
                    }
                    let mut run = Run::new(g, feed, now);
                    run.behind = held().unwrap_or((age * SECONDS_A_MINUTE) as f32).min(120.);
                    runs.insert(g.serial, run);
                }
                let run = runs.get_mut(&g.serial).unwrap();
                if run.behind > 0. {
                    let step = run.behind.min(h);
                    run.step(feed, step);
                    run.behind -= step;
                    more |= run.behind > 0.;
                    run.seen = now;
                } else if first && !run.done && !frozen && speed != u32::MAX && speed != 0 {
                    let dt = ((now - run.seen) as f32).clamp(0., 0.1);
                    run.step(feed, dt);
                    run.seen = now;
                } else {
                    run.seen = now;
                }
                pushes.append(&mut run.pushes);
            }
        }
        for (who, dv, from) in pushes {
            crate::tumble::push(feed, who, dv, from);
        }
        if !more {
            break;
        }
        if frozen {
            crate::tumble::advance(feed, h);
        }
        first = false;
    }
}

/// Where someone in a gust is, the way they face (the island's
/// convention) and whether they are on the move; `base_pose` asks first.
pub fn pose(_feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let runs = RUNS.lock().ok()?;
    let runs = runs.as_ref()?;
    runs.values().filter(|r| !r.done).find_map(|r| {
        let a = r.actor(i)?;
        Some((a.at, Some(f64::from(a.face.z.atan2(a.face.x))), a.walking))
    })
}

/// Whether the wind has this resident's umbrella, so that the one in
/// their hand is not drawn as well.
pub fn has_umbrella_of(i: usize) -> bool {
    let Ok(runs) = RUNS.lock() else { return false };
    runs.as_ref().is_some_and(|runs| runs.values().any(|r| !r.done && r.actors[0].who == i))
}

fn first_name(feed: &Feed, who: usize) -> String {
    feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned()
}

/// The line under the picture while one is being watched.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let runs = RUNS.lock().ok()?;
    let r = runs.as_ref()?.values().filter(|r| !r.done).find(|r| r.actor(i).is_some())?;
    let who = first_name(feed, r.actors[0].who);
    let other = |k: usize| first_name(feed, r.actors[k].who);
    let f = &r.flight;
    let missed = f.seen.iter().rev().find_map(|&(tick, h)| match h {
        Happening::Lunge(k) | Happening::Dive(k) if (f.tick - tick) as f32 / HZ < 2.5 => Some(k),
        _ => None,
    });
    Some(match f.state {
        Brolly::Held => format!("A gust has hold of {who}'s umbrella."),
        Brolly::Inverted => format!("{who}'s umbrella is inside out."),
        Brolly::Loose | Brolly::Still | Brolly::Pinned(_) if f.over.is_some() => format!("{who} lets it go."),
        Brolly::Loose => match missed {
            Some(0) => format!("{who} grabs, and it is gone again."),
            Some(k) => format!("{} grabs for it and misses.", other(k)),
            None if r.actors[0].down => format!("{who} is down. The umbrella is not waiting."),
            None => format!("{who} is after an umbrella."),
        },
        Brolly::Still => format!("It has stopped. {who} is nearly there."),
        Brolly::Pinned(room) => format!("The wind has it against the wall of {}.", feed.data.rooms[room].spoken()),
        Brolly::Snagged(k) => format!("It has found {}.", other(k)),
        Brolly::Caught(0) => format!("{who} has it."),
        Brolly::Caught(k) => format!("{} has it for {who}.", other(k)),
        Brolly::Roof(room) => format!("It is on the roof of {}.", feed.data.rooms[room].spoken()),
        Brolly::Sea => "It is in the sea.".to_string(),
    })
}

/// The gust under way nearest `aim`: who has lost it, where it began and
/// where the umbrella is now.
pub fn nearest(aim: Vec3) -> Option<(usize, Vec3, Vec3)> {
    let runs = RUNS.lock().ok()?;
    runs.as_ref()?
        .values()
        .min_by(|a, b| a.origin.distance_squared(aim).total_cmp(&b.origin.distance_squared(aim)))
        .map(|r| (r.actors[0].who, r.actors[0].at, r.origin + flat(r.flight.at)))
}

/// A line for the rehearsal's log: where each run has got to.
pub fn report() -> String {
    let Ok(runs) = RUNS.lock() else { return String::new() };
    let Some(runs) = runs.as_ref() else { return "no gust is being played".into() };
    runs.values()
        .map(|r| {
            let f = &r.flight;
            format!(
                "gust {} at {:.1}s: {:?} at ({:.1}, {:.1}) up {:.1}, owner {:?} at ({:.1}, {:.1}); seen {:?}",
                r.serial,
                r.clock,
                f.state,
                f.at.x,
                f.at.y,
                f.h,
                f.runners[0].mode,
                f.runners[0].at.x,
                f.runners[0].at.y,
                f.seen.iter().filter(|(_, h)| *h != Happening::Hop).collect::<Vec<_>>()
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// An umbrella the wind has, by the gust's serial; its two canopies (the
/// right way out, and inside out) are its children.
#[derive(Component)]
pub struct Blown(u32);
#[derive(Component)]
pub struct Canopy(bool);

/// Where the umbrella's handle end is, the way its stick points, how far
/// it has turned about the stick, and whether it is inside out.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lie {
    hub: Vec3,
    stick: Vec3,
    spin: f32,
    inverted: bool,
}

impl Lie {
    fn transform(self) -> Transform {
        let stick = self.stick.normalize_or(Vec3::Y);
        Transform {
            translation: self.hub - stick * STICK,
            rotation: Quat::from_rotation_arc(Vec3::Y, stick) * Quat::from_rotation_y(self.spin),
            scale: Vec3::ONE,
        }
    }
}

/// The umbrella of a run in progress.
fn live(feed: &Feed, r: &Run) -> Lie {
    let f = &r.flight;
    let t = f.seconds();
    let wind = flat(f.air(t)).normalize_or(Vec3::X);
    let ground = r.on_ground(feed, f.at);
    // The right paw, a little out from the body.
    let hand = |k: usize| {
        let a = &r.actors[k];
        a.at + Vec3::Y * 1.05 + Vec3::new(-a.face.z, 0., a.face.x) * 0.32
    };
    match f.state {
        Brolly::Held | Brolly::Inverted => {
            // Up over the head, and pulled over as the gust comes on.
            let lean = 0.9 * ss((f.gust(t) - 0.7) / 1.2);
            let shake = if f.state == Brolly::Inverted { 0.25 * (t * 9.).sin() } else { 0. };
            let stick = (Vec3::Y + wind * (lean + shake)).normalize();
            Lie { hub: hand(0) + stick * STICK, stick, spin: 0., inverted: f.state == Brolly::Inverted }
        }
        Brolly::Loose if f.h > 0.3 => {
            // In the air it goes over and over.
            let turn = Quat::from_axis_angle(wind.cross(Vec3::Y).normalize_or(Vec3::Z), -t * 5.);
            Lie { hub: ground + Vec3::Y * (f.h + 0.3), stick: turn * Vec3::Y, spin: 0., inverted: false }
        }
        Brolly::Loose => {
            // On the ground it bowls along on its rim, open side to the wind.
            let stick = (wind + Vec3::Y * 0.12).normalize();
            Lie { hub: ground + Vec3::Y * (RIM + f.h), stick, spin: f.rolled / RIM, inverted: false }
        }
        Brolly::Still => Lie { hub: ground + Vec3::Y * 0.5, stick: (wind + Vec3::Y * 0.9).normalize(), spin: f.rolled / RIM, inverted: false },
        Brolly::Pinned(_) => Lie { hub: ground + Vec3::Y * (RIM * 0.8 + f.h * 0.3), stick: wind, spin: f.rolled / RIM, inverted: false },
        Brolly::Snagged(k) => {
            let head = r.actors[k].at + Vec3::Y * 1.45;
            Lie { hub: head - wind * 0.1, stick: (wind + Vec3::Y * 0.3).normalize(), spin: 0., inverted: false }
        }
        Brolly::Caught(k) => {
            // Held shut-side down against the wind, low.
            let stick = (Vec3::Y * 0.6 - wind).normalize();
            Lie { hub: hand(k) + stick * STICK, stick, spin: 0., inverted: false }
        }
        Brolly::Roof(_) => Lie { hub: ground + Vec3::Y * (ROOF + 0.4), stick: (wind * 0.8 + Vec3::Y * 0.6).normalize(), spin: 1., inverted: false },
        Brolly::Sea => {
            // Upside down on the water, going away.
            let water = Vec3::new(ground.x, f.launch.sea, ground.z);
            let since = f.seen.iter().find(|(_, h)| *h == Happening::Sea).map_or(0., |&(tick, _)| (f.tick - tick) as f32 / HZ);
            Lie { hub: water + wind * (1.2 * since) + Vec3::Y * 0.3, stick: (-Vec3::Y + wind * 0.2).normalize(), spin: since * 0.7, inverted: false }
        }
    }
}

/// An umbrella the island says is still lying where the wind left it.
fn lodged(feed: &Feed, g: &Gust) -> Option<Lie> {
    if !g.lying() || g.closed.is_none() {
        return None;
    }
    let [x, z, up] = g.resting();
    let ground = Vec3::new(x as f32, crate::roadbed::ground(feed, x, z), z as f32);
    let wind = flat(g.launch.wind).normalize_or(Vec3::X);
    Some(match g.end {
        End::Roof(_) => Lie { hub: ground + Vec3::Y * (ROOF + 0.4), stick: (wind * 0.8 + Vec3::Y * 0.6).normalize(), spin: 1., inverted: false },
        End::Wall(_) => Lie { hub: ground + Vec3::Y * (0.45 + up as f32 * 0.2), stick: (wind + Vec3::Y * 0.5).normalize(), spin: g.serial as f32, inverted: false },
        _ => Lie { hub: ground + Vec3::Y * 0.5, stick: (wind + Vec3::Y * 0.9).normalize(), spin: g.serial as f32, inverted: false },
    })
}

/// Draw each umbrella the wind has, or has left somewhere.
pub fn show(
    mut commands: Commands,
    feed: Res<Feed>,
    meshes: Option<Res<crate::scene::ResidentMeshes>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut blown: Query<(Entity, &Blown, &mut Transform, &Children)>,
    mut canopies: Query<(&Canopy, &mut Visibility)>,
    mut looks: Local<Option<(Handle<StandardMaterial>, Handle<StandardMaterial>)>>,
) {
    let Some(meshes) = meshes else { return };
    let mut lies: HashMap<u32, Lie> = HashMap::new();
    if feed.view.speed == u32::MAX || feed.view.speed <= 20 {
        if let Ok(runs) = RUNS.lock() {
            for r in runs.iter().flat_map(|runs| runs.values()).filter(|r| !r.done) {
                // Once people are walking away it is in a bag, or it is
                // wherever the island says it was left.
                if r.after <= AFTER || matches!(r.flight.state, Brolly::Sea) {
                    lies.insert(r.serial, live(&feed, r));
                }
            }
        }
    }
    for g in feed.view.gusts.iter() {
        if !lies.contains_key(&g.serial)
            && let Some(lie) = lodged(&feed, g)
        {
            lies.insert(g.serial, lie);
        }
    }
    for (entity, Blown(serial), mut place, children) in &mut blown {
        let Some(lie) = lies.remove(serial) else {
            commands.entity(entity).despawn();
            continue;
        };
        place.set_if_neq(lie.transform());
        for child in children.iter() {
            if let Ok((Canopy(inverted), mut seen)) = canopies.get_mut(child) {
                seen.set_if_neq(if *inverted == lie.inverted { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
    let (cloth, metal) = looks.get_or_insert_with(|| {
        let mut mat = |rgb: u32, rough: f32| {
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
                perceptual_roughness: rough,
                double_sided: true,
                cull_mode: None,
                ..default()
            })
        };
        (mat(0x267e83, 0.85), mat(0x4a4d50, 0.5))
    });
    for (serial, lie) in lies {
        commands.spawn((
            Blown(serial),
            lie.transform(),
            Visibility::Visible,
            children![
                (Mesh3d(meshes.cube.clone()), MeshMaterial3d(metal.clone()), Transform::from_xyz(0., STICK / 2., 0.).with_scale(Vec3::new(0.03, STICK + 0.1, 0.03))),
                (Canopy(false), Mesh3d(meshes.canopy.clone()), MeshMaterial3d(cloth.clone()), Transform::from_xyz(0., STICK, 0.), Visibility::Inherited),
                (
                    Canopy(true),
                    Mesh3d(meshes.canopy.clone()),
                    MeshMaterial3d(cloth.clone()),
                    Transform::from_xyz(0., STICK - 0.25, 0.).with_scale(Vec3::new(0.8, -1.5, 0.8)),
                    Visibility::Hidden,
                ),
            ],
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_umbrella_bowling_along_stands_on_its_rim() {
        let lie = Lie { hub: Vec3::new(0., RIM, 0.), stick: Vec3::X, spin: 0.7, inverted: false };
        let t = lie.transform();
        // The hub is where the canopy's crown is drawn, and a rib tip
        // reaches the ground under it.
        let crown = t.transform_point(Vec3::Y * STICK);
        assert!((crown - lie.hub).length() < 1e-4, "{crown}");
        let lowest = (0..64)
            .map(|k| {
                let a = k as f32 / 64. * std::f32::consts::TAU;
                t.transform_point(Vec3::new(a.sin() * RIM, STICK, a.cos() * RIM)).y
            })
            .fold(f32::MAX, f32::min);
        assert!(lowest.abs() < 0.02, "{lowest}");
    }
}
