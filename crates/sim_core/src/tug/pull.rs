//! The pull itself: one rope, and up to four people on each end who are
//! each a weight balanced over their own feet.
//!
//! Nothing here is scripted and no dice pick a winner. Each body is the
//! linear inverted pendulum of Pratt's capture point: the weight at `com`
//! moving at `vel` will come to rest over `com + vel / ω`, the ankles can
//! move the point of support only as far as the feet reach, and past that
//! the only way to stay up is to put a foot where the weight is going.
//! To pull, someone has to lean back, and a lean past the heels is held up
//! by the rope. So a team is dragged a step at a time, a grip that gives
//! sits its owner down, and when the losing end stops pulling the winners
//! have nothing left to lean on.
//!
//! The island steps this a minute at a time; the picture steps a copy of
//! the same state between minutes, so what is seen is what is recorded.
use crate::field_game::play::P2;
use serde::{Deserialize, Serialize};

pub const TICKS: u32 = 30;
/// Ticks in one island minute.
pub const MINUTE: u32 = 60 * TICKS;
const SUB: u32 = 4;
const H: f32 = 1. / (TICKS * SUB) as f32;
pub const MOST: usize = 8;
/// How far the rag on the rope has to be dragged to win.
pub const LINE: f32 = 1.6;
/// From the rag to the first pair of hands, and between hands.
pub const FIRST: f32 = 1.7;
pub const SPACING: f32 = 1.3;
/// How far in front of the weight the hands hold the rope.
pub const ARM: f32 = 0.42;
/// Pullers stand alternately either side of the rope.
const LANE: f32 = 0.2;
const G: f32 = 9.81;
const KP: f32 = 4.;
const PAST: f32 = 0.05;
/// Further over than this (as a share of height) nobody gets back.
const TOPPLE: f32 = 0.7;
const STIFF: f32 = 5200.;
const DAMP: f32 = 700.;
const WALK: f32 = 1.45;
/// Taking up the rope and the strain.
const SET: u32 = 3 * TICKS;
const LONGEST: u32 = 45 * TICKS;
/// After a pull: getting up, laughing, laying the rope out again.
const REST: u32 = 20 * TICKS;
/// How long whoever went down is left where they lie.
const LIE: u32 = 4 * TICKS;
/// The time between one "heave" and the next.
const CALL: u32 = 34;

/// What one person brings to the rope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Build {
    /// Kilograms.
    pub mass: f32,
    /// Height of the centre of mass, metres.
    pub height: f32,
    /// How far from the middle of the feet the ankles can hold the weight.
    pub foot: f32,
    /// How much further back a planted tail holds it.
    pub tail: f32,
    /// The longest step, and how long one takes.
    pub stride: f32,
    pub quick: f32,
    /// Legs, back and hands, 0 to 1.
    pub power: f32,
    /// Readiness to let the other end's own weight do the work, 0 to 1.
    pub guile: f32,
    /// Keeping time with the call, 0 to 1.
    pub nerve: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Swing {
    from: P2,
    to: P2,
    t: f32,
    /// Already cut short once: a foot in the air changes its mind once.
    checked: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Man {
    pub on: bool,
    pub side: u8,
    /// Place on the rope, counted from the rag.
    pub place: u8,
    pub build: Build,
    /// The middle of the planted feet, and the weight above them.
    pub feet: P2,
    pub com: P2,
    pub vel: P2,
    swing: Option<Swing>,
    /// How far ahead of the feet they mean their weight to be: negative
    /// is leaning back.
    lean: f32,
    /// Hands on the rope.
    pub grip: bool,
    /// How hard the rope is pulling on them, newtons.
    pub load: f32,
    strain: f32,
    until: u32,
    heave_at: u32,
    /// When they last heaved.
    pub heaved: u32,
    /// What is left in them, 0 to 1.
    pub wind: f32,
    /// When they last went over, and how their weight was moving.
    pub fell: (u32, P2),
    /// When the rope last went through their hands.
    pub slipped: u32,
    pub strolling: bool,
    /// Heading while walking about, radians from +x towards +z.
    pub face: f32,
    order: u8,
}

impl Man {
    /// Where the feet are drawn: mid-step, between the two.
    pub fn root(&self) -> P2 {
        self.swing.map_or(self.feet, |s| {
            let u = (s.t / self.quick()).clamp(0., 1.);
            s.from.lerp(s.to, u * u * (3. - 2. * u))
        })
    }

    pub fn stepping(&self) -> bool {
        self.swing.is_some()
    }

    /// The weight's offset from the feet: the lean as it really is.
    pub fn off(&self) -> P2 {
        self.com - self.root()
    }

    fn quick(&self) -> f32 {
        self.build.quick * (1.35 - 0.35 * self.wind)
    }

    /// Towards the rag: side 0 holds the end at -x.
    pub fn ahead(&self) -> P2 {
        P2::new(if self.side == 0 { 1. } else { -1. }, 0.)
    }

    fn settle(&mut self) {
        self.com = self.feet;
        self.vel = P2::default();
        self.swing = None;
        self.lean = 0.;
        self.load = 0.;
        self.strain = 0.;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    /// The rag was dragged over the line.
    Line,
    /// Time was called with the rag on their side.
    Time,
    /// The other end let go on purpose.
    LetGo,
    /// Nobody was left holding the other end.
    Away,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Happening {
    Pull {
        side: u8,
        how: How,
        ticks: u32,
        /// Who called it, when an end let go.
        caller: Option<u8>,
        score: [u8; 2],
    },
    /// Whoever ended on the ground once the rope went slack, as a bit for
    /// each place on the rope, told once the dust has settled.
    Heap { side: u8, winners: u8, losers: u8 },
    /// Time, and the rag where it started.
    Held,
    Settled { side: Option<u8>, score: [u8; 2] },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stage {
    Idle { since: u32 },
    Set { since: u32 },
    Live { since: u32 },
    Done { since: u32, winner: Option<u8> },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pull {
    pub tick: u32,
    pub men: [Man; MOST],
    pub stage: Stage,
    /// Where the rag on the rope is, and how fast it is going.
    pub mark: f32,
    pub mark_vel: f32,
    pub score: [u8; 2],
    pub pulls: u8,
    /// Enough for today.
    pub over: bool,
    pub said: Option<(u32, Happening)>,
    /// Still waiting to see who else comes: nobody takes the rope up yet.
    pub wait: bool,
    call: [u32; 2],
    heap: bool,
    arrivals: u8,
    rng: u64,
}

fn capped(v: P2, most: f32) -> P2 {
    let l = v.len();
    if l > most { v * (most / l) } else { v }
}

impl Pull {
    pub fn new(seed: u64) -> Self {
        Self {
            tick: 0,
            men: [Man::default(); MOST],
            stage: Stage::Idle { since: 0 },
            mark: 0.,
            mark_vel: 0.,
            score: [0, 0],
            pulls: 0,
            over: false,
            said: None,
            wait: false,
            call: [0, 0],
            heap: false,
            arrivals: 0,
            rng: seed | 1,
        }
    }

    pub fn count(&self, side: u8) -> usize {
        self.men.iter().filter(|m| m.on && m.side == side).count()
    }

    pub fn live(&self) -> bool {
        matches!(self.stage, Stage::Live { .. })
    }

    /// The end a newcomer should take: the one with fewer hands, or the
    /// one that is behind.
    pub fn short_end(&self) -> u8 {
        let (a, b) = (self.count(0), self.count(1));
        u8::from(b < a || b == a && self.score[1] < self.score[0])
    }

    /// Where on the rope a pair of hands holds it, from the rag.
    fn hold(&self, slot: usize) -> f32 {
        let m = &self.men[slot];
        -m.ahead().x * (FIRST + f32::from(m.place) * SPACING)
    }

    /// Where someone stands to hold the rope as it lies.
    pub fn stand(&self, slot: usize) -> P2 {
        let m = &self.men[slot];
        let lane = if m.place % 2 == 0 { LANE } else { -LANE } * m.ahead().x;
        P2::new(self.mark + self.hold(slot) - m.ahead().x * ARM, lane)
    }

    pub fn enter(&mut self, slot: usize, side: u8, build: Build, wind: f32) {
        let place = self.count(side) as u8;
        self.men[slot] = Man { on: true, side, place, build, wind, order: self.arrivals, strolling: true, ..Man::default() };
        self.arrivals += 1;
        // They come up from the path side of the green.
        let from = self.stand(slot) + P2::new(0., 6.);
        let m = &mut self.men[slot];
        m.feet = from;
        m.com = from;
        m.face = -std::f32::consts::FRAC_PI_2;
    }

    pub fn leave(&mut self, slot: usize) {
        let gone = self.men[slot];
        self.men[slot].on = false;
        for m in &mut self.men {
            if m.on && m.side == gone.side && m.place > gone.place {
                m.place -= 1;
            }
        }
        if self.count(gone.side) == 0 && !matches!(self.stage, Stage::Done { .. }) {
            // Nobody on that end: the rope goes down until someone comes.
            self.lay_down();
        }
    }

    fn lay_down(&mut self) {
        for m in &mut self.men {
            m.grip = false;
            m.feet = m.root();
            m.settle();
        }
        self.mark = 0.;
        self.mark_vel = 0.;
        self.stage = Stage::Idle { since: self.tick };
    }

    fn roll(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    fn lying(&self, slot: usize) -> bool {
        self.men[slot].fell.0 > 0 && self.tick < self.men[slot].fell.0 + LIE
    }

    /// Whoever has no hand on the rope walks to their place by it.
    fn stroll(&mut self) {
        let dt = 1. / TICKS as f32;
        let taking = matches!(self.stage, Stage::Set { .. } | Stage::Live { .. });
        for slot in 0..MOST {
            let m = self.men[slot];
            // After the pull everyone on their feet is still finding them.
            if !m.on || m.grip || self.lying(slot) || matches!(self.stage, Stage::Done { .. }) {
                continue;
            }
            let goal = self.stand(slot);
            let m = &mut self.men[slot];
            m.feet = m.root();
            m.settle();
            let gap = goal - m.feet;
            let far = gap.len();
            let want = if far > 0.05 {
                m.feet = m.feet + gap * (WALK * dt / far).min(1.);
                m.strolling = true;
                gap.angle()
            } else {
                m.strolling = false;
                if taking && self.tick >= m.slipped + TICKS {
                    m.grip = true;
                    m.until = 0;
                }
                m.ahead().angle()
            };
            let turn = want - m.face;
            let turn = turn.sin().atan2(turn.cos());
            m.face += turn.clamp(-7. * dt, 7. * dt);
            m.com = m.feet;
        }
    }

    /// One body's balance for `h` seconds under an outside force.
    fn balance(&mut self, slot: usize, force: P2, h: f32) {
        let m = &mut self.men[slot];
        let b = m.build;
        let w2 = G / b.height;
        let w = w2.sqrt();
        let (f, quick) = (m.ahead(), m.quick());
        let p = P2::new(-f.z, f.x);
        let xi = m.com + m.vel * (1. / w);
        let want = m.feet + f * m.lean;
        let raw = xi + (xi - want) * KP - m.feet;
        // Strong legs hold the weight further from the feet, tired ones less.
        let held = if m.swing.is_some() { 0.65 } else { 1. } * (0.75 + 0.5 * b.power) * (0.55 + 0.45 * m.wind);
        // A planted tail is a third foot: an anchor for whoever is hauling,
        // a prop for whoever has nothing else holding them up.
        let (prop, dug) = if m.grip { (0., 0.6 * b.tail) } else { (b.tail, 0.) };
        let along = raw.dot(f).clamp(-(b.foot + prop) * held, (b.foot + dug) * held);
        let across = raw.dot(p).clamp(-b.foot * held, b.foot * held);
        let cop = m.feet + f * along + p * across;
        let acc = (m.com - cop) * w2 + force * (1. / b.mass);
        m.vel = m.vel + acc * h;
        m.com = m.com + m.vel * h;
        // Where a foot put down now should land: where the weight will be.
        let grow = ((w * quick).exp() - 1.) * 0.55;
        let err = xi - f * m.lean - m.feet;
        let land = xi + capped((xi - cop) * grow, 0.6) - f * m.lean + err.unit() * PAST;
        // Backwards nobody steps as far as forwards.
        let reach = |from: P2, to: P2| {
            let most = if (to - from).dot(f) >= 0. { b.stride } else { b.stride * 0.6 };
            from + capped(to - from, most)
        };
        if let Some(s) = &mut m.swing {
            s.t += h;
            if s.t >= quick {
                m.feet = s.to;
                m.swing = None;
            } else if !s.checked && s.t > 0.4 * quick && (land - s.to).len() > 0.32 {
                // Checked mid-stride: the foot comes down short and goes
                // again from there.
                let here = s.from.lerp(s.to, s.t / quick);
                m.feet = here;
                m.swing = Some(Swing { from: here, to: reach(here, land), t: 0.3 * quick, checked: true });
            }
        } else if err.len() > b.foot * 1.15 {
            let to = reach(m.feet, land);
            if (to - m.feet).len() > 0.03 {
                m.swing = Some(Swing { from: m.feet, to, t: 0., checked: false });
            }
        }
    }

    /// Everything at once, off both legs, on the call.
    fn heave(&mut self, slot: usize) {
        let m = &mut self.men[slot];
        let dv = m.ahead() * -(0.3 + 0.4 * m.build.power) * (0.6 + 0.4 * m.wind);
        m.vel = m.vel + dv;
        // The feet stay in front of the weight: that is the point of it.
        let from = m.root();
        let to = from + capped(m.com + m.vel * (0.45 * m.quick()) - from, 0.4);
        m.feet = from;
        m.swing = Some(Swing { from, to, t: 0., checked: false });
        m.wind = (m.wind - 0.025).max(0.);
        m.heaved = self.tick;
    }

    /// One slice of everyone on the rope.
    fn haul(&mut self) {
        // The rope does not stretch and cannot push: the rag sits where
        // the hands that are really pulling let it.
        let hand = |m: &Man| m.com.x + m.ahead().x * ARM;
        let mut taut = [false; MOST];
        for (slot, m) in self.men.iter().enumerate() {
            taut[slot] = m.on && m.grip;
        }
        let mut mark = self.mark;
        for _ in 0..3 {
            let (mut sum, mut n) = (0., 0.);
            for slot in 0..MOST {
                if taut[slot] {
                    sum += hand(&self.men[slot]) - self.hold(slot);
                    n += 1.;
                }
            }
            if n == 0. {
                break;
            }
            mark = sum / n;
            for slot in 0..MOST {
                let m = &self.men[slot];
                if taut[slot] && (mark + self.hold(slot) - hand(m)) * m.ahead().x < 0. {
                    taut[slot] = false;
                }
            }
        }
        self.mark_vel = (mark - self.mark) / H;
        self.mark = mark;
        for slot in 0..MOST {
            if !self.men[slot].on {
                continue;
            }
            let hold = self.hold(slot);
            let m = &mut self.men[slot];
            if !m.grip {
                // Still finding their feet, or on their way back.
                continue;
            }
            let toward = m.ahead().x;
            let stretch = (mark + hold - hand(m)) * toward;
            let pull = if taut[slot] {
                (STIFF * stretch + DAMP * (self.mark_vel - m.vel.x) * toward).clamp(0., 1500.)
            } else {
                0.
            };
            m.load = pull;
            // Hands only hold so much, for so long.
            let most = (300. + 380. * m.build.power) * (0.55 + 0.45 * m.wind);
            m.strain = if pull > most { m.strain + H } else { (m.strain - H).max(0.) };
            let spent = (0.012 + 0.00007 * pull + 0.06 * m.lean.abs()) / (0.7 + 0.6 * m.build.power);
            m.wind = (m.wind - H * spent).max(0.);
            let lane = if m.place % 2 == 0 { LANE } else { -LANE } * toward;
            let force = P2::new(toward * pull, (lane - m.com.z) * 400. - m.vel.z * 120.);
            if m.strain > 0.22 {
                // The rope goes through their hands.
                m.grip = false;
                m.slipped = self.tick;
                m.strain = 0.;
                m.load = 0.;
                m.lean = 0.;
            }
            self.balance(slot, force, H);
        }
    }

    /// What each of them does about it, a few times a second.
    fn decide(&mut self, slot: usize) {
        let r = self.roll();
        let m = &mut self.men[slot];
        let b = m.build;
        let deepest = (0.3 + 0.12 * b.power) * (0.5 + 0.5 * m.wind);
        // As far back as what they feel in the rope will hold, and a
        // little more: that little is the pull.
        let held = m.load / (b.mass * G / b.height);
        m.lean = -(held + 0.13).clamp(0.12, deepest);
        m.until = self.tick + 6 + (r * 4.) as u32;
    }

    fn drop_man(&mut self, slot: usize) {
        let m = &mut self.men[slot];
        let way = m.off().unit();
        m.fell = (self.tick, m.vel + way * 1.2);
        m.feet = m.root();
        m.grip = false;
        m.settle();
    }

    fn fallen(&self, slot: usize) -> bool {
        let m = &self.men[slot];
        m.on && m.off().len() > TOPPLE * m.build.height
    }

    fn finish(&mut self, since: u32, winner: Option<u8>, how: How, caller: Option<u8>) -> Happening {
        if let Some(side) = winner {
            self.score[side as usize] += 1;
        }
        self.pulls += 1;
        self.heap = false;
        // The whistle: the losing end stops pulling, and whoever was
        // leaning on the rope has nothing to lean on.
        for m in &mut self.men {
            m.grip = false;
            m.lean = 0.;
            m.load = 0.;
        }
        self.stage = Stage::Done { since: self.tick, winner };
        let h = match winner {
            Some(side) => Happening::Pull { side, how, ticks: self.tick - since, caller, score: self.score },
            None => Happening::Held,
        };
        self.said = Some((self.tick, h));
        h
    }

    pub fn step(&mut self) -> Option<Happening> {
        self.tick += 1;
        let mut told = None;
        self.stroll();
        match self.stage {
            Stage::Idle { since } => {
                let ready = (0..MOST).all(|s| !self.men[s].on || !self.men[s].strolling && !self.lying(s));
                if !self.over
                    && !self.wait
                    && self.count(0) > 0
                    && self.count(1) > 0
                    && (ready || self.tick - since > 15 * TICKS)
                {
                    self.mark = 0.;
                    for slot in 0..MOST {
                        if self.men[slot].on {
                            let at = self.stand(slot);
                            let m = &mut self.men[slot];
                            m.feet = at;
                            m.settle();
                            m.grip = true;
                            m.strolling = false;
                            m.lean = -0.1;
                            m.until = u32::MAX;
                            m.fell = (0, P2::default());
                        }
                    }
                    self.stage = Stage::Set { since: self.tick };
                }
            }
            Stage::Set { since } => {
                for _ in 0..SUB {
                    self.haul();
                }
                if self.tick - since >= SET {
                    self.stage = Stage::Live { since: self.tick };
                    for side in 0..2 {
                        self.call[side] = self.tick + 8 + (self.roll() * 14.) as u32;
                    }
                    for m in &mut self.men {
                        m.until = 0;
                    }
                }
            }
            Stage::Live { since } => {
                // Each end heaves on its own call, as near together as
                // each of them manages.
                for side in 0..2u8 {
                    if self.tick >= self.call[side as usize] {
                        self.call[side as usize] = self.tick + CALL + (self.roll() * 8.) as u32;
                        for slot in 0..MOST {
                            let late = (self.roll() * 3.) as u32;
                            let m = &mut self.men[slot];
                            if m.on && m.side == side && m.grip {
                                m.heave_at = self.tick + ((1. - m.build.nerve) * 6.) as u32 + late;
                            }
                        }
                    }
                }
                for slot in 0..MOST {
                    let m = self.men[slot];
                    if !m.on || !m.grip {
                        continue;
                    }
                    if self.tick >= m.until {
                        self.decide(slot);
                    }
                    if self.tick == m.heave_at && m.wind > 0.2 && !m.stepping() {
                        self.heave(slot);
                    }
                }
                // An end that is nearly lost, with someone sly at the
                // front of it, may decide the other end can have the rope.
                let mut let_go = None;
                for side in 0..2u8 {
                    let toward = if side == 0 { -1. } else { 1. };
                    let losing = -self.mark * toward;
                    let Some(front) = (0..MOST).find(|&s| {
                        let m = &self.men[s];
                        m.on && m.side == side && m.place == 0 && m.grip
                    }) else {
                        continue;
                    };
                    let guile = self.men[front].build.guile;
                    if losing > 0.6 * LINE && self.mark_vel * toward < 0. && guile > 0.5 && self.roll() < 0.012 * guile {
                        let_go = Some((side, front as u8));
                    }
                }
                let mut out = None;
                for _ in 0..SUB {
                    self.haul();
                    for slot in 0..MOST {
                        if self.fallen(slot) {
                            self.drop_man(slot);
                        }
                    }
                    let holding = |side: u8| self.men.iter().any(|m| m.on && m.side == side && m.grip);
                    out = if self.mark <= -LINE {
                        Some((0, How::Line))
                    } else if self.mark >= LINE {
                        Some((1, How::Line))
                    } else if !holding(0) && !holding(1) {
                        // Both ends on the ground: whoever has the rag.
                        Some((u8::from(self.mark > 0.), How::Away))
                    } else {
                        None
                    };
                    if out.is_some() {
                        break;
                    }
                }
                if let Some((side, front)) = let_go.filter(|_| out.is_none()) {
                    told = Some(self.finish(since, Some(1 - side), How::LetGo, Some(front)));
                } else if let Some((side, how)) = out {
                    told = Some(self.finish(since, Some(side), how, None));
                } else if self.tick - since >= LONGEST {
                    let winner = (self.mark.abs() > 0.25).then(|| u8::from(self.mark > 0.));
                    told = Some(self.finish(since, winner, How::Time, None));
                }
            }
            Stage::Done { since, winner } => {
                // Everyone still on their feet finds them, on their own.
                for slot in 0..MOST {
                    if !self.men[slot].on || self.men[slot].fell.0 >= since {
                        continue;
                    }
                    for _ in 0..SUB {
                        self.balance(slot, P2::default(), H);
                    }
                    if self.fallen(slot) {
                        self.drop_man(slot);
                    }
                }
                // Once the dust has settled: who ended on the ground.
                if !self.heap && self.tick - since == 3 * TICKS {
                    self.heap = true;
                    let (mut winners, mut losers) = (0u8, 0u8);
                    for m in &self.men {
                        if m.on && m.fell.0 + 2 * TICKS >= since && m.fell.0 > 0 {
                            if m.side == winner.unwrap_or(0) {
                                winners |= 1 << m.place;
                            } else {
                                losers |= 1 << m.place;
                            }
                        }
                    }
                    if winners | losers != 0 {
                        let h = Happening::Heap { side: winner.unwrap_or(0), winners, losers };
                        self.said = Some((self.tick, h));
                        told = Some(h);
                    }
                }
                if self.tick - since >= REST {
                    self.lay_down();
                    // First to two, or three pulls.
                    if self.score.contains(&2) || self.pulls >= 3 {
                        self.over = true;
                        let [a, b] = self.score;
                        let side = (a != b).then(|| u8::from(b > a));
                        let h = Happening::Settled { side, score: self.score };
                        self.said = Some((self.tick, h));
                        told = Some(h);
                    }
                }
            }
        }
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(mass: f32, power: f32) -> Build {
        Build { mass, height: 1., foot: 0.1, tail: 0., stride: 0.8, quick: 0.3, power, guile: 0.3, nerve: 0.5 }
    }

    struct Told {
        side: Option<u8>,
        how: How,
        ticks: u32,
        heap: (u32, u32),
    }

    /// One pull between two ends.
    fn pull(seed: u64, ends: [&[Build]; 2]) -> Told {
        let mut rope = Pull::new(seed);
        let mut slot = 0;
        for (side, end) in ends.into_iter().enumerate() {
            for &b in end {
                rope.enter(slot, side as u8, b, 1.);
                slot += 1;
            }
        }
        let mut told = None;
        for _ in 0..3 * MINUTE {
            match rope.step() {
                Some(Happening::Pull { side, how, ticks, .. }) => {
                    told = Some(Told { side: Some(side), how, ticks, heap: (0, 0) });
                }
                Some(Happening::Held) => told = Some(Told { side: None, how: How::Time, ticks: LONGEST, heap: (0, 0) }),
                Some(Happening::Heap { winners, losers, .. }) => {
                    told.as_mut().unwrap().heap = (winners.count_ones(), losers.count_ones());
                }
                _ => {}
            }
            if told.is_some() && matches!(rope.stage, Stage::Idle { .. }) {
                break;
            }
        }
        told.expect("a pull inside three minutes")
    }

    #[test]
    fn even_ends_pull_to_the_line_and_somebody_sits_down() {
        let plain = body(72., 0.5);
        let mut wins = [0; 2];
        let (mut held, mut line, mut sat, mut faced, mut ticks) = (0, 0, 0, 0, Vec::new());
        for seed in 1..=120u64 {
            let t = pull(seed * 7919, [&[plain, plain], &[plain, plain]]);
            match t.side {
                Some(side) => wins[side as usize] += 1,
                None => held += 1,
            }
            line += usize::from(t.how == How::Line);
            sat += usize::from(t.heap.0 > 0);
            faced += usize::from(t.heap.1 > 0);
            ticks.push(t.ticks);
        }
        ticks.sort();
        let secs = |i: usize| ticks[i] as f32 / TICKS as f32;
        println!(
            "even: wins {wins:?} held {held} line {line} winners sat {sat} losers down {faced} seconds {:.1}/{:.1}/{:.1}",
            secs(12),
            secs(60),
            secs(108)
        );
        assert!(wins[0] > 35 && wins[1] > 35, "{wins:?}");
        assert!(held < 20 && line > 70);
        // The slack rope sits winners down often, and not every time.
        assert!((25..=110).contains(&sat), "{sat}");
        assert!((6. ..35.).contains(&secs(60)), "{}", secs(60));
    }

    fn share(a: &[Build], b: &[Build]) -> f32 {
        let (mut won, mut all) = (0, 0);
        for seed in 1..=80u64 {
            let swap = seed % 2 == 0;
            let t = if swap { pull(seed * 104729, [b, a]) } else { pull(seed * 104729, [a, b]) };
            if let Some(side) = t.side {
                all += 1;
                won += usize::from((side == 0) != swap);
            }
        }
        won as f32 / all.max(1) as f32
    }

    #[test]
    fn weight_strength_and_numbers_tell_and_none_is_certain() {
        let plain = body(72., 0.5);
        let heavy = share(&[body(90., 0.5), plain], &[plain, plain]);
        let strong = share(&[body(72., 0.95), plain], &[plain, plain]);
        let tailed = share(&[Build { tail: 0.07, ..plain }; 2], &[plain, plain]);
        let outnumbered = share(&[plain], &[plain, plain]);
        let big_one = share(&[body(100., 0.8)], &[body(52., 0.5), body(52., 0.5)]);
        println!("heavy {heavy:.2} strong {strong:.2} tailed {tailed:.2} one-against-two {outnumbered:.2} big-one {big_one:.2}");
        assert!((0.6..0.98).contains(&heavy), "{heavy}");
        assert!((0.55..0.98).contains(&strong), "{strong}");
        assert!(tailed > 0.5, "{tailed}");
        assert!(outnumbered < 0.2, "{outnumbered}");
        assert!((0.15..0.95).contains(&big_one), "{big_one}");
    }

    #[test]
    fn first_to_two_and_latecomers_take_the_short_end() {
        let plain = body(72., 0.5);
        let mut rope = Pull::new(3);
        rope.enter(0, 0, plain, 1.);
        rope.enter(1, 1, plain, 1.);
        assert_eq!(rope.short_end(), 0);
        rope.enter(2, 0, plain, 1.);
        assert_eq!(rope.short_end(), 1);
        let mut pulls = 0;
        let mut settled = None;
        for _ in 0..8 * MINUTE {
            match rope.step() {
                Some(Happening::Pull { .. } | Happening::Held) => pulls += 1,
                Some(Happening::Settled { side, score }) => {
                    settled = Some((side, score));
                    break;
                }
                _ => {}
            }
        }
        let (side, score) = settled.expect("settled inside eight minutes");
        assert!((2..=3).contains(&pulls), "{pulls}");
        assert_eq!(side.map(|s| score[s as usize] > score[1 - s as usize]), side.map(|_| true));
        assert!(rope.over);
        // Nothing more happens once it is settled.
        for _ in 0..MINUTE {
            assert!(rope.step().is_none());
        }
    }

    #[test]
    fn the_same_rope_steps_the_same_way_and_survives_a_save() {
        let run = |n: u32| {
            let mut rope = Pull::new(5);
            rope.enter(0, 0, body(70., 0.6), 1.);
            rope.enter(1, 1, body(80., 0.4), 0.8);
            rope.enter(2, 1, body(60., 0.5), 0.9);
            for _ in 0..n {
                rope.step();
            }
            rope
        };
        #[derive(Serialize, Deserialize)]
        struct Wrap {
            rope: Pull,
        }
        let half = run(500);
        let saved = toml::to_string(&Wrap { rope: half }).unwrap();
        let mut back = toml::from_str::<Wrap>(&saved).unwrap().rope;
        assert_eq!(back, half);
        for _ in 0..500 {
            back.step();
        }
        assert_eq!(back, run(1000));
    }

    #[test]
    fn an_end_walking_off_lays_the_rope_down_without_a_result() {
        let plain = body(72., 0.5);
        let mut rope = Pull::new(9);
        rope.enter(0, 0, plain, 1.);
        rope.enter(1, 1, plain, 1.);
        while !rope.live() {
            rope.step();
        }
        rope.leave(1);
        assert!(matches!(rope.stage, Stage::Idle { .. }));
        for _ in 0..MINUTE {
            assert!(rope.step().is_none());
        }
        assert_eq!(rope.pulls, 0);
    }
}
