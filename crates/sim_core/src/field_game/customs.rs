//! What Hill path does after the whistle, and how it came to.
//!
//! Nothing here is laid down in advance. A match ends with something in it
//! (settled on the next goal, somebody's two goals, a keeper who would not
//! be beaten, an own goal, a hiding) and one of the players may call for
//! something on the spot: throw them in the air, get them, give them one
//! more kick, two lines. Whoever feels like it comes to it. The pitch then
//! plays it out with real bodies (`play/rite.rs`), so it can go wrong.
//!
//! If it came off, that is now what Hill path does on that occasion, and
//! the island keeps who started it and when. The next time the occasion
//! comes round, somebody who was there calls for it again. People who have
//! never seen it are slow to it. Now and then somebody changes it: one more
//! throw than last time, or the other side waved in as well. A change that
//! comes off stays; one that ends with somebody on their back does not.
//! When nobody on the pitch remembers it, it is not done, and after a long
//! enough gap somebody starts something else.
//!
//! What must stay true:
//! - Every custom began on a real evening, with a real caller, over
//!   something that happened in that match.
//! - Nobody is made to join, and the one it is for can wave it off.
//! - The outcome is whatever the bodies did. Nothing is written until then.

use super::play::{Act, End, HANDS, Rite};
use super::*;

/// How many throws anybody starts with.
const THROWS: u8 = 3;
/// After this long undone, a custom is forgotten and something else can begin.
const FORGOTTEN: u64 = 45;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Occasion {
    /// An own goal.
    OwnGoal,
    /// A keeper who kept out six or more and let in none.
    Wall,
    /// Won by three or more.
    Hiding,
    /// Level at time, and somebody found the next goal.
    Settled,
    /// Two or more goals from one player.
    Haul,
    Win,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    /// One more throw than last time.
    More,
    /// The other side as well.
    Wide,
    /// Not that again: something else, from now on, if it comes off.
    Instead,
}

/// What somebody called for tonight, until the bodies have settled it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Called {
    pub occasion: Occasion,
    pub act: Act,
    pub lead: Id,
    pub subject: Id,
    /// Nobody has done this here before.
    pub founding: bool,
    pub change: Option<(Change, Id)>,
    /// The day it was first done, and how often since.
    pub born: u64,
    pub kept: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Custom {
    pub occasion: Occasion,
    pub act: Act,
    pub founder: Id,
    /// Whom it was first done to.
    pub first: Id,
    pub born: u64,
    pub last: u64,
    pub kept: u16,
    pub throws: u8,
    pub wide: bool,
    /// Everyone who has been on the pitch when it was done.
    pub knows: BTreeSet<Id>,
    /// What has become of it since, newest last: the day, who, and what.
    pub turns: Vec<(u64, Id, String)>,
}

impl Custom {
    /// What people call it.
    pub fn name(&self) -> &'static str {
        act_name(self.act)
    }
}

pub fn act_name(act: Act) -> &'static str {
    match act {
        Act::Toss => "the throw",
        Act::Heap => "the heap",
        Act::LastKick => "the last kick",
        Act::Tunnel => "the two lines",
    }
}

impl Sim {
    /// What Hill path has come to do after a match.
    pub fn field_customs(&self) -> &[Custom] {
        &self.s.field_games.customs
    }

    fn short(&self, i: Id) -> &str {
        self.s.data.people[i].name.split(' ').next().unwrap_or_default()
    }

    /// What this match had in it, rarest first, and whom each is about.
    fn field_occasions(&self, game: &FieldGame) -> Vec<(Occasion, usize, String)> {
        let men = &game.play.men;
        let on = |s: usize| game.players[s].is_some() && men[s].on;
        let mut found = Vec::new();
        if let Some(s) = game.own.map(usize::from).filter(|&s| on(s)) {
            found.push((Occasion::OwnGoal, s, "for the own goal".into()));
        }
        let wall = (0..MOST)
            .filter(|&s| on(s) && game.play.keeper(s) && men[s].saves >= 6 && game.play.score[1 - game.side(s)] == 0)
            .max_by_key(|&s| (men[s].saves, MOST - s));
        if let Some(s) = wall {
            found.push((Occasion::Wall, s, format!("for keeping out {}", men[s].saves)));
        }
        let Some(winner) = game.winner() else { return found };
        let [gold, blue] = game.play.score;
        if gold.abs_diff(blue) >= 3 {
            let beaten = (0..MOST).find(|&s| on(s) && game.side(s) != winner && game.play.keeper(s));
            if let Some(s) = beaten {
                let (most, least) = (gold.max(blue), gold.min(blue));
                found.push((Occasion::Hiding, s, format!("after a {most}–{least} hiding")));
            }
        }
        let last = game.last_scorer.map(usize::from).filter(|&s| on(s) && game.side(s) == winner);
        if let Some(s) = last.filter(|_| game.extra) {
            found.push((Occasion::Settled, s, "for the goal that settled it".into()));
        }
        let star = (0..MOST)
            .filter(|&s| on(s) && game.side(s) == winner && men[s].goals >= 2)
            .max_by_key(|&s| (men[s].goals, MOST - s));
        if let Some(s) = star {
            let n = if men[s].goals == 2 { "two".to_string() } else { men[s].goals.to_string() };
            found.push((Occasion::Haul, s, format!("for scoring {n}")));
        }
        let best = (0..MOST)
            .filter(|&s| on(s) && game.side(s) == winner)
            .max_by_key(|&s| (men[s].goals, men[s].saves, MOST - s));
        if let Some(s) = last.or(best) {
            found.push((Occasion::Win, s, "for the win".into()));
        }
        found
    }

    /// The whistle has gone: does anybody call for anything?
    pub(super) fn call_field_rite(&mut self, game: &mut FieldGame) {
        let now = self.s.clock.now;
        let day = now / 1440;
        let seed = self.s.seed;
        self.s.field_games.customs.retain(|c| day < c.last + FORGOTTEN);
        let here: Vec<(usize, Id)> = (0..MOST)
            .filter(|&s| game.play.men[s].on)
            .filter_map(|s| Some((s, game.players[s]?)))
            .collect();
        let occasions = self.field_occasions(game);
        // What is already done here comes before anything new.
        let known = occasions.iter().find_map(|(o, s, why)| {
            let c = self.s.field_games.customs.iter().find(|c| c.occasion == *o)?;
            Some((c.clone(), *s, why.clone()))
        });
        let roll = |salt: u64, who: Id| (draw(seed, who, now ^ salt) % 1000) as i32;
        let social = |i: Id| self.s.data.people[i].social;
        let (custom, slot, why, founding) = match known {
            Some((c, s, why)) => (c, s, why, false),
            None => {
                // Somebody has to be the sort to start a thing.
                let Some((occasion, s, why)) = occasions.into_iter().next() else { return };
                let subject = game.players[s].unwrap();
                let lead = here
                    .iter()
                    .filter(|&&(k, _)| k != s && (occasion == Occasion::OwnGoal || game.side(k) == game.side(s)))
                    .map(|&(_, i)| i)
                    .max_by_key(|&i| (social(i) * 6 + roll(71, i), i));
                let Some(lead) = lead else { return };
                let keen = 250 + social(lead) * 5 + if occasion == Occasion::Win { 0 } else { 200 };
                if roll(72, lead) >= keen {
                    return;
                }
                let acts: &[Act] = match occasion {
                    Occasion::OwnGoal => &[Act::LastKick, Act::Heap],
                    Occasion::Wall => &[Act::Tunnel, Act::Toss],
                    Occasion::Hiding => &[Act::LastKick, Act::Tunnel],
                    Occasion::Settled => &[Act::Toss, Act::Heap],
                    Occasion::Haul => &[Act::Toss, Act::Tunnel, Act::Heap],
                    Occasion::Win => &[Act::Heap, Act::Toss, Act::Tunnel],
                };
                let act = acts[draw(seed, lead, day ^ 73) as usize % acts.len()];
                let custom = Custom {
                    occasion,
                    act,
                    founder: lead,
                    first: subject,
                    born: day,
                    last: day,
                    kept: 0,
                    throws: THROWS,
                    wide: matches!(act, Act::LastKick | Act::Tunnel),
                    knows: BTreeSet::new(),
                    turns: Vec::new(),
                };
                (custom, s, why, true)
            }
        };
        let subject = game.players[slot].unwrap();
        let knowers: Vec<Id> =
            here.iter().map(|&(_, i)| i).filter(|i| *i != subject && custom.knows.contains(i)).collect();
        let lead = if founding {
            custom.founder
        } else if knowers.contains(&custom.founder) {
            custom.founder
        } else if let Some(&i) = knowers.iter().max_by_key(|&&i| (social(i), i)) {
            i
        } else {
            // Nobody here has seen it done.
            if custom.kept >= 2 {
                let line = format!(
                    "Nobody at Hill path tonight has seen {} done. {} gets a handshake.",
                    custom.name(),
                    self.short(subject)
                );
                game.event = self.field_event(subject, "rite missed", line, vec![game.event]);
            }
            return;
        };
        let (me, them) = (self.short(subject).to_string(), self.short(lead).to_string());
        // The one it is for can wave it off.
        let a = self.get(subject);
        let sour = a.fatigue >= 900 || a.emotion < -250 || (social(subject) < 30 && roll(74, subject) < 150);
        if sour && custom.act != Act::Tunnel {
            let line = format!("{them} calls {} for {me}. {me} waves it off: \"Not tonight.\"", custom.name());
            game.event = self.field_event(subject, "rite refused", line, vec![game.event]);
            return;
        }
        // Somebody may change it.
        let mut wide = custom.wide;
        let mut throws = custom.throws;
        let mut change = None;
        let mut act = custom.act;
        if !founding && custom.kept >= 1 {
            let by = knowers.iter().copied().max_by_key(|&i| (roll(75, i), i)).unwrap_or(lead);
            if roll(76, by) < 200 + social(by) * 3 {
                // Done often enough, somebody is tired of it.
                let others = [Act::Toss, Act::Heap, Act::Tunnel];
                let other = others[draw(seed, by, day ^ 81) as usize % others.len()];
                if custom.kept >= 4 && other != act && roll(80, by) < 420 {
                    act = other;
                    throws = THROWS;
                    wide = matches!(act, Act::Tunnel);
                    change = Some((Change::Instead, by));
                } else if custom.act == Act::Toss && roll(77, by) < 650 {
                    throws += 1;
                    change = Some((Change::More, by));
                } else if !wide {
                    wide = true;
                    change = Some((Change::Wide, by));
                }
            }
        }
        // Who comes to it.
        let lead_slot = game.slot(lead).unwrap();
        let mut rite = Rite {
            act,
            subject: slot as u8,
            lead: lead_slot as u8,
            want: throws,
            ..Rite::default()
        };
        for &(k, i) in &here {
            if k == slot {
                continue;
            }
            let same = game.side(k) == game.side(slot);
            let knows = custom.knows.contains(&i);
            let bond = self.get(i).bonds.get(&lead).map_or(0, |b| b.trust);
            let keen = if i == lead {
                1000
            } else if self.get(i).fatigue >= 930 {
                0
            } else if !same && !wide {
                0
            } else {
                450 + social(i) * 3 + bond * 8 + if knows { 300 } else { 0 } + if same { 150 } else { -100 }
            };
            if roll(78, i) < keen {
                rite.hands |= 1 << k;
                rite.lag[k] = if i == lead {
                    0
                } else if knows {
                    (roll(79, i) % 4) as u8
                } else {
                    5 + (roll(79, i) % 9) as u8
                };
            }
        }
        let occasion = custom.occasion;
        let line = if founding {
            let tail = "Nobody at Hill path has done that before.";
            match custom.act {
                Act::Toss => format!("{them} shouts \"Up with {me}!\" {why}. {tail}"),
                Act::Heap => format!("{them} shouts \"Get {me}!\" {why}. {tail}"),
                Act::LastKick => {
                    format!("{them} rolls the ball out {why}: \"One more, {me}. Go on.\" {tail}")
                }
                Act::Tunnel => {
                    format!("{them} waves everyone into two lines {why}: \"Make way for {me}.\" {tail}")
                }
            }
        } else {
            let since = if custom.founder == lead {
                format!("as {them} first did on day {}", custom.born + 1)
            } else {
                format!("as Hill path has since {} started it on day {}", self.short(custom.founder), custom.born + 1)
            };
            let changed = match change {
                Some((Change::More, by)) => {
                    format!(" {}: \"One more than last time.\" That makes {throws}.", self.short(by))
                }
                Some((Change::Wide, by)) => {
                    format!(" {} waves the other side in as well.", self.short(by))
                }
                Some((Change::Instead, by)) => format!(
                    " {}: \"Not {} again. {}\"",
                    self.short(by),
                    custom.name(),
                    match act {
                        Act::Toss => format!("Up with {me}!"),
                        Act::Heap => format!("Get {me}!"),
                        _ => format!("Two lines. Make way for {me}."),
                    }
                ),
                None => String::new(),
            };
            format!("{them} calls {} for {me} {why}, {since}.{changed}", custom.name())
        };
        game.event = self.field_event(lead, "rite", line, vec![game.event]);
        game.play.begin_rite(rite);
        if game.play.rite.is_none() {
            return;
        }
        game.called = Some(Called {
            occasion,
            act,
            lead,
            subject,
            founding,
            change,
            born: custom.born,
            kept: custom.kept,
        });
    }

    /// The pitch is emptying: what came of it, and what Hill path keeps.
    pub(super) fn settle_field_rite(&mut self, game: &mut FieldGame) {
        let (Some(called), Some(rite)) = (game.called.take(), game.play.rite) else { return };
        let day = self.s.clock.now / 1440;
        let Called { occasion, act, lead, subject, founding, change, .. } = called;
        let (me, them) = (self.short(subject).to_string(), self.short(lead).to_string());
        let hands: Vec<Id> = (0..MOST).filter(|&k| rite.joined(k)).filter_map(|k| game.players[k]).collect();
        let n = hands.len();
        let done = rite.done;
        let keeper = game.players[rite.keeper as usize].map(|i| self.short(i).to_string()).unwrap_or_default();
        let count = |n: u8| match n {
            1 => "once".to_string(),
            2 => "twice".to_string(),
            n => format!("{n} times"),
        };
        let (kind, actor, mut line, came_off) = match (act, rite.end) {
            (Act::Toss, End::Kept) => (
                "rite kept",
                subject,
                format!("{n} pairs of hands throw {me} {} and are there every time {me} comes down.", count(done)),
                true,
            ),
            (Act::Toss, End::Dropped) => (
                "rite dropped",
                subject,
                format!(
                    "{me} goes up {} and is caught {}. Everyone stands over {me} saying sorry.",
                    count(done + 1),
                    if done == 0 { "not at all".into() } else { count(done) }
                ),
                done >= THROWS,
            ),
            (Act::Toss, _) => (
                "rite fizzled",
                lead,
                format!(
                    "{} to it, and it takes {HANDS} to throw anybody. {them} lets go of {me}.",
                    match n {
                        0 => "Nobody comes".to_string(),
                        1 => "Only one comes".to_string(),
                        _ => format!("Only {n} come"),
                    }
                ),
                false,
            ),
            (Act::Heap, End::Kept) => (
                "rite kept",
                subject,
                format!(
                    "{me} runs for it and is brought down. {} on top.",
                    match done {
                        0 | 1 => "One lands".to_string(),
                        k => format!("{k} land"),
                    }
                ),
                true,
            ),
            (Act::Heap, End::Away) => (
                "rite away",
                subject,
                format!("{me} runs for it and nobody at Hill path can catch {me}."),
                n >= 1,
            ),
            (Act::LastKick, End::Scored) if rite.switched => (
                "rite scored",
                subject,
                format!("{keeper} goes early. {me} changes aim at the last instant and slips the ball the other way."),
                true,
            ),
            (Act::LastKick, End::Scored) => {
                ("rite scored", subject, format!("{me} puts the last kick past {keeper}."), true)
            }
            (Act::LastKick, End::Saved) => {
                ("rite saved", subject, format!("{keeper} keeps out {me}'s last kick."), true)
            }
            (Act::LastKick, End::Missed) => (
                "rite missed kick",
                subject,
                format!("{me}'s last kick goes wide of {keeper}'s goal. Nobody says anything."),
                true,
            ),
            (Act::Tunnel, End::Kept) => {
                let told = if n < 4 {
                    format!("Only {n} line up, and {me} walks between them anyway.")
                } else {
                    format!("{me} walks between two lines of {n}.")
                };
                ("rite kept", subject, told, true)
            }
            _ => ("rite fizzled", lead, format!("Nothing comes of it. {them} shrugs."), false),
        };
        // What it does to the people in it.
        let (lift, legs) = match rite.end {
            End::Kept | End::Away => (14, 12),
            End::Scored => (18, 4),
            End::Saved => (2, 4),
            End::Dropped => (-6, 24),
            End::Missed => (-5, 4),
            _ => (0, 0),
        };
        let a = self.edit(subject);
        a.emotion = (a.emotion + lift).clamp(-1000, 1000);
        a.fatigue = (a.fatigue + legs).min(1000);
        if rite.end == End::Fizzled || rite.end == End::Open {
            let a = self.edit(lead);
            a.emotion = (a.emotion - 6).clamp(-1000, 1000);
        }
        if rite.end == End::Saved
            && let Some(k) = game.players[rite.keeper as usize]
        {
            let a = self.edit(k);
            a.emotion = (a.emotion + 10).clamp(-1000, 1000);
        }
        // A beaten player who scored the last kick comes back tomorrow.
        if rite.end == End::Scored
            && let Some(form) = self.s.field_games.form.get_mut(&subject)
        {
            form.1 = form.1.max(10);
        }
        if came_off {
            for &i in &hands {
                let a = self.edit(i);
                a.emotion = (a.emotion + 5).clamp(-1000, 1000);
                for (a, b) in [(i, subject), (subject, i)] {
                    let bond = self.edit(a).bonds.entry(b).or_default();
                    bond.familiar += 1;
                    if rite.end != End::Dropped {
                        bond.trust = (bond.trust + 1).min(40);
                    }
                }
            }
        }
        // What Hill path keeps of it.
        let everyone: Vec<Id> = game.players.into_iter().flatten().collect();
        let customs = &mut self.s.field_games.customs;
        let at = customs.iter().position(|c| c.occasion == occasion);
        if founding && came_off && at.is_none() {
            customs.push(Custom {
                occasion,
                act,
                founder: lead,
                first: subject,
                born: day,
                last: day,
                kept: 1,
                throws: THROWS,
                wide: matches!(act, Act::LastKick | Act::Tunnel),
                knows: everyone.iter().copied().collect(),
                turns: vec![(day, lead, format!("{them} started it, for {me}"))],
            });
        } else if let Some(c) = at.map(|k| &mut customs[k]).filter(|_| !founding && came_off) {
            c.kept += 1;
            c.last = day;
            c.knows.extend(everyone.iter().copied());
            let mut turn = None;
            match (change, rite.end) {
                (Some((Change::Instead, by)), _) => {
                    let old = c.name();
                    c.act = act;
                    c.throws = THROWS;
                    c.wide = matches!(act, Act::Tunnel);
                    let who = self.s.data.people[by].name.split(' ').next().unwrap_or_default();
                    write!(line, " So it is {} now, not {old}.", act_name(act)).unwrap();
                    turn = Some((by, format!("{who} made it {} instead of {old}", act_name(act))));
                }
                (_, End::Dropped) => {
                    if c.throws > THROWS || rite.want > THROWS {
                        line.push_str(" The throw goes back to three.");
                    }
                    c.throws = THROWS;
                    turn = Some((subject, format!("{me} was dropped")));
                }
                (Some((Change::More, by)), End::Kept) => {
                    c.throws = rite.want;
                    let who = self.s.data.people[by].name.split(' ').next().unwrap_or_default();
                    turn = Some((by, format!("{who} made it {}", count(rite.want))));
                }
                (Some((Change::Wide, by)), _) => {
                    let across = hands
                        .iter()
                        .filter(|&&i| game.slot(i).is_some_and(|k| game.side(k) != game.side(rite.subject as usize)))
                        .count();
                    if across >= 1 {
                        c.wide = true;
                        let who = self.s.data.people[by].name.split(' ').next().unwrap_or_default();
                        turn = Some((by, format!("{who} waved both sides in")));
                    } else {
                        line.push_str(" The other side stays where it is.");
                    }
                }
                (_, End::Away) => turn = Some((subject, format!("nobody could catch {me}"))),
                _ => {}
            }
            if let Some((who, what)) = turn {
                c.turns.push((day, who, what));
                if c.turns.len() > 8 {
                    c.turns.remove(1);
                }
            }
            if c.kept == 3 {
                write!(line, " Three times now: it is what Hill path does.").unwrap();
            }
        }
        let changed = change.is_some() && came_off && rite.end != End::Dropped;
        let kind = match kind {
            "rite away" | "rite fizzled" => kind,
            _ if founding && came_off => "rite born",
            "rite kept" if changed => "rite changed",
            other => other,
        };
        let actor = match (kind, change) {
            ("rite born", _) => lead,
            ("rite changed", Some((_, by))) => by,
            _ => actor,
        };
        game.event = self.field_event(actor, kind, line, vec![game.event]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The minutes to point a capture at, on the roster the game is played with.
    /// cargo test -p sim_core --lib where_to_look_for_customs -- --ignored --nocapture
    #[test]
    #[ignore]
    fn where_to_look_for_customs() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let mut seen = 0;
        for minute in 1..=30 * 1440 {
            sim.advance(minute);
            for e in sim.s.events.iter().filter(|e| e.id > seen && e.system == OFFER) {
                if e.kind.starts_with("rite") {
                    println!("minute {} (day {}) {}: {}", e.time, e.time / 1440 + 1, e.kind, e.detail);
                }
            }
            seen = sim.s.events.back().map_or(seen, |e| e.id);
        }
    }

    /// The evening something was first done is told, with who called for it.
    #[test]
    fn a_first_is_a_chronicle_story() {
        // Which evening it comes on shifts with every other pastime, so look
        // for one rather than pinning a day.
        let (sim, stories, endings) = [42, 7, 5, 3]
            .into_iter()
            .find_map(|seed| {
                let mut sim = Sim::new(seed, VILLAGE);
                let mut stories = crate::stories::Stories::default();
                let mut endings = Vec::new();
                let mut seen = 0;
                for minute in 1..=6 * 1440 {
                    if !endings.is_empty() && minute % 1440 == 1 {
                        break;
                    }
                    sim.advance(minute);
                    for e in sim.s.events.iter().filter(|e| e.id > seen) {
                        if e.system == OFFER && e.kind == "rite born" {
                            endings.push(e.detail.clone());
                        }
                        stories.observe(e);
                    }
                    seen = sim.s.events.back().map_or(seen, |e| e.id);
                }
                println!("seed {seed}: {} born", endings.len());
                (!endings.is_empty()).then_some((sim, stories, endings))
            })
            .expect("nothing was first done at Hill path in six days of four villages");
        let told = stories.told(&sim, None, 400);
        let first = told
            .iter()
            .find(|t| t.category == "Soccer" && t.headline.contains("started something"))
            .unwrap_or_else(|| {
                let football: Vec<_> = told.iter().filter(|t| t.category == "Soccer").collect();
                panic!("{football:#?}")
            });
        println!("{}\n{}", first.headline, first.story);
        assert!(first.story.contains("Nobody at Hill path has done that before."));
        assert!(
            endings.iter().any(|line| first.story.ends_with(line.as_str())),
            "the story ends with what the bodies did: {endings:?}"
        );
    }

    /// A season of evenings at Hill path, and what it came to do there.
    #[test]
    fn hill_path_comes_to_have_its_own_ways() {
        let mut born = 0;
        let mut kinds = BTreeMap::<String, usize>::new();
        for seed in [42, 7] {
            let mut sim = Sim::new(seed, VILLAGE);
            let mut seen = 0;
            for minute in 1..=40 * 1440 {
                sim.advance(minute);
                let events = &sim.s.events;
                for e in events.iter().filter(|e| e.id > seen && e.system == OFFER) {
                    if e.kind.starts_with("rite") {
                        *kinds.entry(e.kind.clone()).or_default() += 1;
                        println!("seed {seed} day {} {}: {}", e.time / 1440 + 1, e.kind, e.detail);
                    }
                }
                seen = events.back().map_or(seen, |e| e.id);
            }
            for c in sim.field_customs() {
                println!("{c:?}");
                assert!(c.kept >= 1);
                assert!(c.knows.contains(&c.founder), "the founder was there");
                assert_eq!(c.turns[0].0, c.born);
                born += 1;
            }
            if let Some(game) = sim.field_game() {
                assert!(game.called.is_none() || game.phase == FieldPhase::Finished);
            }
        }
        println!("{kinds:?}");
        assert!(born >= 2, "{kinds:?}");
        assert!(kinds.get("rite").copied().unwrap_or(0) >= 4, "{kinds:?}");
    }
}
