//! Invitations and evenings together use the same room and paired activity as conversation.

use super::*;

pub(super) const PROVIDER: &str = "time together";
const DAY: Minute = 1440;
const EVENING_MINUTES: Minute = 45;
/// The longest walk a resident takes to meet someone for a first evening.
/// Further than this and the evening would be spent on the road.
const FIRST_EVENING_WALK: Minute = 40;

impl Sim {
    pub(super) fn free_for_romance(&self, i: Id) -> bool {
        let now = self.s.clock.now;
        let hour = now % DAY / 60;
        let a = self.get(i);
        let Some(p) = self.active_resident(i) else {
            return false;
        };
        p.age >= 18
            && p.born_at.is_none()
            && p.machine.is_none()
            && (17..21).contains(&hour)
            && !self.on_shift(i)
            && a.hunger < 185
            && a.fatigue < 720
            && a.ill_until <= now
    }

    fn interested(&self, i: Id, j: Id) -> bool {
        // A stable, directional preference leaves room for a one-sided interest.
        draw(self.s.seed ^ 0x524f_4d41_4e43_4501, i, j as u64) % 100 < 65
    }

    pub(super) fn close_family(&self, i: Id, j: Id) -> bool {
        let (left, right) = (&self.s.data.people[i], &self.s.data.people[j]);
        // Some households include siblings whose parents aren't on the island.
        if left.home == right.home && left.name.rsplit(' ').next() == right.name.rsplit(' ').next() {
            return true;
        }
        let (a, b) = (&left.family, &right.family);
        a.parents.contains(&j)
            || b.parents.contains(&i)
            || a.caregivers.contains(&j)
            || b.caregivers.contains(&i)
            || a.parents.iter().any(|p| b.parents.contains(p))
    }

    fn has_partner(&self, i: Id) -> bool {
        self.get(i)
            .bonds
            .iter()
            .any(|(&j, b)| b.romance.is_some_and(|r| r.mutual) && self.active_resident(j).is_some())
    }

    pub(super) fn romance_opportunity(&self, i: Id, j: Id) -> Option<(Id, Minute, bool)> {
        let now = self.s.clock.now;
        if i == j || self.close_family(i, j) || !self.free_for_romance(i) || !self.free_for_romance(j) || !self.available(j) {
            return None;
        }
        let (a, b) = (self.get(i), self.get(j));
        if now < a.last_chat + 115 || !matches!(b.act, Personal | Rest) {
            return None;
        }
        let (left, right) = (a.bonds.get(&j)?, b.bonds.get(&i)?);
        if [left, right].iter().any(|bond| {
            bond.friends.is_none()
                || bond.familiar < 8
                || bond.rift.is_some()
                || bond.feud.is_some()
        }) {
            return None;
        }
        let mutual = match (left.romance, right.romance) {
            (Some(l), Some(r)) if l.mutual && r.mutual => {
                if l.evening.is_none() && self.date_outstanding(i, j) {
                    return None;
                }
                if now / DAY <= l.evening.unwrap_or(l.invited) / DAY {
                    return None;
                }
                true
            }
            (None, None)
                if self.interested(i, j) && !self.has_partner(i) =>
            {
                false
            }
            _ => return None,
        };

        let room = b.room;
        let data = &self.s.data;
        let place = &data.rooms[room];
        let shared_home = room == data.people[i].home && room == data.people[j].home;
        // A household can gather in its own common room. An invitation never
        // grants access to another person's home or moves them out of a bedroom.
        if (place.outdoor && (mutual || self.weather().precip)) || (!shared_home && (place.private || place.rule() != Entry::Public)) {
            return None;
        }
        let walk = if a.room == room {
            0
        } else {
            if !mutual {
                return None;
            }
            // A household walks to its own common room. Otherwise only the
            // first evening after a shared confession is worth crossing town
            // for; later evenings happen where the two already are.
            let first = left.romance.is_some_and(|r| r.evening.is_none());
            if shared_home && data.household_room(a.room) != room || !shared_home && !first {
                return None;
            }
            let walk = self.walk_estimate(i, a.room, room)?;
            if now + walk >= b.end || !shared_home && walk > FIRST_EVENING_WALK {
                return None;
            }
            walk
        };
        Some((room, walk, mutual))
    }

    pub(super) fn start_romance(&mut self, i: Id, j: Id) {
        let Some((room, 0, mutual)) = self.romance_opportunity(i, j) else {
            return self.fail(i, "no longer a good time to talk");
        };
        let now = self.s.clock.now;
        let (name, peer) = (self.name(i), self.name(j));
        let prior = self.get(j).cause;
        let previous_evening = self.get(i).bonds[&j]
            .romance
            .and_then(|romance| romance.evening);
        // On a first evening together, a keepsake from an earlier outing
        // changes hands as a token. Either of them may be the one holding it.
        let token = (mutual && previous_evening.is_none())
            .then(|| {
                [(i, j), (j, i)].into_iter().find_map(|(giver, receiver)| {
                    self.keepsake_to_give(giver, receiver)
                        .map(|item| (giver, receiver, item))
                })
            })
            .flatten();
        let (kind, detail, romance, duration, parent) = if mutual {
            let mut romance = self.get(i).bonds[&j].romance.unwrap();
            romance.evening = Some(now);
            let place = &self.s.data.rooms[room].name;
            let (kind, detail) = match (previous_evening, token) {
                (Some(_), _) => (
                    "evening together",
                    format!("{name} and {peer} chose to spend part of the evening together."),
                ),
                (None, Some((giver, receiver, item))) => (
                    "first evening",
                    format!(
                        "{name} met {peer} at {place} for their first evening together. {} gave {} {} from an earlier outing.",
                        self.name(giver),
                        self.name(receiver),
                        crate::errands::with_article(&self.s.data.items[item].name)
                    ),
                ),
                (None, None) => (
                    "first evening",
                    format!("{name} met {peer} at {place} for their first evening together."),
                ),
            };
            (kind, detail, romance, EVENING_MINUTES, prior)
        } else {
            let invite = self.log(
                i,
                "romance",
                "invited",
                Some(j),
                format!("{name} asked {peer} if they would like to be more than friends."),
                Payload::Romance,
                vec![prior],
            );
            let accepts = self.interested(j, i) && !self.has_partner(j);
            let romance = Romance {
                asked_by: Some(i),
                unfinished: (!accepts).then_some(invite),
                invited: now,
                mutual: accepts,
                evening: None,
            };
            let (kind, detail) = if accepts {
                (
                    "mutual interest",
                    format!("{peer} told {name} they felt the same way."),
                )
            } else {
                (
                    "declined",
                    format!("{peer} told {name} they would rather stay friends."),
                )
            };
            // A refusal remains a short conversation and leaves trust alone.
            (kind, detail, romance, 16, invite)
        };
        let event = self.log(
            i,
            "romance",
            kind,
            Some(j),
            detail.clone(),
            Payload::Romance,
            vec![parent],
        );
        self.record_romance(i, j, romance, event, &detail);
        if kind == "declined" {
            self.edit(i).confidence = Some(Confidence { event, other: j, at: now, date: None });
        } else if kind == "first evening" {
            self.date_to_tell(i, j, room, event);
        }
        let gift = token.map(|(giver, _, item)| {
            (giver, crate::errands::with_article(&self.s.data.items[item].name))
        });
        self.voice_romance(event, i, j, kind, gift);
        if kind == "mutual interest" {
            self.plan_date(i, j, event);
        }
        if let Some((giver, receiver, _)) = token {
            // The gift links back to this evening and to the outing it came from.
            self.give_keepsake(giver, receiver, event);
        }
        if mutual && self.plan_family_at_home(i, j, room, event, previous_evening) {
            return;
        }
        self.start_romance_chat(i, j, room, event, duration);
    }

    fn record_romance(&mut self, i: Id, j: Id, romance: Romance, event: u64, detail: &str) {
        for (resident, peer) in [(i, j), (j, i)] {
            self.edit(resident).bonds.get_mut(&peer).unwrap().romance = Some(romance);
            self.remember(resident, event, detail.to_owned());
        }
    }

    fn start_romance_chat(&mut self, i: Id, j: Id, room: Id, event: u64, duration: Minute) {
        let now = self.s.clock.now;
        self.account_for_interrupted_chat(j, now);
        self.s.stats.interrupted += 1;
        self.s.stats.social += 1;
        for (resident, peer) in [(i, j), (j, i)] {
            self.start(resident, Talk, room, duration);
            let a = self.edit(resident);
            a.last_chat = now;
            a.partner = Some(peer);
            a.started_talk = resident == i;
            a.cause = event;
        }
    }
}

/// A resident carries the news until there's a friend to tell. Only the
/// person who asked shares a refusal. Either can tell a happy story first.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Confidence {
    event: u64,
    other: Id,
    at: Minute,
    date: Option<Id>,
}

impl Sim {
    pub(super) fn date_to_tell(&mut self, i: Id, j: Id, room: Id, event: u64) {
        let at = self.s.clock.now;
        for (x, other) in [(i, j), (j, i)] {
            self.edit(x).confidence = Some(Confidence { event, other, at, date: Some(room) });
        }
    }

    pub(super) fn would_confide(&self, i: Id, j: Id) -> bool {
        let Some(news) = self.get(i).confidence else { return false };
        let now = self.s.clock.now;
        let listener = &self.s.data.people[j];
        now >= news.at + 60 && now < news.at + 3 * DAY
            && j != news.other && listener.age >= 18 && listener.machine.is_none()
            && self.get(news.other).room != self.get(i).room
            && [(i, j), (j, i)].into_iter().all(|(x, y)| {
                self.get(x).bonds.get(&y).is_some_and(|b| {
                    b.friends.is_some() && b.trust > 0 && b.feud.is_none() && b.rift.is_none()
                })
            })
    }

    // Only an ordinary, mutually accepted conversation can settle this.
    // The refusal itself stands, even when the friendship grows stronger.
    pub(super) fn stay_friends(&mut self, i: Id, j: Id) -> bool {
        use crate::dialogue::Line;
        let Some(r) = self.get(i).bonds.get(&j).and_then(|b| b.romance) else { return false };
        let (Some(root), Some(asker)) = (r.unfinished, r.asked_by) else { return false };
        let now = self.s.clock.now;
        if r.mutual || now < r.invited + 8 * 60 || now >= r.invited + 7 * DAY
            || [(i, j), (j, i)].into_iter().any(|(x, y)| {
                self.let_down(x, y).is_some() || !self.get(x).bonds.get(&y).is_some_and(|b| {
                    b.friends.is_some() && b.trust > 0 && b.feud.is_none() && b.rift.is_none()
                        && b.romance.is_some_and(|other| other.unfinished == Some(root))
                })
            })
        {
            return false;
        }
        let other = if asker == i { j } else { i };
        let quiet = self.get(asker).mood < 0 || self.get(asker).fatigue >= 600;
        let (a, b) = (self.name(asker), self.name(other));
        let topic = &self.s.data.people[other].likes;
        let opening = format!("Tell me something about {topic}.");
        let (detail, words) = if quiet && self.get(asker).fatigue >= 600 {
            (format!("{a} wanted to hear {b} talk about {topic} again."),
             [opening.as_str(),
              "How long have you got?",
              "Till I fall asleep. I like listening to you.",
              "All right. Get comfortable."])
        } else if quiet {
            (format!("{a} asked {b} for a little quiet company."),
             ["Can I stay here with you a bit?",
              "Of course. Do you want to talk about it?",
              "No. I miss when we could just be quiet together.",
              "I can do quiet."])
        } else if i == asker && self.s.data.people[asker].social < 50 {
            (format!("{a} found a way back to talking about {topic} with {b}."),
             [opening.as_str(),
              "You usually stop me when I get going.",
              "Yes, well. I tried thinking of something clever to say instead.",
              "Oh, thank goodness. I can talk about that for hours."])
        } else if i == asker {
            (format!("{a} broke the ice with {b}."),
             ["I thought of something funny and went looking for you.",
              "Go on, then.",
              "Then I remembered asking you out and forgot the funny bit.",
              "Well, you got a laugh out of me anyway."])
        } else if now < r.invited + 2 * DAY {
            (format!("{b} checked in on {a} after turning down the date."),
             ["I meant it when I said I wanted to stay friends.",
              "I know. I'm just a bit embarrassed.",
              "Would it help if I did something embarrassing too?",
              "Depends. How loud can you sing?"])
        } else {
            (format!("{b} made sure {a} knew they were still friends."),
             ["Are we going to do that polite little nod forever?",
              "That was my plan. I had a wave ready for next week.",
              "I miss you, you idiot.",
              "I miss you too. The nod was killing me."])
        };
        let first = if quiet { asker } else { i };
        let second = if first == i { j } else { i };
        let event = self.log(first, "romance", "still friends", Some(second), detail.clone(),
            Payload::Romance, vec![root]);
        let lines = [first, second, first, second].into_iter().zip(words)
            .map(|(who, text)| Line { who, text: text.into() }).collect::<Vec<_>>();
        self.add_said(event, &lines);
        // No need to ask a third friend whether things will be awkward now.
        if self.get(asker).confidence.is_some_and(|c| c.other == other && c.at == r.invited) {
            self.edit(asker).confidence = None;
        }
        self.account_for_interrupted_chat(j, now);
        for (x, y) in [(i, j), (j, i)] {
            self.edit(x).bonds.get_mut(&y).unwrap().romance.as_mut().unwrap().unfinished = None;
        }
        let (duration, warmth) = if quiet { (30, 3) } else { (18, 9) };
        self.friend_talk(first, second, event, detail, duration, [warmth; 2]);
        true
    }

    // Both have agreed to talk and the interrupted action is off the queue.
    pub(super) fn hear_confidence(&mut self, i: Id, j: Id) -> bool {
        use crate::dialogue::Line;
        let Some((who, friend)) = [(i, j), (j, i)].into_iter()
            .find(|&(x, y)| self.would_confide(x, y)) else { return false };
        if self.let_down(i, j).is_some() || self.let_down(j, i).is_some() {
            return false;
        }
        let news = self.edit(who).confidence.take().unwrap();
        let other = news.other;
        if self.get(other).confidence.is_some_and(|c| c.event == news.event) {
            self.edit(other).confidence = None;
        }
        let now = self.s.clock.now;
        self.account_for_interrupted_chat(j, now);
        let (a, b, c) = (self.name(who), self.name(friend), self.name(other));
        let name = c.split_whitespace().next().unwrap_or(&c);
        let knows = self.friends(friend, other);
        let turned_down_friend = self.get(who).bonds[&friend].romance
            .is_some_and(|r| !r.mutual && r.asked_by == Some(friend));
        let (detail, words) = if let Some(room) = news.date {
            let place = self.s.data.rooms[room].spoken();
            let words = if turned_down_friend {
                [format!("I went out with {name}. I wanted you to hear it from me."),
                 "Thanks. Could we leave it there for today?".into(),
                 "Of course. I wasn't sure whether to say anything.".into(),
                 "I'm glad you did. I just need a little time.".into()]
            } else if knows {
                [format!("You know that look {name} gets?"), "Which one?".into(),
                 format!("Like there's a joke only we know. We had our first date at {place}."),
                 "Oh, I've seen that look. On both of you.".into()]
            } else {
                [format!("I went on a date with {name}. We met at {place}."),
                 "And? How was it?".into(), "I'm trying to work out how soon I can ask for another one.".into(),
                 "You've been smiling since you said the name. I'd ask today.".into()]
            };
            (format!("{a} told {b} about a first date with {c}."), words)
        } else {
            let words = if turned_down_friend {
                [format!("{name} said no. I suppose I know how you felt now."),
                 "When you told me we could still be friends?".into(),
                 "Yes. Did you believe me?".into(),
                 "I do now.".into()]
            } else if knows {
                [format!("I asked {name} out. Please don't take sides."),
                 "I take it that was a no.".into(), "Yes. Can we still all sit together?".into(),
                 "Of course. I'll sit in the middle if you like.".into()]
            } else {
                [format!("{name} wants to stay friends. Which is fine."),
                 "Is it?".into(), "I meant the friends bit. I lied about the fine bit.".into(),
                 "You don't have to be fine with me.".into()]
            };
            (format!("{a} confided in {b} after {c} turned them down."), words)
        };
        let event = self.log(who, "romance", "confided", Some(friend), detail.clone(),
            Payload::Romance, vec![news.event]);
        let mut lines = [who, friend, who, friend].into_iter().zip(words)
            .map(|(who, text)| Line { who, text }).collect();
        if news.date.is_none() {
            self.offer_company(friend, who, event, &mut lines);
        }
        self.add_said(event, &lines);
        let warmth = if news.date.is_some() { 10 } else { 3 };
        let response = if turned_down_friend { -2 } else { warmth };
        self.friend_talk(who, friend, event, detail, 20, [warmth, response]);
        true
    }

    fn friend_talk(&mut self, who: Id, friend: Id, event: u64, detail: String,
                   duration: Minute, emotions: [i32; 2]) {
        let room = self.get(who).room;
        let now = self.s.clock.now;
        for ((x, y), emotion) in [(who, friend), (friend, who)].into_iter().zip(emotions) {
            self.start(x, Talk, room, duration);
            let a = self.edit(x);
            a.last_chat = now;
            a.partner = Some(y);
            a.started_talk = x == who;
            a.cause = event;
            a.emotion = emotion;
            let bond = a.bonds.get_mut(&y).unwrap();
            bond.trust = (bond.trust + 3).min(40);
            bond.familiar += 1;
            bond.cause = event;
            self.s.stats.changes += 1;
            self.remember(x, event, detail.clone());
        }
    }
}

#[test]
fn a_refusal_stands_even_when_the_friendship_recovers() {
    let mut sim = Sim::new(4, VILLAGE);
    let (i, j) = (0, 3);
    let room = sim.get(i).room;
    sim.edit(j).room = room;
    let invited = sim.s.clock.now;
    let root = sim.log(i, "romance", "invited", Some(j), String::new(), Payload::Romance, vec![]);
    for (x, y) in [(i, j), (j, i)] {
        let bond = sim.edit(x).bonds.entry(y).or_default();
        bond.friends = Some(root);
        bond.trust = 12;
        bond.romance = Some(Romance {
            invited, asked_by: Some(i), unfinished: Some(root), mutual: false, evening: None,
        });
    }
    assert!(!sim.stay_friends(i, j));
    sim.s.clock.now += DAY;
    sim.edit(i).mood = -5;
    sim.edit(j).bonds.get_mut(&i).unwrap().trust = 0;
    assert!(!sim.stay_friends(j, i));
    sim.edit(j).bonds.get_mut(&i).unwrap().trust = 12;
    assert!(sim.stay_friends(j, i));
    let event = sim.s.events.back().unwrap();
    assert_eq!(event.kind, "still friends");
    assert_eq!(event.parents, [root]);
    assert_eq!(event.said[0].who, i);
    assert_eq!(event.said.len(), 4);
    for (x, y) in [(i, j), (j, i)] {
        let bond = &sim.get(x).bonds[&y];
        assert_eq!(bond.trust, 15);
        assert!(!bond.romance.unwrap().mutual);
        assert_eq!(sim.get(x).partner, Some(y));
    }
    assert!(!sim.stay_friends(i, j));
}

/// Run four weeks with the Chronicle listening, including a save between
/// the refusals and the outing. This is a longer seeded playthrough.
#[test]
#[ignore]
fn a_friend_follows_through_after_a_refusal() {
    let mut sim = Sim::new(42, ISLAND);
    let mut stories = crate::stories::Stories::default();
    let mut last = 0;
    let mut outings = Vec::new();
    for hour in 1..=24 * 28 {
        sim.advance(hour * 60);
        for e in sim.s.events.iter().filter(|e| e.id > last) {
            stories.observe(e);
            if matches!(e.kind.as_str(), "confided" | "still friends") {
                assert_ne!(e.actor, e.peer.unwrap());
                assert!(e.said.len() >= 4);
                println!("{} {} {:?}", e.time, e.detail, e.said);
            }
        }
        last = sim.s.stats.events;
        if hour == 24 * 11 {
            let (state, agents) = sim.snapshot();
            sim = Sim::restore(state, agents).unwrap();
        }
        for m in sim.meetups().iter().filter(|m| m.comfort.is_some()) {
            if matches!(m.end, Some((_, crate::meetup::End::Kept))) && !outings.contains(&m.event) {
                outings.push(m.event);
            }
        }
    }
    let mut found = false;
    for story in stories.told(&sim, None, 1000) {
        if story.category == "Courting" {
            println!("{}", story.line());
            if outings.contains(&story.last) {
                assert!(story.people.len() >= 3);
                assert!(story.headline.contains("made time"));
                found = true;
            }
        }
    }
    assert!(found);
    assert!(sim.audit().is_empty());
}
