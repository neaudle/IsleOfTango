//! The soft places.
//!
//! Every long road has one: a hollow where the water stands, and always
//! the same hollow. Dry, it is a patch of darker gravel and old ruts.
//! Wet, or under snow, it takes a truck down to its axles (`Bog`) and it
//! takes the delivery bot too. Because it does not move, it can be
//! learned: where it is, what the weather has done to it, and whether to
//! go at it fast, creep round it on the turf or wait for a dry day.
//!
//! People leave things in it. Whoever was first to sit in it drove a
//! stake in beside it with a rag on; after that, every second truck that
//! comes out leaves a board in the ruts for the next one, and each board
//! makes the place a little less likely to give.
//!
//! When it is the bot that is down in it, the next truck along stops
//! short and whoever is aboard gets down and shoves it out.
use super::*;

/// Boards that fit in one hole.
pub const HOLE_BOARDS: u32 = 3;
/// How long a crew spends getting the bot out once they are down.
const AID: f64 = 0.7;
/// How far short of the bot a truck stops, metres.
const SHORT: f64 = 7.5;

/// One soft place: the road it is in, named from its far end toward the
/// place it leaves from, how far along that it lies, and where that is.
#[derive(Clone, Debug, PartialEq)]
pub struct SoftSpot {
    pub from: Id,
    pub to: Id,
    pub frac: f64,
    pub at: Waypoint,
    pub heading: f64,
}

impl SoftSpot {
    /// How far along the drive from `from` to `to` this place is, if it
    /// is in that road at all.
    pub fn along(&self, data: &Content, from: Id, to: Id) -> Option<f64> {
        if (from, to) == (self.from, self.to) {
            return Some(self.frac);
        }
        if (to, from) != (self.from, self.to) {
            return None;
        }
        // The way back need not be the way out turned round.
        let leg = data.leg(from, to);
        let near = |f: f64| {
            let p = leg.sample(f).0;
            (p[0] - self.at[0]).hypot(p[1] - self.at[1])
        };
        let n = (leg.length() / 4.).ceil().max(1.);
        let best = (0..=n as usize).map(|i| i as f64 / n).min_by(|a, b| near(*a).total_cmp(&near(*b)))?;
        (near(best) < 12.).then_some(best)
    }
}

/// What the weather has made of a soft place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wet {
    Dry,
    Mud,
    Snow,
}

/// What a soft place has been through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoftHole {
    pub from: Id,
    pub to: Id,
    /// Trucks that have sat in it.
    pub bogs: u32,
    /// Times the bot has.
    #[serde(default)]
    pub bot: u32,
    pub last: Minute,
}

impl SoftHole {
    pub fn boards(&self) -> u32 {
        (self.bogs / 2).min(HOLE_BOARDS)
    }
}

/// A soft place as it is this minute, for the picture and the bot.
#[derive(Clone, Debug, PartialEq)]
pub struct Mire {
    pub at: Waypoint,
    pub heading: f64,
    pub wet: Wet,
    /// Someone has sat in it and marked it.
    pub staked: bool,
    pub boards: u32,
}

/// The delivery bot down in a soft place.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mired {
    pub spot: usize,
    pub since: Minute,
    pub at: Waypoint,
    pub heading: f64,
    /// The drive that is stopping for it.
    #[serde(default)]
    pub help: Option<u32>,
}

/// Where the bot sits and the way it points, for a crew come to shove it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BotAid {
    pub at: Waypoint,
    pub heading: f64,
}

impl BotAid {
    /// Where helper `n` plants their feet about the bot, in its frame:
    /// two behind it with their hands on the lid, the rest standing off
    /// to the sides with opinions.
    pub fn place(n: usize) -> [f64; 3] {
        match n {
            0 => [-0.3, -1.25, 0.],
            1 => [0.34, -1.2, 0.],
            n => {
                let side = if n % 2 == 0 { -1. } else { 1. };
                [side * (1.5 + 0.25 * (n / 4) as f64), 0.5 - 0.8 * ((n - 2) / 2) as f64, 0.]
            }
        }
    }

    /// Only two can get their hands on a thing that size.
    pub fn pushes(n: usize) -> bool {
        n < 2
    }

    /// How long the truck stands for it.
    pub(super) fn hold() -> f64 {
        BOG_DOWN + AID + BOG_UP
    }
}

/// A stretch a truck is worth taking along, and its length.
pub(super) fn truck_road(d: &Content, here: Id, next: Id) -> Option<f64> {
    let open = |r: Id| {
        let room = &d.rooms[r];
        room.outdoor && !room.private && !matches!(room.portal, Portal::Sea | Portal::Ferry | Portal::Stairs)
    };
    if !d.adjacent(here, next) || !open(here) || !open(next) || d.ferry_between(here, next).is_some() || d.ferry_bypass_leg(here, next).is_some() {
        return None;
    }
    let metres = d.leg(here, next).length();
    (metres >= LONG).then_some(metres)
}

/// The soft place in every road a truck drives. It is the lowest of a
/// few places the seed likes, well clear of either end.
pub fn soft_spots(data: &Content, seed: u64) -> Vec<SoftSpot> {
    let mut all = vec![];
    for from in 0..data.rooms.len() {
        let to = data.rooms[from].parent;
        if to == from {
            continue;
        }
        let Some(metres) = truck_road(data, from, to) else { continue };
        let leg = data.leg(from, to);
        let clear = BOG_CLEAR / metres;
        // Not a ford or a beach: those are wet for their own reasons.
        let wade = |f: &f64| leg.sample(*f).0[2] < 1.5;
        let picks: Vec<f64> = (0..8).map(|n| clear + (1. - 2. * clear) * (draw(seed, from * 131 + 9_310 + n, 0) % 1000) as f64 / 1000.).collect();
        let dry: Vec<f64> = picks.iter().copied().filter(|f| !wade(f)).take(5).collect();
        let frac = if dry.is_empty() { picks } else { dry }
            .into_iter()
            .min_by(|a, b| leg.sample(*a).0[2].total_cmp(&leg.sample(*b).0[2]))
            .unwrap();
        let (at, heading) = leg.sample(frac);
        all.push(SoftSpot { from, to, frac, at, heading });
    }
    all
}

impl Sim {
    /// Every soft place on the island, always in the same order.
    pub fn soft_spots(&self) -> &[SoftSpot] {
        self.s.lifts.spots.get_or_init(|| soft_spots(&self.s.data, self.s.seed))
    }

    fn hole(&self, spot: &SoftSpot) -> Option<&SoftHole> {
        self.s.lifts.holes.iter().find(|h| (h.from, h.to) == (spot.from, spot.to))
    }

    pub(super) fn hole_mut(&mut self, from: Id, to: Id) -> Option<&mut SoftHole> {
        let (from, to) = self.soft_spots().iter().find(|s| (s.from, s.to) == (from, to) || (s.to, s.from) == (from, to)).map(|s| (s.from, s.to))?;
        let holes = &mut self.s.lifts.holes;
        let k = holes.iter().position(|h| (h.from, h.to) == (from, to)).unwrap_or_else(|| {
            holes.push(SoftHole { from, to, ..Default::default() });
            holes.len() - 1
        });
        Some(&mut holes[k])
    }

    /// What the weather has done to the ground at this height: rain now
    /// or lately, or snow coming down.
    pub(super) fn soft_wet(&self, z: f64) -> Wet {
        let now = self.s.clock.now;
        if self.precip_kind(now, z) == Precip::Snow {
            Wet::Snow
        } else if self.weather_at(now).precip || self.weather_at(now.saturating_sub(120)).precip {
            Wet::Mud
        } else {
            Wet::Dry
        }
    }

    /// Every soft place as it is now.
    pub fn mires(&self) -> Vec<Mire> {
        self.soft_spots()
            .iter()
            .map(|s| {
                let hole = self.hole(s);
                Mire { at: s.at, heading: s.heading, wet: self.soft_wet(s.at[2]), staked: hole.is_some_and(|h| h.bogs + h.bot > 0), boards: hole.map_or(0, SoftHole::boards) }
            })
            .collect()
    }

    pub fn rover_mired(&self) -> Option<&Mired> {
        self.s.lifts.mired.as_ref()
    }

    /// The bot has gone down in soft place `spot`, here, pointing so.
    pub fn rover_mires(&mut self, spot: usize, at: Waypoint, heading: f64) -> bool {
        let Some(s) = self.soft_spots().get(spot).cloned() else { return false };
        if self.s.lifts.mired.is_some() {
            return false;
        }
        let now = self.s.clock.now;
        self.s.lifts.mired = Some(Mired { spot, since: now, at, heading, help: None });
        if let Some(h) = self.hole_mut(s.from, s.to) {
            h.bot += 1;
            h.last = now;
        }
        self.rover_bogged();
        true
    }

    /// The bot got itself out, or was carried off: whoever was coming
    /// to shove it has nothing to stop for, and whoever was already down
    /// in the road gets back in.
    pub fn rover_unmires(&mut self, t: f64) {
        let Some(m) = self.s.lifts.mired.take() else { return };
        let Some(k) = m.help.and_then(|serial| self.s.lifts.recent.iter().position(|r| r.serial == serial && r.planned && !r.settled)) else { return };
        let now = self.s.clock.now;
        let t = t.max(now as f64);
        let run = &self.s.lifts.recent[k];
        let Some(b) = run.bog.clone().filter(|b| b.aid.is_some() && !b.out) else { return };
        let was = run.end;
        if t < b.at {
            // Not there yet: it drives on through.
            let kept: Vec<Stop> = run.stops.iter().filter(|s| s.met != Met::Ahead).cloned().collect();
            let (f0, _) = run.frac_at(t);
            let (stops, _) = self.plan_stops(k, kept, t, f0, None);
            let run = &mut self.s.lifts.recent[k];
            run.stops = stops;
            run.bog = None;
        } else {
            let hold = (t.max(b.at + BOG_DOWN) - b.at + BOG_UP).min(b.hold);
            let kept: Vec<Stop> = run.stops.iter().filter(|s| s.at < b.at).cloned().collect();
            let (stops, _) = self.plan_stops(k, kept, b.at + hold, b.pull, None);
            let run = &mut self.s.lifts.recent[k];
            run.stops = stops;
            run.bog = Some(Bog { hold, left: true, ..b });
        }
        self.retime_run(k, was);
    }

    /// A truck coming up on the bot where it sits in the road: it stops
    /// short, and everyone who can gets down.
    pub(super) fn aid_minute(&mut self, k: usize) {
        let now = self.s.clock.now;
        let Some(m) = self.s.lifts.mired.filter(|m| m.help.is_none() && now > m.since) else { return };
        let run = &self.s.lifts.recent[k];
        let t = now as f64;
        let d = &self.s.data;
        let Some(fs) = self.soft_spots().get(m.spot).and_then(|s| s.along(d, run.from, run.to)) else { return };
        let metres = d.leg(run.from, run.to).length();
        let (cur, standing) = run.frac_at(t);
        let fb = fs - SHORT / metres;
        let driving = self.s.lifts.trucks.get(run.truck).is_some_and(|t| t.driver == Some(run.driver)) && self.get(run.driver).start == run.start;
        if !driving || standing.is_some() || t <= run.start as f64 + START || run.bog.as_ref().is_some_and(|b| b.told) || cur + 31. / metres >= fb {
            return;
        }
        let was = run.end;
        let serial = run.serial;
        let kept: Vec<Stop> = run.stops.iter().filter(|s| s.met != Met::Ahead).cloned().collect();
        let soft = Soft { frac: fb, snow: self.soft_wet(m.at[2]) == Wet::Snow, roll: 0, odds: 100, each: 0, aid: Some(BotAid { at: m.at, heading: m.heading }) };
        let (stops, bog) = self.plan_stops(k, kept, t, cur, Some(soft));
        if bog.is_none() {
            return;
        }
        let run = &mut self.s.lifts.recent[k];
        run.stops = stops;
        run.bog = bog;
        self.s.lifts.mired = Some(Mired { help: Some(serial), ..m });
        self.retime_run(k, was);
    }

    /// The truck's plan changed under way: it and everyone in it arrive
    /// when it now says.
    pub(super) fn retime_run(&mut self, k: usize, was: Minute) {
        let now = self.s.clock.now;
        let run = &mut self.s.lifts.recent[k];
        let end = ((run.arrives() + PARK).ceil() as Minute).max(now + 1);
        run.end = end;
        let (driver, start) = (run.driver, run.start);
        let riders: Vec<(Id, Minute)> = run.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met == Met::Done).map(|s| (s.who, s.began)).collect();
        for (j, began) in riders.into_iter().chain([(driver, start)]) {
            let a = self.get(j);
            if a.act == Travel && a.start == began && a.end == was && end != was && self.s.clock.queue.remove(&(was, j)) {
                self.s.clock.schedule(end, j);
                self.edit(j).end = end;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every long road has its hole, the same from either end, and a
    /// truck that comes on the bot sitting in one stops and shoves it out.
    #[test]
    fn the_next_truck_along_shoves_the_bot_out_of_the_hole() {
        let mut sim = Sim::new(42, EVERYONE);
        let spots = sim.soft_spots().to_vec();
        assert!(spots.len() >= 2, "only {} soft places", spots.len());
        for s in &spots {
            let d = &sim.s.data;
            let back = s.along(d, s.to, s.from).expect("the same hole on the way back");
            let p = d.leg(s.to, s.from).sample(back).0;
            println!("soft place on the road to {}: {:.0} m along, at {:?}", d.rooms[s.from].name, s.frac * d.leg(s.from, s.to).length(), s.at);
            assert!((p[0] - s.at[0]).hypot(p[1] - s.at[1]) < 12.);
        }
        assert_eq!(soft_spots(&sim.s.data, 42), spots);
        let mut shoved = 0;
        let mut minute = 0;
        let mut was = None;
        while shoved < 2 {
            minute += 1;
            assert!(minute < 20 * 1440, "nobody ever came along; shoved {shoved}");
            sim.advance(minute);
            let wet = sim.mires()[0].wet;
            if was != Some(wet) {
                println!("minute {minute}: {wet:?}");
                was = Some(wet);
            }
            if sim.rover_mired().is_none() {
                // Sit down in the hole ahead of a truck that has just set out.
                let t = minute as f64;
                let ahead = sim.lift_runs().iter().filter(|r| r.planned && !r.settled && r.bog.is_none() && t > r.start as f64 + START).find_map(|r| {
                    let k = spots.iter().position(|s| s.along(&sim.s.data, r.from, r.to).is_some())?;
                    let f = spots[k].along(&sim.s.data, r.from, r.to)?;
                    (r.frac_at(t).0 + 0.05 < f).then_some(k)
                });
                if let Some(k) = ahead {
                    assert!(sim.rover_mires(k, spots[k].at, spots[k].heading));
                    assert!(sim.mires()[k].staked);
                }
            }
            for r in sim.lift_runs().iter().filter(|r| !r.settled) {
                assert_eq!(sim.get(r.driver).end, r.end, "the driver arrives with the truck");
                for s in r.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met == Met::Done) {
                    let a = sim.get(s.who);
                    if a.act == Travel && a.start == s.began {
                        assert_eq!(a.end, r.end, "{} arrives with the truck", sim.name(s.who));
                    }
                }
            }
            let last = sim.s.events.iter().rev().find(|e| e.system == SYSTEM && e.time == minute && e.kind == "shoved the bot out");
            if let Some(e) = last {
                println!("{:>2}d {:02}:{:02} {}", e.time / 1440, e.time % 1440 / 60, e.time % 60, e.detail);
                for l in &e.said {
                    println!("          {}: {}", sim.name(l.who), l.text);
                }
                assert!(sim.rover_mired().is_none());
                shoved += 1;
            }
        }
        // Getting out alone sends a truck that was coming on its way.
        loop {
            minute += 1;
            assert!(minute < 40 * 1440);
            sim.advance(minute);
            let t = minute as f64;
            if sim.rover_mired().is_none() {
                let ahead = sim.lift_runs().iter().filter(|r| r.planned && !r.settled && r.bog.is_none() && t > r.start as f64 + START).find_map(|r| {
                    let k = spots.iter().position(|s| s.along(&sim.s.data, r.from, r.to).is_some())?;
                    (r.frac_at(t).0 + 0.05 < spots[k].along(&sim.s.data, r.from, r.to)?).then_some(k)
                });
                if let Some(k) = ahead {
                    sim.rover_mires(k, spots[k].at, spots[k].heading);
                }
            } else if let Some(serial) = sim.rover_mired().and_then(|m| m.help) {
                sim.rover_unmires(t);
                let r = sim.lift_runs().iter().find(|r| r.serial == serial).unwrap();
                assert!(r.bog.is_none(), "nothing to stop for");
                assert_eq!(sim.get(r.driver).end, r.end);
                break;
            }
        }
    }
}
