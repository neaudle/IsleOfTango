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
    pub(super) fn shot_corner(&mut self, team: u8, from: P2) -> P2 {
        let goal = P2::new(dir(team) * HALF_LENGTH, 0.);
        let keeper = (0..MOST)
            .find(|&j| self.men[j].side != team && self.keeper(j))
            .map(|j| self.men[j].at);
        // The corner whose line passes the keeper by the wider margin.
        let corner = |side: f32| goal + P2::new(0., side * (GOAL_HALF - 0.45));
        let margin = |side: f32| {
            keeper.map_or(0., |k| {
                let way = (corner(side) - from).unit();
                let off = k - from;
                (off.x * way.z - off.z * way.x).abs()
            })
        };
        let gap = margin(1.) - margin(-1.);
        let side = if gap.abs() < 0.3 {
            if self.roll_die() < 0.5 { 1. } else { -1. }
        } else {
            gap.signum()
        };
        corner(side)
    }

    /// Start the swing before the ball arrives. No touch or reservation:
    /// a defender can still take it and the boot can swing through air.
    pub(super) fn first_time(&mut self, chasers: [Option<usize>; 2]) {
        if self.stage != Stage::Live || self.over || self.kickabout || self.held.is_some()
            || self.shot.is_some() || self.height > 0.65 || self.rise.abs() > 2.
        {
            return;
        }
        let Some(last) = self.last.map(usize::from) else { return };
        let side = self.men[last].side;
        let Some(i) = chasers[side as usize] else { return };
        let m = self.men[i];
        if i == last || m.swing > 0 || m.wait > 0 || m.feint != 0 || m.sweep > 0
            || m.appeal > 0 || self.keeper(i) || self.roll.len() < 3.
        {
            return;
        }

        // Leave room for the plant foot. A runner crossing the path
        // has a much smaller window than one coming straight onto it.
        const SWING: u8 = 8;
        let delay = f32::from(SWING - 1) * DT;
        let from = self.ball_at(delay);
        let relative = self.roll - m.vel;
        let gap = m.at - self.ball;
        let reach = m.at + m.vel * delay - from;
        let read = (0.8 * m.skill + 0.2 * m.ways.guile) * (0.65 + 0.35 * m.wind);
        if gap.len() < REACH + 0.1 || gap.dot(relative) <= 0.
            || reach.len() > 0.55 + 0.28 * read || reach.dot(relative.unit()) < -0.15
        {
            return;
        }

        let d = dir(side);
        let goal = P2::new(d * HALF_LENGTH, 0.);
        let range = (goal - from).len();
        let facing = P2::new(m.face.cos(), m.face.sin());
        let pressure = self.nearest_foe(from, side).map_or(99., |(f, _)| f);
        let hurried = (2. - pressure).max(0.);
        let error = 0.04 + 0.19 * (1. - read) + 0.035 * hurried;
        // Turn a square ball or cutback towards the open post.
        if range < 6. + 5. * m.nerve && (goal.x - from.x) * d > 0.5 * range
            && facing.dot((goal - from).unit()) > -0.65
        {
            let aim = self.shot_corner(side, from);
            if self.lane(from, aim, side) > 0.65 {
                let err = self.bell() * error;
                let loft = 0.3 + self.roll_die() * 1.3;
                self.wind_up(i, Strike::Shot, aim, 13. + 5. * m.nerve, loft, err, SWING);
                return;
            }
        }

        // A runner can be the original passer going round their marker
        // or someone else entirely. Look for a lane at the time of the
        // redirect, while the opposition is still moving to the first ball.
        let mut best = 3.4 + 2. * m.ways.greed - 2. * read - hurried;
        let mut outlet = None;
        for (j, o) in self.men.iter().enumerate() {
            if !o.on || j == i || o.side != side || o.dazed > 0 || self.keeper(j)
                || o.vel.len() < 1.2 || o.vel.dot(o.target - o.at) <= 0.
            {
                continue;
            }
            let aim = self.lead_run(o, from, delay);
            let path = aim - from;
            let len = path.len();
            let advance = path.x * d;
            if !(2.5..=13.).contains(&len) || advance < -2.
                || facing.dot(path.unit()) < -0.25 - 0.55 * read
            {
                continue;
            }
            let speed = Self::pass_speed(len) + 0.8;
            let mut room = 4_f32;
            for foe in &self.men {
                if !foe.on || foe.side == side || foe.dazed > 0 {
                    continue;
                }
                let along = (foe.at - from).dot(path.unit()).clamp(0., len);
                let at = foe.at + foe.vel * (delay + read * (along / speed).min(0.6));
                let foot = (at - from).dot(path.unit()).clamp(0., len);
                room = room.min((at - from - path.unit() * foot).len());
            }
            let value = room + 0.4 * advance + 0.35 * o.vel.x * d - 0.12 * len;
            if room > 0.8 && value > best {
                best = value;
                outlet = Some((aim, speed));
            }
        }
        if let Some((aim, speed)) = outlet {
            let err = self.bell() * error;
            self.wind_up(i, Strike::Pass, aim, speed, 0., err, SWING);
        }
    }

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

    fn incoming() -> Play {
        let mut p = channel();
        p.last = Some(4);
        p.ball = P2::new(-1.9, 0.);
        p.roll = P2::new(7., 0.);
        p.rise = 0.;
        p.men[2].face = 0.;
        p.men[2].wait = 0;
        p.men[4].at = P2::new(-6., 0.);
        p.men[3].at = P2::new(6., -3.);
        p.men[0].at = P2::new(2., 4.);
        p.men[0].target = P2::new(9., 4.);
        p.men[0].vel = P2::new(3., 0.);
        // The first arrival in a side keeps goal. Make the runner an outfielder.
        p.men[0].order = 8;
        p.men[4].order = 0;
        p
    }

    #[test]
    fn see_the_third_runner_before_the_ball_arrives() {
        let mut p = incoming();
        let mut covered = p;
        covered.men[3].at = P2::new(2.5, 2.);
        covered.first_time(covered.chasers());
        assert_eq!(covered.men[2].swing, 0);
        let touches = p.men[2].touches;
        p.step();
        assert!(p.men[2].swing > 0 && p.men[2].aim.x > 4.);
        assert_eq!(p.last, Some(4));
        assert!(p.roll.x > 6. && p.roll.z.abs() < 0.1);
        let mut missed = p;
        missed.roll = P2::new(0., -9.);
        for _ in 0..7 {
            p.step();
            missed.step();
        }
        assert_eq!(p.men[2].touches, touches + 1);
        assert!(p.men[2].met && p.roll.z > 2.);
        assert!(!missed.men[2].met && missed.men[2].touches == touches);
    }

    #[test]
    fn turn_a_low_cross_into_a_shot_but_let_a_high_one_fly() {
        let mut p = incoming();
        p.men[2].at = P2::new(12., 0.);
        p.ball = P2::new(12., -1.9);
        p.roll = P2::new(0., 7.);
        p.height = 1.7;
        p.first_time(p.chasers());
        assert_eq!(p.men[2].swing, 0);
        p.height = BALL;
        for _ in 0..8 {
            p.step();
        }
        assert_eq!(p.shot, Some(2));
        assert!(p.roll.x > 10.);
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
