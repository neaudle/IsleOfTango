//! Shared approaches to a room graph junction. Geometry is derived, wear persists.
use super::*;

#[derive(Clone, Debug)]
pub struct Street {
    pub a: Waypoint,
    pub b: Waypoint,
    pub town: Id,
    pub road: bool,
    /// Part of a regional trail between places, not a street inside a town.
    pub trail: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Surface {
    pub passes: u64,
    pub today: u32,
    pub tread: u8,
    pub wear: u8,
    pub repairs: u32,
    /// The event that reported this section worn; 0 while it is sound. A
    /// repair names it as its cause and clears it once the wear is below
    /// `ROAD_WORN` again.
    #[serde(default)]
    pub worn: u64,
    /// A non-road section whose tread has reached its maximum and has not
    /// yet faded to nothing again.
    #[serde(default)]
    pub trodden: bool,
}

/// Tread, in percent, at which a trail section is well-trodden.
pub(crate) const TREAD_MAX: u8 = 100;

/// Well-trodden and fading trail sections in one town.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrailSummary {
    pub town: Id,
    /// Sections whose tread is at its maximum.
    pub well_trodden: usize,
    /// Established sections (once trodden) whose tread is falling short of the maximum.
    pub fading: usize,
}

/// Wear, in percent, at which a road section counts as worn: it is reported
/// once and can be claimed for patching by the town’s mending crew.
pub(crate) const ROAD_WORN: u8 = 40;
/// Kilograms of the mending bench's material one patch spends.
pub(crate) const REPAIR_KG: usize = 2;
/// Wear one patch takes off a section.
const REPAIR_LIFT: u8 = 50;
/// Passes that add one point of wear on a dry day (rain adds to the rate).
const PASSES_PER_WEAR: u32 = 30;
/// Most wear a single day of traffic and rain can add to a section.
const DAILY_WEAR_CAP: u32 = 20;

fn length(a: Waypoint, b: Waypoint) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

struct Block {
    center: Waypoint,
    radius: [f64; 2],
    rotation: (f64, f64),
}

impl Block {
    fn crosses(&self, a: Waypoint, b: Waypoint) -> bool {
        let (s, c) = self.rotation;
        let local = |p: Waypoint| {
            let x = p[0] - self.center[0];
            let y = p[1] - self.center[1];
            [x * c - y * s, x * s + y * c]
        };
        let (a, b) = (local(a), local(b));
        let (mut start, mut end) = (0_f64, 1_f64);
        for k in 0..2 {
            let d = b[k] - a[k];
            let r = self.radius[k];
            if d.abs() < 1e-8 {
                if a[k].abs() > r {
                    return false;
                }
                continue;
            }
            let (u, v) = ((-r - a[k]) / d, (r - a[k]) / d);
            start = start.max(u.min(v));
            end = end.min(u.max(v));
            if start > end {
                return false;
            }
        }
        true
    }
}

// A visibility graph only needs extra vertices when an obstacle blocks the join.
fn connect(a: Waypoint, b: Waypoint, blocks: &[Block]) -> Option<Vec<Waypoint>> {
    let clear = |x, y| !blocks.iter().any(|o| o.crosses(x, y));
    if clear(a, b) {
        return Some(vec![a, b]);
    }
    let mut nodes = vec![a, b];
    for block in blocks {
        let (s, c) = block.rotation;
        for dx in [-1., 1.] {
            for dy in [-1., 1.] {
                let x = dx * (block.radius[0] + 2.);
                let y = dy * (block.radius[1] + 2.);
                nodes.push([
                    block.center[0] + x * c + y * s,
                    block.center[1] - x * s + y * c,
                    0.,
                ]);
            }
        }
    }
    let mut dist = vec![f64::INFINITY; nodes.len()];
    let mut prev = vec![0; nodes.len()];
    let mut visited = vec![false; nodes.len()];
    dist[0] = 0.;
    loop {
        let i = (0..nodes.len())
            .filter(|&i| !visited[i] && dist[i].is_finite())
            .min_by(|&i, &j| {
                (dist[i] + length(nodes[i], b)).total_cmp(&(dist[j] + length(nodes[j], b)))
            })?;
        if i == 1 {
            break;
        }
        visited[i] = true;
        for (j, &pt) in nodes.iter().enumerate() {
            let cost = dist[i] + length(nodes[i], pt);
            if !visited[j] && cost < dist[j] && clear(nodes[i], pt) {
                prev[j] = i;
                dist[j] = cost;
            }
        }
    }
    let mut path = vec![b];
    let mut i = 1;
    while i != 0 {
        i = prev[i];
        path.push(nodes[i]);
    }
    path.reverse();
    Some(path)
}

struct Join {
    point: Waypoint,
    distance: f64,
    route: Vec<usize>,
}

impl Content {
    pub fn streets(&self) -> &[Street] {
        &self.index.streets
    }
    pub fn approach(&self, from: Id, to: Id) -> &[usize] {
        if self.ferry_bypass_leg(from, to).is_some() {
            return &[];
        }
        let child = if self.rooms[from].parent == to {
            from
        } else {
            to
        };
        &self.index.walks[child].segments
    }
    pub(crate) fn build_streets(&self, links: &mut [Link], districts: &[Id]) -> Vec<Street> {
        let mut streets = Vec::<Street>::new();
        for (parent, hub) in self.rooms.iter().enumerate() {
            if !hub.outdoor {
                continue;
            }
            let town = districts[parent];
            let root = links[parent].anchor;
            let mut joins = vec![Join {
                point: root,
                distance: 0.,
                route: vec![],
            }];
            let mut children: Vec<_> = (0..links.len())
                .filter(|&i| {
                    let r = &self.rooms[i];
                    i != parent
                        && r.parent == parent
                        && r.z == 0.
                        && districts[i] == town
                        && !matches!(r.portal, Portal::Trail | Portal::Sea)
                })
                .collect();
            children.retain(|&i| self.rooms[i].street.is_empty());
            // Establish civic streets first, then attach homes in increasing distance.
            children.sort_by_key(|&i| {
                (
                    self.rooms[i].rule() == Entry::Household,
                    length(links[i].anchor, root) as u64,
                )
            });
            for i in children {
                let r = &self.rooms[i];
                let road = r.rule() != Entry::Household;
                let blocks: Vec<_> = self
                    .rooms
                    .iter()
                    .enumerate()
                    .filter(|(j, b)| {
                        districts[*j] == town && *j != parent && b.z == 0. && !b.outdoor
                    })
                    .map(|(j, b)| Block {
                        center: [b.x, b.y, 0.],
                        radius: [b.width / 2. + 2., b.depth / 2. + 2.],
                        rotation: links[j].yaw.sin_cos(),
                    })
                    .collect();
                let link = &mut links[i];
                let mut points = vec![link.anchor];
                if let Some(door) = link.door {
                    points.extend([r.local(link.yaw, r.door_x, r.depth / 2. - 3.), door]);
                }
                let start = if link.door.is_some() {
                    r.local(link.yaw, r.door_x, r.depth / 2. + 5.)
                } else {
                    link.anchor
                };
                let mut options: Vec<_> = joins
                    .iter()
                    .enumerate()
                    .map(|(k, j)| (length(start, j.point) + 0.38 * j.distance, k))
                    .collect();
                options.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut best = f64::INFINITY;
                let mut choice = None;
                for (bound, k) in options {
                    if bound >= best {
                        break;
                    }
                    let j = &joins[k];
                    if let Some(path) = connect(start, j.point, &blocks) {
                        let cost = path.windows(2).map(|w| length(w[0], w[1])).sum::<f64>()
                            + 0.38 * j.distance;
                        if cost < best {
                            best = cost;
                            choice = Some((path, k));
                        }
                    }
                }
                let Some((path, k)) = choice else { continue };
                let mut route = joins[k].route.clone();
                let mut distance = joins[k].distance;
                for pair in path.windows(2).rev() {
                    let [a, b] = [pair[0], pair[1]];
                    let n = (length(a, b) / 32.).ceil() as usize;
                    let mut end = b;
                    for step in 1..=n {
                        let point = if step == n {
                            a
                        } else {
                            std::array::from_fn(|k| b[k] + (a[k] - b[k]) * step as f64 / n as f64)
                        };
                        distance += length(point, end);
                        route.insert(0, streets.len());
                        streets.push(Street {
                            a: point,
                            b: end,
                            town,
                            road,
                            trail: false,
                        });
                        if point != start || link.door.is_none() {
                            joins.push(Join {
                                point,
                                distance,
                                route: route.clone(),
                            });
                        }
                        end = point;
                    }
                }
                if let Some(door) = link.door {
                    route.insert(0, streets.len());
                    streets.push(Street {
                        a: door,
                        b: start,
                        town,
                        road,
                        trail: false,
                    });
                }
                for &id in &route {
                    points.push(streets[id].b);
                }
                link.segments = route;
                link.outward = Leg::new(points.clone());
                points.reverse();
                link.inward = Leg::new(points);
            }
        }
        // Lay the shared road before its frontage, so a doorstep borrows
        // the road's surface and adds only a narrow spur of its own.
        let mut authored: Vec<_> = self
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.street.is_empty())
            .collect();
        authored.sort_by_key(|&(_, r)| !r.street_road);
        let mut sections = Vec::<usize>::new();
        for (i, r) in authored {
            let link = &links[i];
            let mut points = vec![link.anchor];
            if let Some(door) = link.door {
                points.extend([r.local(link.yaw, r.door_x, r.depth / 2. - 3.), door]);
            }
            let first = points.len() - 1;
            points.extend(r.street.iter().map(|&[x, y]| [x, y, r.z]));
            points.push(links[r.parent].anchor);
            points.dedup();
            let road = r.street_road;
            let town = districts[i];
            let route = points[first..]
                .windows(2)
                .map(|w| {
                    let (a, b) = (w[0], w[1]);
                    if let Some(id) = sections.iter().copied().find(|&id| {
                        let s = &streets[id];
                        s.town == town && ((s.a == a && s.b == b) || (s.a == b && s.b == a))
                    }) {
                        return id;
                    }
                    let id = streets.len();
                    streets.push(Street {
                        a,
                        b,
                        road,
                        town,
                        trail: false,
                    });
                    sections.push(id);
                    id
                })
                .collect();
            let link = &mut links[i];
            link.segments = route;
            link.outward = Leg::new(points.clone());
            points.reverse();
            link.inward = Leg::new(points);
        }
        // Regional trails are streets too: the same ground, worn by the same
        // feet, however far from a door it lies.
        for (id, r) in self.rooms.iter().enumerate() {
            if !matches!(r.portal, Portal::Trail) || r.trail.len() < 2 {
                continue;
            }
            let leg = links[id].outward.points().to_vec();
            let mut route = vec![];
            for w in leg.windows(2) {
                if w[0] == w[1] {
                    continue;
                }
                route.push(streets.len());
                streets.push(Street {
                    a: w[0],
                    b: w[1],
                    town: districts[id],
                    road: false,
                    trail: true,
                });
            }
            links[id].segments = route;
        }
        streets
    }
}

impl Sim {
    pub(crate) fn walk_minutes(&self, from: Id, to: Id) -> Option<u64> {
        let ids = self.s.data.approach(from, to);
        if ids.is_empty() {
            return None;
        }
        let rain = geography::rain_mm(self.s.seed, self.s.clock.now / 1440) as f64;
        let mut equivalent_m = 0.;
        for &id in ids {
            let edge = &self.s.data.streets()[id];
            let state = self.s.surfaces[id];
            let penalty = if edge.road {
                state.wear as f64 / 150.
            } else {
                (100 - state.tread.min(100)) as f64 / 180. + rain / 60.
            };
            equivalent_m += length(edge.a, edge.b) * (1. + penalty);
        }
        Some(1 + (equivalent_m / 70.) as u64)
    }

    pub(crate) fn traffic(&mut self, from: Id, to: Id) {
        let ids: Vec<Id> = self.s.data.approach(from, to).to_vec();
        self.tread(ids);
    }

    /// One pass over these sections: counted, and trodden where not a road.
    pub(crate) fn tread(&mut self, ids: Vec<Id>) {
        for &id in &ids {
            let state = &mut self.s.surfaces[id];
            state.passes = state.passes.saturating_add(1);
            state.today = state.today.saturating_add(1);
            if !self.s.data.streets()[id].road {
                state.tread = state.tread.saturating_add(3).min(TREAD_MAX);
            }
        }
        for id in ids {
            self.note_trail(id);
        }
    }

    /// Log a trail section becoming well-trodden or fading, once each.
    pub(crate) fn note_trail(&mut self, id: Id) {
        if self.agents.is_empty() || self.s.data.streets()[id].road {
            return;
        }
        let s = self.s.surfaces[id];
        let faded = if !s.trodden && s.tread >= TREAD_MAX {
            false
        } else if s.trodden && s.tread == 0 {
            true
        } else {
            return;
        };
        self.s.surfaces[id].trodden = !faded;
        // An open-ground line wears and fades as one: it is told once, by its
        // first section, as the desire path it has become or ceased to be.
        if let Some(c) = self.s.data.crossing_of_section(id) {
            let x = &self.s.data.crossings()[c];
            if x.segments.first() != Some(&id) {
                return;
            }
            let rooms = &self.s.data.rooms;
            let detail = if faded {
                format!(
                    "The desire path across open ground from the {} to the {} has faded back into the grass after {} passes",
                    rooms[x.a].name, rooms[x.b].name, s.passes
                )
            } else {
                format!(
                    "Feet have worn a desire path across open ground from the {} to the {}: tread {}% after {} passes",
                    rooms[x.a].name, rooms[x.b].name, s.tread, s.passes
                )
            };
            let cause = self.get(0).cause;
            self.edit(0).cause = 0;
            self.log(
                0,
                "trail",
                if faded { "faded" } else { "trodden" },
                None,
                detail,
                Payload::Trail {
                    section: id,
                    passes: s.passes,
                    faded,
                },
                vec![],
            );
            self.edit(0).cause = cause;
            return;
        }
        let name = self
            .section_name(id)
            .replacen("road section", "trail section", 1);
        let detail = if faded {
            format!(
                "{name} has faded back to bare ground after {} passes",
                s.passes
            )
        } else {
            format!(
                "{name} is well-trodden: tread {}% after {} passes",
                s.tread, s.passes
            )
        };
        let cause = self.get(0).cause;
        self.edit(0).cause = 0;
        self.log(
            0,
            "trail",
            if faded { "faded" } else { "trodden" },
            None,
            detail,
            Payload::Trail {
                section: id,
                passes: s.passes,
                faded,
            },
            vec![],
        );
        self.edit(0).cause = cause;
    }

    /// Per town: how many trail sections are well-trodden and how many
    /// established ones are fading. Read-only and deterministic (by town id).
    pub fn trail_summary(&self) -> Vec<TrailSummary> {
        let mut out: Vec<TrailSummary> = vec![];
        for (street, s) in self.s.data.streets().iter().zip(&self.s.surfaces) {
            if street.road {
                continue;
            }
            let well = s.tread >= TREAD_MAX;
            let fading = s.trodden && !well;
            if !well && !fading {
                continue;
            }
            let at = match out.iter().position(|t| t.town == street.town) {
                Some(k) => k,
                None => {
                    out.push(TrailSummary {
                        town: street.town,
                        ..Default::default()
                    });
                    out.len() - 1
                }
            };
            out[at].well_trodden += well as usize;
            out[at].fading += fading as usize;
        }
        out.sort_by_key(|t| t.town);
        out
    }

    pub(crate) fn weather_streets(&mut self, day: u64) {
        let rain = geography::rain_mm(self.s.seed, day);
        for (street, s) in self.s.data.streets().iter().zip(&mut self.s.surfaces) {
            if street.road {
                // Feet wear a road down far faster in the wet.
                let wear = (rain / 4 + s.today.min(500) * (3 + rain) / PASSES_PER_WEAR)
                    .min(DAILY_WEAR_CAP);
                s.wear = s.wear.saturating_add(wear as u8).min(100);
            } else {
                s.tread = s.tread.saturating_sub(6 + (rain / 4) as u8);
            }
            s.today = 0;
        }
        for id in 0..self.s.surfaces.len() {
            self.note_trail(id);
        }
        self.report_worn_roads();
    }

    /// The workplace in this town whose material mends its roads.
    pub(crate) fn mending_bench(&self, town: Id) -> Option<Id> {
        self.s
            .data
            .resources
            .iter()
            .find(|r| {
                matches!(r.key.as_str(), "basalt" | "reclaimed-steel")
                    && self.s.data.district(r.work) == town
            })
            .map(|r| r.work)
    }

    /// The material this workplace mends roads with, if a patch's worth can be
    /// spared: from the store above its daily use, else from the pile of the
    /// last shifts' harvest still waiting to be hauled. `true` means the store.
    pub(crate) fn repair_material(&self, work: Id) -> Option<(Id, bool)> {
        let (j, r) = self.s.data.resources.iter().enumerate().find(|(_, r)| {
            r.work == work && matches!(r.key.as_str(), "basalt" | "reclaimed-steel")
        })?;
        let stock = &self.s.resources[j];
        if stock.stored.saturating_sub(r.daily_use) >= REPAIR_KG {
            Some((j, true))
        } else if self.unreserved_harvest(j) >= REPAIR_KG {
            Some((j, false))
        } else {
            None
        }
    }

    /// The worst worn road section in a town: most wear, then most passes,
    /// then the lowest section number.
    pub(crate) fn worn_section(&self, town: Id) -> Option<Id> {
        self.s
            .data
            .streets()
            .iter()
            .zip(&self.s.surfaces)
            .enumerate()
            .filter(|(_, (s, w))| w.wear >= ROAD_WORN && s.town == town && s.road)
            .max_by_key(|(k, (_, w))| (w.wear, w.passes, std::cmp::Reverse(*k)))
            .map(|(k, _)| k)
    }

    /// Road work waiting at this bench: the section, the material, and
    /// whether the material comes from the store.
    pub(crate) fn road_work(&self, work: Id) -> Option<(Id, Id, bool)> {
        let (resource, store) = self.repair_material(work)?;
        let section = self.worn_section(self.s.data.district(work))?;
        Some((section, resource, store))
    }

    /// A road section named by the civic door its street leads to.
    pub(crate) fn section_name(&self, id: Id) -> String {
        let d = &self.s.data;
        let town = d
            .settlements
            .get(d.streets()[id].town)
            .map_or("town", |t| t.name.as_str());
        let door = (0..d.rooms.len()).find(|&r| {
            let parent = d.rooms[r].parent;
            parent != r
                && d.rooms[r].rule() != Entry::Household
                && d.approach(r, parent).contains(&id)
        });
        match door {
            Some(r) => format!(
                "road section {} to the {} ({town})",
                id + 1,
                d.rooms[r].name
            ),
            None => format!("road section {} ({town})", id + 1),
        }
    }

    /// Report every road section that has newly worn past `ROAD_WORN`. The
    /// report is laid at the town's mending bench, so the repair that follows
    /// can name it as its cause.
    pub(crate) fn report_worn_roads(&mut self) {
        if self.agents.is_empty() {
            return;
        }
        let fresh: Vec<Id> = self
            .s
            .data
            .streets()
            .iter()
            .zip(&self.s.surfaces)
            .enumerate()
            .filter(|(_, (s, w))| s.road && w.wear >= ROAD_WORN && w.worn == 0)
            .map(|(k, _)| k)
            .collect();
        for k in fresh {
            let bench = self.mending_bench(self.s.data.streets()[k].town);
            let actor = bench
                .and_then(|w| {
                    self.s
                        .data
                        .active_residents()
                        .find(|p| p.job == w)
                        .map(|p| p.id)
                })
                .filter(|&a| a < self.agents.len())
                .unwrap_or(0);
            let s = self.s.surfaces[k];
            let whose = match bench {
                Some(w) => format!("; work for the {}", self.s.data.rooms[w].name),
                None => "; no bench in town mends roads".into(),
            };
            let detail = format!(
                "{} has worn rough: {} passes, wear {}%{whose}",
                self.section_name(k),
                s.passes,
                s.wear
            );
            // The report is the world's, not a thread of the bench worker's
            // own doings: it neither inherits nor leaves behind their cause.
            let cause = self.get(actor).cause;
            self.edit(actor).cause = 0;
            let id = self.log(
                actor,
                "roads",
                "worn",
                None,
                detail,
                Payload::Worn {
                    section: k,
                    passes: s.passes,
                    wear: s.wear,
                },
                vec![],
            );
            self.edit(actor).cause = cause;
            self.s.surfaces[k].worn = id;
        }
    }

    /// A workshop shift patches the town's worst worn road section before it
    /// turns to its bench, spending the workplace's own material.
    pub(crate) fn maintain(&mut self, i: Id, work: Id) -> bool {
        let Some((id, resource, store)) = self.road_work(work) else {
            return false;
        };
        if self.s.data.resources[resource].key == "basalt" {
            return false;
        }
        if store && self.patch_would_starve_bench(i, work, resource) {
            // The road waits for a later shift; this one makes the tool.
            return false;
        }
        let stock = &mut self.s.resources[resource];
        if store {
            stock.stored -= REPAIR_KG;
        } else {
            stock.gathered -= REPAIR_KG;
        }
        self.apply_road_patch(i, id, resource, store);
        true
    }

    /// Whether spending a patch's worth of `resource` from the store would
    /// leave a tool this resident could make at their bench right now short.
    /// When a smith has just carried steel back for the tongs, that steel is
    /// meant for the tongs: patching first would leave the store short again,
    /// and the day's use at midnight would undo the trip. With an ordinary
    /// store (hundreds of kilograms) this never holds, so road repairs keep
    /// their usual pace.
    fn patch_would_starve_bench(&self, i: Id, work: Id, resource: Id) -> bool {
        let stored = self.s.resources[resource].stored;
        let keep = self.s.data.resources[resource]
            .daily_use
            .saturating_add(self.commission_reserve(resource));
        self.s.data.recipes.iter().any(|recipe| {
            recipe.work_room == work
                && self.may_make(i, recipe)
                && self.recipe_ready(recipe)
                && recipe.inputs.iter().any(|input| {
                    input.resource_id == resource
                        && stored < input.kg.saturating_add(keep).saturating_add(REPAIR_KG)
                })
        })
    }

    fn apply_road_patch(&mut self, i: Id, id: Id, resource: Id, store: bool) {
        let work = self.s.data.resources[resource].work;
        let s = &mut self.s.surfaces[id];
        let before = s.wear;
        s.wear = s.wear.saturating_sub(REPAIR_LIFT);
        s.repairs = s.repairs.saturating_add(1);
        let s = *s;
        if s.wear < ROAD_WORN {
            self.s.surfaces[id].worn = 0;
        }
        let now = self.s.clock.now;
        let note = format!(
            "{} of the {} patched {} on the day-{} shift at {:02}:{:02}: spent {} kg {} from the {}; wear {}% -> {}% after {} passes (repair {})",
            self.s.data.people[i].name,
            self.s.data.rooms[work].name,
            self.section_name(id),
            now / 1440 + 1,
            now % 1440 / 60,
            now % 60,
            REPAIR_KG,
            self.s.data.resources[resource].name,
            if store { "store" } else { "pile awaiting haul" },
            before,
            s.wear,
            s.passes,
            s.repairs,
        );
        let parents = if s.worn > 0 { vec![s.worn] } else { vec![] };
        self.log(
            i,
            "roads",
            "repair",
            None,
            note,
            Payload::Repair {
                section: id,
                resource,
                kg: REPAIR_KG,
            },
            parents,
        );
    }
}

const PATCH_MINUTES: Minute = 55;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum PatchStage {
    Collect,
    ToRoad,
    Approach,
    Patching,
    Return,
}

/// The section claim and the load in the worker's hands. Stock leaves its
/// source at pickup and is spent when the patch is finished.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct RoadPatch {
    section: Id,
    door: Id,
    resource: Id,
    source: Id,
    store: bool,
    stage: PatchStage,
}

#[derive(Clone, Copy, Debug)]
pub struct RoadPatchView(RoadPatch);

impl RoadPatchView {
    pub fn load(self) -> Option<Id> {
        matches!(self.0.stage, PatchStage::ToRoad | PatchStage::Approach).then_some(self.0.resource)
    }

    pub fn laid_out(self) -> Option<Id> {
        self.working().then_some(self.0.resource)
    }

    pub fn working(self) -> bool {
        self.0.stage == PatchStage::Patching
    }

    pub fn pose(self, data: &Content, room: Id, t: f64) -> Option<(Waypoint, f64, bool)> {
        let stage = self.0.stage;
        if !matches!(
            stage,
            PatchStage::Approach | PatchStage::Patching | PatchStage::Return
        ) {
            return None;
        }
        let mut leg = self.0.path(data, room);
        if stage == PatchStage::Return {
            let mut points = leg.points().to_vec();
            points.reverse();
            leg = Leg::new(points);
        }
        let (point, heading) = leg.sample(if self.working() { 1. } else { t });
        Some((point, heading, !self.working()))
    }
}

impl RoadPatch {
    pub(crate) fn validate(data: &Content, agents: &[Agent]) -> Result<(), String> {
        let mut claims = std::collections::BTreeSet::new();
        for (i, a) in agents.iter().enumerate() {
            let Some(patch) = a.road_patch else { continue };
            let valid_resource = data.resources.get(patch.resource).is_some_and(|r| {
                r.key == "basalt"
                    && r.work == data.people[i].job
                    && patch.source
                        == if patch.store {
                            r.destination_room.unwrap_or(r.work)
                        } else {
                            r.field.unwrap_or(r.work)
                        }
            });
            let valid_site = data.rooms.get(patch.door).is_some_and(|room| {
                let hub = room.parent;
                patch.door != hub
                    && data.rooms[hub].outdoor
                    && data.approach(patch.door, hub).contains(&patch.section)
                    && data.streets()[patch.section].road
                    && match patch.stage {
                        PatchStage::Collect | PatchStage::ToRoad => {
                            a.act == Travel || (a.act == Wait && a.crowd_wait.is_some())
                        }
                        _ => a.act == Wait && a.room == hub && a.target == hub,
                    }
            });
            if !valid_resource
                || !valid_site
                || (patch.stage != PatchStage::Return && !claims.insert(patch.section))
            {
                return Err("invalid road patch assignment".into());
            }
        }
        Ok(())
    }

    fn path(self, data: &Content, hub: Id) -> Leg {
        let mut points = vec![data.anchor(hub)];
        for &id in data.approach(self.door, hub).iter().rev() {
            let street = &data.streets()[id];
            if id == self.section {
                points.push(std::array::from_fn(|k| (street.a[k] + street.b[k]) / 2.));
                break;
            }
            let at = *points.last().unwrap();
            points.push(if street.b == at { street.a } else { street.b });
        }
        Leg::new(points)
    }
}

impl Sim {
    pub fn road_patch_view(&self, i: Id) -> Option<RoadPatchView> {
        self.get(i).road_patch.map(RoadPatchView)
    }

    fn patch_holder(&self, section: Id) -> Option<Id> {
        self.agents.iter().position(|a| {
            a.road_patch
                .is_some_and(|p| p.section == section && p.stage != PatchStage::Return)
        })
    }

    pub(crate) fn start_road_patch(&mut self, i: Id, work: Id) -> bool {
        if self.s.data.people[i].job != work || self.s.data.people[i].machine.is_some() {
            return false;
        }
        // A pooled cart load goes to the store before more road crews are sent
        // to fetch small loads directly from the cut.
        if self.basalt_cart_ready(i, work) {
            return false;
        }
        let Some(resource) = self
            .s
            .data
            .resources
            .iter()
            .position(|r| r.work == work && r.key == "basalt")
        else {
            return false;
        };
        let data = &self.s.data;
        let town = data.district(work);
        if self.worn_section(town).is_none() {
            return false;
        }
        let material = self.repair_material(work);
        if material.is_some_and(|(_, from_store)| !from_store)
            && self.has_basalt_cart(i, work, resource)
        {
            return false;
        }
        let r = &data.resources[resource];
        let source = match material {
            Some((_, true)) => r.destination_room.unwrap_or(work),
            Some((_, false)) => r.field.unwrap_or(work),
            None => work,
        };
        if self.access(i, work, source, Some(Wait)).is_err() {
            return false;
        }
        let site = data
            .rooms
            .iter()
            .enumerate()
            .filter_map(|(door, room)| {
                let hub = room.parent;
                if door == hub || data.district(hub) != town || !data.rooms[hub].outdoor {
                    return None;
                }
                let section = data
                    .approach(door, hub)
                    .iter()
                    .copied()
                    .filter(|&id| {
                        let w = self.s.surfaces[id];
                        data.streets()[id].road
                            && w.worn != 0
                            && w.wear >= ROAD_WORN
                            && self.patch_holder(id).is_none()
                    })
                    .max_by_key(|&id| self.road_patch_priority(id))?;
                self.access(i, source, hub, Some(Wait)).ok()?;
                Some((section, door))
            })
            .max_by_key(|&(section, door)| {
                (self.road_patch_priority(section), std::cmp::Reverse(door))
            });
        let Some((section, door)) = site else {
            return false;
        };
        let Some((_, store)) = material else {
            self.note_basalt_shortage(i, section);
            return false;
        };
        if reservation::reserve(self.patch_holder(section), i).is_none() {
            return false;
        }
        self.edit(i).road_patch = Some(RoadPatch {
            section,
            door,
            resource,
            source,
            store,
            stage: PatchStage::Collect,
        });
        self.continue_road_patch(i)
    }

    fn road_patch_priority(&self, id: Id) -> (u8, u64, std::cmp::Reverse<Id>) {
        let w = self.s.surfaces[id];
        (w.wear, w.passes, std::cmp::Reverse(id))
    }

    fn note_basalt_shortage(&mut self, i: Id, section: Id) {
        let worn = self.s.surfaces[section].worn;
        if self
            .s
            .events
            .iter()
            .rev()
            .take_while(|e| e.id > worn)
            .any(|e| e.system == "roads" && e.kind == "shortage" && e.parents.contains(&worn))
        {
            return;
        }
        self.log(
            i,
            "roads",
            "shortage",
            None,
            format!(
                "{} needs {} kg of basalt to patch {}.",
                self.s.data.people[i].name,
                REPAIR_KG,
                self.section_name(section)
            ),
            Payload::Failure,
            vec![worn],
        );
    }

    pub(crate) fn continue_road_patch(&mut self, i: Id) -> bool {
        let Some(patch) = self.get(i).road_patch else {
            return false;
        };
        if self.get(i).crowd_wait.is_some() {
            return self.continue_crowd_wait(i);
        }
        let here = self.get(i).room;
        let hub = self.s.data.rooms[patch.door].parent;
        match patch.stage {
            PatchStage::Collect if here != patch.source => self.walk_for_patch(i, patch.source),
            PatchStage::Collect => {
                let available = self.repair_material(self.s.data.resources[patch.resource].work);
                if patch.store && available == Some((patch.resource, true)) {
                    self.s.resources[patch.resource].stored -= REPAIR_KG;
                } else if !patch.store && self.unreserved_harvest(patch.resource) >= REPAIR_KG {
                    self.s.resources[patch.resource].gathered -= REPAIR_KG;
                } else {
                    self.note_basalt_shortage(i, patch.section);
                    self.cancel_road_patch(i);
                    return false;
                }
                self.edit(i).road_patch.as_mut().unwrap().stage = PatchStage::ToRoad;
                return self.continue_road_patch(i);
            }
            PatchStage::ToRoad if here != hub => self.walk_for_patch(i, hub),
            PatchStage::ToRoad => self.start_patch_leg(i, patch, PatchStage::Approach),
            PatchStage::Approach => {
                self.start(i, Wait, hub, PATCH_MINUTES);
                self.edit(i).road_patch.as_mut().unwrap().stage = PatchStage::Patching;
            }
            PatchStage::Patching => {
                if reservation::commit(self.patch_holder(patch.section), i, || {
                    if self.s.surfaces[patch.section].wear < ROAD_WORN {
                        return None;
                    }
                    self.apply_road_patch(i, patch.section, patch.resource, patch.store);
                    Some(())
                })
                .is_none()
                {
                    self.cancel_road_patch(i);
                    return false;
                }
                self.pay_work(i);
                self.start_patch_leg(i, patch, PatchStage::Return);
            }
            PatchStage::Return => {
                self.edit(i).road_patch = None;
                return false;
            }
        }
        true
    }

    fn walk_for_patch(&mut self, i: Id, to: Id) {
        self.run_activity_plan(
            i,
            Plan {
                visit: None,
                packed: None,
                act: Wait,
                to,
                peer: None,
                score: 0,
                errand: None,
                chore: None,
                why: None,
            },
        );
    }

    fn start_patch_leg(&mut self, i: Id, patch: RoadPatch, stage: PatchStage) {
        let here = self.get(i).room;
        let length = patch.path(&self.s.data, here).length();
        let minutes = self
            .paced_minutes(i, self.weather_drag((length / 60.).ceil() as Minute))
            .max(2);
        self.edit(i).plan = None;
        self.start(i, Wait, here, minutes);
        self.edit(i).road_patch.as_mut().unwrap().stage = stage;
    }

    pub(crate) fn cancel_road_patch(&mut self, i: Id) {
        let Some(patch) = self.get(i).road_patch else {
            return;
        };
        if patch.stage != PatchStage::Return {
            reservation::release(self.patch_holder(patch.section), i, || {
                self.edit(i).road_patch = None;
            });
        } else {
            self.edit(i).road_patch = None;
        }
        if matches!(
            patch.stage,
            PatchStage::ToRoad | PatchStage::Approach | PatchStage::Patching
        ) {
            let stock = &mut self.s.resources[patch.resource];
            if patch.store {
                stock.stored += REPAIR_KG;
            } else {
                stock.gathered += REPAIR_KG;
            }
        }
        self.edit(i).plan = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_approaches_reach_every_local_door() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let mut usage = vec![0; d.streets().len()];
        for (i, r) in d.rooms.iter().enumerate() {
            if r.parent == i
                || d.district(i) != d.district(r.parent)
                || r.z != 0.
                || matches!(r.portal, Portal::Sea)
            {
                continue;
            }
            let route = d.approach(i, r.parent);
            if !d.rooms[r.parent].outdoor {
                // Indoor rooms connect by a walking leg, not a street.
                assert!(route.is_empty(), "{}", r.name);
                continue;
            }
            assert!(!route.is_empty(), "{}", r.name);
            let mut point = d.door(i).unwrap_or(d.anchor(i));
            for &j in route {
                usage[j] += 1;
                let edge = &d.streets()[j];
                assert!(point == edge.a || point == edge.b);
                assert_eq!(d.district(i), edge.town);
                assert!(length(edge.a, edge.b) > 0.);
                point = if point == edge.a { edge.b } else { edge.a };
            }
            assert_eq!(point, d.anchor(r.parent));
        }
        assert!(usage.iter().any(|&n| n >= 4));
    }

    #[test]
    fn passage_speeds_a_trail_and_abandonment_erases_it() {
        let mut sim = Sim::new(42, VILLAGE);
        // The Cape path is long enough for tread to change the time in whole
        // minutes and has no roads whose wear would survive abandonment.
        let yard = crate::tests::room(&sim.s.data, "light-yard");
        let parent = sim.s.data.rooms[yard].parent;
        let sections = sim.s.data.approach(yard, parent);
        assert!(!sections.is_empty());
        assert!(sections.iter().all(|&id| sim.s.data.streets()[id].trail));
        let before = sim.walk_minutes(yard, parent).unwrap();
        for _ in 0..40 {
            sim.traffic(yard, parent);
        }
        assert!(sim.walk_minutes(yard, parent).unwrap() < before);
        for day in 0..20 {
            sim.weather_streets(day);
        }
        assert_eq!(sim.walk_minutes(yard, parent), Some(before));
    }

    fn trail_events(sim: &Sim, kind: &str) -> usize {
        sim.s
            .events
            .iter()
            .filter(|e| e.system == "trail" && e.kind == kind)
            .count()
    }

    /// A home whose doorway approach is all trail, so every section can tread.
    /// Roster slot 0 no longer works: Tern's door now opens straight onto
    /// the Market Walk, and road sections never tread.
    fn trail_home(sim: &Sim) -> (Id, Id) {
        let d = &sim.s.data;
        d.people
            .iter()
            .map(|p| (p.home, d.rooms[p.home].parent))
            .find(|&(home, parent)| {
                let sections = d.approach(home, parent);
                !sections.is_empty() && sections.iter().all(|&s| !d.streets()[s].road)
            })
            .expect("some home has a trail to its doorway")
    }

    #[test]
    fn trail_becoming_well_trodden_is_logged_once() {
        let mut sim = Sim::new(42, VILLAGE);
        let (home, parent) = trail_home(&sim);
        let before = trail_events(&sim, "trodden");
        for _ in 0..60 {
            sim.traffic(home, parent);
        }
        let n = sim.s.data.approach(home, parent).len();
        assert!(n > 0);
        assert_eq!(trail_events(&sim, "trodden"), before + n);
        let summary = sim.trail_summary();
        assert_eq!(summary.iter().map(|t| t.well_trodden).sum::<usize>(), n);
        assert_eq!(summary.iter().map(|t| t.fading).sum::<usize>(), 0);
    }

    #[test]
    fn trail_abandoned_fades_and_summary_tells_it_from_a_used_one() {
        let mut sim = Sim::new(42, VILLAGE);
        let (home, parent) = trail_home(&sim);
        for _ in 0..60 {
            sim.traffic(home, parent);
        }
        let n = sim.s.data.approach(home, parent).len();
        // One day of rain-free decay leaves it established but fading.
        sim.s.surfaces[sim.s.data.approach(home, parent)[0]].tread = 40;
        sim.weather_streets(0);
        let s = sim.trail_summary();
        assert!(s.iter().map(|t| t.fading).sum::<usize>() >= 1);
        assert!(s.iter().map(|t| t.well_trodden).sum::<usize>() <= n - 1);
        for day in 1..30 {
            sim.weather_streets(day);
        }
        assert_eq!(trail_events(&sim, "faded"), n);
        assert!(
            sim.trail_summary()
                .iter()
                .all(|t| t.well_trodden + t.fading == 0)
        );
        // Fading is reported once only.
        sim.weather_streets(31);
        assert_eq!(trail_events(&sim, "faded"), n);
    }

    fn worn_reports(sim: &Sim) -> usize {
        sim.s
            .events
            .iter()
            .filter(|e| e.system == "roads" && e.kind == "worn")
            .count()
    }

    /// The basalt bench, its first worker, and a road section in its town.
    fn mending_setup(sim: &Sim) -> (Id, Id, Id, Id) {
        let resource = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.key == "basalt")
            .unwrap();
        let work = sim.s.data.resources[resource].work;
        let worker = sim
            .s
            .data
            .people
            .iter()
            .position(|p| p.job == work)
            .unwrap();
        let town = sim.s.data.district(work);
        let id = sim
            .s
            .data
            .streets()
            .iter()
            .position(|s| s.town == town && s.road)
            .unwrap();
        (resource, work, worker, id)
    }

    #[test]
    fn roads_section_is_reported_once_when_it_crosses_the_worn_line() {
        let mut sim = Sim::new(42, VILLAGE);
        let (_, _, _, id) = mending_setup(&sim);
        let before = worn_reports(&sim);
        sim.s.surfaces[id].wear = ROAD_WORN - 1;
        sim.s.surfaces[id].passes = 321;
        sim.report_worn_roads();
        assert_eq!(worn_reports(&sim), before);
        assert_eq!(sim.s.surfaces[id].worn, 0);

        sim.s.surfaces[id].wear = ROAD_WORN;
        sim.report_worn_roads();
        assert_eq!(worn_reports(&sim), before + 1);
        let e = sim.s.events.back().unwrap();
        assert!(matches!(
            e.payload,
            Payload::Worn { section, passes: 321, wear } if section == id && wear == ROAD_WORN
        ));
        assert!(
            e.detail.contains(&format!("road section {}", id + 1)),
            "{}",
            e.detail
        );
        assert!(e.detail.contains("321 passes"), "{}", e.detail);
        assert_eq!(sim.s.surfaces[id].worn, e.id);

        // Still worn the next day: no second report.
        sim.report_worn_roads();
        assert_eq!(worn_reports(&sim), before + 1);
    }

    #[test]
    fn roads_busy_traffic_wears_a_section_worn_within_days() {
        let mut sim = Sim::new(42, VILLAGE);
        let (_, _, _, busy) = mending_setup(&sim);
        let quiet = (0..sim.s.data.streets().len())
            .find(|&k| k != busy && sim.s.data.streets()[k].road)
            .unwrap();
        for day in 0..2 {
            sim.s.surfaces[busy].today = 300;
            sim.weather_streets(day);
        }
        assert!(
            sim.s.surfaces[busy].wear >= ROAD_WORN,
            "{:?}",
            sim.s.surfaces[busy]
        );
        assert!(sim.s.surfaces[busy].worn > 0);
        assert!(sim.s.surfaces[quiet].wear < ROAD_WORN);
        assert_eq!(sim.s.surfaces[quiet].worn, 0);
        assert!(worn_reports(&sim) >= 1);
    }

    #[test]
    fn basalt_patch_finishes_at_the_worn_section() {
        for (stored, gathered) in [(40, 0), (0, 5), (0, 0)] {
            let sim = Sim::new(42, VILLAGE);
            let (resource, work, worker, id) = mending_setup(&sim);
            let (mut state, mut agents) = sim.snapshot();
            if gathered > 0 {
                // Without a cart, the road crew collects its patch directly
                // from the cut. With a cart, the load goes to the store first.
                let cart = state.data.item_id("hand-cart").unwrap();
                state.things.retain(|thing| thing.item != Some(cart));
            }
            state.clock.now = 600;
            for a in &mut agents {
                a.act = Wait;
                a.start = 600;
                a.end = 1200;
                a.target = a.room;
            }
            agents[worker].room = work;
            agents[worker].target = work;
            agents[worker].end = 601;
            state.resources[resource].stored = stored;
            state.resources[resource].gathered = gathered;
            state.surfaces[id].wear = 70;
            state.assigned.insert(
                worker,
                Plan {
                    visit: None,
                    packed: None,
                    act: Work,
                    to: work,
                    peer: None,
                    score: 0,
                    errand: None,
                    chore: None,
                    why: None,
                },
            );
            let mut sim = Sim::restore(state, agents).unwrap();
            sim.report_worn_roads();
            let worn = sim.s.surfaces[id].worn;
            sim.advance(601);
            if stored + gathered == 0 {
                assert!(sim.get(worker).road_patch.is_none());
                sim.advance(sim.get(worker).end);
                assert_eq!(sim.s.surfaces[id].wear, 70);
                assert_eq!(sim.s.surfaces[id].repairs, 0);
                assert!(sim.s.events.iter().any(|e| {
                    e.kind == "shortage" && e.detail.contains("basalt") && e.parents.contains(&worn)
                }));
                continue;
            }

            for _ in 0..30 {
                let patch = sim
                    .road_patch_view(worker)
                    .expect("the shift dispatched a patch");
                if patch.working() {
                    break;
                }
                assert_eq!(sim.s.surfaces[id].wear, 70);
                sim.advance(sim.get(worker).end);
            }
            assert!(sim.road_patch_view(worker).unwrap().working());
            assert_eq!(sim.s.surfaces[id].repairs, 0);
            assert_eq!(sim.s.surfaces[id].wear, 70);
            let street = &sim.s.data.streets()[id];
            let midpoint = std::array::from_fn(|k| (street.a[k] + street.b[k]) / 2.);
            assert!(length(sim.position(worker).xyz, midpoint) < 0.001);
            let stock = &sim.s.resources[resource];
            assert_eq!(stock.stored + stock.gathered, stored + gathered - REPAIR_KG);

            let (state, agents) = sim.snapshot();
            let mut sim = Sim::restore(state, agents).unwrap();
            sim.advance(sim.get(worker).end);
            let s = sim.s.surfaces[id];
            assert_eq!((s.repairs, s.wear, s.worn), (1, 20, 0));
            sim.advance(sim.get(worker).end);
            let repairs: Vec<_> = sim
                .s
                .events
                .iter()
                .filter(|e| {
                    matches!(e.payload, Payload::Repair { section, resource: r, kg: REPAIR_KG }
                    if section == id && r == resource)
                })
                .collect();
            assert_eq!(repairs.len(), 1);
            assert_eq!(repairs[0].actor, worker);
            assert!(repairs[0].parents.contains(&worn));
        }
    }
}
