//! Bring a miss back into the box, or take a clearance out to the flag.
//! Keep the ball in the world throughout retrieval and placement.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct EndKick {
    pub(super) corner: bool,
    spot: P2,
    taker: usize,
    pickup: Option<u32>,
    placed: Option<u32>,
}

impl EndKick {
    pub(super) fn arms(self, slot: usize, tick: u32) -> Option<f32> {
        if slot != self.taker || self.placed.is_some() { return None; }
        Some(-1.35 * ((tick - self.pickup?) as f32 / 10.).min(1.))
    }
}

impl Play {
    pub fn restart_name(&self) -> &'static str {
        if let Some(k) = self.end_kick {
            if k.corner { "corner" } else { "goal kick" }
        } else if self.throw_in.is_some() {
            "throw-in"
        } else if self.free {
            "free kick"
        } else if matches!(self.stage, Stage::Out { restart: true, .. }) {
            "kickoff"
        } else {
            "ball"
        }
    }

    pub(super) fn start_end_kick(&mut self, side: u8, end: f32) {
        let corner = dir(side) == end;
        let flank = self.ball.z.signum();
        let spot = if corner {
            P2::new(end * (HALF_LENGTH - 0.4), flank * (HALF_WIDTH - 0.4))
        } else {
            P2::new(end * (HALF_LENGTH - 3.), flank * 2.)
        };
        self.end_kick = None;
        for m in &mut self.men { m.swing = 0; }
        let Some(taker) = (0..MOST)
            .filter(|&i| self.men[i].on && self.men[i].side == side)
            .min_by_key(|&i| {
                let m = self.men[i];
                (m.dazed > 0, self.keeper(i) == corner, ((m.at - self.ball).len() * 100.) as u32)
            }) else { return };
        self.end_kick = Some(EndKick { corner, spot, taker, pickup: None, placed: None });
    }

    pub(super) fn end_plan(&self, k: EndKick, i: usize, side: u8) -> (P2, bool) {
        let m = self.men[i];
        if i == k.taker {
            let to = if k.pickup.is_none() {
                self.ball
            } else if k.placed.is_some() {
                // Leave room for the kicking foot.
                k.spot + k.spot.unit() * 0.62
            } else {
                k.spot
            };
            return (to, (to - m.at).len() > 1.5);
        }
        let ours = m.side == side;
        let d = dir(side);
        let flank = k.spot.z.signum();
        if self.keeper(i) {
            let shade = if k.corner && !ours { flank * 0.8 } else { 0. };
            return (P2::new(-dir(m.side) * (HALF_LENGTH - 1.), shade), true);
        }
        let r = self.outfield(i).0;
        if !k.corner {
            // Split wide to play out, with a longer outlet beyond the press.
            let (depth, width) = if ours {
                [(8., 8.), (9., -8.), (17., -3.), (21., 5.)][r.min(3)]
            } else {
                [(22., 1.), (14., -4.), (11., 5.), (9., -1.)][r.min(3)]
            };
            return (P2::new(d * (depth - HALF_LENGTH), flank * width), true);
        }
        // Start apart, then cross on the taker's approach. A defender
        // follows the actual runner, so a late arrival can leave a gap.
        let mut runs = (0..MOST).filter(|&j| {
            j != k.taker && self.men[j].on && self.men[j].side == side && !self.keeper(j)
        });
        let local = |depth, width| P2::new(d * (HALF_LENGTH - depth), flank * width);
        if !ours {
            if let Some(j) = runs.take(2).nth(r) {
                let runner = self.men[j];
                let ahead = runner.at + runner.vel * (0.1 + m.skill * 0.25);
                let goal = local(0., 0.);
                return (ahead + (goal - ahead).unit() * 1.1, true);
            }
            return (if r == 2 { local(1.6, 2.4) } else { local(7., 3.) }, true);
        }
        let go = k.placed.is_some();
        let to = match runs.position(|j| j == i) {
            Some(0) if go => local(3.4, 2.6),
            Some(0) => local(7., -0.8),
            Some(1) if go => local(4.3, -2.8),
            Some(1) => local(6., 1.7),
            _ => local(11., 4.8),
        };
        (to, true)
    }

    pub(super) fn take_end_kick(&mut self, mut k: EndKick, side: u8) {
        let i = k.taker;
        let m = self.men[i];
        if !m.on || m.side != side || m.dazed > 0 {
            self.start_end_kick(side, k.spot.x.signum());
            return;
        }
        if k.pickup.is_none() {
            if (m.at - self.ball).len() > 0.55 || self.height > 1.5 {
                self.fly();
                return;
            }
            k.pickup = Some(self.tick);
            self.roll = P2::default();
            self.rise = 0.;
        }
        if let Some(placed) = k.placed {
            if m.swing > 0 {
                self.touches();
                if self.stage == Stage::Live { self.fly(); }
                return;
            }
            if self.tick - placed >= 16 && (m.at - k.spot).len() < REACH {
                self.deliver(i, k.corner);
            }
        } else {
            let down = (m.at - k.spot).len() < 0.36 && m.vel.len() < 1.;
            let angle = -k.arms(i, self.tick).unwrap();
            let hands = m.at + P2::new(m.face.cos(), m.face.sin()) * (0.62 * angle.sin());
            let to = if down { k.spot } else { hands };
            self.in_hands(self.ball + (to - self.ball).capped(0.16));
            let height = if down { BALL } else { 1.26 - 0.62 * angle.cos() };
            self.height += (height - self.height).clamp(-0.15, 0.15);
            if down && self.height <= BALL + 0.001 && (self.ball - k.spot).len() < 0.01 {
                self.ball = k.spot;
                self.height = BALL;
                k.placed = Some(self.tick);
            }
        }
        self.end_kick = Some(k);
    }

    fn deliver(&mut self, i: usize, corner: bool) {
        let m = self.men[i];
        let mut best = f32::NEG_INFINITY;
        // With no runner, drive it across goal for a possible deflection.
        let mut aim = P2::new(dir(m.side) * (HALF_LENGTH - 1.), 0.);
        for (j, mate) in self.men.iter().enumerate() {
            if !mate.on || mate.side != m.side || mate.dazed > 0 || j == i || self.keeper(j) { continue; }
            let at = self.pass_target(j);
            let distance = (at - self.ball).len();
            let room = self.nearest_foe(at, m.side).map_or(4., |(d, _)| d.min(4.));
            let depth = dir(m.side) * at.x;
            // A high cross can clear the first marker. A bold taker
            // will look beyond the front runner for the far post.
            let lane = if corner && distance > 7. {
                1. + m.nerve * (distance - 8.) * 0.45
            } else {
                self.lane(self.ball, at, m.side).min(2.)
            };
            let value = if corner {
                room + lane + depth * 0.55 * (0.5 + m.nerve) - distance * 0.17
            } else {
                // A confident keeper can bypass the press. A headwind
                // or a tired kicking leg makes the wide outlet safer.
                let range = 0.29 * m.nerve + 0.05 * m.wind + 0.012 * self.wind.x * dir(m.side);
                room + lane + depth * range - distance * 0.32
            };
            if value > best {
                best = value;
                aim = at;
            }
        }
        let length = (aim - self.ball).len();
        let loft = length > if corner { 7. } else { 13. };
        let speed = if loft { (length * 0.85 + 2.).clamp(8., 17.) } else { Self::pass_speed(length) };
        let err = self.bell() * (0.03 + 0.1 * (1. - m.skill));
        self.wind_up(i, Strike::Pass, aim, speed, f32::from(loft), err, 10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn end_line_restarts_follow_last_touch_to_both_ends() {
        for end in [-1., 1.] {
            for corner in [true, false] {
                let mut p = super::super::tests::squad(42, 5);
                let side = u8::from(end < 0.) ^ u8::from(!corner);
                p.stage = Stage::Live;
                p.last = Some(1 - side);
                p.ball = P2::new(end * (HALF_LENGTH - 0.05), -4.);
                p.roll = P2::new(end * 15., 0.);
                p.fly();
                let k = p.end_kick.unwrap();
                assert_eq!(k.corner, corner);
                assert_eq!(p.keeper(k.taker), !corner);
                assert_eq!(p.men[k.taker].side, side);
                let mut carried = false;
                for _ in 0..15*TICKS {
                    carried |= p.throw_arms(k.taker).is_some() && p.height > 1.;
                    if p.stage == Stage::Live { break; }
                    p.step();
                }
                assert!(carried);
                assert_eq!(p.stage, Stage::Live);
                assert_eq!(p.last, Some(k.taker as u8));
                assert!(p.end_kick.is_none());
                assert!(p.roll.len() > 4.);
                assert!((p.ball - k.spot).len() < 0.65);
                assert!(p.ball.x.abs() < k.spot.x.abs());
                if corner && p.men[k.taker].loft > 0. {
                    assert!(p.rise > 5.);
                }
            }
        }
    }

    #[test]
    fn an_overhead_ball_does_not_draw_the_near_runner() {
        let mut p = super::super::tests::squad(42, 5);
        p.ball = P2::default();
        p.men[0].at = p.ball;
        p.height = 2.6;
        p.rise = 0.;
        p.roll = P2::new(0., 7.);
        let (time, at) = p.meet(0);
        assert!(time >= 0.3 && at.z > 2.);
    }
}
