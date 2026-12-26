//! Storms and cold snaps: the weather that ties the village together.
//!
//! Spells follow the seed and clock. Residents keep their own intentions
//! to visit afterwards. The day before a spell the village
//! hears the forecast and prepares; when it breaks it tears at roads and
//! trails, keeps people in, sickens the ones caught out, and the neighbours
//! take in and look after whoever is least able to ride it out alone.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellKind {
    Gale,
    ColdSnap,
}

/// One spell of hard weather.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spell {
    pub kind: SpellKind,
    pub starts: Minute,
    pub ends: Minute,
    /// 1 (a blow) to 3 (the one they talk about for years).
    pub severity: i32,
}

impl Spell {
    pub fn name(&self) -> &'static str {
        match self.kind {
            SpellKind::Gale => "storm",
            SpellKind::ColdSnap => "cold snap",
        }
    }
    pub fn active(&self, now: Minute) -> bool {
        (self.starts..self.ends).contains(&now)
    }
}

/// Spells are dealt one to a four-day window, and most windows get none.
const WINDOW: u64 = 4;

/// The spell dealt to a window, if any.
pub fn spell_in(seed: u64, window: u64) -> Option<Spell> {
    let d = draw(seed, 8901, window);
    if d % 100 >= 38 {
        return None;
    }
    let day = window * WINDOW + (d / 100) % WINDOW;
    let season = day % 365;
    let cold = !(90..275).contains(&season) && (d / 1000) % 3 != 0;
    let starts = day * 1440 + 120 + (d / 7919) % 600;
    let severity = 1 + ((d / 104729) % 6 / 2) as i32 % 3;
    let hours = if cold {
        30 + (d / 31) % 30
    } else {
        8 + (d / 31) % 14
    };
    Some(Spell {
        kind: if cold {
            SpellKind::ColdSnap
        } else {
            SpellKind::Gale
        },
        starts,
        ends: starts + hours * 60,
        severity,
    })
}

/// The earliest day a spell whose aftermath falls on `day` can have started:
/// the longest spell blows for under three days and ends the day before.
fn aftermath_from(day: u64) -> u64 {
    day.saturating_sub(4)
}

/// The spells whose aftermath is counted at the dawn of `day`: those that
/// ended during the day before. A long cold snap can overlap the next spell,
/// so there can be two.
fn spells_ended_before(seed: u64, day: u64) -> Vec<Spell> {
    let dawn = day * 1440;
    (aftermath_from(day) / WINDOW..=day / WINDOW)
        .filter_map(|w| spell_in(seed, w))
        .filter(|s| s.ends < dawn && s.ends >= dawn.saturating_sub(1440))
        .collect()
}

#[cfg(test)]
mod aftermath_tests {
    use super::*;

    /// Every spell is cleared up after exactly once, at the first dawn after
    /// it ended, including cold snaps that end in a later window.
    #[test]
    fn every_spell_has_one_aftermath_after_it_ends() {
        for seed in [1, 3, 7, 42, 99, 2024] {
            let mut seen = 0;
            for w in 0..200 {
                let Some(sp) = spell_in(seed, w) else {
                    continue;
                };
                let days: Vec<u64> = (0..w * WINDOW + 10)
                    .filter(|&d| spells_ended_before(seed, d).contains(&sp))
                    .collect();
                assert_eq!(days, vec![sp.ends / 1440 + 1], "seed {seed} {sp:?}");
                seen += 1;
            }
            assert!(seen > 0);
        }
    }
}

/// Severe coastal spells that can affect the current day's planning.
pub(super) fn nearby_gales(seed: u64, now: Minute) -> impl Iterator<Item = Spell> {
    let w = now / 1440 / WINDOW;
    [w.checked_sub(1), Some(w), Some(w + 1)]
        .into_iter()
        .flatten()
        .filter_map(move |w| spell_in(seed, w))
        .filter(|s| s.kind == SpellKind::Gale && s.severity == 3)
}

/// The spell blowing at this minute.
pub fn spell_at(seed: u64, now: Minute) -> Option<Spell> {
    let w = now / 1440 / WINDOW;
    [w.saturating_sub(1), w]
        .into_iter()
        .filter_map(|w| spell_in(seed, w))
        .find(|s| s.active(now))
}

/// The next spell due to break within `ahead` minutes, not yet begun.
pub fn spell_ahead(seed: u64, now: Minute, ahead: Minute) -> Option<Spell> {
    let w = now / 1440 / WINDOW;
    [w, w + 1]
        .into_iter()
        .filter_map(|w| spell_in(seed, w))
        .find(|s| s.starts > now && s.starts <= now + ahead)
}

pub(super) fn storm_hits_street(seed: u64, spell: Spell, street: usize) -> bool {
    draw(seed, 8906 + street, spell.starts / 1440) % 100 < 25 + 20 * spell.severity as u64
}

impl Sim {
    /// The hard weather on now, for anyone drawing or reporting it.
    pub fn spell(&self) -> Option<Spell> {
        spell_at(self.s.seed, self.s.clock.now)
    }

    fn weather_folk(&self) -> Vec<Id> {
        self.active_residents()
            .map(|p| p.id)
            .filter(|&i| self.s.data.people[i].machine.is_none())
            .collect()
    }

    /// Whether this resident is one the village would look in on.
    pub(crate) fn vulnerable(&self, i: Id) -> bool {
        let p = &self.s.data.people[i];
        p.age >= 65 || p.age < 12 || self.get(i).ill_until > self.s.clock.now
    }

    /// Once a day, as `day` begins: the forecast is heard and acted on, and a
    /// spell breaking today does its damage and draws the village together.
    pub(crate) fn storm_day(&mut self, day: u64) {
        let seed = self.s.seed;
        let folk = self.weather_folk();
        if folk.is_empty() {
            return;
        }
        for &i in &folk {
            if self.get(i).storm_call.as_ref().is_some_and(|c| c.until <= self.s.clock.now) {
                self.edit(i).storm_call = None;
            }
        }
        // The forecast for tomorrow: heard today, prepared for today.
        if let Some(sp) = [day / WINDOW, (day + 1) / WINDOW]
            .into_iter()
            .filter_map(|w| spell_in(seed, w))
            .find(|s| s.starts / 1440 == day + 1)
        {
            self.hear_forecast(day, sp, &folk);
        }
        // The spell that breaks today.
        if let Some(sp) = spell_in(seed, day / WINDOW).filter(|s| s.starts / 1440 == day) {
            self.spell_breaks(day, sp, &folk);
        }
        // The morning after: count the cost and set about mending. Once, at
        // the first dawn after the spell has ended. A cold snap can blow for
        // up to 60 hours, so it may have started in an earlier window than
        // the day it ends in.
        for sp in spells_ended_before(seed, day) {
            self.spell_aftermath(day, sp, &folk);
        }
    }

    fn hear_forecast(&mut self, day: u64, sp: Spell, folk: &[Id]) {
        let seed = self.s.seed;
        let what = Payload::Weather {
            spell: sp.kind,
            severity: sp.severity,
            starts: sp.starts,
            ends: sp.ends,
        };
        let herald = folk[(draw(seed, 8902, day) % folk.len() as u64) as usize];
        let root = self.log(
            herald,
            "weather",
            "forecast",
            None,
            format!(
                "{} brings word of a {} due tomorrow (force {})",
                self.s.data.people[herald].name,
                sp.name(),
                sp.severity,
            ),
            what.clone(),
            vec![],
        );
        for &i in folk {
            if i == herald || self.is_child(i) {
                continue;
            }
            let d = draw(seed, 8903 + i, day);
            // Word does not reach everyone; a bad one travels further.
            if d % 100 >= 55 + 15 * sp.severity as u64 {
                continue;
            }
            let p = &self.s.data.people[i];
            let name = p.name.clone();
            let role = p.role.to_lowercase();
            let seafarer = ["ferry", "fish", "boat", "sail", "harbour", "harbor", "dock"]
                .iter()
                .any(|w| role.contains(w));
            let ward = folk
                .iter()
                .copied()
                .filter(|&j| j != i && self.vulnerable(j))
                .min_by_key(|&j| draw(seed, 8904 + i * 131 + j, day));
            let (kind, peer, detail) = if seafarer && sp.kind == SpellKind::Gale {
                (
                    "secure",
                    None,
                    format!(
                        "{name} hauls the boats up and doubles the lines before the {}",
                        sp.name()
                    ),
                )
            } else if let Some(j) = ward.filter(|_| d / 100 % 3 == 0) {
                let other = self.s.data.people[j].name.clone();
                (
                    "check_on",
                    Some(j),
                    format!("{name} looks in on {other} ahead of the {}", sp.name()),
                )
            } else if d / 100 % 3 == 1 {
                (
                    "stock_up",
                    None,
                    format!("{name} lays in food and fuel against the {}", sp.name()),
                )
            } else {
                (
                    "batten",
                    None,
                    format!("{name} shutters the house against the {}", sp.name()),
                )
            };
            let event = self.log(i, "weather", kind, peer, detail, what.clone(), vec![root]);
            if let Some(j) = peer {
                self.fabric_owe(j, i, 2);
            }
            self.edit(i).storm_ready = sp.starts;
            if let Some(j) = peer {
                // Being looked in on is itself a comfort, and readies them too.
                let a = self.edit(j);
                a.strain = (a.strain - 30).max(0);
                a.storm_ready = sp.starts;
                self.remember(
                    j,
                    event,
                    format!("{name} looked in on me before the {}", sp.name()),
                );
            }
        }
    }

    fn spell_breaks(&mut self, day: u64, sp: Spell, folk: &[Id]) {
        let seed = self.s.seed;
        let what = Payload::Weather {
            spell: sp.kind,
            severity: sp.severity,
            starts: sp.starts,
            ends: sp.ends,
        };
        let witness = folk[(draw(seed, 8905, day) % folk.len() as u64) as usize];
        // Roads wash out and trails are scoured; the mending is work for the
        // workshop's road gang in the days after.
        let mut roads = 0;
        let mut trails = 0;
        let n = self.s.data.streets().len();
        for k in 0..n {
            let road = self.s.data.streets()[k].road;
            let hit = storm_hits_street(seed, sp, k);
            let Some(s) = self.s.surfaces.get_mut(k) else {
                continue;
            };
            if !hit {
                continue;
            }
            if road {
                let wear = match sp.kind {
                    SpellKind::Gale => 12 * sp.severity,
                    SpellKind::ColdSnap => 5 * sp.severity,
                } as u8;
                s.wear = s.wear.saturating_add(wear).min(100);
                roads += 1;
            } else if sp.kind == SpellKind::Gale {
                s.tread = s.tread.saturating_sub(15 * sp.severity as u8);
                trails += 1;
            }
        }
        let root = self.log(
            witness,
            "weather",
            "damage",
            None,
            format!(
                "The {} breaks (force {}): {roads} stretches of road and {trails} of trail are torn up",
                sp.name(),
                sp.severity
            ),
            what.clone(),
            vec![],
        );
        // Boats at their moorings are battered, far less if someone doubled the lines.
        if sp.kind == SpellKind::Gale {
            let secured = folk.iter().any(|&i| {
                self.get(i).storm_ready == sp.starts && {
                    let role = self.s.data.people[i].role.to_lowercase();
                    ["ferry", "fish", "boat", "sail", "harbour", "harbor", "dock"]
                        .iter()
                        .any(|w| role.contains(w))
                }
            });
            let boats: Vec<u32> = self
                .things
                .serials()
                .into_iter()
                .filter(|&b| {
                    let kind = self.kind_of(b);
                    kind.class == "vessel" && kind.key != ferry_parts::KIND
                })
                .collect();
            let mut battered = 0;
            for b in boats {
                if draw(seed, 8911 + b as usize, day) % 100 >= 20 + 20 * sp.severity as u64 {
                    continue;
                }
                let full = self.kind_of(b).durability;
                let loss = full * sp.severity / if secured { 40 } else { 10 };
                self.things
                    .set::<things::Durability>(b, |d| d.0 = (d.0 - loss).max(0));
                battered += 1;
            }
            if battered > 0 {
                self.log(
                    witness,
                    "weather",
                    "battered",
                    None,
                    format!(
                        "{battered} boats are knocked about at their moorings{}",
                        if secured {
                            ", though the doubled lines held"
                        } else {
                            "; nobody had made them fast"
                        }
                    ),
                    what.clone(),
                    vec![root],
                );
            }
        }
        // The harvest suffers: a gale flattens what stands, a frost blackens it,
        // and what was not laid in spoils. The counters run thin for days.
        let mut lost = 0u64;
        for j in 0..self.s.resources.len() {
            let resource = &self.s.data.resources[j];
            if !resource.edible {
                continue;
            }
            let r = &mut self.s.resources[j];
            // Weather spoils the standing harvest. The protected stock
            // below the harvest floor is left to seed its recovery.
            let exposed = r.source.saturating_sub(resource.limit / 4);
            let damage = r.source as u64 * (12 * sp.severity as u64) / 100;
            let cut = damage.min(exposed as u64);
            lost += cut;
            r.source -= cut as usize;
        }
        if lost > 0 {
            self.log(
                witness,
                "weather",
                "spoiled",
                None,
                format!(
                    "The {} costs the island {lost} measures of standing harvest",
                    sp.name()
                ),
                what.clone(),
                vec![root],
            );
        }
        // Shared shelter: the vulnerable are taken in by a readier neighbour.
        // Leave room for a second guest, but don't send a whole town
        // to the same kitchen just because everyone likes the cook.
        let mut guests = vec![0; self.s.data.rooms.len()];
        for &j in folk {
            if !self.vulnerable(j) || self.get(j).storm_ready == sp.starts && sp.severity < 2 {
                continue;
            }
            let d = &self.s.data;
            let home = d.people[j].home;
            let host = folk
                .iter()
                .copied()
                .filter(|&i| {
                    let p = &d.people[i];
                    p.age >= 18 && !self.vulnerable(i)
                        && self.get(i).storm_ready == sp.starts
                        && p.home != home && d.district(p.home) == d.district(home)
                        && guests[p.home] < 2
                        && !self.feuding(i, j) && !self.feuding(j, i)
                })
                .max_by_key(|&i| (
                    self.regard(j, i) + self.regard(i, j) + (d.people[i].community / 5)
                        - 10 * guests[d.people[i].home],
                    draw(seed, 8907 + i * 131 + j, day),
                ));
            let Some(i) = host else { continue };
            let (host_name, guest) = (
                self.s.data.people[i].name.clone(),
                self.s.data.people[j].name.clone(),
            );
            let event = self.log(
                i,
                "weather",
                "shelter",
                Some(j),
                format!("{host_name} takes {guest} in for the {}", sp.name()),
                what.clone(),
                vec![root],
            );
            self.fabric_owe(j, i, 6);
            let a = self.edit(j);
            a.strain = (a.strain - 60).max(0);
            a.storm_ready = sp.starts;
            self.remember(
                j,
                event,
                format!("{host_name} took me in through the {}", sp.name()),
            );
            guests[self.s.data.people[i].home] += 1;
            self.bond_over(i, j, 2);
            self.remember_shelter(j, i, sp, event);
        }
        // Knock-on illness: the unready are caught out, the ready mostly not.
        let now = self.s.clock.now;
        for &i in folk {
            if self.get(i).ill_until > now {
                continue;
            }
            let ready = self.get(i).storm_ready == sp.starts;
            let risk = sp.severity as u64 * if sp.kind == SpellKind::ColdSnap { 7 } else { 4 }
                + if self.vulnerable(i) { 8 } else { 0 };
            let risk = if ready { risk / 4 } else { risk };
            if draw(seed, 8908 + i, day) % 100 >= risk {
                let a = self.edit(i);
                if !ready {
                    a.strain = (a.strain + 15 * sp.severity).min(1000);
                }
                continue;
            }
            let until = now + (1 + sp.severity as u64) * 1440;
            self.edit(i).ill_until = until;
            let name = self.s.data.people[i].name.clone();
            let event = self.log(
                i,
                "health",
                "ill",
                None,
                format!("{name} is laid low by the {}", sp.name()),
                Payload::Illness { until, from: None },
                vec![root],
            );
            self.remember(i, event, format!("The {} laid me low", sp.name()));
            self.neighbour_brings_a_meal(i, event);
        }
    }

    fn spell_aftermath(&mut self, day: u64, sp: Spell, folk: &[Id]) {
        let seed = self.s.seed;
        let what = Payload::Weather {
            spell: sp.kind,
            severity: sp.severity,
            starts: sp.starts,
            ends: sp.ends,
        };
        let worn = self.s.surfaces.iter().filter(|s| s.wear >= 60).count();
        let caller = folk[(draw(seed, 8909, day) % folk.len() as u64) as usize];
        let root = self.log(
            caller,
            "weather",
            "aftermath",
            None,
            format!(
                "The {} has passed; {worn} stretches of road want mending",
                sp.name()
            ),
            what.clone(),
            vec![],
        );
        // A rough night gives someone a reason to check back. It takes
        // a real visit to get any relief, and a neighbour can say no.
        let mut worst: Vec<_> = folk.iter().copied()
            .filter(|&j| self.get(j).strain > 0 && self.s.data.people[j].age >= 13)
            .collect();
        worst.sort_by_key(|&j| (std::cmp::Reverse(self.get(j).strain), j));
        let mut left = 1 + sp.severity;
        for j in worst {
            let helper = folk.iter().copied()
                .filter(|&i| {
                    let a = self.get(i);
                    self.s.data.people[i].age >= 18
                        && !self.vulnerable(i)
                        && a.storm_call.is_none()
                        && self.within_reach(i, j)
                        && !self.feuding(i, j) && !self.feuding(j, i)
                })
                .max_by_key(|&i| {
                    let a = self.get(i);
                    let owes = a.bonds.get(&j).is_some_and(|b| b.owed > 0);
                    let score = self.regard(i, j) + self.regard(j, i) / 2
                        + 24 * i32::from(owes) + self.s.data.people[i].community / 4
                        - a.strain / 12;
                    (score, draw(seed, 8910 + i * 131 + j, day))
                });
            let Some(i) = helper else { continue };
            self.edit(i).storm_call = Some(Box::new(Call {
                peer: j, spell: sp, aftermath: root, until: (day + 2) * 1440,
            }));
            left -= 1;
            if left == 0 { break; }
        }
    }

    pub(super) fn storm_visit(&self, i: Id) -> Option<Call> {
        let a = self.get(i);
        let call = **a.storm_call.as_ref()?;
        let now = self.s.clock.now;
        let j = call.peer;
        if now >= call.until || a.whisper.is_some() || a.carrying.is_some()
            || a.ill_until > now || !self.within_reach(i, j)
            || self.feuding(i, j) || self.feuding(j, i)
            || !self.can_interrupt_routine(j) || self.stacking_alone(j)
        {
            return None;
        }
        let b = self.get(j);
        let load = b.strain + if b.act == Work { (now - b.start) as i32 } else { 0 };
        (load >= 45 && a.strain < load).then_some(call)
    }

    pub(super) fn record_storm_visit(&mut self, i: Id, call: Call, talk: u64) {
        let j = call.peer;
        let sp = call.spell;
        let Some(exchange) = self.s.event(talk) else { return };
        let room = &self.s.data.rooms[exchange.room].name;
        let a = self.name(i);
        let b = self.name(j);
        let (kind, detail) = match &exchange.payload {
            Payload::Exchange { aid: Some(aid), .. } if aid.repayment => (
                "mutual_aid", format!("At {room}, {a} paid {b} back with half an hour of work"),
            ),
            Payload::Exchange { aid: Some(_), .. } => (
                "mutual_aid", format!("{a} found {b} at {room} and stayed half an hour to help"),
            ),
            Payload::Failure => (
                "aid_declined", format!("{a} offered a hand at {room}, but {b} turned it down"),
            ),
            _ => return,
        };
        let conversation = Cause::new(talk, Why::Talk).who(j).place(exchange.room);
        let event = self.log_caused(
            i, "weather", kind, Some(j), detail,
            Payload::Weather {
                spell: sp.kind, severity: sp.severity, starts: sp.starts, ends: sp.ends,
            },
            vec![Cause::new(call.aftermath, Why::Follows), conversation],
        );
        if kind == "aid_declined" { return; }
        self.fabric_owe(j, i, 4);
        self.remember(j, event, format!("{} gave me a break after the {}", self.name(i), sp.name()));
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Call {
    pub peer: Id,
    pub spell: Spell,
    pub aftermath: u64,
    pub until: Minute,
}

#[cfg(test)]
#[test]
#[ignore = "play the island through a cold snap and read the visits with --nocapture"]
fn after_the_weather() {
    let mut sim = Sim::new(39, ISLAND);
    let sp = spell_in(39, 0).unwrap();
    let mut stories = stories::Stories::default();
    let mut cursor = 0;
    let mut visits = vec![];
    for hour in 1..=(sp.ends / 1440 + 3) * 24 {
        sim.advance(hour * 60);
        for e in sim.s.events.iter().filter(|e| e.id > cursor && e.system == "weather") {
            stories.observe(e);
            if !matches!(e.kind.as_str(), "mutual_aid" | "aid_declined") {
                continue;
            }
            let link = e.links.iter().find(|c| c.why == Why::Talk).unwrap();
            let talk = sim.s.event(link.event).unwrap();
            println!("{} {:?}", e.detail, talk.said);
            assert_eq!((talk.room, talk.time, talk.peer), (e.room, e.time, e.peer));
            assert_eq!(talk.actor, e.actor);
            if e.kind == "mutual_aid" {
                assert!(matches!(&talk.payload,
                    Payload::Exchange { aid: Some(a), .. } if a.relief >= 45));
            } else {
                assert_eq!(talk.kind, "declined");
            }
            visits.push((e.id, e.room, talk.id));
        }
        cursor = sim.s.stats.events;
    }
    let &(last, room, talk) = visits.last().expect("no visits in this playthrough");
    let rows = stories.told(&sim, None, 20);
    let row = rows.iter().find(|r| r.opening == sp.starts).unwrap();
    println!("{} — {}", row.headline, row.story);
    assert_eq!(row.last, last);
    assert!(row.rooms.contains(&room));
    assert!(row.cited.contains(&last) && row.cited.contains(&talk));
}
