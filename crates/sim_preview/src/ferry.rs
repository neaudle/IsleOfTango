//! Each hull represents the active kernel Travel actions with the same ferry
//! service, direction, start and end. Those fields survive save and restore.
//! The kernel admits riders independently. A change in wind closes new
//! departures while existing crossings continue.
//!
//! Riders who cast off together (`sim_core::sailings`) share one hull, and
//! the crossing is spent on the afterdeck the way a crossing is: somebody at
//! each rail with their hands on it, two talking in the middle, a row on the
//! bench under the wheelhouse windows, somebody watching the wake. Part-way
//! over a few change places, and everyone drifts to the gate as the far
//! pier comes up.
//!
//! The timetable is kept where it can be seen. A launch casts off from each
//! side every half hour whether or not anybody is aboard, so the one that
//! will take the next sailing is the one that came in from the other side:
//! it lets its people off, backs away, comes round bow out and lies
//! alongside with the gangway down until its time. Whoever is waiting walks
//! down the pier and stands at the head of it, two and two, and goes aboard
//! in the order they came once the gangway is down. Somebody who reaches
//! the pier in the last minute runs for it.
use crate::{
    bridge::{Feed, Frame, Pose},
    ports::Piers,
    scene, water,
};
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};
use sim_core::{Act, Content, Leg};
use std::collections::BTreeMap;

#[derive(Component, Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Crossing {
    pub service: usize,
    pub from: usize,
    pub to: usize,
    pub start: u64,
    pub end: u64,
}

impl Crossing {
    fn read(d: &Content, minute: u64, p: &Pose) -> Option<Self> {
        if p.act != Act::Travel || p.voyage.is_some() || !(p.start..p.end).contains(&minute) {
            return None;
        }
        Some(Self {
            service: d.ferry_between(p.room, p.target)?,
            from: p.room,
            to: p.target,
            start: p.start,
            end: p.end,
        })
    }
}

// Metres above the waterline. The two main harbours already have timber piers.
// The island service has separate landing rooms, with no pier mesh at either.
const DECK: f32 = 2.48;
const WIDTH_SCALE: f32 = 1.35;
const LENGTH_SCALE: f32 = 1.55;
const DECK_WIDTH: f32 = 4.96 * WIDTH_SCALE;
const OFFSET: f32 = 8.5;

pub(crate) fn pier_head(d: &Content, piers: &Piers, room: usize) -> Vec3 {
    if let Some(pier) = piers.room(room) {
        return pier.head();
    }
    let anchor = crate::world(d.anchor(room));
    let length = match d.rooms[room].key.as_str() {
        "bay-isle-pier" => 260.,
        "kitt-ferry" => 100.,
        _ => 147.,
    };
    (anchor - Vec3::X * length).with_y(scene::deck_top())
}

fn dock_side(piers: &Piers, room: usize) -> Vec3 {
    if piers.room(room).is_some() {
        Vec3::X
    } else {
        Vec3::Z
    }
}

/// The point on a pier abeam of the launch, where her gangway comes down.
/// The island service's landing at Lantern Bay runs out to the main pier;
/// its launch lies along the walkway, clear of that pier's piles.
fn landing(d: &Content, piers: &Piers, room: usize) -> Vec3 {
    let along = match d.rooms[room].key.as_str() {
        "bay-isle-pier" => 19.,
        _ => 0.,
    };
    pier_head(d, piers, room) + Vec3::X * along
}

pub(crate) fn berth(d: &Content, piers: &Piers, room: usize) -> Vec3 {
    (landing(d, piers, room) + dock_side(piers, room) * OFFSET).with_y(water::LEVEL)
}

// The kernel leg is a straight line through the hills. Follow the southern
// passage cut by geography::base_relief, entering both slips from open water.
pub(crate) fn lane(d: &Content, piers: &Piers, service: usize) -> Leg {
    let a = berth(d, piers, d.rooms[service].parent);
    let b = berth(d, piers, service);
    let main_line = d.rooms[service].key == "bay-ferry";
    let mut points = vec![
        a,
        a + if main_line {
            Vec3::Z * 12.
        } else {
            -Vec3::X * 12.
        },
    ];
    if main_line {
        points.push(Vec3::new(a.x, 0., 850.));
        for i in 0..=40 {
            let t = i as f32 / 40.;
            points.push(Vec3::new(
                a.x + (b.x - a.x) * t,
                0.,
                1100. + 7400. * (t * std::f32::consts::PI).sin(),
            ));
        }
        points.extend([Vec3::new(b.x, 0., 850.), b + Vec3::Z * 12.]);
    } else {
        // Out eastward along the walkway, then round the end of the main pier.
        points[1] = a + Vec3::X * 12.;
        points.extend([
            Vec3::new(a.x + 34., 0., a.z + 46.),
            Vec3::new(a.x + 6., 0., a.z + 130.),
            Vec3::new(a.x - 120., 0., a.z + 360.),
            Vec3::new(b.x - 100., 0., b.z - 480.),
            b - Vec3::X * 6.,
        ]);
    }
    points.push(b);
    Leg::new(
        points
            .into_iter()
            .map(|p| [p.x as f64, p.z as f64, water::LEVEL as f64])
            .collect(),
    )
}

/// How somebody spends the crossing at a place on the afterdeck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stay {
    /// Hands on the rail, looking out.
    Rail,
    /// On the bench under the wheelhouse windows.
    Bench,
    /// At the coaming, watching the wake.
    Stern,
    /// Facing whoever is opposite.
    Talk,
}

/// Places on the afterdeck in the hull's frame: metres across and along,
/// and the way a body there faces. Neighbours in the list are far apart on
/// the deck, apart from the pairs that talk.
const PLACES: [(f32, f32, Vec2, Stay); 16] = [
    (-2.72, -2.3, Vec2::NEG_X, Stay::Rail),
    (-0.45, BENCH_Z, Vec2::NEG_Y, Stay::Bench),
    (2.72, -3.7, Vec2::X, Stay::Rail),
    (-0.55, -3.0, Vec2::X, Stay::Talk),
    (0.55, -3.0, Vec2::NEG_X, Stay::Talk),
    (0.45, BENCH_Z, Vec2::NEG_Y, Stay::Bench),
    (-1.0, -5.5, Vec2::NEG_Y, Stay::Stern),
    (-2.72, -5.2, Vec2::NEG_X, Stay::Rail),
    (1.3, BENCH_Z, Vec2::NEG_Y, Stay::Bench),
    (2.72, -2.3, Vec2::X, Stay::Rail),
    (-0.55, -4.5, Vec2::X, Stay::Talk),
    (0.55, -4.5, Vec2::NEG_X, Stay::Talk),
    (-1.3, BENCH_Z, Vec2::NEG_Y, Stay::Bench),
    (1.0, -5.5, Vec2::NEG_Y, Stay::Stern),
    (-2.72, -3.7, Vec2::NEG_X, Stay::Rail),
    (2.72, -5.2, Vec2::X, Stay::Rail),
];
/// Where hips are along the hull on the wheelhouse bench.
const BENCH_Z: f32 = 0.78;
/// Minutes to cross the deck from one place to another.
const STROLL: f32 = 0.7;

/// Minutes a launch takes to back off the berth and come round bow out.
const TURN: f32 = 2.;
/// Metres a minute at an ordinary walk down the pier.
const PIER_PACE: f32 = 78.;
/// Minutes from a place at the pier head over the gangway to the gate.
const GANGWAY: f32 = 0.4;
/// Minutes between one waiter and the next setting off for the gangway.
const FILE: f32 = 0.3;

/// When one of the party reached the pier foot, their place at its head,
/// left it for the gangway and stepped on deck: minutes from casting off,
/// so mostly before it.
#[derive(Clone, Copy, Debug)]
struct Board {
    arrived: f32,
    spot: f32,
    go: f32,
    deck: f32,
}

impl Board {
    /// Someone who reached the pier foot at `arrived` and takes `walk`
    /// minutes to its head. `turn` is when the gangway is theirs to cross,
    /// none while no launch is in; `limit` is when she casts off.
    fn plan(arrived: f32, walk: f32, turn: Option<f32>, limit: f32) -> Self {
        let spot = arrived + walk;
        let Some(turn) = turn else {
            return Self { arrived, spot, go: f32::INFINITY, deck: f32::INFINITY };
        };
        let go = spot.max(turn);
        let deck = go + GANGWAY;
        if deck <= limit {
            return Self { arrived, spot, go, deck };
        }
        // She will not wait: whoever is late runs the whole way.
        let k = ((limit - arrived) / (deck - arrived)).max(0.);
        let pace = |t: f32| arrived + (t - arrived) * k;
        Self { arrived, spot: pace(spot), go: pace(go), deck: limit.max(arrived) }
    }
}

/// One rider's crossing on deck, in the hull's frame.
struct OnDeck {
    at: Vec3,
    /// The way the body faces, or the way it is walking.
    facing: Vec2,
    walking: bool,
    /// The place they are settled at, with how settled (0 to 1).
    stay: Option<(Stay, f32)>,
}

pub struct Sailing {
    pub id: Crossing,
    pub riders: Vec<usize>,
    pub hull: Transform,
    pub progress: f32,
    /// Minutes since the riders set out for the gangway, and the whole trip.
    elapsed: f32,
    duration: f32,
    // Distance through the boarding walk, reversed at the receiving dock.
    aboard: f32,
    approaching: bool,
    dock_side: Vec3,
    /// Minutes before casting off that she came in to this berth; none for
    /// a launch nobody saw come in.
    layover: f32,
    /// Each of the party's way aboard, in the order of `riders`.
    times: Vec<Board>,
    /// Metres she has eased off the pier under somebody (`gangway`), and
    /// minutes she was kept at the berth she came in to before backing off.
    drift: f32,
    kept: f32,
}

/// A launch lying at a landing with her gangway down: the pier's edge
/// where it rests, its head on deck, and the way off the pier toward her.
pub(crate) struct Alongside {
    pub lip: Vec3,
    pub head: Vec3,
    pub away: Vec3,
}

impl Alongside {
    /// Along the pier's edge.
    pub fn across(&self) -> Vec3 {
        self.away.cross(Vec3::Y)
    }

    /// Where someone stands to haul on her line: back from the edge,
    /// clear of the gangway's foot.
    pub fn post(&self) -> Vec3 {
        self.lip - self.away * 0.9 + self.across() * 1.5
    }
}

impl Sailing {
    fn new(id: Crossing, lane: &Leg, now: f64, piers: &Piers, layover: f32, kept: f32) -> Self {
        let duration = (id.end - id.start) as f64;
        let elapsed = now - id.start as f64;
        let dwell = 1_f64.min(duration / 3.);
        let t = ((elapsed - dwell) / (duration - 2. * dwell)).clamp(0., 1.);
        // Ease out of the berth and slow down again for the gangway.
        let progress = t * t * (3. - 2. * t);
        let reverse = id.from == id.service;
        let u = if reverse { 1. - progress } else { progress };
        let (point, _) = lane.sample(u);
        // Look ahead and astern to turn through the bends at the pier heads.
        let reach = 5. / lane.length();
        let tangent =
            crate::world(lane.sample(u + reach).0) - crate::world(lane.sample(u - reach).0);
        let forward = if reverse { -tangent } else { tangent };
        let yaw = forward.x.atan2(forward.z);
        // Under way she rolls and pitches a little on the swell.
        let way = (progress * (1. - progress) * 40.).min(1.) as f32;
        let beat = crate::tempo::beat();
        let swell = Quat::from_rotation_z(0.022 * way * (beat * 1.3).sin())
            * Quat::from_rotation_x(0.012 * way * (beat * 0.9 + 1.).sin());
        let side = dock_side(piers, if progress == 1. { id.to } else { id.from });
        let mut hull = Transform::from_translation(crate::world(point))
            .with_rotation(Quat::from_rotation_y(yaw) * swell);
        // Just in from the other side, she is lying bow to the land. Back
        // her off the pier and bring the bow round through the open water.
        // Kept alongside while somebody is still astride her gangway.
        let since = elapsed as f32 + layover - kept;
        let turning = layover > 0. && since < TURN;
        if turning {
            let u = (since / TURN).clamp(0., 1.);
            let ease = u * u * (3. - 2. * u);
            let out = Vec3::new(forward.x, 0., forward.z).normalize_or_zero();
            let sign = if out.z * side.x - out.x * side.z < 0. { -1. } else { 1. };
            hull.rotation =
                Quat::from_rotation_y(yaw + sign * std::f32::consts::PI * (1. - ease));
            hull.translation += side * 8. * (std::f32::consts::PI * u).sin();
        }
        Self {
            id,
            riders: vec![],
            progress: progress as f32,
            elapsed: elapsed as f32,
            duration: duration as f32,
            hull,
            // Still lying as she came in while she is kept: gangway down.
            approaching: turning && (kept == 0. || since > 0.),
            dock_side: side,
            aboard: (elapsed.min(duration - elapsed) / dwell).clamp(0., 1.) as f32,
            layover,
            times: vec![],
            drift: 0.,
            kept,
        }
    }

    /// Take the party aboard in the order they reached the pier. `hull` is
    /// whether a launch is there for them yet.
    fn embark(&mut self, d: &Content, piers: &Piers, mut party: Vec<(f64, usize)>, hull: bool) {
        party.sort_by(|a, b| a.partial_cmp(b).unwrap());
        self.riders = party.iter().map(|p| p.1).collect();
        let foot = crate::world(d.anchor(self.id.from)).with_y(scene::deck_top());
        let head = landing(d, piers, self.id.from);
        let dwell = 1_f32.min(self.duration / 3.);
        let gangway = if self.layover > 0. { TURN - self.layover + self.kept + 0.1 } else { 0. };
        self.times = party
            .iter()
            .enumerate()
            .map(|(rank, &(arrived, _))| {
                let a = (arrived - self.id.start as f64) as f32;
                if !a.is_finite() {
                    // Nobody saw them come: they have been aboard a while.
                    return Board { arrived: -1e4, spot: -1e4, go: -1e4, deck: -1e4 };
                }
                let walk = foot.distance(self.pier_spot(foot, head, rank)) / PIER_PACE;
                Board::plan(a, walk, hull.then_some(gangway + FILE * rank as f32), 0.92 * dwell)
            })
            .collect();
    }

    /// Where the party stand at the pier head while they wait: two and
    /// two, landward of where the gangway comes down.
    fn pier_spot(&self, foot: Vec3, head: Vec3, rank: usize) -> Vec3 {
        let axis = (head - foot).normalize_or_zero();
        let side = if rank % 2 == 0 { 0.8 } else { -0.8 };
        // Pairs stand a little askew, as people do.
        let along = 2.8 + 1.7 * (rank / 2) as f32 + 0.25 * (rank % 2) as f32;
        head - axis * along + self.dock_side * side
    }

    /// Whether this one of the party has stepped on deck yet.
    fn on_board(&self, rank: usize) -> bool {
        self.dock() != Some(self.id.from) || self.elapsed >= self.times[rank].deck
    }

    pub fn dock(&self) -> Option<usize> {
        if self.progress == 0. {
            Some(self.id.from)
        } else if self.progress == 1. {
            Some(self.id.to)
        } else {
            None
        }
    }

    fn moored(&self) -> Option<usize> {
        self.dock().filter(|_| !self.approaching)
    }

    pub fn phase(&self) -> &'static str {
        match self.dock() {
            Some(room) if room == self.id.from => "Boarding ferry",
            Some(_) => "Disembarking",
            None => "Ferry under way",
        }
    }

    pub(crate) fn loads_stowed(&self) -> bool {
        self.aboard >= 1.
    }

    pub fn deck(&self) -> Vec3 {
        self.hull.translation + Vec3::Y * DECK
    }

    /// Eased `off` metres from the pier she lies at.
    fn ease_off(&mut self, off: f32) {
        self.drift = off;
        self.hull.translation += self.dock_side * off;
    }

    fn ramp(&self) -> (Vec3, Vec3) {
        let outer = self.deck() - self.dock_side * (DECK_WIDTH / 2.);
        let inner = (self.deck() - self.dock_side * (OFFSET - scene::PIER_WIDTH / 2.))
            .with_y(scene::deck_top());
        (inner, outer)
    }

    /// Where a rider stands just inside the gate, in the hull's frame.
    fn gate(&self, rank: usize) -> Vec3 {
        let row = rank / 4;
        let width = (self.riders.len() - row * 4).min(4);
        let side = (rank % 4) as f32 - (width - 1) as f32 * 0.5;
        let rows = self.riders.len().div_ceil(4);
        let spacing = 1.18_f32.min(4.6 / rows.saturating_sub(1).max(1) as f32);
        Vec3::new(side * 1.12, DECK, -1.12 - row as f32 * spacing)
    }

    /// The crossing as this rider spends it: out from the gate to a place
    /// of their own, perhaps across to another part-way over, and back to
    /// the gate as the far pier comes up.
    fn on_deck(&self, rank: usize) -> OnDeck {
        let gate = self.gate(rank);
        let n = self.riders.len();
        let ahead = Vec2::Y;
        let stand = |at: Vec3| OnDeck { at, facing: ahead, walking: false, stay: None };
        if rank >= PLACES.len() || self.duration < 8. {
            return stand(gate);
        }
        // A different arrangement each sailing.
        let turn = (self.id.start / 15) as usize + self.id.from;
        let place = |k: usize| PLACES[(rank + turn + k) % PLACES.len()];
        let point = |(x, z, _, _): (f32, f32, Vec2, Stay)| Vec3::new(x, DECK, z);
        let dwell = 1_f32.min(self.duration / 3.);
        let lag = 0.12 * (rank % 4) as f32;
        let out = self.times[rank].deck;
        let back = self.duration - dwell - 1.7 + lag;
        // About two in three get restless, when there is a free place to go to.
        let restless = 2 * n <= PLACES.len() && (rank + turn) % 3 != 0;
        let over = self.duration * (0.36 + 0.07 * ((rank * 5 + turn) % 5) as f32);
        let (first, second) = (place(0), if restless { place(n) } else { place(0) });
        let walk = |a: Vec3, b: Vec3, u: f32| {
            let u = u.clamp(0., 1.);
            let step = b - a;
            OnDeck {
                at: a.lerp(b, u * u * (3. - 2. * u)),
                facing: Vec2::new(step.x, step.z).normalize_or(ahead),
                walking: true,
                stay: None,
            }
        };
        let e = self.elapsed;
        let settled = |p: (f32, f32, Vec2, Stay), since: f32, until: f32| OnDeck {
            at: point(p),
            facing: p.2,
            walking: false,
            stay: Some((p.3, ((e - since) / 0.12).min((until - e) / 0.12).clamp(0., 1.))),
        };
        if e < out {
            stand(gate)
        } else if e < out + STROLL {
            walk(gate, point(first), (e - out) / STROLL)
        } else if e >= back + STROLL {
            stand(gate)
        } else if e >= back {
            walk(point(second), gate, (e - back) / STROLL)
        } else if !restless || e < over {
            settled(first, out + STROLL, if restless { over } else { back })
        } else if e < over + STROLL {
            walk(point(first), point(second), (e - over) / STROLL)
        } else {
            settled(second, over + STROLL, back)
        }
    }

    /// How settled this rider is at a place on deck, and what kind of place.
    fn stay(&self, rank: usize) -> Option<(Stay, f32)> {
        if !self.on_board(rank) || self.dock() == Some(self.id.to) && self.aboard < 1. {
            return None;
        }
        self.on_deck(rank).stay
    }

    fn rider(&self, d: &Content, piers: &Piers, rank: usize) -> (Vec3, Option<f64>, bool) {
        let deck = self.on_deck(rank);
        let spot = self.hull.transform_point(deck.at);
        let forward = self.hull.rotation * Vec3::new(deck.facing.x, 0., deck.facing.y);
        let face = |dir: Vec3| Some(dir.z.atan2(dir.x) as f64);
        if !self.on_board(rank) {
            let (b, e) = (self.times[rank], self.elapsed);
            let foot = crate::world(d.anchor(self.id.from)).with_y(scene::deck_top());
            let place = self.pier_spot(foot, landing(d, piers, self.id.from), rank);
            if e < b.spot {
                let u = ((e - b.arrived) / (b.spot - b.arrived).max(1e-3)).clamp(0., 1.);
                return (foot.lerp(place, u), face(place - foot), true);
            }
            if e < b.go {
                // While she is coming round, everybody watches her do it.
                if self.approaching && self.times.iter().all(|t| t.go.is_finite()) {
                    return (place, face(self.hull.translation - place), false);
                }
                // Two and two, facing; the odd one out watches the water.
                let alone = rank % 2 == 0 && rank + 1 == self.riders.len();
                let toward = if rank % 2 == 0 && !alone { -1. } else { 1. };
                return (place, face(self.dock_side * toward), false);
            }
            let (inner, outer) = self.ramp();
            let gate = self.hull.transform_point(self.gate(rank));
            let u = ((e - b.go) / (b.deck - b.go).max(1e-3)).clamp(0., 1.);
            let (p, q, v) = if u < 0.45 {
                (place, inner, u / 0.45)
            } else if u < 0.8 {
                (inner, outer, (u - 0.45) / 0.35)
            } else {
                (outer, gate, (u - 0.8) / 0.2)
            };
            return (p.lerp(q, v), face(q - p), true);
        }
        if let Some(room) = self.dock().filter(|&room| room == self.id.to)
            && self.aboard < 1.
        {
            let (inner, outer) = self.ramp();
            // File through the gate in pairs. On the pier keep to two lanes.
            let column = if self.riders.len() == 1 {
                0.
            } else {
                (rank % 2) as f32 - 0.5
            };
            let lane = self.dock_side * column;
            let gate = self.dock_side.cross(Vec3::Y) * column * 0.85;
            let start = crate::world(d.anchor(room)).with_y(scene::deck_top());
            let head = landing(d, piers, room);
            let delay = ((rank / 2) as f32 * 0.018).min(0.6);
            let t = ((self.aboard - delay) / (1. - delay)).max(0.);
            let (a, b, u) = if t < 0.8 {
                (start + lane, head + lane, t / 0.8)
            } else if t < 0.85 {
                (head + lane, inner + gate, (t - 0.8) / 0.05)
            } else if t < 0.92 {
                (inner + gate, outer + gate, (t - 0.85) / 0.07)
            } else {
                (outer + gate, spot, (t - 0.92) / 0.08)
            };
            return (a.lerp(b, u), face(a - b), true);
        }
        (spot, Some(forward.z.atan2(forward.x) as f64), deck.walking)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sailing(riders: usize, elapsed: f32) -> Sailing {
        Sailing {
            id: Crossing { service: 0, from: 0, to: 1, start: 630, end: 666 },
            riders: (0..riders).collect(),
            hull: Transform::IDENTITY,
            progress: 0.5,
            elapsed,
            duration: 36.,
            aboard: 1.,
            approaching: false,
            dock_side: Vec3::X,
            layover: 0.,
            drift: 0.,
            kept: 0.,
            times: (0..riders)
                .map(|rank| Board { arrived: 0., spot: 0., go: 0., deck: 1. + 0.12 * (rank % 4) as f32 })
                .collect(),
        }
    }

    /// Each side's launch is the one that came in from the other, with
    /// time to come round before its own sailing.
    #[test]
    fn a_launch_lies_alongside_before_her_sailing() {
        assert_eq!((layover(0, 36), layover(15, 36)), (9, 9));
        for minutes in 5..120 {
            for phase in [0, 15] {
                let rest = layover(phase, minutes);
                assert!((4..34).contains(&rest), "{minutes} minute crossing: {rest}");
                // She came in exactly when a sailing from the other side lands.
                assert_eq!((phase + 120 - rest) % 30, (phase + 15 + minutes) % 30);
            }
        }
    }

    /// Whoever waits goes aboard in turn once the gangway is down, and
    /// whoever comes late still makes the boat, at a run.
    #[test]
    fn everyone_is_aboard_before_she_casts_off() {
        let early = Board::plan(-20., 1.3, Some(-6.9), 0.92);
        assert_eq!((early.spot, early.go), (-18.7, -6.9));
        assert!(early.deck < -6.);
        let waiting = Board::plan(-20., 1.3, None, 0.92);
        assert!(waiting.go.is_infinite() && waiting.spot == early.spot);
        for arrived in [-3., -1., -0.5, 0.] {
            let b = Board::plan(arrived, 1.3, Some(-6.9), 0.92);
            assert!(b.arrived <= b.spot && b.spot <= b.go && b.go <= b.deck && b.deck <= 0.92, "{b:?}");
        }
        // A late runner covers the pier faster than a walk.
        let late = Board::plan(0., 1.3, Some(-6.9), 0.92);
        assert!(late.spot - late.arrived < 1.3 * 0.75);
    }

    /// Everyone has a place of their own for the whole crossing, starts and
    /// ends at the gate, and only the bench is sat on.
    #[test]
    fn nobody_shares_a_place_on_deck() {
        for riders in [1, 2, 4, 8, 9, 16] {
            let mut sat = 0;
            for step in 0..=360 {
                let s = sailing(riders, step as f32 * 0.1);
                let deck: Vec<OnDeck> = (0..riders).map(|rank| s.on_deck(rank)).collect();
                for (a, x) in deck.iter().enumerate() {
                    assert!(x.at.x.abs() <= 2.8 && (-5.6..=1.0).contains(&x.at.z), "{:?} is off the afterdeck", x.at);
                    if let Some((stay, _)) = x.stay {
                        sat += usize::from(stay == Stay::Bench);
                        for y in deck[a + 1..].iter().filter(|y| y.stay.is_some()) {
                            assert!(x.at.distance(y.at) > 0.8, "{riders} aboard: two settled at {:?}", x.at);
                        }
                    }
                }
                if step < 10 || step > 350 {
                    assert!(deck.iter().enumerate().all(|(rank, x)| x.at == s.gate(rank) && x.stay.is_none()));
                }
            }
            assert!(riders < 4 || sat > 0, "{riders} aboard and nobody sat down");
        }
    }
}

/// Someone seen waiting at a landing: for which sailing, and since when.
#[derive(Clone, Copy)]
struct Seen {
    key: (usize, usize, u64),
    arrived: f64,
}

#[derive(Default)]
pub struct Fleet {
    pub(crate) piers: Piers,
    lanes: BTreeMap<usize, Leg>,
    /// Every launch on the water or at a berth, with whoever is hers.
    pub live: BTreeMap<Crossing, Sailing>,
    /// Parties at a pier head whose launch has not come in yet.
    ashore: Vec<Sailing>,
    seen: BTreeMap<usize, Seen>,
    /// The minute of the last look, to tell watching from a jump in time.
    last: Option<u64>,
    /// Whether each service was running at the last look, and since when.
    running: BTreeMap<usize, (bool, f64)>,
}

/// How long a launch lies at a berth before a sailing with this phase: she
/// came in from the other side, whose sailings are half an interval off.
fn layover(phase: u64, minutes: u64) -> u64 {
    let every = sim_core::sailings::EVERY;
    let other = (phase + every / 2) % every;
    let rest = (phase + 4 * every - other - minutes % every) % every;
    // Too short to turn her round: she is the one that came in before.
    if rest < 4 { rest + every } else { rest }
}

impl Fleet {
    pub(crate) fn new(piers: Piers) -> Self {
        Self {
            piers,
            ..Self::default()
        }
    }

    // Sample once per render frame. At high simulation speeds sampling the clock
    // again per figure would put even adjacent riders metres behind the deck.
    pub fn refresh(&mut self, d: &Content, f: &Frame) {
        let now = f.visual_time();
        let every = sim_core::sailings::EVERY;
        let watched = self.last.is_some_and(|m| m <= f.minute && f.minute <= m + 1);
        self.last = Some(f.minute);
        if !watched {
            self.seen.clear();
            self.running.clear();
        }
        self.seen.retain(|_, s| s.key.2 + 2 * every >= f.minute);
        self.live.clear();
        self.ashore.clear();

        // Who belongs to which sailing: where to, the landing minute once
        // she has cast off, and everyone with when they reached the pier.
        type Party = (usize, Option<u64>, Vec<(f64, usize)>);
        let mut parties: BTreeMap<(usize, usize, u64), Party> = BTreeMap::new();
        for (i, p) in f.poses.iter().enumerate() {
            if let Some(id) = Crossing::read(d, f.minute, p) {
                let key = (id.service, id.from, id.start);
                let arrived = match self.seen.get(&i).filter(|s| s.key == key) {
                    Some(s) => s.arrived,
                    // Watched all along and never seen waiting: just come.
                    None if watched && now < id.start as f64 + 1. => id.start as f64,
                    None => f64::NEG_INFINITY,
                };
                let party = parties.entry(key).or_insert((id.to, None, vec![]));
                party.1 = Some(id.end);
                party.2.push((arrived, i));
            } else if let Some((next, sails)) = p.ferry_wait
                && let Some(service) = d.ferry_between(p.room, next)
            {
                let key = (service, p.room, sails);
                let arrived = self
                    .seen
                    .get(&i)
                    .filter(|s| (s.key.0, s.key.1) == (service, p.room))
                    .map_or(p.start as f64, |s| s.arrived.min(p.start as f64));
                self.seen.insert(i, Seen { key, arrived });
                parties.entry(key).or_insert((next, None, vec![])).2.push((arrived, i));
            }
        }

        // The timetable: every sailing a launch is at a berth for or under
        // way on, with the minutes she lies alongside first.
        let mut runs: BTreeMap<(usize, usize, u64), (usize, u64, f32)> = BTreeMap::new();
        for (service, room) in d.rooms.iter().enumerate() {
            if !matches!(room.portal, sim_core::Portal::Ferry)
                || d.district(room.parent) == d.district(service)
            {
                continue;
            }
            let open = f.ferry_availability.iter().find(|(id, _)| *id == service).is_some_and(
                |(_, answer)| {
                    use sim_core::Availability::{Unavailable, Unknown};
                    !matches!(answer, Unavailable(_) | Unknown)
                },
            );
            let since = match self.running.get(&service) {
                Some(&(was, since)) if was == open => since,
                Some(_) => now,
                None => f64::NEG_INFINITY,
            };
            self.running.insert(service, (open, since));
            let fog = f.ferry_fog.iter().find(|x| x.0 == service).map_or(0, |x| x.1);
            let minutes = room.ferry.as_ref().map_or(36, |x| x.minutes) + fog;
            for (from, to, phase) in [(service, room.parent, 0), (room.parent, service, every / 2)] {
                let rest = layover(phase, minutes);
                // The earliest sailing still on the water, then each one
                // after it whose launch has already come in.
                let floor = (f.minute + 1).saturating_sub(minutes);
                let mut start = floor + (phase + every - floor % every) % every;
                while start < f.minute + rest + 1 {
                    let (t, begins) = (start as f64, start as f64 - rest as f64);
                    // She sailed if the service ran when she was due to,
                    // and lies alongside only while it is running.
                    let sailed = if open { t >= since || now < t } else { t < since && now >= t };
                    if now >= begins && now < t + minutes as f64 && sailed {
                        runs.insert((service, from, start), (to, start + minutes, rest as f32));
                    }
                    start += every;
                }
            }
        }

        for (&key, &(to, end, _)) in &runs {
            parties.entry(key).or_insert((to, Some(end), vec![]));
        }
        for ((service, from, start), (to, end, party)) in parties {
            let run = runs.get(&(service, from, start));
            let hull = end.is_some() || run.is_some();
            let end = end.or(run.map(|r| r.1)).unwrap_or(start + 36);
            let id = Crossing { service, from, to, start, end };
            let lane = self
                .lanes
                .entry(service)
                .or_insert_with(|| lane(d, &self.piers, service));
            // Kept at the berth she came in to while somebody is astride.
            let rest = run.map_or(0., |r| r.2);
            let kept = crate::gangway::kept(from)
                .filter(|&(landed, _)| landed + rest as u64 == start)
                .map_or(0., |(_, kept)| kept);
            let mut sailing = Sailing::new(id, lane, now, &self.piers, rest, kept);
            sailing.hull.translation.y = water::surface_height(f.minute);
            if let Some(room) = sailing.moored() {
                sailing.ease_off(crate::gangway::drift(room));
            }
            sailing.embark(d, &self.piers, party, hull);
            if hull {
                self.live.insert(id, sailing);
            } else {
                self.ashore.push(sailing);
            }
        }
    }

    /// Whoever is with a launch or waiting for one, with their place in
    /// the party.
    fn party(&self, i: usize) -> Option<(&Sailing, usize)> {
        self.live
            .values()
            .chain(&self.ashore)
            .find_map(|s| s.riders.iter().position(|&j| i == j).map(|rank| (s, rank)))
    }

    /// Every launch as the fleet has her, for a rehearsal's log.
    pub(crate) fn report(&self) -> String {
        self.live
            .values()
            .map(|s| format!("{}→{} start {} end {} progress {:.2} elapsed {:.2} layover {} kept {:.2} approaching {}", s.id.from, s.id.to, s.id.start, s.id.end, s.progress, s.elapsed, s.layover, s.kept, s.approaching))
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// The launch lying at this landing with her gangway down.
    pub(crate) fn alongside(&self, room: usize) -> Option<Alongside> {
        self.live.values().find(|s| s.moored() == Some(room)).map(|s| {
            let (inner, outer) = s.ramp();
            Alongside { lip: inner - s.dock_side * s.drift, head: outer, away: s.dock_side }
        })
    }

    /// Whoever is on a launch's deck.
    pub fn passenger(&self, i: usize) -> Option<(&Sailing, usize)> {
        self.party(i).filter(|(s, rank)| s.on_board(*rank))
    }

    pub fn pose(&self, d: &Content, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
        self.party(i)
            .map(|(s, rank)| s.rider(d, &self.piers, rank))
    }

    /// How far down onto the wheelhouse bench this rider is, 0 to 1.
    pub(crate) fn seated(&self, i: usize) -> Option<f32> {
        let (s, rank) = self.passenger(i)?;
        s.stay(rank).filter(|(stay, _)| *stay == Stay::Bench).map(|(_, settled)| settled)
    }

    /// Arm pitch for a rider with both hands on the rail.
    pub(crate) fn arm(&self, i: usize, side: f32, now: f32) -> Option<f32> {
        let (s, rank) = self.passenger(i)?;
        let (stay, settled) = s.stay(rank)?;
        (stay == Stay::Rail).then(|| settled * (-0.78 + 0.04 * (now * 0.7 + side + i as f32).sin()))
    }
}

type Part = (Mesh3d, MeshMaterial3d<StandardMaterial>, Transform);
#[derive(Resource)]
pub struct Launch {
    body: Vec<Part>,
    wake: Vec<Part>,
    plank: Part,
    rail: Part,
    crate_model: Part,
}

fn beam(a: Vec3, b: Vec3, width: f32, depth: f32) -> Transform {
    Transform::from_translation(a.midpoint(b))
        .with_rotation(Quat::from_rotation_arc(Vec3::Z, (b - a).normalize()))
        .with_scale(Vec3::new(width, depth, a.distance(b)))
}

fn launch_hull() -> Mesh {
    // Keep full beam beside the boarding gates. The lower chine narrows
    // into the keel at the bow, while the high foredeck sheds spray.
    let sections = [
        (-5.68, 2.49, 1.76, -0.38, DECK - 0.08),
        (-4.2, 2.60, 2.00, -0.82, DECK - 0.08),
        (2.9, 2.60, 1.93, -0.82, DECK - 0.08),
        (4.05, 2.26, 1.40, -0.63, DECK - 0.06),
        (5.32, 1.29, 0.72, -0.24, DECK + 0.06),
        (6.16, 0.14, 0.08, 0.32, DECK + 0.23),
    ]
    .map(|(z, beam, chine, keel, sheer)| {
        [
            [-chine, keel, z],
            [chine, keel, z],
            [beam, sheer, z],
            [-beam, sheer, z],
        ]
    });

    let mut positions = Vec::new();
    let mut quad = |a, b, c, d| positions.extend([a, b, c, a, c, d]);
    let [a, b, c, d] = sections[0];
    quad(d, c, b, a);
    for pair in sections.windows(2) {
        let (aft, fore) = (pair[0], pair[1]);
        for edge in 0..4 {
            let next = (edge + 1) % 4;
            quad(aft[edge], aft[next], fore[next], fore[edge]);
        }
    }
    let [a, b, c, d] = sections[sections.len() - 1];
    quad(a, b, c, d);

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.compute_flat_normals();
    mesh
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let cube = meshes.add(Cuboid::default());
    let ring = meshes.add(Torus::new(0.22, 0.38));
    let hull = meshes.add(launch_hull());
    let mut paints = BTreeMap::new();
    let mut part = |mesh: &Handle<Mesh>, paint, transform| {
        let mat = paints
            .entry(paint)
            .or_insert_with(|| mats.add(crate::style::color(paint)));
        (Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), transform)
    };
    let teal = crate::style::PAINT[2];
    let mut body = vec![part(&hull, teal, Transform::IDENTITY)];
    let mut block = |c, x, y, z, w, h, l| {
        body.push(part(
            &cube,
            c,
            Transform::from_xyz(x, y + DECK, z).with_scale(Vec3::new(w, h, l)),
        ))
    };
    // Open afterdeck, cream wheelhouse, glazed band with window mullions,
    // a red cap and a short stack. Leave gates clear on both sides amidships.
    let cream = crate::style::CREAM;
    let red = crate::style::PAINT[0];
    let dark = 0x243c49;
    block(
        0xb7966c,
        0.,
        -0.1,
        -1.18,
        DECK_WIDTH / WIDTH_SCALE,
        0.2,
        8.95,
    );
    block(cream, 0., 0.52, 2.48, 3.45, 1.04, 2.72);
    block(dark, 0., 1.52, 2.48, 3.35, 0.96, 2.62);
    block(red, 0., 2.1, 2.48, 3.86, 0.22, 3.12);
    block(dark, 0., 2.66, 1.65, 0.58, 0.96, 0.58);
    block(cream, 0., 2.87, 1.65, 0.6, 0.17, 0.6);
    block(cream, 0., 0.9, -5.48, 4.8, 0.09, 0.09);
    for sign in [-1., 1.] {
        for z in [1.17, 2.48, 3.79] {
            block(cream, sign * 1.67, 1.5, z, 0.13, 1., 0.13);
        }
        for z in [1.17, 3.79] {
            block(cream, sign * 0.56, 1.5, z, 0.12, 1., 0.12);
        }
        for z in [-5.48, -3.2, -0.84, 0.84, 2.94] {
            block(cream, sign * 2.36, 0.45, z, 0.09, 0.9, 0.09);
        }
        for (z, len) in [(-3.16, 4.73), (1.89, 2.2)] {
            block(cream, sign * 2.36, 0.9, z, 0.1, 0.1, len);
        }
    }
    // A plank bench with a back, aft of the wheelhouse and clear of its
    // roof so whoever is on it can be seen from above (`BENCH_Z`).
    let seat = crate::furniture::CHAIR_CUSHION - 0.07;
    let bench_z = (BENCH_Z + 0.1) / LENGTH_SCALE;
    let back_z = (BENCH_Z + 0.34) / LENGTH_SCALE;
    block(0x8a6a46, 0., seat - 0.03, bench_z, 3.5 / WIDTH_SCALE, 0.06, 0.46 / LENGTH_SCALE);
    block(0x8a6a46, 0., seat + 0.34, back_z, 3.5 / WIDTH_SCALE, 0.22, 0.05 / LENGTH_SCALE);
    for x in [-1.6, 0., 1.6] {
        block(dark, x / WIDTH_SCALE, (seat - 0.06) / 2., bench_z, 0.08 / WIDTH_SCALE, seat - 0.06, 0.4 / LENGTH_SCALE);
        block(dark, x / WIDTH_SCALE, (seat + 0.45) / 2., back_z, 0.08 / WIDTH_SCALE, seat + 0.45, 0.06 / LENGTH_SCALE);
    }
    // Low coamings separate the cargo bay from the passenger walkway.
    for z in [-5.3, -3.94] {
        block(teal, 0., 0.16, z, 3.85, 0.32, 0.12);
    }
    let mut wake = vec![];
    for s in [-1., 1.] {
        body.push(part(
            &ring,
            0xec692e,
            Transform::from_xyz(2.47 * s, DECK + 0.59, -3.2)
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
        ));
        for z in [-4.8, -1.5, 2.] {
            body.push(part(
                &ring,
                0x212830,
                Transform::from_xyz(2.61 * s, 0.94, z)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            ));
        }
        wake.push(part(
            &cube,
            0xb1d5cf,
            beam(
                Vec3::new(s * 1.9, 0.07, -4.8),
                Vec3::new(s * 3.8, 0.07, -13.),
                0.24,
                0.08,
            ),
        ));
    }

    for (_, _, transform) in body.iter_mut().chain(wake.iter_mut()) {
        let footprint = Vec3::new(WIDTH_SCALE, 1., LENGTH_SCALE);
        transform.translation *= footprint;
        // The hull, deck and fittings use axis-aligned local scales. The
        // angled wake strips and rotated rings keep their own shape.
        if transform.rotation == Quat::IDENTITY {
            transform.scale *= footprint;
        }
    }

    // The separate island service has its own timber landing.
    // The two main port decks are already built by scene::setup.
    for (j, room) in feed.data.rooms.iter().enumerate() {
        let end = pier_head(&feed.data, &feed.fleet.piers, j);
        let (start, direction) = match room.key.as_str() {
            "bay-isle-pier" | "kitt-ferry" => (
                crate::world(feed.data.anchor(j)).with_y(scene::deck_top()),
                Vec3::NEG_X,
            ),
            _ => continue,
        };
        let a = start - Vec3::Y * 0.22;
        let b = end - Vec3::Y * 0.22 + direction * scene::PIER_WIDTH / 2.;
        commands.spawn(part(&cube, 0x937961, beam(a, b, scene::PIER_WIDTH, 0.44)));
        let across = direction.cross(Vec3::Y);
        for x in (0..(a.distance(b) as usize)).step_by(10) {
            for side in [-2.65, 2.65] {
                commands.spawn(part(
                    &cube,
                    0x574639,
                    Transform::from_translation(
                        b - direction * x as f32 - Vec3::Y * 4. + across * side,
                    )
                    .with_scale(Vec3::new(0.5, 8., 0.5)),
                ));
            }
        }
    }
    let plank = part(&cube, 0xd4b583, Transform::default());
    let rail = part(&cube, cream, Transform::default());
    let crate_model = part(&cube, 0x9c693e, Transform::default());
    commands.insert_resource(Launch {
        body,
        wake,
        plank,
        rail,
        crate_model,
    });
}

// Keep the hull entity across docking and departure. Only its fittings
// change at the berth: a lowered gangway in place of the trailing wake.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct Fittings(Option<usize>, usize, u32);

impl Launch {
    fn fit(&self, c: &mut ChildSpawnerCommands, s: &Sailing, loads: usize) {
        if s.moored().is_some() {
            let (a, b) = s.ramp();
            let mut tr = beam(a, b, 1.58, 0.14);
            tr.translation.y -= 0.07;
            let mut plank = self.plank.clone();
            plank.2 = GlobalTransform::from(tr).reparented_to(&GlobalTransform::from(s.hull));
            c.spawn(plank);
            let across = s.dock_side.cross(Vec3::Y);
            for side in [-0.75, 0.75] {
                let edge = across * side;
                let top = edge + Vec3::Y * 0.88;
                let mut rail = self.rail.clone();
                rail.2 = GlobalTransform::from(beam(a + top, b + top, 0.09, 0.09))
                    .reparented_to(&GlobalTransform::from(s.hull));
                c.spawn(rail);
                for end in [a, b] {
                    let mut post = self.rail.clone();
                    post.2 = GlobalTransform::from(
                        Transform::from_translation(end + edge + Vec3::Y * 0.44)
                            .with_scale(Vec3::new(0.09, 0.88, 0.09)),
                    )
                    .reparented_to(&GlobalTransform::from(s.hull));
                    c.spawn(post);
                }
            }
        } else if s.dock().is_none() {
            for part in &self.wake {
                c.spawn(part.clone());
            }
        }
        for index in 0..loads {
            let mut cargo = self.crate_model.clone();
            cargo.2 = Transform::from_xyz(
                (index % 5) as f32 * 0.8 - 1.6,
                DECK + 0.3 + (index / 15) as f32 * 0.6,
                -6.45 - ((index / 5) % 3) as f32 * 0.62,
            )
            .with_scale(Vec3::new(0.72, 0.6, 0.56));
            c.spawn(cargo);
        }
    }
}

fn stowed_loads(s: &Sailing, frame: &Frame) -> usize {
    if !s.loads_stowed() {
        return 0;
    }
    s.riders
        .iter()
        .filter(|&&i| frame.poses[i].load.is_some())
        .count()
}

#[derive(Component)]
pub struct HeldLaunch;

pub fn update(
    mut commands: Commands,
    feed: Res<Feed>,
    model: Res<Launch>,
    mut boats: Query<(Entity, &Crossing, &mut Transform, &Children)>,
    mut fittings: Query<&mut Fittings>,
    mut held: Query<(Entity, &mut Transform), (With<HeldLaunch>, Without<Crossing>)>,
) {
    let launch = &feed.view.ferry_launch;
    if launch.stopped() {
        if held.is_empty() {
            let piers = &feed.fleet.piers;
            let path = lane(&feed.data, piers, launch.berth);
            let point = crate::world(path.sample(1.).0);
            let tangent = point - crate::world(path.sample(1. - 5. / path.length()).0);
            let tr =
                Transform::from_translation(point.with_y(water::surface_height(feed.view.minute)))
                    .with_rotation(Quat::from_rotation_y(tangent.x.atan2(tangent.z)));
            commands
                .spawn((HeldLaunch, tr, Visibility::Inherited))
                .with_children(|children| {
                    for part in &model.body {
                        children.spawn(part.clone());
                    }
                });
        }
        for (_, mut transform) in &mut held {
            transform.translation.y = water::surface_height(feed.view.minute);
        }
    } else {
        for (entity, _) in &mut held {
            commands.entity(entity).despawn();
        }
    }

    for (e, id, mut tr, children) in &mut boats {
        let Some(s) = feed.fleet.live.get(id) else {
            commands.entity(e).despawn();
            continue;
        };
        *tr = s.hull;
        let loads = stowed_loads(s, &feed.view);
        let gear_state = Fittings(
            s.moored(),
            loads,
            s.moored().map_or(0, |_| s.hull.translation.y.to_bits()),
        );
        for child in children.iter() {
            if let Ok(mut gear) = fittings.get_mut(child)
                && *gear != gear_state
            {
                *gear = gear_state;
                commands
                    .entity(child)
                    .despawn_children()
                    .with_children(|c| model.fit(c, s, loads));
            }
        }
    }
    for (id, s) in &feed.fleet.live {
        if boats.iter().any(|(_, old, _, _)| old == id) {
            continue;
        }
        let loads = stowed_loads(s, &feed.view);
        let gear_state = Fittings(
            s.moored(),
            loads,
            s.moored().map_or(0, |_| s.hull.translation.y.to_bits()),
        );
        commands
            .spawn((*id, s.hull, Visibility::Inherited))
            .with_children(|c| {
                for part in &model.body {
                    c.spawn(part.clone());
                }
                c.spawn((gear_state, Transform::default(), Visibility::Inherited))
                    .with_children(|c| model.fit(c, s, loads));
            });
    }
}
