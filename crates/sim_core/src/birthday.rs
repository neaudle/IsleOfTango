//! A birthday supper at a real café table.
//!
//! Most birthdays stay ordinary days: friends are glad of them and nothing
//! else changes (`community.rs`). When the resident has at least two close
//! friends living in the same settlement, the closest of them puts on a
//! supper at the settlement's own café table that evening:
//!
//! 1. **Invitation** (mid-morning): the organizer asks the celebrant and up to
//!    three more friends to come at half past six.
//! 2. **Arrivals**: each guest keeps their ordinary day until it is time to
//!    walk over. Whatever really holds them then (a shift, a cold, being worn
//!    out, being too far away) makes them miss it, and News says why.
//! 3. **The supper**: once the celebrant and at least one friend are at the
//!    venue, everyone present takes a seat at the counter's table and eats a
//!    real serving from it. A guest who is there and holds a keepsake the
//!    celebrant lacks gives it at the table. A guest who missed it gives
//!    nothing: the gift only moves between two people in the same room.
//! 4. **Afterwards**: the gift is the keepsake the celebrant most wants to
//!    show a housemate over the next few days (`chores/pottering.rs`), and
//!    showing it is told in News as the supper remembered.

use super::*;

/// When the organizer asks round.
const INVITE: Minute = 10 * 60;
/// When the supper is meant to start.
const SUPPER: Minute = 18 * 60 + 30;
/// A guest still not at the table by now has missed it.
const LAST_ARRIVAL: Minute = 19 * 60 + 15;
/// How long the table is kept once they have sat down.
const SITTING: Minute = 75;
/// Friends asked besides the one whose birthday it is.
const ASKED: usize = 4;
/// The farthest walk, in minutes, a friend is asked to make.
const NEAR: Minute = 40;
/// How long a gift from the table stays the keepsake shown first at home.
pub(crate) const FRESH_DAYS: Minute = 6;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Birthdays {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    party: Option<Party>,
    /// Keepsakes handed over at a birthday table and not yet shown at home.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    gifts: Vec<TableGift>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Party {
    day: Minute,
    celebrant: Id,
    organizer: Id,
    /// The room whose counter table they sit at.
    venue: Id,
    /// The midnight birthday event this supper grew out of.
    birthday: u64,
    invitation: Option<u64>,
    /// The supper event and the minute they sat down.
    held: Option<(u64, Minute)>,
    closed: bool,
    /// The celebrant first, then the organizer, then the other friends asked.
    guests: Vec<PartyGuest>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PartyGuest {
    resident: Id,
    arrived: Option<u64>,
    missed: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    sat: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TableGift {
    receiver: Id,
    giver: Id,
    item: Id,
    /// The supper the keepsake was given at.
    supper: u64,
    day: Minute,
}

/// What Preview shows of today's birthday supper.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BirthdayTable {
    pub celebrant: Id,
    pub organizer: Id,
    pub venue: Id,
    /// They have sat down.
    pub held: bool,
    pub arrived: Vec<Id>,
    pub missed: Vec<Id>,
    /// Asked, and neither there yet nor kept away.
    pub expected: Vec<Id>,
}

impl Birthdays {
    pub(super) fn is_empty(&self) -> bool {
        self.party.is_none() && self.gifts.is_empty()
    }

    pub(super) fn validate(&self, data: &Content, now: Minute) -> Result<(), String> {
        let person = |i: Id| data.people.get(i).is_some_and(|p| p.machine.is_none());
        if let Some(p) = &self.party
            && (p.day > now / 1440
                || data.index.counters.get(p.venue).is_none_or(|c| c.is_none())
                || p.guests.len() < 2
                || p.guests[0].resident != p.celebrant
                || p.guests[1].resident != p.organizer
                || p.guests.iter().enumerate().any(|(n, g)| {
                    !person(g.resident)
                        || p.guests[..n].iter().any(|o| o.resident == g.resident)
                        || g.sat && g.arrived.is_none()
                }))
        {
            return Err("invalid birthday supper".into());
        }
        if self.gifts.iter().any(|g| {
            !person(g.receiver)
                || !person(g.giver)
                || g.receiver == g.giver
                || g.day > now / 1440
                || data.items.get(g.item).is_none()
        }) {
            return Err("invalid birthday gift".into());
        }
        Ok(())
    }
}

impl Sim {
    /// Today's birthday supper, from the invitation until they leave the table.
    pub fn birthday_table(&self) -> Option<BirthdayTable> {
        let p = self.s.birthdays.party.as_ref()?;
        if p.closed || p.invitation.is_none() || p.day != self.s.clock.now / 1440 {
            return None;
        }
        let pick = |f: &dyn Fn(&PartyGuest) -> bool| -> Vec<Id> {
            p.guests
                .iter()
                .filter(|g| f(g))
                .map(|g| g.resident)
                .collect()
        };
        Some(BirthdayTable {
            celebrant: p.celebrant,
            organizer: p.organizer,
            venue: p.venue,
            held: p.held.is_some(),
            arrived: pick(&|g| g.arrived.is_some() && g.missed.is_none()),
            missed: pick(&|g| g.missed.is_some()),
            expected: pick(&|g| g.arrived.is_none() && g.missed.is_none()),
        })
    }

    /// At midnight on a birthday: whether the day warrants a supper, and if
    /// so who puts it on and who is asked. `friends` are the celebrant's
    /// mutual close friends, closest first.
    pub(super) fn plan_birthday_supper(
        &mut self,
        i: Id,
        day: Minute,
        friends: &[(Id, i32)],
        birthday: u64,
    ) {
        // One table at a time, and a feast day already gathers everyone.
        if self
            .s
            .birthdays
            .party
            .as_ref()
            .is_some_and(|p| p.day == day && !p.closed)
            || self.festival_on(day).is_some()
        {
            return;
        }
        let now = self.s.clock.now;
        if self.get(i).ill_until > now {
            return;
        }
        let town = self.s.data.district(self.s.data.people[i].home);
        let counter = self.s.data.index.towns[town].primary;
        let venue = self.s.data.objects[counter].room;
        if self.s.data.objects[counter].slots < 3 {
            return;
        }
        let local: Vec<Id> = friends
            .iter()
            .map(|&(j, _)| j)
            .filter(|&j| {
                let home = self.s.data.people[j].home;
                self.s.data.district(home) == town
                    && self.get(j).ill_until <= now
                    && self
                        .walk_estimate(j, home, venue)
                        .is_some_and(|d| d <= NEAR)
            })
            .take(ASKED)
            .collect();
        // Without two close friends nearby, the birthday stays an ordinary day.
        if local.len() < 2 {
            return;
        }
        let guests = std::iter::once(i)
            .chain(local.iter().copied())
            .map(|resident| PartyGuest {
                resident,
                arrived: None,
                missed: None,
                sat: false,
            })
            .collect();
        self.s.birthdays.party = Some(Party {
            day,
            celebrant: i,
            organizer: local[0],
            venue,
            birthday,
            invitation: None,
            held: None,
            closed: false,
            guests,
        });
    }

    /// Runs once per minute in which anyone is due, beside the potluck.
    pub(super) fn update_birthday(&mut self) {
        let now = self.s.clock.now;
        let (day, time) = (now / 1440, now % 1440);
        self.s.birthdays.gifts.retain(|g| g.day + FRESH_DAYS > day);
        let Some(p) = &self.s.birthdays.party else {
            return;
        };
        if p.closed {
            return;
        }
        if p.day != day {
            self.s.birthdays.party.as_mut().unwrap().closed = true;
            return;
        }
        if p.invitation.is_none() {
            if time >= INVITE {
                self.invite_birthday();
            }
            return;
        }
        let held = p.held;
        match held {
            None if time >= LAST_ARRIVAL => {
                self.miss_stragglers();
                let p = self.s.birthdays.party.as_ref().unwrap();
                let (celebrant, organizer) = (p.celebrant, p.organizer);
                let names = &self.s.data.people;
                let detail = if p.guests[0].missed.is_some() {
                    format!(
                        "{} could not come to their own birthday supper, so it was called off.",
                        names[celebrant].name
                    )
                } else {
                    format!(
                        "{}'s birthday supper was called off when no friends made it to the table.",
                        names[celebrant].name
                    )
                };
                self.close_birthday(organizer, &detail);
            }
            None if time >= SUPPER => self.hold_birthday(),
            Some((_, start)) => {
                if time >= LAST_ARRIVAL {
                    self.miss_stragglers();
                }
                if now >= start + SITTING {
                    self.s.birthdays.party.as_mut().unwrap().closed = true;
                }
            }
            None => {}
        }
    }

    fn invite_birthday(&mut self) {
        let p = self.s.birthdays.party.as_ref().unwrap();
        let (celebrant, organizer, venue, birthday) =
            (p.celebrant, p.organizer, p.venue, p.birthday);
        let asked: Vec<Id> = p.guests[2..].iter().map(|g| g.resident).collect();
        let names = &self.s.data.people;
        let (cel, org) = (names[celebrant].name.clone(), names[organizer].name.clone());
        if self.get(celebrant).ill_until > self.s.clock.now {
            let detail = format!(
                "{org} meant to put on a birthday supper for {cel}, but {cel} was ill in bed."
            );
            self.close_birthday(organizer, &detail);
            return;
        }
        let table = &self.s.data.rooms[venue].name;
        let others = and_list(asked.iter().map(|&j| names[j].name.as_str()));
        let detail = if asked.is_empty() {
            format!(
                "{org} is putting on a birthday supper for {cel} at the {table} table at half past six."
            )
        } else {
            format!(
                "{org} is putting on a birthday supper for {cel} at the {table} table at half past six and asked {others} to come."
            )
        };
        let event = self.birthday_event(
            organizer,
            "invited",
            Some(celebrant),
            venue,
            vec![birthday],
            detail,
        );
        let p = self.s.birthdays.party.as_mut().unwrap();
        p.invitation = Some(event);
        let guests: Vec<Id> = p.guests.iter().map(|g| g.resident).collect();
        for g in guests {
            let note = if g == celebrant {
                "my birthday supper".to_string()
            } else {
                format!("#{celebrant}'s birthday supper")
            };
            self.remember(g, event, note);
        }
    }

    /// Called only when the resident is due for a new decision. A guest
    /// keeps their ordinary day until it is time to walk over; the walk and
    /// the wait at the table are ordinary plans and acts.
    pub(super) fn keep_birthday(&mut self, i: Id) -> bool {
        let Some(p) = &self.s.birthdays.party else {
            return false;
        };
        if p.closed || p.invitation.is_none() || p.day != self.s.clock.now / 1440 {
            return false;
        }
        let Some(index) = p.guests.iter().position(|g| g.resident == i) else {
            return false;
        };
        let g = &p.guests[index];
        if g.missed.is_some() || g.sat {
            return false;
        }
        let (venue, organizer, held) = (p.venue, p.organizer, p.held);
        let arrived = g.arrived.is_some();
        let here = self.get(i).room;
        let time = self.s.clock.now % 1440;
        if arrived {
            if here != venue {
                return false;
            }
            if held.is_some() {
                self.sit_at_birthday(i, index);
            } else {
                self.stay_for_birthday(i, venue, 5);
            }
            return true;
        }
        // The organizer goes early to keep the table.
        let lead = if i == organizer { 40 } else { 25 };
        let walk = self.walk_estimate(i, here, venue);
        if time + walk.unwrap_or(NEAR) + lead < SUPPER {
            return false;
        }
        let reason = if time >= LAST_ARRIVAL {
            Some("was caught up elsewhere and never reached the table".to_string())
        } else {
            self.birthday_excuse(i, walk)
        };
        if let Some(reason) = reason {
            self.miss_birthday(index, &reason);
            if index == 0 {
                let detail = format!(
                    "{} could not come to their own birthday supper, so it was called off.",
                    self.s.data.people[i].name
                );
                self.close_birthday(organizer, &detail);
            }
            return false;
        }
        if here != venue {
            return self.potluck_walk(i, venue);
        }
        let p = self.s.birthdays.party.as_ref().unwrap();
        let (celebrant, invitation) = (p.celebrant, p.invitation.unwrap());
        let names = &self.s.data.people;
        let table = &self.s.data.rooms[venue].name;
        let detail = if i == celebrant {
            format!(
                "{} arrived at the {table} for their birthday supper.",
                names[i].name
            )
        } else if i == organizer {
            format!(
                "{} came early to keep the {table} table for {}'s birthday supper.",
                names[i].name, names[celebrant].name
            )
        } else {
            format!(
                "{} arrived at the {table} for {}'s birthday supper.",
                names[i].name, names[celebrant].name
            )
        };
        let event = self.birthday_event(
            i,
            "arrived",
            Some(celebrant).filter(|&c| c != i),
            venue,
            vec![invitation],
            detail,
        );
        self.birthday_guest(index).arrived = Some(event);
        if held.is_some() {
            self.sit_at_birthday(i, index);
        } else {
            self.stay_for_birthday(i, venue, 5);
        }
        true
    }

    /// What really keeps a guest from the table when it is time to go.
    fn birthday_excuse(&self, i: Id, walk: Option<Minute>) -> Option<String> {
        let a = self.get(i);
        let data = &self.s.data;
        if a.ill_until > self.s.clock.now {
            return Some("was ill in bed".into());
        }
        if self.on_shift(i) {
            let job = data.people[i].job;
            return Some(format!(
                "was still on shift at the {}",
                data.rooms[job].name
            ));
        }
        if self.bonfire_duty(i) {
            return Some("was still busy with work".into());
        }
        if a.fatigue >= 900 || a.act == Sleep {
            return Some("was too worn out to go out".into());
        }
        match walk {
            None => Some("could not find a way there".into()),
            Some(w) if self.s.clock.now % 1440 + w > LAST_ARRIVAL => Some(format!(
                "was over in {}, too far to get back in time",
                data.settlements[data.district(a.room)].name
            )),
            Some(_) => None,
        }
    }

    fn miss_birthday(&mut self, index: usize, reason: &str) {
        let p = self.s.birthdays.party.as_ref().unwrap();
        let (celebrant, venue, invitation) = (p.celebrant, p.venue, p.invitation);
        let i = p.guests[index].resident;
        let names = &self.s.data.people;
        let detail = if i == celebrant {
            format!(
                "{} missed their own birthday supper: they {reason}.",
                names[i].name
            )
        } else {
            format!(
                "{} missed {}'s birthday supper: they {reason}.",
                names[i].name, names[celebrant].name
            )
        };
        let event = self.birthday_event(
            i,
            "missed",
            Some(celebrant).filter(|&c| c != i),
            venue,
            invitation.into_iter().collect(),
            detail,
        );
        self.birthday_guest(index).missed = Some(event);
        let note = if i == celebrant {
            "missed my own birthday supper".to_string()
        } else {
            format!("missed #{celebrant}'s birthday supper")
        };
        self.remember(i, event, note);
    }

    /// Everyone asked who is neither at the table nor already excused.
    fn miss_stragglers(&mut self) {
        let p = self.s.birthdays.party.as_ref().unwrap();
        let late: Vec<usize> = (0..p.guests.len())
            .filter(|&n| p.guests[n].arrived.is_none() && p.guests[n].missed.is_none())
            .collect();
        for n in late {
            self.miss_birthday(n, "never made it to the table");
        }
    }

    /// Half past six or later: once the celebrant and a friend are both at
    /// the venue, they sit down, and one guest there may give a keepsake.
    fn hold_birthday(&mut self) {
        let now = self.s.clock.now;
        let p = self.s.birthdays.party.as_ref().unwrap();
        let (celebrant, organizer, venue, invitation) =
            (p.celebrant, p.organizer, p.venue, p.invitation.unwrap());
        let present: Vec<(Id, u64)> = p
            .guests
            .iter()
            .filter_map(|g| {
                let a = self.get(g.resident);
                let there = a.room == venue && !(a.act == Travel && a.end > now);
                (g.missed.is_none() && there).then_some((g.resident, g.arrived?))
            })
            .collect();
        if present.len() < 2 || present[0].0 != celebrant {
            return;
        }
        let missed: Vec<Id> = p
            .guests
            .iter()
            .filter(|g| g.missed.is_some())
            .map(|g| g.resident)
            .collect();
        let names = &self.s.data.people;
        let cel = &names[celebrant].name;
        let table = &self.s.data.rooms[venue].name;
        let friends = and_list(present[1..].iter().map(|&(j, _)| names[j].name.as_str()));
        let mut detail =
            format!("{cel} sat down to a birthday supper at the {table} table with {friends}.");
        if !missed.is_empty() {
            let who = and_list(missed.iter().map(|&j| names[j].name.as_str()));
            detail.push_str(&format!(" {who} could not come."));
        }
        let host = if present.iter().any(|&(j, _)| j == organizer) {
            organizer
        } else {
            celebrant
        };
        let parents = std::iter::once(invitation)
            .chain(present.iter().map(|&(_, e)| e))
            .collect();
        let supper = self.birthday_event(
            host,
            "held",
            Some(celebrant).filter(|&c| c != host),
            venue,
            parents,
            detail,
        );
        self.s.birthdays.party.as_mut().unwrap().held = Some((supper, now));
        for &(j, _) in &present {
            let a = self.edit(j);
            a.emotion = (a.emotion + if j == celebrant { 30 } else { 15 }).min(1000);
            let note = if j == celebrant {
                "my birthday supper".to_string()
            } else {
                format!("#{celebrant}'s birthday supper")
            };
            self.remember(j, supper, note);
            if j != celebrant {
                self.bond_over(j, celebrant, 2);
            }
        }
        // One real gift: the first friend at the table who holds a keepsake
        // the celebrant lacks hands it over. Nobody absent can.
        for &(giver, _) in &present[1..] {
            let item = self.get(giver).keepsakes.keys().copied().find(|&item| {
                self.get(giver).inventory[item].count > 0
                    && self.get(celebrant).inventory[item].count == 0
            });
            if let Some(item) = item
                && self.give_keepsake(giver, celebrant, supper)
            {
                self.s.birthdays.gifts.push(TableGift {
                    receiver: celebrant,
                    giver,
                    item,
                    supper,
                    day: now / 1440,
                });
                break;
            }
        }
    }

    /// The guest takes a free seat at the counter's table and a real serving
    /// from it; with no seat or meal left they stay at the table anyway.
    fn sit_at_birthday(&mut self, i: Id, index: usize) {
        let venue = self.s.birthdays.party.as_ref().unwrap().venue;
        self.birthday_guest(index).sat = true;
        self.edit(i).plan = None;
        self.drop_ask(i);
        self.drop_order(i);
        let k = self.s.data.counter(venue);
        if matches!(
            self.meal_counter_availability(venue),
            Availability::Available
        ) && self.counter_queue(venue).0.is_none()
        {
            let taken: BTreeSet<usize> = self.present[venue]
                .iter()
                .filter_map(|&j| self.get(j).seat)
                .collect();
            let obj = &self.s.data.objects[k];
            if let Some(slot) = (0..obj.slots).find(|s| !taken.contains(s)) {
                let minutes = obj.minutes;
                self.edit(i).seat = Some(slot);
                self.take_serving(k);
                self.seats[k] += 1;
                self.start(i, Eat, venue, minutes);
                return;
            }
        }
        self.start(i, Wait, venue, 30);
    }

    fn stay_for_birthday(&mut self, i: Id, venue: Id, minutes: Minute) {
        self.edit(i).plan = None;
        self.drop_ask(i);
        self.drop_order(i);
        self.start(i, Wait, venue, minutes);
    }

    fn close_birthday(&mut self, actor: Id, detail: &str) {
        let p = self.s.birthdays.party.as_mut().unwrap();
        p.closed = true;
        let (venue, celebrant) = (p.venue, p.celebrant);
        let parents: Vec<u64> = p.invitation.into_iter().chain([p.birthday]).collect();
        self.birthday_event(
            actor,
            "called off",
            Some(celebrant).filter(|&c| c != actor),
            venue,
            parents,
            detail.to_string(),
        );
    }

    fn birthday_guest(&mut self, index: usize) -> &mut PartyGuest {
        &mut self.s.birthdays.party.as_mut().unwrap().guests[index]
    }

    fn birthday_event(
        &mut self,
        actor: Id,
        kind: &str,
        peer: Option<Id>,
        venue: Id,
        parents: Vec<u64>,
        detail: String,
    ) -> u64 {
        let celebrant = self
            .s
            .birthdays
            .party
            .as_ref()
            .map_or(actor, |p| p.celebrant);
        self.log(
            actor,
            "birthday",
            kind,
            peer,
            detail,
            Payload::BirthdayParty { celebrant, venue },
            parents,
        )
    }

    /// Who gave the resident this keepsake at a recent birthday table, and
    /// the supper it was given at, if it has not been shown at home yet.
    pub(crate) fn table_gift(&self, i: Id, item: Id) -> Option<(Id, u64)> {
        self.s
            .birthdays
            .gifts
            .iter()
            .find(|g| g.receiver == i && g.item == item)
            .map(|g| (g.giver, g.supper))
    }

    /// The celebrant showed a housemate the keepsake from their birthday
    /// table: News tells the supper remembered, and the giver is thought of
    /// warmly for it.
    pub(crate) fn show_table_gift(&mut self, i: Id, housemate: Id, item: Id) {
        let Some(n) = self
            .s
            .birthdays
            .gifts
            .iter()
            .position(|g| g.receiver == i && g.item == item)
        else {
            return;
        };
        let g = self.s.birthdays.gifts.remove(n);
        let names = &self.s.data.people;
        let detail = format!(
            "{} showed {} the {} {} gave them at their birthday supper on day {}.",
            names[i].name,
            names[housemate].name,
            self.s.data.items[item].name.to_lowercase(),
            names[g.giver].name,
            g.day
        );
        let home = self.get(i).room;
        self.log(
            i,
            "birthday",
            "remembered",
            Some(housemate),
            detail,
            Payload::BirthdayParty {
                celebrant: i,
                venue: home,
            },
            vec![g.supper],
        );
        self.bond_over(i, g.giver, 1);
    }
}

/// "A", "A and B", "A, B and C".
fn and_list<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two close friends of `i` who live in the same settlement, bonded both ways.
    fn befriend(sim: &mut Sim, i: Id, friends: &[Id]) {
        for &j in friends {
            sim.s.data.people[j].home = sim.s.data.people[i].home;
            for (x, y) in [(i, j), (j, i)] {
                sim.edit(x).bonds.insert(
                    y,
                    Bond {
                        trust: 20,
                        familiar: 10,
                        ..Default::default()
                    },
                );
            }
        }
    }

    #[test]
    fn a_birthday_with_close_friends_nearby_becomes_a_supper_and_others_stay_ordinary() {
        let mut sim = Sim::new(42, VILLAGE);
        let day = 30;
        sim.s.clock.now = day * 1440 + 60;
        let organic: Vec<Id> = (0..VILLAGE)
            .filter(|&i| sim.s.data.people[i].machine.is_none())
            .collect();
        let (cel, a, b) = (organic[0], organic[1], organic[2]);
        for &x in &[cel, a, b] {
            sim.edit(x).ill_until = 0;
            sim.edit(x).bonds.clear();
        }
        // Alone, the birthday is an ordinary day.
        sim.s.birthdays.party = None;
        sim.plan_birthday_supper(cel, day, &[], 1);
        assert!(sim.s.birthdays.party.is_none());
        befriend(&mut sim, cel, &[a, b]);
        let friends = [(a, 20), (b, 20)];
        sim.plan_birthday_supper(cel, day, &friends, 1);
        let p = sim.s.birthdays.party.as_ref().expect("a supper is planned");
        assert_eq!((p.celebrant, p.organizer), (cel, a));
        assert!(sim.s.data.index.counters[p.venue].is_some());
        assert!(
            sim.birthday_table().is_none(),
            "nobody is asked before morning"
        );
        sim.s.clock.now = day * 1440 + INVITE;
        sim.update_birthday();
        let t = sim.birthday_table().expect("the invitation went out");
        assert_eq!(t.expected, vec![cel, a, b]);
        sim.s.validate_inventories(&sim.agents).unwrap();
        sim.s
            .birthdays
            .validate(&sim.s.data, sim.s.clock.now)
            .unwrap();
    }

    #[test]
    fn a_missed_guest_gives_nothing_and_a_guest_at_the_table_gives_a_real_keepsake() {
        let mut sim = Sim::new(42, VILLAGE);
        let day = 30;
        sim.s.clock.now = day * 1440 + 60;
        let organic: Vec<Id> = (0..VILLAGE)
            .filter(|&i| sim.s.data.people[i].machine.is_none())
            .collect();
        let (cel, a, b) = (organic[0], organic[1], organic[2]);
        befriend(&mut sim, cel, &[a, b]);
        let trinket = sim
            .s
            .data
            .items
            .iter()
            .position(|i| i.category == "trinket")
            .unwrap();
        // Both friends hold the same keepsake; the absent one must keep theirs.
        for &x in &[a, b] {
            sim.edit(x).keepsakes.clear();
            sim.edit(x).keepsakes.insert(trinket, 0);
            sim.edit(x).inventory[trinket].count = 1;
            sim.edit(x).ill_until = 0;
        }
        sim.edit(cel).inventory[trinket].count = 0;
        sim.edit(cel).keepsakes.clear();
        sim.edit(cel).ill_until = 0;
        sim.s.birthdays.party = None;
        sim.plan_birthday_supper(cel, day, &[(b, 20), (a, 20)], 1);
        sim.s.clock.now = day * 1440 + INVITE;
        sim.update_birthday();
        // b, the organizer, falls ill and misses it; a and the celebrant come.
        sim.s.clock.now = day * 1440 + SUPPER;
        sim.edit(b).ill_until = sim.s.clock.now + 1440;
        let venue = sim.s.birthdays.party.as_ref().unwrap().venue;
        assert!(!sim.keep_birthday(b));
        // The guest order is the celebrant, then b (the organizer), then a.
        for (index, x) in [(0, cel), (2, a)] {
            let from = sim.get(x).room;
            sim.present[from].retain(|&y| y != x);
            sim.edit(x).room = venue;
            sim.present[venue].insert(x);
            sim.edit(x).act = Wait;
            sim.edit(x).end = sim.s.clock.now;
            sim.edit(x).seat = None;
            let event = sim.birthday_event(x, "arrived", None, venue, vec![], String::new());
            sim.birthday_guest(index).arrived = Some(event);
        }
        sim.update_birthday();
        let t = sim.birthday_table().unwrap();
        assert!(t.held, "the celebrant and a friend sat down");
        assert_eq!(t.missed, vec![b]);
        assert_eq!(sim.get(cel).inventory[trinket].count, 1);
        assert_eq!(
            sim.get(a).inventory[trinket].count,
            0,
            "a gave it at the table"
        );
        assert_eq!(sim.get(b).inventory[trinket].count, 1, "b was never there");
        assert_eq!(sim.table_gift(cel, trinket).map(|g| g.0), Some(a));
        let missed = sim
            .s
            .events
            .iter()
            .find(|e| e.system == "birthday" && e.kind == "missed")
            .expect("the absence is told");
        assert!(missed.detail.contains("ill"), "{}", missed.detail);
        sim.s
            .birthdays
            .validate(&sim.s.data, sim.s.clock.now)
            .unwrap();
    }
}
