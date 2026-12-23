//! Shared Hall yard suppers, from calendar feasts to invitations between neighbors.
use super::*;

const INVITE: Minute = 16 * 60 + 30;
const SUPPER: Minute = 18 * 60 + 10;
const LAST_ARRIVAL: Minute = 19 * 60;
const SHARE: usize = 2;
const COHORT: usize = 6;
const BONFIRE_INVITE: Minute = 17 * 60 + 30;
const BONFIRE_GAP: Minute = 6;
const BONFIRE_COHORT: usize = 4;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Potlucks {
    tried_day: Option<Minute>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_bonfire: Option<Minute>,
    /// The feast day whose cookout was called off: the Reach keeps that
    /// evening's feast in the café instead of the Hall yard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    moved_day: Option<Minute>,
    pub(super) gathering: Option<Gathering>,
    /// Dishes a guest ate at supper and has not yet repaid.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) favors: Vec<Favor>,
    /// After a served feast cookout the host goes to see the guest the
    /// evening brought closest, the next day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follow_up: Option<FollowUp>,
    /// A guest who agreed to co-host the next feast cookout with its last host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cohost: Option<Cohost>,
    /// Prepared meals the co-op counter gave to a feast cookout. The counter
    /// cooks that many fewer for its next shift.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drawn: Option<CounterDraw>,
    /// A served feast cookout leaves its ashes, the guests' bowls and the
    /// pulled-apart woodpile in the Hall yard overnight; the host comes back
    /// the next morning to clear it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    aftermath: Option<Aftermath>,
    /// Plates of a dish passed between two residents who both count it as
    /// their favourite. Each one can shape a later bonfire invitation and
    /// what either of them packs for it, until it goes stale.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) shared: Vec<SharedFavorite>,
}

/// A real plate of a dish both residents love, passed at a Hall yard supper.
/// Only a portion that actually changed hands records one: a dish one of
/// them merely likes, a cookout with nothing of it left, or an invitation
/// declined leaves no such memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFavorite {
    pub cook: Id,
    pub diner: Id,
    pub dish: Id,
    /// The "ate" event of the shared plate.
    pub meal: u64,
    pub day: Minute,
}

impl SharedFavorite {
    /// The other one of the pair, if `i` is in it.
    pub fn other(&self, i: Id) -> Option<Id> {
        if self.cook == i {
            Some(self.diner)
        } else if self.diner == i {
            Some(self.cook)
        } else {
            None
        }
    }
}

/// How many days a shared favourite stays a reason to ask someone first.
const SHARED_DAYS: Minute = 14;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Aftermath {
    venue: Id,
    host: Id,
    /// Everyone who sat at the fire, host first. From the second morning any
    /// of them may clear the yard if the host still has not.
    guests: Vec<Id>,
    /// The feast day of the cookout.
    day: Minute,
    /// The "served" event, the cause of the morning's clearing.
    served: u64,
    /// Who is clearing it now, and when they finish.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clearing: Option<(Id, Minute)>,
}

/// The Hall yard the morning after a feast cookout, as Preview shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YardAftermath {
    pub venue: Id,
    pub feast: &'static str,
    /// The resident raking out the ashes and restacking the wood, and the
    /// minutes they started and will finish.
    pub clearing: Option<(Id, Minute, Minute)>,
}

/// How long the morning clearing takes.
const CLEARING: Minute = 25;
/// When the host may clear the yard the day after: from early morning to the
/// end of the hours in which they would call on a guest, so the clearing
/// always comes before that call.
const HOST_CLEARING: std::ops::Range<Minute> = 6 * 60 + 30..19 * 60;
/// When a guest may clear it the following morning if the host never did.
const GUEST_CLEARING: std::ops::Range<Minute> = 6 * 60 + 30..12 * 60;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct FollowUp {
    host: Id,
    guest: Id,
    /// The "ate" event in which the two shared a dish at the cookout.
    cause: u64,
    /// The feast day of the cookout; the follow-up belongs to the day after.
    day: Minute,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Cohost {
    host: Id,
    guest: Id,
    asked: u64,
    day: Minute,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CounterDraw {
    counter: Id,
    portions: usize,
    /// The "volunteered" events that took the portions.
    events: Vec<u64>,
    day: Minute,
    /// The working day whose dawn restock was cut by `portions`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opened: Option<Minute>,
}

/// A guest remembers whose dish they ate at the Hall yard. While it is fresh,
/// a shortage in that cook's stores is theirs to help with.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Favor {
    guest: Id,
    cook: Id,
    dish: Id,
    meal: u64,
    day: Minute,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    basket: Option<Basket>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    bonfire: bool,
}

/// Goods taken from the guest's own stores for the cook's chore.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Basket {
    chore: Id,
    goods: Vec<(Id, usize)>,
    decided: u64,
    /// Nobody answered: the goods go back to the guest's own stores.
    homeward: bool,
}

/// How many days a shared dish stays a reason to help.
const FAVOR_DAYS: Minute = 10;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Gathering {
    day: Minute,
    venue: Id,
    organizer: Id,
    invitation: u64,
    served: Option<Minute>,
    closed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    outage_deadline: Option<Minute>,
    guests: Vec<Guest>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    bonfire: bool,
    /// Guests the host shared a dish with, and the "ate" event of each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    ties: Vec<(Id, u64)>,
    /// The rescue this bonfire was called to thank its helper for
    /// (`thanks.rs`), keyed by the rescue's closing event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    honors: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Guest {
    resident: Id,
    offer: Option<Offer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    empty_arrival: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    declined: bool,
}

impl Guest {
    fn arrival(&self) -> Option<u64> {
        self.offer.and_then(|o| o.arrival).or(self.empty_arrival)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Offer {
    item: Id,
    portions: usize,
    arrival: Option<u64>,
}

impl Potlucks {
    pub(super) fn is_empty(&self) -> bool {
        self.tried_day.is_none()
            && self.last_bonfire.is_none()
            && self.moved_day.is_none()
            && self.gathering.is_none()
            && self.favors.is_empty()
            && self.follow_up.is_none()
            && self.cohost.is_none()
            && self.drawn.is_none()
            && self.aftermath.is_none()
            && self.shared.is_empty()
    }

    /// A host or co-op shift still has something to do about the last cookout.
    pub(super) fn follow_up_due(&self) -> bool {
        self.follow_up.is_some() || self.drawn.is_some() || self.aftermath.is_some()
    }

    pub(super) fn validate(&self, data: &Content, now: Minute) -> Result<(), String> {
        if self.last_bonfire.is_some_and(|day| day > now / 1440) {
            return Err("invalid bonfire day".into());
        }
        if self.favors.iter().any(|f| {
            f.day > now / 1440
                || f.guest == f.cook
                || !data
                    .people
                    .get(f.guest)
                    .is_some_and(|p| p.machine.is_none())
                || !data.people.get(f.cook).is_some_and(|p| p.machine.is_none())
                || !data.items.get(f.dish).is_some_and(|i| i.category == "meal")
                || f.basket.as_ref().is_some_and(|b| {
                    data.chores.get(b.chore).is_none_or(|c| c.kind != "cook")
                        || b.goods.is_empty()
                        || b.goods
                            .iter()
                            .any(|&(item, n)| n == 0 || data.items.get(item).is_none())
                })
        }) {
            return Err("invalid potluck favor".into());
        }
        let resident = |i: Id| data.people.get(i).is_some_and(|p| p.machine.is_none());
        if self.shared.iter().any(|f| {
            f.day > now / 1440
                || f.cook == f.diner
                || !resident(f.cook)
                || !resident(f.diner)
                || !data.items.get(f.dish).is_some_and(|i| i.category == "meal")
        }) {
            return Err("invalid shared favourite".into());
        }
        if self.follow_up.is_some_and(|f| {
            f.day > now / 1440 || f.host == f.guest || !resident(f.host) || !resident(f.guest)
        }) || self
            .cohost
            .is_some_and(|c| c.host == c.guest || !resident(c.host) || !resident(c.guest))
            || self.drawn.as_ref().is_some_and(|d| {
                d.day > now / 1440 || d.portions == 0 || data.objects.get(d.counter).is_none()
            })
            || self.aftermath.as_ref().is_some_and(|a| {
                a.day > now / 1440
                    || a.guests.first() != Some(&a.host)
                    || !a.guests.iter().all(|&i| resident(i))
                    || data.rooms.get(a.venue).is_none()
                    || a.clearing.is_some_and(|(i, _)| !a.guests.contains(&i))
            })
        {
            return Err("invalid cookout follow-up".into());
        }
        if let Some(g) = &self.gathering
            && (g.day > now / 1440
                || !data
                    .rooms
                    .get(g.venue)
                    .is_some_and(|r| r.key == "reach-hall-yard")
                || g.guests.len() < 2
                || g.guests.len() > if g.bonfire { BONFIRE_COHORT } else { COHORT }
                || g.guests.first().map(|x| x.resident) != Some(g.organizer)
                || g.guests.iter().enumerate().any(|(n, guest)| {
                    !data
                        .people
                        .get(guest.resident)
                        .is_some_and(|p| p.machine.is_none())
                        || g.guests[..n]
                            .iter()
                            .any(|other| other.resident == guest.resident)
                        || guest.offer.is_some_and(|o| {
                            o.portions > SHARE
                                || !data.items.get(o.item).is_some_and(|i| i.category == "meal")
                        })
                }))
        {
            return Err("invalid Hall yard potluck".into());
        }
        Ok(())
    }
}

impl Sim {
    /// Favourite dishes the resident has shared a real plate of at the Hall
    /// yard and still keeps in mind, newest first.
    pub fn shared_favorites(&self, i: Id) -> impl Iterator<Item = &SharedFavorite> + '_ {
        let day = self.s.clock.now / 1440;
        self.s
            .potluck
            .shared
            .iter()
            .rev()
            .filter(move |f| f.other(i).is_some() && f.day + SHARED_DAYS > day)
    }

    /// The newest shared favourite between the resident and anyone in `among`.
    fn remembered_plate(&self, i: Id, among: &[Id]) -> Option<SharedFavorite> {
        self.shared_favorites(i)
            .find(|f| f.other(i).is_some_and(|j| among.contains(&j)))
            .copied()
    }

    /// Keep the newest plate per pair, and forget stale ones.
    fn keep_shared_favorite(&mut self, plate: SharedFavorite) {
        let day = plate.day;
        let pair = |f: &SharedFavorite| (f.cook.min(f.diner), f.cook.max(f.diner));
        let key = pair(&plate);
        let shared = &mut self.s.potluck.shared;
        shared.retain(|f| pair(f) != key && f.day + SHARED_DAYS > day);
        shared.push(plate);
    }

    /// Portions in the resident's potluck basket, outside their everyday stock.
    pub fn potluck_portions(&self, i: Id) -> usize {
        self.s
            .potluck
            .gathering
            .as_ref()
            .and_then(|g| g.guests.iter().find(|x| x.resident == i)?.offer)
            .map_or(0, |o| o.portions)
    }

    /// The dish a guest brought and still has portions of, so Preview can
    /// set that meal on the supper table.
    pub fn potluck_dish(&self, i: Id) -> Option<Id> {
        self.s
            .potluck
            .gathering
            .as_ref()
            .and_then(|g| g.guests.iter().find(|x| x.resident == i)?.offer)
            .filter(|o| o.portions > 0)
            .map(|o| o.item)
    }

    /// Places around the shared supper spot, in invitation order.
    pub fn potluck_place(&self, i: Id) -> Option<usize> {
        let g = self.s.potluck.gathering.as_ref()?;
        let a = self.get(i);
        if g.closed || a.room != g.venue || !matches!(a.act, Wait | Eat) {
            return None;
        }
        g.guests
            .iter()
            .position(|x| x.resident == i && x.arrival().is_some())
    }

    /// The fire only burns after the host and guests have started supper.
    pub fn potluck_fire(&self) -> Option<Id> {
        let g = self.s.potluck.gathering.as_ref()?;
        (!g.closed && g.served.is_some()).then_some(g.venue)
    }

    /// The Hall yard still showing last night's feast cookout, and who is
    /// clearing it.
    pub fn yard_aftermath(&self) -> Option<YardAftermath> {
        let a = self.s.potluck.aftermath.as_ref()?;
        Some(YardAftermath {
            venue: a.venue,
            feast: self.feast_name(a.day),
            clearing: a.clearing.map(|(i, until)| (i, until - CLEARING, until)),
        })
    }

    /// The first of the goods a guest is carrying to or from a cook's door
    /// to repay a supper, so Preview can show the basket.
    pub fn favor_basket(&self, i: Id) -> Option<(Id, bool)> {
        self.s
            .potluck
            .favors
            .iter()
            .filter(|f| f.guest == i)
            .find_map(|f| f.basket.as_ref())
            .and_then(|b| Some((b.goods.first()?.0, b.homeward)))
    }

    /// Where a town keeps tonight's feast: its gathering room, unless the
    /// Reach cookout was called off and the host moved the feast into the café.
    pub fn feast_venue(&self, town: Id) -> Id {
        let gather = self.s.data.index.towns[town].gather;
        if self.s.potluck.moved_day == Some(self.s.clock.now / 1440)
            && self.s.data.rooms[gather].key == "reach-hall-yard"
            && let Some(cafe) = self.feast_shelter()
        {
            return cafe;
        }
        gather
    }

    /// The public indoor room a called-off cookout moves into.
    fn feast_shelter(&self) -> Option<Id> {
        self.s.data.rooms.iter().position(|r| r.key == "reach-cafe")
    }

    /// The feast a cookout on this day belongs to.
    fn feast_name(&self, day: Minute) -> &'static str {
        self.festival_on(day)
            .map_or("feast", |which| community::FESTIVALS[which].1)
    }

    /// The host calls the cookout off and tells the Reach where the feast is
    /// kept instead; the Festival provider sends everyone there.
    fn move_feast(&mut self, host: Id, venue: Id, parents: Vec<u64>, reason: &str) {
        let day = self.s.clock.now / 1440;
        let feast = self.feast_name(day);
        let name = self.s.data.people[host].name.clone();
        let detail = match self.feast_shelter() {
            Some(cafe) => {
                self.s.potluck.moved_day = Some(day);
                format!(
                    "{name} called off the {feast} cookout at the Hall yard because {reason}, and moved the feast into {}.",
                    self.s.data.rooms[cafe].name
                )
            }
            None => {
                format!("{name} called off the {feast} cookout at the Hall yard because {reason}.")
            }
        };
        // Told where the feast is now kept, so the news leads there.
        let kept = self.feast_venue(self.s.data.district(venue));
        let event =
            self.potluck_event(host, "postponed", None, kept, None, parents, detail.clone());
        self.remember(host, event, detail);
    }

    pub(super) fn update_potluck(&mut self) {
        let now = self.s.clock.now;
        let day = now / 1440;
        let time = now % 1440;
        self.lapse_thanks();
        if let Some(g) = &self.s.potluck.gathering {
            if g.closed {
                if g.guests
                    .iter()
                    .all(|x| x.offer.is_none_or(|o| o.portions == 0))
                {
                    self.s.potluck.gathering = None;
                }
                return;
            }
            if let Some(deadline) = g.outage_deadline {
                self.update_outage_cookout(deadline);
                return;
            }
            let (venue, organizer, invite, served) = (g.venue, g.organizer, g.invitation, g.served);
            let feast = self.feast_name(g.day);
            let weather = self.weather();
            if g.bonfire && (day != g.day || weather.precip || weather.wind_kmh >= 35) {
                self.close_potluck(
                    "interrupted",
                    "ended the evening bonfire when the weather turned",
                );
            } else if g.bonfire && self.bonfire_duty(organizer) {
                self.close_potluck(
                    "interrupted",
                    "called off the evening bonfire when duty called",
                );
            } else if g.bonfire
                && (g.guests[0].declined
                    || served.is_some() && self.potluck_place(organizer).is_none())
            {
                self.close_potluck("interrupted", "ended the evening bonfire to head home");
            } else if day != g.day || weather.precip || weather.wind_kmh >= 40 {
                if served.is_some() || day != g.day {
                    self.close_potluck(
                        "cleared",
                        &format!("ended the {feast} cookout early when the weather turned"),
                    );
                } else {
                    // The guests carry their dishes home again; the feast goes on indoors.
                    self.s.potluck.gathering.as_mut().unwrap().closed = true;
                    self.move_feast(organizer, venue, vec![invite], "the weather turned");
                }
            } else if g.bonfire && served.is_some_and(|start| now >= start + 35) {
                self.close_potluck("banked", "banked the fire after the evening bonfire");
            } else if !g.bonfire && served.is_some_and(|start| now >= start + 25) {
                self.close_potluck(
                    "cleared",
                    &format!(
                        "banked the fire after the {feast} cookout and left the yard to clear in the morning"
                    ),
                );
            } else if served.is_none() && time >= LAST_ARRIVAL {
                let occasion = if g.bonfire {
                    "evening bonfire".to_string()
                } else {
                    format!("{feast} cookout")
                };
                self.close_potluck(
                    if g.bonfire {
                        "interrupted"
                    } else {
                        "postponed"
                    },
                    &format!("called off the {occasion} when too few neighbors made it"),
                );
            } else if served.is_none() && time >= SUPPER {
                let at: Vec<_> = g
                    .guests
                    .iter()
                    .enumerate()
                    .filter_map(|(index, guest)| {
                        let resident = guest.resident;
                        let a = self.get(resident);
                        let arrival = guest.arrival()?;
                        if g.bonfire
                            && (!matches!(a.act, Wait | Eat) || self.bonfire_duty(resident))
                        {
                            return None;
                        }
                        (a.room == venue && !(a.act == Travel && a.end > now))
                            .then_some((index, resident, arrival))
                    })
                    .collect();
                if at.len() >= 2 && at[0].1 == organizer {
                    self.share_potluck(&at, venue, organizer, invite);
                }
            }
            return;
        }

        // The cookout belongs to the island's own feast days; its notice goes
        // out on the afternoon of the feast.
        if self.festival_on(day) == Some(community::LANTERN_NIGHT) {
            return;
        }
        if self.festival_on(day).is_none() {
            if (BONFIRE_INVITE..BONFIRE_INVITE + 30).contains(&time) {
                // A rescue waiting to be thanked is its own occasion: it does
                // not wait out the gap between ordinary bonfires.
                let ordinary = self
                    .s
                    .potluck
                    .last_bonfire
                    .is_none_or(|last| day >= last + BONFIRE_GAP);
                if ordinary || self.thanks_waiting() {
                    self.propose_bonfire(day, ordinary);
                }
            }
            return;
        }
        if !(INVITE..INVITE + 30).contains(&time) || self.s.potluck.tried_day == Some(day) {
            return;
        }
        self.s.potluck.tried_day = Some(day);
        // A co-host agreed at an earlier feast is for this one only.
        let agreed = self.s.potluck.cohost.take().filter(|c| c.day < day);

        let Some(venue) = self
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-hall-yard")
        else {
            return;
        };
        let counter = self.s.data.index.towns[self.s.data.district(venue)].backup;
        let shop = self.s.data.objects[counter].room;
        // Who is free and near enough to come, before asking what they could bring.
        let free: Vec<_> = self
            .active_residents()
            .map(|p| p.id)
            .filter(|&i| {
                let p = &self.s.data.people[i];
                let a = self.get(i);
                p.machine.is_none()
                    && self.s.data.district(p.home) == self.s.data.district(venue)
                    && self.s.data.district(a.room) == self.s.data.district(venue)
                    && a.ill_until <= now
                    && a.hunger < 320
                    && a.fatigue < 850
                    && self
                        .walk_estimate(i, p.home, venue)
                        .is_some_and(|d| d <= 25)
            })
            .collect();
        let host_of = |people: &[Id]| {
            people
                .iter()
                .copied()
                .max_by_key(|&i| (self.s.data.people[i].social, std::cmp::Reverse(i)))
        };
        let mut neighbors: Vec<_> = free
            .iter()
            .copied()
            .filter(|&i| {
                let p = &self.s.data.people[i];
                let a = self.get(i);
                (self.meals_ready(p.home) > 1 || self.potluck_counter_stock(counter) > 0)
                    && self
                        .walk_estimate(
                            i,
                            a.room,
                            if self.meals_ready(p.home) > 1 {
                                p.home
                            } else {
                                shop
                            },
                        )
                        .is_some_and(|d| d <= 35)
            })
            .collect();
        // The pair who agreed to co-host lead the cookout when both can bring supper.
        let cohost = agreed.filter(|c| {
            neighbors.contains(&c.host)
                && neighbors.contains(&c.guest)
                && self.s.data.people[c.host].home != self.s.data.people[c.guest].home
        });
        let Some(organizer) = cohost.map(|c| c.host).or_else(|| host_of(&neighbors)) else {
            // Nobody can bring a dish: the larders are bare and the co-op
            // counter is down to what it keeps for its own diners.
            if let Some(host) = host_of(&free) {
                self.move_feast(
                    host,
                    venue,
                    vec![],
                    "nobody had supper to spare and the co-op counter was down to its reserve",
                );
            }
            return;
        };
        let home = self.s.data.people[organizer].home;
        neighbors.retain(|&i| self.s.data.people[i].home != home);
        neighbors.sort_by_key(|&i| {
            let bond = self.get(organizer).bonds.get(&i);
            (std::cmp::Reverse(bond.map_or(0, |b| b.trust)), i)
        });
        if let Some(c) = cohost {
            neighbors.retain(|&i| i != c.guest);
            neighbors.insert(0, c.guest);
        }
        if neighbors.is_empty() {
            self.move_feast(
                organizer,
                venue,
                vec![],
                "no other household had supper to spare",
            );
            return;
        }
        let forecast = self.forecast(180);
        if forecast.precip_chance_pct >= 30
            || forecast.wind_peak_kmh >= 40
            || forecast.celsius_low < 8
        {
            let reason = if forecast.precip_chance_pct >= 30 {
                "rain was likely"
            } else if forecast.wind_peak_kmh >= 40 {
                "the wind was too strong for a fire"
            } else {
                "the evening looked too cold"
            };
            self.move_feast(organizer, venue, vec![], reason);
            return;
        }

        self.invite_potluck(
            day,
            venue,
            organizer,
            neighbors,
            false,
            None,
            cohost.map(|c| (c.guest, c.asked)),
        );
    }

    pub(super) fn bonfire_duty(&self, i: Id) -> bool {
        let a = self.get(i);
        self.on_shift(i)
            || a.task.is_some()
            || a.workshop_task.is_some()
            || a.order.is_some()
            || a.plan
                .as_ref()
                .is_some_and(|p| matches!(p.act, Work | Assist | Fetch | Supply | MendBoat))
            || self
                .s
                .boat_assists
                .values()
                .any(|call| call.responder.is_some_and(|(responder, _)| responder == i))
            || self.s.boat_assists.contains_key(&i)
    }

    fn outage_counter(&self) -> Option<Id> {
        self.s
            .data
            .objects
            .iter()
            .position(|o| o.key == "reach-main")
    }

    fn outage_dish(&self, counter: Id) -> Option<Id> {
        // The cold-store ledger removes unsafe carryover before residents choose.
        if self.s.reach_aged.min(self.s.stock[counter]) < SHARE {
            return None;
        }
        self.s.data.objects[counter]
            .resolved_meals
            .iter()
            .copied()
            .find(|&item| {
                self.shelf_life(item).is_some()
                    && !self.s.data.items[item].resolved_ingredients.is_empty()
            })
    }

    pub(super) fn propose_outage_cookout(&mut self, outage: u64, safe_minutes: Minute) {
        let now = self.s.clock.now;
        if self.s.potluck.gathering.is_some()
            || !(16 * 60..21 * 60).contains(&(now % 1440))
            || safe_minutes < 30
        {
            return;
        }
        let Some(counter) = self.outage_counter() else {
            return;
        };
        if self.outage_dish(counter).is_none() {
            return;
        }
        let Some(venue) = self
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-hall-yard")
        else {
            return;
        };
        if self.present[venue].len() + self.reserved[venue] + SHARE
            > self.s.data.rooms[venue].capacity
        {
            return;
        }
        let weather = self.weather();
        let forecast = self.forecast(45);
        if weather.precip
            || weather.wind_kmh >= 35
            || forecast.precip_chance_pct >= 35
            || forecast.wind_peak_kmh >= 35
            || forecast.celsius_low < 8
        {
            return;
        }
        let cafe = self.s.data.objects[counter].room;
        let district = self.s.data.district(venue);
        let locals: Vec<_> = self
            .active_residents()
            .map(|p| p.id)
            .filter(|&i| {
                let p = &self.s.data.people[i];
                let a = self.get(i);
                p.machine.is_none()
                    && self.s.data.district(p.home) == district
                    && a.ill_until <= now
                    && a.hunger < 340
                    && a.fatigue < 800
                    && a.end <= now + 12
                    && !matches!(a.act, Sleep | Travel)
                    && !self.bonfire_duty(i)
                    && self
                        .walk_estimate(i, a.room, venue)
                        .is_some_and(|d| d <= 18)
            })
            .collect();
        for &host in &locals {
            if self
                .walk_estimate(host, self.get(host).room, cafe)
                .zip(self.walk_estimate(host, cafe, venue))
                .is_none_or(|(pickup, delivery)| pickup + delivery > 16)
            {
                continue;
            }
            let home = self.s.data.people[host].home;
            if let Some(&guest) = locals.iter().find(|&&i| self.s.data.people[i].home != home) {
                self.invite_potluck(
                    now / 1440,
                    venue,
                    host,
                    vec![guest],
                    false,
                    Some((outage, now + safe_minutes.min(45))),
                    None,
                );
                return;
            }
        }
    }

    fn update_outage_cookout(&mut self, deadline: Minute) {
        let g = self.s.potluck.gathering.as_ref().unwrap();
        let now = self.s.clock.now;
        let weather = self.weather();
        if let Some(start) = g.served {
            if now >= start + 25 || weather.precip || weather.wind_kmh >= 35 {
                self.close_potluck("cleared", "banked the fire after the outage cookout");
            }
            return;
        }
        if now >= deadline
            || weather.precip
            || weather.wind_kmh >= 35
            || g.guests.iter().any(|guest| guest.declined)
        {
            let packed = g.guests[0].offer.is_some();
            self.potluck_guest(0).offer = None;
            self.close_potluck(
                "interrupted",
                if packed {
                    "called off the outage cookout and discarded the unrefrigerated basket"
                } else {
                    "called off the outage cookout before supper could be shared"
                },
            );
            return;
        }
        let [host, guest] = &g.guests[..] else { return };
        let (Some(packed), Some(arrival)) = (host.offer, guest.arrival()) else {
            return;
        };
        let Some(host_arrival) = packed.arrival else {
            return;
        };
        if self.potluck_place(host.resident).is_none()
            || self.potluck_place(guest.resident).is_none()
        {
            return;
        }
        let (venue, organizer, invite, diner) =
            (g.venue, g.organizer, g.invitation, guest.resident);
        let detail = format!(
            "{} lit the Hall yard fire after the café outage. They and {} ate {} taken from the warming cold store.",
            self.s.data.people[organizer].name,
            self.s.data.people[diner].name,
            self.s.data.items[packed.item].name,
        );
        self.s.potluck.gathering.as_mut().unwrap().served = Some(now);
        let meal = self.potluck_event(
            organizer,
            "served",
            Some(diner),
            venue,
            Some((packed.item, SHARE)),
            vec![invite, host_arrival, arrival],
            detail,
        );
        self.share_dish(0, organizer, diner, venue, meal, "outage cookout");
        // The host eats the other portion without creating a debt to themselves.
        self.potluck_guest(0).offer.as_mut().unwrap().portions -= 1;
        let relief = self.s.data.items[packed.item].hunger;
        self.edit(organizer).hunger = (self.get(organizer).hunger - relief).max(0);
        self.s.stats.item_used += 1;
        self.potluck_event(
            organizer,
            "ate",
            None,
            venue,
            Some((packed.item, 1)),
            vec![meal],
            format!(
                "{} ate their own portion at the outage cookout.",
                self.s.data.people[organizer].name
            ),
        );
        self.start(organizer, Eat, venue, 5);
        self.start(diner, Eat, venue, 5);
    }

    fn propose_bonfire(&mut self, day: Minute, ordinary: bool) {
        let Some(venue) = self
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-hall-yard")
        else {
            return;
        };
        let now = self.s.clock.now;
        let place = &self.s.data.rooms[venue];
        if self.present[venue].len() + self.reserved[venue] + BONFIRE_COHORT > place.capacity
            || self.present[venue].iter().any(|&i| {
                let a = self.get(i);
                a.act == Work && a.end > now
            })
        {
            return;
        }
        let forecast = self.forecast(110);
        if self.weather().precip
            || forecast.precip_chance_pct >= 35
            || forecast.wind_peak_kmh >= 35
            || forecast.celsius_low < 8
        {
            return;
        }

        let district = self.s.data.district(venue);
        let mut locals: Vec<_> = self
            .active_residents()
            .map(|p| p.id)
            .filter(|&i| {
                let p = &self.s.data.people[i];
                let a = self.get(i);
                p.machine.is_none()
                    && self.s.data.district(p.home) == district
                    && self.s.data.district(a.room) == district
                    && a.ill_until <= now
                    && a.hunger < 320
                    && a.fatigue < 800
                    && self
                        .walk_estimate(i, a.room, venue)
                        .is_some_and(|d| d <= 28)
            })
            .collect();
        locals.sort_by_key(|&i| (std::cmp::Reverse(self.s.data.people[i].social), i));
        if self.propose_thanks_bonfire(day, venue, &locals) {
            self.s.potluck.last_bonfire = Some(day);
            return;
        }
        if !ordinary {
            return;
        }
        for &host in &locals {
            let a = self.get(host);
            let home = self.s.data.people[host].home;
            if self.bonfire_duty(host)
                || !matches!(a.act, Wake | Wait | Talk | Personal | Rest)
                || a.end > now + 15
                || self.meals_ready(home) <= 1
                || self
                    .walk_estimate(host, a.room, home)
                    .is_none_or(|d| d > 15)
                || self.walk_estimate(host, home, venue).is_none_or(|d| d > 22)
            {
                continue;
            }
            // A neighbour the host shared a favourite plate with is asked
            // even before trust has built up, and asked first. A quarrel
            // since, or their own wariness of the host, still rules them out.
            let partner = self
                .remembered_plate(host, &locals)
                .and_then(|f| f.other(host))
                .filter(|&j| self.s.data.people[j].home != home);
            let mut neighbors: Vec<_> =
                locals
                    .iter()
                    .copied()
                    .filter(|&i| {
                        self.s.data.people[i].home != home
                            && a.bonds.get(&i).is_some_and(|b| {
                                (Some(i) == partner || b.trust >= 2 && b.familiar >= 2)
                                    && b.feud.is_none()
                                    && b.rift.is_none()
                            })
                            && self.get(i).bonds.get(&host).is_some_and(|b| {
                                b.trust >= 0 && b.feud.is_none() && b.rift.is_none()
                            })
                    })
                    .collect();
            if !neighbors.iter().any(|&i| !self.bonfire_duty(i)) {
                continue;
            }
            neighbors
                .sort_by_key(|i| (Some(*i) != partner, std::cmp::Reverse(a.bonds[i].trust), *i));
            self.s.potluck.last_bonfire = Some(day);
            self.invite_potluck(day, venue, host, neighbors, true, None, None);
            return;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn invite_potluck(
        &mut self,
        day: Minute,
        venue: Id,
        organizer: Id,
        neighbors: Vec<Id>,
        bonfire: bool,
        outage: Option<(u64, Minute)>,
        cohost: Option<(Id, u64)>,
    ) {
        let limit = if bonfire { BONFIRE_COHORT } else { COHORT };
        let guests = self.guest_list(organizer, neighbors, limit);
        // Only the bonfire host's own choice of whom to ask first follows a
        // shared favourite (`propose_bonfire`), so only that invitation says so.
        let remembered = guests
            .get(1)
            .filter(|_| bonfire && outage.is_none())
            .and_then(|g| self.remembered_plate(organizer, &[g.resident]));
        let name = &self.s.data.people[organizer].name;
        let names = guests[1..]
            .iter()
            .filter(|g| cohost.is_none_or(|(c, _)| c != g.resident))
            .map(|g| self.s.data.people[g.resident].name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let detail = if outage.is_some() {
            format!(
                "{name} noticed the café cold store losing power and invited {names} to share the food at the Hall yard before it spoils."
            )
        } else if bonfire {
            let first = remembered.map_or(String::new(), |f| {
                format!(
                    " {name} asked {} first, remembering the {} they both love, shared at the Hall yard on day {}.",
                    self.s.data.people[guests[1].resident].name,
                    self.s.data.items[f.dish].name.to_lowercase(),
                    f.day + 1
                )
            });
            format!(
                "{name} invited {names} to an evening bonfire at the Hall yard around six, with food to share if they had some to spare.{first}"
            )
        } else if let Some((guest, _)) = cohost {
            let feast = self.feast_name(day);
            let together = &self.s.data.people[guest].name;
            if names.is_empty() {
                format!(
                    "{name} and {together} are co-hosting the {feast} cookout at the Hall yard, as they agreed after the last feast."
                )
            } else {
                format!(
                    "{name} and {together} are co-hosting the {feast} cookout at the Hall yard, as they agreed after the last feast, and asked {names} to bring supper."
                )
            }
        } else {
            let feast = self.feast_name(day);
            format!(
                "{name} is hosting the {feast} cookout at the Hall yard and asked {names} to bring supper."
            )
        };
        let invitation = self.potluck_event(
            organizer,
            "invited",
            cohost.map(|(guest, _)| guest),
            venue,
            None,
            outage
                .map(|(event, _)| event)
                .into_iter()
                .chain(cohost.map(|(_, asked)| asked))
                .chain(remembered.map(|f| f.meal))
                .collect(),
            detail,
        );
        self.s.potluck.gathering = Some(Gathering {
            day,
            venue,
            organizer,
            invitation,
            served: None,
            closed: false,
            outage_deadline: outage.map(|(_, deadline)| deadline),
            guests,
            bonfire,
            ties: vec![],
            honors: None,
        });
    }

    /// One household per seat, host first, up to `limit`.
    fn guest_list(&self, organizer: Id, neighbors: Vec<Id>, limit: usize) -> Vec<Guest> {
        let mut guests: Vec<Guest> = vec![];
        for resident in std::iter::once(organizer).chain(neighbors) {
            let home = self.s.data.people[resident].home;
            if guests
                .iter()
                .any(|guest| self.s.data.people[guest.resident].home == home)
            {
                continue;
            }
            guests.push(Guest {
                resident,
                offer: None,
                empty_arrival: None,
                declined: false,
            });
            if guests.len() == limit {
                break;
            }
        }
        guests
    }

    /// An evening bonfire called to thank the helper of a rescue the host
    /// saw. The helper is asked first; the invitation names the rescue as
    /// its cause. Returns the invitation.
    pub(super) fn invite_thanks_bonfire(
        &mut self,
        day: Minute,
        venue: Id,
        host: Id,
        neighbors: Vec<Id>,
        t: &crate::thanks::Thanks,
    ) -> u64 {
        let guests = self.guest_list(host, neighbors, BONFIRE_COHORT);
        let d = &self.s.data;
        let names = guests[1..]
            .iter()
            .map(|g| d.people[g.resident].name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let helper = &d.people[t.helper].name;
        let saw = if host == t.rescued {
            String::new()
        } else {
            " They saw it happen.".to_string()
        };
        let detail = format!(
            "{} invited {names} to an evening bonfire at the Hall yard around six, to thank {helper} for {}.{saw}",
            d.people[host].name,
            self.rescue_phrase(t)
        );
        let invitation = self.potluck_event(
            host,
            "invited",
            Some(t.helper),
            venue,
            None,
            vec![t.act],
            detail,
        );
        self.s.potluck.gathering = Some(Gathering {
            day,
            venue,
            organizer: host,
            invitation,
            served: None,
            closed: false,
            outage_deadline: None,
            guests,
            bonfire: true,
            ties: vec![],
            honors: Some(t.act),
        });
        invitation
    }

    /// Everyone at the fire now: arrived and standing in the venue.
    fn seated_at_fire(&self) -> Vec<Id> {
        let Some(g) = &self.s.potluck.gathering else {
            return vec![];
        };
        g.guests
            .iter()
            .filter(|x| x.arrival().is_some() && self.get(x.resident).room == g.venue)
            .map(|x| x.resident)
            .collect()
    }

    /// Called only when the resident is due for a new decision. The normal
    /// route and room reservations still govern each leg, including the walk home.
    pub(super) fn keep_potluck(&mut self, i: Id) -> bool {
        let g = self.s.potluck.gathering.as_ref().unwrap();
        let Some(index) = g.guests.iter().position(|g| g.resident == i) else {
            return false;
        };
        let (venue, organizer, invite) = (g.venue, g.organizer, g.invitation);
        let home = self.s.data.people[i].home;
        let here = self.get(i).room;
        let now = self.s.clock.now;
        let name = self.s.data.people[i].name.clone();
        let larder = self.larder(home).expect("every household has a larder");
        let offer = g.guests[index].offer;
        let served = g.served.is_some();
        let bonfire = g.bonfire;
        let outage = g.outage_deadline.is_some();
        let arrived = g.guests[index].arrival().is_some();
        let too_late = g
            .outage_deadline
            .map_or(now % 1440 >= LAST_ARRIVAL, |deadline| now >= deadline);
        let closed = g.closed;
        let mut declined = g.guests[index].declined;
        if bonfire || outage {
            let a = self.get(i);
            let worn_out = a.fatigue >= 850 || a.act == Sleep;
            let unwell = a.ill_until > now;
            let hungry = a.hunger >= 340;
            if !closed && !declined && !arrived && (worn_out || unwell) {
                declined = true;
                self.potluck_guest(index).declined = true;
                let reason = if unwell {
                    "was feeling ill"
                } else {
                    "needed rest"
                };
                self.potluck_event(
                    i,
                    "declined",
                    Some(organizer).filter(|&host| host != i),
                    venue,
                    None,
                    vec![invite],
                    if outage {
                        format!("{name} skipped the outage cookout and {reason}.")
                    } else {
                        format!("{name} skipped the evening bonfire and {reason}.")
                    },
                );
            }
            if self.bonfire_duty(i)
                || unwell
                || worn_out
                || (!closed && !declined && !too_late && hungry)
            {
                return false;
            }
        }
        let returning = closed || declined || (!arrived && if bonfire { too_late } else { served });
        if returning {
            let Some(o) = offer.filter(|o| o.portions > 0) else {
                return false;
            };
            if here != home {
                return self.potluck_walk(i, home);
            }
            // Return as much as the larder can hold. Keep any overflow in the
            // resident's basket, ready to put away at their next decision at home.
            let quantity = o
                .portions
                .min(self.s.data.containers[larder].capacity - self.container_load(larder));
            if quantity > 0 {
                self.s.container_inventory[larder][o.item].count += quantity;
                self.potluck_guest(index).offer.as_mut().unwrap().portions -= quantity;
                self.potluck_event(
                    i,
                    "leftovers",
                    None,
                    venue,
                    Some((o.item, quantity)),
                    vec![invite],
                    format!(
                        "{name} brought {quantity} leftover {} of {} home.",
                        if quantity == 1 { "portion" } else { "portions" },
                        self.s.data.items[o.item].name
                    ),
                );
            }
            return false;
        }

        if here != venue && (served && !bonfire || arrived && bonfire) {
            return false;
        }
        // For an informal bonfire only the host must bring supper. A guest
        // can spare a dish from home if there is time to pick it up.
        let pack_from_home =
            self.meals_ready(home) > 1 && (!bonfire || here == home || i == organizer || !served);
        let should_pack = if outage {
            i == organizer
        } else {
            !bonfire || pack_from_home
        };
        let occasion = if outage {
            "outage cookout".into()
        } else if bonfire {
            "evening bonfire".into()
        } else {
            format!("{} cookout", self.feast_name(now / 1440))
        };
        if offer.is_none() && !arrived && should_pack {
            let mut remembered: Option<SharedFavorite> = None;
            let a = self.get(i);
            if a.ill_until > now || a.hunger >= 380 || a.fatigue >= 900 {
                return false;
            }
            let (item, portions, source) = if outage {
                let Some(counter) = self.outage_counter() else {
                    return false;
                };
                let cafe = self.s.data.objects[counter].room;
                if here != cafe {
                    return self.potluck_walk(i, cafe);
                }
                let Some(item) = self.outage_dish(counter) else {
                    return false;
                };
                for _ in 0..SHARE {
                    self.take_serving(counter);
                }
                (item, SHARE, "the warming café cold store")
            } else if pack_from_home {
                if here != home {
                    return self.potluck_walk(i, home);
                }
                // Someone at this supper shares their favourite dish: they
                // reach for it first, if the larder really has it.
                let company: Vec<Id> = self
                    .s
                    .potluck
                    .gathering
                    .as_ref()
                    .unwrap()
                    .guests
                    .iter()
                    .map(|g| g.resident)
                    .filter(|&j| j != i)
                    .collect();
                remembered = self.remembered_plate(i, &company);
                let item = match remembered {
                    Some(f) => self.larder_choice(home, Some(f.dish)),
                    None => self.larder_meal(home),
                }
                .unwrap();
                let portions = SHARE
                    .min(self.meals_ready(home) - 1)
                    .min(self.s.container_inventory[larder][item].count);
                self.s.container_inventory[larder][item].count -= portions;
                (item, portions, "their larder")
            } else {
                // The co-op's existing takeaway counter supplies prepared
                // portions when a household has no spare home cooking.
                let counter = self.s.data.index.towns[self.s.data.district(venue)].backup;
                let shop = self.s.data.objects[counter].room;
                let portions = SHARE.min(self.potluck_counter_stock(counter));
                if portions == 0 {
                    return false;
                }
                if here != shop {
                    return self.potluck_walk(i, shop);
                }
                let Some(item) = self.counter_dish(i, counter) else {
                    return false;
                };
                for _ in 0..portions {
                    self.take_serving(counter);
                }
                (item, portions, "the co-op counter")
            };
            self.potluck_guest(index).offer = Some(Offer {
                item,
                portions,
                arrival: None,
            });
            let why = remembered.map_or(String::new(), |f| {
                let other = &self.s.data.people[f.other(i).unwrap()].name;
                let dish = self.s.data.items[f.dish].name.to_lowercase();
                if f.dish == item {
                    format!(" It is the {dish} {name} and {other} both love.")
                } else if self.fresh_in(larder, f.dish) > 0 {
                    // The larder's own order (a day-old dish first, a burnt
                    // pot passed over) came before the liking.
                    format!(
                        " The {dish} {name} and {other} both love stayed in the larder this time."
                    )
                } else {
                    format!(
                        " There was no {dish}, the dish {name} and {other} both love, left in the larder to bring."
                    )
                }
            });
            let volunteered = self.potluck_event(
                i,
                "volunteered",
                Some(organizer).filter(|&j| j != i),
                venue,
                Some((item, portions)),
                std::iter::once(invite)
                    .chain(remembered.map(|f| f.meal))
                    .collect(),
                format!(
                    "{name} packed {portions} portions of {} from {source} for the {occasion}.{why}",
                    self.s.data.items[item].name
                ),
            );
            if !outage && !bonfire && !pack_from_home {
                self.draw_counter(portions, volunteered);
            }
        }
        let offer = self.potluck_guest(index).offer;
        if bonfire && i == organizer && offer.is_none() {
            return false;
        }
        if here != venue {
            return self.potluck_walk(i, venue);
        }
        if !arrived {
            let detail = match offer {
                Some(o) => format!(
                    "{name} brought {} to the {occasion} at the Hall yard.",
                    self.s.data.items[o.item].name
                ),
                None => format!("{name} joined the {occasion} at the Hall yard."),
            };
            let event = self.potluck_event(
                i,
                "arrived",
                None,
                venue,
                offer.map(|o| (o.item, o.portions)),
                vec![invite],
                detail,
            );
            if let Some(o) = self.potluck_guest(index).offer.as_mut() {
                o.arrival = Some(event);
            } else {
                self.potluck_guest(index).empty_arrival = Some(event);
            }
            if bonfire && served && self.potluck_place(organizer).is_some() {
                self.share_dish(index, i, organizer, venue, event, &occasion);
                if let Some(act) = self.s.potluck.gathering.as_ref().and_then(|g| g.honors) {
                    let seated = self.seated_at_fire();
                    self.raise_a_cup(act, &seated, event);
                }
            }
        }
        self.edit(i).plan = None;
        self.drop_ask(i);
        self.drop_order(i);
        self.start(i, if served { Eat } else { Wait }, here, 5);
        true
    }

    fn potluck_counter_stock(&self, counter: Id) -> usize {
        let room = self.s.data.objects[counter].room;
        let reserve = self.s.data.index.diners[self.s.data.district(room)] / 2;
        self.s.stock[counter].saturating_sub(reserve)
    }

    pub(super) fn potluck_walk(&mut self, i: Id, to: Id) -> bool {
        let a = self.get(i);
        if self.walk_estimate(i, a.room, to).is_none() {
            return false;
        }
        self.run_plan(
            i,
            Plan {
                act: Wait,
                to,
                packed: None,
                peer: None,
                score: 0,
                errand: None,
                chore: None,
                visit: None,
                why: None,
            },
        );
        self.edit(i).plan = None;
        true
    }

    fn potluck_guest(&mut self, index: usize) -> &mut Guest {
        &mut self.s.potluck.gathering.as_mut().unwrap().guests[index]
    }

    fn close_potluck(&mut self, kind: &str, reason: &str) {
        let g = self.s.potluck.gathering.as_mut().unwrap();
        g.closed = true;
        let (organizer, venue, invite, honors) = (g.organizer, g.venue, g.invitation, g.honors);
        let feast = g.served.is_some() && !g.bonfire && g.outage_deadline.is_none();
        let (day, ties) = (g.day, std::mem::take(&mut g.ties));
        let seated: Vec<_> = g
            .guests
            .iter()
            .filter(|x| x.arrival().is_some())
            .map(|x| x.resident)
            .collect();
        // The strongest bond the cookout made is the one the host acts on
        // tomorrow. The latest shared dish with that guest is its cause.
        let host = self.get(organizer);
        let closest = ties
            .iter()
            .max_by_key(|&&(guest, _)| {
                let bond = host.bonds.get(&guest);
                (
                    bond.map_or(0, |b| b.trust),
                    bond.map_or(0, |b| b.familiar),
                    std::cmp::Reverse(guest),
                )
            })
            .copied();
        if feast {
            let served = self
                .s
                .events
                .iter()
                .rev()
                .find(|e| {
                    e.system == "potluck" && e.kind == "served" && e.parents.contains(&invite)
                })
                .map(|e| e.id);
            if let Some(served) = served
                && seated.first() == Some(&organizer)
            {
                self.s.potluck.aftermath = Some(Aftermath {
                    venue,
                    host: organizer,
                    guests: seated,
                    day,
                    served,
                    clearing: None,
                });
            }
        }
        if feast && let Some((guest, cause)) = closest {
            self.s.potluck.follow_up = Some(FollowUp {
                host: organizer,
                guest,
                cause,
                day,
            });
        }
        self.potluck_event(
            organizer,
            kind,
            None,
            venue,
            None,
            vec![invite],
            format!("{} {reason}.", self.s.data.people[organizer].name),
        );
        if let Some(act) = honors {
            self.thanks_missed(act);
        }
    }

    fn share_potluck(&mut self, at: &[(usize, Id, u64)], venue: Id, organizer: Id, invite: u64) {
        let now = self.s.clock.now;
        self.s.potluck.gathering.as_mut().unwrap().served = Some(now);
        let g = self.s.potluck.gathering.as_ref().unwrap();
        let names = &self.s.data.people;
        let host = &names[organizer].name;
        let occasion = if g.bonfire {
            "evening bonfire".into()
        } else {
            format!("{} cookout", self.feast_name(g.day))
        };
        let detail = if g.bonfire {
            let guests = at[1..]
                .iter()
                .map(|&(_, i, _)| names[i].name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let dishes = at
                .iter()
                .filter_map(|&(index, i, _)| {
                    let dish = g.guests[index].offer?;
                    Some(format!(
                        "{}'s {}",
                        names[i].name, self.s.data.items[dish.item].name
                    ))
                })
                .collect::<Vec<_>>()
                .join(" and ");
            format!(
                "{host} lit the evening bonfire at the Hall yard. {guests} joined for {dishes}."
            )
        } else {
            format!(
                "{host} lit the cookout fire and served the {} supper for {} neighbors at the Hall yard.",
                self.feast_name(g.day),
                at.len()
            )
        };
        let meal = self.potluck_event(
            organizer,
            "served",
            None,
            venue,
            None,
            std::iter::once(invite)
                .chain(at.iter().map(|x| x.2))
                .collect(),
            detail,
        );
        // Each household that brought a dish passes one portion to the
        // previous seat. Guests without a dish can still share supper.
        for (n, &(_, diner, _)) in at.iter().enumerate() {
            let (index, cook, _) = at[(n + 1) % at.len()];
            self.share_dish(index, cook, diner, venue, meal, &occasion);
        }
        if let Some(act) = self.s.potluck.gathering.as_ref().and_then(|g| g.honors) {
            let seated: Vec<Id> = at.iter().map(|x| x.1).collect();
            self.raise_a_cup(act, &seated, meal);
        }
    }

    fn share_dish(
        &mut self,
        index: usize,
        cook: Id,
        diner: Id,
        venue: Id,
        meal: u64,
        occasion: &str,
    ) {
        let Some(offer) = self
            .potluck_guest(index)
            .offer
            .as_mut()
            .filter(|o| o.portions > 0)
        else {
            return;
        };
        offer.portions -= 1;
        let item = offer.item;
        // Both must already count this dish as their favourite: a plate one
        // of them merely tolerates is an ordinary supper, not a shared liking.
        let both_love = cook != diner
            && self.favorite_meal(cook) == Some(item)
            && self.favorite_meal(diner) == Some(item);
        let food = self.s.data.items[item].name.clone();
        let relief = self.s.data.items[item].hunger;
        let detail = format!(
            "{} shared {food} with {} at the {occasion}.{}",
            self.s.data.people[cook].name,
            self.s.data.people[diner].name,
            if both_love {
                " It is a favourite of both of them."
            } else {
                ""
            }
        );
        self.edit(diner).hunger = (self.get(diner).hunger - relief).max(0);
        self.s.stats.item_used += 1;
        let event = self.potluck_event(
            diner,
            "ate",
            Some(cook),
            venue,
            Some((item, 1)),
            vec![meal],
            detail,
        );
        if both_love {
            let lower = food.to_lowercase();
            let (c, d) = (
                self.s.data.people[cook].name.clone(),
                self.s.data.people[diner].name.clone(),
            );
            self.remember(
                diner,
                event,
                format!("Shared {c}'s {lower} at the {occasion}; it is both our favourite"),
            );
            self.remember(
                cook,
                event,
                format!("Passed the {lower} to {d} at the {occasion}; it is {d}'s favourite too"),
            );
            for who in [cook, diner] {
                let a = self.edit(who);
                a.emotion = (a.emotion + 15).clamp(-1000, 1000);
            }
            self.keep_shared_favorite(SharedFavorite {
                cook,
                diner,
                dish: item,
                meal: event,
                day: self.s.clock.now / 1440,
            });
        } else {
            self.remember(
                diner,
                event,
                format!("Shared the {occasion} at the Hall yard"),
            );
        }
        self.bond_over(diner, cook, 1);
        self.edit(diner).bonds.get_mut(&cook).unwrap().cause = event;
        self.edit(cook).bonds.get_mut(&diner).unwrap().cause = event;
        self.owe_supper(diner, cook, item, event);
        let g = self.s.potluck.gathering.as_mut().unwrap();
        if !g.bonfire && g.outage_deadline.is_none() {
            let host = g.organizer;
            if cook == host || diner == host {
                g.ties
                    .push((if cook == host { diner } else { cook }, event));
            }
        }
    }

    /// The guest keeps the cook's dish in mind; an older debt to the same
    /// cook is replaced by the newer supper.
    fn owe_supper(&mut self, guest: Id, cook: Id, dish: Id, meal: u64) {
        let day = self.s.clock.now / 1440;
        let bonfire = self.s.potluck.gathering.as_ref().is_some_and(|g| g.bonfire);
        let favors = &mut self.s.potluck.favors;
        favors.retain(|f| !(f.guest == guest && f.cook == cook && f.basket.is_none()));
        favors.push(Favor {
            guest,
            cook,
            dish,
            meal,
            day,
            basket: None,
            bonfire,
        });
    }

    /// Called only when the resident is due for a new decision. A guest who
    /// ate a neighbor's dish at the Hall yard notices that the neighbor's
    /// stores are short for a pot of their own, and brings what is missing
    /// to their door from the guest's own stores.
    pub(super) fn return_potluck_favor(&mut self, i: Id) -> bool {
        let day = self.s.clock.now / 1440;
        self.s
            .potluck
            .favors
            .retain(|f| f.basket.is_some() || f.day + FAVOR_DAYS > day);
        let Some(n) = self.s.potluck.favors.iter().position(|f| f.guest == i) else {
            return false;
        };
        if self.potluck_portions(i) > 0 {
            return false;
        }
        if self.s.potluck.favors[n].basket.is_some() {
            return self.carry_favor(n);
        }
        let f = self.s.potluck.favors[n].clone();
        let Some((chore, goods)) = self.favor_goods(&f) else {
            return false;
        };
        let home = self.s.data.people[i].home;
        if self.get(i).room != home {
            return self.potluck_walk(i, home);
        }
        for &(item, count) in &goods {
            assert!(self.use_stores(home, item, count));
        }
        let people = &self.s.data.people;
        let (guest, cook) = (people[i].name.clone(), people[f.cook].name.clone());
        let listed = goods
            .iter()
            .map(|&(item, count)| {
                format!("{count} {}", self.s.data.items[item].name.to_lowercase())
            })
            .collect::<Vec<_>>()
            .join(" and ");
        let occasion = if f.bonfire {
            "evening bonfire"
        } else {
            "Hall yard supper"
        };
        let detail = format!(
            "{guest} remembered {cook}'s {} at the {occasion} and packed {listed} for {cook}, who was short for {}.",
            self.s.data.items[f.dish].name.to_lowercase(),
            self.s.data.chores[chore].verb,
        );
        let venue = self.favor_venue();
        let decided = self.potluck_event(
            i,
            "favor",
            Some(f.cook),
            venue,
            Some((f.dish, 0)),
            vec![f.meal],
            detail.clone(),
        );
        self.remember(i, decided, detail);
        self.s.potluck.favors[n].basket = Some(Basket {
            chore,
            goods,
            decided,
            homeward: false,
        });
        self.carry_favor(n)
    }

    /// Prepared meals left the co-op counter for tonight's feast cookout.
    fn draw_counter(&mut self, portions: usize, event: u64) {
        let day = self.s.clock.now / 1440;
        let venue = self.s.potluck.gathering.as_ref().unwrap().venue;
        let counter = self.s.data.index.towns[self.s.data.district(venue)].backup;
        match &mut self.s.potluck.drawn {
            Some(d) if d.day == day && d.counter == counter => {
                d.portions += portions;
                d.events.push(event);
            }
            drawn => {
                *drawn = Some(CounterDraw {
                    counter,
                    portions,
                    events: vec![event],
                    day,
                    opened: None,
                })
            }
        }
    }

    /// Called after the dawn restock of `day`. The co-op cooked its feast
    /// portions out of its next working day's batch, so that shift opens
    /// short. Feast days fall before free days, so this is often two dawns on.
    pub(super) fn settle_cookout_draw(&mut self, day: Minute) {
        let Some(d) = &self.s.potluck.drawn else {
            return;
        };
        let (counter, portions) = (d.counter, d.portions);
        match d.opened {
            // Matches `free_day`: the last two days of each week have no shifts.
            None if day > d.day && day % 7 < 5 => {
                self.s.potluck.drawn.as_mut().unwrap().opened = Some(day);
                self.s.stock[counter] = self.s.stock[counter].saturating_sub(portions);
            }
            // Nobody on that shift came to the counter; the shortfall passed unremarked.
            Some(open) if day > open => self.s.potluck.drawn = None,
            _ => {}
        }
    }

    /// Called only when the resident is due for a new decision: the morning
    /// after a cookout the co-op shift notices its counter is short, and the
    /// host goes to see the guest the evening brought closest.
    pub(super) fn follow_cookout(&mut self, i: Id) -> bool {
        self.notice_counter_draw(i);
        self.clear_cookout_yard(i) || self.call_on_guest(i)
    }

    /// The day after a served feast cookout the host walks back to the Hall
    /// yard, rakes out the ashes, takes the plank table's bowls in and
    /// restacks the wood. If the host cannot that day, any guest who sat at
    /// the fire may do it the morning after; after that the yard is left to
    /// weather on its own.
    ///
    /// The host's day runs from early morning to the end of their calling
    /// hours, so the yard comes first whenever the host is free enough to
    /// call on a guest: a late breakfast or a favor run in the morning (the
    /// co-op is often shut the day after a feast) only delays the clearing,
    /// it does not hand the host's chore to a guest.
    fn clear_cookout_yard(&mut self, i: Id) -> bool {
        let Some(y) = self.s.potluck.aftermath.clone() else {
            return false;
        };
        let now = self.s.clock.now;
        let day = now / 1440;
        if let Some((who, until)) = y.clearing {
            if who == i && now >= until {
                // Done: the yard is as it was before the feast.
                self.s.potluck.aftermath = None;
            }
            return false;
        }
        if day > y.day + 2 {
            self.s.potluck.aftermath = None;
            return false;
        }
        let a = self.get(i);
        let time = now % 1440;
        let (mine, hours) = if day == y.day + 1 {
            (i == y.host, HOST_CLEARING)
        } else {
            (y.guests.contains(&i), GUEST_CLEARING)
        };
        if !mine
            || day <= y.day
            || !hours.contains(&time)
            || a.ill_until > now
            || a.hunger >= 300
            || a.fatigue >= 800
            || a.task.is_some()
            || self.on_shift(i)
            || self.potluck_portions(i) > 0
            || self
                .s
                .potluck
                .favors
                .iter()
                .any(|f| f.guest == i && f.basket.is_some())
        {
            return false;
        }
        let here = a.room;
        if here != y.venue {
            if self.walk_estimate(i, here, y.venue).is_none_or(|d| d > 30) {
                return false;
            }
            return self.potluck_walk(i, y.venue);
        }
        let name = self.s.data.people[i].name.clone();
        let feast = self.feast_name(y.day);
        let detail = if i == y.host {
            let when = if time < 12 * 60 {
                "the morning after"
            } else {
                "the day after"
            };
            format!(
                "{name} came back to the Hall yard {when} the {feast} cookout to rake out the ashes, carry the bowls in and restack the wood."
            )
        } else {
            let host = &self.s.data.people[y.host].name;
            format!(
                "{name} cleared the Hall yard two mornings after {host}'s {feast} cookout, raking out the ashes and restacking the wood."
            )
        };
        let event = self.potluck_event(
            i,
            "cleared yard",
            Some(y.host).filter(|&h| h != i),
            y.venue,
            None,
            vec![y.served],
            detail.clone(),
        );
        self.remember(i, event, detail);
        self.s.potluck.aftermath.as_mut().unwrap().clearing = Some((i, now + CLEARING));
        self.edit(i).plan = None;
        self.drop_ask(i);
        self.drop_order(i);
        self.start(i, Wait, here, CLEARING);
        true
    }

    fn notice_counter_draw(&mut self, i: Id) {
        let Some(d) = self.s.potluck.drawn.as_ref().filter(|d| d.opened.is_some()) else {
            return;
        };
        let shop = self.s.data.objects[d.counter].room;
        if self.s.data.people[i].job != shop || self.get(i).room != shop || !self.on_shift(i) {
            return;
        }
        let d = self.s.potluck.drawn.take().unwrap();
        let drawers: Vec<_> = d
            .events
            .iter()
            .filter_map(|&e| self.s.event(e))
            .map(|e| self.s.data.people[e.actor].name.clone())
            .collect();
        let feast = self.feast_name(d.day);
        let detail = format!(
            "{} opened the co-op counter with {} fewer prepared meals than usual: {} went to the {feast} cookout with {}.",
            self.s.data.people[i].name,
            d.portions,
            if d.portions == 1 { "that one" } else { "they" },
            if drawers.is_empty() {
                "the neighbors".to_string()
            } else {
                drawers.join(" and ")
            },
        );
        let event = self.potluck_event(
            i,
            "counter short",
            None,
            shop,
            None,
            d.events.clone(),
            detail.clone(),
        );
        self.remember(i, event, detail);
    }

    /// The host acts on the strongest bond the cookout made. A friend is asked
    /// to co-host the next feast; a newer acquaintance is called on to talk
    /// over the supper they shared.
    fn call_on_guest(&mut self, i: Id) -> bool {
        let Some(f) = self.s.potluck.follow_up else {
            return false;
        };
        let now = self.s.clock.now;
        let day = now / 1440;
        if day > f.day + 1 || self.active_resident(f.guest).is_none() {
            self.s.potluck.follow_up = None;
            return false;
        }
        let a = self.get(i);
        if i != f.host
            || day != f.day + 1
            || !(9 * 60..HOST_CLEARING.end).contains(&(now % 1440))
            || a.ill_until > now
            || a.hunger >= 300
            || a.fatigue >= 800
            || a.task.is_some()
            || self.on_shift(i)
            || self.potluck_portions(i) > 0
        {
            return false;
        }
        let data = &self.s.data;
        let g = self.get(f.guest);
        let their_home = data.people[f.guest].home;
        // At home the guest comes to the door; out in town the host finds
        // them where they are, but not inside somebody else's house.
        let to = if g.room == their_home {
            data.rooms[their_home].parent
        } else if g.act == Travel
            || data.district(g.room) != data.district(their_home)
            || data.people.iter().any(|p| p.home == g.room)
        {
            return false;
        } else {
            g.room
        };
        let here = a.room;
        if here != to {
            if self.walk_estimate(i, here, to).is_none_or(|d| d > 30) {
                return false;
            }
            return self.potluck_walk(i, to);
        }
        let people = &self.s.data.people;
        let (host, guest) = (people[i].name.clone(), people[f.guest].name.clone());
        let feast = self.feast_name(f.day);
        let dish = self
            .s
            .event(f.cause)
            .and_then(|e| match e.payload {
                Payload::Potluck { item: Some(x), .. } => Some(x),
                _ => None,
            })
            .map_or_else(
                || "supper".to_string(),
                |x| self.s.data.items[x].name.to_lowercase(),
            );
        let friends =
            self.friends(i, f.guest) && self.friends(f.guest, i) && self.s.potluck.cohost.is_none();
        let (kind, detail) = if friends {
            let next = self.festival_on(f.day).map_or("next", |w| {
                community::FESTIVALS[(w + 1) % community::LANTERN_NIGHT].1
            });
            (
                "asked to co-host",
                format!(
                    "{host} called on {guest} the day after the {feast} cookout and asked them to co-host the {next} cookout together."
                ),
            )
        } else {
            (
                "called on",
                format!(
                    "{host} called on {guest} the day after the {feast} cookout to talk over the {dish} they shared."
                ),
            )
        };
        let venue = self.favor_venue();
        let event = self.potluck_event(
            i,
            kind,
            Some(f.guest),
            venue,
            None,
            vec![f.cause],
            detail.clone(),
        );
        self.remember(i, event, detail.clone());
        self.remember(f.guest, event, detail);
        self.bond_over(i, f.guest, 1);
        self.edit(i).bonds.get_mut(&f.guest).unwrap().cause = event;
        self.edit(f.guest).bonds.get_mut(&i).unwrap().cause = event;
        if friends {
            self.s.potluck.cohost = Some(Cohost {
                host: i,
                guest: f.guest,
                asked: event,
                day,
            });
        }
        self.s.potluck.follow_up = None;
        self.edit(i).plan = None;
        self.start(i, Wait, here, 15);
        true
    }

    /// What the cook's household lacks for a pot, if the guest can spare it
    /// and keep enough for a pot of their own. The dish they shared comes first.
    fn favor_goods(&self, f: &Favor) -> Option<(Id, Vec<(Id, usize)>)> {
        let data = &self.s.data;
        let (i, now) = (f.guest, self.s.clock.now);
        let a = self.get(i);
        let minute = now % 1440;
        let (home, their_home) = (data.people[i].home, data.people[f.cook].home);
        let doorstep = data.rooms[their_home].parent;
        if (f.bonfire && f.day == now / 1440)
            || a.ill_until > now
            || a.hunger >= 300
            || a.fatigue >= 800
            || a.task.is_some()
            || self.on_shift(i)
            || !(420..1200).contains(&minute)
            || self.meals_ready(their_home) > 1
            || a.bonds.get(&f.cook).is_some_and(|b| b.trust < 0)
            || data.district(a.room) != data.district(their_home)
            || self.walk_estimate(i, a.room, home).is_none_or(|d| d > 20)
            || self.walk_estimate(i, home, doorstep).is_none_or(|d| d > 20)
        {
            return None;
        }
        let mut pots: Vec<_> = (0..data.chores.len())
            .filter(|&k| data.chores[k].kind == "cook" && !data.chores[k].assigned_only)
            .collect();
        pots.sort_by_key(|&k| !data.chores[k].produces.iter().any(|c| c.item_id == f.dish));
        pots.into_iter().find_map(|k| {
            let c = &data.chores[k];
            let short: Vec<_> = c
                .consumes
                .iter()
                .filter_map(|c| {
                    let lack = c
                        .count
                        .saturating_sub(self.stores_of(their_home, c.item_id));
                    (lack > 0).then_some((c.item_id, lack, c.count))
                })
                .collect();
            (!short.is_empty()
                && short
                    .iter()
                    .all(|&(item, lack, keep)| self.stores_of(home, item) >= lack + keep))
            .then(|| {
                (
                    k,
                    short.iter().map(|&(item, lack, _)| (item, lack)).collect(),
                )
            })
        })
    }

    fn favor_venue(&self) -> Id {
        self.s
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-hall-yard")
            .expect("a potluck favor needs the Hall yard")
    }

    /// The packed goods go to the cook's door; whoever of the household is
    /// in takes them. With nobody in they go back home.
    fn carry_favor(&mut self, n: usize) -> bool {
        let f = self.s.potluck.favors[n].clone();
        let b = f.basket.clone().unwrap();
        let i = f.guest;
        let here = self.get(i).room;
        let home = self.s.data.people[i].home;
        let their_home = self.s.data.people[f.cook].home;
        let to = if b.homeward {
            home
        } else {
            self.s.data.rooms[their_home].parent
        };
        if here != to && self.potluck_walk(i, to) {
            return true;
        }
        if b.homeward {
            // Back home, or with no way home left: the goods came out of
            // these stores, so they go back in.
            for &(item, count) in &b.goods {
                self.stow_stores(home, item, count);
            }
            self.s.potluck.favors.remove(n);
            return false;
        }
        let venue = self.favor_venue();
        let (guest, cook) = (
            self.s.data.people[i].name.clone(),
            self.s.data.people[f.cook].name.clone(),
        );
        let answer = self
            .household(their_home)
            .into_iter()
            .find(|&m| self.get(m).room == their_home);
        let Some(m) = answer.filter(|_| here == to) else {
            let why = if here == to {
                "found nobody in at"
            } else {
                "could not get through to"
            };
            self.potluck_event(
                i,
                "favor",
                Some(f.cook),
                venue,
                None,
                vec![b.decided],
                format!("{guest} {why} {cook}'s door and carried the goods home again."),
            );
            self.s.potluck.favors[n].basket.as_mut().unwrap().homeward = true;
            return self.carry_favor(n);
        };
        let mut handed = vec![];
        let mut delivered = vec![];
        let mut kept = vec![];
        for &(item, count) in &b.goods {
            // What does not fit in their stores stays in the guest's basket.
            let (spilled, placed) = self.place_stores(their_home, item, count);
            delivered.extend(
                placed
                    .into_iter()
                    .map(|(container, units)| (container, item, units)),
            );
            if spilled > 0 {
                kept.push((item, spilled));
            }
            if count > spilled {
                handed.push((item, count - spilled));
            }
        }
        let chore = &self.s.data.chores[b.chore];
        let taker = if m == f.cook {
            String::new()
        } else {
            format!(" to {}", self.s.data.people[m].name)
        };
        let listed = handed
            .iter()
            .map(|&(item, count)| {
                format!("{count} {}", self.s.data.items[item].name.to_lowercase())
            })
            .collect::<Vec<_>>();
        let occasion = if f.bonfire {
            "evening bonfire"
        } else {
            "Hall yard supper"
        };
        let detail = format!(
            "{guest} brought {}{taker} at {cook}'s door for {}, returning the favor of {cook}'s {} at the {occasion}.",
            if listed.is_empty() {
                "goods that would not fit in the larder".to_string()
            } else {
                listed.join(" and ")
            },
            chore.verb,
            self.s.data.items[f.dish].name.to_lowercase(),
        );
        let event = self.potluck_event(
            i,
            "returned favor",
            Some(f.cook),
            venue,
            handed.first().copied(),
            vec![b.decided, f.meal],
            detail.clone(),
        );
        let mut source = causes::Cause::new(event, causes::Why::Custody)
            .who(i)
            .place(here);
        source.at = Some(self.s.clock.now);
        for (container, item, units) in delivered {
            if matches!(
                self.s.data.items[item].category.as_str(),
                "grocery" | "meal"
            ) {
                self.record_favor_lot(container, item, units, source);
            } else {
                self.sync_lots(container, self.s.clock.now);
            }
        }
        self.remember(i, event, detail.clone());
        self.remember(f.cook, event, detail);
        self.bond_over(i, f.cook, 2);
        self.edit(i).bonds.get_mut(&f.cook).unwrap().cause = event;
        self.edit(f.cook).bonds.get_mut(&i).unwrap().cause = event;
        if kept.is_empty() {
            self.s.potluck.favors.remove(n);
        } else {
            let basket = self.s.potluck.favors[n].basket.as_mut().unwrap();
            basket.goods = kept;
            basket.homeward = true;
        }
        self.edit(i).plan = None;
        self.start(i, Wait, here, 10);
        true
    }

    fn potluck_event(
        &mut self,
        actor: Id,
        kind: &str,
        peer: Option<Id>,
        venue: Id,
        food: Option<(Id, usize)>,
        parents: Vec<u64>,
        detail: String,
    ) -> u64 {
        self.log(
            actor,
            "potluck",
            kind,
            peer,
            detail,
            Payload::Potluck {
                venue,
                item: food.map(|x| x.0),
                quantity: food.map_or(0, |x| x.1),
            },
            parents,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbors_hold_a_bonfire_on_a_clear_evening_but_not_in_rain() {
        let mut probe = Sim::new(42, VILLAGE);
        let day = 180 * 1440;
        let start = day + BONFIRE_INVITE - 1;
        assert!(probe.festival_on(day / 1440).is_none());
        let venue = crate::tests::room(&probe.s.data, "reach-hall-yard");
        let reach = probe.s.data.district(venue);
        let mut homes = BTreeSet::new();
        let locals: Vec<_> = (0..probe.agents.len())
            .filter(|&i| {
                let p = &probe.s.data.people[i];
                p.machine.is_none()
                    && probe.s.data.district(p.home) == reach
                    && probe
                        .walk_estimate(i, p.home, venue)
                        .is_some_and(|d| d <= 18)
                    && homes.insert(p.home)
            })
            .take(3)
            .collect();
        let [host, guest, late] = locals[..] else {
            panic!("three local households")
        };
        let (mut state, mut agents) = probe.snapshot();
        state.clock.now = start;
        let dish = state.data.item_id("fish-porridge").unwrap();
        for (i, a) in agents.iter_mut().enumerate() {
            let p = &state.data.people[i];
            a.start = start;
            a.end = day + 23 * 60;
            a.hunger = if p.machine.is_some() { 0 } else { 400 };
            a.task = None;
            if locals.contains(&i) {
                let home = p.home;
                a.room = home;
                a.target = home;
                a.act = Wake;
                a.end = if i == late {
                    day + SUPPER + 2
                } else {
                    start + 1
                };
                a.hunger = 50;
                a.fatigue = 0;
                a.bonds.clear();
                let larder = probe.larder(home).unwrap();
                for slot in &mut state.container_inventory[larder] {
                    slot.count = 0;
                }
                if i == host {
                    state.container_inventory[larder][dish].count = 3;
                }
            }
        }
        for i in [guest, late] {
            for (a, b) in [(host, i), (i, host)] {
                agents[a].bonds.insert(
                    b,
                    Bond {
                        trust: 5,
                        familiar: 4,
                        ..Default::default()
                    },
                );
            }
        }
        let mut seed_for = |wet| {
            (0..1000)
                .find(|&seed| {
                    probe.s.seed = seed;
                    probe.s.clock.now = start + 1;
                    if wet {
                        (start + 1..day + BONFIRE_INVITE + 30).all(|t| probe.weather_at(t).precip)
                    } else {
                        let forecast = probe.forecast(110);
                        forecast.precip_chance_pct < 35
                            && forecast.wind_peak_kmh < 35
                            && forecast.celsius_low >= 8
                            && (start + 1..day + SUPPER + 34).all(|t| {
                                let weather = probe.weather_at(t);
                                !weather.precip && weather.wind_kmh < 35
                            })
                    }
                })
                .unwrap()
        };
        let clear = seed_for(false);
        let wet = seed_for(true);
        for seed in [clear, wet] {
            state.seed = seed;
            let mut sim = Sim::restore(state.clone(), agents.clone()).unwrap();
            sim.advance(day + SUPPER + 29);
            assert_eq!(sim.potluck_fire(), (seed == clear).then_some(venue));
            let events = &sim.s.events;
            if seed == wet {
                assert!(!events.iter().any(|e| e.system == "potluck"));
                continue;
            }
            let supper = events
                .iter()
                .find(|e| e.system == "potluck" && e.kind == "served")
                .unwrap();
            assert!(supper.detail.contains(&state.data.people[guest].name));
            assert!(supper.detail.contains("evening bonfire"));
            let late_arrival = events
                .iter()
                .find(|e| e.system == "potluck" && e.kind == "arrived" && e.actor == late)
                .unwrap();
            assert!(late_arrival.time > supper.time);
            assert!(
                sim.s
                    .potluck
                    .favors
                    .iter()
                    .any(|f| (f.guest, f.cook, f.dish) == (guest, host, dish))
            );
            let (saved, residents) = sim.snapshot();
            let mut sim = Sim::restore(saved, residents).unwrap();
            sim.advance(day + 19 * 60 + 20);
            assert!(sim.potluck_fire().is_none());
            assert_eq!(sim.potluck_portions(host), 0);
            assert!(sim.s.events.iter().any(|e| e.actor == host
                && e.system == "potluck"
                && e.kind == "leftovers"
                && matches!(e.payload, Payload::Potluck { item: Some(i), quantity: 1, .. } if i == dish)));
        }
    }

    /// A plate of a dish both residents love is remembered by both; the same
    /// supper with a dish only one of them loves is not. Later, the host asks
    /// the neighbour they shared it with first, even before trust has built
    /// up, and that neighbour packs the dish from real stock; without the
    /// remembered plate the same neighbour is not asked at all.
    #[test]
    fn a_shared_favourite_plate_is_remembered_and_asks_its_partner_first() {
        let mut probe = Sim::new(42, VILLAGE);
        let day = 180 * 1440;
        let start = day + BONFIRE_INVITE - 1;
        let venue = crate::tests::room(&probe.s.data, "reach-hall-yard");
        let reach = probe.s.data.district(venue);
        let mut homes = BTreeSet::new();
        let locals: Vec<_> = (0..probe.agents.len())
            .filter(|&i| {
                let p = &probe.s.data.people[i];
                p.machine.is_none()
                    && probe.s.data.district(p.home) == reach
                    && probe
                        .walk_estimate(i, p.home, venue)
                        .is_some_and(|d| d <= 18)
                    && homes.insert(p.home)
            })
            .take(3)
            .collect();
        let [host, guest, other] = locals[..] else {
            panic!("three local households")
        };
        let (mut state, mut agents) = probe.snapshot();
        state.clock.now = start;
        let dish = state.data.item_id("fish-porridge").unwrap();
        let platter = state.data.item_id("surf-and-turf-platter").unwrap();
        for (i, a) in agents.iter_mut().enumerate() {
            a.start = start;
            a.end = day + 23 * 60;
            a.hunger = if state.data.people[i].machine.is_some() {
                0
            } else {
                400
            };
            a.task = None;
            if locals.contains(&i) {
                let home = state.data.people[i].home;
                state.data.people[i].favorite_meal = None;
                a.learned_favorite = None;
                a.room = home;
                a.target = home;
                a.act = Wake;
                a.end = start + 1;
                a.hunger = 50;
                a.fatigue = 0;
                a.bonds.clear();
                let larder = probe.larder(home).unwrap();
                for slot in &mut state.container_inventory[larder] {
                    slot.count = 0;
                }
                if i == host {
                    state.container_inventory[larder][dish].count = 3;
                }
            }
        }
        state.seed = (0..1000)
            .find(|&seed| {
                probe.s.seed = seed;
                probe.s.clock.now = start + 1;
                let forecast = probe.forecast(110);
                forecast.precip_chance_pct < 35
                    && forecast.wind_peak_kmh < 35
                    && forecast.celsius_low >= 8
                    && (start + 1..day + SUPPER + 34).all(|t| {
                        let weather = probe.weather_at(t);
                        !weather.precip && weather.wind_kmh < 35
                    })
            })
            .unwrap();
        let bond = |trust, familiar| Bond {
            trust,
            familiar,
            ..Default::default()
        };
        let pair = |agents: &mut [Agent], j: Id, b: Bond| {
            agents[host].bonds.insert(j, b.clone());
            agents[j].bonds.insert(host, b);
        };

        // The supper: the host's porridge passes to the guest.
        for loves in [vec![host, guest], vec![guest]] {
            let mut agents = agents.clone();
            pair(&mut agents, guest, bond(5, 4));
            for &i in &loves {
                agents[i].learned_favorite = Some(dish);
            }
            let mut sim = Sim::restore(state.clone(), agents).unwrap();
            sim.advance(day + SUPPER + 29);
            let ate = sim
                .s
                .events
                .iter()
                .find(|e| {
                    e.system == "potluck"
                        && e.kind == "ate"
                        && e.actor == guest
                        && e.peer == Some(host)
                        && matches!(e.payload, Payload::Potluck { item: Some(i), .. } if i == dish)
                })
                .expect("the guest ate the host's porridge");
            let shared: Vec<_> = sim.shared_favorites(guest).copied().collect();
            if loves.len() == 2 {
                assert!(ate.detail.contains("favourite of both"), "{}", ate.detail);
                assert_eq!(
                    shared,
                    vec![SharedFavorite {
                        cook: host,
                        diner: guest,
                        dish,
                        meal: ate.id,
                        day: day / 1440,
                    }]
                );
                assert!(sim.shared_favorites(host).next().is_some());
            } else {
                // Control: only the guest loves it, so it was just supper.
                assert!(!ate.detail.contains("favourite"), "{}", ate.detail);
                assert!(shared.is_empty());
            }
        }

        // A later bonfire: the guest is barely known to the host, a third
        // neighbour is well trusted. The guest keeps both porridge and a
        // fuller platter at home.
        let guest_larder = probe.larder(state.data.people[guest].home).unwrap();
        // The most sociable local offers to host first; keep that the host,
        // since the guest now has dishes and a reason of their own to host.
        let social = state.data.people[host].social;
        for i in [guest, other] {
            let p = &mut state.data.people[i];
            p.social = p.social.min(social.saturating_sub(1));
        }
        state.container_inventory[guest_larder][dish].count = 2;
        state.container_inventory[guest_larder][platter].count = 2;
        let mut agents = agents.clone();
        pair(&mut agents, guest, bond(0, 1));
        pair(&mut agents, other, bond(5, 4));
        let names = &state.data.people;
        for remembered in [false, true] {
            let mut state = state.clone();
            if remembered {
                state.potluck.shared.push(SharedFavorite {
                    cook: host,
                    diner: guest,
                    dish,
                    meal: 1,
                    day: day / 1440 - 3,
                });
            }
            let mut sim = Sim::restore(state, agents.clone()).unwrap();
            if !remembered {
                // Left to itself the guest's larder offers the platter first.
                assert_eq!(
                    sim.larder_meal(sim.s.data.people[guest].home),
                    Some(platter)
                );
            }
            sim.advance(day + SUPPER + 29);
            let invited = sim
                .s
                .events
                .iter()
                .find(|e| e.system == "potluck" && e.kind == "invited")
                .expect("the host invites neighbours to a bonfire");
            assert_eq!(invited.actor, host);
            assert!(invited.detail.contains(&names[other].name));
            if !remembered {
                assert!(!invited.detail.contains(&names[guest].name));
                assert!(!invited.parents.contains(&1));
                continue;
            }
            assert!(
                invited.detail.contains(&format!(
                    "asked {} first, remembering the {}",
                    names[guest].name,
                    sim.s.data.items[dish].name.to_lowercase()
                )),
                "{}",
                invited.detail
            );
            assert!(invited.parents.contains(&1));
            let packed = sim
                .s
                .events
                .iter()
                .find(|e| e.system == "potluck" && e.kind == "volunteered" && e.actor == guest)
                .expect("the guest packs a dish from home");
            assert!(
                matches!(packed.payload, Payload::Potluck { item: Some(i), .. } if i == dish),
                "{}",
                packed.detail
            );
            assert!(packed.detail.contains("both love"), "{}", packed.detail);
            assert!(packed.parents.contains(&1));
        }
    }

    #[test]
    fn feast_cookout_shares_real_dishes_and_wet_or_bare_moves_the_feast_indoors() {
        let mut probe = Sim::new(42, VILLAGE);
        // The Midsummer feast, from the island's own calendar.
        let day = community::FESTIVALS[0].0 * 1440;
        assert!(probe.festival_on(day / 1440).is_some());
        probe.s.clock.now = day + INVITE;
        let mut weather_seed = |wet: bool| {
            (0..1000)
                .find(|&seed| {
                    // The two cases are identical apart from their weather seed.
                    probe.s.seed = seed;
                    let forecast = probe.forecast(180);
                    if wet {
                        forecast.precip_chance_pct >= 60
                    } else {
                        forecast.precip_chance_pct < 30
                            && forecast.wind_peak_kmh < 40
                            && forecast.celsius_low >= 8
                            && probe.weather_at(day + SUPPER).wind_kmh < 40
                    }
                })
                .unwrap()
        };
        let clear = weather_seed(false);
        let wet = weather_seed(true);
        let (mut state, mut agents) = probe.snapshot();
        state.clock.now -= 1;
        let start = state.clock.now;
        let venue = crate::tests::room(&state.data, "reach-hall-yard");
        let mut homes = BTreeSet::new();
        let dishes = ["fish-porridge", "kelp-pottage", "berry-flatbread"]
            .map(|key| state.data.item_id(key).unwrap());
        for (i, a) in agents.iter_mut().enumerate() {
            let p = &state.data.people[i];
            a.start = start;
            a.end = day + 23 * 60;
            a.hunger = if p.machine.is_some() { 0 } else { 400 };
            if homes.len() < dishes.len()
                && p.machine.is_none()
                && state.data.district(p.home) == state.data.district(venue)
                && probe
                    .walk_estimate(i, p.home, venue)
                    .is_some_and(|d| d <= 20)
                && homes.insert(p.home)
            {
                a.room = p.home;
                a.target = p.home;
                a.act = Wake;
                a.hunger = 50;
                a.fatigue = 0;
                a.end = start + 1;
                let item = dishes[homes.len() - 1];
                state.container_inventory[probe.larder(p.home).unwrap()][item].count = 3;
            }
        }

        let reach = state.data.district(venue);
        let cafe = crate::tests::room(&state.data, "reach-cafe");
        let counter = state.data.index.towns[reach].backup;
        // The same clear evening with nothing to bring: larders bare and the
        // co-op counter down to its reserve.
        let mut bare = state.clone();
        for &home in &homes {
            let larder = probe.larder(home).unwrap();
            for (slot, item) in bare.container_inventory[larder]
                .iter_mut()
                .zip(&probe.s.data.items)
            {
                if item.category == "meal" {
                    slot.count = 0;
                }
            }
        }
        bare.stock[counter] = 0;
        for (case, seed) in [("clear", clear), ("wet", wet), ("bare", clear)] {
            let mut state = if case == "bare" {
                bare.clone()
            } else {
                state.clone()
            };
            state.seed = seed;
            let mut sim = Sim::restore(state, agents.clone()).unwrap();
            let count = |sim: &Sim, item: Id| {
                sim.s
                    .container_inventory
                    .iter()
                    .map(|c| c[item].count)
                    .sum::<usize>()
                    + sim
                        .agents
                        .iter()
                        .map(|a| a.inventory[item].count)
                        .sum::<usize>()
            };
            let stocked = if case == "bare" { [0; 3] } else { [3; 3] };
            assert_eq!(dishes.map(|item| count(&sim, item)), stocked);
            sim.advance(day + 17 * 60 + 30);
            // Where the Reach keeps tonight's feast.
            let kept = sim.feast_venue(reach);
            if case == "clear" {
                assert_eq!(kept, venue);
                assert_eq!(dishes.map(|item| count(&sim, item)), [1; 3]);
                assert_eq!(
                    (0..agents.len())
                        .map(|i| sim.potluck_portions(i))
                        .sum::<usize>(),
                    6
                );
                let (saved, residents) = sim.snapshot();
                sim = Sim::restore(saved, residents).unwrap();
            }
            sim.advance(day + 19 * 60 + 30);
            let events: Vec<_> = sim
                .s
                .events
                .iter()
                .filter(|e| e.system == "potluck")
                .collect();
            let quantity = |kind: &str, item: Id| {
                events
                    .iter()
                    .filter_map(|e| match e.payload {
                        Payload::Potluck {
                            item: Some(dish),
                            quantity,
                            ..
                        } if e.kind == kind && dish == item => Some(quantity),
                        _ => None,
                    })
                    .sum::<usize>()
            };
            if case == "clear" {
                let invite = events.iter().find(|e| e.kind == "invited").unwrap();
                assert!(invite.detail.contains("Midsummer feast cookout"));
                assert!(events.iter().any(|e| e.kind == "served" && e.room == venue));
                assert!(events.iter().any(|e| e.kind == "cleared"));
                for item in dishes {
                    assert_eq!(quantity("volunteered", item), 2);
                    assert_eq!(quantity("arrived", item), 2);
                    assert_eq!(quantity("ate", item), 1);
                    assert_eq!(quantity("leftovers", item), 1);
                    assert_eq!(count(&sim, item) + quantity("ate", item), 3);
                }
                // Guests leave owing their cooks, the cookout's lasting thread.
                assert!(
                    !sim.s.potluck.favors.is_empty()
                        || events.iter().any(|e| e.kind == "returned favor"),
                    "guests owe their cooks"
                );
            } else {
                // A different evening, not the same one in other words: the
                // feast moves into the café, no dish leaves a larder and
                // nobody owes a cook anything afterwards.
                assert_eq!(kept, cafe);
                assert_eq!(events.len(), 1);
                assert_eq!(events[0].kind, "postponed");
                let reason = if case == "wet" {
                    "rain was likely"
                } else {
                    "nobody had supper to spare"
                };
                assert!(events[0].detail.contains(reason), "{}", events[0].detail);
                assert!(
                    events[0].detail.contains(&sim.s.data.rooms[cafe].name),
                    "{}",
                    events[0].detail
                );
                // On the wet evening the dishes stay in the larders; on the
                // bare one a hungry household may cook its own supper instead.
                if case == "wet" {
                    assert_eq!(dishes.map(|item| count(&sim, item)), stocked);
                }
                assert!(sim.s.potluck.favors.is_empty());
            }
            assert!((0..agents.len()).all(|i| sim.potluck_portions(i) == 0));
        }
    }

    #[test]
    fn feast_host_follows_up_next_day_and_the_co_op_opens_short_but_not_after_a_wet_feast() {
        let mut probe = Sim::new(42, VILLAGE);
        let day = community::FESTIVALS[0].0 * 1440;
        // Midsummer falls before the island's free days: the co-op's next
        // shift is two dawns later.
        let opens = (day / 1440 + 1..).find(|d| d % 7 < 5).unwrap() * 1440;
        probe.s.clock.now = day + INVITE;
        let mut weather_seed = |wet: bool| {
            (0..1000)
                .find(|&seed| {
                    probe.s.seed = seed;
                    let forecast = probe.forecast(180);
                    if wet {
                        forecast.precip_chance_pct >= 60
                    } else {
                        forecast.precip_chance_pct < 30
                            && forecast.wind_peak_kmh < 40
                            && forecast.celsius_low >= 8
                            && probe.weather_at(day + SUPPER).wind_kmh < 40
                    }
                })
                .unwrap()
        };
        let clear = weather_seed(false);
        let wet = weather_seed(true);
        let (mut state, mut agents) = probe.snapshot();
        state.clock.now -= 1;
        let start = state.clock.now;
        let venue = crate::tests::room(&state.data, "reach-hall-yard");
        let reach = state.data.district(venue);
        let counter = state.data.index.towns[reach].backup;
        let shop = state.data.objects[counter].room;
        let mut homes = vec![];
        let dishes = ["fish-porridge", "kelp-pottage"].map(|key| state.data.item_id(key).unwrap());
        for (i, a) in agents.iter_mut().enumerate() {
            let p = &state.data.people[i];
            a.start = start;
            a.end = day + 23 * 60;
            a.hunger = if p.machine.is_some() { 0 } else { 400 };
            if homes.len() < 3
                && p.machine.is_none()
                && state.data.district(p.home) == reach
                && probe
                    .walk_estimate(i, p.home, venue)
                    .is_some_and(|d| d <= 20)
                && probe
                    .walk_estimate(i, p.home, shop)
                    .is_some_and(|d| d <= 30)
                && !homes.contains(&p.home)
            {
                homes.push(p.home);
                a.room = p.home;
                a.target = p.home;
                a.act = Wake;
                a.hunger = 50;
                a.fatigue = 0;
                a.end = start + 1;
                // Two households cook; the third has nothing spare and
                // fetches its share from the co-op counter.
                let larder = probe.larder(p.home).unwrap();
                for (slot, item) in state.container_inventory[larder]
                    .iter_mut()
                    .zip(&probe.s.data.items)
                {
                    if item.category == "meal" {
                        slot.count = 0;
                    }
                }
                if let Some(&dish) = dishes.get(homes.len() - 1) {
                    state.container_inventory[larder][dish].count = 3;
                }
            }
        }
        assert_eq!(homes.len(), 3);
        let followed = |e: &Event| matches!(e.kind.as_str(), "called on" | "asked to co-host");
        for (case, seed) in [("clear", clear), ("wet", wet)] {
            let mut state = state.clone();
            state.seed = seed;
            let mut sim = Sim::restore(state, agents.clone()).unwrap();
            sim.event_capture = Some(crate::events::EventCapture {
                filter: |e| e.system == "potluck",
                captured: Vec::new(),
                last: sim.s.stats.events,
            });
            sim.advance(opens + 1);
            // Just after the restock: nobody has bought supper here yet.
            let full = sim.s.stock[counter];
            sim.advance(opens + 15 * 60);
            let events = sim.event_capture.take().unwrap().captured;
            let find = |id: u64| events.iter().find(|e| e.id == id);
            if case == "wet" {
                // The same households and day with rain forecast: the feast
                // moves indoors, the host makes no next-day call and the
                // co-op opens with its usual batch.
                assert!(events.iter().any(|e| e.kind == "postponed"));
                assert!(!events.iter().any(|e| e.kind == "served"));
                assert!(!events.iter().any(|e| followed(e)));
                assert!(!events.iter().any(|e| e.kind == "counter short"));
                assert!(!events.iter().any(|e| e.kind == "cleared yard"));
                assert!(sim.s.potluck.cohost.is_none());
                assert!(sim.yard_aftermath().is_none());
                continue;
            }
            let served = events.iter().find(|e| e.kind == "served").unwrap();
            let host = served.actor;
            let drawn: usize = events
                .iter()
                .filter(|e| e.kind == "volunteered" && e.detail.contains("co-op counter"))
                .map(|e| match e.payload {
                    Payload::Potluck { quantity, .. } => quantity,
                    _ => 0,
                })
                .sum();
            assert!(drawn > 0, "one household took its dish from the co-op");
            // The host's next-day choice, traced back through the shared
            // dish to the cookout supper.
            let next = events
                .iter()
                .find(|&e| followed(e))
                .expect("the host followed up the day after");
            assert_eq!(next.actor, host);
            assert_eq!(next.time / 1440, day / 1440 + 1, "{}", next.detail);
            let ate = find(next.parents[0]).unwrap();
            assert_eq!(ate.kind, "ate");
            assert!(ate.actor == host || ate.peer == Some(host));
            assert_eq!(
                next.peer,
                Some(if ate.actor == host {
                    ate.peer.unwrap()
                } else {
                    ate.actor
                })
            );
            assert!(ate.parents.contains(&served.id));
            if next.kind == "asked to co-host" {
                assert!(next.detail.contains("Harvest supper"), "{}", next.detail);
                assert!(sim.s.potluck.cohost.is_some());
            }
            // The yard kept the cookout's ashes overnight; the host came
            // back the next day, before calling on anyone, to clear it, even
            // when a breakfast hunt kept them busy all morning.
            let cleared = events
                .iter()
                .find(|e| e.kind == "cleared yard")
                .expect("the host cleared the Hall yard the morning after");
            assert_eq!(cleared.actor, host);
            assert_eq!(cleared.room, venue);
            assert_eq!(cleared.time / 1440, day / 1440 + 1, "{}", cleared.detail);
            assert!(cleared.parents.contains(&served.id));
            assert!(cleared.time < next.time);
            assert!(sim.yard_aftermath().is_none());
            // The co-op's next shift opened short by what the feast took.
            let short = events
                .iter()
                .find(|e| e.kind == "counter short")
                .expect("the co-op shift noticed its counter short");
            assert!(short.time >= opens, "{}", short.detail);
            assert!(
                short.detail.contains(&drawn.to_string()),
                "{}",
                short.detail
            );
            assert!(
                short
                    .parents
                    .iter()
                    .any(|&p| find(p).is_some_and(|v| v.kind == "volunteered"))
            );
            let usual = sim.s.data.objects[counter].supply * sim.agents.len();
            assert_eq!(full + drawn, usual);
        }
    }

    #[test]
    fn supper_guest_brings_the_cook_what_their_pot_lacks() {
        let probe = Sim::new(42, VILLAGE);
        let (mut state, mut agents) = probe.snapshot();
        // A free morning, so nobody is kept at work.
        let day = 96 * 1440;
        state.clock.now = day + 10 * 60 - 1;
        let start = state.clock.now;
        let venue = crate::tests::room(&state.data, "reach-hall-yard");
        let local = state.data.district(venue);
        let item = |key: &str| state.data.item_id(key).unwrap();
        let (kelp, salt, wood, pottage) = (
            item("dried-kelp"),
            item("coarse-salt"),
            item("stove-wood"),
            item("kelp-pottage"),
        );
        let residents: Vec<_> = (0..agents.len())
            .filter(|&i| {
                let p = &state.data.people[i];
                p.machine.is_none() && state.data.district(p.home) == local
            })
            .collect();
        let (guest, cook) = residents
            .iter()
            .flat_map(|&g| residents.iter().map(move |&c| (g, c)))
            .find(|&(g, c)| {
                let (gh, ch) = (state.data.people[g].home, state.data.people[c].home);
                gh != ch
                    && probe
                        .walk_estimate(g, gh, state.data.rooms[ch].parent)
                        .is_some_and(|d| d <= 15)
            })
            .unwrap();
        let (gh, ch) = (state.data.people[guest].home, state.data.people[cook].home);
        for (i, a) in agents.iter_mut().enumerate() {
            a.start = start;
            a.end = day + 23 * 60;
            a.hunger = 0;
            a.task = None;
            if i == guest || i == cook {
                let home = state.data.people[i].home;
                a.room = home;
                a.target = home;
                a.act = if i == guest { Wake } else { Personal };
                a.fatigue = 0;
                a.hunger = 40;
                a.bonds.remove(&if i == guest { cook } else { guest });
            }
            if i == guest {
                a.end = start + 1;
            }
        }
        for c in [
            probe.larder(ch),
            probe.cupboard(ch),
            probe.larder(gh),
            probe.cupboard(gh),
        ]
        .into_iter()
        .flatten()
        {
            for x in state.container_inventory[c].iter_mut() {
                x.count = 0;
            }
        }
        let larder = |home| probe.larder(home).unwrap();
        for (home, goods) in [(ch, [(salt, 2), (wood, 2)]), (gh, [(kelp, 3), (salt, 2)])] {
            for (it, n) in goods {
                state.container_inventory[larder(home)][it].count = n;
            }
        }
        state.container_inventory[larder(gh)][wood].count = 2;

        for shared in [true, false] {
            let mut sim = Sim::restore(state.clone(), agents.clone()).unwrap();
            if shared {
                // The supper the guest remembers: one portion of the cook's pottage.
                sim.s.clock.now = start - 3 * 1440;
                let names = &sim.s.data.people;
                let detail = format!(
                    "{} shared Kelp pottage with {} over supper.",
                    names[cook].name, names[guest].name
                );
                let meal = sim.potluck_event(
                    guest,
                    "ate",
                    Some(cook),
                    venue,
                    Some((pottage, 1)),
                    vec![],
                    detail,
                );
                sim.owe_supper(guest, cook, pottage, meal);
                sim.s.clock.now = start;
                let (saved, residents) = sim.snapshot();
                sim = Sim::restore(saved, residents).unwrap();
            }
            sim.advance(day + 12 * 60);
            let favors: Vec<_> = sim
                .s
                .events
                .iter()
                .filter(|e| e.system == "potluck" && e.actor == guest)
                .collect();
            if !shared {
                assert!(favors.is_empty());
                assert_eq!(sim.stores_of(ch, kelp), 0);
                continue;
            }
            let meal = sim.s.events.iter().find(|e| e.kind == "ate").unwrap().id;
            let decided = favors.iter().find(|e| e.kind == "favor").unwrap();
            assert!(decided.parents.contains(&meal));
            let returned = favors.iter().find(|e| e.kind == "returned favor").unwrap();
            assert_eq!(returned.peer, Some(cook));
            assert!(returned.parents.contains(&decided.id) && returned.parents.contains(&meal));
            // Told at the cook's door, where the observer finds the guest.
            assert_eq!(returned.room, sim.s.data.rooms[ch].parent);
            let names = &sim.s.data.people;
            for text in [
                names[guest].name.as_str(),
                names[cook].name.as_str(),
                "cooking kelp pottage",
                "Hall yard supper",
            ] {
                assert!(returned.detail.contains(text), "{}", returned.detail);
            }
            // The cook stays busy at home all morning, so the delivered kelp
            // is still in their stores; the guest kept enough for a pot.
            assert_eq!(sim.stores_of(ch, kelp), 1);
            assert!(sim.stores_of(gh, kelp) <= 2);
            assert!(sim.s.potluck.favors.is_empty());
            assert!(sim.get(guest).bonds[&cook].trust >= 2);
            let returned_id = returned.id;
            let guest_name = names[guest].name.clone();
            let recipe = sim
                .s
                .data
                .chores
                .iter()
                .position(|chore| {
                    chore.kind == "cook" && chore.produces.iter().any(|out| out.item_id == pottage)
                })
                .unwrap();
            let (saved, residents) = sim.snapshot();
            for use_gift in [true, false] {
                let mut kitchen = Sim::restore(saved.clone(), residents.clone()).unwrap();
                if !use_gift {
                    assert!(kitchen.use_stores(ch, kelp, 1));
                    assert_eq!(kitchen.stow_stores(ch, kelp, 1), 0);
                }
                let pot_item = kitchen.s.data.item_id("cooking-pot").unwrap();
                let cupboard = kitchen.cupboard(ch).unwrap();
                let uses = kitchen.s.data.items[pot_item].uses as i32;
                crate::tests::hang(&mut kitchen, cupboard, pot_item, uses);
                kitchen.begin_chore(
                    cook,
                    Plan {
                        act: Personal,
                        to: ch,
                        peer: None,
                        score: 0,
                        packed: None,
                        visit: None,
                        errand: None,
                        chore: Some(recipe),
                        why: None,
                    },
                );
                let task = kitchen
                    .get(cook)
                    .task
                    .as_ref()
                    .expect("pottage on the stove");
                let pot = kitchen.s.event(task.cause).unwrap();
                assert_eq!(pot.parents.contains(&returned_id), use_gift);
                assert_eq!(pot.detail.contains(&guest_name), use_gift);
                assert_eq!(kitchen.stores_of(ch, kelp), 0);
            }
        }
    }
}
