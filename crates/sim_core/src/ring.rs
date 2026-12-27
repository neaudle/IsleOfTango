//! The rope by the Hall yard.
//!
//! A circle of old hawser on a patch of beach sand. Somebody steps into it
//! and looks round; whoever fancies it walks over. Two at a time try to
//! put each other out of it or on the ground, and whoever is left standing
//! stays in for the next. The bouts are played out by `bout`: nothing is
//! decided here except who came, how long it goes on and what the island
//! remembers of it.
use super::*;

pub mod bout;
use bout::{Floor, Frame, Happening, How, MINUTE, MOST};
use std::fmt::Write;

/// The rope lies beside this room, and whoever is at it is in this room.
pub const VENUE: &str = HALL_YARD;
pub const OFFER: &str = "the rope";
/// How long the first into the rope waits for somebody.
const WAIT: u64 = 20;
/// How long it goes on once there are two.
const BOUTS: u64 = 16;
const SHOW: u64 = 1;
/// Minutes between the first taker arriving and the first bout.
const GATHER: u32 = 2;
const SESSION: u64 = WAIT + BOUTS + SHOW + 1;
/// Times a day the rope is taken up.
const DAILY: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RingPhase {
    /// One in the rope, hoping.
    Waiting,
    Bouts,
    Closed,
}

impl RingPhase {
    pub fn live(self) -> bool {
        self != Self::Closed
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ring {
    pub room: Id,
    /// By slot, which is also their place in `floor`.
    pub people: [Option<Id>; MOST],
    pub started: [u64; MOST],
    pub phase: RingPhase,
    pub phase_start: u64,
    pub deadline: u64,
    /// The minute of the floor's tick zero.
    pub opened: u64,
    pub floor: Floor,
    event: u64,
    /// The longest anyone stayed in today, and who.
    best: Option<(u8, u8)>,
    /// Which pairs of places have met.
    met: u64,
}

impl Ring {
    pub fn count(&self) -> usize {
        self.people.iter().flatten().count()
    }

    fn slot(&self, i: Id) -> Option<usize> {
        self.people.iter().position(|&p| p == Some(i))
    }

    /// The two in the rope now.
    pub fn pair(&self) -> Option<[Id; 2]> {
        let [a, b] = self.floor.pair()?;
        Some([self.people[a]?, self.people[b]?])
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Rings {
    pub ring: Option<Ring>,
    /// The day, how many times the rope was taken up on it, and when the
    /// last of them ended.
    taken: (u64, u8, u64),
    /// Bouts won and fought, for as long as anyone remembers.
    #[serde(default)]
    pub log: BTreeMap<Id, (u32, u32)>,
    /// The most anyone has seen off in a row, who, and on which day.
    #[serde(default)]
    pub record: Option<(u8, Id, u64)>,
}

pub(super) fn venue(data: &Content) -> Option<Id> {
    data.rooms
        .iter()
        .position(|r| r.key == VENUE && r.outdoor && !r.private && r.rule() == Entry::Public)
}

impl Rings {
    pub(super) fn validate(&self, data: &Content, agents: &[Agent], now: u64) -> Result<(), String> {
        let Some(g) = self.ring else { return Ok(()) };
        let invalid = || "invalid rope in save".to_owned();
        if Some(g.room) != venue(data) || g.deadline <= now || g.opened > now || g.count() == 0 {
            return Err(invalid());
        }
        for (slot, who) in g.people.into_iter().enumerate() {
            let Some(i) = who else { continue };
            let a = agents.get(i).ok_or_else(invalid)?;
            if g.people[..slot].contains(&Some(i))
                || !g.floor.on[slot]
                || g.phase.live() && (a.room != g.room || a.act != Personal || a.start != g.started[slot])
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

impl Sim {
    pub fn ring(&self) -> Option<Ring> {
        self.s.rings.ring
    }

    /// Bouts this resident has won and fought.
    pub fn ring_log(&self, i: Id) -> (u32, u32) {
        self.s.rings.log.get(&i).copied().unwrap_or_default()
    }

    /// The most anyone has seen off in a row, and who.
    pub fn ring_record(&self) -> Option<(u8, Id, u64)> {
        self.s.rings.record
    }

    pub(super) fn ring_deadline(&self) -> u64 {
        match self.ring() {
            // Stepped a minute at a time while anyone is at it.
            Some(_) => self.s.clock.now + 1,
            None => u64::MAX,
        }
    }

    pub fn at_ring(&self, i: Id) -> bool {
        self.ring().is_some_and(|g| g.phase.live() && g.people.contains(&Some(i)))
    }

    fn ring_closed_at(&self, now: u64) -> bool {
        let weather = self.weather_at(now);
        weather.precip || weather.wind_kmh >= 50
    }

    pub(super) fn ring_plan(plan: &Plan) -> bool {
        plan.act == Personal && plan.why.as_ref().is_some_and(|why| why.provider == OFFER)
    }

    /// Whether this is an hour this resident could give to the rope: the
    /// end of the midday meal for anyone already at the yard, the daytime
    /// of a free day, or the evening before it gets late.
    fn ring_hour(&self, i: Id, room: Id) -> bool {
        let minute = self.s.clock.now % 1440;
        let a = self.get(i);
        (a.room == room && (12 * 60..13 * 60 + 30).contains(&minute))
            || self.free_daytime(i, minute)
            || self.leisure_hour(i).is_some_and(|hour| minute >= hour && minute < 19 * 60)
    }

    pub(super) fn ring_offer(&self, i: Id) -> Option<(Id, i32, u64)> {
        let room = self.ring_venue?;
        let now = self.s.clock.now;
        let day = now / 1440;
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let ring = self.ring();
        let (taken_day, taken, ended) = self.s.rings.taken;
        if p.machine.is_some()
            || p.born_at.is_some()
            || p.age < 16
            || self.s.data.bodies[p.body].key == "engineered-dragon"
            || a.hunger >= 230
            || a.fatigue >= 780
            || a.ill_until > now
            || self.s.data.district(a.room) != self.s.data.district(room)
            || self.ring_closed_at(now)
            || !self.ring_hour(i, room)
            || ring.map_or(
                taken_day == day && (taken >= DAILY || now < ended + 45),
                |g| !g.phase.live() || g.people.contains(&Some(i)) || g.count() == MOST || g.floor.closing,
            )
        {
            return None;
        }
        let travel = self.walk_estimate(i, a.room, room)?;
        if travel > 10 || ring.is_some_and(|g| now + travel + 3 > g.deadline) {
            return None;
        }
        let temper = self.ring_frame(i);
        let keen = (temper.nerve * 30.) as i32 + (self.ring_log(i).0.min(6) * 2) as i32;
        // A score to settle is a reason to walk over.
        let score = ring.is_some_and(|g| {
            g.people.into_iter().flatten().any(|j| a.bonds.get(&j).is_some_and(|b| b.rivalry > 0 || b.feud.is_some()))
        });
        let appeal = match ring {
            None if p.social >= 30 && temper.nerve >= 0.4 => 34 + keen,
            None => return None,
            Some(_) => 85 + keen + p.social / 5 + if score { 30 } else { 0 },
        };
        Some((room, appeal, travel))
    }

    /// What this resident's body and temper bring into the rope.
    fn ring_frame(&self, i: Id) -> Frame {
        let p = &self.s.data.people[i];
        let body = &self.s.data.bodies[p.body];
        let seed = self.s.seed;
        let gift = |salt: u64| (draw(seed, i, salt) % 100) as f32 / 100.;
        let build = match body.key.as_str() {
            "engineered-seal" => 96.,
            "engineered-wolf" => 82.,
            "engineered-lynx" => 70.,
            "engineered-otter" => 64.,
            "engineered-fox" => 60.,
            _ => 72.,
        };
        let prime = match p.age {
            ..=19 => 0.88,
            20..=39 => 1.,
            40..=54 => 0.95,
            55..=69 => 0.84,
            _ => 0.7,
        };
        let mass = build * (0.92 + 0.16 * gift(7101)) * if p.age < 20 { 0.9 } else { 1. };
        Frame {
            mass,
            power: mass * 9.81 * (0.3 + 0.1 * gift(7102)) * prime,
            quick: (2.5 + 1.1 * gift(7103) - (mass - 70.) * 0.012) * prime.max(0.8),
            nerve: 0.15 + 0.8 * gift(7104),
            guile: 0.1 + 0.85 * gift(7105),
            wind: (1. - self.get(i).fatigue as f32 / 1400.).clamp(0.35, 1.),
            lungs: (0.75 + 0.5 * gift(7106)) * prime,
            tail: body.tail == "thick",
        }
    }

    // A trip reserves nothing; only arrival fills a place.
    pub(super) fn take_ring_plan(&mut self, i: Id, plan: &Plan) -> bool {
        let now = self.s.clock.now;
        let Some(room) = self.ring_venue.filter(|&room| room == plan.to) else {
            self.start(i, Rest, self.get(i).room, 8);
            return true;
        };
        let here = self.get(i).room;
        if self.ring_offer(i).is_none() {
            self.start(i, Rest, here, 8);
            return true;
        }
        if here != room {
            return false;
        }
        let frame = self.ring_frame(i);
        self.start(i, Personal, room, SESSION);
        let a = self.edit(i);
        a.session = None;
        a.activity_reason = plan.why.clone().map(|reason| ActivityReason {
            hall_chair: None,
            act: Personal,
            start: now,
            reason,
        });
        let name = self.s.data.people[i].name.clone();
        if let Some(mut ring) = self.ring() {
            let slot = ring.people.iter().position(Option::is_none).unwrap();
            ring.people[slot] = Some(i);
            ring.started[slot] = now;
            ring.floor.enter(slot, frame);
            if ring.phase == RingPhase::Waiting {
                ring.phase = RingPhase::Bouts;
                ring.phase_start = now;
                ring.deadline = now + BOUTS;
                // Nobody starts the moment the second one turns up: there
                // is a jacket to take off, and others are on their way over.
                ring.floor.hold(GATHER * MINUTE);
                let first = ring.people.into_iter().flatten().next().unwrap();
                let line = format!(
                    "{name} walks over to the rope and takes {} up on it.",
                    self.s.data.people[first].name
                );
                ring.event = self.ring_event(i, "taken up", Some(first), line, vec![ring.event]);
            }
            self.s.rings.ring = Some(ring);
        } else {
            let line = format!(
                "{name} steps into the rope by the Hall yard and looks round for somebody to shift them."
            );
            let event = self.ring_event(i, "gathering", None, line, vec![]);
            let (day, taken, _) = self.s.rings.taken;
            self.s.rings.taken = (now / 1440, if day == now / 1440 { taken + 1 } else { 1 }, now);
            let mut floor = Floor::new(draw(self.s.seed, i, now));
            floor.enter(0, frame);
            let mut people = [None; MOST];
            people[0] = Some(i);
            let mut started = [0; MOST];
            started[0] = now;
            self.s.rings.ring = Some(Ring {
                room,
                people,
                started,
                phase: RingPhase::Waiting,
                phase_start: now,
                deadline: now + WAIT,
                opened: now,
                floor,
                event,
                best: None,
                met: 0,
            });
        }
        true
    }

    /// Someone walks off. It goes on while there are two.
    pub(super) fn leave_ring(&mut self, i: Id) {
        if !self.at_ring(i) {
            return;
        }
        let mut ring = self.ring().unwrap();
        let slot = ring.slot(i).unwrap();
        ring.people[slot] = None;
        ring.floor.leave(slot);
        if ring.count() == 0 {
            self.s.rings.ring = None;
            self.s.rings.taken.2 = self.s.clock.now;
        } else {
            self.s.rings.ring = Some(ring);
        }
    }

    pub(super) fn update_ring(&mut self) {
        let Some(mut ring) = self.ring() else { return };
        let now = self.s.clock.now;
        if ring.phase.live() && self.ring_closed_at(now) {
            let line = "Rain or a hard wind clears the rope by the Hall yard.".to_string();
            self.close_ring(ring, "canceled", line);
            return;
        }
        let due = (now - ring.opened) as u32 * MINUTE;
        while ring.floor.tick < due {
            if let Some(h) = ring.floor.step() {
                self.ring_happening(&mut ring, h);
            }
        }
        match ring.phase {
            RingPhase::Waiting if now >= ring.deadline => {
                let first = ring.people.into_iter().flatten().next().unwrap();
                let line = format!(
                    "Nobody takes {} up on it. The rope lies empty.",
                    self.s.data.people[first].name
                );
                self.close_ring(ring, "nobody", line);
                return;
            }
            RingPhase::Bouts => {
                if now + 1 >= ring.deadline || ring.count() < 2 {
                    ring.floor.closing = true;
                }
                if ring.floor.closing && ring.floor.bout.is_none() || now >= ring.deadline {
                    let line = self.ring_summary(&ring);
                    self.close_ring(ring, "closed", line);
                    return;
                }
            }
            RingPhase::Closed if now >= ring.deadline => {
                self.s.rings.ring = None;
                return;
            }
            _ => {}
        }
        self.s.rings.ring = Some(ring);
    }

    fn ring_summary(&self, ring: &Ring) -> String {
        let people = &self.s.data.people;
        let bouts = ring.floor.bouts;
        let mut line = match bouts {
            0 => "The rope by the Hall yard is left before anyone is put out of it.".to_string(),
            1 => "One bout in the rope by the Hall yard, and back to the day.".to_string(),
            n => format!("{n} bouts in the rope by the Hall yard."),
        };
        if let Some((streak, slot)) = ring.best.filter(|&(streak, _)| streak >= 2)
            && let Some(i) = ring.people[slot as usize]
        {
            write!(line, " {} stayed in for {streak}.", people[i].name).unwrap();
        }
        line
    }

    fn ring_happening(&mut self, ring: &mut Ring, h: Happening) {
        let Happening::Won { winner, loser, how, seconds, streak } = h else { return };
        let (Some(w), Some(l)) = (ring.people[winner as usize], ring.people[loser as usize]) else {
            return;
        };
        let now = self.s.clock.now;
        let people = &self.s.data.people;
        let (win, lose) = (people[w].name.clone(), people[l].name.clone());
        let down = ring.floor.man(loser as usize).is_some_and(|(_, m)| m.down);
        // The same ending is not told the same way twice running.
        let turn = (ring.floor.bouts as usize + w) % 3;
        let mut line = match (how, turn) {
            (How::Out, _) if seconds <= 4 => format!("{win} has {lose} over the rope in {seconds} seconds."),
            (How::Out, 0) => format!("{win} walks {lose} back over the rope."),
            (How::Out, 1) => format!("{win} leans on {lose} until the rope is under {lose}’s heels, and then behind them."),
            (How::Out, _) => format!("{lose} gives ground a step at a time and {win} sees them out of the rope."),
            (How::Down, 0) => format!("{win} puts {lose} on the sand, and gives them a hand up."),
            (How::Down, 1) => format!("{lose}’s feet cannot keep up with {win}’s shove. {win} pulls them up off the sand."),
            (How::Down, _) => format!("{win} has {lose} sitting in the sand, and holds out a paw."),
            (How::Missed, 0) if down => {
                format!("{lose} goes for {win}, finds nobody there and ends up face down in the sand.")
            }
            (How::Missed, 1) if down => format!("{win} steps aside. {lose} goes past and down."),
            (How::Missed, _) if down => {
                format!("{lose} puts everything into it, {win} lets go, and {lose} is on the sand.")
            }
            (How::Missed, 0) => format!("{lose} goes for {win}, finds nobody there and carries on out of the rope."),
            (How::Missed, 1) => format!("{win} steps aside and {lose} runs out over the rope."),
            (How::Missed, _) => {
                format!("{lose} charges, {win} is not there, and the rope is behind {lose} before they can stop.")
            }
            (How::Gave, _) => format!("{lose} steps back with a paw up after {seconds} seconds. {win} has it."),
        };
        let weight = |slot: u8| ring.floor.frames[slot as usize].mass;
        let over = weight(loser) - weight(winner);
        // Said the first time the two of them meet, and not again.
        let pair = 1u64 << (winner.min(loser) * 8 + winner.max(loser));
        let met = ring.met & pair != 0;
        ring.met |= pair;
        if over >= 14. && !met {
            write!(line, " {lose} has {} kilos on {win}.", over.round() as i32).unwrap();
        }
        // Whoever was seen off had been staying in.
        let had = ring.best.filter(|&(n, slot)| slot == loser && n >= 2 && streak == 1).map(|(n, _)| n);
        if let Some(n) = had {
            write!(line, " {lose} had seen off {n} before that.").unwrap();
        }
        if streak >= 3 {
            write!(line, " That is {streak} running.").unwrap();
        }
        if ring.best.is_none_or(|(n, _)| streak >= n) {
            ring.best = Some((streak, winner));
        }
        let record = self.s.rings.record.map_or(2, |(n, _, _)| n);
        if streak > record {
            self.s.rings.record = Some((streak, w, now / 1440));
            if streak >= 4 {
                write!(line, " Nobody has stayed in for {streak} before.").unwrap();
            }
        }
        ring.event = self.ring_event(w, "bout", Some(l), line, vec![ring.event]);
        for (i, won) in [(w, true), (l, false)] {
            let entry = self.s.rings.log.entry(i).or_default();
            entry.0 += u32::from(won);
            entry.1 += 1;
            let a = self.edit(i);
            a.emotion = (a.emotion + if won { 7 } else { -2 }).clamp(-1000, 1000);
            a.fatigue = (a.fatigue + 10 + i32::from(seconds) / 2).min(1000);
        }
        // Having had hold of each other is knowing each other a little
        // better, and a hand up is not forgotten. A score is worked off.
        for (a, b) in [(w, l), (l, w)] {
            let bond = self.edit(a).bonds.entry(b).or_default();
            bond.familiar += 1;
            if how == How::Down {
                bond.trust = (bond.trust + 1).min(40);
            }
            bond.rivalry = (bond.rivalry - 2).max(0);
        }
    }

    fn close_ring(&mut self, mut ring: Ring, kind: &str, line: String) {
        let now = self.s.clock.now;
        ring.phase = RingPhase::Closed;
        ring.phase_start = now;
        ring.deadline = now + SHOW;
        ring.floor.closing = true;
        let actor = ring
            .best
            .and_then(|(_, slot)| ring.people[slot as usize])
            .or_else(|| ring.people.into_iter().flatten().next())
            .unwrap();
        ring.event = self.ring_event(actor, kind, None, line, vec![ring.event]);
        for (slot, i) in ring.people.into_iter().enumerate() {
            let Some(i) = i else { continue };
            let a = self.get(i);
            let end = a.end;
            if a.act == Personal
                && a.start == ring.started[slot]
                && end > ring.deadline
                && self.s.clock.queue.remove(&(end, i))
            {
                self.edit(i).end = ring.deadline;
                self.s.clock.schedule(ring.deadline, i);
            }
        }
        self.s.rings.taken.2 = now;
        self.s.rings.ring = Some(ring);
    }

    fn ring_event(&mut self, i: Id, kind: &str, peer: Option<Id>, detail: String, parents: Vec<u64>) -> u64 {
        self.log(i, OFFER, kind, peer, detail, Payload::Ring, parents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a fortnight at the rope looks like:
    /// cargo test -p sim_core --lib a_fortnight_at_the_rope -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_fortnight_at_the_rope() {
        for (name, content) in [("village", VILLAGE), ("island", crate::EVERYONE)] {
            let mut sim = Sim::new(42, content);
            let mut seen = 0;
            for minute in 1..=14 * 1440 {
                sim.advance(minute);
                let fresh: Vec<_> = sim
                    .s
                    .events
                    .iter()
                    .filter(|e| e.id >= seen && e.system == OFFER)
                    .map(|e| (e.id, e.time, e.kind.clone(), e.detail.clone()))
                    .collect();
                for (id, t, kind, detail) in fresh {
                    seen = id + 1;
                    println!("{name} day {} {:02}:{:02} {kind}: {detail}", t / 1440, t % 1440 / 60, t % 60);
                }
            }
        }
    }

    #[test]
    fn bouts_are_fought_and_remembered() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut fought = 0;
        let mut seen = 0;
        for minute in 1..=8 * 1440 {
            sim.advance(minute);
            if let Some(ring) = sim.ring() {
                assert_eq!(ring.floor.tick, (minute - ring.opened) as u32 * MINUTE);
                for (slot, who) in ring.people.into_iter().enumerate() {
                    assert_eq!(who.is_some(), ring.floor.on[slot]);
                }
            }
            // The event ring forgets its oldest, so count them as they come.
            fought += sim.s.events.iter().filter(|e| e.id > seen && e.system == OFFER && e.kind == "bout").count();
            seen = sim.s.events.back().map_or(seen, |e| e.id);
            if fought >= 3 && sim.ring().is_none() {
                break;
            }
        }
        assert!(fought >= 3, "only {fought} bouts in eight days");
        let logged: u32 = sim.s.rings.log.values().map(|&(won, _)| won).sum();
        assert_eq!(logged as usize, fought);
        let faced: u32 = sim.s.rings.log.values().map(|&(_, bouts)| bouts).sum();
        assert_eq!(faced as usize, 2 * fought);
    }

    /// A gathering where somebody stayed in, or was seen off, is one of the
    /// week's stories.
    #[test]
    fn a_run_at_the_rope_is_told() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut stories = crate::stories::Stories::default();
        let mut seen = 0;
        for minute in 1..=10 * 1440 {
            sim.advance(minute);
            for e in sim.s.events.iter().filter(|e| e.id > seen) {
                stories.observe(e);
            }
            seen = sim.s.events.back().map_or(seen, |e| e.id);
        }
        let told = stories.told(&sim, None, 400);
        let rope: Vec<_> = told.iter().filter(|t| t.category == "The rope").collect();
        assert!(!rope.is_empty(), "nothing told of the rope");
        for t in &rope {
            println!("{}: {}", t.headline, t.story);
            assert!(t.story.contains("steps into the rope"), "{}", t.story);
        }
    }
}
