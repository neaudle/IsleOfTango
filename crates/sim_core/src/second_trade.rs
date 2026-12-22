//! A forager's off-season trade.
//!
//! When the wild patch a forager picks is bare and nothing regrows, their
//! gathering season is over. If an indoor workplace has gear worn past half,
//! they take paid winter shifts there mending it: half the wood, rope and
//! cloth of the tool's own recipe come out of the island's store and the tool
//! goes back in the host's cabinet at full wear. Metal is left to the forge. When the crop is back they return to
//! gathering.
//!
//! They use the host's existing duties, cabinet and recipe materials, and only
//! take a shift when the host's own crew is not already at work there. Gear
//! that is not worn, is out of the cabinet, or lacks materials gets no shift.
//! A tool is never mended twice for the same wear.

use super::*;
use std::collections::BTreeMap;

/// One seasonal wild crop paired with the indoor workplace whose gear its
/// forager mends while the crop is dormant: (crop resource key, host room key).
const BAY_CROP: &str = "wild-berries";
const PAIRS: &[(&str, &str)] = &[
    (BAY_CROP, "bay-kelp-shed"),
    ("sea-beet", "reach-cooperative"),
];

/// What a forager's hands can mend with: lashings, pegs and cloth. Metal is
/// for the forge, so a tool with none of these in its recipe is not theirs to
/// mend.
const SOFT: [&str; 4] = ["driftwood", "tarred-rope", "sailcloth", "bandage-linen"];

/// The people and places of one pairing, read from content. Rebuilt on restore,
/// never saved.
#[derive(Clone, Copy)]
pub(super) struct TradeSite {
    crop: Id,
    worker: Id,
    host: Id,
    legacy: bool,
}

impl TradeSite {
    pub(super) fn all(data: &Content) -> Vec<Self> {
        PAIRS
            .iter()
            .filter_map(|&(crop, host)| Self::new(data, crop, host))
            .collect()
    }

    fn new(data: &Content, crop_key: &str, host_key: &str) -> Option<Self> {
        let crop = data.resources.iter().position(|r| r.key == crop_key)?;
        let host = data.rooms.iter().position(|r| r.key == host_key)?;
        let home = data.resources[crop].work;
        let worker = data
            .active_residents()
            .find(|p| p.job == home && p.machine.is_none())?
            .id;
        (host != home && !data.rooms[host].outdoor && data.can_enter(worker, host)).then_some(
            Self {
                crop,
                worker,
                host,
                legacy: crop_key == BAY_CROP,
            },
        )
    }
}

/// One off-season spent at a second trade, from the bare patch to the return.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecondTrade {
    pub worker: Id,
    /// The gathering workplace the worker leaves and returns to.
    pub home: Id,
    /// The indoor workplace that takes them on.
    pub host: Id,
    pub began: Minute,
    pub ended: Option<Minute>,
    /// Shifts worked at the host.
    pub shifts: u32,
    /// Tools those shifts mended.
    pub mended: Vec<u32>,
    /// Names at the time of repair, even if the gear later wears out.
    #[serde(default)]
    pub mended_names: std::collections::BTreeMap<u32, String>,
    /// The event that opened the off-season trade. Every shift links to it.
    pub opened: u64,
    /// The return to gathering, until the first harvest after it is logged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    returned: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Seasonal {
    /// The forager's last harvest, the end of the season a trade begins from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_harvest: Option<u64>,
    /// The off-season with no picking left, once told: (day it began, event).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dormant: Option<(u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trade: Option<SecondTrade>,
}

impl Seasonal {
    fn is_empty(&self) -> bool {
        self.last_harvest.is_none() && self.dormant.is_none() && self.trade.is_none()
    }
}

/// Keep the original Bay fields in place when reading and writing saves.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct SeasonalTrades {
    #[serde(flatten)]
    bay: Seasonal,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    other_crops: BTreeMap<Id, Seasonal>,
}

impl SeasonalTrades {
    pub(super) fn is_empty(&self) -> bool {
        self.bay.is_empty() && self.other_crops.is_empty()
    }

    fn get(&self, site: TradeSite) -> Option<&Seasonal> {
        if site.legacy {
            Some(&self.bay)
        } else {
            self.other_crops.get(&site.crop)
        }
    }

    fn get_mut(&mut self, site: TradeSite) -> &mut Seasonal {
        if site.legacy {
            &mut self.bay
        } else {
            self.other_crops.entry(site.crop).or_default()
        }
    }
}

/// A host tool worn past half and what mending it takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WornGear {
    pub serial: u32,
    pub left: i32,
    pub uses: i32,
    /// Half the wood, rope and cloth of the tool's own recipe, rounded up.
    pub inputs: Vec<(Id, usize)>,
}

impl Sim {
    /// The Bay off-season trade in progress or the last one that ended.
    pub fn second_trade(&self) -> Option<&SecondTrade> {
        self.s.seasonal.bay.trade.as_ref()
    }

    /// The current or most recent off-season trade for each pairing.
    pub fn second_trades(&self) -> impl Iterator<Item = &SecondTrade> {
        self.second_trade().into_iter().chain(
            self.s
                .seasonal
                .other_crops
                .values()
                .filter_map(|season| season.trade.as_ref()),
        )
    }

    fn active_trade(&self, worker: Id) -> Option<&SecondTrade> {
        self.second_trades()
            .find(|t| t.worker == worker && t.ended.is_none())
    }

    /// The host room a resident is taken on at for the off-season, if any.
    pub fn second_shift_host(&self, i: Id) -> Option<Id> {
        self.active_trade(i).map(|t| t.host)
    }

    /// Whether this crop's forager is away at a winter trade, so nothing on
    /// the patch is picked until the trade ends in spring.
    pub(super) fn crop_dormant(&self, crop: Id) -> bool {
        self.trade_sites.iter().copied().any(|site| {
            site.crop == crop
                && self
                    .s
                    .seasonal
                    .get(site)
                    .and_then(|s| s.trade.as_ref())
                    .is_some_and(|t| t.ended.is_none())
        })
    }

    /// Whether the patch has at least one picking above the reserve that
    /// harvesting leaves in the ground.
    fn crop_pickable(&self, crop: Id) -> bool {
        let r = &self.s.data.resources[crop];
        let reserve = if r.edible { r.limit / 4 } else { 0 };
        self.s.resources[crop].source.saturating_sub(reserve) >= r.take
    }

    fn crop_regrowing(&self, crop: Id, day: u64) -> bool {
        let r = &self.s.data.resources[crop];
        self.drainage
            .renewal(self.s.seed, day, r, &self.s.data.landmarks[r.site])
            > 0
    }

    /// The host's most worn tool in its own cabinet: past half its uses, made
    /// at the host from some wood, rope or cloth, and with half that in store.
    pub fn worn_gear(&self, host: Id) -> Option<WornGear> {
        let d = &self.s.data;
        self.things
            .index
            .keys()
            .filter_map(|&serial| self.things.record(serial))
            .filter(|r| r.owner == Owner::Workplace(host) && r.user.is_none() && r.loan.is_none())
            .filter_map(|r| {
                let Place::Stored(c) = r.place else {
                    return None;
                };
                if d.containers[c].room != Some(host) {
                    return None;
                }
                let item = r.item?;
                let uses = d.items[item].uses as i32;
                if uses == 0 || r.left == 0 || r.left * 2 >= uses {
                    return None;
                }
                let recipe = d
                    .recipes
                    .iter()
                    .find(|x| x.work_room == host && x.output_item == item)?;
                let inputs: Vec<_> = recipe
                    .inputs
                    .iter()
                    .filter(|x| SOFT.contains(&d.resources[x.resource_id].key.as_str()))
                    .map(|x| (x.resource_id, x.kg.div_ceil(2)))
                    .collect();
                (!inputs.is_empty()
                    && inputs.iter().all(|&(j, kg)| {
                        self.s.resources[j].stored >= kg + d.resources[j].daily_use
                    }))
                .then_some(WornGear {
                    serial: r.serial,
                    left: r.left,
                    uses,
                    inputs,
                })
            })
            .min_by_key(|g| (g.left * 1000 / g.uses, g.serial))
    }

    /// A regular worker of the host already at work there.
    pub fn bench_taken_by(&self, host: Id) -> Option<Id> {
        self.present[host].iter().copied().find(|&j| {
            self.s.data.people[j].job == host
                && self.s.data.people[j].machine.is_none()
                && self.get(j).act == Work
                && self.get(j).room == host
        })
    }

    /// The host room a second shift is open at right now. The trade must be
    /// active, some gear worn and the bench free of the host's own crew.
    pub fn second_shift_open(&self, i: Id) -> Option<Id> {
        let t = self.active_trade(i)?;
        (self.worn_gear(t.host).is_some() && self.bench_taken_by(t.host).is_none())
            .then_some(t.host)
    }

    /// The workplace a resident's working day points them at.
    pub(super) fn workplace(&self, i: Id) -> Id {
        self.second_shift_open(i)
            .unwrap_or(self.s.data.people[i].job)
    }

    fn trade_payload(&self, home: Id, host: Id, gear: Option<&WornGear>, left: i32) -> Payload {
        Payload::SecondTrade {
            home,
            host,
            thing: gear.map(|g| g.serial),
            inputs: gear.map(|g| g.inputs.clone()).unwrap_or_default(),
            left,
        }
    }

    /// Dawn of `day`: end the gathering season, open or close a second trade.
    pub(super) fn second_trade_day(&mut self, day: u64) {
        for index in 0..self.trade_sites.len() {
            let site = self.trade_sites[index];
            let mut season = std::mem::take(self.s.seasonal.get_mut(site));
            self.update_trade(site, &mut season, day);
            *self.s.seasonal.get_mut(site) = season;
        }
    }

    fn update_trade(&mut self, site: TradeSite, season: &mut Seasonal, day: u64) {
        let (crop, worker, host) = (site.crop, site.worker, site.host);
        let now = self.s.clock.now;
        let d = &self.s.data;
        let name = d.people[worker].name.clone();
        let home = d.people[worker].job;
        let (home_name, host_name) = (d.rooms[home].name.clone(), d.rooms[host].name.clone());
        let crop_name = d.resources[crop].name.clone();
        let source = self.s.resources[crop].source;
        let back = self.crop_pickable(crop) && self.crop_regrowing(crop, day);

        let growing_place = if site.legacy {
            "on the bushes"
        } else {
            "in the patch"
        };

        if let Some(t) = season.trade.as_mut().filter(|t| t.ended.is_none()) {
            if !back {
                return;
            }
            // A shift in hand finishes before the trade does.
            let a = self.get(worker);
            if (a.act == Work && a.room == host)
                || a.plan
                    .as_ref()
                    .is_some_and(|p| p.act == Work && p.to == host)
            {
                return;
            }
            let (shifts, mended, opened) = (t.shifts, t.mended.len(), t.opened);
            // The trade's turning points hang off the trade alone, not off
            // whatever the worker last happened to do.
            self.edit(worker).cause = 0;
            let returned = self.log(
                worker,
                "work",
                "second_trade_ends",
                None,
                format!(
                    "The {crop_name} are back on the {home_name} ({source} kg {growing_place}). \
                     {name} leaves the {host_name} after {shifts} winter shifts and {mended} \
                     tools mended, and goes back to gathering."
                ),
                self.trade_payload(home, host, None, 0),
                vec![opened],
            );
            t.ended = Some(now);
            t.returned = Some(returned);
            season.dormant = None;
            return;
        }
        if back {
            season.dormant = None;
            return;
        }
        if self.crop_regrowing(crop, day) || self.crop_pickable(crop) {
            return;
        }
        let ended = match season.dormant {
            Some((_, ended)) => ended,
            None => {
                let last = season.last_harvest.take();
                let ended = self.log(
                    worker,
                    "work",
                    "gathering_ended",
                    None,
                    format!(
                        "Nothing more can be picked on the {home_name}: {source} kg of \
                         {crop_name} stay {growing_place} for the winter, and nothing regrows \
                         until spring. {name}'s gathering season is over."
                    ),
                    self.trade_payload(home, host, None, 0),
                    last.into_iter().collect(),
                );
                season.dormant = Some((day, ended));
                ended
            }
        };
        // A second trade is for one season: once ended, the next opens only
        // after the crop has come back and gone again.
        if season.trade.as_ref().is_some_and(|t| {
            t.ended
                .is_some_and(|e| e / 1440 >= season.dormant.unwrap().0)
        }) {
            return;
        }
        let Some(gear) = self.worn_gear(host) else {
            return;
        };
        let tool = self.thing(gear.serial).unwrap().name;
        // The gear may wear past half days after the season ended: the
        // opening still follows from that ending, not the worker's last act.
        self.edit(worker).cause = 0;
        let opened = self.log(
            worker,
            "work",
            "second_trade_begins",
            None,
            format!(
                "With the {home_name} bare, {name} takes winter shifts at the {host_name}: \
                 the {tool} is down to {} of {} uses and nobody there has time to mend it.",
                gear.left, gear.uses
            ),
            self.trade_payload(home, host, Some(&gear), gear.left),
            vec![ended],
        );
        season.trade = Some(SecondTrade {
            worker,
            home,
            host,
            began: now,
            ended: None,
            shifts: 0,
            mended: vec![],
            mended_names: Default::default(),
            opened,
            returned: None,
        });
    }

    /// A shift at the host just finished: mend the most worn tool, if one
    /// still needs it and the materials are still in store.
    pub(super) fn work_second_shift(&mut self, i: Id, room: Id) {
        let Some(site) = self
            .trade_sites
            .iter()
            .copied()
            .find(|s| s.worker == i && s.host == room)
        else {
            return;
        };
        let Some(t) = self
            .s
            .seasonal
            .get_mut(site)
            .trade
            .as_mut()
            .filter(|t| t.ended.is_none())
        else {
            return;
        };
        let (opened, home) = (t.opened, t.home);
        t.shifts += 1;
        let name = self.s.data.people[i].name.clone();
        let host_name = self.s.data.rooms[room].name.clone();
        let Some(gear) = self.worn_gear(room) else {
            self.log(
                i,
                "work",
                "second_shift",
                None,
                format!(
                    "{name} finishes a shift at the {host_name}, but nothing there needs mending \
                     now."
                ),
                self.trade_payload(home, room, None, 0),
                vec![opened],
            );
            return;
        };
        for &(j, kg) in &gear.inputs {
            self.s.resources[j].stored -= kg;
        }
        let left = self.mend_thing(gear.serial, gear.uses);
        let record = self.thing(gear.serial).unwrap();
        let trade = self.s.seasonal.get_mut(site).trade.as_mut().unwrap();
        trade.mended.push(gear.serial);
        trade.mended_names.insert(gear.serial, record.name.clone());
        let d = &self.s.data;
        let materials = gear
            .inputs
            .iter()
            .map(|&(j, kg)| format!("{kg} kg of {}", d.resources[j].name))
            .collect::<Vec<_>>()
            .join(" and ");
        let cabinet = match record.place {
            Place::Stored(c) => d.containers[c].name.clone(),
            _ => host_name.clone(),
        };
        let detail = format!(
            "{name} works a winter shift at the {host_name}, mends the {} from {} to {left} uses \
             with {materials} from the store, and hangs it back in the {cabinet}.",
            record.name, gear.left
        );
        let payload = self.trade_payload(home, room, Some(&gear), left);
        let shift = self.log(
            i,
            "work",
            "second_shift",
            None,
            detail,
            payload,
            vec![opened],
        );
        let crew: Vec<_> = self
            .s
            .data
            .active_residents()
            .filter(|p| p.id != i && p.job == room)
            .map(|p| (p.id, p.name.clone()))
            .collect();
        for (j, resident) in crew {
            let before = self.regard(j, i);
            self.fabric_owe(j, i, 2);
            let regard_delta = self.regard(j, i) - before;
            let event = self.log(
                j,
                "social",
                "repair_appreciated",
                Some(i),
                format!(
                    "{resident} appreciates {name} mending the {} at the {host_name}.",
                    record.name
                ),
                Payload::RepairAppreciated { regard_delta },
                vec![shift],
            );
            self.remember(
                j,
                event,
                format!("{name} mended the {} for our crew", record.name),
            );
        }
    }

    /// A harvest by the forager: the last one of a season or the first after
    /// the return.
    pub(super) fn note_seasonal_harvest(&mut self, i: Id, crop: Id, event: u64) {
        let Some(site) = self
            .trade_sites
            .iter()
            .copied()
            .find(|s| s.worker == i && s.crop == crop)
        else {
            return;
        };
        let season = self.s.seasonal.get_mut(site);
        season.last_harvest = Some(event);
        let Some(t) = season.trade.as_mut() else {
            return;
        };
        let Some(returned) = t.returned.take() else {
            return;
        };
        let (home, host) = (t.home, t.host);
        let d = &self.s.data;
        let detail = format!(
            "{} is back picking on the {}: the first {} of the year.",
            d.people[i].name, d.rooms[home].name, d.resources[crop].name
        );
        let payload = self.trade_payload(home, host, None, 0);
        self.log(
            i,
            "work",
            "gathering_resumed",
            None,
            detail,
            payload,
            vec![returned, event],
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    struct Cast {
        leo: Id,
        june: Id,
        host: Id,
        grapnel: u32,
        rope: Id,
    }

    /// The dawn the berry picker's season ended, with the premise set up here
    /// rather than read off one seed's timing: the kelp shed's tools are kept
    /// above half the whole way, so no trade opens early; the grapnel hangs
    /// idle in the shed's cabinet; and there is rope in store to mend it.
    /// Returns the sim at that dawn, the cast and the dawn's day.
    fn after_the_season() -> (Sim, Cast, u64) {
        let mut sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let who = |name: &str| d.people.iter().position(|p| p.name == name).unwrap();
        let host = d
            .rooms
            .iter()
            .position(|r| r.key == "bay-kelp-shed")
            .unwrap();
        let grapnel = sim
            .things()
            .iter()
            .find(|r| r.name == "boat grapnel" && r.owner == Owner::Workplace(host))
            .unwrap()
            .clone();
        let cabinet = match grapnel.place {
            Place::Stored(c) if d.containers[c].room == Some(host) => c,
            _ => d
                .containers
                .iter()
                .position(|c| c.room == Some(host))
                .expect("the kelp shed has a cabinet"),
        };
        let cast = Cast {
            leo: who("Leo Orr"),
            june: who("June Orr"),
            host,
            grapnel: grapnel.serial,
            rope: d
                .resources
                .iter()
                .position(|r| r.key == "tarred-rope")
                .unwrap(),
        };
        assert_eq!(d.people[cast.leo].role, "berry picker");
        assert_eq!(d.people[cast.june].job, cast.host);

        // Keep every shed tool in good repair until the berries are done, so
        // the season's end is the only thing these dawns decide.
        let keep_up = |sim: &mut Sim| {
            let tools: Vec<_> = sim
                .things()
                .iter()
                .filter(|r| r.owner == Owner::Workplace(host))
                .filter_map(|r| {
                    let uses = sim.s.data.items[r.item?].uses as i32;
                    (uses > 0 && r.left < uses).then_some((r.serial, uses))
                })
                .collect();
            for (serial, uses) in tools {
                sim.mend_thing(serial, uses);
            }
        };
        let mut day = 0;
        while sim.s.seasonal.bay.dormant.is_none() {
            assert!(day < 120, "the berry patch never went bare");
            keep_up(&mut sim);
            day += 1;
            sim.advance(day * 1440);
        }
        let (dormant_day, _) = sim.s.seasonal.bay.dormant.unwrap();
        assert!(
            sim.second_trade().is_none(),
            "no trade before the shed has worn gear"
        );

        // The grapnel hangs idle in the shed's cabinet at full wear, and the
        // store holds enough rope to mend it once.
        keep_up(&mut sim);
        let serial = cast.grapnel;
        sim.set_place(serial, Place::Stored(cabinet));
        sim.things
            .set::<crate::things::User>(serial, |u| u.0 = None);
        sim.things
            .set::<crate::things::Lent>(serial, |l| l.0 = None);
        let rope = &sim.s.data.resources[cast.rope];
        let need = 2 + rope.daily_use;
        let stored = &mut sim.s.resources[cast.rope].stored;
        *stored = (*stored).max(need);
        (sim, cast, dormant_day)
    }

    #[test]
    fn both_hosts_get_their_own_tools_mended_in_winter() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut minute = 0;
        while minute < 100 * 1440
            && sim.second_trades().filter(|t| !t.mended.is_empty()).count() < 2
        {
            minute += 1440;
            sim.advance(minute);
        }
        let trades: Vec<_> = sim.second_trades().collect();
        assert_eq!(trades.len(), 2, "{trades:?}");
        for (worker, host) in [
            ("Leo Orr", "bay-kelp-shed"),
            ("Sol Pike", "reach-cooperative"),
        ] {
            let trade = trades
                .iter()
                .find(|trade| sim.s.data.people[trade.worker].name == worker)
                .unwrap_or_else(|| panic!("{worker} did not take a winter trade"));
            assert_eq!(sim.s.data.rooms[trade.host].key, host);
            assert_eq!(trade.ended, None);
            assert!(!trade.mended.is_empty(), "{trade:?}");
            let gear = sim.thing(trade.mended[0]).unwrap();
            assert_eq!(gear.owner, Owner::Workplace(trade.host));
        }
    }

    #[test]
    fn a_bare_patch_opens_no_trade_until_the_host_has_worn_gear() {
        let (mut sim, c, day) = after_the_season();
        let (_, ended) = sim.s.seasonal.bay.dormant.unwrap();
        // No demand: every kelp-shed tool is above half its uses.
        assert!(sim.worn_gear(c.host).is_none());
        sim.second_trade_day(day + 1);
        sim.second_trade_day(day + 2);
        assert!(sim.second_trade().is_none());
        assert_eq!(
            sim.s.seasonal.bay.dormant,
            Some((day, ended)),
            "the season ends once"
        );
        assert_eq!(sim.workplace(c.leo), sim.s.data.people[c.leo].job);

        // The grapnel wears past half: now there is work for a second pair of hands.
        let left = sim.thing(c.grapnel).unwrap().left;
        sim.wear_tool(c.june, c.grapnel, left - 40);
        let gear = sim.worn_gear(c.host).unwrap();
        assert_eq!((gear.serial, gear.left), (c.grapnel, 40));
        assert_eq!(
            gear.inputs,
            vec![(c.rope, 2)],
            "rope only: steel is the forge's"
        );
        sim.second_trade_day(day + 2);
        let t = sim.second_trade().unwrap();
        assert_eq!((t.worker, t.host, t.ended), (c.leo, c.host, None));
        assert_eq!(sim.second_shift_host(c.leo), Some(c.host));
        assert_eq!(sim.second_shift_host(c.june), None);
    }

    #[test]
    pub(crate) fn an_occupied_bench_or_mended_gear_gets_no_second_hand() {
        let (mut sim, c, day) = after_the_season();
        let left = sim.thing(c.grapnel).unwrap().left;
        sim.wear_tool(c.june, c.grapnel, left - 40);
        sim.second_trade_day(day + 2);
        assert_eq!(
            sim.bench_taken_by(c.host),
            None,
            "the shed is empty at midnight"
        );
        assert_eq!(sim.second_shift_open(c.leo), Some(c.host));
        assert_eq!(sim.workplace(c.leo), c.host);

        // June, who works the shed, is at the bench: Leo is not offered it and
        // June stays where she is.
        let (was, was_act) = (sim.get(c.june).room, sim.get(c.june).act);
        sim.present[was].remove(&c.june);
        sim.present[c.host].insert(c.june);
        sim.edit(c.june).room = c.host;
        sim.edit(c.june).act = Work;
        assert_eq!(sim.bench_taken_by(c.host), Some(c.june));
        assert_eq!(sim.second_shift_open(c.leo), None);
        let (plan, ..) = sim.choose(c.leo);
        assert!(!(plan.act == Work && plan.to == c.host), "{plan:?}");
        assert_eq!((sim.get(c.june).room, sim.get(c.june).act), (c.host, Work));
        sim.present[c.host].remove(&c.june);
        sim.present[was].insert(c.june);
        sim.edit(c.june).room = was;
        sim.edit(c.june).act = was_act;

        // One mend per wear: the second shift finds nothing to do and takes no rope.
        let rope = sim.s.resources[c.rope].stored;
        sim.work_second_shift(c.leo, c.host);
        assert_eq!(sim.thing(c.grapnel).unwrap().left, 150);
        assert_eq!(sim.s.resources[c.rope].stored, rope - 2);
        assert!(sim.worn_gear(c.host).is_none());
        assert_eq!(sim.second_shift_open(c.leo), None);
        sim.work_second_shift(c.leo, c.host);
        assert_eq!(sim.thing(c.grapnel).unwrap().left, 150);
        assert_eq!(sim.s.resources[c.rope].stored, rope - 2);
        let t = sim.second_trade().unwrap();
        assert_eq!((t.shifts, t.mended.clone()), (2, vec![c.grapnel]));
        assert!(
            sim.s
                .events
                .back()
                .unwrap()
                .detail
                .contains("nothing there needs mending")
        );
        // A shift elsewhere, or by someone else, is no second-trade shift.
        sim.work_second_shift(c.june, c.host);
        assert_eq!(sim.second_trade().unwrap().shifts, 2);

        // The trade survives a save.
        let (state, agents) = sim.snapshot();
        let back = Sim::restore(state, agents).unwrap();
        assert_eq!(back.second_trade(), sim.second_trade());
        assert_eq!(back.second_shift_host(c.leo), Some(c.host));
    }
}
