//! People: who the resident seeks out and how they feel about them. The
//! `Company` provider offers a favour returned, a call at a friend's door and
//! a word with whoever is at hand (`talk_partners`, where a favour owed raises
//! a partner's worth). The `Bonds` and `Standing` biases weigh friendship,
//! quarrels, respect and feuds on any option shared with someone.

use super::*;

/// People: a favor to return where it was done, someone at hand to talk to.
pub(super) struct Company;
impl Provider for Company {
    fn name(&self) -> &'static str {
        "company"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let (i, a, p, now) = (cx.i, cx.a, cx.p, cx.now);
        if !cx.bedtime && (8..21).contains(&cx.hour) && a.hunger < 230 && a.fatigue < 900
            && let Some((peer, room, walk)) = sim.birthday_call(i)
        {
            out.add_walked(Need::Company, Talk, room, 120 + p.community / 2 + p.duty / 4,
                Some(peer), "a belated birthday", (walk / 4) as i32);
        }
        if !cx.bedtime && (7..21).contains(&cx.hour) && a.hunger < 260 && a.fatigue < 900
            && now >= a.last_chat + 60 && a.storm_call.is_some()
            && let Some(call) = sim.storm_visit(i)
        {
            let room = sim.get(call.peer).room;
            if let Some(walk) = sim.walk_estimate(i, a.room, room) {
                out.add_walked(Need::Company, Talk, room, 205 + p.community / 3,
                    Some(call.peer), "lend a hand after the weather", (walk / 4) as i32);
            }
        }
        // Return close to when the favor happened, using only the debtor's own
        // memory of the time and place. The creditor may be elsewhere.
        if a.hunger < 230
            && a.fatigue < 900
            && now >= a.last_chat + 115
            && let Some((j, room, _, walk)) = a
                .bonds
                .iter()
                .filter_map(|(&j, b)| {
                    let (room, when) = b.revisit?;
                    if b.rift.is_some()
                        || sim.active_resident(j).is_none()
                        || now < when + 1440
                        || sim.s.data.district(room) != cx.local
                        || room == a.room
                    {
                        return None;
                    }
                    let walk = sim.travel_minutes(i, a.room, room);
                    let arrival = now + walk;
                    let gap = (arrival % 1440).abs_diff(when % 1440);
                    (gap.min(1440 - gap) <= 60).then_some((j, room, when, walk))
                })
                .min_by_key(|&(_, _, when, _)| when)
        {
            let offer = out.add(
                Need::Company,
                Personal,
                room,
                44 + p.community / 2 + p.duty / 4 + cx.noise / 2 - (walk / 5) as i32,
                Some(j),
            );
            // A remembered favor has a short window to act on it. Give it
            // weight against general company while the place and time match.
            let obligation = 24;
            offer.score += obligation;
            if let Some(why) = &mut offer.why {
                why.factors.push(("returning a favor".into(), obligation));
            }
        }
        // If the old meeting place didn't work, try the helper's posted
        // shift once over the next three days. They may have stepped out.
        if !cx.bedtime && a.hunger < 230 && a.fatigue < 850 && now >= a.last_chat + 115 {
            for (&j, bond) in &a.bonds {
                let Some(missed) = bond.missed_favor_at else { continue };
                if bond.rift.is_some() || bond.owed == 0
                    || !(120..=3 * 1440).contains(&now.saturating_sub(missed))
                {
                    continue;
                }
                if let Some((job, walk)) = sim.walk_to_shift(i, j) {
                    let offer = out.add_walked(
                        Need::Company, Personal, job, 82 + p.community / 2 + p.duty / 4,
                        Some(j), "walk to their shift", (walk / 4) as i32,
                    );
                    if let Some(why) = &mut offer.why {
                        why.room_choice = Some("looking for them at work to return a favor".into());
                    }
                }
            }
        }
        // Lonely enough, and with the evening or a free day to spend, a
        // resident calls on a friend at home: the friend they trust most who
        // lives in the settlement they are standing in. They know the door,
        // not whether anyone is behind it.
        let free = if cx.workday {
            (17..21).contains(&cx.hour)
        } else {
            (10..20).contains(&cx.hour)
        };
        if p.machine.is_none()
            && free
            && cx.needs.company >= 70
            && a.hunger < 230
            && a.fatigue < 850
            && let Some((j, door, trust)) = a
                .bonds
                .iter()
                .filter(|(_, b)| b.friends.is_some() && b.rift.is_none())
                .filter_map(|(&j, b)| {
                    let door = sim.active_resident(j)?.home;
                    (door != a.room
                        && door != p.home
                        && sim.s.data.district(door) == cx.local
                        && sim.s.data.route_for(i, a.room, door).is_some())
                    .then_some((j, door, b.trust))
                })
                .max_by_key(|&(j, _, trust)| (trust, std::cmp::Reverse(j)))
        {
            let o = out.add(Need::Company, Personal, door, 50 + cx.noise + a.mood, None);
            let warmth = (trust / 4).clamp(0, 20);
            o.score += warmth;
            if let Some(w) = &mut o.why {
                w.factors
                    .push((format!("calling on {}", sim.s.data.people[j].name), warmth));
            }
        }
        for (j, score) in talk_partners(sim, cx).into_iter().take(OFFERS) {
            let offer = out.add(Need::Company, Talk, a.room, score, Some(j));
            if sim.can_offer_stacking(i, j)
                && let Some(why) = &mut offer.why
            {
                why.base -= 30;
                why.factors
                    .push(("split the remaining freight lifts".into(), 30));
            }
        }
    }
}

/// An Icon on a free turn walks to the door of a household it has heard
/// is going without and offers to introduce a neighbour with a spare
/// (`neighbourly.rs`). On duty turns the shift's worth wins; between them
/// it outweighs idling or a passing chat for an Icon with a sense of
/// community.
pub(super) struct NeighbourlyCall;
impl Provider for NeighbourlyCall {
    fn name(&self) -> &'static str {
        crate::neighbourly::NEIGHBOURLY_CALL
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if cx.p.machine.is_none() || !(9..19).contains(&cx.hour) {
            return;
        }
        let Some((intro, walk)) = sim.neighbourly_call_for(cx.i) else {
            return;
        };
        out.add_walked(
            Need::Company,
            Personal,
            intro.doorstep,
            100 + cx.p.community / 3,
            Some(intro.member),
            "walk to their door",
            (walk / 4) as i32,
        );
    }
}

/// The old custom (`custom.rs`): somebody free walks over and sits with an
/// Icon that has stood down for want of company.
pub(super) struct SittingWith;
impl Provider for SittingWith {
    fn name(&self) -> &'static str {
        crate::custom::SIT
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if cx.bedtime
            || !(8..21).contains(&cx.hour)
            || cx.a.hunger >= 230
            || cx.a.fatigue >= 850
            || cx.a.ill_until > cx.now
            || cx.a.meetup.is_some()
            || cx.a.carrying.is_some()
        {
            return;
        }
        let Some((icon, dock, walk, score)) = sim.quiet_icon_for(cx.i) else {
            return;
        };
        out.add_walked(
            Need::Company,
            Personal,
            dock,
            score,
            Some(icon),
            "walk over to sit with them",
            (walk / 4) as i32,
        );
    }
}

/// An Icon too long without a word stops what it is doing and stands down
/// at its own dock until somebody comes (`custom.rs`). Servicing still wins.
pub(super) struct StandingDown;
impl Provider for StandingDown {
    fn name(&self) -> &'static str {
        crate::custom::STAND_DOWN
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if cx.p.machine.is_some() && sim.icon_quiet(cx.i).is_some() {
            out.add(Need::Ease, Rest, cx.p.home, 320, None);
        }
    }
}

/// An older resident's supper for a neighbour, one step per provider
/// (`welcome.rs`): the walk to ask them, home for the portions, to the café
/// to eat, and the guest's walk back days later to look in on the host.
pub(super) struct Welcoming(pub &'static str);
impl Provider for Welcoming {
    fn name(&self) -> &'static str {
        self.0
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let Some(o) = sim.welcome_option(cx.i, self.0, cx.hour, cx.bedtime) else {
            return;
        };
        let walk = if o.to == cx.a.room {
            "stay"
        } else if self.0 == crate::welcome::INVITE || self.0 == crate::welcome::CHECK_IN {
            "walk to their door"
        } else {
            "walk over"
        };
        out.add_walked(
            Need::Company,
            Personal,
            o.to,
            o.score,
            Some(o.peer),
            walk,
            (o.walk / 4) as i32,
        );
    }
}

/// A personal invitation competes with the resident's ordinary free-time choices.
pub(super) struct RomanceCompany;

impl Provider for RomanceCompany {
    fn name(&self) -> &'static str {
        crate::romance::PROVIDER
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if cx.bedtime || !sim.free_for_romance(cx.i) {
            return;
        }
        for &peer in cx.a.bonds.keys() {
            let Some((room, walk, mutual)) = sim.romance_opportunity(cx.i, peer) else {
                continue;
            };
            out.add_walked(
                Need::Company,
                Talk,
                room,
                if mutual { 115 } else { 97 } + cx.p.social / 2 + cx.a.mood,
                Some(peer),
                if room == cx.p.home {
                    "walk to the common room"
                } else {
                    "walk over to meet them"
                },
                walk as i32,
            );
        }
    }
}

/// A cooled quarrel can send someone across town to make it right.
pub(super) struct VisitToMakeAmends;
impl Provider for VisitToMakeAmends {
    fn name(&self) -> &'static str {
        crate::social::AMENDS_VISIT
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let a = cx.a;
        if cx.p.machine.is_some()
            || cx.bedtime
            || a.hunger >= 230
            || a.fatigue >= 850
            || cx.now < a.last_chat + 115
        {
            return;
        }
        // The work roster gives the visitor somewhere to look. The other
        // person's location and willingness only become clear on arrival.
        for (&peer, bond) in &a.bonds {
            if bond.rift.is_none() || !sim.ready(cx.i, peer) {
                continue;
            }
            let Some((job, walk)) = sim.walk_to_shift(cx.i, peer) else {
                continue;
            };
            out.add_walked(
                Need::Company,
                Talk,
                job,
                55 + cx.p.community / 2,
                Some(peer),
                "walk to make amends",
                (walk / 4) as i32,
            );
        }
    }
}

/// Someone was not where they always are (`habits.rs`), and the regular
/// who noticed has an hour of their own: they go and find them, to ask.
/// Worth more to the neighbourly and to a friend; never worth a meal, a
/// shift or a night's sleep.
pub(super) struct Asking;
impl Provider for Asking {
    fn name(&self) -> &'static str {
        crate::habits::ASK
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let a = cx.a;
        if cx.bedtime || a.ill_until > cx.now || a.hunger >= 230 || a.fatigue >= 850 {
            return;
        }
        let Some((peer, room, walk)) = sim.asking_goal(cx.i) else {
            return;
        };
        let fond = a.bonds.get(&peer).map_or(0, |b| b.trust.max(0) + if b.friends.is_some() { 25 } else { 0 });
        out.add_walked(
            Need::Company,
            Talk,
            room,
            130 + cx.p.community / 2 + fond,
            Some(peer),
            "walk to find them",
            (walk / 3) as i32,
        );
    }
}

/// A thought the observer whispered (`whisper.rs`): go and find the one
/// it was about. It outweighs an ordinary hour, not a body that must eat or
/// sleep, and it waits while the other is away, asleep or just spoken to.
pub(super) struct Heeding;
impl Provider for Heeding {
    fn name(&self) -> &'static str {
        crate::whisper::WHISPER
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let Some(w) = cx.a.whisper else {
            return;
        };
        // A bowl to fetch and carry is `Carrying`'s walk.
        if cx.a.ill_until > cx.now || cx.a.carrying.is_some() {
            return;
        }
        let Some((room, walk)) = sim.whisper_goal(cx.i) else {
            return;
        };
        out.add_walked(
            Need::Company,
            Talk,
            room,
            240,
            Some(w.peer),
            "walk to find them",
            (walk / 4) as i32,
        );
    }
}

/// A bowl taken from a communal table for someone who went without
/// (`carried.rs`): first to the table for it, then to wherever they are.
pub(super) struct Carrying;
impl Provider for Carrying {
    fn name(&self) -> &'static str {
        crate::carried::CARRY
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let Some(c) = cx.a.carrying else {
            return;
        };
        let Some((room, walk)) = sim.carry_goal(cx.i) else {
            return;
        };
        out.add_walked(
            Need::Company,
            Talk,
            room,
            260,
            Some(c.to),
            if c.took.is_some() {
                "walk over with the bowl"
            } else {
                "walk to the table for a bowl"
            },
            (walk / 4) as i32,
        );
    }
}

/// A time and place agreed in conversation (`meetup.rs`): near the hour, go
/// there, and wait there for the other.
pub(super) struct Keeping;
impl Provider for Keeping {
    fn name(&self) -> &'static str {
        crate::meetup::MEETUP
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let Some(m) = cx.a.meetup else {
            return;
        };
        if cx.a.carrying.is_some() {
            return;
        }
        let Some((room, walk)) = sim.meetup_goal(cx.i) else {
            return;
        };
        out.add_walked(
            Need::Company,
            Talk,
            room,
            if m.arrived.is_some() { 300 } else { 215 + cx.p.duty / 5 },
            Some(m.with),
            if walk == 0 { "wait for them" } else { "walk to meet them" },
            (walk / 4) as i32,
        );
    }
}

/// Someone left waiting at a meeting place (`meetup.rs`) is owed a word:
/// the one who did not come goes to find them, by day, and says so.
pub(super) struct Owning;
impl Provider for Owning {
    fn name(&self) -> &'static str {
        crate::meetup::SORRY
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if cx.bedtime || !(8..21).contains(&cx.hour) || cx.a.hunger >= 230 || cx.a.meetup.is_some() {
            return;
        }
        let Some((peer, room, walk)) = sim.apology_goal(cx.i) else {
            return;
        };
        out.add_walked(
            Need::Company,
            Talk,
            room,
            120 + cx.p.community / 2 + cx.p.duty / 4,
            Some(peer),
            "walk to say sorry",
            (walk / 4) as i32,
        );
    }
}

/// Rank the shortlist with the same relationship biases as the final decision.
pub(super) fn talk_partners(sim: &Sim, cx: &Ctx) -> Vec<(Id, i32)> {
    let (i, a, p, now) = (cx.i, cx.a, cx.p, cx.now);
    if now < a.last_chat + 115 {
        return Vec::new();
    }
    let peers = &sim.present[a.room];
    if peers.is_empty() {
        return Vec::new();
    }
    let offset = (draw(sim.s.seed, i, now + 1) as usize) % peers.len();
    let mut all: Vec<(Id, i32)> = peers
        .iter()
        .cycle()
        .skip(offset)
        .take(peers.len())
        .copied()
        .enumerate()
        // Still notice strangers in a crowd. Never lose an unfinished
        // relationship to an arbitrary seat number.
        .filter_map(|(slot, j)| {
            let known = a.bonds.get(&j).is_some_and(|b| {
                b.friends.is_some()
                    || b.owed > 0
                    || b.rift.is_some()
                    || b.amends_before_help.is_some()
                    || b.romance.is_some()
            });
            (slot < 8 || known || a.trial.is_some_and(|t| t.source == j) || sim.stacking_alone(j))
                .then_some(j)
        })
        .filter(|&j| {
            i != j && sim.available(j) && (!sim.stacking_alone(j) || sim.can_offer_stacking(i, j))
        })
        .map(|j| {
            let score = 48
                + if sim.would_confide(i, j) { 36 } else { 0 }
                + p.social / 2
                + if a.trial.is_some_and(|t| t.source == j) {
                    22
                } else {
                    0
                }
                + p.community / 5
                + if sim.can_offer_stacking(i, j) { 30 } else { 0 }
                + a.mood
                + a.bonds.get(&j).map_or(0, |b| b.trust / 2 + b.owed * 9)
                + (draw(sim.s.seed, j, now) % 40) as i32;
            (j, score)
        })
        .collect();
    // Later of equals first, as `max_by_key` always chose.
    all.reverse();
    // Shortlisting on raw scores discarded friends before the decision
    // could weigh their history. Return raw scores so biases apply once.
    all.sort_by_cached_key(|&(j, score)| {
        let plan = Plan {
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Talk,
            to: a.room,
            score,
            peer: Some(j),
            why: None,
        };
        std::cmp::Reverse(score + Bonds.nudge(sim, cx, &plan) + Standing.nudge(sim, cx, &plan))
    });
    all
}

/// Whom the option is with: a friend is worth going to, an open quarrel is not.
pub(super) struct Bonds;
impl Bias for Bonds {
    fn name(&self) -> &'static str {
        "bond"
    }
    fn nudge(&self, sim: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        let Some((j, b)) = o.peer.and_then(|j| Some((j, cx.a.bonds.get(&j)?))) else {
            return 0;
        };
        let talk = o.act == Talk;
        // A friend is sought out for a word as well as for a visit.
        let fond = if talk && b.friends.is_some() { 14 } else { 0 };
        // Returning a favor is how a quarrel gets mended; only idle talk shies
        // from it, until the one choosing is ready to make it up.
        if b.rift.is_some() && talk {
            let repair = if sim.ready(cx.i, j) {
                // Once ready, a resident who values community makes room for
                // the apology when the other person is there to hear it.
                45 + (cx.p.community - 55).max(0) * 3
            } else {
                -90
            };
            fond - 8 + repair
        } else if talk && b.amends_before_help.is_some() {
            // Give renewed company a chance when both residents are already here.
            fond + 18
        } else if b.friends.is_some() {
            fond + 6
        } else {
            (b.trust / 20).clamp(-4, 4)
        }
    }
}

/// What the resident privately makes of others: respect draws them to
/// company, and a feud keeps them from the other and from any room they are in.
pub(super) struct Standing;
impl Bias for Standing {
    fn name(&self) -> &'static str {
        "standing"
    }
    fn nudge(&self, sim: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        let mut d = 0;
        if let Some(b) = o.peer.and_then(|j| cx.a.bonds.get(&j)) {
            d += (b.respect / 8).clamp(-5, 5);
            if b.feud.is_some() {
                d -= 40;
            }
        }
        if o.to != cx.a.room
            && cx
                .a
                .bonds
                .iter()
                .any(|(k, b)| b.feud.is_some() && Some(*k) != o.peer && sim.get(*k).room == o.to)
        {
            d -= 12;
        }
        d
    }
}


#[test]
fn a_missed_favor_gets_one_more_walk_on_the_roster() {
    fn trip(sim: &Sim, i: Id, j: Id) -> Option<Plan> {
        let cx = sim.context(i);
        let mut offers = Offers { cx: &cx, provider: "company", options: vec![] };
        Company.offer(sim, &cx, &mut offers);
        offers.options.into_iter().find(|o| o.act == Personal && o.peer == Some(j))
    }
    let mut sim = Sim::new(42, VILLAGE);
    let i = 0;
    sim.s.clock.now = 1440 + 720;
    let (j, (job, _)) = (1..VILLAGE)
        .find_map(|j| Some((j, sim.walk_to_shift(i, j)?))).unwrap();
    sim.s.clock.now -= 120;
    let room = sim.get(i).room;
    let origin = sim.log(j, "social", "accepted", Some(i), String::new(),
        Payload::Exchange {
            intent: "offer help".into(),
            trust_delta: [2, 2],
            aid: Some(Aid { helper: j, recipient: i, origin: None, repayment: false,
                strain_before: 60, relief: 60 }),
        }, vec![]);
    let first = sim.s.event(origin).unwrap().clone();
    let a = sim.edit(i);
    a.hunger = 0;
    a.fatigue = 0;
    let b = a.bonds.entry(j).or_default();
    b.owed = 1;
    b.favor_event = Some(origin);
    b.last_revisitable_favor = Some(Box::new(first));
    b.revisit = Some((room, 600));
    sim.run_activity_plan(i, Plan { act: Personal, peer: Some(j), to: room, score: 100,
        chore: None, errand: None, packed: None, visit: None, why: None });
    assert!(trip(&sim, i, j).is_none());
    sim.s.clock.now += 120;
    let plan = trip(&sim, i, j).unwrap();
    assert_eq!(plan.to, job);
    assert_eq!(sim.reason(i, &plan).len(), 1);
    for who in [i, j] {
        let old = sim.get(who).room;
        sim.present[old].remove(&who);
        sim.present[job].insert(who);
        sim.edit(who).room = job;
    }
    sim.start(j, Personal, job, 60);
    sim.edit(j).mood = 100;
    sim.edit(j).strain = 80;
    sim.s.clock.now += 15;
    sim.run_activity_plan(i, plan);
    assert_eq!(sim.get(i).bonds[&j].owed, 0);
    assert_eq!(sim.get(j).strain, 20);
    let mut stories = crate::stories::Stories::default();
    for e in &sim.s.events {
        stories.observe(e);
    }
    let rows = stories.told(&sim, None, 10);
    let story = rows.iter().find(|s| s.opening == origin).unwrap();
    assert_eq!(story.cited.len(), 4);
    assert!(story.story.contains("two trips"));
    assert!(story.story.contains("I'd shake your hand"));
}
