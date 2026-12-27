//! Going through a shed wall, and making it right.
//!
//! A boarded wall stops the bot like any other until it is hit hard
//! enough; then the bot goes through, the boards fly, and the gap is there
//! to drive in and out of (`crate::shed`). What the island makes of it is
//! `sim_core::bot_shed`: the owner may know or guess, and asks the bot to
//! make it right when the two next meet. The bot answers with its arm.
//! The mend is done by hand: grip a board off the stack, hold it across
//! the gap and keep still while the owner nails it. Where on the board
//! the claw took hold decides how it hangs, and it is nailed as it hangs.
use super::gestures::Sign;
use super::hand::Hold;
use super::*;
use crate::shed::{self, GAP, HIGH, PLANK};
use sim_core::{Blame, Hole, Mend, Plank};
use std::time::Instant;

/// How fast the bot must meet a boarded wall to go through it, m/s.
pub(super) const BREACH: f32 = 3.6;
/// The bot, to a shed wall: half its width.
const WHEELS: f32 = 0.45;
/// Seconds a board must be held still before the first nail, and between
/// blows.
const STEADY: f32 = 0.45;
const BLOW: f32 = 0.42;
const BLOWS: u8 = 3;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Board {
    hole: u32,
    /// Metres from the board's middle to where the claw has it.
    grip: f32,
    /// How it hangs, radians, and how fast that is changing.
    tilt: f32,
    tilt_v: f32,
    /// The claw's speed along the wall last frame.
    swung: f32,
}

#[derive(Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Mending {
    /// Holes already raised with their owner, and seconds until again.
    met: Vec<(u32, f32)>,
    board: Option<Board>,
    steady: f32,
    blows: u8,
    #[serde(skip)]
    blow: Option<Instant>,
    /// A board nailed that the island has not counted yet: the hole, how
    /// many it had, and seconds left to wait.
    sent: Option<(u32, usize, f32)>,
    #[serde(skip)]
    note: Option<(&'static str, f32)>,
    /// A sideways step into the gap just made, for `roll` to take.
    shift: Vec3,
    /// The fastest the rig's bot has gone.
    fastest: f32,
    /// The rehearsal rig's shed: home, wall, the wall's middle, the way
    /// out through it, and seconds staged.
    #[serde(skip)]
    stage: Option<(usize, u8, Vec3, Vec3, f32)>,
}

fn first(feed: &Feed, who: usize) -> &str {
    let name = feed.data.people[who].name.as_str();
    name.split(' ').next().unwrap_or(name)
}

impl Rover {
    /// A shed wall in the way of the wheels. At speed the bot goes through
    /// it and this says the way is clear.
    pub(super) fn shed_blocks(&mut self, feed: &Feed, next: Vec3, step: Vec3) -> bool {
        let Some(hit) = shed::hit(feed, next, WHEELS, false) else { return false };
        let way = step.normalize_or_zero();
        let closing = self.velocity().dot(hit.out).abs();
        let Some(gap) = hit.gap.filter(|_| closing >= BREACH) else { return true };
        let Some((mid, along, _, _)) = shed::of(hit.room).map(|s| s.wall(hit.wall)) else { return true };
        let at = mid + along * hit.along + Vec3::Y * 0.4;
        let cm = shed::burst(&hit, gap, at, way, self.velocity().length());
        let saw = self.shed_witness(feed, hit.room, at);
        let _ = feed.input.try_send(Cmd::RoverBreach(hit.room, hit.wall, cm, saw));
        // The boards take half its way off, and the load goes on without it.
        self.breach_blow(feed, way);
        // It comes out square in the gap it made.
        self.mend.shift = along * (gap - hit.along);
        self.mend.note = Some(("Straight through the wall", 4.));
        false
    }

    pub(super) fn shed_shift(&mut self) -> Vec3 {
        std::mem::take(&mut self.mend.shift)
    }

    /// Who knows: someone of the house who is in and up hears it; failing
    /// that, whoever is close by.
    fn shed_witness(&self, feed: &Feed, room: usize, at: Vec3) -> Option<usize> {
        let (d, f) = (&feed.data, &feed.view);
        let up = |i: usize| {
            let (p, a) = (&d.people[i], &f.poses[i]);
            p.is_active() && p.born_at.is_none() && a.act != sim_core::Act::Sleep && a.voyage.is_none()
        };
        let people = || (0..d.people.len().min(f.poses.len())).filter(|&i| up(i));
        people()
            .filter(|&i| d.people[i].home == room && f.poses[i].room == room && d.people[i].machine.is_none())
            .min_by_key(|&i| (f.poses[i].yard.is_none(), i))
            .or_else(|| {
                people()
                    .map(|i| (i, crate::location(feed, i)))
                    .filter(|(_, p)| (*p - at).with_y(0.).length() < 18. && (p.y - at.y).abs() < 3.)
                    .min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))
                    .map(|(i, _)| i)
            })
    }

    /// The hole being mended this minute: agreed, with its owner out by it.
    fn mend_job<'a>(&self, feed: &'a Feed) -> Option<(&'a Hole, shed::Shed)> {
        let f = &feed.view;
        f.rover_holes.iter().find_map(|h| {
            let out = h.mend == Mend::Agreed
                && h.owner.is_some_and(|o| f.poses.get(o).is_some_and(|p| p.yard == Some(sim_core::Doorstep::Patch)));
            out.then(|| shed::of(h.home).map(|s| (h, s))).flatten()
        })
    }

    /// Boards still on the stack.
    fn boards_left(&self, h: &Hole) -> usize {
        let pending = usize::from(self.mend.board.is_some())
            + usize::from(self.mend.sent.is_some_and(|(id, had, _)| id == h.id && h.planks.len() == had));
        sim_core::BOARDS.saturating_sub(h.planks.len() + pending)
    }

    /// The jaws shut near the stack: the top board is in them.
    pub(super) fn board_grip(&mut self, feed: &Feed, world: Vec3) -> bool {
        let Some((h, shed)) = self.mend_job(feed) else { return false };
        let left = self.boards_left(h);
        if left == 0 || self.mend.board.is_some() {
            return false;
        }
        let (at, along) = shed::stack_at(feed, &shed, h);
        let top = at + Vec3::Y * (0.04 * left as f32);
        let s = (world - top).dot(along).clamp(-PLANK.x / 2., PLANK.x / 2.);
        if world.distance(top + along * s) > hand::GRAB + 0.12 {
            return false;
        }
        self.mend.board = Some(Board { hole: h.id, grip: s.clamp(-0.95, 0.95), tilt: 0., tilt_v: 0., swung: 0. });
        self.hand.hold = Some(Hold::Board);
        true
    }

    /// The claw over the stack with nothing in it.
    pub(super) fn board_in_reach(&self, feed: &Feed) -> bool {
        let Some((h, shed)) = self.mend_job(feed) else { return false };
        let left = self.boards_left(h);
        if left == 0 || self.mend.board.is_some() || self.hand.hold.is_some() {
            return false;
        }
        let (at, along) = shed::stack_at(feed, &shed, h);
        let top = at + Vec3::Y * (0.04 * left as f32);
        let world = self.claw();
        let s = (world - top).dot(along).clamp(-PLANK.x / 2., PLANK.x / 2.);
        world.distance(top + along * s) <= hand::GRAB + 0.12
    }

    /// Put the board back: the jaws opened, or the bot was taken off.
    pub(super) fn board_drop(&mut self) {
        self.mend.board = None;
        self.mend.steady = 0.;
        self.mend.blows = 0;
    }

    /// One frame of everything to do with a broken shed. Takes the arm's
    /// sign when an owner is waiting on an answer.
    pub(super) fn mend_step(&mut self, feed: &Feed, sign: Option<Sign>, dt: f32) -> Option<Sign> {
        let f = &feed.view;
        let m = &mut self.mend;
        m.met.retain_mut(|(_, left)| {
            *left -= dt;
            *left > 0.
        });
        if let Some((_, left)) = &mut m.note {
            *left -= dt;
            if *left <= 0. {
                m.note = None;
            }
        }
        if let Some((id, had, left)) = &mut m.sent {
            *left -= dt;
            let counted = f.rover_holes.iter().find(|h| h.id == *id).is_none_or(|h| h.planks.len() > *had);
            if counted || *left <= 0. {
                m.sent = None;
            }
        }
        if self.hand.hold != Some(Hold::Board) && self.mend.board.is_some() {
            self.board_drop();
        }
        let hammering = self.board_step(feed, dt);
        shed::set_bench(shed::Bench {
            held: self.board_pose(feed),
            hammering,
            blow: self.mend.blow,
            taken: usize::from(self.mend.board.is_some()) + usize::from(self.mend.sent.is_some()),
        });
        if f.rover_holes.is_empty() {
            return sign;
        }
        let pos = self.pos;
        let near = |who: usize, reach: f32| {
            let awake = f.poses.get(who).is_some_and(|p| p.act != sim_core::Act::Sleep && p.voyage.is_none());
            let at = crate::location(feed, who);
            awake && (at - pos).with_y(0.).length() < reach && (at.y - pos.y).abs() < 2.5
        };
        // An owner waiting on an answer gets the arm's next sign.
        if let Some(h) = f.rover_holes.iter().find(|h| h.mend == Mend::Asked && h.owner.is_some_and(|o| near(o, 12.))) {
            if let Some(sign) = sign {
                let _ = feed.input.try_send(Cmd::RoverShedAnswer(h.id, sign == Sign::Nod));
                self.mend.met.push((h.id, 600.));
                return None;
            }
            if !self.mend.met.iter().any(|(id, _)| *id == h.id) {
                // Said once already and the bot wandered off: say it again.
                let _ = feed.input.try_send(Cmd::RoverShedMeet(h.id));
                self.mend.met.push((h.id, 90.));
            }
            return sign;
        }
        if self.speed.abs() > 3. || !self.hand.idle() {
            return sign;
        }
        for h in &f.rover_holes {
            let (Some(owner), Some(blame)) = (h.owner, h.blame) else { continue };
            if !h.open() || self.mend.met.iter().any(|(id, _)| *id == h.id) || !near(owner, 7.) {
                continue;
            }
            let due = match (blame, h.mend) {
                (Blame::Rover, Mend::Open) => true,
                (Blame::Rover, Mend::Refused) => f.minute >= h.since + 30,
                (_, Mend::Open) => true,
                _ => false,
            };
            if due {
                let _ = feed.input.try_send(Cmd::RoverShedMeet(h.id));
                // An owner who blames something else says so once.
                self.mend.met.push((h.id, if blame == Blame::Rover { 40. } else { 900. }));
                break;
            }
        }
        sign
    }

    /// The held board swings, settles, and is nailed when it is held
    /// still across the gap. Gives the home whose owner is hammering.
    fn board_step(&mut self, feed: &Feed, dt: f32) -> Option<usize> {
        let job = self.mend_job(feed).map(|(h, s)| (h.id, h.home, h.planks.len(), shed::gap_at(&s, h)));
        let claw = self.claw();
        let swing = self.hand.swing;
        let speed = self.speed.abs();
        let Some(b) = &mut self.mend.board else { return None };
        let Some((id, home, had, (foot, along, out))) = job.filter(|j| j.0 == b.hole) else {
            // The owner went in, or the job is someone else's now.
            self.hand.hold = None;
            self.hand.shut = false;
            self.board_drop();
            return None;
        };
        // It hangs from where it was gripped: taken off its middle, the
        // long end droops. The arm's own starts and stops set it rocking.
        let hang = b.grip * 0.42;
        let along_v = swing.dot(along);
        b.tilt_v += ((hang - b.tilt) * 55. - b.tilt_v * 5.5) * dt - (along_v - b.swung) * 0.55;
        b.swung = along_v;
        b.tilt = (b.tilt + b.tilt_v * dt).clamp(-0.75, 0.75);
        let lean = Quat::from_axis_angle(out, b.tilt) * along;
        let centre = claw - Vec3::Y * 0.1 - lean * b.grip;
        let rel = centre - foot;
        let (s, d, up) = (rel.dot(along), rel.dot(out), rel.y);
        let across = d > -0.25 && d < 0.45 && s.abs() < GAP / 2. - 0.1 && up > 0.05 && up < HIGH + 0.3;
        let still = swing.length() < 0.45 && speed < 0.3 && b.tilt_v.abs() < 0.5;
        let m = &mut self.mend;
        if !(across && still) {
            if m.blows > 0 {
                m.note = Some(("Hold it still", 2.5));
            }
            m.steady = 0.;
            m.blows = 0;
            return None;
        }
        m.steady += dt;
        if m.steady < STEADY + BLOW * f32::from(m.blows) {
            return (m.steady > 0.15).then_some(home);
        }
        m.blows += 1;
        m.blow = Some(Instant::now());
        if m.blows < BLOWS {
            return Some(home);
        }
        let b = m.board.take().unwrap();
        let plank = Plank {
            along: (s * 100.).round() as i16,
            up: (up * 100.).round() as i16,
            tilt: b.tilt.to_degrees().round().clamp(-35., 35.) as i8,
        };
        let _ = feed.input.try_send(Cmd::RoverShedBoard(id, plank));
        m.sent = Some((id, had, 4.));
        m.steady = 0.;
        m.blows = 0;
        self.hand.hold = None;
        self.hand.shut = false;
        Some(home)
    }

    /// Where the board in the claw is, for `shed::draw`.
    fn board_pose(&self, feed: &Feed) -> Option<(Vec3, Quat)> {
        let b = self.mend.board.as_ref()?;
        let (h, s) = self.mend_job(feed)?;
        let (_, along, out) = shed::gap_at(&s, h);
        let lean = Quat::from_axis_angle(out, b.tilt);
        let centre = self.claw() - Vec3::Y * 0.1 - lean * along * b.grip;
        let flat = Quat::from_mat3(&Mat3::from_cols(along, Vec3::Y, along.cross(Vec3::Y)));
        Some((centre, lean * flat))
    }

    /// A development rig for stills (`rehearse.rs`, `shed=1|2`). Gives two
    /// points to frame and the driver's seat.
    pub fn stage_shed(&mut self, feed: &Feed, aim: Vec3, mode: u8, keys: &str, dt: f32) -> Option<(Vec3, Vec3, Transform)> {
        let f = &feed.view;
        if f.salt_stops.is_empty() {
            return None;
        }
        let at_home = |room: usize| {
            (0..feed.data.people.len().min(f.poses.len())).find(|&i| {
                let p = &feed.data.people[i];
                p.home == room && p.is_active() && p.machine.is_none() && p.born_at.is_none()
                    && f.poses[i].room == room && f.poses[i].act != sim_core::Act::Sleep
            })
        };
        if self.mend.stage.is_none() {
            self.init(feed);
            let mut sheds = shed::all();
            sheds.retain(|s| mode == 1 || at_home(s.room).is_some());
            sheds.sort_by(|a, b| a.at.distance(aim).total_cmp(&b.at.distance(aim)));
            let found = sheds.iter().find_map(|s| {
                [1u8, 3, 2].into_iter().find_map(|wall| {
                    let (mid, along, out, _) = s.wall(wall);
                    let mid = mid + along * if wall == 1 { 0. } else { -0.4 };
                    let from = ground(feed, mid + out * 9.);
                    let open = (1..=9).all(|k| {
                        let p = ground(feed, mid + out * k as f32);
                        self.clear(p) && (p.y - s.at.y).abs() < 0.5 && shed::hit(feed, p, 0.5, true).is_none()
                    });
                    open.then_some((*s, wall, mid, out, from))
                })
            });
            let (s, wall, mid, out, from) = found?;
            println!(
                "rehearsal: the shed of {} is at x {:.1} z {:.1}, wall {wall}",
                feed.data.rooms[s.room].name, s.at.x, s.at.z
            );
            self.pos = from;
            self.yaw = out.x.atan2(out.z);
            self.set_velocity(Vec3::ZERO);
            self.mend.stage = Some((s.room, wall, mid, out, 0.));
        }
        let (room, wall, mid, out, _) = self.mend.stage?;
        let mut input = ButtonInput::default();
        if mode == 1 {
            for key in keys.chars() {
                input.press(match key.to_ascii_uppercase() {
                    'W' => KeyCode::KeyW,
                    'A' => KeyCode::KeyA,
                    'S' => KeyCode::KeyS,
                    'D' => KeyCode::KeyD,
                    'B' => KeyCode::Space,
                    _ => continue,
                });
            }
            let seat = self.frame(feed, &input, dt);
            self.mend.fastest = self.mend.fastest.max(self.speed);
            return Some((mid + out * 2.5, mid - out * 1.5, seat));
        }
        // The mend: get the island to the point where the owner is out
        // with the hammer, then hold the boards up one after another.
        let hole = f.rover_holes.iter().find(|h| h.home == room && h.wall == wall);
        let waiting = self.mend.met.iter().any(|(id, _)| *id == u32::MAX);
        match hole {
            None if !waiting => {
                let _ = feed.input.try_send(Cmd::RoverBreach(room, wall, 0, at_home(room)));
                self.mend.met.push((u32::MAX, 1.5));
            }
            Some(h) if !waiting && h.owner.is_some() && h.mend == Mend::Open => {
                let _ = feed.input.try_send(Cmd::RoverShedMeet(h.id));
                self.mend.met.push((u32::MAX, 1.5));
            }
            Some(h) if !waiting && h.mend == Mend::Asked => {
                let _ = feed.input.try_send(Cmd::RoverShedAnswer(h.id, true));
                self.mend.met.push((u32::MAX, 1.5));
            }
            _ => {}
        }
        self.pos = ground(feed, mid + out * 1.9);
        self.yaw = out.x.atan2(out.z);
        self.set_velocity(Vec3::ZERO);
        if let Some((h, s)) = self.mend_job(feed) {
            let (foot, along, out) = shed::gap_at(&s, h);
            let k = h.planks.len();
            if self.mend.board.is_none() && self.mend.sent.is_none() && k < sim_core::BOARDS {
                let grip = [0.05, 0.55, -0.35, 0.1][k % 4];
                self.mend.board = Some(Board { hole: h.id, grip, tilt: 0., tilt_v: 0., swung: 0. });
                self.hand.hold = Some(Hold::Board);
                self.hand.ext = hand::REACH_ARM;
                let to = foot + out * 0.16 + along * grip + Vec3::Y * (0.3 + 0.33 * k as f32);
                self.hand.stage_aim(self.to_local(to));
            }
        }
        let seat = self.frame(feed, &input, dt);
        if let Some(stage) = &mut self.mend.stage {
            stage.4 += dt;
        }
        Some((mid + out * 2.2, mid - out * 0.4, seat))
    }

    pub fn stage_shed_report(&self, feed: &Feed) -> String {
        let holes = &feed.view.rover_holes;
        format!(
            "the bot is at x {:.1} z {:.1}, {:.1} m/s, fastest {:.1}, blocked {}, staged {:?}; fresh {:?}; holes: {:?}; said: {}",
            self.pos.x,
            self.pos.z,
            self.speed,
            self.mend.fastest,
            self.blocked,
            self.mend.stage.map(|s| (s.0, s.1, s.4)),
            shed::fresh(),
            holes.iter().map(|h| (h.home, h.wall, h.along, h.mend, h.planks.len())).collect::<Vec<_>>(),
            feed.view.rover_word.text
        )
    }

    /// A hole the driver has business with: nearest first.
    fn mend_matter<'a>(&self, feed: &'a Feed) -> Option<&'a Hole> {
        let f = &feed.view;
        if f.rover_loaded || f.rover_meal.is_some() {
            return None;
        }
        f.rover_holes
            .iter()
            .filter(|h| h.open() && h.blame == Some(Blame::Rover) && h.owner.is_some())
            .filter(|h| h.mend == Mend::Agreed || h.mend == Mend::Asked)
            .min_by(|a, b| {
                let at = |h: &Hole| shed::of(h.home).map_or(f32::MAX, |s| s.at.distance(self.pos));
                at(a).total_cmp(&at(b))
            })
    }

    /// The card's title and where its arrow points, while a mend is owed.
    pub(super) fn mend_title(&self, feed: &Feed) -> Option<(String, Vec3)> {
        let h = self.mend_matter(feed)?;
        let owner = h.owner?;
        let shed = shed::of(h.home)?;
        let (foot, _, out) = shed::gap_at(&shed, h);
        let home = feed.view.poses.get(owner).is_some_and(|p| p.room == h.home);
        let at = if h.mend == Mend::Asked || !home { crate::location(feed, owner) } else { foot + out * 2. };
        Some((format!("{}’s shed · make it right", first(feed, owner)), at))
    }

    pub(super) fn mend_why(&self, feed: &Feed) -> Option<String> {
        let h = self.mend_matter(feed)?;
        let owner = h.owner?;
        let name = first(feed, owner);
        Some(match h.mend {
            Mend::Asked => format!("{name} wants the hole in the shed put right"),
            _ if self.mend_job(feed).is_some_and(|(j, _)| j.id == h.id) => {
                let n = h.planks.len();
                format!("{name} has the hammer · {n} of {} boards on · each one stays as you held it", sim_core::BOARDS)
            }
            _ if feed.view.poses.get(owner).is_some_and(|p| p.room == h.home) => format!("{name} is at home but not up · the boards come out when they are"),
            _ => format!("{name} is out · the boards come out when they are home · hold Q to let time pass"),
        })
    }

    pub(super) fn mend_instruction(&self, feed: &Feed) -> Option<String> {
        if let Some((text, _)) = self.mend.note {
            return Some(text.into());
        }
        if self.mend.board.is_some() {
            return Some(
                if self.mend.blows > 0 || self.mend.steady > 0.15 {
                    "Hold it still…"
                } else {
                    "Hold the board across the gap and keep still   ·   Right click puts it back"
                }
                .into(),
            );
        }
        let h = self.mend_matter(feed)?;
        let owner = h.owner?;
        let close = (crate::location(feed, owner) - self.pos).with_y(0.).length() < 12.;
        match h.mend {
            Mend::Asked if close => Some("Dip the claw for yes   ·   swing it for no".into()),
            Mend::Agreed if self.mend_job(feed).is_some() => {
                let (_, shed) = self.mend_job(feed)?;
                (shed.at.distance(self.pos) < 9.).then(|| {
                    if self.board_in_reach(feed) {
                        "Left click grips the board"
                    } else {
                        "Put the claw on the stack of boards   ·   where you grip decides how it hangs"
                    }
                    .into()
                })
            }
            _ => None,
        }
    }
}

/// Through a shed wall, out the other side, and the hole made good with
/// four held boards.
#[test]
#[ignore = "full island"]
fn through_the_shed_and_back_to_mend_it() {
    // The second morning, before work.
    let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 1440 + 7 * 60);
    let wait = |feed: &mut Feed, done: &dyn Fn(&Feed) -> bool| {
        for _ in 0..600 {
            feed.refresh();
            if done(feed) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the island never caught up");
    };
    // Somebody grown, at home and up, with a shed of their own to lose.
    let home = (0..feed.data.rooms.len())
        .find(|&j| {
            feed.data.rooms[j].building != "outside"
                && feed.view.poses.iter().enumerate().any(|(i, p)| {
                    feed.data.people[i].home == j
                        && p.room == j
                        && p.act != sim_core::Act::Sleep
                        && feed.data.people[i].machine.is_none()
                        && feed.data.people[i].born_at.is_none()
                })
        })
        .expect("someone at home");
    let at = crate::scene::center(&feed.data.rooms[home]) + Vec3::new(14., 0., 0.);
    let stand = shed::Shed { room: home, at: ground(&feed, at), turn: Quat::IDENTITY };
    shed::record(stand);
    let mut r = Rover { initialized: true, ..default() };
    // Slowly: the back wall holds.
    r.pos = ground(&feed, stand.at - Vec3::Z * (shed::DEEP / 2. + 0.8));
    r.yaw = std::f32::consts::PI;
    r.speed = 1.5;
    assert!(r.shed_blocks(&feed, r.pos + Vec3::Z * 0.45, Vec3::Z * 0.02), "a boarded wall stops a slow bot");
    // Fast: through it.
    r.speed = 5.;
    assert!(!r.shed_blocks(&feed, r.pos + Vec3::Z * 0.45, Vec3::Z * 0.08));
    assert!(r.speed < 3. && r.speed > 0., "{}", r.speed);
    wait(&mut feed, &|f| f.view.rover_holes.len() == 1);
    let h = feed.view.rover_holes[0].clone();
    assert_eq!((h.home, h.wall), (home, 1));
    // And the gap lets it out again where the wall would not.
    let inside = ground(&feed, stand.at);
    assert!(shed::hit(&feed, inside + Vec3::NEG_Z * (shed::DEEP / 2. - 0.1), WHEELS, false).is_none());
    assert!(shed::hit(&feed, inside + Vec3::Z * (shed::DEEP / 2. - 0.1), WHEELS, false).is_some());
    // Someone of the house heard it and knows whose doing it was.
    wait(&mut feed, &|f| f.view.rover_holes[0].owner.is_some());
    let owner = feed.view.rover_holes[0].owner.unwrap();
    assert_eq!(feed.view.rover_holes[0].blame, Some(Blame::Rover));
    feed.input.try_send(Cmd::RoverShedMeet(h.id)).unwrap();
    wait(&mut feed, &|f| f.view.rover_holes[0].mend == Mend::Asked);
    feed.input.try_send(Cmd::RoverShedAnswer(h.id, true)).unwrap();
    wait(&mut feed, &|f| f.view.rover_holes[0].mend == Mend::Agreed);
    wait(&mut feed, &|f| f.view.poses[owner].yard == Some(sim_core::Doorstep::Patch));
    assert!(shed::mender_spot(&feed, home).is_some());
    // The first board by hand: the claw over the stack, shut, then held
    // against the wall across the gap until the owner has nailed it.
    r.start(&feed);
    let (foot, along, out) = shed::gap_at(&stand, &feed.view.rover_holes[0]);
    r.pos = ground(&feed, foot + out * 1.3 - along * 0.6);
    r.yaw = out.x.atan2(out.z);
    r.speed = 0.;
    let keys = ButtonInput::default();
    let eye = r.pos + out * 4. + Vec3::Y * 3.;
    let aim = |r: &mut Rover, at: Vec3, close: bool| {
        r.point(Some(Ray3d::new(eye, Dir3::new(at - eye).unwrap())), close, false, false, Vec2::ZERO);
    };
    let (stack, _) = shed::stack_at(&feed, &stand, &feed.view.rover_holes[0]);
    let top = stack + Vec3::Y * 0.16;
    for _ in 0..80 {
        aim(&mut r, top, false);
        r.frame(&feed, &keys, 0.02);
    }
    assert!(r.board_in_reach(&feed), "claw {:?}, stack {top:?}", r.claw());
    aim(&mut r, top, true);
    r.frame(&feed, &keys, 0.02);
    assert_eq!(r.hand.hold, Some(Hold::Board));
    let on_wall = foot + Vec3::Y * 0.45 + along * 0.1;
    let mut nailed = false;
    for _ in 0..500 {
        aim(&mut r, on_wall, false);
        r.frame(&feed, &keys, 0.02);
        feed.refresh();
        if feed.view.rover_holes[0].planks.len() == 1 {
            nailed = true;
            break;
        }
    }
    let p = feed.view.rover_holes[0].planks.first().copied();
    assert!(nailed, "claw {:?}, wall {on_wall:?}, hold {:?}", r.claw(), r.hand.hold);
    let p = p.unwrap();
    assert!(p.up > 15 && p.up < 75 && p.along.abs() < 60, "{p:?}");
    println!("first board {p:?}: {}", feed.view.rover_word.text);
    for k in 1..sim_core::BOARDS as i16 {
        let plank = Plank { along: 0, up: 18 + 34 * k, tilt: 3 };
        feed.input.try_send(Cmd::RoverShedBoard(h.id, plank)).unwrap();
    }
    wait(&mut feed, &|f| !f.view.rover_holes[0].open());
    assert!(shed::hit(&feed, inside + Vec3::NEG_Z * (shed::DEEP / 2. - 0.1), WHEELS, false).is_some(), "mended is solid");
    println!("{}", feed.view.rover_word.text);
}
