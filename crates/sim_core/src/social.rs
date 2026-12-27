use super::*;

pub(super) const AMENDS_VISIT: &str = "seeking someone to make amends";

pub(super) fn offers_help(seed: u64, speaker: Id, now: Minute, friends: bool) -> bool {
    // The listener's acceptance roll must not choose the speaker's intention.
    draw(seed, speaker, now + 31) % if friends { 4 } else { 6 } == 0
}

impl Bond {
    pub(super) fn settle_favor(&mut self) {
        self.owed = 0;
        self.favor_event = None;
        self.revisit = None;
        self.missed_favor_at = None;
    }
}

impl Sim {
    /// The public roster gives a visitor somewhere to try, even when the
    /// person on duty has stepped out. Check their availability on arrival.
    pub(super) fn walk_to_shift(&self, i: Id, peer: Id) -> Option<(Id, Minute)> {
        let from = self.get(i).room;
        let job = self.active_resident(peer)?.job;
        let data = &self.s.data;
        if job == from
            || data.district(job) != data.district(from)
            || data.rooms[job].rule() != Entry::Public
            || !self.on_shift(peer)
        {
            return None;
        }
        let walk = self.walk_estimate(i, from, job)?;
        let (start, duration) = self.workday(peer);
        let elapsed = (self.s.clock.now % 1440 + 1440 - start % 1440) % 1440;
        (walk < duration.saturating_sub(elapsed)).then_some((job, walk))
    }

    pub(super) fn available(&self, j: Id) -> bool {
        self.can_interrupt_routine(j)
            && self.s.clock.now > self.get(j).last_chat + 105
            && self.s.clock.now >= self.get(j).start + 10
    }

    pub(super) fn can_interrupt_routine(&self, j: Id) -> bool {
        if self.active_resident(j).is_none_or(|p| p.born_at.is_some()) {
            return false;
        }
        let a = self.get(j);
        if self.family_care(j).is_some() {
            return false;
        }
        !self.washing_clothes(j)
            && !self.on_field(j)
            && exercise::active(a).is_none()
            && !self.at_cups(j)
            && !self.at_range(j)
            && !self
                .table_game()
                .is_some_and(|g| g.status.live() && g.players.contains(&Some(j)))
            && matches!(a.act, Personal | Rest | Work)
            && !(a.errand.is_some() && a.partner.is_some())
            && a.end > self.s.clock.now
    }
    pub(super) fn account_for_interrupted_chat(&mut self, i: Id, now: Minute) {
        let organic = self.s.data.people[i].machine.is_none();
        let a = self.edit(i);
        let elapsed = (now - a.start) as i32;
        if organic {
            a.hunger += crate::actions::appetite(a.start, now, a.act == Act::Sleep);
        }
        a.fatigue = Self::fatigue_after(a.fatigue, a.act, elapsed);
        if a.act == Work {
            a.strain += elapsed;
        }
        a.last_chat = now;
    }

    pub(super) fn talk(&mut self, i: Id, j: Id) {
        let now = self.s.clock.now;
        let room = self.get(i).room;
        // Someone who crossed town on a whispered thought is heard out even
        // by a listener who has only just finished another conversation.
        let visit = self.get(i).storm_call.as_ref().filter(|c| c.peer == j)
            .and_then(|_| self.storm_visit(i));
        let sought = visit.is_some()
            || (self.get(i).whisper.is_some_and(|w| w.peer == j) || self.wondering(i, j).is_some_and(|m| m.sought))
                && self.can_interrupt_routine(j);
        if !(self.available(j) || sought || self.can_return_find(i, j)) || room != self.get(j).room {
            return self.fail(i, "partner busy");
        }
        let before = self.s.stats.events;
        let was = [self.bearing(i, j), self.bearing(j, i)];
        let b = self.get(j);
        let q = &self.s.data.people[j];
        let trust = b.bonds.get(&i).map_or(0, |x| x.trust);
        let resistance = if b.act == Work { q.duty / 2 } else { 0 } + b.hunger / 12;
        let roll = (draw(self.s.seed, j, now + 2) % 100) as i32;
        // A quarrel not yet put down colors everything: the one ready to make
        // it up may be forgiven or turned away; nobody is easy company before.
        let rifts = [
            self.get(i).bonds.get(&j).and_then(|x| x.rift),
            b.bonds.get(&i).and_then(|x| x.rift),
        ];
        // A thought the observer whispered shapes what the speaker came to
        // do, never how the listener takes it.
        let nudged = self.get(i).whisper.filter(|w| w.peer == j);
        let urged = |n| nudged.is_some_and(|w| w.nudge == n);
        let amending =
            rifts[0].is_some() && (self.ready(i, j) || urged(crate::whisper::Nudge::Amends));
        let cold = rifts.iter().any(Option::is_some) && !amending;
        let accepts = if amending {
            // A willing speaker can try early, but an apology can close the
            // rift only once the listener has cooled down too.
            self.ready(j, i) && roll < 30 + q.community / 2 + q.duty / 4
        } else {
            !cold && q.social + trust + b.mood + roll > 48 + resistance
        };
        let old_trust = self.get(i).bonds.get(&j).map_or(0, |x| x.trust);
        let prior = b.cause;
        let until = b.end;
        let owes = |x, y| self.get(x).bonds.get(&y).is_some_and(|bond| bond.owed > 0);
        let returning = owes(i, j);
        let stacking = self.stacking_alone(j);
        // A peace offering costs the speaker half an hour, even when
        // they owe nothing. Only offer if it will leave the other better
        // off after both incur the usual half hour of exertion.
        // Work since the last decision is booked on interruption below.
        let strain = b.strain + if b.act == Work { (now - b.start) as i32 } else { 0 };
        let peace_offering = amending
            && !stacking
            && strain >= 60
            && self.get(i).fatigue < 900
            && self.get(i).hunger < 300
            && (returning || self.get(i).strain < strain);
        let cleanup = visit.filter(|_| !amending && !cold);
        let birthday = if cleanup.is_none() && !amending && !cold && !stacking && !returning
            && nudged.is_none_or(|w| w.nudge == crate::whisper::Nudge::Visit)
        {
            self.belated_index(i, j)
        } else {
            None
        };
        let helping = if birthday.is_some() {
            false
        } else if peace_offering || cleanup.is_some() {
            true
        } else if stacking {
            self.can_offer_stacking(i, j)
        } else {
            !amending
                && !cold
                && (returning
                    || urged(crate::whisper::Nudge::Help)
                    || offers_help(self.s.seed, i, now, self.friends(i, j)))
        };
        // A strained initiator may ask; approaching a visible stack is an offer.
        let requesting = helping && cleanup.is_none()
            && !amending
            && !stacking
            && !returning
            && !urged(crate::whisper::Nudge::Help)
            && self.get(i).strain >= 120;
        let (helper, recipient) = if requesting { (j, i) } else { (i, j) };
        let repaying = helping && owes(helper, recipient);
        // After cooling off, the one who snapped may bring it up unprompted.
        // Keep concrete offers, quarrels and the observer's visit intact.
        let regret = self.get(i).bonds.get(&j).and_then(|bond| {
            let age = now.checked_sub(bond.sharp_at?)?;
            let p = &self.s.data.people[i];
            let willing = ((draw(self.s.seed, i, now + 73) % 100) as i32)
                < (p.duty + p.community) / 2;
            (!helping && !cold && !amending && nudged.is_none() && birthday.is_none()
                && (60..=crate::affairs::SHARP_WINDOW).contains(&age)
                && (willing || trust < -8))
                .then_some(bond.sharp_remark.as_deref()?).cloned()
        });
        let origin = regret.as_ref().map(|(id, _)| *id).filter(|id| *id != prior);
        let intent = if birthday.is_some() {
            "belated birthday"
        } else if amending {
            "make amends"
        } else if cold {
            "keep away"
        } else if helping {
            if !requesting {
                "offer help"
            } else {
                "request help"
            }
        } else if regret.is_some() || trust < -8 {
            "apologize"
        } else if nudged.is_some() {
            // Nobody crosses town on a kind thought to grumble.
            ["greet", "chat", "question", "appreciate"][(roll % 4) as usize]
        } else {
            [
                "greet",
                if roll < 50 { "chat" } else { "greet" },
                "question",
                "complain",
                "appreciate",
                "disagree",
            ][(roll % 6) as usize]
        };
        // A store hand stacking a consignment alone can be offered a hand
        // with it, and only that: a chat would leave the bags on the floor.
        if stacking && !helping {
            return self.fail(i, "partner busy stacking freight");
        }
        if visit.is_some() {
            self.edit(i).storm_call = None;
        }
        self.edit(i).last_chat = now;
        self.pass_bulletin(i, j);
        let stack_detail = stacking.then(|| {
            let stack = self.store_stack().unwrap();
            format!(
                "{} offered to split the remaining lifts with {} at {} (ferry consignment #{}).",
                self.name(i),
                self.name(j),
                self.s.data.rooms[room].name,
                stack.order
            )
        });
        if accepts && !amending {
            self.suggest_wash(j, i, room);
        }
        if !accepts {
            self.s.stats.declined += 1;
            if helping {
                self.s.stats.help_declined += 1;
            }
            let refusal = self.log(
                i,
                "social",
                "declined",
                Some(j),
                stack_detail.map_or_else(
                    || intent.into(),
                    |offer| format!("{offer} {} chose to finish alone.", self.name(j)),
                ),
                Payload::Failure,
                std::iter::once(prior)
                    .chain(cleanup.map(|c| c.aftermath))
                    .chain(origin)
                    .chain(rifts.into_iter().flatten().map(|rift| rift.event).take(1))
                    .collect(),
            );
            self.voice(
                refusal,
                i,
                j,
                &crate::dialogue::Talked {
                    intent,
                    accepted: false,
                    cleanup: cleanup.map(|c| c.spell.kind),
                    regret: regret.as_ref().map(|(_, words)| words.as_str()),
                    before,
                    was,
                    feelings: [-3, 0],
                    cold,
                    aid: helping.then_some((helper, recipient, repaying)),
                    stacking,
                    nudged: nudged.map(|w| w.nudge),
                },
            );
            if let Some(call) = cleanup {
                self.record_storm_visit(i, call, refusal);
            }
            self.edit(i).emotion = -3;
            self.snub(i, j);
            if amending {
                // The rift still dates to the quarrel. The chat cooldown
                // already keeps the speaker from immediately trying again.
                let b = self.edit(i).bonds.get_mut(&j).unwrap();
                b.trust = (b.trust - 1).max(-40);
            }
            self.start(i, Wait, room, 5);
            return;
        }
        self.peer_sale(i, j);
        assert!(self.s.clock.queue.remove(&(until, j)));
        self.s.stats.interrupted += 1;
        self.s.stats.social += 1;
        if !helping && !amending && nudged.is_none() && birthday.is_none() && regret.is_none()
            && (self.stay_friends(i, j) || self.hear_confidence(i, j))
        {
            return;
        }
        self.confide(i, j);
        if helping {
            self.s.stats.help_outcomes += 1;
        }
        if matches!(intent, "chat" | "greet" | "question" | "appreciate") {
            self.share_wildlife_tip(i, j);
            self.share_wildlife_tip(j, i);
        }
        let reactions = [(i, j, old_trust), (j, i, trust)].map(|(x, y, old)| {
            let p = &self.s.data.people[x];
            let other = &self.s.data.people[y];
            let compatible = p.likes == other.likes;
            let conflict = p.dislikes == other.likes;
            let mut feeling = (draw(self.s.seed, x, now + 3) % 13) as i32 - 7
                + p.community / 25
                + self.get(x).mood / 4
                + if helping {
                    3
                } else if conflict || matches!(intent, "complain" | "disagree") {
                    -4
                } else if compatible || matches!(intent, "apologize" | "make amends") {
                    3
                } else {
                    0
                };
            // Hearing an apology out takes the sting out of the remark.
            // Both sides give the other credit for making the effort.
            if regret.is_some() || birthday.is_some() {
                feeling = feeling.max(1);
            }
            let mut new = (old + feeling.signum() * 2 - old / 18).clamp(-40, 40);
            // A hand that took real strain off is not held against the one
            // who lent it, whatever the mood of the one helped.
            if helping && !stacking && x == recipient && self.get(x).strain > 0 {
                new = new.max(old);
            }
            (x, y, feeling, old, new)
        });
        self.account_for_interrupted_chat(j, now);
        // Splitting the load relieves accumulated strain. Both still spend
        // the full half hour on Assist and incur its normal exertion.
        let aid = helping.then(|| {
            let strain_before = self.get(recipient).strain;
            let relief = if stacking {
                0
            } else {
                strain_before.clamp(0, 60)
            };
            let origin = if repaying {
                self.get(helper).bonds[&recipient].favor_event
            } else {
                None
            };
            Aid {
                helper,
                recipient,
                repayment: repaying,
                origin,
                strain_before,
                relief,
            }
        });
        let amends = aid.as_ref().and_then(|_| {
            self.get(i)
                .bonds
                .get(&j)
                .and_then(|bond| bond.amends_before_help)
        });
        let mut parents = vec![prior];
        parents.extend(origin);
        if peace_offering && let Some(rift) = rifts[0] && rift.event != prior {
            parents.push(rift.event);
        }
        if let Some(c) = cleanup {
            parents.push(c.aftermath);
        }
        if let Some(w) = nudged {
            parents.push(w.event);
            self.s.whispers.talked += 1;
        }
        if let Some(amends) = amends.filter(|id| *id != prior) {
            parents.push(amends);
        }
        if let Some(help) = &aid {
            self.edit(recipient).strain -= help.relief;
            if let Some(id) = help.origin
                && id != prior
            {
                parents.push(id);
            }
        }
        // An ordinary favor is not work on the resident's authored job.
        // Concrete help (e.g. a workshop repair) comes from its own event.
        let detail = if birthday.is_some() {
            "celebrate a belated birthday".to_owned()
        } else if let Some(offer) = stack_detail {
            format!("{offer} {} accepted.", self.name(j))
        } else if regret.is_some() {
            "apologize about a cutting remark".to_owned()
        } else if helping {
            intent.to_owned()
        } else {
            format!("{intent} about {}", self.s.data.people[recipient].task)
        };
        let event = self.log(
            i,
            "social",
            "accepted",
            Some(j),
            detail,
            Payload::Exchange {
                intent: intent.into(),
                aid,
                trust_delta: reactions.map(|(_, _, _, old, new)| new - old),
            },
            parents,
        );
        self.edit(j).cause = event;
        // An accepted offer to the stacking hand is the stack itself: the
        // helper takes the other end of the same bags for what is left of it.
        let shared = if stacking {
            self.join_store_stack(i, j, until.saturating_sub(now), event)
        } else {
            None
        };
        let revisit = (self.s.data.rooms[room].rule() == Entry::Public
            && !self.s.data.rooms[room].private)
            .then_some((room, now));
        let revisitable_favor = revisit
            .filter(|_| helping && !amending && !repaying)
            .and_then(|_| self.s.event(event).cloned())
            .map(Box::new);
        for (x, y, feeling, old, new) in reactions {
            let a = self.edit(x);
            let bond = a.bonds.entry(y).or_default();
            bond.trust = new;
            if regret.is_some() && x == i {
                bond.sharp_at = None;
                bond.sharp_remark = None;
            }
            bond.familiar += 1;
            if amends.is_some() {
                bond.amends_before_help = None;
            }
            // One outstanding favor per direction. A return never creates a new debt.
            if repaying && x == helper {
                bond.settle_favor();
            } else if helping && !amending && !repaying && x == recipient && bond.owed == 0 {
                bond.favor_event = Some(event);
                bond.revisit = revisit;
                if revisitable_favor.is_some() {
                    bond.last_revisitable_favor = revisitable_favor.clone();
                }
                bond.owed = 1;
                bond.owed_at = now;
            }
            if old != new {
                bond.cause = event;
                self.s.stats.changes += 1
            }
            let memory = if birthday.is_some() {
                format!("{} and I had our own little birthday celebration", self.name(y))
            } else if let Some((_, words)) = &regret {
                if x == i {
                    format!("I apologized to {} for saying “{words}”", self.name(y))
                } else {
                    format!("{} took back those words. “{words}”", self.name(y))
                }
            } else if helping {
                let action = if repaying {
                    "returned a favor to"
                } else {
                    "helped"
                };
                format!("{} {action} {}", self.name(helper), self.name(recipient))
            } else {
                format!(
                    "{} and I spoke at {}. {}",
                    self.name(y),
                    self.s.data.rooms[room].name,
                    if new > old {
                        "I trust them more now."
                    } else if new < old {
                        "I’m less sure of them now."
                    } else {
                        "I feel much the same about them."
                    }
                )
            };
            self.edit(x).emotion = feeling;
            self.remember(x, event, memory);
            self.start(
                x,
                if helping { Assist } else { Talk },
                room,
                shared.unwrap_or(if helping { 30 } else { 16 }),
            );
            self.edit(x).partner = Some(y);
            self.edit(x).started_talk = !helping && x == i;
        }
        if helping && !amending && !stacking && self.hand_over(helper, recipient).is_some() {
            self.s.stats.help_items += 1;
        }
        self.share_service(i, j, room, event);
        self.share_harbor_account(i, j, event);
        self.lost_found_talk(i, j, event);
        if !helping && matches!(intent, "question" | "appreciate") && reactions[0].2 > 0 {
            self.consider_pastime(i, j, event);
        }
        self.affairs(
            i,
            j,
            event,
            intent,
            helping.then_some((helper, recipient, repaying)),
            [reactions[0].2, reactions[1].2],
            rifts,
        );
        if let Some(index) = birthday {
            return self.belated_birthday(index, event);
        }
        self.voice(
            event,
            i,
            j,
            &crate::dialogue::Talked {
                intent,
                accepted: true,
                cleanup: cleanup.map(|c| c.spell.kind),
                regret: regret.as_ref().map(|(_, words)| words.as_str()),
                before,
                was,
                feelings: [reactions[0].2, reactions[1].2],
                cold,
                aid: helping.then_some((helper, recipient, repaying)),
                stacking,
                nudged: nudged.map(|w| w.nudge),
            },
        );
        if let Some(call) = cleanup {
            self.record_storm_visit(i, call, event);
        }
        // Let a good half hour turn into a reason to meet off duty. The
        // person who got the break asks, even when they initiated the work.
        if helping && !stacking && !amending && reactions.iter().all(|r| r.2 > 0) {
            self.invite_after_help(recipient, helper, event);
        }
        // A whisper to look in on someone can end in a plan to meet again.
        if !helping && nudged.is_none_or(|w| w.nudge == crate::whisper::Nudge::Visit) {
            self.talk_of_meeting(
                i,
                j,
                event,
                intent,
                [reactions[0].2, reactions[1].2],
                nudged.map(|w| w.serial),
            );
        }
    }
}
