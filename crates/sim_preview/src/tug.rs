//! Tug of war on the green by Market walk, as it is seen.
//!
//! The island pulls the rope (`sim_core::tug::pull`) a minute at a time.
//! Between minutes the picture steps a copy of the same state, so every
//! lean, step and slip drawn is one the island will say happened. Whoever
//! the rope puts on the ground goes down as anyone pushed over does.
use crate::Feed;
use bevy::prelude::*;
use sim_core::{
    Act, Id,
    field_game::play::P2,
    tug::{
        ENDS, TugOfWar, TugPhase, VENUE,
        pull::{self, Happening, How, MINUTE, MOST, Pull, Stage},
    },
};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::{LazyLock, Mutex};

/// How far up a grown puller the rope is held.
const HAND: f32 = 0.98;
const ROPE: f32 = 0.07;
/// The rope lying in the grass.
const LAID: f32 = 0.05;
/// Rope past the last pair of hands.
const TAIL: f32 = 1.3;
const SEGMENTS: usize = 2 * (MOST / 2 + 1);

/// Where the rope is laid: the middle of it, and the way its Sea end to
/// Hill end axis runs, as an angle from +x towards +z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub at: Vec3,
    pub turn: f32,
}

impl Site {
    fn along(&self) -> Vec2 {
        Vec2::from_angle(self.turn)
    }

    /// A place on the green from a place by the rope.
    fn flat(&self, p: P2) -> Vec2 {
        let a = self.along();
        self.at.xz() + a * p.x + a.perp() * p.z
    }

    fn on_turf(&self, feed: &Feed, p: P2) -> Vec3 {
        let q = self.flat(p);
        Vec3::new(q.x, crate::roadbed::ground(feed, f64::from(q.x), f64::from(q.y)), q.y)
    }

    fn way(&self, v: P2) -> Vec3 {
        let a = self.along();
        let q = a * v.x + a.perp() * v.z;
        Vec3::new(q.x, 0., q.y)
    }
}

static SITES: LazyLock<Mutex<HashMap<(u64, usize), Option<Site>>>> = LazyLock::new(Default::default);

/// The green: the nearest stretch of open, level, dry grass to Market walk
/// that is off the road and clear of buildings, long enough for a rope with
/// four on each end and room at the side to walk up to it.
pub fn site(feed: &Feed) -> Option<Site> {
    let d = &feed.data;
    let key = (feed.seed, d.rooms.len());
    if let Some(site) = SITES.lock().unwrap().get(&key) {
        return *site;
    }
    let found = d.rooms.iter().position(|r| r.key == VENUE).and_then(|room| {
        let r = &d.rooms[room];
        let anchor = Vec2::new(r.x as f32, r.y as f32);
        let near = |o: &&sim_core::Room| anchor.distance(Vec2::new(o.x as f32, o.y as f32)) < 140.;
        // Buildings, always; other people's corners of the place, if there
        // is anywhere that leaves.
        let walls: Vec<(Vec2, f32)> = d
            .rooms
            .iter()
            .filter(|o| !o.outdoor)
            .filter(near)
            .map(|o| (Vec2::new(o.x as f32, o.y as f32), o.width.max(o.depth) as f32 / 2. + 2.5))
            .collect();
        let corners: Vec<(Vec2, f32)> = d
            .rooms
            .iter()
            .enumerate()
            .filter(|&(j, o)| j != room && o.outdoor)
            .map(|(_, o)| o)
            .filter(near)
            .map(|o| (Vec2::new(o.x as f32, o.y as f32), (o.width.max(o.depth) as f32 / 2.).min(4.) + 1.5))
            .chain((0..3).map(|slot| (crate::nook::site(feed, room, slot).at.xz(), 6.)))
            .chain([(crate::camp::site(feed, room).fire.xz(), 7.)])
            .collect();
        let bed = feed.roads.get();
        let ground = |q: Vec2| crate::roadbed::ground(feed, f64::from(q.x), f64::from(q.y));
        let mut best: Option<(f32, Site)> = None;
        for pass in 0..2 {
            if best.is_some() {
                break;
            }
            for ring in 0..if pass == 1 { 18 } else { 8 } {
                let radius = 10. + 3. * ring as f32;
                for k in 0..24 {
                    let p = anchor + Vec2::from_angle(k as f32 / 24. * TAU) * radius;
                    for turn in 0..8 {
                        let site = Site { at: Vec3::new(p.x, 0., p.y), turn: turn as f32 / 8. * TAU };
                        let (mut lo, mut hi, mut clear, mut room) = (f32::MAX, f32::MIN, true, 12f32);
                        let mut shared = false;
                        // The rope and where it may be dragged, and the side
                        // they walk up from.
                        'ground: for ix in -6..=6 {
                            for iz in -1..=2 {
                                let (x, z) = (ix as f32 * 1.5, iz as f32 * 1.6);
                                let q = site.flat(P2::new(x, z));
                                let h = ground(q);
                                lo = lo.min(h);
                                hi = hi.max(h);
                                if bed.is_some_and(|bed| bed.hit(f64::from(q.x), f64::from(q.y)).is_some())
                                    || walls.iter().any(|(at, r)| at.distance(q) < *r)
                                {
                                    clear = false;
                                    break 'ground;
                                }
                                for (at, r) in &walls {
                                    room = room.min(at.distance(q) - r);
                                }
                                shared |= corners.iter().any(|(at, r)| at.distance(q) < *r);
                            }
                        }
                        if !clear || lo < crate::water::LEVEL + 1.2 {
                            continue;
                        }
                        // Walked up to from the path side.
                        let toward = site.along().perp().dot((anchor - p).normalize_or_zero());
                        // Out in the open rather than under somebody's window.
                        let score = (hi - lo) * 5. + radius * 0.1 - toward * 0.6 - room * 0.5
                            + if shared { 2.5 } else { 0. };
                        if best.is_none_or(|(b, _)| score < b) {
                            best = Some((score, site));
                        }
                    }
                }
            }
        }
        best.map(|(_, mut site)| {
            site.at.y = ground(site.at.xz());
            site
        })
    });
    SITES.lock().unwrap().insert(key, found);
    found
}

/// The rope stepped on from the island's last minute to the moment on screen.
struct Stepped {
    base: Pull,
    before: Pull,
    now: Pull,
}

static STEPPED: Mutex<Option<Stepped>> = Mutex::new(None);
/// Falls the picture has reached and not yet shown: slot and which way.
static FALLS: Mutex<Vec<(usize, P2)>> = Mutex::new(Vec::new());

/// The rope one tick either side of the moment on screen, and how far between.
fn seen<R>(feed: &Feed, game: &TugOfWar, f: impl FnOnce(&Pull, &Pull, f32) -> R) -> R {
    let ahead = f64::from(crate::field_game::ahead_ticks());
    let ticks = ((feed.view.visual_time() - game.opened as f64) * f64::from(MINUTE) + ahead)
        .clamp(f64::from(game.pull.tick), f64::from(game.pull.tick + MINUTE));
    let whole = ticks.floor();
    let (target, blend) = (whole as u32, (ticks - whole) as f32);
    let mut cache = STEPPED.lock().unwrap_or_else(|e| e.into_inner());
    let stale = cache.as_ref().is_none_or(|c| c.base != game.pull || c.before.tick > target);
    if stale {
        *cache = Some(Stepped { base: game.pull, before: game.pull, now: game.pull });
    }
    let c = cache.as_mut().unwrap();
    while c.now.tick <= target {
        c.before = c.now;
        c.now.step();
        let tick = c.now.tick;
        let fresh = c.now.men.iter().enumerate().filter(|(_, m)| m.on && m.fell.0 == tick);
        if let Ok(mut falls) = FALLS.lock() {
            falls.extend(fresh.map(|(slot, m)| (slot, m.fell.1)));
        }
    }
    f(&c.before, &c.now, blend)
}

pub fn puller(frame: &crate::bridge::Frame, who: Id) -> Option<(TugOfWar, usize)> {
    let game = frame.tug.as_ref()?;
    let slot = game.slot(who)?;
    let pose = &frame.poses[who];
    (pose.act == Act::Personal && pose.room == game.room && pose.start == game.started[slot]).then_some((*game, slot))
}

fn done(stage: Stage) -> bool {
    matches!(stage, Stage::Done { .. })
}

pub fn pose(feed: &Feed, who: Id) -> Option<(Vec3, f64, bool)> {
    let (game, slot) = puller(&feed.view, who)?;
    let site = site(feed)?;
    let (root, face, moving) = seen(feed, &game, |before, now, blend| {
        let (a, b) = (&before.men[slot], &now.men[slot]);
        // On the rope they face the rag whatever their feet are doing.
        let toward = |m: &pull::Man, stage: Stage| {
            if m.grip || done(stage) || !m.strolling { m.ahead().angle() } else { m.face }
        };
        let (from, to) = (toward(a, before.stage), toward(b, now.stage));
        let turn = to - from;
        let face = from + turn.sin().atan2(turn.cos()) * blend;
        (a.root().lerp(b.root(), blend), face, b.strolling || b.stepping())
    });
    Some((site.on_turf(feed, root), f64::from(face + site.turn), moving))
}

/// How far someone on the rope is leaning (negative is back, as for every
/// other pitch in the game) and how far their hips have dropped.
pub fn lean(feed: &Feed, who: Id) -> Option<(f32, f32)> {
    let (game, slot) = puller(&feed.view, who)?;
    seen(feed, &game, |before, now, blend| {
        let (a, b) = (&before.men[slot], &now.men[slot]);
        if b.strolling && !b.grip {
            return None;
        }
        let over = |m: &pull::Man| m.off().dot(m.ahead());
        let off = over(a) + (over(b) - over(a)) * blend;
        let pitch = off.atan2(b.build.height.max(0.4)).clamp(-0.75, 0.6);
        // Sat back into it: the further over, the lower.
        Some((pitch, -0.16 * (-pitch).clamp(0., 0.6)))
    })
}

pub fn arms(feed: &Feed, who: Id, side: f32) -> Option<f32> {
    let (game, slot) = puller(&feed.view, who)?;
    seen(feed, &game, |_, now, _| {
        let m = &now.men[slot];
        let t = now.tick as f32;
        if m.grip {
            // Both hands on the rope in front of them, hauled in on the heave.
            let over = m.off().dot(m.ahead()).atan2(m.build.height.max(0.4));
            let heave = (1. - (now.tick.saturating_sub(m.heaved)) as f32 / 10.).clamp(0., 1.);
            let heave = if m.heaved == 0 { 0. } else { heave };
            return Some(-1.12 - 0.7 * over - 0.25 * heave + 0.04 * side);
        }
        match now.stage {
            // The rope went through their hands: they look at them.
            _ if m.slipped > 0 && now.tick < m.slipped + 24 => Some(-0.9),
            Stage::Done { since, winner } if now.tick - since > 40 && m.fell.0 < since => match winner {
                Some(w) if w == m.side => Some(-2.3 + 0.3 * (t * 0.5 + slot as f32).sin()),
                // Hands on knees.
                Some(_) => Some(-0.45),
                None => None,
            },
            _ if game.phase == TugPhase::Finished
                && now.score[m.side as usize] > now.score[1 - m.side as usize]
                && now.tick % 120 < 70 =>
            {
                Some(-2.3 + 0.3 * (t * 0.5 + slot as f32).sin())
            }
            _ => None,
        }
    })
}

#[derive(Component)]
pub enum TugProp {
    Rope(usize),
    Rag,
    /// A chalk mark across the rope's line, this far along it.
    Mark(f32),
    Light,
}

pub fn build(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let hemp = materials.add(StandardMaterial {
        base_color: Color::srgb(0.72, 0.6, 0.38),
        perceptual_roughness: 0.95,
        ..default()
    });
    let rope = meshes.add(Cylinder::new(0.5, 1.).mesh().resolution(8));
    for k in 0..SEGMENTS {
        commands.spawn((
            TugProp::Rope(k),
            Mesh3d(rope.clone()),
            MeshMaterial3d(hemp.clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    commands.spawn((
        TugProp::Rag,
        Mesh3d(meshes.add(Cuboid::new(0.09, 0.34, 0.09))),
        MeshMaterial3d(materials.add(Color::srgb(0.82, 0.14, 0.1))),
        Transform::default(),
        Visibility::Hidden,
    ));
    let chalk = materials.add(Color::srgb(0.91, 0.89, 0.73));
    let mark = meshes.add(Cuboid::new(0.14, 0.03, 2.6));
    for x in [-pull::LINE, 0., pull::LINE] {
        commands.spawn((
            TugProp::Mark(x),
            Mesh3d(mark.clone()),
            MeshMaterial3d(chalk.clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    commands.spawn((
        TugProp::Light,
        PointLight { intensity: 900_000., range: 22., radius: 0.6, ..default() },
        Transform::default(),
        Visibility::Hidden,
    ));
}

/// Where the rope runs, end to end: by the rope, and how high.
fn run(before: &Pull, now: &Pull, blend: f32) -> Vec<(P2, f32)> {
    let mark = before.mark + (now.mark - before.mark) * blend;
    let mut ends: [Vec<(u8, P2, f32)>; 2] = [Vec::new(), Vec::new()];
    for slot in 0..MOST {
        let (a, m) = (&before.men[slot], &now.men[slot]);
        if !m.on {
            continue;
        }
        let toward = m.ahead().x;
        let lies = mark - toward * (pull::FIRST + f32::from(m.place) * pull::SPACING);
        let point = if m.grip && a.on {
            let com = a.com.lerp(m.com, blend);
            (P2::new(com.x + toward * pull::ARM, 0.), HAND * m.build.height.clamp(0.6, 1.05))
        } else {
            (P2::new(lies, 0.), LAID)
        };
        ends[m.side as usize].push((m.place, point.0, point.1));
    }
    for end in &mut ends {
        end.sort_by_key(|p| p.0);
    }
    let front = |side: usize| ends[side].first().map_or(LAID, |p| p.2);
    let mut line = Vec::with_capacity(SEGMENTS + 1);
    let last = |side: usize, sign: f32| {
        let (x, h) = ends[side]
            .last()
            .map_or((mark + sign * pull::FIRST, LAID), |p| (p.1.x, p.2));
        // Past the last hands the rope hangs to the grass and trails.
        (P2::new(x + sign * (TAIL + 0.5 * (h - LAID)), 0.), LAID)
    };
    line.push(last(0, -1.));
    line.extend(ends[0].iter().rev().map(|p| (p.1, p.2)));
    line.push((P2::new(mark, 0.), 0.5 * (front(0) + front(1))));
    line.extend(ends[1].iter().map(|p| (p.1, p.2)));
    line.push(last(1, 1.));
    line
}

pub fn show(
    feed: Res<Feed>,
    v: Res<crate::View>,
    time: Res<Time>,
    mut heights: Local<Vec<f32>>,
    mut props: Query<(&TugProp, &mut Transform, &mut Visibility)>,
) {
    let Some(site) = site(&feed) else { return };
    let size = crate::cast::ground_scale(1., v.span, false, v.follow);
    let game = feed.view.tug;
    let line = game.map(|game| seen(&feed, &game, run)).unwrap_or_default();
    // The rope comes up into hands and drops out of them: it does not jump.
    if heights.len() != line.len() {
        *heights = line.iter().map(|p| p.1).collect();
    }
    let ease = 1. - (-9. * time.delta_secs()).exp();
    for (h, p) in heights.iter_mut().zip(&line) {
        *h += (p.1 - *h) * if feed.view.speed == 0 { 1. } else { ease };
    }
    let point = |k: usize| site.on_turf(&feed, line[k].0) + Vec3::Y * heights[k] * size;
    let dark = {
        let hour = (feed.view.visual_time() % 1440.) / 60.;
        !(7. ..18.5).contains(&hour)
    };
    for (prop, mut tr, mut visibility) in &mut props {
        let shown = match *prop {
            TugProp::Mark(x) => {
                tr.translation = site.on_turf(&feed, P2::new(x, 0.)) + Vec3::Y * 0.03;
                tr.rotation = Quat::from_rotation_y(-site.turn);
                true
            }
            TugProp::Light => {
                tr.translation = site.at + Vec3::Y * 7.;
                game.is_some() && dark
            }
            TugProp::Rope(k) if k + 1 < line.len() => {
                let (a, b) = (point(k), point(k + 1));
                let span = b - a;
                tr.translation = (a + b) / 2.;
                tr.rotation = Quat::from_rotation_arc(Vec3::Y, span.normalize_or(Vec3::X));
                tr.scale = Vec3::new(ROPE * size, span.length(), ROPE * size);
                true
            }
            TugProp::Rag if !line.is_empty() => {
                // Tied on at the middle, after the Sea end's tail and hands.
                let k = game.map_or(1, |g| g.pull.count(0) + 1).min(line.len() - 1);
                tr.translation = point(k) - Vec3::Y * (0.12 * size).min(heights[k] * size - 0.02).max(0.);
                tr.rotation = Quat::from_rotation_y(-site.turn);
                tr.scale = Vec3::splat(size);
                true
            }
            _ => false,
        };
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
    // Whoever the rope put on the ground goes over the way anyone pushed
    // does. Only at a pace where a fall can be watched.
    let falls: Vec<_> = FALLS.lock().map(|mut f| std::mem::take(&mut *f)).unwrap_or_default();
    if let Some(game) = game.filter(|_| feed.view.speed <= 4) {
        for (slot, way) in falls {
            let Some(who) = game.pullers[slot] else { continue };
            let dir = site.way(way).normalize_or_zero();
            if dir == Vec3::ZERO {
                continue;
            }
            // As hard as it takes: the island has already said they went.
            let mut dv = dir * way.len().clamp(1.6, 3.);
            for _ in 0..6 {
                if crate::tumble::would_fall(&feed, who, dv) {
                    break;
                }
                dv *= 1.3;
            }
            let at = crate::sample_pose(&feed, who).0;
            crate::tumble::push(&feed, who, dv, at - dir);
        }
    }
}

fn first(feed: &Feed, who: Id) -> &str {
    feed.data.people[who].name.split(' ').next().unwrap_or_default()
}

/// The green in two lines: the score, and what is happening this moment.
pub fn caption(feed: &Feed, game: TugOfWar) -> (String, String) {
    let ends = [game.end(0).len(), game.end(1).len()];
    let lead = |side: u8| game.end(side).first().map_or("Nobody", |&i| first(feed, i));
    match game.phase {
        TugPhase::Gathering => (
            "Tug of war on the green".into(),
            if ends[1] == 0 {
                format!("{} has a rope out · waiting for takers", lead(0))
            } else {
                format!("{} against {} so far · giving friends a minute", ends[0], ends[1])
            },
        ),
        TugPhase::Nobody => ("Tug of war".into(), "Nobody took the other end".into()),
        TugPhase::Finished => {
            let [a, b] = game.pull.score;
            let score = format!("{} {a}–{b} {}", ENDS[0], ENDS[1]);
            if a == b {
                (format!("Level · {score}"), "Both would have had the next one".into())
            } else {
                (format!("{} wins · {score}", ENDS[usize::from(b > a)]), "The rope is coiled up".into())
            }
        }
        TugPhase::Pulling => seen(feed, &game, |_, now, _| {
            let [a, b] = now.score;
            let score = format!("{} {a}–{b} {} · first to two", ENDS[0], ENDS[1]);
            let recent = now.said.filter(|&(tick, _)| now.tick - tick < 7 * pull::TICKS);
            let detail = match (recent, now.stage) {
                (Some((_, Happening::Pull { side, how: How::LetGo, caller, .. })), _) => format!(
                    "{}: “Let go!” The {} has nothing to lean on",
                    caller.and_then(|s| game.pullers[s as usize]).map_or("Somebody", |i| first(feed, i)),
                    ENDS[side as usize]
                ),
                (Some((_, Happening::Pull { side, how: How::Away, .. })), _) => {
                    format!("Hands slip · the rag lies on the {} side", ENDS[side as usize])
                }
                (Some((_, Happening::Pull { side, .. })), _) => format!("Over the line · a pull to the {}", ENDS[side as usize]),
                (Some((_, Happening::Heap { winners, losers, .. })), _) => {
                    let n = winners.count_ones() + losers.count_ones();
                    format!("{n} on the grass")
                }
                (Some((_, Happening::Held)), _) => "Time · neither end could shift the other".into(),
                (_, Stage::Set { .. }) => "Take the strain…".into(),
                (_, Stage::Live { .. }) => {
                    let far = now.mark.abs();
                    if far < 0.25 {
                        "Heave! · nothing in it".into()
                    } else {
                        format!("Heave! · the rag {far:.1} m to the {}", ENDS[usize::from(now.mark > 0.)])
                    }
                }
                _ => format!("{} against {} · getting their breath", ends[0], ends[1]),
            };
            (score, detail)
        }),
    }
}

/// What someone on the green is doing, for whoever asks after them.
pub fn doing(frame: &crate::bridge::Frame, who: Id) -> Option<String> {
    let (game, slot) = puller(frame, who)?;
    let end = ENDS[game.pull.men[slot].side as usize];
    Some(match game.phase {
        TugPhase::Gathering if game.count() == 1 => "has a rope out on the green, hoping for takers".into(),
        TugPhase::Gathering => "is waiting by the rope on the green for more hands".into(),
        TugPhase::Pulling => format!("is pulling for the {end} on the green"),
        TugPhase::Finished => format!("pulled for the {end} on the green"),
        TugPhase::Nobody => "is coiling a rope nobody took the other end of".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::Sim;

    /// The first minute of a pull on the island as the picture has it.
    fn strain() -> (Sim, u64) {
        let mut sim = Sim::new(5, sim_core::EVERYONE);
        for minute in 1..=10 * 1440 {
            sim.advance(minute);
            if sim.tug().is_some_and(|g| g.phase == TugPhase::Pulling) {
                return (sim, minute);
            }
        }
        panic!("no rope in ten days");
    }

    #[test]
    fn the_green_is_open_level_grass_off_the_road() {
        let feed = Feed::from_sim(5, Sim::new(5, sim_core::EVERYONE), 600);
        let site = site(&feed).expect("somewhere to lay a rope by Market walk");
        let room = feed.data.rooms.iter().find(|r| r.key == VENUE).unwrap();
        let far = site.at.xz().distance(Vec2::new(room.x as f32, room.y as f32));
        println!("the green: {site:?}, {far:.0} m from Market walk at {} {}", room.x, room.y);
        assert!((8. ..40.).contains(&far), "{far} m from Market walk");
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for k in -8..=8 {
            let p = site.on_turf(&feed, P2::new(k as f32, 0.));
            lo = lo.min(p.y);
            hi = hi.max(p.y);
            if let Some(bed) = feed.roads.get() {
                assert!(bed.hit(f64::from(p.x), f64::from(p.z)).is_none(), "the rope crosses a road at {p}");
            }
        }
        assert!(hi - lo < 1.2, "the rope climbs {} m", hi - lo);
        assert!(lo > crate::water::LEVEL + 1.);
    }

    #[test]
    fn the_picture_steps_the_rope_the_island_pulls() {
        let (mut sim, start) = strain();
        let mut compared = 0;
        for minute in start + 1..start + 6 {
            let before = sim.tug().unwrap();
            sim.advance(minute);
            let Some(after) = sim.tug() else { break };
            if after.pullers != before.pullers {
                continue;
            }
            let mut ahead = before.pull;
            for _ in 0..MINUTE {
                ahead.step();
            }
            assert_eq!(ahead, after.pull, "minute {minute}");
            compared += 1;
        }
        assert!(compared >= 2, "only {compared} minutes could be compared");
    }

    #[test]
    fn pullers_are_drawn_on_the_rope_and_leaning_on_it() {
        let (sim, start) = strain();
        let game = sim.tug().unwrap();
        let feed = Feed::from_sim(5, Sim::new(5, sim_core::EVERYONE), start);
        let seen = feed.view.tug.expect("the rope is out");
        assert_eq!(seen, game);
        let site = site(&feed).unwrap();
        let who: Vec<Id> = game.pullers.into_iter().flatten().collect();
        assert!(who.len() >= 2);
        for &i in &who {
            let (at, _, _) = pose(&feed, i).expect("a puller has a place by the rope");
            assert!(at.xz().distance(site.at.xz()) < 16., "{at} is off the green");
            assert!(doing(&feed.view, i).is_some());
        }
        let (score, detail) = caption(&feed, game);
        assert!(score.starts_with("Sea end ") && !detail.is_empty(), "{score} / {detail}");
        // The rope runs from one end's tail through every pair of hands.
        let line = run(&game.pull, &game.pull, 0.);
        assert_eq!(line.len(), who.len() + 3);
        assert!(line.windows(2).all(|w| w[0].0.x < w[1].0.x), "{line:?}");
    }
}
