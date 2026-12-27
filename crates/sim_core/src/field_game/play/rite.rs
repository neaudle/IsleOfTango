//! What the players do with one another once the whistle has gone.
//!
//! Four things a pitch full of people can do to one of their number, each
//! played out by the same bodies and the same ball as the match: throw them
//! in the air, chase them down and pile on, give them one last kick at goal,
//! or line up and clap them through. Nothing here decides who does which or
//! why (`field_game/customs.rs`). This is only whether the hands were there
//! when the thrown one came down, whether the one being chased had the legs
//! to get away, and whether the ball went in.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Act {
    /// Thrown in the air by as many hands as will come.
    #[default]
    Toss,
    /// Chased down and piled on, if they can be caught.
    Heap,
    /// One more kick at goal, with everybody watching.
    LastKick,
    /// Two lines, and a walk between them.
    Tunnel,
}

/// Where the thing has got to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Beat {
    #[default]
    Gather,
    Hoist,
    Aloft,
    Caught,
    Lower,
    Dropped,
    Chase,
    Heaped,
    Struck,
    Walk,
    Done,
    RunUp,
}

/// How it came out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    #[default]
    Open,
    /// Done as meant.
    Kept,
    /// Too few came to it.
    Fizzled,
    Dropped,
    /// Nobody could catch them.
    Away,
    Scored,
    Saved,
    Missed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rite {
    pub act: Act,
    /// Whom it is done to.
    pub subject: u8,
    /// Who called for it.
    pub lead: u8,
    /// A bit for every slot taking part, the subject not among them.
    pub hands: u16,
    /// Thirds of a second before each one comes to it: someone who has
    /// never seen it done watches first.
    pub lag: [u8; MOST],
    /// Throws meant.
    pub want: u8,
    /// Throws caught, bodies on the heap, or hands passed in the tunnel.
    pub done: u8,
    pub beat: Beat,
    pub since: u32,
    pub begun: u32,
    pub end: End,
    /// Who stands in goal for the last kick.
    pub keeper: u8,
    /// Lateral direction committed to before contact, zero for a patient keeper.
    #[serde(default)]
    pub early: i8,
    /// The taker saw the keeper go and changed corners.
    #[serde(default)]
    pub switched: bool,
    /// A bit for everyone who has gone down on the heap.
    pub down: u16,
}

/// How high the hands hold someone before they throw.
pub const HELD: f32 = 1.15;
/// Fewer hands than this cannot throw anybody.
pub const HANDS: usize = 3;
const SPOT: f32 = 7.5;

impl Rite {
    pub fn joined(&self, slot: usize) -> bool {
        self.hands & (1 << slot) != 0
    }

    pub fn count(&self) -> usize {
        self.hands.count_ones() as usize
    }

    /// Whether this one has come to it yet.
    pub fn there(&self, slot: usize, tick: u32) -> bool {
        self.joined(slot) && tick >= self.begun + u32::from(self.lag[slot]) * 10
    }

    /// Whether the hands are up under someone.
    pub fn lifting(&self) -> bool {
        self.act == Act::Toss && matches!(self.beat, Beat::Hoist | Beat::Aloft | Beat::Caught | Beat::Lower)
    }
}

/// Approach across the ball on the kicking foot.
fn start(ball: P2, m: &Man) -> P2 {
    ball - P2::new(2.8, if m.left_footed { -1. } else { 1. }) * dir(m.side)
}

impl Play {
    /// The whistle has gone and somebody has called for this.
    pub fn begin_rite(&mut self, mut rite: Rite) {
        rite.begun = self.tick;
        rite.since = self.tick;
        rite.beat = Beat::Gather;
        rite.end = End::Open;
        rite.done = 0;
        rite.hands &= !(1 << rite.subject);
        if rite.act == Act::LastKick {
            let foe = 1 - self.men[rite.subject as usize].side;
            let keeper = (0..MOST).find(|&k| self.men[k].on && self.men[k].side == foe && self.keeper(k));
            let Some(keeper) = keeper else { return };
            rite.keeper = keeper as u8;
            rite.early = 0;
            rite.switched = false;
            // No unfinished swing from open play can move the placed ball.
            for m in &mut self.men {
                m.swing = 0;
                m.dive = 0;
            }
            rite.hands &= !(1 << keeper);
            let end = -dir(foe);
            self.held = None;
            self.ball = P2::new(end * (HALF_LENGTH - SPOT), 0.);
            self.height = BALL;
            self.roll = P2::default();
            self.rise = 0.;
            self.last = None;
            self.before = None;
            self.shot = None;
            self.stage = Stage::Live;
        }
        self.rite = Some(rite);
    }

    fn rite_ready(&self, r: &Rite, within: f32) -> (usize, f32) {
        let s = self.men[r.subject as usize].at;
        let mut n = 0;
        let mut wind = 0.;
        for (k, m) in self.men.iter().enumerate() {
            if m.on && m.dazed == 0 && r.there(k, self.tick) && (m.at - s).len() < within {
                n += 1;
                wind += m.wind;
            }
        }
        (n, if n > 0 { wind / n as f32 } else { 0. })
    }

    /// The nth of those taking part, in slot order.
    fn rite_place(&self, r: &Rite, slot: usize) -> usize {
        (0..slot).filter(|&k| r.joined(k) && self.men[k].on).count()
    }

    /// Where the tunnel's two lines stand, and its two ends.
    fn tunnel(&self, r: &Rite) -> (f32, f32) {
        let pairs = r.count().div_ceil(2) as f32;
        (-pairs * 0.6 - 1.4, pairs * 0.6 + 1.4)
    }

    pub(super) fn rite_plan(&self, i: usize, r: &Rite) -> (P2, bool) {
        let me = &self.men[i];
        let s = &self.men[r.subject as usize];
        let stay = (me.at, false);
        let mine = i == r.subject as usize;
        if r.beat == Beat::Done {
            return stay;
        }
        let there = r.there(i, self.tick);
        // Everyone else stands round at a little distance and watches.
        let watch = || {
            let a = i as f32 * std::f32::consts::TAU / MOST as f32 + 0.3;
            let centre = if r.act == Act::Tunnel { P2::default() } else { s.at };
            let ring = if r.act == Act::Heap { 7. } else { 4.2 };
            let p = centre + P2::new(a.cos(), a.sin()) * ring;
            // Not for ever shuffling after someone who is running.
            if (p - me.at).len() < 2.5 && r.act == Act::Heap { stay } else { (p, false) }
        };
        match r.act {
            Act::Toss => {
                if mine {
                    return stay;
                }
                if !there {
                    return watch();
                }
                let n = r.count().max(1) as f32;
                let a = self.rite_place(r, i) as f32 * std::f32::consts::TAU / n;
                let out = if r.beat == Beat::Dropped { 1.1 } else { 0.62 };
                let p = s.at + P2::new(a.cos(), a.sin()) * out;
                (p, (p - me.at).len() > 3.)
            }
            Act::Heap => {
                if mine {
                    if r.beat != Beat::Chase {
                        return stay;
                    }
                    // Away from whoever is nearest, and off the touchline.
                    let near = (0..MOST)
                        .filter(|&k| r.there(k, self.tick) && self.men[k].on && self.men[k].dazed == 0)
                        .map(|k| self.men[k].at)
                        .min_by(|a, b| (*a - me.at).len().total_cmp(&(*b - me.at).len()));
                    let Some(near) = near else { return stay };
                    let away = (me.at - near).unit();
                    let home = P2::new(-me.at.x / HALF_LENGTH, -me.at.z / HALF_WIDTH);
                    let edge = (me.at.x.abs() / HALF_LENGTH).max(me.at.z.abs() / HALF_WIDTH);
                    let way = (away + home * (edge * edge * 2.2)).unit();
                    return (me.at + way * 6., true);
                }
                if !there {
                    return watch();
                }
                match r.beat {
                    Beat::Gather => stay,
                    _ => (s.at + s.vel * 0.25, true),
                }
            }
            Act::LastKick => {
                let k = &self.men[r.keeper as usize];
                let end = -dir(k.side);
                let goal = P2::new(end * HALF_LENGTH, 0.);
                if mine {
                    return match r.beat {
                        Beat::Gather => (start(self.ball, s), false),
                        Beat::RunUp | Beat::Struck if self.last.is_none() =>
                            (self.ball - P2::new(end * 0.58, 0.), true),
                        _ => stay,
                    };
                }
                if i == r.keeper as usize {
                    let line = goal.x - end * 0.7;
                    if r.early != 0 {
                        // Once launched, keep going even if wrong-footed.
                        return (P2::new(line, r.early as f32 * 1.55), false);
                    }
                    // A keeper who stays put needs time to read the flight.
                    let delay = 8 - (k.skill * 5.) as u8;
                    if s.swung >= delay && end * self.roll.x > 5. {
                        let t = (line - self.ball.x) / self.roll.x;
                        let z = self.ball.z + self.roll.z * t;
                        if (0. ..1.6).contains(&t) {
                            return (P2::new(line, z.clamp(-GOAL_HALF, GOAL_HALF)), true);
                        }
                    }
                    return (P2::new(line, 0.), false);
                }
                // Behind the ball, out of the way, in a row.
                let row = self.rite_place(&Rite { hands: !0, ..*r }, i) as f32 - 4.5;
                (P2::new(goal.x - end * (SPOT + 4.5), row * 1.25), false)
            }
            Act::Tunnel => {
                let (from, to) = self.tunnel(r);
                if mine {
                    return match r.beat {
                        Beat::Walk => (P2::new(to, 0.), false),
                        _ => (P2::new(from, 0.), false),
                    };
                }
                if !there {
                    return watch();
                }
                let place = self.rite_place(r, i);
                let x = from + 1.4 + 0.6 + (place / 2) as f32 * 1.2;
                let z = if place % 2 == 0 { 0.8 } else { -0.8 };
                (P2::new(x, z), false)
            }
        }
    }

    /// Whom somebody on the pitch is looking at.
    pub(super) fn rite_look(&self, i: usize, r: &Rite) -> P2 {
        let s = &self.men[r.subject as usize];
        if i != r.subject as usize {
            return if r.act == Act::LastKick && r.beat == Beat::Struck { self.ball } else { s.at };
        }
        match r.act {
            Act::LastKick if r.beat == Beat::Gather => self.men[r.keeper as usize].at,
            Act::LastKick => self.ball,
            Act::Tunnel => P2::new(self.tunnel(r).1 + 3., 0.),
            _ => self.men[r.lead as usize].at,
        }
    }

    fn rite_beat(r: &mut Rite, beat: Beat, tick: u32) {
        r.beat = beat;
        r.since = tick;
    }

    fn rite_end(r: &mut Rite, end: End, tick: u32) {
        r.end = end;
        Self::rite_beat(r, Beat::Done, tick);
    }

    /// The last kick went in, was kept out, or went wide.
    pub(super) fn rite_ball(&mut self, end: End) {
        let tick = self.tick;
        if let Some(r) = &mut self.rite
            && r.act == Act::LastKick
            && r.beat == Beat::Struck
        {
            Self::rite_end(r, end, tick);
        }
    }

    pub(super) fn rite_step(&mut self) {
        let Some(mut r) = self.rite else { return };
        let tick = self.tick;
        let held = tick - r.since;
        let s = r.subject as usize;
        if !self.men[s].on {
            Self::rite_end(&mut r, End::Fizzled, tick);
            self.rite = Some(r);
            return;
        }
        match (r.act, r.beat) {
            (_, Beat::Done) => {}
            (Act::Toss, Beat::Gather) => {
                let (ready, _) = self.rite_ready(&r, 1.);
                let all = ready == r.count();
                if ready >= HANDS && held > TICKS && (all || held > 7 * TICKS) {
                    Self::rite_beat(&mut r, Beat::Hoist, tick);
                } else if held > 11 * TICKS {
                    Self::rite_end(&mut r, End::Fizzled, tick);
                }
            }
            (Act::Toss, Beat::Hoist) => {
                self.men[s].air = HELD * (held as f32 / 24.).min(1.);
                if held >= 30 {
                    self.rite_throw(&mut r);
                }
            }
            (Act::Toss, Beat::Aloft) => {
                let m = &mut self.men[s];
                m.climb -= G * DT;
                m.air += m.climb * DT;
                if m.climb < 0. && m.air <= HELD {
                    let (ready, wind) = self.rite_ready(&r, 1.2);
                    let risk = 0.02
                        + 0.07 * (f32::from(r.done) - 2.).max(0.)
                        + 0.06 * (1. - wind).max(0.)
                        + if ready < HANDS { 0.3 } else { 0. };
                    if ready == 0 || self.roll_die() < risk {
                        Self::rite_beat(&mut r, Beat::Dropped, tick);
                    } else {
                        r.done += 1;
                        self.men[s].air = HELD;
                        self.men[s].climb = 0.;
                        Self::rite_beat(&mut r, Beat::Caught, tick);
                    }
                }
            }
            (Act::Toss, Beat::Caught) => {
                // The hands give under the weight and come up again.
                let dip = (held as f32 / 12. * std::f32::consts::PI).sin();
                self.men[s].air = HELD - 0.22 * dip;
                if held >= 12 {
                    if r.done >= r.want {
                        Self::rite_beat(&mut r, Beat::Lower, tick);
                    } else {
                        self.rite_throw(&mut r);
                    }
                }
            }
            (Act::Toss, Beat::Lower) => {
                self.men[s].air = HELD * (1. - held as f32 / 26.).max(0.);
                if held >= 26 {
                    Self::rite_end(&mut r, End::Kept, tick);
                }
            }
            (Act::Toss, Beat::Dropped) => {
                let m = &mut self.men[s];
                if m.air > 0. {
                    m.climb -= G * DT;
                    m.air = (m.air + m.climb * DT).max(0.);
                    if m.air == 0. {
                        m.climb = 0.;
                        m.dazed = 80;
                        let way = P2::new(m.face.sin(), -m.face.cos());
                        m.hit = (tick, way * 2.4);
                        r.since = tick;
                    }
                } else if held > 3 * TICKS {
                    Self::rite_end(&mut r, End::Dropped, tick);
                }
            }
            (Act::Heap, Beat::Gather) => {
                if held > 40 {
                    Self::rite_beat(&mut r, Beat::Chase, tick);
                }
            }
            (Act::Heap, Beat::Chase) => {
                let at = self.men[s].at;
                let got = (0..MOST).find(|&k| {
                    let m = &self.men[k];
                    r.there(k, tick) && m.on && m.dazed == 0 && (m.at - at).len() < 0.66
                });
                if let Some(k) = got {
                    let push = (at - self.men[k].at).unit() * (4.2 + 0.5 * self.men[k].vel.len());
                    let m = &mut self.men[s];
                    m.dazed = 110;
                    m.vel = m.vel * 0.3 + push * 0.5;
                    m.hit = (tick, push);
                    let m = &mut self.men[k];
                    m.dazed = 90;
                    m.vel = m.vel * 0.4;
                    m.hit = (tick, push * 0.8);
                    r.done = 1;
                    r.down = 1 << k;
                    Self::rite_beat(&mut r, Beat::Heaped, tick);
                } else if held > 10 * TICKS {
                    Self::rite_end(&mut r, End::Away, tick);
                }
            }
            (Act::Heap, Beat::Heaped) => {
                let at = self.men[s].at;
                for k in 0..MOST {
                    let m = &mut self.men[k];
                    let up = r.down & (1 << k) == 0 && k != s;
                    if up && r.there(k, tick) && m.on && m.dazed == 0 && (m.at - at).len() < 0.95 {
                        r.down |= 1 << k;
                        let push = (at - m.at).unit() * (3.8 + 0.4 * m.vel.len());
                        m.dazed = (100 - held.min(60)) as u8;
                        m.vel = m.vel * 0.3;
                        m.hit = (tick, push);
                        r.done += 1;
                        // Whoever is underneath stays there.
                        self.men[s].dazed = self.men[s].dazed.max(70);
                    }
                }
                if held > 5 * TICKS {
                    Self::rite_end(&mut r, End::Kept, tick);
                }
            }
            (Act::LastKick, Beat::Gather) => {
                let k = self.men[r.keeper as usize];
                let end = -dir(k.side);
                let me = self.men[s];
                let set = (me.at - start(self.ball, &me)).len() < 0.3
                    && (k.at - P2::new(end * (HALF_LENGTH - 0.7), 0.)).len() < 0.4;
                if held > 3 * TICKS && set {
                    Self::rite_beat(&mut r, Beat::RunUp, tick);
                } else if held > 16 * TICKS {
                    Self::rite_end(&mut r, End::Fizzled, tick);
                }
            }
            (Act::LastKick, Beat::RunUp) => {
                let me = self.men[s];
                if (me.at - self.ball).len() < 1.65 {
                    let end = dir(me.side);
                    let natural = if me.left_footed { end } else { -end };
                    let corner = if self.roll_die() < 0.68 { natural } else { -natural };
                    let wide = corner * (1.1 + 0.65 * me.nerve + 0.18 * self.roll_die());
                    let aim = P2::new(end * HALF_LENGTH, wide);
                    let speed = 12. + 5. * me.skill + 4. * me.nerve;
                    let loft = 0.3 + 1.3 * self.roll_die();
                    let err = self.bell() * 0.12 * (1.5 - me.skill);
                    self.wind_up(s, Strike::Shot, aim, speed, loft, err, 14);
                    let k = self.men[r.keeper as usize];
                    if self.roll_die() < 0.3 + 0.65 * k.nerve {
                        // Read the approach, never the private aim.
                        let guess = if self.roll_die() < 0.5 + 0.38 * k.skill { natural } else { -natural };
                        r.early = guess as i8;
                        self.men[r.keeper as usize].dive = 26;
                    }
                    Self::rite_beat(&mut r, Beat::Struck, tick);
                } else if held > 3 * TICKS {
                    Self::rite_end(&mut r, End::Fizzled, tick);
                }
            }
            (Act::LastKick, Beat::Struck) => {
                let k = r.keeper as usize;
                let m = self.men[k];
                let taker = self.men[s];
                if taker.swing == 6 && r.early != 0 && m.vel.z * taker.aim.z > 1.
                    && self.roll_die() < taker.skill * (1. - 0.6 * taker.nerve)
                {
                    // Open the foot late. Less pace and less control.
                    r.switched = true;
                    self.men[s].aim.z *= -0.72;
                    self.men[s].speed *= 0.81;
                    self.men[s].err += self.bell() * 0.065;
                }
                let reach = if m.dive > 0 { 1.0 } else { 0.7 };
                let flying = held >= 14 && self.roll.len() > 2. && self.held.is_none();
                if flying && m.dazed == 0 && (self.ball - m.at).len() < reach && self.height < 2.3 {
                    self.rite = Some(r);
                    let said = self.handle(k);
                    if let Some(h) = said {
                        self.said = Some((tick, h));
                    }
                    self.rite_ball(End::Saved);
                    return;
                }
                if held > 5 * TICKS {
                    Self::rite_end(&mut r, End::Missed, tick);
                }
            }
            (Act::Tunnel, Beat::Gather) => {
                let (from, _) = self.tunnel(&r);
                let placed = (0..MOST)
                    .filter(|&k| r.there(k, tick) && self.men[k].vel.len() < 0.4)
                    .count();
                let me = self.men[s];
                let at_mouth = (me.at - P2::new(from, 0.)).len() < 0.5;
                if held > 2 * TICKS && at_mouth && (placed == r.count() || held > 12 * TICKS) {
                    if placed < 2 {
                        Self::rite_end(&mut r, End::Fizzled, tick);
                    } else {
                        Self::rite_beat(&mut r, Beat::Walk, tick);
                    }
                } else if held > 20 * TICKS {
                    Self::rite_end(&mut r, End::Fizzled, tick);
                }
            }
            (Act::Tunnel, Beat::Walk) => {
                let (_, to) = self.tunnel(&r);
                let x = self.men[s].at.x;
                r.done = (0..MOST)
                    .filter(|&k| r.there(k, tick) && self.men[k].at.x < x)
                    .count() as u8;
                if (to - x).abs() < 0.5 || held > 25 * TICKS {
                    Self::rite_end(&mut r, End::Kept, tick);
                }
            }
            _ => Self::rite_end(&mut r, End::Fizzled, tick),
        }
        self.rite = Some(r);
    }

    fn rite_throw(&mut self, r: &mut Rite) {
        let (ready, wind) = self.rite_ready(r, 1.);
        let up = (2.7 + 0.3 * ready.min(7) as f32) * (0.7 + 0.3 * wind);
        let m = &mut self.men[r.subject as usize];
        m.air = HELD;
        m.climb = up;
        Self::rite_beat(r, Beat::Aloft, self.tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(act: Act, hands: u16, want: u8, seed: u64) -> Play {
        let mut play = Play::new(seed);
        let legs = |k: usize| Legs {
            pace: 4.6 + 0.25 * k as f32,
            skill: 0.6,
            nerve: 0.5,
            wind: 0.8,
            ..Legs::default()
        };
        let mut sides = [0; MOST];
        for k in 0..8 {
            sides[k] = (k % 2) as u8;
            play.enter(k, sides[k], legs(k));
        }
        play.kick_off(sides);
        for _ in 0..MINUTE {
            play.step();
        }
        play.over = true;
        play.begin_rite(Rite { act, subject: 2, lead: 0, hands, want, ..Rite::default() });
        play
    }

    fn after(act: Act, hands: u16, want: u8, seed: u64) -> (Play, Rite) {
        let mut play = setup(act, hands, want, seed);
        for _ in 0..2 * MINUTE {
            play.step();
        }
        let rite = play.rite.unwrap();
        (play, rite)
    }

    #[test]
    fn enough_hands_throw_someone_and_catch_them() {
        let mut kept = 0;
        let mut dropped = 0;
        for seed in 1..40 {
            let (play, rite) = after(Act::Toss, 0b0101_0001 | 0b1010, 3, seed);
            assert_eq!(rite.beat, Beat::Done);
            assert_eq!(play.men[2].air, 0., "nobody is left in the air");
            match rite.end {
                End::Kept => {
                    assert_eq!(rite.done, 3);
                    kept += 1;
                }
                End::Dropped => {
                    assert!(rite.done < 3);
                    dropped += 1;
                }
                other => panic!("{other:?}"),
            }
        }
        assert!(kept > 25, "kept {kept}, dropped {dropped}");
    }

    #[test]
    fn two_cannot_throw_anybody() {
        let (_, rite) = after(Act::Toss, 0b0101, 3, 7);
        assert_eq!(rite.end, End::Fizzled);
        assert_eq!(rite.done, 0);
    }

    #[test]
    fn the_more_throws_the_likelier_a_drop() {
        let drops = |want| {
            (1..80).filter(|&seed| after(Act::Toss, 0b1111_1011, want, seed).1.end == End::Dropped).count()
        };
        assert!(drops(8) > drops(3) + 5, "{} against {}", drops(8), drops(3));
    }

    #[test]
    fn a_chase_ends_in_a_heap_or_a_getaway() {
        let mut ends = std::collections::BTreeMap::new();
        for seed in 1..30 {
            for subject in [0, 2, 7] {
                let mut play = after(Act::Heap, 0, 0, seed).0;
                play.rite = None;
                play.begin_rite(Rite { act: Act::Heap, subject, hands: 0b1111_1111, ..Rite::default() });
                for _ in 0..MINUTE {
                    play.step();
                }
                let rite = play.rite.unwrap();
                assert_eq!(rite.beat, Beat::Done);
                *ends.entry(format!("{:?}", rite.end)).or_insert(0) += 1;
                if rite.end == End::Kept {
                    assert!(rite.done >= 1);
                }
            }
        }
        assert!(ends.get("Kept").copied().unwrap_or(0) > 10, "{ends:?}");
        assert!(ends.get("Away").copied().unwrap_or(0) > 0, "{ends:?}");
    }

    #[test]
    fn the_last_kick_is_a_real_shot_and_changes_no_score() {
        let mut ends = std::collections::BTreeMap::new();
        for seed in 1..=120 {
            let mut play = setup(Act::LastKick, 0b1111_1111, 0, seed);
            let before = play.score;
            for _ in 0..30 * TICKS {
                play.step();
                if play.rite.unwrap().beat == Beat::Done {
                    break;
                }
            }
            let rite = play.rite.unwrap();
            assert_eq!(rite.beat, Beat::Done);
            assert_eq!(play.score, before, "the match was over");
            *ends.entry(format!("{:?}", rite.end)).or_insert(0) += 1;
        }
        println!("{ends:?}");
        for end in ["Scored", "Saved", "Missed"] {
            assert!(ends.get(end).copied().unwrap_or(0) > 0, "{ends:?}");
        }
        assert!(!ends.contains_key("Fizzled"), "{ends:?}");
    }

    #[test]
    fn the_last_kick_can_wrong_foot_a_keeper_who_read_the_run() {
        for seed in 1..=120 {
            let mut play = setup(Act::LastKick, 0xff, 0, seed);
            let k = play.rite.unwrap().keeper as usize;
            for _ in 0..20 * TICKS {
                let planned = play.men[2];
                play.step();
                if !play.rite.unwrap().switched {
                    continue;
                }
                assert!(play.men[k].vel.z * planned.aim.z > 0.);
                assert!(play.men[2].aim.z * planned.aim.z < 0.);
                assert_eq!(play.roll, P2::default());
                // Same bodies and keeper movement, but keep the original kick.
                let mut straight = play;
                straight.men[2].aim = planned.aim;
                straight.men[2].err = planned.err;
                straight.men[2].speed = planned.speed;
                let mut trace = Vec::new();
                for _ in 0..TICKS {
                    play.step();
                    straight.step();
                    trace.push((play.men[k].at.z, play.ball.z, straight.ball.z));
                    if play.rite.unwrap().end == End::Scored && straight.rite.unwrap().end == End::Saved {
                        println!("seed {seed}, keeper, switch and original lateral positions: {trace:.2?}");
                        return;
                    }
                }
                break;
            }
        }
        panic!("No late switch beat an otherwise successful dive");
    }

    #[test]
    fn two_lines_and_a_walk_between_them() {
        let (play, rite) = after(Act::Tunnel, 0b1111_1011, 0, 3);
        assert_eq!(rite.end, End::Kept);
        assert_eq!(rite.done, 7);
        assert!(play.men[2].at.x > 3.);
    }
}
