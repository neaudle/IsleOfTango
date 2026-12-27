//! A touchline seat with room to see the next pass.
use super::*;
use crate::View;

pub(crate) struct Broadcast {
    opened: u64,
    last: f64,
    wide: bool,
}

impl Broadcast {
    pub fn start(feed: &Feed, game: &FieldGame, v: &mut View) -> Self {
        let mut camera = Self { opened: game.opened, last: 0., wide: false };
        camera.angle(v, false);
        camera.track(feed, game, v, 1.);
        v.focus = v.aim;
        v.span = v.zoom;
        v.clearance = default();
        camera
    }

    pub fn wide(&self) -> bool {
        self.wide
    }

    pub fn angle(&mut self, v: &mut View, wide: bool) {
        self.wide = wide;
        v.yaw = 0.;
        v.tilt = if wide { 0.88 } else { 0.64 };
        v.zoom = if wide { 36. } else { 17. };
    }

    pub fn frame(&mut self, now: f64, feed: &Feed, v: &mut View) -> bool {
        let Some(game) = feed.view.field_game.as_ref().filter(|g| g.opened == self.opened) else {
            return false;
        };
        let dt = (now - self.last).clamp(0., 0.1) as f32;
        self.last = now;
        self.track(feed, game, v, 1. - (-5. * dt).exp());
        true
    }

    fn track(&self, feed: &Feed, game: &FieldGame, v: &mut View, alpha: f32) {
        let origin = pitch(&feed.data, game.room);
        let target = if self.wide || !game.phase.live() {
            Vec3::Z * 2.
        } else {
            seen(feed, game, |a, b, t| {
                let ball = flat(a.ball.lerp(b.ball, t));
                if let Stage::Goal { since, scorer, .. } = a.stage {
                    // Let the finish register, then follow the scorer back
                    // towards halfway before the ball resets to the centre.
                    let elapsed = (a.tick - since) as f32 / play::TICKS as f32;
                    let turn = ((elapsed - 1.) / 3.).clamp(0., 1.);
                    let runner = flat(a.men[scorer as usize].at);
                    let mut at = framing(ball, Vec3::ZERO);
                    let halfway = Vec3::new(10. * ball.x.signum(), 0.8, 1.6);
                    at = at.lerp(halfway, turn);
                    at.z += (runner.z * 0.3).clamp(-2., 2.) * turn;
                    at
                } else {
                    framing(ball, flat(a.roll.lerp(b.roll, t)))
                }
            })
        };
        v.aim = v.aim.lerp(origin + target, alpha);
    }
}

fn framing(ball: Vec3, velocity: Vec3) -> Vec3 {
    // Lead a cross but suppress the quick reversals at a dribbler's feet.
    // At either end hold both posts and the edge of the box. Keep a little
    // more turf on the near side where the score strip takes up space.
    let lead = (velocity * 0.24).clamp_length_max(3.);
    // A miss can travel five metres behind the line. Keep the
    // keeper fetching it clear of the edge, even on a 4:3 display.
    let limit = 12. + (ball.x.abs() - HALF_LENGTH).clamp(0., 4.);
    Vec3::new(
        (ball.x + lead.x).clamp(-limit, limit),
        0.8,
        (ball.z + lead.z) * 0.59 + 1.6,
    )
}
