//! A neighbour asked round for supper, and the neighbour who comes back.
//!
//! An adult with a warm temper and food in their own larder may, on a
//! free afternoon, ask a neighbour they know who lives alone or has no close
//! friend to share supper: face to face if they are in the same room, or by
//! walking to the neighbour's door, where nobody may answer. If the neighbour says yes
//! the host fetches portions from their own larder and the two eat together at the
//! settlement's main dining room. Homes stay private: an
//! invitation never lets anyone into another household's rooms.
//!
//! Supper leaves the guest owing the host a kindness. Some days later the guest
//! may choose, on a free evening, to walk to the host's door and look in, or
//! return the favour when they next meet through the ordinary `talk`
//! exchange. Either one names the supper as its cause.
//!
//! What must stay true:
//! - Nothing picks a host or a guest. Adulthood, temper, the larder, the hour,
//!   who the host knows and whether they live alone decide who may ask whom, and
//!   the guest can say no. Someone the host never fed has nothing to come back for.
//! - Every plate is a real portion from the host's larder, carried to the
//!   table. The host leaves a portion for each housemate.
//! - Households rest: one call a day, two days between suppers, and a neighbour
//!   is not asked again for four days. A guest with a supper still open is
//!   not asked by anyone else, so one warm resident is never everyone's only
//!   company.
//! - Records stay in the save, so the supper and the visit back can be told
//!   after the event log has moved on.
use super::*;

/// The walk to a neighbour's door to ask them round.
pub const INVITE: &str = "ask a neighbour round for supper";
/// The walk home to take the portions out of the larder.
pub const FETCH: &str = "fetch supper for a guest";
/// The walk to the dining room to share the supper.
pub const SUPPER: &str = "share supper with a neighbour";
/// The guest's later walk to the host's door.
pub const CHECK_IN: &str = "look in on someone who fed them";

/// Social and community together that make someone a natural host.
const WARMTH: i32 = 120;
/// One call a day per household.
const CALL_GAP: Minute = 1440;
/// Days between one supper and the household's next invitation.
const REST_GAP: Minute = 2 * 1440;
/// A neighbour asked once is not asked again for this long.
const ASK_GAP: Minute = 4 * 1440;
/// How long after the invitation supper can still happen.
const SUPPER_WINDOW: Minute = 180;
/// The guest waits at least a day before looking in.
const CHECK_AFTER: Minute = 1440;
/// After this long a supper nobody came back for is let go.
const CHECK_UNTIL: Minute = 6 * 1440;
/// Tries at the host's door before the guest stops trying.
const CHECK_TRIES: u8 = 2;
/// Supper records the island keeps.
const KEPT: usize = 48;
/// What a shared supper adds to trust, both ways.
const TRUST: i32 = 3;

/// How one invitation stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WelcomeStage {
    /// Nobody answered the door.
    NoAnswer,
    /// The neighbour thanked the host and stayed in.
    Declined,
    /// Accepted; supper is still to come at the venue.
    Asked,
    /// They ate together; the event that says so.
    Served { event: u64, at: Minute },
    /// The window closed before both sat down.
    Missed { event: u64 },
    /// The guest came back to the host's door later.
    CheckedIn { supper: u64, event: u64 },
    /// The guest never came back to the host's door. The supper still stands.
    Lapsed { supper: u64 },
}

/// One invitation a neighbour made, and what came of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
    pub host: Id,
    pub guest: Id,
    /// The public room near the host's home where supper is shared.
    pub venue: Id,
    /// When the host knocked, and the event that says what happened at the door.
    pub at: Minute,
    pub invite: u64,
    pub stage: WelcomeStage,
    /// Portions the host is carrying for this supper.
    #[serde(default)]
    pub fetched: u8,
    /// Walks back to the host's door that found nobody.
    #[serde(default)]
    pub tries: u8,
    #[serde(default)]
    pub tried_at: Minute,
    /// What happened at supper and at the door afterwards, as the island
    /// told it then, so Preview can still say it after the event log has
    /// moved on. Empty until it happens.
    #[serde(default)]
    pub supper_note: String,
    #[serde(default)]
    pub visit_note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kitchens {
    pub welcomes: Vec<Welcome>,
}

/// One walk the welcome offers a resident now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WelcomeOption {
    pub to: Id,
    pub peer: Id,
    pub score: i32,
    pub walk: Minute,
}

impl Welcome {
    /// The supper event, once they have eaten together.
    pub fn supper(&self) -> Option<u64> {
        match self.stage {
            WelcomeStage::Served { event, .. } => Some(event),
            WelcomeStage::CheckedIn { supper, .. } | WelcomeStage::Lapsed { supper } => {
                Some(supper)
            }
            _ => None,
        }
    }
}

impl Sim {

    /// Every invitation kept, oldest first.
    pub fn welcomes(&self) -> &[Welcome] {
        &self.s.welcomes.welcomes
    }

    /// Keep a plate for each housemate, plus the host and their guest.
    fn supper_to_spare(&self, home: Id) -> bool {
        let ready = self.meals_ready(home);
        ready >= 2 && ready > self.household(home).len()
    }

    /// The settlement's main dining room.
    fn welcome_venue(&self, host: Id) -> Option<Id> {
        let d = &self.s.data;
        let home = d.people[host].home;
        let counter = d.index.towns[d.district(home)].primary;
        let room = d.objects[counter].room;
        self.walk_estimate(host, home, room).map(|_| room)
    }

    fn open_welcome(&self, i: Id) -> Option<usize> {
        self.s
            .welcomes
            .welcomes
            .iter()
            .rposition(|w| (w.host == i || w.guest == i) && w.stage == WelcomeStage::Asked)
    }

    /// Whether `j` lives alone or has no friend: someone a neighbour notices.
    fn on_their_own(&self, j: Id) -> bool {
        let home = self.s.data.people[j].home;
        self.household(home).len() <= 1 || !self.get(j).bonds.values().any(|b| b.friends.is_some())
    }

    /// Every neighbour this host might ask round now, with the door of their
    /// home, the one they trust most first.
    fn welcome_guests(&self, host: Id) -> Vec<(Id, Id)> {
        let now = self.s.clock.now;
        let d = &self.s.data;
        let home = d.people[host].home;
        let local = d.district(home);
        let kept = &self.s.welcomes.welcomes;
        if self.open_welcome(host).is_some()
            || kept.iter().any(|w| {
                d.people[w.host].home == home
                    && (now < w.at + CALL_GAP
                        || w.stage == WelcomeStage::Asked
                        || matches!(w.stage, WelcomeStage::Served { at, .. } if now < at + REST_GAP))
            })
        {
            return Vec::new();
        }
        let a = self.get(host);
        let mut guests: Vec<_> = a
            .bonds
            .iter()
            .filter(|(_, b)| {
                b.familiar >= 2 && b.trust >= 1 && b.rift.is_none() && b.feud.is_none()
            })
            .filter_map(|(&j, b)| {
                let q = self.active_resident(j)?;
                if q.machine.is_some() || q.age < 12 || q.home == home {
                    return None;
                }
                if d.district(q.home) != local || self.on_shift(j) || !self.on_their_own(j) {
                    return None;
                }
                if self
                    .get(j)
                    .bonds
                    .get(&host)
                    .is_some_and(|x| x.trust < 0 || x.rift.is_some() || x.feud.is_some())
                {
                    return None;
                }
                // Not asked by this host lately, and not already somebody's guest.
                if self.open_welcome(j).is_some()
                    || kept.iter().any(|w| {
                        (w.host == host && w.guest == j && now < w.at + ASK_GAP)
                            || (w.guest == j
                                && matches!(w.stage, WelcomeStage::Served { .. }))
                    })
                {
                    return None;
                }
                let door = d.rooms[q.home].parent;
                Some(((b.trust, std::cmp::Reverse(j)), j, door))
            })
            .collect();
        guests.sort_by_key(|&(key, ..)| std::cmp::Reverse(key));
        guests.into_iter().map(|(_, j, door)| (j, door)).collect()
    }

    /// Whether `j` is in this room, awake and off shift: someone the host
    /// can ask face to face instead of walking to their door.
    fn met_here(&self, j: Id, here: Id) -> bool {
        self.present[here].contains(&j) && self.get(j).act != Sleep && !self.on_shift(j)
    }

    /// The walk the welcome offers resident `i` under provider `step`.
    pub(crate) fn welcome_option(
        &self,
        i: Id,
        step: &str,
        hour: u64,
        bedtime: bool,
    ) -> Option<WelcomeOption> {
        let p = self.active_resident(i)?;
        if p.machine.is_some() || bedtime || self.on_shift(i) {
            return None;
        }
        let a = self.get(i);
        if a.hunger >= 300 || a.fatigue >= 800 {
            return None;
        }
        let now = self.s.clock.now;
        let here = a.room;
        let walk_to = |to: Id| {
            if to == here {
                Some(0)
            } else {
                self.walk_estimate(i, here, to)
            }
        };
        match step {
            INVITE => {
                if p.age < 18
                    || p.social + p.community < WARMTH
                    || !(15..19).contains(&hour)
                    || a.fatigue >= 650
                    || !self.supper_to_spare(p.home)
                    || self.welcome_venue(i).is_none()
                {
                    return None;
                }
                let guests = self.welcome_guests(i);
                // A neighbour already in the same room is asked on the spot;
                // otherwise the host walks to the door of the one they trust most.
                let (peer, to, walk) = match guests.iter().find(|&&(j, _)| self.met_here(j, here)) {
                    Some(&(j, _)) => (j, here, 0),
                    None => guests.iter().find_map(|&(j, door)| {
                        Some((j, door, walk_to(door).filter(|&w| w <= 25)?))
                    })?,
                };
                Some(WelcomeOption {
                    to,
                    peer,
                    score: 70 + p.community / 3 + p.social / 4,
                    walk,
                })
            }
            FETCH | SUPPER => {
                let w = &self.s.welcomes.welcomes[self.open_welcome(i)?];
                let host = w.host == i;
                let carrying = host && w.fetched > 0;
                let (to, peer) = match (step, host) {
                    (FETCH, true) if !carrying => (p.home, w.guest),
                    (SUPPER, true) if carrying => (w.venue, w.guest),
                    (SUPPER, false) => (w.venue, w.host),
                    _ => return None,
                };
                let walk = walk_to(to)?;
                Some(WelcomeOption {
                    to,
                    peer,
                    score: if host { 150 } else { 120 + p.social / 4 },
                    walk,
                })
            }
            CHECK_IN => {
                let free = (10..20).contains(&hour);
                if !free || self.open_welcome(i).is_some() {
                    return None;
                }
                let w = self.s.welcomes.welcomes.iter().rev().find(|w| {
                    w.guest == i
                        && w.tries < CHECK_TRIES
                        && now >= w.tried_at + 720
                        && matches!(w.stage, WelcomeStage::Served { at, .. }
                            if now >= at + CHECK_AFTER && now < at + CHECK_UNTIL)
                })?;
                self.active_resident(w.host)?;
                let door = self.s.data.rooms[self.s.data.people[w.host].home].parent;
                let walk = walk_to(door).filter(|&m| m <= 30)?;
                let trust = a.bonds.get(&w.host).map_or(0, |b| b.trust);
                Some(WelcomeOption {
                    to: door,
                    peer: w.host,
                    score: 60 + p.community / 3 + (trust / 2).clamp(0, 20),
                    walk,
                })
            }
            _ => None,
        }
    }

    /// Arriving on a welcome walk. Returns whether the plan was one.
    pub(super) fn finish_welcome(&mut self, i: Id, plan: &Plan) -> bool {
        let Some(step) = plan.why.as_ref().map(|why| why.provider.as_str()) else {
            return false;
        };
        match step {
            INVITE => self.knock_with_invitation(i, plan.peer),
            FETCH => self.fetch_supper(i),
            SUPPER => self.sit_down_to_supper(i),
            CHECK_IN => self.look_in(i, plan.peer),
            _ => return false,
        }
        true
    }

    /// At a neighbour's door, or face to face wherever the host met them: they
    /// say yes, they say no, or at the door nobody answers.
    fn knock_with_invitation(&mut self, host: Id, guest: Option<Id>) {
        let here = self.get(host).room;
        let now = self.s.clock.now;
        let venue = self.welcome_venue(host);
        let target = guest.filter(|&j| {
            self.welcome_guests(host)
                .iter()
                .any(|&(g, door)| g == j && (door == here || self.met_here(j, here)))
        });
        let (Some(j), Some(venue)) = (target, venue) else {
            self.start(host, Wait, here, 5);
            return;
        };
        let met = self.met_here(j, here);
        let d = &self.s.data;
        let home = d.people[j].home;
        let (host_name, guest_name, place, cafe) = (
            d.people[host].name.clone(),
            d.people[j].name.clone(),
            d.rooms[if met { here } else { home }].name.clone(),
            d.rooms[venue].name.clone(),
        );
        let b = self.get(j);
        let in_and_up = met || (d.household_room(b.room) == home && b.act != Sleep);
        let asked = if met {
            format!("{host_name} met {guest_name} at {place} and asked")
        } else {
            format!("{host_name} knocked at {place} and asked")
        };
        let (stage, kind, detail) = if !in_and_up {
            (
                WelcomeStage::NoAnswer,
                "no answer",
                format!(
                    "{host_name} knocked at {place} to ask {guest_name} round for supper, but nobody came to the door."
                ),
            )
        } else {
            let q = &d.people[j];
            let trust = b.bonds.get(&host).map_or(0, |x| x.trust);
            let roll = (draw(self.s.seed, j, now + 11) % 100) as i32;
            if roll < (40 + q.social / 2 + trust * 2).clamp(10, 90) {
                (
                    WelcomeStage::Asked,
                    "invited",
                    format!(
                        "{asked} {guest_name} to share supper at {cafe}; {guest_name} said yes."
                    ),
                )
            } else {
                let no = if met {
                    "said another time"
                } else {
                    "stayed in"
                };
                (
                    WelcomeStage::Declined,
                    "declined",
                    format!(
                        "{asked} {guest_name} round for supper; {guest_name} thanked {host_name} and {no}."
                    ),
                )
            }
        };
        let event = self.log(
            host,
            "welcome",
            kind,
            Some(j),
            detail.clone(),
            Payload::Welcome {
                host,
                guest: j,
                venue: if stage == WelcomeStage::Asked {
                    venue
                } else {
                    here
                },
            },
            vec![],
        );
        self.remember(host, event, detail.clone());
        if stage != WelcomeStage::NoAnswer {
            self.remember(j, event, detail);
        }
        let kept = &mut self.s.welcomes.welcomes;
        kept.push(Welcome {
            host,
            guest: j,
            venue,
            at: now,
            invite: event,
            stage,
            fetched: 0,
            tries: 0,
            tried_at: 0,
            supper_note: String::new(),
            visit_note: String::new(),
        });
        if kept.len() > KEPT {
            kept.remove(0);
        }
        // A few minutes on the step, then the host's own next choice: home for
        // the portions if the answer was yes.
        self.start(host, Wait, here, 5);
    }

    /// Home again: the host takes the portions out of their own larder.
    fn fetch_supper(&mut self, host: Id) {
        let here = self.get(host).room;
        let Some(k) = self.open_welcome(host).filter(|&k| {
            let w = &self.s.welcomes.welcomes[k];
            w.host == host && w.fetched == 0 && self.s.data.people[host].home == here
        }) else {
            self.start(host, Wait, here, 5);
            return;
        };
        if !self.supper_to_spare(here) {
            self.close_supper(k, "there was no longer enough supper to go round at home");
            self.start(host, Wait, here, 5);
            return;
        }
        let guest = self.s.welcomes.welcomes[k].guest;
        // A host knows a neighbour's favourite once they have known them a while.
        let preferred = self
            .get(host)
            .bonds
            .get(&guest)
            .filter(|b| b.familiar >= 3)
            .and_then(|_| self.favorite_meal(guest));
        let mut fetched = 0;
        if let Some(larder) = self.larder(here) {
            for pick in [preferred, self.favorite_meal(host)] {
                let Some(item) = self.larder_choice(here, pick) else {
                    break;
                };
                if self.take_item_from_container(host, item, larder) {
                    fetched += 1;
                }
            }
        }
        self.s.welcomes.welcomes[k].fetched = fetched;
        if fetched == 0 {
            self.close_supper(k, "the larder at home had nothing left to share");
        }
        self.start(host, Wait, here, 5);
    }

    /// At the dining room. When both are there, the host hands the guest a plate and
    /// they eat together; otherwise whoever came first waits a little.
    fn sit_down_to_supper(&mut self, i: Id) {
        let here = self.get(i).room;
        let now = self.s.clock.now;
        let Some(k) = self
            .open_welcome(i)
            .filter(|&k| self.s.welcomes.welcomes[k].venue == here)
        else {
            self.start(i, Wait, here, 5);
            return;
        };
        let w = self.s.welcomes.welcomes[k].clone();
        let other = if w.host == i { w.guest } else { w.host };
        let ready = |sim: &Sim, x: Id| {
            sim.present[here].contains(&x) && matches!(sim.get(x).act, Wait | Personal | Rest)
        };
        if !ready(self, other) || w.fetched == 0 {
            self.start(i, Wait, here, 15);
            return;
        }
        let carried: Vec<Id> = self
            .get(w.host)
            .inventory
            .iter()
            .zip(&self.s.data.items)
            .enumerate()
            .filter(|(_, (slot, item))| slot.count > 0 && item.category == "meal")
            .map(|(k, _)| k)
            .collect();
        let favourite = self.favorite_meal(w.guest);
        let Some(dish) = carried
            .iter()
            .copied()
            .find(|&x| Some(x) == favourite)
            .or(carried.first().copied())
        else {
            self.close_supper(
                k,
                "there was nothing left to share by the time they sat down",
            );
            self.start(i, Wait, here, 5);
            return;
        };
        // The other one stops whatever they were doing to sit down; `start`
        // below replaces their turn.
        self.account_for_interrupted_chat(other, now);
        self.edit(w.host).inventory[dish].count -= 1;
        self.edit(w.guest).inventory[dish].count += 1;
        let host_dish = self
            .get(w.host)
            .inventory
            .iter()
            .zip(&self.s.data.items)
            .position(|(slot, item)| slot.count > 0 && item.category == "meal");
        let d = &self.s.data;
        let (host_name, guest_name, cafe, dish_name) = (
            d.people[w.host].name.clone(),
            d.people[w.guest].name.clone(),
            d.rooms[here].name.clone(),
            d.items[dish].name.to_lowercase(),
        );
        let home_name = d.rooms[d.people[w.host].home].name.clone();
        // A friend of the host's already at the table sits in and meets the guest.
        let company: Vec<Id> = self.present[here]
            .iter()
            .copied()
            .filter(|&x| {
                x != w.host
                    && x != w.guest
                    && self.s.data.people[x].machine.is_none()
                    && self.friends(w.host, x)
                    && self.get(x).act != Sleep
                    && self
                        .get(x)
                        .bonds
                        .get(&w.guest)
                        .is_none_or(|b| b.rift.is_none() && b.feud.is_none())
            })
            .take(2)
            .collect();
        let mut detail = format!(
            "{host_name} brought {dish_name} from the larder at {home_name} and shared supper with {guest_name} at {cafe}"
        );
        if favourite == Some(dish) {
            detail.push_str(&format!(", remembering it was {guest_name}'s favourite"));
        }
        detail.push('.');
        if !company.is_empty() {
            let names: Vec<&str> = company
                .iter()
                .map(|&x| self.s.data.people[x].name.as_str())
                .collect();
            detail.push_str(&format!(
                " {}, a friend of {host_name}'s, sat in and got to know {guest_name}.",
                names.join(" and ")
            ));
        }
        let event = self.log(
            w.host,
            "welcome",
            "supper",
            Some(w.guest),
            detail.clone(),
            Payload::Welcome {
                host: w.host,
                guest: w.guest,
                venue: here,
            },
            vec![w.invite],
        );
        self.remember(w.host, event, detail.clone());
        self.remember(w.guest, event, detail.clone());
        self.bond_over(w.host, w.guest, TRUST);
        for &x in &company {
            self.remember(x, event, detail.clone());
            self.bond_over(x, w.guest, 1);
        }
        // The guest now owes the host a kindness. They may come back to that door
        // (`CHECK_IN`), or return it when they next meet in the ordinary
        // talk exchange, which names this supper as its origin.
        let bond = self.edit(w.guest).bonds.get_mut(&w.host).unwrap();
        bond.cause = event;
        if bond.owed == 0 {
            bond.owed = 1;
            bond.owed_at = now;
            bond.favor_event = Some(event);
            bond.revisit = None;
        }
        self.edit(w.host).bonds.get_mut(&w.guest).unwrap().cause = event;
        let g = self.edit(w.guest);
        g.emotion = (g.emotion + 20).clamp(-1000, 1000);
        let rec = &mut self.s.welcomes.welcomes[k];
        rec.stage = WelcomeStage::Served { event, at: now };
        rec.fetched = 0;
        rec.supper_note = detail;
        // They sit and eat. The guest eats the plate the host brought; the
        // host eats their own if they carried one, and keeps them company if not.
        for (x, peer, plate) in [(w.guest, w.host, Some(dish)), (w.host, w.guest, host_dish)] {
            match plate {
                Some(item) => {
                    self.start(x, Eat, here, 35);
                    let a = self.edit(x);
                    a.packed = Some(item);
                    a.plate = Some(crate::plate::Plate {
                        item,
                        made: None,
                        batch: None,
                    });
                }
                None => self.start(x, Talk, here, 35),
            }
            self.edit(x).partner = Some(peer);
        }
    }

    /// The supper never happened; the record says why.
    fn close_supper(&mut self, k: usize, why: &str) {
        let w = self.s.welcomes.welcomes[k].clone();
        if w.stage != WelcomeStage::Asked {
            return;
        }
        let d = &self.s.data;
        let detail = format!(
            "{} had asked {} to supper at {}, but {why}.",
            d.people[w.host].name, d.people[w.guest].name, d.rooms[w.venue].name
        );
        let event = self.log(
            w.host,
            "welcome",
            "missed",
            Some(w.guest),
            detail,
            Payload::Welcome {
                host: w.host,
                guest: w.guest,
                venue: w.venue,
            },
            vec![w.invite],
        );
        self.s.welcomes.welcomes[k].stage = WelcomeStage::Missed { event };
    }

    /// At the host's door days later: the host is in, or the guest finds nobody.
    fn look_in(&mut self, i: Id, host: Option<Id>) {
        let here = self.get(i).room;
        let now = self.s.clock.now;
        let found = host.and_then(|h| {
            self.s.welcomes.welcomes.iter().rposition(|w| {
                w.guest == i
                    && w.host == h
                    && matches!(w.stage, WelcomeStage::Served { .. })
                    && self.s.data.rooms[self.s.data.people[h].home].parent == here
            })
        });
        let Some(k) = found else {
            self.start(i, Wait, here, 5);
            return;
        };
        let w = self.s.welcomes.welcomes[k].clone();
        let Some(supper) = w.supper() else {
            self.start(i, Wait, here, 5);
            return;
        };
        let d = &self.s.data;
        let home = d.people[w.host].home;
        let (guest_name, host_name, place) = (
            d.people[i].name.clone(),
            d.people[w.host].name.clone(),
            d.rooms[home].name.clone(),
        );
        let day = self
            .s
            .event(supper)
            .map(|e| e.time / 1440 + 1)
            .unwrap_or(w.at / 1440 + 1);
        let b = self.get(w.host);
        let in_and_up = d.household_room(b.room) == home && b.act != Sleep;
        if !in_and_up {
            let detail = format!(
                "{guest_name} called at {place} to look in on {host_name}, who shared supper with them on day {day}, but nobody was in."
            );
            let event = self.log(
                i,
                "welcome",
                "nobody in",
                Some(w.host),
                detail.clone(),
                Payload::Welcome {
                    host: w.host,
                    guest: i,
                    venue: here,
                },
                vec![supper],
            );
            self.remember(i, event, detail);
            let r = &mut self.s.welcomes.welcomes[k];
            r.tries += 1;
            r.tried_at = now;
            self.start(i, Wait, here, 5);
            return;
        }
        let detail = format!(
            "{guest_name} walked over to {place} to look in on {host_name}, who shared supper with them on day {day}."
        );
        let event = self.log(
            i,
            "welcome",
            "checked in",
            Some(w.host),
            detail.clone(),
            Payload::Welcome {
                host: w.host,
                guest: i,
                venue: here,
            },
            vec![supper],
        );
        self.remember(i, event, detail.clone());
        self.remember(w.host, event, detail.clone());
        self.bond_over(i, w.host, 2);
        // Coming back is the kindness returned, if it is still owed for
        // this supper.
        let bond = self.edit(i).bonds.get_mut(&w.host).unwrap();
        if bond.favor_event == Some(supper) {
            bond.owed = 0;
            bond.favor_event = None;
            bond.revisit = None;
        }
        bond.cause = event;
        let h = self.edit(w.host);
        h.emotion = (h.emotion + 15).clamp(-1000, 1000);
        let r = &mut self.s.welcomes.welcomes[k];
        r.stage = WelcomeStage::CheckedIn { supper, event };
        r.visit_note = detail;
        // A while at the door, then the guest goes on with their day.
        self.start(i, Personal, here, 15);
    }

    /// Each minute: an invitation whose supper window has closed is missed,
    /// and a supper nobody came back for in six days is let go.
    pub(super) fn update_welcomes(&mut self) {
        let now = self.s.clock.now;
        let Some(k) = self.s.welcomes.welcomes.iter().position(|w| match w.stage {
            WelcomeStage::Asked => now >= w.at + SUPPER_WINDOW,
            WelcomeStage::Served { at, .. } => now >= at + CHECK_UNTIL,
            _ => false,
        }) else {
            return;
        };
        let stage = self.s.welcomes.welcomes[k].stage;
        match stage {
            WelcomeStage::Asked => {
                // Anything the host carried for it stays in hand and is eaten
                // in the ordinary way.
                self.close_supper(k, "the two never sat down together");
            }
            WelcomeStage::Served { event, .. } => {
                self.s.welcomes.welcomes[k].stage = WelcomeStage::Lapsed { supper: event };
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_can_share_only_the_spare_plate() {
        let mut sim = Sim::new(42, 15);
        sim.s.clock.now = 5 * 1440 + 16 * 60;
        let (host, guest) = (0, 2);
        let p = &mut sim.s.data.people[host];
        p.age = 35;
        p.social = 70;
        p.community = 70;
        let home = p.home;
        let a = sim.edit(host);
        a.hunger = 100;
        a.fatigue = 200;
        a.bonds.clear();
        a.bonds.insert(guest, Bond {
            familiar: 3,
            trust: 5,
            ..Default::default()
        });
        sim.edit(guest).bonds.clear();
        let larder = sim.larder(home).unwrap();
        let dish = sim.s.data.item_id("pantry-bread").unwrap();
        for slot in &mut sim.s.container_inventory[larder] {
            slot.count = 0;
        }
        let members = sim.household(home).len();
        assert!(members >= 2);
        sim.s.container_inventory[larder][dish].count = members;
        assert!(sim.welcome_option(host, INVITE, 16, false).is_none());
        sim.s.container_inventory[larder][dish].count += 1;
        let offer = sim.welcome_option(host, INVITE, 16, false).unwrap();
        assert_eq!(offer.peer, guest);
        assert!(sim.s.data.primary(sim.welcome_venue(host).unwrap()));
    }
}
