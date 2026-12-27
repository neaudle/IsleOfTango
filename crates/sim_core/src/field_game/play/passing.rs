//! Read the runner and the defender together. A pass over a boot
//! still has to come down somewhere the runner can beat the cover.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Delivery {
    pub aim: P2,
    pub speed: f32,
    pub loft: f32,
    pub value: f32,
}

impl Play {
    /// Attack a cross near goal. Further out, look for a runner to
    /// nod it down to, or take the pace off it for our own next stride.
    pub(super) fn header(&mut self, i: usize) {
        let me = self.men[i];
        let d = dir(me.side);
        let goal = P2::new(d * HALF_LENGTH, 0.);
        let range = (goal - self.ball).len();
        let pressure = self.nearest_foe(self.ball, me.side).map_or(99., |(f, _)| f);
        let mut layoff = None;
        let mut best = 1.3 + me.ways.greed * 2.;
        if range > 4. + 3. * me.nerve && !self.kickabout {
            for (j, o) in self.men.iter().enumerate() {
                if !o.on || o.side != me.side || i == j || o.dazed > 0 || self.keeper(j) {
                    continue;
                }
                let at = o.at + o.vel * (0.35 + 0.45 * me.skill);
                let gap = at - self.ball;
                if !(2. ..=8.).contains(&gap.len()) || at.x.abs() > HALF_LENGTH
                    || at.z.abs() > HALF_WIDTH || self.lane(self.ball, at, me.side) < 0.85
                {
                    continue;
                }
                let space = self.nearest_foe(at, me.side).map_or(5., |(f, _)| f.min(5.));
                let value = space + 0.45 * gap.x * d + o.vel.x * d * me.skill - 0.25 * gap.len();
                if value > best {
                    best = value;
                    layoff = Some(gap);
                }
            }
        }
        let off = self.bell() * (0.4 - 0.27 * me.skill);
        if let Some(gap) = layoff {
            self.roll = gap.unit().turned(off) * (3. + 0.65 * gap.len());
            self.rise = -0.8;
        } else if range > 8. && pressure > 2. && self.rise < 0. && !self.kickabout {
            self.roll = me.vel * 0.65 + self.roll * (0.24 - 0.16 * me.skill);
            self.rise = -1.8;
        } else {
            self.roll = (goal - self.ball).unit().turned(off) * 7.;
            self.rise = 1.5;
        }
        self.touched(i);
        self.men[i].wait = 10;
    }

    pub(super) fn delivery(&self, i: usize, j: usize, dead: bool) -> Option<Delivery> {
        let me = self.men[i];
        let runner = self.men[j];
        let mut aim = self.pass_target(j);
        let mut distance = (aim - self.ball).len();
        if distance < 3. {
            return None;
        }
        let ordinary = Delivery {
            aim,
            speed: Self::pass_speed(distance),
            loft: f32::from(distance > 13.),
            value: 0.,
        };
        if dead || self.kickabout || self.over {
            return (self.lane(self.ball, aim, me.side) >= 1.).then_some(ordinary);
        }

        // A reader sees a closing defender earlier, and also spots the
        // lane that will open behind someone sprinting the wrong way.
        let read = (0.8 * me.skill + 0.2 * me.ways.guile) * (0.7 + 0.3 * me.wind);
        let gap = aim - self.ball;
        let up = gap.x * dir(me.side);
        let breaking = runner.vel.x * dir(me.side) > 1.6 && up > 2.;
        let mut clearance = f32::MAX;
        for o in &self.men {
            if !o.on || o.side == me.side || o.dazed > 0 {
                continue;
            }
            let fraction = |p: P2| ((p - self.ball).dot(gap) / gap.dot(gap)).clamp(0., 1.);
            let arrival = 5. * DT + fraction(o.at) * distance / ordinary.speed;
            let at = o.at + o.vel * (arrival.min(0.85) * read);
            let t = fraction(at);
            let room = (at - self.ball - gap * t).len() + 0.3 * (1. - t);
            clearance = clearance.min(room);
        }
        if clearance >= 0.95 {
            // Zip a contested ball along the ground. A harder reception
            // risks a bad touch, particularly for a tired or slow runner.
            if distance < 13. && clearance < 2.3 && read > 0.4 {
                return Some(Delivery {
                    speed: ordinary.speed + 2. * read,
                    value: -0.12 * (1. - runner.skill),
                    ..ordinary
                });
            }
            return Some(ordinary);
        }

        if read < 0.43 || !(7. ..=19.).contains(&distance) || up < 1. || self.keeper(j) {
            return None;
        }
        // Hang it just over head height. Recompute the lead for this
        // flight, allowing for air resistance and the five-tick swing.
        let time = 1.42 + 0.012 * (distance - 7.);
        let run = runner.target - runner.at;
        let lead = runner.vel.dot(run.unit()).max(0.) * (time + 5. * DT);
        aim = runner.at + run.unit() * lead.min(run.len()).min(7.);
        aim.x = aim.x.clamp(1. - HALF_LENGTH, HALF_LENGTH - 1.);
        aim.z = aim.z.clamp(1. - HALF_WIDTH, HALF_WIDTH - 1.);
        let path = aim - self.ball;
        distance = path.len();
        if !(6. ..=20.).contains(&distance) {
            return None;
        }
        let speed = distance * (1. / time + 0.06);
        let rise = 0.5 * G * (time + DT);
        for o in &self.men {
            if !o.on || o.side == me.side || o.dazed > 0 {
                continue;
            }
            let at = o.at + o.vel * (0.4 * read);
            let along = ((at - self.ball).dot(path) / distance).clamp(0., distance);
            let t = along / speed;
            let t = t * (1. + 0.06 * t);
            let height = BALL + t * (rise - 0.5 * G * (t + DT));
            if (at - aim).len() < 1.6 || height < 2.15 && (at - self.ball - path * (along / distance)).len() < 1. {
                return None;
            }
        }
        Some(Delivery {
            aim, speed, loft: rise,
            value: if breaking { 0.35 * read } else { -0.18 },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel() -> Play {
        let mut p = super::super::tests::squad(17, 3);
        p.stage = Stage::Live;
        p.ball = P2::default();
        p.height = BALL;
        p.roll = P2::default();
        for m in &mut p.men {
            m.at = P2::new(-12., 8.);
            m.vel = P2::default();
            m.dazed = 0;
        }
        p.men[2].at = p.ball;
        p.men[2].skill = 1.;
        p.men[2].wind = 1.;
        p.men[4].at = P2::new(10., 0.);
        p.men[4].target = p.men[4].at;
        p.men[3].at = P2::new(5., 0.);
        p
    }

    #[test]
    fn a_runner_changes_the_header_but_a_marker_can_take_that_away() {
        let mut p = channel();
        p.men[4].at = P2::new(1., 3.);
        p.men[4].vel = P2::new(3., 0.);
        p.height = 1.8;
        p.rise = -3.;
        let mut marked = p;
        marked.men[3].at = P2::new(1.7, 1.5);
        marked.header(2);
        assert!(marked.roll.len() < 1.);
        p.header(2);
        assert!(p.roll.z > 2. && p.roll.x > 2. && p.rise < 0.);
        p.ball = P2::new(15., 0.);
        p.header(2);
        assert!(p.roll.x > 6. && p.rise > 0.);
    }

    #[test]
    fn a_chip_clears_the_marker_and_drops_at_the_boot() {
        let mut p = channel();
        let pass = p.delivery(2, 4, false).unwrap();
        assert!(pass.loft > 1.);
        p.wind_up(2, Strike::Pass, pass.aim, pass.speed, pass.loft, 0., 5);
        p.strike(2);
        for _ in 0..60 {
            p.fly();
            if (p.ball.x - 5.).abs() < REACH {
                assert!(p.height > 2.);
            }
            if p.ball.x >= 9.9 {
                assert!(p.height < 1.);
                return;
            }
        }
        panic!("short delivery");
    }

    #[test]
    fn read_the_closing_lane_and_check_the_landing() {
        let mut p = channel();
        p.men[3].at.z = 2.;
        p.men[3].vel.z = -3.;
        assert!(p.delivery(2, 4, false).unwrap().loft > 1.);
        p.men[5].at = P2::new(10., 1.);
        assert!(p.delivery(2, 4, false).is_none());
        p.men[5].at.z = 8.;
        p.men[2].skill = 0.1;
        assert_eq!(p.delivery(2, 4, false).unwrap().loft, 0.);
        p.men[2].skill = 1.;
        p.men[3].vel.z = 3.;
        assert_eq!(p.delivery(2, 4, false).unwrap().loft, 0.);
    }
}
