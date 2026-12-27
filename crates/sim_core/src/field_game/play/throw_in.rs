//! The ball keeps running after it crosses. Fetch it wherever it stops,
//! but come back to the crossing to put it in play.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct ThrowIn {
    spot: P2,
    pub(super) taker: usize,
    runner: Option<usize>,
    pickup: Option<u32>,
    windup: Option<u32>,
    pub(super) aim: P2,
    released: Option<u32>,
}

const RELEASE: u32 = 33;

impl ThrowIn {
    pub(super) fn winding(self) -> bool {
        self.windup.is_some() && self.released.is_none()
    }

    fn mark(self) -> P2 {
        P2::new(self.spot.x, self.spot.z.signum() * (HALF_WIDTH + 0.26))
    }

    fn short(self, side: u8) -> P2 {
        let d = dir(side);
        let along = if self.spot.x * d > HALF_LENGTH - 6. { -4. } else { 5. };
        self.spot + P2::new(along * d, -4. * self.spot.z.signum())
    }

    fn arms(self, tick: u32) -> Option<f32> {
        let lift = tick.saturating_sub(self.pickup?) as f32;
        if let Some(at) = self.released {
            let age = tick.saturating_sub(at);
            return (age < 16).then_some(-2.45 * (1. - age as f32 / 16.).powi(2));
        }
        let t = tick.saturating_sub(self.windup.unwrap_or(tick)) as f32;
        Some(-1.35 * (lift / 10.).min(1.) - 2. * (t / 20.).min(1.)
            + 0.9 * ((t - 26.).max(0.) / 7.).powi(2))
    }
}

impl Play {
    pub fn throw_arms(&self, slot: usize) -> Option<f32> {
        if let Some(k) = self.end_kick { return k.arms(slot, self.tick); }
        self.throw_in.filter(|t| t.taker == slot)?.arms(self.tick)
    }

    /// The short option shows a hand even if the throw goes long.
    pub fn asking_for_throw(&self, slot: usize) -> bool {
        self.throw_in.is_some_and(|t| {
            t.runner == Some(slot) && t.pickup.is_some() && t.released.is_none()
        })
    }

    pub(super) fn start_throw(&mut self, side: u8, spot: P2) {
        for m in &mut self.men {
            m.swing = 0;
        }
        let mut field = (0..MOST)
            .filter(|&i| self.men[i].on && self.men[i].side == side)
            .collect::<Vec<_>>();
        let keep_back = field.len() > 2;
        field.sort_by_key(|&i| {
            let m = self.men[i];
            (m.dazed > 0, keep_back && self.keeper(i), ((m.at - spot).len() * 100.) as u32)
        });
        let Some(&taker) = field.first() else { return };
        self.throw_in = Some(ThrowIn {
            spot, taker,
            runner: field.get(1).copied(),
            pickup: None, windup: None, released: None, aim: spot,
        });
    }

    pub(super) fn throw_plan(&self, t: ThrowIn, i: usize, side: u8) -> (P2, bool) {
        let m = self.men[i];
        if i == t.taker {
            let to = if t.pickup.is_none() { self.ball } else { t.mark() };
            return (to, (m.at - to).len() > 2.);
        }
        if t.runner == Some(i) {
            return (t.short(side), true);
        }
        let own = m.side == side;
        let mut to = self.anchor(i, own, false);
        if self.keeper(i) {
            to = P2::new(-dir(m.side) * (HALF_LENGTH - 1.5), 0.);
        } else if !own && t.runner.is_some() && self.nearest_foe(t.short(side), side).is_some_and(|(_, k)| k == i) {
            // Shade the short option from the goal side.
            to = t.short(side) + P2::new(dir(side) * 1.4, -t.spot.z.signum());
        }
        (to, false)
    }

    fn throw_target(&self, t: ThrowIn, side: u8) -> P2 {
        let mut best = f32::NEG_INFINITY;
        let mut target = t.short(side);
        for (j, m) in self.men.iter().enumerate() {
            if !m.on || m.side != side || m.dazed > 0 || j == t.taker { continue; }
            let aim = self.pass_target(j);
            let gap = aim - t.spot;
            if gap.len() > 13. || gap.z.abs() < 2. { continue; }
            let room = self.nearest_foe(aim, side).map_or(4., |(d, _)| d.min(4.));
            let value = room + self.lane(t.spot, aim, side).min(2.)
                + self.men[t.taker].nerve * dir(side) * gap.x * 0.4 - gap.len() * 0.15;
            if value > best {
                target = aim;
                best = value;
            }
        }
        target
    }

    pub(super) fn take_throw(&mut self, mut t: ThrowIn, side: u8) {
        let m = self.men[t.taker];
        if !m.on || m.side != side || m.dazed > 0 {
            self.start_throw(side, t.spot);
            self.fly();
            return;
        }
        if t.pickup.is_none() {
            if (self.ball - m.at).len() > 0.55 || self.height > 1.5 {
                self.fly();
                return;
            }
            t.pickup = Some(self.tick);
        }
        self.roll = P2::default();
        self.rise = 0.;
        if t.windup.is_none() && (m.at - t.mark()).len() < 0.11 && m.vel.len() < 0.4
            && self.tick - t.pickup.unwrap() >= 10
        {
            t.windup = Some(self.tick);
            t.aim = self.throw_target(t, side);
        }
        let angle = -t.arms(self.tick).unwrap();
        let hands = m.at + P2::new(m.face.cos(), m.face.sin()) * (0.62 * angle.sin());
        self.in_hands(self.ball + (hands - self.ball).capped(0.14));
        let height = 1.26 - 0.62 * angle.cos();
        self.height += (height - self.height).clamp(-0.15, 0.15);
        if t.windup.is_some_and(|at| self.tick - at >= RELEASE) {
            let gap = t.aim - self.ball;
            let time = 0.65 + gap.len() * 0.042;
            self.roll = gap.turned(self.bell() * (1. - m.skill) * 0.18) * (1.06 / time);
            self.rise = (0.55 - self.height) / time + G * (time + DT) * 0.5;
            self.touched(t.taker);
            t.released = Some(self.tick);
        }
        self.throw_in = Some(t);
    }
}
