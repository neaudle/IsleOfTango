//! Where the delivery bot can charge away from the depot.
//!
//! The kitchen of every yard off the long roads keeps a lead out by its
//! door, and so does the forge in town. A bot nobody there knows gets the
//! kettle socket: it will fill the cell, in the time it takes to regret
//! not having turned round. Once somebody who lives or works at that
//! place has had a reason to thank the bot, the big socket is opened for
//! it and stays open.
//!
//! The same thanks can put a lead out at a door. A household whose
//! thanks the bot has earned hangs one by their own door, unless there
//! is already a lead a short walk away, and that door is then a place
//! the bot can always fill up.
//!
//! The preview owns the post and the driving up to it. This owns which
//! leads there are, which are open, and how fast the cell fills on each.
use super::*;

/// Rooms that keep a lead out for any bot that comes by.
const WORKS: [&str; 5] = ["alder-kitchen", "switch-kitchen", "drift-galley", "light-mess", "bay-forge"];
/// Charge a minute off a kettle socket: a full cell in twenty-five.
const TRICKLE: u32 = CELL / 25;
/// Charge a minute off a socket opened for the bot: a full cell in six.
const OPENED: u32 = CELL / 6;
/// No door lead is hung this close to another lead, in metres.
const NEAR: f64 = 110.;
/// Doors that will keep a lead out at once.
const DOORS: usize = 8;

/// A lead hung by a door for the bot, and whose thanks it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoorLead {
    pub home: Id,
    pub by: Id,
    pub since: Minute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeadKind {
    /// Kept out by a yard or a shop for whatever bot comes by.
    Works,
    /// Hung by somebody's door for this bot.
    Door,
}

/// One place the bot can plug in, other than the depot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lead {
    /// The room whose door it stands by.
    pub place: Id,
    pub kind: LeadKind,
    /// The big socket: somebody here knows the bot.
    pub open: bool,
    /// Whose doing that is.
    pub by: Option<Id>,
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

impl Sim {
    /// Every lead on the island, the yards' first and then the doors, in
    /// an order that does not change as doors are added.
    pub fn rover_leads(&self) -> Vec<Lead> {
        let d = &self.s.data;
        let kit = &self.s.rover_kit;
        let home_town = self.salt_stops().first().map(|s| d.rooms[s.depot].town.clone());
        let mut leads: Vec<Lead> = WORKS
            .iter()
            .filter_map(|key| d.rooms.iter().position(|r| r.key == *key))
            .map(|place| {
                let town = &d.rooms[place].town;
                // Whoever thanked it first and belongs to this place.
                let by = kit.friends.iter().copied().find(|&who| {
                    let p = &d.people[who];
                    d.rooms[p.home].town == *town || d.rooms[p.job].town == *town
                });
                // Its own town has known it all along.
                let open = by.is_some() || home_town.as_ref() == Some(town);
                Lead { place, kind: LeadKind::Works, open, by }
            })
            .collect();
        leads.extend(kit.leads.iter().map(|l| Lead { place: l.home, kind: LeadKind::Door, open: true, by: Some(l.by) }));
        leads
    }

    /// The bot's nose is on the lead at `place`, or has come off whatever
    /// lead it was on.
    pub fn rover_dock(&mut self, place: Option<Id>) -> bool {
        let Some(place) = place else {
            let kit = &mut self.s.rover_kit;
            kit.plugged = false;
            kit.lead = None;
            return true;
        };
        if !self.rover_leads().iter().any(|l| l.place == place) {
            return false;
        }
        let kit = &mut self.s.rover_kit;
        if kit.fitting.is_some() {
            return false;
        }
        kit.plugged = kit.charge < kit.cell();
        kit.lead = Some(place);
        true
    }

    /// A development rig for stills: everyone awake and grown has thanked
    /// the bot, so every yard's socket is open and doors have leads.
    pub fn rover_stage_thanks(&mut self) {
        let grown: Vec<Id> = self.active_residents().filter(|p| p.machine.is_none() && p.born_at.is_none()).map(|p| p.id).collect();
        for who in grown {
            self.rover_befriended(who);
        }
    }

    /// What the lead the bot is on puts into the cell each minute.
    pub(super) fn rover_lead_rate(&self) -> Option<u32> {
        let place = self.s.rover_kit.lead?;
        let lead = self.rover_leads().into_iter().find(|l| l.place == place)?;
        Some(if lead.open { OPENED } else { TRICKLE })
    }

    /// Somebody has thanked the bot. The first time, they speak for it
    /// where they live and work, and may hang a lead by their own door.
    pub(super) fn rover_befriended(&mut self, who: Id) {
        if self.s.rover_kit.friends.contains(&who) {
            return;
        }
        let shut: Vec<Id> = self.rover_leads().iter().filter(|l| !l.open).map(|l| l.place).collect();
        self.s.rover_kit.friends.push(who);
        let name = self.name(who);
        let leads = self.rover_leads();
        for lead in leads.iter().filter(|l| l.open && shut.contains(&l.place)) {
            let place = self.s.data.rooms[lead.place].name.clone();
            let detail = format!(
                "{} opened the big socket on the lead at the {} for the delivery bot. It fills there in minutes now.",
                first(&name),
                place
            );
            let event = self.log(who, "street", "opened a lead for the bot", None, detail, Payload::Bot, vec![]);
            if let Some(e) = self.s.event_mut(event) {
                e.said = vec![Line { who, text: format!("The lead at the {place}. I’ve told them it’s yours to use.") }];
            }
        }
        // A lead by their own door, where there is none near.
        let d = &self.s.data;
        let home = d.people[who].home;
        let room = &d.rooms[home];
        // A door on the ground, that a bot can drive up to.
        if room.outdoor || !room.private || room.z != 0. || room.building == "outside" || self.s.rover_kit.leads.len() >= DOORS {
            return;
        }
        let depot = self.salt_stops().first().map(|s| s.depot);
        let near = leads.iter().map(|l| l.place).chain(depot).any(|other| {
            let o = &d.rooms[other];
            (o.x - room.x).hypot(o.y - room.y) < NEAR
        });
        if near {
            return;
        }
        let now = self.s.clock.now;
        let place = room.name.clone();
        self.s.rover_kit.leads.push(DoorLead { home, by: who, since: now });
        let detail = format!("{} hung a lead by the door of {} for the delivery bot to charge on.", first(&name), place);
        let event = self.log(who, "street", "hung a lead out for the bot", None, detail, Payload::Bot, vec![]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who, text: "There’s a lead by my door now. Use it when you’re short.".into() }];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lead(sim: &Sim, key: &str) -> Lead {
        let place = sim.s.data.rooms.iter().position(|r| r.key == key).unwrap();
        sim.rover_leads().into_iter().find(|l| l.place == place).unwrap()
    }

    #[test]
    fn a_strange_yard_trickles_until_someone_there_has_thanked_the_bot() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        assert!(lead(&sim, "bay-forge").open, "its own town knows it");
        let yard = lead(&sim, "alder-kitchen");
        assert!(!yard.open);
        sim.s.rover_kit.charge = 0;
        assert!(sim.rover_dock(Some(yard.place)));
        sim.update_rover_kit();
        let slow = sim.s.rover_kit.charge;
        assert_eq!(slow, TRICKLE);

        let town = sim.s.data.rooms[yard.place].town.clone();
        let d = &sim.s.data;
        let who = (0..d.people.len())
            .find(|&i| d.people[i].machine.is_none() && (d.rooms[d.people[i].job].town == town || d.rooms[d.people[i].home].town == town))
            .expect("somebody belongs to the road yard");
        sim.rover_befriended(who);
        let yard = lead(&sim, "alder-kitchen");
        assert!(yard.open && yard.by == Some(who));
        sim.update_rover_kit();
        assert_eq!(sim.s.rover_kit.charge, slow + OPENED);
        // Driving off takes it off the lead.
        sim.rover_rolled(20);
        sim.update_rover_kit();
        assert!(!sim.s.rover_kit.plugged && sim.s.rover_kit.lead.is_none());
    }

    #[test]
    fn thanks_hang_a_lead_by_a_door_only_where_none_is_near() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let d = &sim.s.data;
        let depot = sim.salt_stops()[0].depot;
        let far = |i: usize| {
            let (h, o) = (&d.rooms[d.people[i].home], &d.rooms[depot]);
            h.private && !h.outdoor && h.z == 0. && h.building != "outside" && h.town == o.town && (h.x - o.x).hypot(h.y - o.y) > 2. * NEAR
        };
        let who = (0..d.people.len()).find(|&i| d.people[i].machine.is_none() && far(i)).expect("someone lives away from the depot");
        let home = d.people[who].home;
        let mate = (0..d.people.len()).find(|&i| i != who && d.people[i].home == home);
        sim.rover_befriended(who);
        let hung = sim.s.rover_kit.leads.iter().filter(|l| l.home == home).count();
        let near = sim.rover_leads().iter().any(|l| {
            let (a, b) = (&sim.s.data.rooms[l.place], &sim.s.data.rooms[home]);
            l.kind == LeadKind::Works && (a.x - b.x).hypot(a.y - b.y) < NEAR
        });
        assert_eq!(hung, usize::from(!near));
        if let Some(mate) = mate {
            sim.rover_befriended(mate);
            assert_eq!(sim.s.rover_kit.leads.iter().filter(|l| l.home == home).count(), hung, "one lead a door");
        }
        if hung == 1 {
            assert!(sim.rover_dock(Some(home)));
        }
        assert!(!sim.rover_dock(Some(depot)), "the depot's lead is its own");
    }
}
