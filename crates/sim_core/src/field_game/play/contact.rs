//! Tails, fouls and the arguments about them.
//!
//! A tail trails behind its owner and comes round late when they turn.
//! Someone running across it may go headlong, which is nobody's fault.
//! A heavy one coming round fast takes the legs from whoever it finds.
//! Whipping it round on purpose is a foul, and so is going through the
//! player instead of the ball, and so is lying down to win a free kick.
//!
//! There is no referee at Hill path. Whoever went down puts an arm up,
//! whoever saw it says so, and the one who did it owns up or does not.
//! A foul nobody gives is remembered until it has been paid back.
use super::*;

/// What a player brings apart from their legs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ways {
    /// Kilograms.
    pub mass: f32,
    /// Metres of tail behind the hips, and what it weighs.
    pub tail: f32,
    pub tail_kg: f32,
    /// Keeps the ball when a pass is on, 0 to 1.
    pub greed: f32,
    /// Runs back when the ball is lost, 0 to 1.
    pub graft: f32,
    /// Shows one way and goes the other; goes down easily, 0 to 1.
    pub guile: f32,
    /// Goes through people, 0 to 1.
    pub bite: f32,
    /// Owns up, 0 to 1.
    pub honest: f32,
}

impl Default for Ways {
    fn default() -> Self {
        Self { mass: 68., tail: 0., tail_kg: 0., greed: 0.4, graft: 0.6, guile: 0.3, bite: 0.3, honest: 0.7 }
    }
}

/// The one thing about a player that shows most from the touchline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Habit {
    Hog,
    Hanger,
    Grafter,
    Trickster,
    Clogger,
    Plain,
}

impl Ways {
    pub fn habit(&self) -> Habit {
        let marks = [
            (self.greed - 0.68, Habit::Hog),
            (0.32 - self.graft, Habit::Hanger),
            (self.graft - 0.8, Habit::Grafter),
            (self.guile - 0.62, Habit::Trickster),
            (self.bite - 0.62, Habit::Clogger),
        ];
        marks
            .into_iter()
            .filter(|m| m.0 > 0.)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(Habit::Plain, |m| m.1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    /// The tail, on purpose.
    Sweep,
    /// Through the player.
    Barge,
    /// Nobody touched them.
    Dive,
}

/// Someone is on the turf with an arm up.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Claim {
    pub since: u32,
    /// Who is accused, and who went down.
    pub by: u8,
    pub on: u8,
    pub how: How,
    pub spot: P2,
}

/// How long the rest take to make up their minds.
const ARGUE: u32 = 26;
/// Fouls given against one player before they are sent to keep goal.
pub const IN_GOAL: u8 = 3;

fn wrap(a: f32) -> f32 {
    a.sin().atan2(a.cos())
}

impl Play {
    fn back(&self, i: usize) -> P2 {
        let m = &self.men[i];
        P2::new(-m.face.cos(), -m.face.sin())
    }

    /// Open, ahead of the ball and wanting it: an arm goes up.
    pub fn calling(&self, slot: usize) -> bool {
        let m = &self.men[slot];
        let Some(l) = self.last.map(usize::from) else { return false };
        let c = &self.men[l];
        if self.stage != Stage::Live || self.kickabout || self.over || !m.on || l == slot
            || c.side != m.side || m.dazed > 0 || self.keeper(slot) || self.held.is_some()
            || (c.at - self.ball).len() > 2. || c.swing > 0
        {
            return false;
        }
        let d = dir(m.side);
        let gap = m.at - self.ball;
        gap.x * d > 1.5
            && (6. ..20.).contains(&gap.len())
            && self.nearest_foe(m.at, m.side).is_none_or(|(f, _)| f > 3.2)
            && self.lane(self.ball, m.at, m.side) > 1.3
    }

    /// Arms up at somebody on the ground, or over one's own head.
    pub fn appealing(&self, slot: usize) -> bool {
        self.men[slot].appeal > 0
    }

    /// How far the tail is off its line behind, radians, positive to the left.
    pub fn lash(&self, slot: usize) -> f32 {
        let m = &self.men[slot];
        let out = m.tip - m.at;
        if m.ways.tail < 0.3 || out.len() < 0.1 {
            return 0.;
        }
        wrap(out.angle() - (m.face + std::f32::consts::PI))
    }

    pub fn claim(&self) -> Option<Claim> {
        self.claim
    }

    pub(super) fn open_claim(&mut self, by: usize, on: usize, how: How) -> Happening {
        let spot = self.men[on].at;
        self.claim = Some(Claim { since: self.tick, by: by as u8, on: on as u8, how, spot });
        self.men[on].appeal = 75;
        // Whoever was looking shouts with them.
        for j in 0..MOST {
            if j != on && self.men[j].side == self.men[on].side && self.saw(j, spot, 12.) {
                self.men[j].appeal = 34;
            }
        }
        Happening::Foul { by: by as u8, on: on as u8, how }
    }

    fn saw(&self, j: usize, spot: P2, within: f32) -> bool {
        let m = &self.men[j];
        let gap = spot - m.at;
        m.on && m.dazed == 0
            && gap.len() < within
            && (gap.len() < 4. || gap.unit().dot(P2::new(m.face.cos(), m.face.sin())) > 0.25)
    }

    /// Feet first or not: who goes down when two meet, and whether it was fair.
    pub(super) fn charged(&self, down: usize, by: usize) -> bool {
        let (a, b) = (self.men[down], self.men[by]);
        if a.side == b.side || self.stage != Stage::Live || self.kickabout {
            return false;
        }
        let has_ball = self.last == Some(down as u8) && (self.ball - a.at).len() < 2.2;
        let way = (a.at - b.at).unit();
        let at_the_man = b.vel.unit().dot(way) > 0.7;
        let from_behind = way.dot(P2::new(a.face.cos(), a.face.sin())) > 0.45;
        let for_the_ball = (self.ball - b.at).len() < (self.ball - a.at).len() + 0.25;
        has_ball && at_the_man && (b.mean || from_behind && !for_the_ball)
    }

    /// Someone with the ball in front of a defender shows one way.
    pub(super) fn sell(&mut self, i: usize, real: P2) -> Option<Happening> {
        let me = self.men[i];
        let (gap, j) = self.nearest_foe(self.ball, me.side)?;
        if gap > 2.4 || self.keeper(j) {
            return None;
        }
        let to_def = (self.men[j].at - self.ball).unit();
        let side = if to_def.x * real.z - to_def.z * real.x >= 0. { 1. } else { -1. };
        let fake = to_def.turned(-side * 0.75);
        self.roll = fake * 1.5 + me.vel * 0.55;
        self.rise = 0.;
        self.touched(i);
        let m = &mut self.men[i];
        m.feint = if side > 0. { -8 } else { 8 };
        m.go = real;
        m.wait = 9;
        m.tricks = 160;
        let def = self.men[j];
        let committed = def.vel.len() / def.pace.max(1.);
        let bites = 0.3 + 0.55 * me.ways.guile - 0.6 * def.skill + 0.25 * committed;
        if self.roll_die() >= bites {
            return None;
        }
        let fell = def.vel.len() > 3.6 && self.roll_die() < 0.45;
        let d = &mut self.men[j];
        d.vel = d.vel + fake * 3.;
        d.wait = d.wait.max(18);
        d.swing = 0;
        if fell {
            d.dazed = 30;
            d.hit = (self.tick, fake * 2.6);
        }
        Some(Happening::Juke { by: i as u8, on: j as u8, down: fell })
    }

    /// The fake is over: the ball goes the other way, if it is still there.
    fn release(&mut self, i: usize) -> Option<Happening> {
        let me = self.men[i];
        if self.stage != Stage::Live || self.last != Some(i as u8) || (self.ball - me.at).len() > 1.4 {
            return None;
        }
        self.roll = me.go * (me.vel.len().max(3.) * 1.15 + 2.2);
        self.rise = 0.;
        self.touched(i);
        self.men[i].wait = 4;
        self.men[i].vel = me.vel.lerp(me.go * me.vel.len().max(3.), 0.6);
        // A long tail and quick feet do not always agree.
        let tangle = 0.01 + 0.12 * (1. - me.skill) * (me.ways.tail / 1.4).min(1.2);
        if me.ways.tail > 0.7 && self.roll_die() < tangle {
            let m = &mut self.men[i];
            m.dazed = 34;
            m.hit = (self.tick, me.go * 2.4);
            return Some(Happening::Trip { down: i as u8, over: i as u8 });
        }
        None
    }

    /// Tempers and temptations, looked at a few times a second.
    fn tempers(&mut self) -> Option<Happening> {
        if self.tick % 3 != 0 || self.claim.is_some() {
            return None;
        }
        let c = self.last.map(usize::from)?;
        let carrier = self.men[c];
        if carrier.dazed > 0 || self.held.is_some() || (self.ball - carrier.at).len() > 1.5 {
            return None;
        }
        let d = dir(carrier.side);
        // Down with nobody's help.
        if let Some((gap, j)) = self.nearest_foe(carrier.at, carrier.side)
            && gap < 1.15
            && !self.keeper(c)
            && carrier.at.x * d > 0.
            && carrier.dives < 2
            && carrier.tricks == 0
            && carrier.vel.len() > 2.5
        {
            let want = (carrier.ways.guile - 0.45).max(0.) * (0.7 - carrier.ways.honest).max(0.) * 0.3;
            if self.roll_die() < want {
                let fall = carrier.vel.unit() * 2.3;
                let m = &mut self.men[c];
                m.dives += 1;
                m.tricks = 240;
                m.dazed = 52;
                m.swing = 0;
                m.feint = 0;
                m.hit = (self.tick, fall);
                self.roll = carrier.vel * 0.7;
                return Some(self.open_claim(j, c, How::Dive));
            }
        }
        // Beaten, with a tail that reaches.
        for i in 0..MOST {
            let m = self.men[i];
            let gap = carrier.at - m.at;
            if !m.on || m.side == carrier.side || m.dazed > 0 || m.sweep > 0 || m.tricks > 0 || self.keeper(i)
                || m.ways.tail < 0.7 || m.ways.tail_kg < 2.5 || m.ways.bite < 0.5
                || gap.len() > m.ways.tail + 0.45 || gap.len() < 0.45
                || gap.dot(carrier.vel) <= 0.
            {
                continue;
            }
            let owed = if m.grudge == c as u8 + 1 { 2.2 } else { 1. };
            let behind = if self.score[m.side as usize] < self.score[carrier.side as usize] { 1.3 } else { 1. };
            // Caught at it once, they think twice.
            let chastened = 1. / (1. + 3. * f32::from(m.fouls));
            if self.roll_die() < (m.ways.bite - 0.5) * 0.15 * owed * behind * chastened {
                let m = &mut self.men[i];
                m.sweep = 10;
                m.tricks = 200;
                m.go = carrier.at + carrier.vel * 0.12;
                m.wait = m.wait.max(16);
                m.swing = 0;
                break;
            }
        }
        None
    }

    /// Where a hip-whip wants the body facing this tick, and how fast it turns.
    pub(super) fn whip(&self, i: usize) -> Option<(f32, f32)> {
        let m = &self.men[i];
        (m.sweep > 0).then(|| {
            let away = (m.at - m.go).angle();
            let turn = wrap(away - m.face);
            (away + 0.8 * if turn >= 0. { 1. } else { -1. }, 22.)
        })
    }

    /// Every tail follows its owner, and meets whoever is in its way.
    fn tails(&mut self) -> Option<Happening> {
        let mut said = None;
        let live = self.stage == Stage::Live && !self.kickabout && !self.over;
        for i in 0..MOST {
            let m = self.men[i];
            if !m.on {
                continue;
            }
            let tail = m.ways.tail;
            let back = self.back(i);
            let old = m.tip;
            if tail < 0.3 || (old - m.at).len() > tail * 1.5 + 0.6 {
                self.men[i].tip = m.at + back * tail;
                continue;
            }
            // Dragged, not steered: the far end comes round late.
            let stiff = if m.sweep > 0 { 0.55 } else { 0.2 };
            let drawn = old.lerp(m.at + back * tail, stiff) - m.at;
            let tip = m.at + if drawn.len() > 1e-3 { drawn.unit() * tail } else { back * tail };
            self.men[i].tip = tip;
            if !live || m.dazed > 0 {
                continue;
            }
            let along = tip - m.at;
            let swing = ((tip - old) * TICKS as f32 - m.vel).len();
            for j in 0..MOST {
                let o = self.men[j];
                if j == i || !o.on || o.dazed > 0 || o.tripped > 0 {
                    continue;
                }
                let t = ((o.at - m.at).dot(along) / along.dot(along).max(1e-4)).clamp(0., 1.);
                if t < 0.4 || (o.at - (m.at + along * t)).len() > 0.26 {
                    continue;
                }
                self.men[j].tripped = 24;
                let meant = m.sweep > 0 && o.side != m.side;
                let speed = swing * t;
                if speed > 7. {
                    // Hooked behind the knees on purpose it takes far less.
                    let lever = if meant { 2.2 } else { 0.75 };
                    let dv = lever * m.ways.tail_kg * speed / o.ways.mass.max(20.);
                    let way = ((tip - old) - m.vel * DT).unit();
                    if dv > 1.45 || meant && dv > 1. {
                        let v = &mut self.men[j];
                        v.dazed = (30. + dv * 6.).min(70.) as u8;
                        v.vel = v.vel * 0.5 + way * dv.min(3.);
                        v.hit = (self.tick, way * dv.min(4.));
                        v.swing = 0;
                        v.feint = 0;
                        said = Some(if meant {
                            self.open_claim(i, j, How::Sweep)
                        } else {
                            Happening::Clobber { down: j as u8, by: i as u8 }
                        });
                    } else if dv > 0.6 {
                        let v = &mut self.men[j];
                        v.vel = v.vel + way * dv;
                        v.wait = v.wait.max(8);
                    }
                } else if o.vel.len() > 3.8 && (o.vel - m.vel).len() > 3. {
                    let run = o.vel.len();
                    let thick = if m.ways.tail_kg > 4. { 0.25 } else { 0. };
                    let odds = (0.04 + 0.06 * (run - 3.8) + thick * 0.3 - 0.2 * o.skill).clamp(0.01, 0.4);
                    if self.roll_die() < odds {
                        let v = &mut self.men[j];
                        v.dazed = (26. + run * 3.) as u8;
                        v.hit = (self.tick, o.vel.unit() * (1.4 + 0.3 * run));
                        v.vel = o.vel * 0.45;
                        v.swing = 0;
                        v.feint = 0;
                        let owner = &mut self.men[i];
                        owner.vel = owner.vel * 0.7;
                        owner.wait = owner.wait.max(6);
                        said = Some(Happening::Trip { down: j as u8, over: i as u8 });
                    }
                }
            }
        }
        said
    }

    /// The argument ends one way or the other.
    fn settle(&mut self) -> Option<Happening> {
        let c = self.claim.filter(|c| self.tick - c.since >= ARGUE)?;
        self.claim = None;
        let (by, on) = (c.by as usize, c.on as usize);
        // A goal, the ball gone out or somebody gone home ends the argument.
        if self.stage != Stage::Live || self.over || !self.men[by].on || !self.men[on].on {
            return None;
        }
        let (accused, fallen) = (self.men[by], self.men[on]);
        let real = c.how != How::Dive;
        let mut weight = 1.;
        let mut owned = false;
        if real {
            let ready = accused.ways.honest - 0.15 - if c.how == How::Sweep { 0.1 } else { 0. };
            owned = self.roll_die() < ready;
            if owned {
                weight += 3.;
            }
        } else {
            weight -= 1.5;
        }
        for j in 0..MOST {
            if j == by || j == on || !self.saw(j, c.spot, if real { 18. } else { 10. }) {
                continue;
            }
            let w = self.men[j];
            let with_fallen = w.side == fallen.side;
            weight += match (real, with_fallen) {
                (true, true) => 1.,
                (true, false) if w.ways.honest > 0.65 => 1.,
                (true, false) if w.ways.honest < 0.4 => -1.,
                (true, false) => 0.,
                (false, true) if w.ways.honest > 0.72 => -0.5,
                (false, true) => 1.,
                (false, false) => -1.5,
            };
        }
        if weight < 2.5 {
            if real {
                self.men[on].grudge = by as u8 + 1;
            }
            self.men[on].appeal = self.men[on].appeal.min(12);
            return Some(Happening::PlayOn { by: c.by, on: c.on, how: c.how });
        }
        let side = fallen.side;
        for m in &mut self.men {
            m.swing = 0;
            m.feint = 0;
            m.sweep = 0;
        }
        if owned {
            self.men[by].appeal = 30;
        }
        if self.men[on].grudge == by as u8 + 1 {
            self.men[on].grudge = 0;
        }
        self.men[by].fouls += 1;
        // Three and you keep goal: the oldest rule on any green.
        let third = real && self.men[by].fouls == IN_GOAL && !self.keeper(by);
        if third
            && let Some(k) = (0..MOST).find(|&k| self.men[k].side == accused.side && self.keeper(k))
        {
            let order = self.men[k].order;
            self.men[k].order = self.men[by].order;
            self.men[by].order = order;
        }
        self.held = None;
        self.end_kick = None;
        self.throw_in = None;
        self.break_to = None;
        self.shot = None;
        self.ball = P2::new(
            c.spot.x.clamp(-HALF_LENGTH + 1., HALF_LENGTH - 1.),
            c.spot.z.clamp(-HALF_WIDTH + 1., HALF_WIDTH - 1.),
        );
        self.height = BALL;
        self.roll = P2::default();
        self.rise = 0.;
        self.stage = Stage::Out { side, restart: false, since: self.tick };
        self.free = true;
        Some(Happening::Given { side, by: c.by, on: c.on, how: c.how, owned, third })
    }

    /// Everything bodies do to each other apart from running into one another.
    pub(super) fn contact(&mut self) -> Option<Happening> {
        let mut said = None;
        for i in 0..MOST {
            let m = &mut self.men[i];
            m.appeal = m.appeal.saturating_sub(1);
            m.tripped = m.tripped.saturating_sub(1);
            m.tricks = m.tricks.saturating_sub(1);
            m.sweep = m.sweep.saturating_sub(1);
            if m.feint != 0 {
                m.feint -= m.feint.signum();
                if m.feint == 0 && m.on && m.dazed == 0 {
                    said = self.release(i).or(said);
                }
            }
        }
        let tails = self.tails();
        let live = self.stage == Stage::Live && !self.kickabout && !self.over;
        let temper = if live { self.tempers() } else { None };
        self.settle().or(tails).or(temper).or(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> Play {
        let mut p = Play::new(11);
        let mut sides = [0u8; MOST];
        for slot in 0..4 {
            sides[slot] = (slot % 2) as u8;
            p.enter(slot, 0, Legs { pace: 5.5, skill: 0.5, nerve: 0.5, wind: 1., ..Legs::default() });
        }
        p.kick_off(sides);
        p.stage = Stage::Live;
        // The two who play out, well away from the keepers.
        for (i, x) in [(0, -16.), (1, 16.), (2, 0.), (3, 0.)] {
            p.men[i].at = P2::new(x, if i == 3 { 6. } else { 0. });
            p.men[i].tip = p.men[i].at;
            p.men[i].target = p.men[i].at;
        }
        p
    }

    fn outfield(p: &Play) -> (usize, usize) {
        let a = (0..4).find(|&i| !p.keeper(i) && p.men[i].side == 0).unwrap();
        let b = (0..4).find(|&i| !p.keeper(i) && p.men[i].side == 1).unwrap();
        (a, b)
    }

    #[test]
    fn a_runner_can_go_headlong_over_a_trailing_tail_and_it_is_no_foul() {
        let mut tripped = 0;
        for seed in 0..40 {
            let mut p = pair();
            p.rng = (seed as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let (a, b) = outfield(&p);
            p.men[a].ways.tail = 1.3;
            p.men[a].ways.tail_kg = 9.;
            p.men[a].at = P2::new(0., 0.);
            p.men[a].face = 0.;
            p.men[a].tip = P2::new(-1.3, 0.);
            p.men[b].at = P2::new(-0.9, -0.2);
            p.men[b].vel = P2::new(0., 5.5);
            p.men[b].skill = 0.3;
            if let Some(Happening::Trip { down, over }) = p.tails() {
                assert_eq!((down as usize, over as usize), (b, a));
                assert!(p.men[b].dazed > 20 && p.men[b].hit.1.z > 1.);
                assert!(p.claim.is_none());
                tripped += 1;
            }
        }
        assert!((2..24).contains(&tripped), "{tripped} of 40 went over");
    }

    #[test]
    fn a_heavy_tail_coming_round_floors_a_youngster_and_a_brush_does_not() {
        for (kg, floored) in [(12., true), (1.2, false)] {
            let mut p = pair();
            let (a, b) = outfield(&p);
            p.men[a].ways.tail = 1.3;
            p.men[a].ways.tail_kg = kg;
            p.men[a].at = P2::new(0., 0.);
            // Facing +x with the tail still out to the side: it has a way to come.
            p.men[a].face = 0.;
            p.men[a].tip = P2::new(0., -1.3);
            p.men[b].at = P2::new(-0.63, -0.9);
            p.men[b].ways.mass = 44.;
            let mut down = false;
            for _ in 0..8 {
                if let Some(Happening::Clobber { down: d, by }) = p.tails() {
                    assert_eq!((d as usize, by as usize), (b, a));
                    down = true;
                }
            }
            assert_eq!(down, floored, "{kg} kg");
            assert_eq!(p.men[b].dazed > 0, floored);
        }
    }

    #[test]
    fn a_sweep_on_purpose_is_a_foul_and_an_honest_side_gives_it() {
        let mut given = 0;
        let mut waved = 0;
        for (honest, seed) in (0..12u64).map(|k| (if k % 2 == 0 { 0.95 } else { 0.05 }, k * 7919 + 3)) {
            let mut p = pair();
            p.rng = seed;
            let (a, b) = outfield(&p);
            for m in &mut p.men {
                m.ways.honest = honest;
            }
            p.men[a].ways = Ways { tail: 1.3, tail_kg: 10., bite: 0.9, honest, ..Ways::default() };
            p.men[a].at = P2::new(0., 0.);
            p.men[a].face = std::f32::consts::FRAC_PI_2;
            p.men[a].tip = P2::new(0., -1.3);
            p.men[b].at = P2::new(-1., 0.3);
            p.men[b].vel = P2::new(-4., 0.);
            p.ball = P2::new(-1.3, 0.3);
            p.last = Some(b as u8);
            p.men[a].sweep = 10;
            p.men[a].go = p.men[b].at;
            for k in (0..4).filter(|&k| k != a && k != b) {
                p.men[k].at = P2::new(-5., if p.men[k].side == 0 { 5. } else { -5. });
                p.men[k].face = (p.men[b].at - p.men[k].at).angle();
            }
            let mut foul = false;
            let mut end = None;
            for _ in 0..80 {
                match p.step() {
                    Some(Happening::Foul { by, on, how: How::Sweep }) => {
                        assert_eq!((by as usize, on as usize), (a, b));
                        foul = true;
                    }
                    Some(h @ (Happening::Given { .. } | Happening::PlayOn { .. })) => end = Some(h),
                    _ => {}
                }
            }
            assert!(foul, "the tail never reached them");
            match end {
                Some(Happening::Given { side, .. }) => {
                    assert_eq!(side, p.men[b].side);
                    assert_eq!(p.men[a].fouls, 1);
                    given += 1;
                    assert!(honest > 0.5);
                }
                Some(Happening::PlayOn { .. }) => {
                    assert_eq!(p.men[b].grudge, a as u8 + 1);
                    waved += 1;
                }
                _ => panic!("nobody settled it"),
            }
        }
        assert!(given >= 2 && waved >= 6, "{given} given, {waved} waved away");
    }

    #[test]
    fn a_free_kick_is_taken_by_the_side_that_was_fouled() {
        let mut p = pair();
        let (a, b) = outfield(&p);
        p.men[b].at = P2::new(3., 2.);
        p.claim = Some(Claim { since: p.tick, by: a as u8, on: b as u8, how: How::Barge, spot: P2::new(3., 2.) });
        for m in &mut p.men[..4] {
            m.ways.honest = 1.;
            m.at = P2::new(5., m.at.z.clamp(-2., 2.));
            m.face = std::f32::consts::PI;
        }
        p.last = Some(a as u8);
        let mut restarted = false;
        for _ in 0..12 * TICKS {
            p.step();
            if let Stage::Out { side, restart: false, .. } = p.stage {
                assert_eq!(side, p.men[b].side);
                assert!(p.free);
                restarted = true;
            } else if restarted {
                break;
            }
        }
        assert!(restarted && p.stage == Stage::Live && !p.free);
        assert_eq!(p.men[p.last.unwrap() as usize].side, p.men[b].side);
    }

    #[test]
    fn the_third_foul_puts_them_in_goal() {
        let mut p = Play::new(3);
        let mut sides = [0u8; MOST];
        for slot in 0..6 {
            sides[slot] = (slot % 2) as u8;
            p.enter(slot, 0, Legs { pace: 5. + slot as f32 * 0.1, skill: 0.5, nerve: 0.5, wind: 1., ..Legs::default() });
        }
        p.kick_off(sides);
        p.stage = Stage::Live;
        let a = (0..6).find(|&i| !p.keeper(i) && p.men[i].side == 0).unwrap();
        let b = (0..6).find(|&i| !p.keeper(i) && p.men[i].side == 1).unwrap();
        for m in &mut p.men[..6] {
            m.ways.honest = 1.;
            m.at = P2::new(2., m.at.z.clamp(-3., 3.));
            m.face = std::f32::consts::PI;
        }
        p.men[a].fouls = IN_GOAL - 1;
        p.claim = Some(Claim { since: p.tick, by: a as u8, on: b as u8, how: How::Barge, spot: P2::default() });
        p.tick = 100;
        let h = (0..40).find_map(|_| p.contact());
        assert!(matches!(h, Some(Happening::Given { third: true, .. })), "{h:?} {:?}", p.claim);
        assert!(p.keeper(a));
    }

    #[test]
    fn a_dummy_can_sit_a_committed_defender_down() {
        let mut sat = 0;
        let mut sold = 0;
        for seed in 0..60 {
            let mut p = pair();
            p.rng = (seed as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let (a, b) = outfield(&p);
            p.men[a].ways.guile = 0.9;
            p.men[a].at = P2::new(0., 0.);
            p.men[a].vel = P2::new(4., 0.);
            p.ball = P2::new(0.5, 0.);
            p.men[b].at = P2::new(2.2, 0.2);
            p.men[b].vel = P2::new(-5., 0.);
            p.men[b].skill = 0.35;
            if let Some(Happening::Juke { by, on, down }) = p.sell(a, P2::new(0.8, -0.6).unit()) {
                assert_eq!((by as usize, on as usize), (a, b));
                sold += 1;
                sat += usize::from(down);
                assert_eq!(p.men[b].dazed > 0, down);
            }
            assert!(p.men[a].feint != 0);
            // The ball comes off the other foot when the fake is done.
            let mut went = false;
            for _ in 0..10 {
                p.men[b].wait = 30;
                p.contact();
                went |= p.roll.len() > 5. && p.roll.z < 0.;
            }
            assert!(went, "the ball never went the real way");
        }
        assert!(sold > 25 && sat > 8 && sat < sold, "{sold} sold, {sat} sat down");
    }

    #[test]
    fn someone_open_and_ahead_calls_for_it() {
        let mut p = pair();
        let (a, b) = outfield(&p);
        p.enter(4, 0, Legs::default());
        p.men[4].order = 9;
        let (carrier, mate) = (a, 4);
        p.men[carrier].at = P2::new(-2., 0.);
        p.ball = P2::new(-1.6, 0.);
        p.last = Some(carrier as u8);
        p.men[mate].at = P2::new(7., -5.);
        for m in p.men.iter_mut().filter(|m| m.side == 1) {
            m.at = P2::new(16., 8.);
        }
        assert!(p.calling(mate));
        p.men[5] = p.men[b];
        p.men[5].at = P2::new(7., -3.);
        assert!(!p.calling(mate), "marked");
        assert!(!p.calling(carrier));
    }
}
