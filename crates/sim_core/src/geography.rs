//! Regional relief in metres. Local building and landing surveys take precedence.
use crate::{Landmark, draw};
mod drainage;
pub use drainage::{Drainage, rain_mm};

pub fn relief(seed: u64, x: f64, y: f64) -> f64 {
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
