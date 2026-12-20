//! Regional surface drainage. Surveyed sites remain in their authored positions.
use super::relief;
use crate::{Landmark, Resource, draw};
use std::{cmp::Reverse, collections::BinaryHeap};

const W: usize = 211;
const H: usize = 121;
const STEP: f64 = 200.;

fn point(i: usize) -> (f64, f64) {
    (
        (i % W) as f64 * STEP - 11000.,
        (i / W) as f64 * STEP - 13000.,
    )
}

fn neighbors(i: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % W, i / W);
    (y.saturating_sub(1)..=(y + 1).min(H - 1))
        .flat_map(move |row| {
            (x.saturating_sub(1)..=(x + 1).min(W - 1)).map(move |col| row * W + col)
        })
        .filter(move |&j| j != i)
}

pub struct Drainage {
    area: Vec<u32>,
    downstream: Vec<usize>,
    depth_cm: Vec<i32>,
}

impl Drainage {
    pub(crate) fn new(seed: u64) -> Self {
        let mut level: Vec<_> = (0..W * H)
            .map(|i| {
                let (x, y) = point(i);
                (relief(seed, x, y) * 100.).round().max(0.) as i32
            })
            .collect();
        let mut area: Vec<_> = level.iter().map(|&z| u32::from(z > 0)).collect();
        let mut depth_cm = vec![0; W * H];
        let mut downstream = vec![usize::MAX; W * H];
        let mut queue = BinaryHeap::new();
        // Start at marine outlets. Priority-Flood raises enclosed pits to their spill level.
        for i in 0..W * H {
            if level[i] == 0 {
                downstream[i] = i;
                if neighbors(i).any(|j| level[j] > 0) {
                    queue.push(Reverse((0, i)));
                }
            }
        }
        let mut order = Vec::new();
        while let Some(Reverse((z, i))) = queue.pop() {
            if z > 0 {
                order.push(i);
            }
            for j in neighbors(i) {
                if downstream[j] != usize::MAX {
                    continue;
                }
                downstream[j] = i;
                depth_cm[j] = (z - level[j]).max(0);
                level[j] += depth_cm[j];
                queue.push(Reverse((level[j], j)));
            }
        }
        // Prefer the steepest D8 descent. On flats retain the earlier flood parent.
        for i in order.into_iter().rev() {
            let mut best = 0;
            for j in neighbors(i) {
                let drop = i64::from(level[i] - level[j]);
                let diagonal = i % W != j % W && i / W != j / W;
                let grade = drop * if diagonal { 707 } else { 1000 };
                if grade > best {
                    best = grade;
                    downstream[i] = j;
                }
            }
            area[downstream[i]] += area[i];
        }
        Self {
            area,
            downstream,
            depth_cm,
        }
    }

    pub fn channels(&self) -> impl Iterator<Item = ((f64, f64), (f64, f64), u32)> + '_ {
        self.area.iter().enumerate().filter_map(|(i, &n)| {
            let j = self.downstream[i];
            (n >= 20 && i != j).then(|| (point(i), point(j), n))
        })
    }

    pub fn pools(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.depth_cm
            .iter()
            .enumerate()
            .filter_map(|(i, &d)| (d >= 150).then(|| point(i)))
    }

    /// Centres of the land cells whose water leaves through the cell nearest
    /// `(x, y)`, that cell included: one stream's whole catchment on the
    /// drainage lattice. Empty when the point is off the map or in the sea.
    pub fn catchment(&self, x: f64, y: f64) -> Vec<(f64, f64)> {
        let (cx, cy) = (((x + 11000.) / STEP).round(), ((y + 13000.) / STEP).round());
        if cx < 0. || cy < 0. || cx >= W as f64 || cy >= H as f64 {
            return vec![];
        }
        let outlet = cy as usize * W + cx as usize;
        if self.downstream[outlet] == outlet {
            return vec![];
        }
        (0..W * H)
            .filter(|&start| {
                let mut i = start;
                // Every land cell reaches the sea in fewer steps than there are cells.
                for _ in 0..W * H {
                    if i == outlet {
                        return true;
                    }
                    let next = self.downstream[i];
                    if next == i || next == usize::MAX {
                        return false;
                    }
                    i = next;
                }
                false
            })
            .map(point)
            .collect()
    }

    // Snap to the strongest local drainage within two cells of the surveyed spring.
    pub fn catchment_ha(&self, site: &Landmark) -> u32 {
        let x = ((site.x + 11000.) / STEP).round() as usize;
        let y = ((site.y + 13000.) / STEP).round() as usize;
        if x >= W || y >= H {
            return 0;
        }
        let center = y * W + x;
        neighbors(center)
            .flat_map(neighbors)
            .filter(|&i| {
                let (x, y) = point(i);
                self.downstream[i] != i && (site.x - x).hypot(site.y - y) <= STEP * 2.
            })
            .map(|i| self.area[i] * 4)
            .max()
            .unwrap_or(0)
    }

    pub fn renewal(&self, seed: u64, day: u64, r: &Resource, site: &Landmark) -> usize {
        if matches!(r.key.as_str(), "wild-berries" | "sea-beet") {
            return (r.renew as u128 * land_crop_percent(day % 365) as u128 / 100) as usize;
        }
        if r.key != "spring-water" {
            return r.renew;
        }
        let ha = self.catchment_ha(site).min(200);
        // A small perennial contribution plus delayed infiltration over three days.
        let rain: u32 = (1..=3)
            .map(|lag| rain_mm(seed, day.wrapping_sub(lag)))
            .sum();
        let percent = (12 + ha / 5 + rain * 3).min(100);
        (r.renew as u128 * percent as u128 / 100) as usize
    }
}

/// Share of the daily renewal that berries and sea beet get on `doy` (day of the
/// year, `day % 365`, where day 0 is 1 January as in the ecology code). Nothing
/// regrows from November (day 334) through May (day 150); it ramps up to full
/// by day 196, holds to day 243, then ramps down to nothing by day 334.
fn land_crop_percent(doy: u64) -> u64 {
    match doy {
        151..=195 => (doy - 151) * 100 / 45,
        196..=243 => 100,
        244..=333 => (334 - doy) * 100 / 91,
        _ => 0,
    }
}

/// Local scenario forcing, including the two days preceding the start.
pub fn rain_mm(seed: u64, day: u64) -> u32 {
    let roll = draw(seed, 8810, day) % 100;
    match roll {
        0..=34 => 0,
        35..=79 => 1 + (roll as u32 - 35) / 9,
        _ => 6 + (roll as u32 - 80),
    }
}

#[test]
fn every_upland_drains_once() {
    for seed in [5, 7, 42, 91] {
        let d = Drainage::new(seed);
        let mut land = 0;
        let mut discharged = 0;
        for (i, &j) in d.downstream.iter().enumerate() {
            if i == j {
                discharged += d.area[i];
            } else {
                land += 1;
                assert!(d.area[j] >= d.area[i]);
            }
        }
        assert_eq!(land, discharged);
        assert!(d.channels().count() > 100);
        assert!(d.pools().any(|(x, y)| (x - 13600.).hypot(y + 900.) < 150.));
    }
}

#[test]
fn land_crops_rest_in_winter() {
    let sim = crate::Sim::new(5, crate::VILLAGE);
    let res = &sim.s.data.resources;
    for key in ["wild-berries", "sea-beet"] {
        let r = res.iter().find(|r| r.key == key).unwrap();
        let site = &sim.s.data.landmarks[r.site];
        assert_eq!(sim.drainage.renewal(5, 15, r, site), 0, "{key} in January");
        assert_eq!(
            sim.drainage.renewal(5, 365 + 15, r, site),
            0,
            "{key} next January"
        );
        assert_eq!(
            sim.drainage.renewal(5, 359, r, site),
            0,
            "{key} in December"
        );
        assert!(sim.drainage.renewal(5, 200, r, site) > 0, "{key} in July");
    }
    let r = res.iter().find(|r| r.key == "spring-water").unwrap();
    let site = &sim.s.data.landmarks[r.site];
    let ha = sim.drainage.catchment_ha(site).min(200);
    for day in [15, 200] {
        let rain: u32 = (1..=3).map(|lag| rain_mm(5, day - lag)).sum();
        let percent = (12 + ha / 5 + rain * 3).min(100);
        let want = (r.renew as u128 * percent as u128 / 100) as usize;
        assert_eq!(
            sim.drainage.renewal(5, day, r, site),
            want,
            "spring day {day}"
        );
    }
}

#[test]
fn recharge_tracks_elapsed_rain_and_limits_pumping() {
    let mut sim = crate::Sim::new(5, crate::VILLAGE);
    let id = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.key == "spring-water")
        .unwrap();
    let r = &sim.s.data.resources[id];
    let site = &sim.s.data.landmarks[r.site];
    let supply: Vec<_> = (1..=30)
        .map(|day| sim.drainage.renewal(5, day, r, site))
        .collect();
    assert!(supply.iter().all(|&kg| kg <= r.renew));
    assert!(supply.iter().min() < supply.iter().max());
    let initial = sim.s.resources[id].source;
    sim.advance(30 * 1440);
    let r = &sim.s.data.resources[id];
    assert_eq!(
        sim.s.resources[id].source + sim.s.stats.harvested[id],
        initial + supply.iter().sum::<usize>()
    );
    assert!(sim.s.resources[id].source < r.renew);
    assert!(sim.s.resources[id].stored > 0);
}
