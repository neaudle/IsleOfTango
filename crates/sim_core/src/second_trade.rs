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
