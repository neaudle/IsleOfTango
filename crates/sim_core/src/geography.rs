//! Regional relief in metres. Local building and landing surveys take precedence.
use crate::{Landmark, draw};
mod drainage;
pub mod network;
pub use drainage::{Drainage, rain_mm};

impl crate::Content {
    /// Settlement centers first, then every landmark on land that is not
    /// already inside a settlement. These are the places the regional roads join.
    pub fn road_sites(&self) -> Vec<(String, network::Kind, [f64; 2])> {
        let mut sites = vec![];
        for town in &self.settlements {
            if let Some(r) = self.rooms.iter().find(|r| r.key == town.center) {
                sites.push((town.name.clone(), network::Kind::Settlement, [r.x, r.y]));
            }
        }
        let near = |x: f64, y: f64| sites.iter().any(|s| (s.2[0] - x).hypot(s.2[1] - y) < 1500.);
        let landmarks: Vec<_> = self
            .landmarks
            .iter()
            .filter(|l| !near(l.x, l.y))
            .map(|l| {
                // Fishing grounds and shoals are reached from the shore.
                let name = if l.z < 0. {
                    format!("{} landing", l.name)
                } else {
                    l.name.clone()
                };
                (name, network::Kind::Landmark, [l.x, l.y])
            })
            .collect();
        sites.extend(landmarks);
        sites
    }
}

/// Regional relief in metres: the authored island plus seeded minor features.
/// Features never touch the surveyed sites; `exposed_water_and_shelter` checks this.
pub fn relief(seed: u64, x: f64, y: f64) -> f64 {
    let z = base_relief(seed, x, y);
    if z < 0. {
        if std::env::var("NOSTACK").is_ok() { return z; }
        return stack_relief(seed, x, y).map_or(z, |h| h.max(z));
    }
    if std::env::var("NOCONE").is_ok() { return z; }
    z + cone_relief(seed, x, y)
}

fn unit(seed: u64, id: usize, i: u64) -> f64 {
    (draw(seed, id, i) % 10_000) as f64 / 10_000.
}

/// Sea stacks and skerries (km units): small rock islets just off the shore,
/// from a jittered grid so any sample finds its neighbours cheaply.
const STACK_CELL: f64 = 1.6;
fn stack_at(seed: u64, cx: i64, cy: i64) -> Option<(f64, f64, f64)> {
    let key = (cx as u64)
        .wrapping_mul(0x1_0000_0001)
        .wrapping_add(cy as u64);
    if unit(seed, 8920, key) > 0.42 {
        return None;
    }
    let x = (cx as f64 + 0.2 + 0.6 * unit(seed, 8921, key)) * STACK_CELL;
    let y = (cy as f64 + 0.2 + 0.6 * unit(seed, 8922, key)) * STACK_CELL;
    let r = 0.1 + 0.28 * unit(seed, 8923, key).powi(2);
    // Keep the harbour mouths, the southern passage and the surveyed shoals open.
    let along = x.clamp(0., 20.);
    let lane = 7.4 * (along * std::f64::consts::PI / 20.).sin() + 2. * (x - along).abs();
    let open = [0., 20.].iter().any(|p| (x - p).abs() < 2.8 && y < 3.5)
        || y > lane - 1.0
        || (x + 2.4).hypot(y - 6.1) < 1.8
        || (x - 23.).hypot(y - 5.1) < 1.8;
    (!open).then_some((x, y, r))
}

fn stack_relief(seed: u64, x: f64, y: f64) -> Option<f64> {
    let (kx, ky) = (x / 1000., y / 1000.);
    let (gx, gy) = (
        (kx / STACK_CELL).floor() as i64,
        (ky / STACK_CELL).floor() as i64,
    );
    let mut best: Option<f64> = None;
    for cx in gx - 1..=gx + 1 {
        for cy in gy - 1..=gy + 1 {
            let Some((sx, sy, r)) = stack_at(seed, cx, cy) else {
                continue;
            };
            let edge = r - (kx - sx).hypot(ky - sy);
            // A stack must stand off the real coast, not merge into it.
            let inshore = base_relief(seed, sx * 1000., sy * 1000.);
            if edge > 0. && (-300. ..-20.).contains(&inshore) {
                let steep = 260. + 140. * unit(seed, 8924, cx as u64 ^ cy as u64);
                let h = (edge * steep).max(1.);
                best = Some(best.map_or(h, |b| b.max(h)));
            }
        }
    }
    best
}

/// Cinder cones on the uplands (km units): (x, y, radius, height m). The deep
/// crater lets the drainage model hold a tarn there.
fn cones(seed: u64) -> impl Iterator<Item = (f64, f64, f64, f64)> {
    const AWAY: [[f64; 2]; 8] = [
        [9.5, -2.2],
        [13.6, -0.9],
        [19.2, -2.2],
        [4.9, -3.2],
        [20.6, -0.2],
        [-8.7, 0.8],
        [27.7, -4.3],
        [0.5, 0.5],
    ];
    (0..9u64).filter_map(move |i| {
        let x = -6. + 32. * unit(seed, 8930, i);
        let y = -5.2 + 4.6 * unit(seed, 8931, i);
        let near = AWAY.iter().any(|a| (a[0] - x).hypot(a[1] - y) < 1.9);
        let r = 0.35 + 0.25 * unit(seed, 8932, i);
        let h = 70. + 50. * unit(seed, 8933, i);
        (!near).then_some((x, y, r, h))
    })
}

fn cone_relief(seed: u64, x: f64, y: f64) -> f64 {
    let (kx, ky) = (x / 1000., y / 1000.);
    let mut sum = 0.;
    for (cx, cy, r, h) in cones(seed) {
        let t = (kx - cx).hypot(ky - cy) / r;
        // Only on ground high enough to be an upland, judged at the cone's centre.
        if t >= 1. || base_relief(seed, cx * 1000., cy * 1000.) < 150. {
            continue;
        }
        let rim = 0.7_f64.powf(1.3);
        let profile = if t < 0.3 {
            -0.4 + (rim + 0.4) * t / 0.3
        } else {
            (1. - t).powf(1.3)
        };
        sum += h * profile;
    }
    sum
}

fn base_relief(seed: u64, x: f64, y: f64) -> f64 {
    let (x, y) = (x / 1000., y / 1000.);
    let phase = |i| (draw(seed, 8910, i) % 6283) as f64 / 1000.;
    let mut rough = 0.;
    for i in 0..5 {
        let f = 0.85 * 2.13_f64.powi(i);
        let (a, b) = (i as f64 * 1.91 + 0.58).sin_cos();
        rough += ((x * b + y * a) * f + phase(i as u64)).sin()
            * ((y * b - x * a) * f + phase(i as u64 + 6)).cos()
            / f;
    }
    let cone = |cx: f64, cy: f64, w: f64, h: f64| w - (x - cx).hypot((y - cy) * w / h);
    let mut edge = cone(10., -2., 17.9, 5.4)
        .max(cone(-2., -0.8, 5., 5.))
        .max(cone(22., -3., 6.9, 6.8))
        .max(cone(9., 1., 4., 4.3))
        + 1.45 * rough;
    // Incise the two inlets and maintain clearance along the southern passage.
    for port in [0., 20.] {
        let dx = (x - port).abs();
        edge = edge
            .min(dx * 1.13 + 0.08 - y + rough * dx.min(2.) * 0.32)
            .max(cone(port + 0.5, 0.2, 0.32, 0.57));
    }
    let along = x.clamp(0., 20.);
    let lane = 7.4 * (along * std::f64::consts::PI / 20.).sin() + 2. * (x - along).abs();
    edge = edge.min(lane + 0.08 - y);
    edge = edge.max(cone(8.7, 4., 1.2, 0.78));
    edge = edge
        .min((x + 2.4).hypot(y - 6.1) - 1.)
        .min((x - 23.).hypot(y - 5.1) - 0.7);
    edge = edge
        .max(cone(-8.7, 0.8, 0.38, 0.47))
        .max(cone(27.7, -4.3, 0.8, 0.6));
    if edge < 0. {
        return (edge * 38.).max(-480.);
    }
    let peak = cone(9.5, -2.2, 6.9, 5.4).max(0.) * 200.;
    let ridge = cone(21., -4.6, 6., 3.).max(0.) * 125.;
    let west = cone(-3., -1.8, 4., 3.).max(0.) * 145.;
    let z = (65. + peak.max(ridge).max(west)) * (1. + rough * 0.28);
    let z = z.min(edge * (260. + 100. * rough));
    // An enclosed volcanic basin at the surveyed Crater Lake landmark.
    let radius = (x - 13.6).hypot((y + 0.9) * 1.2);
    let blend = ((1.3 - radius) / 0.6).clamp(0., 1.);
    let bowl = 560. + 140. * radius.min(0.65) + rough * 6.;
    z + (bowl - z) * blend
}

#[derive(Debug, PartialEq)]
pub struct Sea {
    pub from: &'static str,
    pub fetch_m: u32,
    pub closed: bool,
}
/// Approximate wind fetch up to 12 km. Thresholds are local gameplay assumptions.
pub(crate) fn fetch(seed: u64, site: &Landmark) -> Option<[u32; 8]> {
    if site.z >= 0. {
        return None;
    }
    Some(std::array::from_fn(|dir| {
        let angle = dir as f64 * std::f64::consts::FRAC_PI_4;
        let (dx, dy) = angle.sin_cos();
        let mut fetch_m = 0;
        for step in 1..=48 {
            let m = step as f64 * 250.;
            if relief(seed, site.x + m * dx, site.y - m * dy) >= 0. {
                break;
            }
            fetch_m = step * 250;
        }
        fetch_m
    }))
}
impl crate::Sim {
    pub fn sea(&self, site: usize) -> Option<Sea> {
        let fetch = self.fetch[site]?;
        let dir = (draw(self.s.seed, 8804, self.s.clock.now / 180) % 8) as usize;
        let fetch_m = fetch[dir];
        let wind = self.weather().wind_kmh;
        Some(Sea {
            from: ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][dir],
            fetch_m,
            closed: wind > 56 - fetch_m as u64 / 1000,
        })
    }
}
#[test]
fn exposed_water_and_shelter() {
    let sim = crate::Sim::new(42, crate::VILLAGE);
    let distances = sim.fetch[4].unwrap();
    assert!(distances.iter().any(|&m| m >= 7000));
    assert!(distances.iter().any(|&m| m < 7000));
    for seed in 0..256 {
        for site in &sim.s.data.landmarks {
            assert_eq!(
                relief(seed, site.x, site.y) >= 0.,
                site.z >= 0.,
                "{}",
                site.name
            );
        }
    }
}

#[test]
fn minor_features_exist_and_spare_surveyed_sites() {
    for seed in [5, 7, 42, 91] {
        let mut stacks = 0;
        for cx in -8..24 {
            for cy in -6..6 {
                if let Some((x, y, _)) = stack_at(seed, cx, cy) {
                    let (x, y) = (x * 1000., y * 1000.);
                    if base_relief(seed, x, y) < 0. && relief(seed, x, y) > 0. {
                        stacks += 1;
                    }
                }
            }
        }
        assert!(stacks >= 3, "seed {seed}: {stacks} stacks");
        let craters = cones(seed)
            .filter(|&(x, y, _, _)| {
                let (x, y) = (x * 1000., y * 1000.);
                base_relief(seed, x, y) >= 150.
                    && relief(seed, x, y) < base_relief(seed, x, y) - 10.
            })
            .count();
        assert!(craters >= 1, "seed {seed}: no crater");
    }
}
