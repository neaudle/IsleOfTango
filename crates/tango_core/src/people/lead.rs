// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! "Come on, I want to show you something." Somebody the rover has done
//! right by comes over to it where it stands, waves it along and sets off,
//! looking back to see that it is coming. They wait for it, set it on its
//! wheels if it goes over on the way, and when they get there they point,
//! get down, and look too.
//!
//! It is an offer. A rover that does not come gets a shrug, and is asked
//! again another time.

use super::*;
use crate::game::events::PeopleEvent::Showed;

/// Something somebody would take a rover to see.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sight {
    pub who: usize,
    /// What the rover did for them: this errand, delivered.
    pub errand: usize,
    /// Where it is, among the island's places.
    pub place: usize,
    /// Where they stop to look.
    pub stand: Vec2,
    /// And what at.
    pub look: Vec3,
}

/// How near a parked rover has to be for them to come over and ask, m.
pub const ASK: f32 = 12.0;
/// How long the asking takes: a wave, then an arm out the way they mean, s.
const WAVE: f32 = 1.5;
const INVITE: f32 = WAVE + 2.8;
/// They stop for a rover further behind than this, m, and go on when it
/// has closed to this.
const BEHIND: f32 = 10.0;
const CAUGHT_UP: f32 = 6.5;
/// How long they stand waiting for one that is not coming, s.
const PATIENCE: f32 = 40.0;
/// And how long before they ask again, s.
const ANOTHER_TIME: f32 = 150.0;
/// How long they stay and look once there, s.
pub const LOOK: f32 = 30.0;

/// Half the width of a way a rover can follow them along, m, with a little
/// over for how it is driven.
const ROVER_WIDE: f32 = 0.75;

/// On their feet with a rover at their heels: they keep out of its way.
pub(super) fn afoot(p: &Resident) -> bool {
    matches!(p.doing, Doing::ToInvite | Doing::Inviting(_) | Doing::Leading(_))
}

/// How far into pointing at something they are, s.
pub(super) fn pointing(doing: Doing) -> Option<f32> {
    match doing {
        Doing::Inviting(t) => Some(t - WAVE),
        Doing::Showing(t) => Some(t),
        _ => None,
    }
}

fn not_today(p: &mut Resident) {
    p.lead = None;
    p.point = None;
    p.path.clear();
    p.put_off = ANOTHER_TIME;
    p.doing = Doing::Pause(0.0);
}

/// One step of it. Returns how far down they are.
pub(super) fn step(p: &mut Resident, me: usize, a: &mut Around, dt: f32, events: &mut Vec<Event>) -> f32 {
    let Some(sight) = p.lead else {
        p.doing = Doing::Walking;
        return 0.0;
    };
    let r = &*a.rover;
    let rover_at = r.pos.xz();
    let face = r.pos + Vec3::Y * 0.15;
    let to_rover = rover_at - p.at();
    let near = to_rover.length();
    p.target = None;
    p.gaze = Some(face);
    if r.flooded {
        not_today(p);
        return 0.0;
    }
    match p.doing {
        Doing::ToInvite => {
            p.on_way += dt;
            // It drove off, or there is no getting to it.
            if r.vel.length() > 0.8 || near > ASK + 4.0 || p.on_way > 15.0 {
                p.put_off = 6.0;
                p.doing = Doing::Pause(0.0);
            } else if p.walk(a.world, rover_at, 1.9, dt) {
                p.doing = Doing::Inviting(0.0);
                p.wave = WAVE;
            }
            0.0
        }
        Doing::Inviting(t) => {
            p.speed = 0.0;
            if t < WAVE {
                p.turn(heading_to(to_rover), dt);
            } else {
                // The arm goes out the way they mean, and they look back
                // to see that it was understood.
                p.point = Some(Vec3::new(sight.stand.x, p.pos.y + 0.6 * p.build.height, sight.stand.y));
                p.turn(heading_to(sight.stand - p.at()), dt * 0.7);
                if t < WAVE + 1.2 {
                    p.gaze = p.point;
                }
            }
            p.doing = Doing::Inviting(t + dt);
            if t > INVITE {
                p.point = None;
                p.path = path(a.world, p.at(), sight.stand, ROVER_WIDE);
                p.on_way = 0.0;
                p.doing = Doing::Leading(0.0);
            }
            0.0
        }
        Doing::Leading(t) => {
            p.hurry = 1.3;
            if r.tipped() && a.over > 1.5 && near < 40.0 {
                // First things first. They ask again once it is up.
                p.helps_bot = false;
                p.path.clear();
                p.doing = Doing::ToRover;
                return 0.0;
            }
            // One that has gone on in front is not one to wait for.
            let ahead = near < 2.0 * BEHIND && rover_at.distance(sight.stand) < p.at().distance(sight.stand);
            if !ahead && near > if p.speed > 0.1 { BEHIND } else { CAUGHT_UP } {
                // Turn round, wait for it, and wave it on.
                p.speed = (p.speed - 5.0 * dt).max(0.0);
                p.turn(heading_to(to_rover), dt);
                // Once they are round to face it, and every so often after.
                let beat = |t: f32| ((t + 4.2) / 5.0).floor();
                let before = p.on_way;
                p.on_way += dt;
                if beat(before) != beat(p.on_way) {
                    p.wave = 1.6;
                }
                if p.on_way > PATIENCE || near > 90.0 {
                    p.shrug = 1.9;
                    not_today(p);
                }
                return 0.0;
            }
            p.on_way = 0.0;
            // Eyes on the way, with a look back over the shoulder now and then.
            if t.rem_euclid(5.0) > 1.3 {
                p.gaze = None;
            }
            p.doing = Doing::Leading(t + dt);
            let Some(&next) = p.path.first() else {
                p.doing = Doing::Showing(0.0);
                return 0.0;
            };
            let last = p.path.len() == 1;
            if p.walk(a.world, next, if last { 0.2 } else { 0.7 }, dt) {
                p.path.remove(0);
            }
            0.0
        }
        Doing::Showing(t) => {
            p.speed = 0.0;
            p.turn(heading_to(sight.look.xz() - p.at()), dt);
            p.point = (t < POINT).then_some(sight.look);
            // At the thing, at the rover to see what it makes of it, and
            // back to the thing for as long as there is.
            if !(4.0..6.5).contains(&t) {
                p.gaze = Some(sight.look);
            }
            if t < 1.0 && t + dt >= 1.0 {
                events.push(Event::People(Showed(me, sight.place)));
            }
            p.doing = Doing::Showing(t + dt);
            if t > LOOK || (t > POINT && near > 22.0) {
                // Work to get back to. A wave for the rover, if it is still there.
                p.lead = None;
                p.point = None;
                p.wave = 1.8;
                p.doing = Doing::Pause(0.0);
            }
            if t > POINT { 0.75 } else { 0.0 }
        }
        _ => 0.0,
    }
}
