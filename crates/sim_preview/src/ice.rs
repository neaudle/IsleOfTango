//! Ice, as it is seen: a slide on a lane with people on it, and ponds
//! with a skin on them.
//!
//! The island says where a slide is, how long and how worn, who is at it
//! and how each run at it comes out (`sim_core::ice`): the speed those
//! legs brought, what the ice gives back, how far that carried them and
//! whether they were on their feet at the end of it. This lays the strip
//! along the long side of the place it is in, lines up whoever is waiting
//! beside the top of it, and plays each go at the pace of people: a run
//! up, then the same speed slowing over the same ice by the same rule the
//! island used, so the body stops, or leaves its feet, at the metre the
//! island says. Someone who goes down is given to `tumble` with the speed
//! they still had, and slides on as a body does; someone still lying
//! there is in the way of the next.
//!
//! A passer-by who finds the slide with one foot is walked across it and
//! takes what the island says they took.
//!
//! Still water carries ice as thick as the island says, by height.
//!
//! Nothing here decides anything.
use crate::bridge::*;
use crate::labour::{self, Acted};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use sim_core::ice::{Go, How, Slide, Slip, Took};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// Metres of run before the ice, and the width of the strip.
const RUN_UP: f32 = 3.2;
const WIDE: f32 = 0.85;
const G: f32 = 9.81;
/// Where the queue stands beside the run, and how far apart.
const QUEUE_OFF: f32 = 1.1;
const QUEUE_GAP: f32 = 0.8;
/// The way back up, beside the strip.
const WAY_BACK: f32 = 1.7;
/// A go older than this many island minutes that never began is skipped.
const STALE: f64 = 2.5;

/// Where a slide lies: the near end of the ice, the way it runs, and the
/// side its queue stands on.
#[derive(Clone, Copy, Debug)]
pub struct Lie {
    pub top: Vec3,
    pub dir: Vec3,
    pub side: Vec3,
}

fn ground(feed: &Feed, p: Vec3) -> Vec3 {
    crate::roadbed::stand(feed, crate::ground_walker(feed, p))
}

fn flat(v: Vec3) -> Vec3 {
    v.with_y(0.)
}

fn heading(face: Vec3) -> Option<f64> {
    Some(f64::from(face.z.atan2(face.x)))
}

impl Lie {
    /// Along the long side of the place, a little in from its edge, and
    /// running whichever way the ground falls.
    pub fn of(feed: &Feed, room: usize) -> Self {
        let r = &feed.data.rooms[room];
        let turn = crate::scene::facing(&feed.data, room);
        let (long, short, axis, across) =
            if r.width >= r.depth { (r.width, r.depth, Vec3::X, Vec3::Z) } else { (r.depth, r.width, Vec3::Z, Vec3::X) };
        let (axis, across) = (turn * axis, turn * across);
        let centre = crate::scene::center(r) + across * (short as f32 * 0.5 - 2.6).clamp(0., 4.5);
        let half = (sim_core::ice::LONGEST_METRES * 0.5).min(long as f32 * 0.5 - 1.);
        let (a, b) = (ground(feed, centre - axis * half), ground(feed, centre + axis * half));
        let (top, dir) = if a.y >= b.y { (a, axis) } else { (b, -axis) };
        Lie { top, dir, side: Vec3::new(-dir.z, 0., dir.x) }
    }

    /// The point `along` metres down the ice and `off` metres to the side.
    fn at(&self, feed: &Feed, along: f32, off: f32) -> Vec3 {
        ground(feed, self.top + self.dir * along + self.side * off)
    }

    /// Where the `k`th in the queue stands.
    fn queue(&self, feed: &Feed, k: usize) -> Vec3 {
        self.at(feed, -(RUN_UP + 0.5 + QUEUE_GAP * k as f32), QUEUE_OFF)
    }
}

/// Whether this resident is at a slide to slide, and at which.
fn slider<'a>(feed: &'a Feed, i: usize) -> Option<&'a Slide> {
    let a = feed.view.poses.get(i)?;
    if feed.data.chores[a.chore?].kind != sim_core::ice::SLIDE_KIND {
        return None;
    }
    feed.view.slides.iter().find(|s| s.room == a.room)
}

/// Everyone at this slide, in the order they are drawn queuing.
fn sliders(feed: &Feed, room: usize) -> Vec<usize> {
    let d = &feed.data;
    feed.view
        .poses
        .iter()
        .enumerate()
        .filter(|(_, a)| a.room == room && a.chore.is_some_and(|k| d.chores[k].kind == sim_core::ice::SLIDE_KIND))
        .map(|(i, _)| i)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// Out of the queue to the start of the run.
    Ready,
    /// Running at it: seconds.
    RunUp(f32),
    /// On the ice: seconds.
    Glide(f32),
    /// Off their feet: seconds since.
    Down(f32),
    /// Stopped, standing: seconds.
    Stand(f32),
    /// Walking back up beside it.
    Back,
    Done,
}

#[derive(Clone, Debug)]
struct Run {
    go: Go,
    lie: Lie,
    /// The real second it may begin.
    begin: f64,
    seen: f64,
    stage: Stage,
    at: Vec3,
    face: Vec3,
    walking: bool,
    slot: usize,
    /// Pushes and trips still to be given.
    pushes: Vec<(usize, Vec3, Vec3)>,
    trips: Vec<(usize, Vec3)>,
}

/// A passer-by being walked across the strip.
#[derive(Clone, Debug)]
struct Crossing {
    slip: Slip,
    lie: Lie,
    seen: f64,
    clock: f32,
    from: Vec3,
    to: Vec3,
    at: Vec3,
    hit: bool,
    pushes: Vec<(usize, Vec3, Vec3)>,
    trips: Vec<(usize, Vec3)>,
}

#[derive(Default)]
struct Played {
    runs: HashMap<u32, Run>,
    crossings: HashMap<u32, Crossing>,
    /// Goes and slips that have been played, or passed over.
    over: HashSet<u32>,
    slipped: HashSet<u32>,
    /// When the last go at each slide began, and which it was.
    last: HashMap<u32, (f64, u64, f32)>,
}

static PLAYED: Mutex<Option<Played>> = Mutex::new(None);

impl Run {
    fn speed(&self, t: f32) -> f32 {
        (self.go.speed - self.go.mu * G * t).max(0.)
    }

    fn step(&mut self, feed: &Feed, now: f64, h: f32) {
        let (l, g) = (self.lie, &self.go);
        match self.stage {
            Stage::Ready => {
                let start = l.at(feed, -RUN_UP, 0.);
                let gap = flat(start - self.at);
                let far = gap.length();
                if far > 0.05 {
                    let way = gap / far;
                    self.at = ground(feed, self.at + way * (1.5 * h).min(far));
                    self.face = self.face.lerp(way, (8. * h).min(1.)).normalize_or(way);
                    self.walking = true;
                } else {
                    self.walking = false;
                    self.face = self.face.lerp(l.dir, (8. * h).min(1.)).normalize_or(l.dir);
                    if now >= self.begin {
                        self.stage = Stage::RunUp(0.);
                    }
                }
            }
            Stage::RunUp(t) => {
                let t = t + h;
                let gained = 0.5 * g.speed * g.speed / (2. * RUN_UP) * t * t;
                self.face = l.dir;
                self.walking = true;
                if gained >= RUN_UP {
                    self.at = l.at(feed, 0., 0.);
                    self.stage = Stage::Glide(0.);
                } else {
                    self.at = l.at(feed, gained - RUN_UP, 0.);
                    self.stage = Stage::RunUp(t);
                }
            }
            Stage::Glide(t) => {
                let t = t + h;
                let along = (g.speed * t - 0.5 * g.mu * G * t * t).min(g.reached);
                self.walking = false;
                self.at = l.at(feed, along, 0.);
                // Coming round backwards over the middle of it.
                self.face = match g.how {
                    How::Spun => {
                        let a = std::f32::consts::PI * crate::style::fade(0.3, 0.75, along / g.reached.max(0.1));
                        l.dir * a.cos() + l.side * a.sin()
                    }
                    _ => l.dir,
                };
                let stopped = along >= g.reached - 0.01 || self.speed(t) <= 0.05;
                if !stopped {
                    self.stage = Stage::Glide(t);
                } else if g.how.stood() {
                    self.stage = Stage::Stand(0.);
                } else {
                    self.fall(feed, self.speed(t));
                    self.stage = Stage::Down(0.);
                }
            }
            Stage::Down(t) => {
                // `tumble` has them: it slides them, lies them down, gets
                // them up and walks them to where they are next wanted,
                // which is the back of the queue.
                self.walking = false;
                self.at = l.queue(feed, self.slot);
                self.face = l.dir;
                self.stage = if t > 1.2 && !crate::tumble::busy(feed, g.who) { Stage::Done } else { Stage::Down(t + h) };
            }
            Stage::Stand(t) => {
                self.walking = false;
                self.stage = if t >= 0.8 { Stage::Back } else { Stage::Stand(t + h) };
            }
            Stage::Back => {
                // Off the ice to the side, then up beside it.
                let home = l.queue(feed, self.slot);
                let along = flat(self.at - l.top).dot(l.dir);
                let off = flat(self.at - l.top).dot(l.side);
                let to = if off < WAY_BACK - 0.2 && along > -RUN_UP { l.at(feed, along - 0.6, WAY_BACK) } else { home };
                let gap = flat(to - self.at);
                let far = gap.length();
                if far < 0.12 && to == home {
                    self.walking = false;
                    self.face = l.dir;
                    self.stage = Stage::Done;
                } else {
                    let way = gap.normalize_or(-l.dir);
                    self.face = way;
                    self.walking = true;
                    self.at = ground(feed, self.at + way * (1.7 * h).min(far.max(0.01)));
                }
            }
            Stage::Done => {}
        }
        self.seen = now;
    }

    /// Off their feet with the speed they still had.
    fn fall(&mut self, feed: &Feed, speed: f32) {
        let (l, g) = (self.lie, &self.go);
        match g.how {
            // The snow stops the feet and not the rest.
            How::Drift => self.trips.push((g.who, -l.dir * 0.3)),
            // The feet go on ahead.
            _ => self.trips.push((g.who, l.dir * 0.35)),
        }
        let mut dv = l.dir * speed.max(1.6);
        for _ in 0..14 {
            if crate::tumble::would_fall(feed, g.who, dv) {
                break;
            }
            dv *= 1.2;
        }
        self.pushes.push((g.who, dv, self.at - l.dir));
        if let Some(them) = g.into {
            self.pushes.push((them, l.dir * speed.clamp(0.8, 2.2) * 0.6, self.at));
        }
    }
}

impl Crossing {
    fn step(&mut self, feed: &Feed, now: f64, h: f32) {
        self.clock += h;
        let gap = flat(self.to - self.from);
        let far = gap.length().max(0.1);
        let gone = (self.clock * 1.3).min(far + 0.4);
        self.at = ground(feed, self.from + gap / far * gone);
        if !self.hit && gone >= far {
            self.hit = true;
            let (who, way) = (self.slip.who, self.lie.dir);
            let floored = self.slip.took == Took::Floored;
            if floored {
                self.trips.push((who, way * 0.4));
            }
            let mut dv = way
                * match self.slip.took {
                    Took::Floored => 1.8,
                    Took::Scrambled => 1.1,
                    Took::Skated => 0.4,
                };
            for _ in 0..14 {
                if crate::tumble::would_fall(feed, who, dv) == floored {
                    break;
                }
                dv *= if floored { 1.2 } else { 0.82 };
            }
            self.pushes.push((who, dv, self.at - way));
        }
        self.seen = now;
    }

    fn done(&self) -> bool {
        self.hit && self.clock > 3.5
    }
}

fn play(feed: &Feed) {
    let speed = feed.view.speed;
    let now = crate::tempo::seconds();
    let clock = feed.view.visual_time();
    let (mut pushes, mut trips) = (vec![], vec![]);
    {
        let Ok(mut played) = PLAYED.lock() else { return };
        let p = played.get_or_insert_with(Played::default);
        if feed.view.slides.is_empty() && p.runs.is_empty() && p.crossings.is_empty() {
            return;
        }
        if speed != u32::MAX && speed > 20 {
            p.runs.clear();
            p.crossings.clear();
            return;
        }
        let goes = &feed.view.slide_goes;
        p.over.retain(|serial| goes.iter().any(|g| g.serial == *serial));
        p.runs.retain(|serial, r| goes.iter().any(|g| g.serial == *serial) || r.stage != Stage::Ready);
        let running = speed != 0 && speed != u32::MAX && now > 0.;
        for g in goes {
            if p.over.contains(&g.serial) || p.runs.contains_key(&g.serial) {
                continue;
            }
            let age = clock - (g.at as f64 + f64::from(g.second) / 60.);
            if age < 0. || !running {
                continue;
            }
            let Some(s) = feed.view.slides.iter().find(|s| s.serial == g.slide) else { continue };
            // Too long ago, or the one before is still on their way down
            // and three more are waiting: let it go.
            let waiting = p.runs.values().filter(|r| r.go.slide == g.slide && r.stage == Stage::Ready).count();
            if age > STALE || waiting >= 3 || p.runs.values().any(|r| r.go.who == g.who) || g.who >= feed.view.poses.len() {
                p.over.insert(g.serial);
                continue;
            }
            let lie = Lie::of(feed, s.room);
            // As far behind the one in front as the island had them.
            let begin = match p.last.get(&g.slide) {
                Some(&(began, minute, second)) if minute == g.at => began + f64::from((g.second - second).clamp(2.5, 16.)),
                Some(&(began, ..)) => (began + 3.).max(now),
                None => now,
            }
            .max(now);
            p.last.insert(g.slide, (begin, g.at, g.second));
            let slot = sliders(feed, s.room).iter().position(|&j| j == g.who).unwrap_or(0);
            let at = lie.queue(feed, slot);
            p.runs.insert(
                g.serial,
                Run { go: g.clone(), lie, begin, seen: now, stage: Stage::Ready, at, face: lie.dir, walking: false, slot, pushes: vec![], trips: vec![] },
            );
        }
        for s in &feed.view.slide_slips {
            if p.slipped.contains(&s.serial) || p.crossings.contains_key(&s.serial) || !running {
                continue;
            }
            let age = clock - s.at as f64;
            let Some(slide) = feed.view.slides.iter().find(|x| x.serial == s.slide) else { continue };
            if !(0. ..=1.5).contains(&age) || s.who >= feed.view.poses.len() {
                if age > 1.5 {
                    p.slipped.insert(s.serial);
                }
                continue;
            }
            let lie = Lie::of(feed, slide.room);
            let along = (slide.length * 0.5).min(3.5);
            let (from, to) = (lie.at(feed, along, -2.6), lie.at(feed, along, 0.));
            p.crossings.insert(
                s.serial,
                Crossing { slip: s.clone(), lie, seen: now, clock: 0., from, to, at: from, hit: false, pushes: vec![], trips: vec![] },
            );
        }
        p.slipped.retain(|serial| feed.view.slide_slips.iter().any(|s| s.serial == *serial));
        if running {
            for run in p.runs.values_mut() {
                let dt = ((now - run.seen) as f32).clamp(0., 0.1);
                let n = (dt * 120.).ceil().max(1.) as usize;
                for _ in 0..n {
                    run.step(feed, now, dt / n as f32);
                }
                pushes.append(&mut run.pushes);
                trips.append(&mut run.trips);
            }
            for c in p.crossings.values_mut() {
                let dt = ((now - c.seen) as f32).clamp(0., 0.1);
                c.step(feed, now, dt);
                pushes.append(&mut c.pushes);
                trips.append(&mut c.trips);
            }
        }
        let over: Vec<u32> = p.runs.iter().filter(|(_, r)| r.stage == Stage::Done).map(|(&serial, _)| serial).collect();
        for serial in over {
            p.runs.remove(&serial);
            p.over.insert(serial);
        }
        let crossed: Vec<u32> = p.crossings.iter().filter(|(_, c)| c.done()).map(|(&serial, _)| serial).collect();
        for serial in crossed {
            p.crossings.remove(&serial);
            p.slipped.insert(serial);
        }
    }
    // Nothing that asks where anybody is drawn may be called with the
    // runs held, since the answer is in them.
    for (who, dv, from) in pushes {
        crate::tumble::push(feed, who, dv, from);
    }
    for (who, by) in trips {
        crate::tumble::trip(feed, who, by);
    }
}

/// Play every go and every slip the island has under way. Runs before
/// anything asks where anybody is.
pub fn run(feed: Res<Feed>) {
    play(&feed);
}

/// Where someone at a slide is, the way they face (the island's
/// convention) and whether they are walking; `base_pose` asks.
pub fn pose(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    if feed.view.slides.is_empty() {
        return None;
    }
    if let Ok(played) = PLAYED.lock()
        && let Some(p) = played.as_ref()
    {
        if let Some(r) = p.runs.values().find(|r| r.go.who == i && r.stage != Stage::Done) {
            return Some((r.at, heading(r.face), r.walking));
        }
        if let Some(c) = p.crossings.values().find(|c| c.slip.who == i && !c.hit) {
            return Some((c.at, heading(c.lie.side), true));
        }
    }
    let s = slider(feed, i)?;
    let lie = Lie::of(feed, s.room);
    let all = sliders(feed, s.room);
    let k = all.iter().position(|&j| j == i).unwrap_or(0);
    let t = crate::tempo::seconds() as f32;
    if !s.open() {
        // Stamping it flat: up and down the first of it, short steps.
        let along = 0.4 + ((t * 0.35 + k as f32 * 1.3) % 2.).min(2. - (t * 0.35 + k as f32 * 1.3) % 2.) * 3.2;
        return Some((lie.at(feed, along, 0.15 * (k as f32 - 1.)), heading(lie.dir), true));
    }
    if s.ashed() {
        // Along it, each with a stretch to scrape.
        let along = 1. + (k as f32 * 1.9) % (s.length - 1.5).max(1.);
        let off = if k % 2 == 0 { -0.75 } else { 0.75 };
        return Some((lie.at(feed, along, off), heading(-lie.side * off.signum()), false));
    }
    Some((lie.queue(feed, k), heading(lie.dir), false))
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// What the back and arms of someone at a slide are doing: out for
/// balance on the ice, going like a windmill, or down to the ash.
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    if feed.view.slides.is_empty() {
        return None;
    }
    let person = &feed.data.people[i];
    if person.machine.is_some() || crate::figure::resident_kind(&feed.data, person) == crate::figure::FigureKind::Dragon {
        return None;
    }
    let rest = |side: f32| Vec3::new(0.4 * side, -0.92, 0.04);
    let now = crate::tempo::seconds() as f32;
    let stage = PLAYED.lock().ok().and_then(|played| {
        played.as_ref().and_then(|p| p.runs.values().find(|r| r.go.who == i).map(|r| (r.stage, r.go.how, r.go.reached, r.go.speed, r.go.mu)))
    });
    match stage {
        Some((Stage::Glide(t), how, ..)) => {
            // Arms come out as the feet stop running; knees bent, weight low.
            let out = ss(0., 0.35, t);
            let flail = match how {
                How::Wobble | How::Sprawl | How::Sat => (now * 11.).sin() * 0.45 * ss(0.4, 1.2, t),
                How::Spun => (now * 5.).sin() * 0.2,
                _ => (now * 2.3).sin() * 0.05,
            };
            let hand = |side: f32| rest(side).lerp(Vec3::new(0.82 * side, -0.32 + flail * side, 0.12), out);
            Some(labour::posed(0.22 * out, 0., hand(-1.), hand(1.)))
        }
        // Both arms up at the end of a good one.
        Some((Stage::Stand(t), how, reached, ..)) if how == How::Clean && reached >= 8. => {
            let up = ss(0., 0.3, t);
            let hand = |side: f32| rest(side).lerp(Vec3::new(0.35 * side, 0.45, 0.1), up);
            Some(labour::posed(-0.08 * up, 0., hand(-1.), hand(1.)))
        }
        Some(_) => None,
        None => {
            let s = slider(feed, i)?;
            if !s.ashed() {
                return None;
            }
            // Bent to it with something flat in one paw.
            let scrape = (now * 3.4 + i as f32).sin() * 0.14;
            Some(labour::posed(0.85, 0., rest(-1.), Vec3::new(0.2, -1.5, 0.45 + scrape)))
        }
    }
}

/// What is going on at the slide this resident is at, for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let first = |who: usize| feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
    let played = PLAYED.lock().ok()?;
    let p = played.as_ref()?;
    if let Some(c) = p.crossings.values().find(|c| c.slip.who == i) {
        return Some(format!("{} has not seen the slide.", first(c.slip.who)));
    }
    let r = p.runs.values().find(|r| r.go.who == i || r.go.into == Some(i))?;
    let who = first(r.go.who);
    Some(match (r.stage, r.go.how) {
        (Stage::Ready, _) => format!("{who} is next."),
        (Stage::RunUp(_), _) => format!("{who} takes a run at it."),
        (Stage::Glide(_), _) => format!("{who} is on the ice."),
        (Stage::Down(_), How::Skittled) => format!("{who} found {} still on it.", r.go.into.map(first).unwrap_or_default()),
        (Stage::Down(_), How::Drift) => format!("{who} ran out of slide."),
        (Stage::Down(_), _) => format!("{who} is down."),
        (_, _) => format!("{who} got {:.0} metres.", r.go.reached),
    })
}

#[derive(Resource)]
struct Kit {
    cube: Handle<Mesh>,
    ball: Handle<Mesh>,
    snow: Handle<StandardMaterial>,
}

/// One slide as it is drawn: what for, and the stuff of its surface.
struct Laid {
    root: Entity,
    key: (i32, bool, bool),
    surface: Handle<StandardMaterial>,
}

#[derive(Component)]
struct Sheet(usize);

pub struct IcePlugin;
impl Plugin for IcePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, kit).add_systems(Update, (strips, freeze));
    }
}

fn kit(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(Kit {
        cube: meshes.add(Cuboid::default()),
        ball: meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap()),
        snow: materials.add(StandardMaterial {
            base_color: crate::style::color(0xdfe7ec),
            perceptual_roughness: 0.9,
            reflectance: 0.3,
            ..default()
        }),
    });
}

/// How the strip's surface looks for how it has been used: trodden snow,
/// then darker and shinier with every go; grey and dead under ash.
fn surface(s: &Slide) -> (Color, f32, f32) {
    if s.ashed() {
        (crate::style::color(0x6f6a63), 0.97, 0.15)
    } else if !s.open() {
        (crate::style::color(0xc9d3d9), 0.85, 0.3)
    } else {
        let p = s.polish.clamp(0., 1.);
        let pale = crate::style::color(0xb7c7d1).to_linear();
        let deep = crate::style::color(0x6f8c9d).to_linear();
        (Color::LinearRgba(pale.mix(&deep, p)), 0.5 - 0.38 * p, 0.45 + 0.4 * p)
    }
}

/// Lay each slide the island has, and take up the ones the thaw has had.
fn strips(
    mut commands: Commands,
    feed: Res<Feed>,
    kit: Res<Kit>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut laid: Local<HashMap<u32, Laid>>,
) {
    let slides = &feed.view.slides;
    let gone: Vec<u32> = laid.keys().copied().filter(|serial| !slides.iter().any(|s| s.serial == *serial)).collect();
    for serial in gone {
        if let Some(l) = laid.remove(&serial) {
            commands.entity(l.root).despawn();
        }
    }
    for s in slides {
        let key = ((s.length * 2.).round() as i32, s.open(), s.ashed());
        let (colour, rough, shine) = surface(s);
        if let Some(l) = laid.get(&s.serial) {
            if l.key == key {
                if let Some(m) = materials.get_mut(&l.surface)
                    && (m.perceptual_roughness - rough).abs() > 0.004
                {
                    m.base_color = colour;
                    m.perceptual_roughness = rough;
                    m.reflectance = shine;
                }
                continue;
            }
            commands.entity(l.root).despawn();
        }
        let lie = Lie::of(&feed, s.room);
        let material = materials.add(StandardMaterial {
            base_color: colour,
            perceptual_roughness: rough,
            reflectance: shine,
            depth_bias: 40.,
            ..default()
        });
        let root = commands.spawn((Transform::default(), Visibility::Inherited)).id();
        let pieces = s.length.ceil() as usize;
        let each = s.length / pieces as f32;
        for k in 0..pieces {
            let (a, b) = (lie.at(&feed, k as f32 * each, 0.), lie.at(&feed, (k + 1) as f32 * each, 0.));
            let along = b - a;
            let turn = Quat::from_rotation_arc(Vec3::Z, along.normalize_or(lie.dir));
            let mid = (a + b) * 0.5 + Vec3::Y * 0.035;
            commands.entity(root).with_children(|c| {
                c.spawn((
                    Mesh3d(kit.cube.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(mid).with_rotation(turn).with_scale(Vec3::new(WIDE, 0.03, along.length() + 0.04)),
                    NotShadowCaster,
                ));
                // The snow scuffed up along both edges, never quite even.
                for side in [-1., 1.] {
                    let wander = 0.05 * ((k as f32 * 2.7 + side).sin());
                    let high = 0.07 + 0.03 * ((k as f32 * 1.9 + side * 2.).cos());
                    c.spawn((
                        Mesh3d(kit.cube.clone()),
                        MeshMaterial3d(kit.snow.clone()),
                        Transform::from_translation(mid + lie.side * side * (WIDE * 0.5 + 0.1 + wander) + Vec3::Y * high * 0.4)
                            .with_rotation(turn)
                            .with_scale(Vec3::new(0.2, high, along.length() + 0.06)),
                        NotShadowCaster,
                    ));
                }
            });
        }
        // What stops whoever runs out of ice: the bank they have made.
        let end = lie.at(&feed, s.length + 0.9, 0.);
        commands.entity(root).with_children(|c| {
            c.spawn((
                Mesh3d(kit.ball.clone()),
                MeshMaterial3d(kit.snow.clone()),
                Transform::from_translation(end + Vec3::Y * 0.05).with_scale(Vec3::new(1.7, 0.55, 1.3)),
            ));
        });
        laid.insert(s.serial, Laid { root, key, surface: material });
    }
}

/// The heights the island gives ice for, metres.
const BANDS: [f64; 4] = [0., 100., 250., 500.];

/// A sheet over every pool, in four lots by height, shown only when the
/// island says there is ice at that height.
pub fn ponds(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
    drawn: Res<crate::terrain::HillsideGround>,
) {
    let g = &feed.ground;
    let mut lots: [(Vec<[f32; 3]>, Vec<u32>); 4] = Default::default();
    for pool in feed.view.drainage.pools() {
        let (pos, idx) = crate::streams::pond_sheet(pool, &|x, z| {
            if g.kernel.gap(x, z) < 45. {
                return pool.level;
            }
            drawn.height(x, z).max(sim_core::geography::relief(feed.seed, x, z))
        });
        let band = (0..4).min_by(|&a, &b| (BANDS[a] - pool.level).abs().total_cmp(&(BANDS[b] - pool.level).abs())).unwrap_or(0);
        let (all, tris) = &mut lots[band];
        let base = all.len() as u32;
        // Just over the water it lies on.
        all.extend(pos.into_iter().map(|[x, y, z]| [x, y + 0.05, z]));
        tris.extend(idx.into_iter().map(|i| i + base));
    }
    for (band, (pos, idx)) in lots.into_iter().enumerate() {
        if pos.is_empty() {
            continue;
        }
        let normals = vec![[0., 1., 0.]; pos.len()];
        let uv: Vec<[f32; 2]> = pos.iter().map(|p| [p[0] / 40., p[2] / 40.]).collect();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(idx));
        commands.spawn((
            Sheet(band),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::NONE,
                perceptual_roughness: 0.3,
                reflectance: 0.5,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

/// What ice of this thickness looks like on dark water: nothing; a clear
/// skin the water shows through; grey; then white and solid.
pub fn sheet_look(mm: f32) -> Option<(LinearRgba, f32)> {
    if mm < 1. {
        return None;
    }
    let thick = crate::style::fade(4., 60., mm);
    let black = crate::style::color(0x8fa6b3).to_linear();
    let white = crate::style::color(0xdbe6ea).to_linear();
    let alpha = 0.35 + 0.6 * crate::style::fade(1., 30., mm);
    Some((black.mix(&white, thick).with_alpha(alpha), 0.18 + 0.5 * thick))
}

fn freeze(
    feed: Res<Feed>,
    mut sheets: Query<(&Sheet, &MeshMaterial3d<StandardMaterial>, &mut Visibility)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shown: Local<[f32; 4]>,
) {
    for (sheet, material, mut visible) in &mut sheets {
        let mm = feed.view.ice_mm[sheet.0];
        let look = sheet_look(mm);
        let want = if look.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *visible != want {
            *visible = want;
        }
        if let Some((colour, rough)) = look
            && (shown[sheet.0] - mm).abs() > 0.25
            && let Some(m) = materials.get_mut(&material.0)
        {
            m.base_color = Color::LinearRgba(colour);
            m.perceptual_roughness = rough;
            shown[sheet.0] = mm;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thin_ice_shows_the_water_and_thick_ice_is_white() {
        assert!(sheet_look(0.4).is_none());
        let (skin, _) = sheet_look(3.).unwrap();
        let (solid, rough) = sheet_look(80.).unwrap();
        assert!(skin.alpha < 0.5 && solid.alpha > 0.9);
        assert!(solid.red > skin.red && rough > 0.5);
    }

    /// The picture's glide is the island's: started at the island's speed
    /// on the island's ice, the body is at the island's metre when it
    /// stops, and no sooner.
    #[test]
    fn a_glide_ends_where_the_island_says() {
        let (speed, mu) = (3.6, sim_core::ice::friction(0.5, false, 0.));
        let far = sim_core::ice::glide(speed, mu);
        let t = sim_core::ice::seconds_to(speed, mu, far);
        let along = |t: f32| speed * t - 0.5 * mu * G * t * t;
        assert!((along(t) - far).abs() < 0.02, "{} against {far}", along(t));
        assert!(along(t * 0.5) < far * 0.8);
        // Cut short at six metres, there is speed left to fall with.
        let t6 = sim_core::ice::seconds_to(speed, mu, 6.);
        assert!((along(t6) - 6.).abs() < 0.02);
        assert!((speed - mu * G * t6 - sim_core::ice::speed_after(speed, mu, 6.)).abs() < 0.01);
    }
}
