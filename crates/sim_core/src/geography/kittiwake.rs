//! Kittiwake Island's own land, in game metres.
//!
//! The village used to stand on nothing but its levelled foundations in open
//! water. This is the islet under it: a surveyed outline with the landing in
//! a western cove, the strand on the south-west shore, a hill (the Rise) to
//! the east that falls to the sea in cliffs, a lower northern knoll, and a
//! few skerries off the weather side. The profile is exact, like the western
//! stack: `Ground` does not average it, so the waterline stays crisp.
use super::smooth;

/// Everything here lies inside this box.
const BOX: [f64; 4] = [17_150., 8_900., 18_250., 9_800.];

/// The shore, clockwise from the landing. The west side stays east of the
/// ferry's line in from the north and a boat's length off the pier.
const SHORE: [[f64; 2]; 21] = [
    [17_324., 9_330.],
    [17_325., 9_268.],
    [17_316., 9_228.],
    [17_338., 9_176.],
    [17_396., 9_126.],
    [17_468., 9_058.],
    [17_556., 9_014.],
    [17_676., 9_030.],
    [17_792., 9_096.],
    [17_884., 9_206.],
    [17_922., 9_334.],
    [17_886., 9_462.],
    [17_800., 9_566.],
    [17_690., 9_622.],
    [17_584., 9_602.],
    [17_508., 9_540.],
    [17_442., 9_492.],
    [17_388., 9_466.],
    [17_346., 9_446.],
    [17_326., 9_404.],
    [17_330., 9_362.],
];

/// Rocks off the shore: centre, radius and height.
const SKERRIES: [[f64; 4]; 6] = [
    [17_985., 9_520., 30., 15.],
    [18_040., 9_436., 17., 8.],
    [17_948., 9_604., 13., 5.],
    [17_612., 9_712., 24., 11.],
    [17_860., 8_998., 21., 9.],
    [17_440., 8_990., 12., 4.],
];

/// Metres inside the shore polygon (negative outside).
fn inside(x: f64, y: f64) -> f64 {
    let mut best = f64::MAX;
    let mut within = false;
    for (i, a) in SHORE.iter().enumerate() {
        let b = SHORE[(i + 1) % SHORE.len()];
        let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
        let t = (((x - a[0]) * vx + (y - a[1]) * vy) / (vx * vx + vy * vy)).clamp(0., 1.);
        best = best.min((x - a[0] - vx * t).hypot(y - a[1] - vy * t));
        if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * vx {
            within = !within;
        }
    }
    if within { best } else { -best }
}

/// Height from metres inside a shore: a short shelf to wading depth, then a
/// steep fall to the deep the island stands in.
fn skirt(d: f64) -> f64 {
    if d > -12. {
        d * 0.27
    } else {
        -3.24 + (d + 12.) * 6.
    }
}

/// Metres inland from the islet's wandering shore (negative out to sea), or
/// `None` away from the islet.
pub fn inland(x: f64, y: f64) -> Option<f64> {
    if x < BOX[0] || y < BOX[1] || x > BOX[2] || y > BOX[3] {
        return None;
    }
    // Coves and points a few tens of metres across. The wander dies away at
    // the landing so the pier keeps its water.
    let calm = smooth(((x - 17_330.).hypot(y - 9_300.) - 60.) / 120.);
    let wander = 11. * (x / 43. + 1.3).sin() * (y / 37. + 0.7).sin()
        + 5. * ((x + y) / 19.).sin()
        + 3. * ((x - 2. * y) / 13.).sin();
    Some(inside(x, y) + wander * calm)
}

/// The islet's ground, or `None` away from it. Below the sea this is a floor
/// the caller raises the surrounding seabed to.
pub(super) fn islet(x: f64, y: f64) -> Option<f64> {
    let d = inland(x, y)?;
    let mut best = if d <= 0. {
        skirt(d)
    } else {
        // The Rise, the northern knoll and the low saddle between them.
        let hill = |cx: f64, cy: f64, r: f64, h: f64| {
            let t = ((x - cx).hypot((y - cy) * 1.15) / r).min(1.);
            h * (1. - t * t).powi(2)
        };
        let rough = 2.2 * (x / 31.).sin() * (y / 27. + 2.).cos()
            + 1.1 * ((x + 0.6 * y) / 11.).sin() * ((y - 0.4 * x) / 14.).cos();
        let top = 7.
            + hill(17_742., 9_352., 300., 54.)
            + hill(17_598., 9_128., 170., 22.)
            + rough;
        // Gentle shores to the west, cliffs on the weather side.
        let steep = 0.24 + 1.5 * smooth((x - 17_620.) / 220.) * smooth((d - 2.) / 10.);
        // The shore slope eases into the top without a crease.
        top * (1. - (-d * steep / top).exp())
    };
    for [cx, cy, r, h] in SKERRIES {
        // Each rock lies along its own bearing, longer than it is wide,
        // with a ragged edge and a top that leans to one end.
        let (sin, cos) = (cx * 0.013 + cy * 0.007).sin_cos();
        let (dx, dy) = (x - cx, y - cy);
        let (along, across) = (dx * cos + dy * sin, dy * cos - dx * sin);
        let d = r - (along * 0.62).hypot(across * 1.25)
            + 0.14 * r * ((x + cx) / 7.).sin() * ((y + cy) / 9.).cos()
            + 0.08 * r * ((x - y) / 4.).sin();
        let lean = 1. + 0.5 * (along / r).clamp(-1., 1.);
        let rock = if d <= 0. { skirt(d) } else { (d * 1.4).min(h * lean) };
        best = best.max(rock);
    }
    Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kittiwake_has_land_a_hill_and_water_at_the_pier() {
        // The village, the Rise and a skerry are land.
        assert!(islet(17_500., 9_300.).unwrap() > 0.);
        assert!(islet(17_742., 9_352.).unwrap() > 45.);
        assert!(islet(17_985., 9_520.).unwrap() > 8.);
        // Deep water the length of the ferry pier and its berths.
        for x in (17_230..=17_290).step_by(10) {
            for y in [9_285., 9_300., 9_315.] {
                assert!(islet(f64::from(x), y).unwrap() < -100., "{x} {y}");
            }
        }
        // The ferry's line in from the north-north-east stays off the rocks.
        for step in 0..=40 {
            let t = f64::from(step) / 40.;
            let (x, y) = (17_240. + 320. * t * 0.32, 9_300. - 320. * t);
            assert!(islet(x, y).is_none_or(|h| h < -20.), "{x} {y}");
        }
        // Continuous across the shore.
        let mut last = islet(17_200., 9_400.).unwrap();
        for step in 1..=3000 {
            let h = islet(17_200. + f64::from(step) * 0.25, 9_400.).unwrap();
            assert!((h - last).abs() < 2., "step at {step}: {last} to {h}");
            last = h;
        }
    }
}
