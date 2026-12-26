//! Freeze tag. A tap stops you until another runner comes within reach.
//! The picture advances the same chase between island minutes.
use super::*;
use crate::field_game::play::P2;

pub const HZ: u32 = 12;
const ROUND: u32 = 60 * HZ;
const ROUNDS: u32 = 4;
const TOUCH: f32 = 0.94;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Runner {
    pub who: Id,
    pub at: P2,
    pub vel: P2,
    pub face: f32,
    pub frozen: bool,
    pub reach: f32,
    friend: Id,
    repay: Option<Id>,
    pace: f32,
    nerve: f32,
    safe: u32,
    saves: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub yard: Id,
    pub minute: Minute,
    pub tick: u32,
    pub it: usize,
    pub kids: Vec<Runner>,
    pause: u32,
    opening: u64,
    last: Option<(usize, usize)>,
    sweep: Option<(usize, usize)>,
}

impl Game {
    // The swings occupy the west strip, the tyres the east. Cut across
    // the chase instead of backing into the rail at the end of a run.
    fn steer(&self, i: usize) -> P2 {
        let me = &self.kids[i];
        let chase = &self.kids[self.it];
        let away = me.at - chase.at;
        let mut target = None;
        let mut best = f32::MAX;
        let mut push = P2::default();
        for (j, other) in self.kids.iter().enumerate() {
            if i == j { continue; }
            let gap = other.at - me.at;
            let dist = gap.dot(gap);
            if dist < 1.21 {
                push = push - gap.unit() * (1.1 - dist.sqrt());
            }
            if (i == self.it && !other.frozen && self.tick >= other.safe)
                || (i != self.it && other.frozen && self.tick >= other.safe) {
                let cost = if other.frozen && me.repay == Some(other.who) {
                    dist * 0.25
                } else if other.who == me.friend || (other.frozen && other.saves[i] > 0) {
                    dist * 0.55
                } else {
                    dist
                };
                if cost < best {
                    target = Some(other);
                    best = cost;
                }
            }
        }
        let speed = me.pace + if i == self.it { 0.85 } else { 0. };
        let mut wish = if i != self.it && away.len() < me.nerve {
            let dodge = if away.x * me.at.z > away.z * (me.at.x - 1.) { -0.85 } else { 0.85 };
            away.turned(dodge).unit() * speed
        } else if let Some(other) = target {
            (other.at + other.vel * 0.23 - me.at).unit() * speed
        } else {
            // Circle in the clear, watching for a chance to double back.
            let radial = me.at - P2::new(1., 0.);
            P2::new(-radial.z, radial.x).unit() * 1.45 + radial.unit() * (3.8 - radial.len())
        };
        let wall = |x: f32| (x.clamp(-3.9, 3.9) - x) * 2.7;
        wish = wish + P2::new(wall(me.at.x - 1.), wall(me.at.z)) + push * 5.;
        wish * (speed / wish.len().max(speed))
    }

    pub fn step(&mut self) {
        self.tick += 1;
        if self.tick % ROUND == 0 || self.tick == self.pause {
            if self.tick % ROUND == 0 { self.it = (self.it + 1) % self.kids.len(); }
            self.pause = 0;
            for kid in &mut self.kids {
                kid.frozen = false;
                kid.safe = self.tick + HZ;
            }
        }
        if self.pause > self.tick { return; }
        let mut wishes = [P2::default(); PUPILS];
        for (i, kid) in self.kids.iter().enumerate() {
            if !kid.frozen { wishes[i] = self.steer(i); }
        }
        for (kid, wish) in self.kids.iter_mut().zip(wishes) {
            kid.reach = (kid.reach - 2. / HZ as f32).max(0.);
            let delta = wish - kid.vel;
            kid.vel = kid.vel + delta * (0.78 / delta.len().max(0.78));
            kid.at = kid.at + kid.vel * (1. / HZ as f32);
            kid.at.x = kid.at.x.clamp(-3.25, 5.6);
            kid.at.z = kid.at.z.clamp(-6.7, 6.7);
            if kid.vel.len() > 0.35 { kid.face = kid.vel.angle(); }
        }
        // Tag first, then rescue. A short grace period in either direction
        // stops a pair standing together trading taps every tick.
        for n in 0..self.kids.len() {
            let i = (self.it + n) % self.kids.len();
            if self.kids[i].frozen { continue; }
            let tag = i == self.it;
            let at = self.kids[i].at;
            let Some(j) = self.kids.iter().position(|k| k.frozen != tag && k.who != self.kids[self.it].who
                && self.tick >= k.safe && (at - k.at).len() <= TOUCH) else { continue; };
            self.kids[i].reach = 1.;
            self.kids[i].face = (self.kids[j].at - at).angle();
            self.kids[j].frozen = tag;
            self.kids[j].safe = self.tick + HZ * 2;
            if tag {
                self.last = Some((i, j));
                if self.kids.iter().filter(|k| !k.frozen).count() == 1 {
                    self.sweep = self.last;
                    self.pause = self.tick + HZ * 3;
                    for k in &mut self.kids { k.vel = P2::default(); }
                    break;
                }
            } else {
                self.kids[i].saves[j] += 1;
            }
        }
    }
}

impl Sim {
    pub(super) fn begin_tag(&mut self, yard: Id) {
        let now = self.s.clock.now;
        let day = now / 1440;
        let mut out: Vec<_> = self.present[yard].iter().copied()
            .filter(|&i| {
                let a = self.get(i);
                self.is_child(i) && a.act == Personal && a.end >= now + u64::from(ROUNDS)
            })
            .take(PUPILS)
            .collect();
        let n = out.len();
        let enough = match now % 1440 {
            ..760 => 7,
            760..RECESS_UNTIL => 5,
            _ => 3,
        };
        if n < enough { return; }
        self.s.school.returns.retain(|_, (_, when, _)| day <= *when + 7);
        out.sort_by_key(|&i| draw(self.s.seed, i, day + 617));
        let kids = out.iter().enumerate().map(|(slot, &who)| {
            let p = &self.s.data.people[who];
            let face = std::f32::consts::TAU * slot as f32 / n as f32;
            Runner {
                who,
                at: P2::new(1., 0.) + P2::new(3.6, 0.).turned(face),
                vel: P2::default(),
                face: face + std::f32::consts::PI,
                frozen: false,
                reach: 0.,
                friend: p.friend,
                repay: self.s.school.returns.get(&who).map(|r| r.0),
                pace: 2.55 + p.age as f32 * 0.075,
                nerve: 5.6 - p.community as f32 * 0.038,
                safe: HZ,
                saves: vec![0; n],
            }
        }).collect();
        let who = out[0];
        let name = &self.s.data.people[who].name;
        let opening = self.log(
            who, SYSTEM, "freeze tag", Some(out[1]),
            format!("{n} children started freeze tag in the School yard. {name} was it first."),
            Payload::School, vec![],
        );
        let second = out[1];
        let lines = if self.s.school.returns.contains_key(&second) {
            ["You're up after me.", "Wait. I need a turn getting people out.", "Better run, then."]
        } else if n >= 7 {
            ["Freeze tag! Spread out!", "All the way to the swings?", "No, this side of them."]
        } else {
            ["If I touch you, freeze. Hands up!", "Can we thaw each other out?", "If you can get past me."]
        };
        self.s.event_mut(opening).unwrap().said = [who, second, who].into_iter()
            .zip(lines).map(|(who, text)| Line { who, text: text.into() }).collect();
        self.s.school.recess_day = Some(day);
        self.s.school.tag = Some(Game {
            yard, minute: now, tick: 0, it: 0, kids, pause: 0, opening, last: None, sweep: None,
        });
    }

    pub(super) fn play_tag(&mut self) {
        if self.s.school.tag.as_ref().unwrap().minute >= self.s.clock.now { return; }
        let mut g = self.s.school.tag.take().unwrap();
        if g.kids.iter().any(|k| {
            let a = self.get(k.who);
            a.room != g.yard || a.act != Personal
        }) { return; }
        for _ in 0..ROUND { g.step(); }
        g.minute += 1;
        if g.tick < ROUND * ROUNDS {
            self.s.school.tag = Some(g);
            return;
        }

        // Remember actual help, once per pair. Pick the most persistent
        // rescuer for the paper; the numbers are taps, not a dice roll.
        let mut best = (0, 0, 0);
        let mut returned = None;
        for (i, k) in g.kids.iter().enumerate() {
            self.edit(k.who).mood += 6;
            self.edit(k.who).last_chat = g.minute;
            for (j, &times) in k.saves.iter().enumerate() {
                if times > 0 {
                    if i < j || g.kids[j].saves[i] == 0 {
                        self.warm(k.who, g.kids[j].who, 1);
                    }
                    if k.repay == Some(g.kids[j].who)
                        && let Some((_, _, event)) = self.s.school.returns.remove(&k.who)
                    {
                        returned = Some((times, i, j, event));
                    }
                    if times > best.0 { best = (times, i, j); }
                }
            }
        }
        let mut parents = vec![g.opening];
        if let Some((count, i, j, event)) = returned {
            best = (count, i, j);
            parents.push(event);
        }
        let (times, i, j) = best;
        let (a, b) = if times > 0 {
            (i, j)
        } else if let Some(pair) = g.sweep.or(g.last) {
            pair
        } else { return; };
        let (who, other) = (g.kids[a].who, g.kids[b].who);
        let name = &self.s.data.people[who].name;
        let peer = &self.s.data.people[other].name;
        let back = g.kids[b].saves[a];
        let (detail, first, answer) = if returned.is_some() {
            (format!("{name} freed {peer} at freeze tag, returning a rescue from an earlier break."),
             "I wondered if you'd remember.".into(), "I was waiting for you to get caught.")
        } else if times == 0 {
            let detail = if g.sweep.is_some() {
                format!("{name} froze the whole yard, catching {peer} last.")
            } else {
                format!("{name} got the last tag of the break on {peer}.")
            };
            (detail, "I nearly got round you.".into(), "Your turn to chase.")
        } else if back == times {
            (format!("{name} and {peer} freed each other {} times between them in freeze tag.", times * 2),
             "Who's going to get us out if we both get caught?".into(), "We wave very hard.")
        } else if back > 0 {
            let how_often = if back == 1 { "once".into() } else { format!("{back} times") };
            (format!("In freeze tag {name} freed {peer} {times} times and was freed {how_often} in return."),
             format!("I still owe you {}.", times - back), "You can get me out next time.")
        } else if times > 1 {
            (format!("{name} went back for {peer} {times} times in freeze tag."),
             format!("You came back {times} times!"), "I know. My legs know too.")
        } else {
            (format!("{name} slipped past the chaser to free {peer} at freeze tag."),
             "I thought you hadn't seen me.".into(), "I could see your hands.")
        };
        let event = self.log(who, SYSTEM, RECESS, Some(other), detail, Payload::School, parents);
        if returned.is_none() && times > back {
            self.s.school.returns.insert(other, (who, g.minute / 1440, event));
        }
        self.s.event_mut(event).unwrap().said = vec![
            Line { who: other, text: first },
            Line { who, text: answer.into() },
        ];
    }
}
