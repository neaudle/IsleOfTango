//! A gull at somebody's dinner, as it is seen.
//!
//! The island plays a raid a tick at a time in the eater's own frame
//! (`sim_core::snatch::Raid`) and keeps what it started from. This steps
//! the same raid from the same start at the pace of people, whatever speed
//! the island's clock is running at, and stands it where the eater is
//! drawn: ahead of them is ahead of them, whichever bench that is. So the
//! bird comes down where the island says, walks in while the eater's head
//! is down, is waved off or is not, and whoever went over, ran, jumped or
//! got it back does so on the same tick.
//!
//! Nothing here decides anything. The birds are the shore's own
//! (`wildlife::gull`), flown from here for as long as the raid lasts. The
//! one thing chosen is which hand the island's "left" is, so that someone
//! giving chase runs down the aisle and not through the next table.
use crate::bridge::*;
use crate::cast::acting::{Cue, Part, Tone};
use crate::labour::{self, Acted};
use crate::wildlife::{Flown, Gull, PUPPETS, Puppet, Wings};
use bevy::prelude::*;
use sim_core::snatch::{End, FOOD, HZ, Happening, Mode, Piece, Raid, Snatch, Stance, V};
use std::collections::HashMap;
use std::sync::Mutex;

/// Real seconds one island minute lasts while stories play.
const SECONDS_A_MINUTE: f64 = 6.;
/// One older than this many island minutes is over, seen or not.
const STALE: f64 = 12.;
/// How long the birds are followed after it is settled.
const AFTER: f32 = 5.;

struct Run {
    serial: u32,
    who: usize,
    seen: f64,
    clock: f32,
    /// Part of a tick not yet stepped.
    owed: f32,
    raid: Raid,
    /// Where the eater sat, the way they faced and their left.
    origin: Vec3,
    ahead: Vec3,
    left: Vec3,
    /// Where the eater is drawn while they are out of their seat.
    at: Vec3,
    face: Vec3,
    up: bool,
    walking: bool,
    down: bool,
    released: bool,
    /// A push still to be given: the change of speed, and from where.
    push: Option<(Vec3, Vec3)>,
    /// How each bird is drawn: yaw last frame, bank, wings shut.
    wings: Vec<(f32, f32, f32)>,
    /// Where each bird was when the island stopped following it.
    drift: Vec<(Vec3, f32)>,
    after: f32,
    behind: f32,
    done: bool,
}

static RUNS: Mutex<Option<HashMap<u32, Run>>> = Mutex::new(None);
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Hold every raid at this many seconds in, for a rehearsed still.
pub(crate) fn hold(seconds: f32) {
    HELD.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

fn held() -> Option<f32> {
    let held = f32::from_bits(HELD.load(std::sync::atomic::Ordering::Relaxed));
    (!held.is_nan()).then_some(held)
}

fn ss(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// Whether somebody could stand there: not on the yard's furniture, and
/// not in the sea.
fn clear(feed: &Feed, at: Vec3) -> bool {
    let (x, z) = (f64::from(at.x), f64::from(at.z));
    if crate::hall_yard::local(&feed.data, at).is_some_and(|(x, y)| crate::hall_yard::blocked(x, y)) {
        return false;
    }
    crate::terrain::surface(&feed.ground, x, z) as f32 > crate::water::surface_height(feed.view.minute) + 0.1
}

impl Run {
    fn new(s: &Snatch, feed: &Feed, now: f64) -> Self {
        let (origin, heading, _) = crate::island_base(feed, s.who);
        let ahead = heading.map_or(Vec3::X, |h| Vec3::new(h.cos() as f32, 0., h.sin() as f32));
        let left = Vec3::new(ahead.z, 0., -ahead.x);
        let raid = s.raid();
        // Whichever hand keeps the chase off the furniture.
        let trouble = |left: Vec3| {
            let mut raid = raid.clone();
            let mut n = 0;
            while raid.over.is_none() {
                raid.step();
                if raid.tick % 6 == 0 && raid.man.at != V::ZERO {
                    let at = origin + ahead * raid.man.at.x + left * raid.man.at.y;
                    n += usize::from(!clear(feed, at));
                }
            }
            n
        };
        let left = if trouble(-left) < trouble(left) { -left } else { left };
        let birds = raid.birds.len();
        Run {
            serial: s.serial,
            who: s.who,
            seen: now,
            clock: 0.,
            owed: 0.,
            raid,
            origin,
            ahead,
            left,
            at: origin,
            face: ahead,
            up: false,
            walking: false,
            down: false,
            released: false,
            push: None,
            wings: vec![(0., 0., 0.); birds],
            drift: vec![],
            after: 0.,
            behind: 0.,
            done: false,
        }
    }

    /// A place of the raid, level with the eater's feet.
    fn place(&self, p: V) -> Vec3 {
        self.origin + self.ahead * p.x + self.left * p.y
    }

    fn way(&self, v: V) -> Vec3 {
        self.ahead * v.x + self.left * v.y
    }

    /// What a bird's feet are on there, above the eater's floor.
    fn perch(&self, feed: &Feed, at: Vec3) -> f32 {
        crate::hall_yard::local(&feed.data, at).and_then(|(x, y)| crate::hall_yard::top(x, y)).unwrap_or(0.)
    }

    fn step(&mut self, feed: &Feed, dt: f32) {
        self.clock += dt;
        if self.raid.over.is_none() {
            self.owed += dt * HZ;
            while self.owed >= 1. && self.raid.over.is_none() {
                self.owed -= 1.;
                self.raid.step();
            }
        } else {
            if self.drift.is_empty() {
                self.drift = self.raid.birds.iter().map(|b| (self.place(b.at), b.h)).collect();
            }
            self.after += dt;
            // Nobody is following them now: they go on the way they were going.
            for (k, b) in self.raid.birds.iter().enumerate() {
                let way = self.way(V::new(b.yaw.cos(), b.yaw.sin()));
                let (at, h) = &mut self.drift[k];
                let rise = ss(self.after / 1.2);
                *at += way * (b.speed.max(6. * rise)) * dt;
                *h += 1.6 * rise * dt;
            }
        }
        let m = self.raid.man;
        let was_up = self.up;
        let seated = matches!(m.stance, Stance::Eating | Stance::Shooing | Stance::Covering | Stance::Startled) && m.at == V::ZERO;
        self.up = !seated;
        if self.up {
            let there = self.place(m.at);
            if !was_up {
                self.at = self.origin;
            }
            if clear(feed, there) || m.at.len() < 0.9 {
                self.walking = (there - self.at).length() > 0.02 * dt * HZ && m.stance != Stance::Down;
                self.at = there;
            } else {
                self.walking = false;
            }
            self.face = self.way(m.facing).normalize_or(self.face);
        }
        let down = m.stance == Stance::Down;
        if down && !self.down {
            // Over backwards off the bench, or forward off wet feet.
            let over = m.at == V::ZERO;
            let way = if over { -self.ahead } else { self.way(m.facing).normalize_or(self.ahead) };
            self.push = Some((way * if over { 3.4 } else { 3.1 }, self.at - way));
        }
        self.down = down;
        if self.raid.over.is_some() {
            self.released = true;
            self.up = false;
        }
        self.done = self.after > AFTER;
    }

    /// Where a bird is drawn: its place, and how high its feet are.
    fn bird(&self, feed: &Feed, k: usize) -> (Vec3, f32, bool) {
        let b = self.raid.birds[k];
        let (at, h) = self.drift.get(k).copied().unwrap_or((self.place(b.at), b.h));
        let standing = matches!(b.mode, Mode::Standing | Mode::Stepping | Mode::Ground) && self.drift.is_empty();
        let perch = if h < 1.2 { self.perch(feed, at) } else { 0. };
        (at, h.max(perch), standing)
    }

    /// Where the piece is drawn, if it is out of the bowl.
    fn piece(&self, feed: &Feed) -> Option<(Vec3, Quat)> {
        let r = &self.raid;
        match r.piece {
            Piece::Plate | Piece::Gone => None,
            Piece::Bill(k) => {
                let b = r.birds[k];
                let (at, h, _) = self.bird(feed, k);
                let way = self.way(V::new(b.yaw.cos(), b.yaw.sin()));
                Some((at + Vec3::Y * (h + 0.03) + way * 0.36, Quat::from_rotation_y(way.x.atan2(way.z))))
            }
            Piece::Falling => Some((self.place(r.at) + Vec3::Y * r.h, Quat::from_rotation_x(self.clock * 9.) * Quat::from_rotation_z(self.clock * 5.))),
            Piece::Lying => Some((self.place(r.at) + Vec3::Y * 0.03, Quat::IDENTITY)),
            Piece::Hand => {
                let right = Vec3::new(-self.face.z, 0., self.face.x);
                Some((self.at + Vec3::Y * 1.02 + self.face * 0.3 + right * 0.2, Quat::IDENTITY))
            }
        }
    }

    /// Seconds since something happened, if it has.
    fn since(&self, want: fn(&Happening) -> bool) -> Option<f32> {
        let r = &self.raid;
        r.seen.iter().rev().find(|(_, h)| want(h)).map(|&(tick, _)| (r.tick - tick) as f32 / HZ + self.after)
    }
}

/// Play every raid the island has under way. Runs before anything asks
/// where anybody is.
pub fn run(feed: Res<Feed>) {
    play(&feed);
}

fn play(feed: &Feed) {
    let speed = feed.view.speed;
    let now = crate::tempo::seconds();
    let clock = feed.view.visual_time();
    let all = &feed.view.snatches;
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
                runs.retain(|serial, _| all.iter().any(|s| s.serial == *serial));
            }
            for s in all.iter() {
                let age = clock - s.at as f64;
                if age < 0. {
                    runs.remove(&s.serial);
                    continue;
                }
                if !runs.contains_key(&s.serial) {
                    if age > STALE || now == 0. && !frozen {
                        continue;
                    }
                    let mut run = Run::new(s, feed, now);
                    run.behind = held().unwrap_or((age * SECONDS_A_MINUTE) as f32).min(120.);
                    runs.insert(s.serial, run);
                }
                let run = runs.get_mut(&s.serial).unwrap();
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
                if let Some((dv, from)) = run.push.take() {
                    pushes.push((run.who, dv, from));
                }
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

fn with<T>(i: usize, f: impl FnOnce(&Run) -> Option<T>) -> Option<T> {
    let runs = RUNS.lock().ok()?;
    let run = runs.as_ref()?.values().filter(|r| !r.done && !r.released).find(|r| r.who == i)?;
    f(run)
}

/// Where someone out of their seat after a gull is, the way they face (the
/// island's convention) and whether they are on the move; `base_pose` asks
/// first.
pub fn pose(_feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    with(i, |r| r.up.then(|| (r.at, Some(f64::from(r.face.z.atan2(r.face.x))), r.walking)))
}

/// Whether a gull has this resident up off their bench.
pub fn up(i: usize) -> bool {
    with(i, |r| r.up.then_some(())).is_some()
}

/// Whether the dinner in front of this resident has gone: in a bill, on the
/// ground, or with the gulls for good.
pub fn bare(feed: &Feed, i: usize) -> bool {
    let live = RUNS.lock().ok().and_then(|runs| {
        let run = runs.as_ref()?.values().find(|r| r.who == i && !r.done)?;
        let r = &run.raid;
        Some(match r.piece {
            Piece::Plate => false,
            _ if !r.launch.whole => r.tipped,
            // Got back and being eaten, once they have sat down again.
            Piece::Hand => !run.released,
            _ => true,
        })
    });
    live.unwrap_or_else(|| {
        let now = feed.view.minute;
        feed.view.snatches.iter().any(|s| s.who == i && s.lost() && s.closed.is_some() && now < s.at + 45)
    })
}

const LOOSE: Vec3 = Vec3::new(0.4, -0.92, 0.04);

/// The arms of someone with a gull at their dinner.
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    if crate::tumble::busy(feed, i) {
        return None;
    }
    let person = &feed.data.people[i];
    if person.machine.is_some() || crate::figure::resident_kind(&feed.data, person) == crate::figure::FigureKind::Dragon {
        return None;
    }
    with(i, |run| {
        let m = run.raid.man;
        let t = m.t;
        let beat = run.clock;
        let mirror = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
        // (stoop, the working hand, the other hand)
        let (stoop, right, left) = match m.stance {
            // Flapping at it, across the table.
            Stance::Shooing => (0.12, Vec3::new(0.25 + 0.3 * (beat * 11.).sin(), 0.12 + 0.1 * (beat * 7.).sin(), 0.8), LOOSE),
            // Both arms round the bowl and the chin down over it.
            Stance::Covering => (0.5, Vec3::new(0.22, -0.3, 0.62), Vec3::new(0.22, -0.3, 0.62)),
            // Both hands up and the weight going back.
            Stance::Startled => {
                let u = ss(t / 0.18);
                (-0.22 * u, LOOSE.lerp(Vec3::new(0.7, 0.3, 0.3), u), LOOSE.lerp(Vec3::new(0.7, 0.3, 0.3), u))
            }
            Stance::Rising => (0.3 * (1. - t / 0.45), Vec3::new(0.35, 0.3, 0.6), LOOSE),
            // A hand out after it.
            Stance::Chasing => (0.14, Vec3::new(0.3, 0.42 + 0.08 * (beat * 9.).sin(), 0.72), LOOSE + Vec3::Z * 0.25 * (beat * 9.).sin()),
            // Up on the toes with one arm as high as it goes.
            Stance::Lunging => {
                let u = (t / 0.22).min(1.);
                (-0.16 * u, Vec3::new(0.18, 0.2 + 0.78 * u, 0.4), Vec3::new(0.5, -0.5, -0.3))
            }
            // A fist at the sky.
            Stance::Shaking => (-0.05, Vec3::new(0.42, 0.56 + 0.07 * (beat * 12.).sin(), 0.34), LOOSE),
            Stance::Stooping => {
                let u = (t / 0.35).min(1.) - ((t - 0.4) / 0.3).clamp(0., 1.);
                (0.95 * u, LOOSE.lerp(Vec3::new(0.2, -0.95, 0.5), u), LOOSE)
            }
            // Carrying it back, held well out.
            Stance::Back if run.raid.piece == Piece::Hand => (0., Vec3::new(0.3, -0.25, 0.6), LOOSE),
            _ => return None,
        };
        Some(labour::posed(stoop, 0., mirror(left), right))
    })
}

/// What the eater, and whoever spoke up or laughed, are doing with their
/// faces: the lines they would be saying.
pub(crate) fn cues(stage: &mut [Option<Cue>]) {
    let Ok(runs) = RUNS.lock() else { return };
    let Some(runs) = runs.as_ref() else { return };
    for run in runs.values().filter(|r| !r.done) {
        let m = run.raid.man;
        let mine = match m.stance {
            Stance::Shooing => Some((Tone::Cross, m.t)),
            Stance::Covering => Some((Tone::Refuse, m.t)),
            Stance::Startled | Stance::Down => Some((Tone::Worry, m.t)),
            Stance::Rising | Stance::Chasing | Stance::Lunging | Stance::Shaking => Some((Tone::Cross, m.t)),
            Stance::Stooping | Stance::Back => Some((Tone::Gripe, m.t)),
            Stance::Eating => None,
        };
        if let Some((tone, age)) = mine.filter(|_| !run.released)
            && let Some(slot) = stage.get_mut(run.who)
        {
            *slot = Some(Cue { part: Part::Speaking, tone, age, with: None });
        }
        for &(tick, h) in &run.raid.seen {
            let age = (run.raid.tick - tick) as f32 / HZ + run.after;
            let (k, tone, long) = match h {
                Happening::Warned(k) => (k, Tone::Point, 1.6),
                Happening::Laughed(k) => (k, Tone::Merry, 3.),
                _ => continue,
            };
            let Some(w) = run.raid.launch.witnesses.get(k) else { continue };
            if age < long
                && let Some(slot) = stage.get_mut(w.who)
            {
                *slot = Some(Cue { part: Part::Speaking, tone, age, with: Some(run.who) });
            }
        }
    }
}

fn first_name(feed: &Feed, who: usize) -> String {
    feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned()
}

/// The raid is worth watching from the bird coming down until it is over
/// at the table.
pub(crate) fn story_subject(frame: &Frame, event: &sim_core::Event, serial: u32) -> Option<usize> {
    frame.snatches.iter().any(|s| s.serial == serial && s.closed.is_none()).then_some(event.actor)
}

/// The line under the picture while one is being watched.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let runs = RUNS.lock().ok()?;
    let run = runs.as_ref()?.values().filter(|r| !r.done).find(|r| r.who == i)?;
    let who = first_name(feed, run.who);
    let r = &run.raid;
    let recent = |want: fn(&Happening) -> bool, within: f32| run.since(want).is_some_and(|t| t < within);
    let first = r.birds[0];
    Some(match (r.piece, r.end) {
        _ if recent(|h| matches!(h, Happening::Over), 4.) => format!("{who} is over the bench."),
        _ if recent(|h| matches!(h, Happening::Bonk), 3.) => format!("It has come down on {who}."),
        (_, Some(End::SawOff)) => "It has given the place up.".to_string(),
        (Piece::Plate, _) if recent(|h| matches!(h, Happening::Guarded), 2.5) => format!("{who} got both arms round it."),
        (Piece::Plate, _) if r.man.stance == Stance::Shooing => format!("{who} has seen it."),
        (Piece::Plate, _) if first.mode == Mode::Coming => format!("A gull has its eye on {who}'s dinner."),
        (Piece::Plate, _) if r.watched() => "It is looking at the sea.".to_string(),
        (Piece::Plate, _) if r.shoos > 0 => "It is coming back.".to_string(),
        (Piece::Plate, _) => format!("It is walking in on {who}."),
        (Piece::Bill(_), _) if r.man.stance == Stance::Lunging => format!("{who} jumps for it."),
        (Piece::Bill(_), _) if recent(|h| matches!(h, Happening::Robbed(_)), 2.5) => "Another gull has it now.".to_string(),
        (Piece::Bill(_), _) if r.man.stance == Stance::Chasing => format!("{who} is after a gull."),
        (Piece::Bill(_), _) => "It has it.".to_string(),
        (Piece::Falling, _) => "It has let go.".to_string(),
        (Piece::Lying, _) => "It is on the ground, and everybody wants it.".to_string(),
        (Piece::Hand, _) => format!("{who} has it back."),
        (Piece::Gone, Some(End::Tipped)) => format!("{who}'s bowl is on the ground."),
        (Piece::Gone, Some(End::Pecked)) => format!("{who} looks at what is left."),
        (Piece::Gone, _) => "That is the last of it.".to_string(),
    })
}

/// The raid under way nearest `aim`: whose dinner, where they are and
/// where the first bird is.
pub fn nearest(feed: &Feed, aim: Vec3) -> Option<(usize, Vec3, Vec3)> {
    let runs = RUNS.lock().ok()?;
    runs.as_ref()?.values().min_by(|a, b| a.origin.distance_squared(aim).total_cmp(&b.origin.distance_squared(aim))).map(|r| {
        let thing = match r.raid.piece {
            Piece::Plate | Piece::Gone | Piece::Hand => r.bird(feed, 0).0,
            _ => r.place(r.raid.at),
        };
        (r.who, if r.up { r.at } else { r.origin }, thing)
    })
}

/// A line for the rehearsal's log: where each run has got to.
pub fn report() -> String {
    let Ok(runs) = RUNS.lock() else { return String::new() };
    let Some(runs) = runs.as_ref() else { return "no raid is being played".into() };
    runs.values()
        .map(|r| {
            let f = &r.raid;
            format!(
                "raid {} at {:.1}s: bird {:?} at ({:.1}, {:.1}) up {:.1}, piece {:?}, eater {:?} at ({:.1}, {:.1}), end {:?}; seen {:?}",
                r.serial, r.clock, f.birds[0].mode, f.birds[0].at.x, f.birds[0].at.y, f.birds[0].h, f.piece, f.man.stance, f.man.at.x, f.man.at.y, f.end, f.seen
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// The piece a gull went off with, by the raid's serial.
#[derive(Component)]
pub struct Morsel(u32);
/// A bowl that went over, by the raid's serial.
#[derive(Component)]
pub struct Upset(u32);

/// Fly the birds of the raid in progress, and draw what they took.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn show(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    meshes: Option<Res<crate::scene::ResidentMeshes>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut puppets: Query<(&Puppet, &Wings, &mut Transform, &mut Visibility), Without<Gull>>,
    mut parts: Query<(&mut Transform, &mut Visibility), (Without<Gull>, Without<Puppet>, Without<crate::boat::Skiff>)>,
    mut morsels: Query<(Entity, &Morsel), (Without<Puppet>, Without<Gull>)>,
    upsets: Query<(Entity, &Upset)>,
    mut looks: Local<Option<[Handle<StandardMaterial>; 3]>>,
) {
    let Some(meshes) = meshes else { return };
    let mut flown: Vec<Option<Flown>> = vec![None; PUPPETS as usize];
    let mut pieces: HashMap<u32, (Vec3, Quat, bool)> = HashMap::new();
    let mut spilt: HashMap<u32, Vec3> = HashMap::new();
    let slow = feed.view.speed == u32::MAX || feed.view.speed <= 20;
    if slow && let Ok(mut runs) = RUNS.lock() {
        let dt = 1. / 60.;
        // One raid at a time has the birds: the one furthest along.
        let live = runs.iter_mut().flat_map(|runs| runs.values_mut()).filter(|r| !r.done).max_by(|a, b| a.clock.total_cmp(&b.clock));
        if let Some(run) = live {
            for k in 0..run.raid.birds.len().min(PUPPETS as usize) {
                let b = run.raid.birds[k];
                if !b.about {
                    continue;
                }
                let (at, h, standing) = run.bird(&feed, k);
                let way = run.way(V::new(b.yaw.cos(), b.yaw.sin()));
                let yaw = way.x.atan2(way.z);
                let (last, bank, fold) = &mut run.wings[k];
                let turned = ((yaw - *last + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI) / dt;
                *last = yaw;
                *bank += ((-turned * 0.25).clamp(-0.7, 0.7) * f32::from(!standing) - *bank) * 0.08;
                *fold += (f32::from(standing) - *fold) * 0.2;
                let laden = run.raid.piece == Piece::Bill(k);
                let beat = match b.mode {
                    _ if standing => 0.,
                    Mode::Hop | Mode::Dart | Mode::Coming => 1.,
                    _ if laden => 1.,
                    Mode::Chase => 0.8,
                    _ => 0.5,
                };
                // Head down over it on the ground; eyes elsewhere when watched.
                let pitch = match b.mode {
                    Mode::Ground => -0.1 + 0.45 * (run.clock * 7.).sin().max(0.),
                    _ if standing => -0.28,
                    Mode::Dart => 0.2,
                    _ if laden => -0.18,
                    _ => 0.,
                };
                flown[k] = Some(Flown { at: at + Vec3::Y * h, yaw, pitch, bank: *bank, fold: *fold, beat, clock: run.clock + k as f32 * 0.37, standing });
            }
            if let Some((at, turn)) = run.piece(&feed) {
                pieces.insert(run.serial, (at, turn, run.raid.launch.whole));
            }
            if run.raid.tipped {
                spilt.insert(run.serial, run.place(FOOD) + Vec3::Y * (run.perch(&feed, run.place(FOOD)).max(0.02)));
            }
        }
    }
    crate::wildlife::fly_puppets(|k| flown.get(k as usize).copied().flatten(), &mut puppets, &mut parts);
    for (entity, Morsel(serial)) in &mut morsels {
        match pieces.remove(serial) {
            Some((at, turn, _)) => {
                if let Ok((mut place, _)) = parts.get_mut(entity) {
                    place.translation = at;
                    place.rotation = turn;
                }
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for (entity, Upset(serial)) in &upsets {
        if spilt.remove(serial).is_none() {
            commands.entity(entity).despawn();
        }
    }
    let [crust, fish, stew] = looks.get_or_insert_with(|| {
        let mut mat = |rgb: u32| materials.add(StandardMaterial { base_color: crate::scene::color(rgb), perceptual_roughness: 0.9, ..default() });
        [mat(0xc9a25e), mat(0xe6d9c2), mat(0x7a5a3c)]
    });
    for (serial, (at, turn, whole)) in pieces {
        let (look, size) = if whole { (crust.clone(), Vec3::new(0.26, 0.07, 0.2)) } else { (fish.clone(), Vec3::new(0.09, 0.05, 0.07)) };
        commands.spawn((Morsel(serial), Mesh3d(meshes.cube.clone()), MeshMaterial3d(look), Transform { translation: at, rotation: turn, scale: size }));
    }
    for (serial, at) in spilt {
        let bowl: Handle<Scene> = server.load("models/tango/food/meal_bowl.glb#Scene0");
        commands.spawn((
            Upset(serial),
            Transform::from_translation(at),
            Visibility::Visible,
            children![
                (SceneRoot(bowl), Transform::from_xyz(0.16, 0.1, 0.).with_rotation(Quat::from_rotation_z(-1.75)).with_scale(Vec3::splat(1.3))),
                (Mesh3d(meshes.cube.clone()), MeshMaterial3d(stew.clone()), Transform::from_xyz(-0.12, 0.006, 0.02).with_scale(Vec3::new(0.46, 0.012, 0.34))),
            ],
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_is_the_eaters_left() {
        // Facing east with south on the right hand: the island's heading
        // 0 is +X, and +Z is to the right of that.
        let ahead = Vec3::X;
        let left = Vec3::new(ahead.z, 0., -ahead.x);
        assert_eq!(left, -Vec3::Z);
        assert!(ahead.cross(left).y > 0.);
    }
}
