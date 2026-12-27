//! The rope itself: two people at a time trying to put each other out of a
//! circle of old hawser, or off their feet. Nothing is rolled for.
//!
//! Each body is a weight on a pole over its feet. Leaning is the only way
//! to push: the weight goes out past the feet and whatever is in front has
//! to hold it up. So somebody driving hard is resting on the other body,
//! and when that body steps out of the way the weight is still going. A
//! foot has to land under it in time, and it does or it does not. Stepping
//! back from a push the lean cannot hold, a shove that rocks the shover,
//! being turned at the rope: all of it is the same rule, and the
//! difference between people is weight, legs, wind and temper.
//!
//! The island steps this a minute at a time; the picture steps a copy of
//! the same state between minutes, so what is seen is what is recorded.
pub use crate::field_game::play::P2;
use serde::{Deserialize, Serialize};

pub const TICKS: u32 = 30;
/// Ticks in one island minute.
pub const MINUTE: u32 = 60 * TICKS;
const DT: f32 = 1. / TICKS as f32;
/// The rope, from the middle to its inner edge.
pub const RADIUS: f32 = 1.85;
/// Places round the rope, the two in it included.
pub const MOST: usize = 8;
/// Where those waiting stand, from the middle.
pub const RINGSIDE: f32 = RADIUS + 1.15;
/// Where the two set themselves before the off.
const MARK: f32 = 0.7;
const G: f32 = 9.81;
const OMEGA2: f32 = G / 0.95;
const OMEGA: f32 = 3.2135;
/// Weight this far from the feet is not coming back.
pub const TOPPLE: f32 = 0.6;
/// The same, to either side.
const SIDEWAYS: f32 = 0.44;
/// Faster than this over the rope and it trips them, m/s.
const TRIP: f32 = 1.05;
/// The closest two chests come.
const CHEST: f32 = 0.38;
/// Arms as a spring between the two, N/m, and what they take off a clash.
const STIFF: f32 = 2200.;
const DAMP: f32 = 520.;
/// How much of where the weight is going a foot gets to in one step.
const CATCH: f32 = 0.5;
/// What sand gives a foot before it slides, as a share of weight.
const GRIP: f32 = 0.8;
const STROLL: f32 = 1.35;
/// Arms: let go, locked and thrown out straight.
const LOCKED: f32 = 0.24;
const THROWN: f32 = 0.46;
/// A bout nobody has settled by now is given up by whoever is more spent.
const LONGEST: u32 = 40 * TICKS;

fn perp(p: P2) -> P2 {
    P2::new(-p.z, p.x)
}

fn capped(p: P2, most: f32) -> P2 {
    let l = p.len();
    if l > most { p * (most / l) } else { p }
}

fn roll(rng: &mut u64) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    (*rng >> 40) as f32 / (1u64 << 24) as f32
}

/// What one person brings into the rope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    /// Kilograms.
    pub mass: f32,
    /// The hardest push their legs can hold, newtons.
    pub power: f32,
    /// How fast a foot gets to where it is needed, m/s.
    pub quick: f32,
    /// Readiness to go forward, 0 to 1.
    pub nerve: f32,
    /// Readiness to not be there, 0 to 1.
    pub guile: f32,
    /// What is left in them, 0 to 1, and how slowly it goes.
    pub wind: f32,
    pub lungs: f32,
    /// A heavy tail behind is something to sit back on.
    pub tail: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Plan {
    /// Walking to the mark, or standing.
    #[default]
    Walk,
    /// Weight forward into the other.
    Drive,
    /// Leaning only as hard as they are leant on.
    Brace,
    /// Both arms thrown out.
    Shove,
    /// Letting go and stepping off the line.
    Slip,
    /// Working round, away from the rope.
    Circle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Man {
    pub slot: u8,
    /// The middle of the feet, and the weight over them, from the middle
    /// of the rope.
    pub feet: P2,
    pub com: P2,
    pub vel: P2,
    /// Heading, radians from +x towards +z.
    pub face: f32,
    /// How far the hands are out from the chest.
    pub arm: f32,
    pub frame: Frame,
    pub plan: Plan,
    /// The tick the plan was made, and the one it is thought about again.
    pub since: u32,
    until: u32,
    /// Which hand they are slipping or circling to, and when they last slipped.
    side: f32,
    slipped: u32,
    /// How much of what they have goes into a drive, 0 to 1.
    effort: f32,
    /// What they feel coming through the arms, smoothed.
    felt: f32,
    pub down: bool,
    /// How fast the weight was going when they went over.
    pub fell: P2,
    /// Feet moving this tick, for the picture.
    pub stepping: bool,
}

impl Man {
    pub fn lean(&self) -> P2 {
        self.com - self.feet
    }

    fn heading(&self) -> P2 {
        P2::new(self.face.cos(), self.face.sin())
    }

    fn most(&self) -> f32 {
        (self.frame.power * (0.3 + 0.7 * self.frame.wind)).min(GRIP * self.frame.mass * G)
    }

    fn pace(&self) -> f32 {
        self.frame.quick * (0.35 + 0.65 * self.frame.wind)
    }

    fn turn_to(&mut self, to: P2, rate: f32) {
        if to.len() < 1e-4 {
            return;
        }
        let turn = to.angle() - self.face;
        let turn = turn.sin().atan2(turn.cos());
        self.face += turn.clamp(-rate * DT, rate * DT);
    }

    /// Walk the feet toward a spot, weight over them. True once there.
    fn walk(&mut self, to: P2, speed: f32) -> bool {
        let d = to - self.feet;
        let step = speed * DT;
        self.stepping = d.len() > 0.03;
        if d.len() <= step {
            self.feet = to;
        } else {
            self.feet = self.feet + d.unit() * step;
            self.turn_to(d, 7.);
        }
        self.com = self.feet;
        self.vel = P2::default();
        !self.stepping
    }

    /// One tick of a body on its feet: the weight falls away from the feet,
    /// is pushed by `force`, and the feet go after where it will come to
    /// rest, less the lean that is wanted.
    fn balance(&mut self, force: P2, wanted: P2) {
        if self.down {
            self.stepping = false;
            return;
        }
        let lean = self.lean();
        let acc = lean * OMEGA2 + force * (1. / self.frame.mass) - self.vel * 0.9;
        self.vel = self.vel + acc * DT;
        self.com = self.com + self.vel * DT;
        let target = self.com + self.vel * (CATCH / OMEGA) - wanted;
        // How soon a foot answers: quick legs sooner, spent legs later.
        let answer = (4.4 + 0.9 * self.frame.quick) * (0.45 + 0.55 * self.frame.wind);
        let go = capped((target - self.feet) * (answer * DT), self.pace() * DT);
        self.stepping = go.len() > 0.35 * DT;
        self.feet = self.feet + go;
        let lean = self.lean();
        // Feet are set one before the other: there is less to stand on
        // to either side than fore and aft.
        let along = lean.unit().dot(self.heading());
        let limit = SIDEWAYS + (TOPPLE - SIDEWAYS) * along * along
            + if along < 0. && self.frame.tail { 0.1 * along * along } else { 0. };
        if lean.len() > limit {
            self.down = true;
            self.fell = self.vel;
            self.stepping = false;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    /// Pushed over the rope.
    Out,
    /// Put on the ground.
    Down,
    /// Went over the rope or onto the ground with nobody touching them.
    Missed,
    /// Stepped back with a paw up.
    Gave,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stage {
    /// Walking to the marks.
    Enter,
    /// Crouched at the marks.
    Set { since: u32 },
    Fight { since: u32 },
    Over { winner: u8, how: How, since: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bout {
    pub tick: u32,
    pub men: [Man; 2],
    pub stage: Stage,
    /// What is going through the arms now, newtons.
    pub press: f32,
    /// The tick they last had hold of one another.
    touched: u32,
}

impl Bout {
    fn new(a: (u8, P2, Frame), b: (u8, P2, Frame)) -> Self {
        let man = |(slot, at, frame): (u8, P2, Frame), other: P2| Man {
            slot,
            feet: at,
            com: at,
            face: (other - at).angle(),
            frame,
            ..Man::default()
        };
        Self {
            tick: 0,
            men: [man(a, b.1), man(b, a.1)],
            stage: Stage::Enter,
            press: 0.,
            touched: 0,
        }
    }

    pub fn fighting(&self) -> bool {
        matches!(self.stage, Stage::Fight { .. })
    }

    /// Whether everything this bout had to show has been shown.
    fn done(&self) -> bool {
        match self.stage {
            Stage::Over { winner, how, since } => {
                let loser = &self.men[1 - winner as usize];
                let long = if loser.down || how == How::Down { 6.2 } else { 3.4 };
                self.tick - since >= (long * TICKS as f32) as u32
            }
            _ => false,
        }
    }

    fn step(&mut self, rng: &mut u64) -> Option<(u8, How)> {
        self.tick += 1;
        match self.stage {
            Stage::Enter => {
                let [a, b] = self.men;
                // Each takes the mark on their own side of the middle.
                let axis = (a.feet - b.feet).unit();
                let axis = if axis.len() < 0.5 { P2::new(1., 0.) } else { axis };
                let there_a = self.men[0].walk(axis * MARK, STROLL);
                let there_b = self.men[1].walk(axis * -MARK, STROLL);
                if there_a && there_b || self.tick > 9 * TICKS {
                    self.stage = Stage::Set { since: self.tick };
                }
                None
            }
            Stage::Set { since } => {
                for i in 0..2 {
                    let other = self.men[1 - i].feet;
                    let me = &mut self.men[i];
                    me.stepping = false;
                    me.turn_to(other - me.feet, 6.);
                }
                // Whoever has more nerve goes first, and not by much.
                let wait = (1.3 * TICKS as f32) as u32;
                if self.tick - since >= wait {
                    self.stage = Stage::Fight { since: self.tick };
                    for i in 0..2 {
                        let me = &mut self.men[i];
                        me.plan = if me.frame.nerve + 0.5 * roll(rng) > 0.45 { Plan::Drive } else { Plan::Brace };
                        me.effort = 0.55 + 0.45 * roll(rng);
                        me.since = self.tick;
                        me.until = self.tick + 6 + (roll(rng) * 10.) as u32;
                        me.arm = LOCKED;
                    }
                }
                None
            }
            Stage::Fight { since } => self.fight(rng, since),
            Stage::Over { winner, since, .. } => {
                let w = winner as usize;
                let loser = self.men[1 - w];
                // Whatever was going on in each of them plays out.
                for i in 0..2 {
                    let me = &mut self.men[i];
                    me.arm += (0. - me.arm).clamp(-2. * DT, 2. * DT);
                    if i == w && self.tick - since > TICKS && loser.down {
                        // Over to them with a hand out.
                        let gap = loser.com - me.feet;
                        if gap.len() > 0.95 && me.lean().len() < 0.1 {
                            let to = me.feet + gap.unit() * (gap.len() - 0.9);
                            me.walk(to, STROLL * 0.8);
                        } else {
                            me.balance(P2::default(), P2::default());
                            me.turn_to(gap, 5.);
                        }
                    } else {
                        me.balance(P2::default(), P2::default());
                    }
                }
                None
            }
        }
    }

    fn fight(&mut self, rng: &mut u64, since: u32) -> Option<(u8, How)> {
        let [a, b] = self.men;
        let gap = b.com - a.com;
        let dist = gap.len().max(1e-3);
        let n = gap * (1. / dist);
        let rest = CHEST + a.arm + b.arm;
        let mut press = 0.;
        if dist < rest {
            press = STIFF * (rest - dist) + DAMP * (a.vel - b.vel).dot(n);
        }
        if dist < CHEST {
            press += 9000. * (CHEST - dist);
        }
        let press = press.clamp(0., 1500.);
        self.press = press;
        if press > 1. {
            self.touched = self.tick;
        }
        let late = self.tick - since > 16 * TICKS;
        for i in 0..2 {
            let toward = if i == 0 { n } else { n * -1. };
            if self.tick >= self.men[i].until {
                self.think(i, rng, toward, dist);
            }
            let me = &mut self.men[i];
            // What they are leaning on is believed in for a moment after it has gone.
            me.felt += (press - me.felt) * if press > me.felt { 0.2 } else { 0.085 };
            // Weight that is committed does not turn.
            let free = 1. - 0.55 * (me.lean().len() / 0.4).min(1.);
            me.turn_to(toward, (3.2 + me.frame.quick * 0.5) * free);
            let aim = me.heading();
            // Nobody digs in while their feet are going backwards.
            let going_back = ((-me.vel.dot(toward) - 0.08) / 0.25).clamp(0., 1.);
            let most = me.most() * (1. - 0.3 * going_back);
            let hold = |newtons: f32| aim * (newtons / (me.frame.mass * OMEGA2));
            let side = perp(toward) * me.side;
            // Lean enough to change speed, not to keep falling.
            let moving = |want: P2, vel: P2| capped((want - vel) * (0.6 / OMEGA), 0.16);
            let age = self.tick - me.since;
            let (reach, wanted, cost) = match me.plan {
                Plan::Walk => (0., P2::default(), 0.),
                // They lean as hard as they mean to only once there is
                // something there to lean on, and go on leaning for a
                // moment after it has gone.
                Plan::Drive => (
                    LOCKED,
                    hold((me.effort * most).min(me.felt * 1.5 + 70.)) + moving(aim * 0.8, me.vel),
                    0.0006 * me.effort * me.effort * me.effort,
                ),
                Plan::Brace => (LOCKED + 0.02, hold((me.felt * 0.94).min(most)), 0.0002),
                Plan::Shove => (
                    if age < 6 { THROWN } else { LOCKED },
                    hold(0.7 * most),
                    if age < 6 { 0.002 } else { 0.0003 },
                ),
                Plan::Slip => (0., moving(side * me.pace() * 0.8, me.vel), 0.0009),
                Plan::Circle => (
                    LOCKED,
                    hold((me.felt * 0.7).min(most)) + moving(side * 1.1, me.vel),
                    0.0005,
                ),
            };
            let rate = if me.plan == Plan::Shove && age < 6 { 3.4 } else { 2.6 };
            me.arm += (reach - me.arm).clamp(-rate * DT, rate * DT);
            let drain = (0.0001 + cost) * if late { 2.6 } else { 1. } / me.frame.lungs.max(0.3);
            me.frame.wind = (me.frame.wind - drain).max(0.05);
            // Nobody means to lean further than they could stand.
            me.balance(toward * -press, capped(wanted, 0.43));
        }
        // The rope is as thick as a wrist: going over it at any speed
        // catches a heel.
        for m in &mut self.men {
            if !m.down && m.feet.len() > RADIUS && m.vel.len() > TRIP {
                m.down = true;
                m.fell = m.vel;
            }
        }
        // Who is out, who is down.
        let gone = |m: &Man| {
            let over = m.feet.len() - RADIUS;
            if m.down { 1. + m.lean().len() } else if over > 0. { over } else { -1. }
        };
        let (ga, gb) = (gone(&self.men[0]), gone(&self.men[1]));
        let loser = match (ga > 0., gb > 0.) {
            (true, true) => usize::from(gb > ga),
            (true, false) => 0,
            (false, true) => 1,
            _ => {
                if self.tick - since < LONGEST {
                    return None;
                }
                // Whoever is more spent, or nearer the rope, has had enough.
                let [a, b] = self.men;
                let left = |m: &Man| m.frame.wind - 0.1 * m.feet.len();
                let spent = usize::from(left(&b) < left(&a));
                return Some(self.over(1 - spent, How::Gave));
            }
        };
        let alone = self.tick - self.touched > 12;
        let how = match (alone, self.men[loser].down) {
            (true, _) => How::Missed,
            (_, true) => How::Down,
            _ => How::Out,
        };
        Some(self.over(1 - loser, how))
    }

    fn over(&mut self, winner: usize, how: How) -> (u8, How) {
        self.stage = Stage::Over { winner: winner as u8, how, since: self.tick };
        for m in &mut self.men {
            m.plan = Plan::Walk;
        }
        (winner as u8, how)
    }

    /// What one of them makes of the moment. They see the other's weight
    /// and the rope, none too exactly, and choose by temper.
    fn think(&mut self, i: usize, rng: &mut u64, toward: P2, dist: f32) {
        let op = self.men[1 - i];
        let me = &mut self.men[i];
        let f = me.frame;
        let apart = dist > CHEST + me.arm + op.arm + 0.3;
        // How far the other's weight is out over their feet, toward me.
        let committed = op.lean().dot(toward * -1.) + 0.1 * (roll(rng) - 0.5);
        let my_room = RADIUS - me.feet.len();
        let their_room = RADIUS - op.feet.len();
        // The rope is behind whoever is further from the middle along the line.
        let cornered = my_room < 0.6 && me.feet.dot(toward) < 0.;
        let passing = op.vel.len() > 1.3 && op.vel.unit().dot(toward * -1.) < 0.6;
        let chance = roll(rng);
        let fresh = f.wind > 0.3;
        // Upright, or already going back: there to be shoved.
        let upright = committed < 0.1;
        // Whether what comes through the arms is more than the legs have.
        let outmatched = me.felt > 0.9 * me.most();
        let plan = if apart {
            if f.nerve + 0.4 * chance > 0.45 { Plan::Drive } else { Plan::Brace }
        } else if passing && fresh {
            Plan::Shove
        } else if fresh && self.tick >= me.slipped + 4 * TICKS && committed > 0.36 - 0.08 * f.guile && chance < 0.04 + 0.3 * f.guile {
            Plan::Slip
        } else if cornered {
            // At the rope with somebody's whole weight coming: not being
            // there is the oldest answer.
            if fresh && committed > 0.3 && chance < 0.1 + 0.45 * f.guile {
                Plan::Slip
            } else if chance < 0.5 + 0.4 * f.guile {
                Plan::Circle
            } else {
                Plan::Drive
            }
        } else if upright && chance < 0.35 + 0.5 * f.nerve {
            Plan::Shove
        } else if their_room < 0.7 {
            // They are nearly out: no time to be clever.
            Plan::Drive
        } else if outmatched && chance < 0.5 {
            if chance < 0.25 * f.guile { Plan::Circle } else { Plan::Brace }
        } else if chance < 0.55 + 0.4 * f.nerve {
            Plan::Drive
        } else {
            Plan::Brace
        };
        if matches!(plan, Plan::Slip | Plan::Circle) {
            // To whichever hand has more of the ring on it.
            let side = perp(toward);
            let left = (me.feet + side * 0.9).len();
            let right = (me.feet - side * 0.9).len();
            me.side = if left < right { 1. } else { -1. };
            if plan == Plan::Slip {
                // Off the line in one push of the legs.
                me.vel = me.vel + side * (me.side * me.pace() * 0.5);
                me.slipped = self.tick;
                me.frame.wind = (me.frame.wind - 0.02).max(0.05);
            }
        }
        me.effort = if cornered || their_room < 0.7 {
            1.
        } else if f.wind > 0.4 && roll(rng) < 0.06 + 0.16 * f.nerve {
            // Everything they have, for a moment.
            1.3
        } else {
            0.7 + 0.3 * roll(rng)
        };
        me.plan = plan;
        me.since = self.tick;
        let slow = 1.35 - 0.12 * f.quick;
        me.until = self.tick
            + match plan {
                Plan::Slip => 9 + (4. * roll(rng)) as u32,
                Plan::Shove => 13,
                _ => ((7. + 13. * roll(rng)) * slow) as u32,
            };
    }
}

/// Something worth the island's knowing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Happening {
    Called { a: u8, b: u8 },
    Won { winner: u8, loser: u8, how: How, seconds: u8, streak: u8 },
}

/// Everyone round the rope and whatever is going on inside it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Floor {
    pub tick: u32,
    rng: u64,
    pub on: [bool; MOST],
    pub frames: [Frame; MOST],
    /// Where each of them is standing.
    pub at: [P2; MOST],
    /// The tick each last came out of the rope, or arrived.
    last: [u32; MOST],
    pub wins: [u8; MOST],
    pub bout: Option<Bout>,
    /// Who stayed in, and for how many.
    pub king: Option<u8>,
    pub streak: u8,
    /// Ticks until the next two are called.
    rest: u32,
    pub bouts: u8,
    /// No more are called once this is set.
    pub closing: bool,
    /// The tick the last bout was settled, and who won it.
    pub cheer: Option<(u32, u8)>,
    /// The bout's own tick at the off.
    fought_from: u32,
}

/// Where a place round the rope is.
pub fn spot(slot: usize) -> P2 {
    // Spread so that the first few to come are not all on one side.
    let turn = [0., 4., 2., 6., 1., 5., 3., 7.][slot % MOST];
    let angle = turn * std::f32::consts::TAU / MOST as f32 + 0.35;
    P2::new(angle.cos(), angle.sin()) * RINGSIDE
}

impl Floor {
    pub fn new(seed: u64) -> Self {
        Self {
            tick: 0,
            rng: seed | 1,
            on: [false; MOST],
            frames: [Frame::default(); MOST],
            at: [P2::default(); MOST],
            last: [0; MOST],
            wins: [0; MOST],
            bout: None,
            king: None,
            streak: 0,
            rest: 3 * TICKS,
            bouts: 0,
            closing: false,
            cheer: None,
            fought_from: 0,
        }
    }

    pub fn count(&self) -> usize {
        self.on.iter().filter(|&&on| on).count()
    }

    pub fn enter(&mut self, slot: usize, frame: Frame) {
        self.on[slot] = true;
        self.frames[slot] = frame;
        self.at[slot] = spot(slot);
        self.last[slot] = self.tick;
        self.wins[slot] = 0;
    }

    /// Give the next call this long: time for others to walk over.
    pub fn hold(&mut self, ticks: u32) {
        self.rest = self.rest.max(ticks);
    }

    pub fn leave(&mut self, slot: usize) {
        self.on[slot] = false;
        if self.bout.is_some_and(|b| b.men.iter().any(|m| m.slot as usize == slot)) {
            self.put_back();
            self.bout = None;
            self.rest = 2 * TICKS;
        }
        if self.king == Some(slot as u8) {
            self.king = None;
            self.streak = 0;
        }
    }

    /// The slots of the two in the rope, if a bout is on.
    pub fn pair(&self) -> Option<[usize; 2]> {
        self.bout.map(|b| [b.men[0].slot as usize, b.men[1].slot as usize])
    }

    pub fn man(&self, slot: usize) -> Option<(&Bout, &Man)> {
        let b = self.bout.as_ref()?;
        b.men.iter().find(|m| m.slot as usize == slot).map(|m| (b, m))
    }

    fn put_back(&mut self) {
        let Some(b) = self.bout else { return };
        for m in b.men {
            let s = m.slot as usize;
            self.at[s] = if m.down { m.com } else { m.feet };
            self.frames[s].wind = m.frame.wind;
            self.last[s] = self.tick;
        }
    }

    pub fn step(&mut self) -> Option<Happening> {
        self.tick += 1;
        let pair = self.pair();
        // Those watching get their breath back and drift to their places.
        for s in 0..MOST {
            if !self.on[s] || pair.is_some_and(|p| p.contains(&s)) {
                continue;
            }
            let f = &mut self.frames[s];
            f.wind = (f.wind + 0.00045 * f.lungs).min(1.);
            let home = if self.king == Some(s as u8) && !self.closing {
                self.at[s].unit() * MARK
            } else {
                spot(s)
            };
            let d = home - self.at[s];
            let step = STROLL * DT;
            self.at[s] = if d.len() <= step { home } else { self.at[s] + d.unit() * step };
        }
        if let Some(mut b) = self.bout {
            let settled = b.step(&mut self.rng);
            let done = b.done();
            self.bout = Some(b);
            let mut out = None;
            if let Some((w, how)) = settled {
                let (winner, loser) = (b.men[w as usize].slot, b.men[1 - w as usize].slot);
                self.streak = if self.king == Some(winner) { self.streak + 1 } else { 1 };
                self.king = Some(winner);
                self.wins[winner as usize] += 1;
                self.bouts += 1;
                self.cheer = Some((self.tick, winner));
                let seconds = match b.stage {
                    Stage::Over { since, .. } => since,
                    _ => 0,
                };
                // Counted from the off, which the bout no longer holds.
                let seconds = (seconds.saturating_sub(self.fought_from) / TICKS).min(250) as u8;
                out = Some(Happening::Won { winner, loser, how, seconds, streak: self.streak });
                // Two on their own go to the best of three. With more it
                // is a few each, and then people have things to do.
                let round = self.count();
                if round <= 2 && self.wins[winner as usize] >= 2 || round > 2 && self.bouts as usize > 2 * round {
                    self.closing = true;
                }
            }
            if let Stage::Fight { since } = b.stage {
                self.fought_from = since;
            }
            if done {
                self.put_back();
                self.bout = None;
                self.rest = 5 * TICKS;
            }
            return out;
        }
        if self.rest > 0 {
            self.rest -= 1;
            return None;
        }
        if self.closing {
            return None;
        }
        // Whoever stayed in, against whoever has waited longest.
        let waiting = |skip: Option<usize>| {
            (0..MOST)
                .filter(|&s| self.on[s] && Some(s) != skip)
                .min_by_key(|&s| (self.last[s], s))
        };
        let first = self.king.map(|k| k as usize).filter(|&k| self.on[k]).or_else(|| waiting(None))?;
        let second = waiting(Some(first))?;
        let who = |s: usize| (s as u8, self.at[s], self.frames[s]);
        self.bout = Some(Bout::new(who(first), who(second)));
        Some(Happening::Called { a: first as u8, b: second as u8 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(mass: f32, share: f32, quick: f32, nerve: f32, guile: f32) -> Frame {
        Frame { mass, power: mass * G * share, quick, nerve, guile, wind: 1., lungs: 1., tail: false }
    }

    fn fight(seed: u64, a: Frame, b: Frame) -> (u8, How, u8) {
        let (w, how, s, _) = fight_held(seed, a, b);
        (w, how, s % 100)
    }

    /// As `fight`, with the share of the bout they had hold of each other.
    fn fight_held(seed: u64, a: Frame, b: Frame) -> (u8, How, u8, f32) {
        let mut floor = Floor::new(seed);
        floor.enter(0, a);
        floor.enter(1, b);
        let (mut held, mut ticks) = (0u32, 0u32);
        for _ in 0..4 * MINUTE {
            let h = floor.step();
            if let Some(b) = floor.bout.filter(|b| b.fighting()) {
                ticks += 1;
                held += u32::from(b.press > 1.);
            }
            if let Some(Happening::Won { winner, how, seconds, loser, .. }) = h {
                let fell = floor.man(loser as usize).is_some_and(|(_, m)| m.down);
                return (winner, how, seconds + if fell { 100 } else { 0 }, held as f32 / ticks.max(1) as f32);
            }
        }
        panic!("nothing settled in four minutes");
    }

    /// What a hundred bouts between different people look like:
    /// cargo test -p sim_core --lib a_hundred_bouts -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_hundred_bouts() {
        let even = frame(72., 0.38, 3., 0.5, 0.5);
        for (name, a, b) in [
            ("even", even, even),
            ("heavy v light", frame(96., 0.38, 2.6, 0.5, 0.3), frame(60., 0.38, 3.4, 0.5, 0.3)),
            ("heavy v sly light", frame(96., 0.38, 2.6, 0.7, 0.1), frame(60., 0.38, 3.6, 0.3, 0.9)),
            ("strong v weak", frame(72., 0.4, 3., 0.5, 0.5), frame(72., 0.31, 3., 0.5, 0.5)),
            ("bold v sly", frame(72., 0.38, 3., 0.9, 0.1), frame(72., 0.38, 3., 0.2, 0.9)),
            ("quick v slow", frame(72., 0.38, 3.6, 0.5, 0.5), frame(72., 0.38, 2.4, 0.5, 0.5)),
        ] {
            let mut wins = [0; 2];
            let mut hows = [0; 4];
            let mut time = 0u32;
            let mut longest = 0;
            let mut held = 0.;
            let mut fell = 0;
            for seed in 0..100 {
                let (w, how, s, h) = fight_held(seed * 7919 + 13, a, b);
                held += h;
                wins[w as usize] += 1;
                hows[how as usize] += 1;
                fell += u32::from(s >= 100);
                let s = s % 100;
                time += u32::from(s);
                longest = longest.max(s);
            }
            println!(
                "{name}: {wins:?}  out {} down {} missed {} gave {}  mean {}s longest {longest}s held {:.0}% fell {fell}",
                hows[0], hows[1], hows[2], hows[3], time / 100, held
            );
        }
    }

    /// One bout, four times a second:
    /// cargo test -p sim_core --lib one_bout_traced -- --ignored --nocapture
    #[test]
    #[ignore]
    fn one_bout_traced() {
        let mut floor = Floor::new(77);
        floor.enter(0, frame(72., 0.38, 3., 0.5, 0.5));
        floor.enter(1, frame(72., 0.38, 3., 0.5, 0.5));
        for _ in 0..3 * MINUTE {
            let h = floor.step();
            if let Some(b) = floor.bout
                && (b.tick % 10 == 0 || h.is_some())
                && !matches!(b.stage, Stage::Enter)
            {
                let m = |m: &Man| {
                    format!(
                        "{:6} e{:3.1} r {:4.2} lean {:5.2} vr {:5.2} w {:4.2}",
                        format!("{:?}", m.plan), m.effort, m.feet.len(), m.lean().dot(m.heading()), m.vel.dot(m.feet.unit()), m.frame.wind
                    )
                };
                println!("{:4} press {:4.0} | {} | {}", b.tick, b.press, m(&b.men[0]), m(&b.men[1]));
            }
            if let Some(h @ Happening::Won { .. }) = h {
                println!("{h:?}");
                break;
            }
        }
    }

    #[test]
    fn a_bout_is_settled_by_the_bodies_in_it() {
        // The same two with the same seed do the same thing.
        let a = frame(80., 0.4, 3., 0.6, 0.4);
        let b = frame(66., 0.36, 3.3, 0.4, 0.7);
        assert_eq!(fight(5, a, b), fight(5, a, b));
        // Weight and legs tell over many bouts, and are not everything.
        let strong = frame(90., 0.4, 3., 0.5, 0.4);
        let slight = frame(58., 0.3, 3., 0.5, 0.4);
        let won = (0..60).filter(|&s| fight(s * 31 + 7, strong, slight).0 == 0).count();
        assert!((36..60).contains(&won), "the stronger won {won} of 60");
    }

    #[test]
    fn whoever_wins_stays_in_and_meets_who_waited_longest() {
        let mut floor = Floor::new(9);
        for s in 0..4 {
            floor.enter(s, frame(70. + s as f32 * 4., 0.38, 3., 0.5, 0.5));
        }
        let mut called = Vec::new();
        let mut king = None;
        for _ in 0..12 * MINUTE {
            match floor.step() {
                Some(Happening::Called { a, b }) => {
                    if let Some(k) = king {
                        assert_eq!(a, k, "the winner stays in");
                    }
                    called.push((a, b));
                }
                Some(Happening::Won { winner, loser, .. }) => {
                    assert_ne!(winner, loser);
                    king = Some(winner);
                }
                None => {}
            }
            // Nobody is ever stood inside the rope who is not in the bout.
            if let Some(pair) = floor.pair().filter(|_| floor.bout.is_some_and(|b| b.fighting())) {
                for s in 0..4 {
                    if !pair.contains(&s) && floor.king != Some(s as u8) {
                        assert!(floor.at[s].len() > RADIUS, "slot {s} is in the rope");
                    }
                }
            }
        }
        assert!(called.len() >= 4, "{called:?}");
        let met: std::collections::BTreeSet<u8> = called.iter().flat_map(|&(a, b)| [a, b]).collect();
        assert_eq!(met.len(), 4, "everyone got a turn: {called:?}");
    }
}
