//! Survey the rolling ground between lattice fixes. Run cross sections through
//! the rough alignment and find the cheapest connected line across them. This
//! lets the road swing wide before a steep pitch, even if the first part of
//! the swing costs more than carrying straight on.
use super::{Class, Field, Ground, Route};

type Point = [f64; 3];

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

struct Stake {
    p: Point,
    cost: f64,
    previous: usize,
    offset: f64,
}

impl Route {
    pub(super) fn survey(&mut self, field: &Field, ground: &Ground, pinned: &[bool]) {
        for p in &mut self.points {
            p[2] = ground.height(p[0], p[1]).max(0.);
        }
        for &(a, b) in &self.bridges {
            let rise = self.points[b][2] - self.points[a][2];
            for k in a + 1..b {
                self.points[k][2] = self.points[a][2] + rise * (k - a) as f64 / (b - a) as f64;
            }
        }
        let mut line = vec![self.points[0]];
        // Only pinned indices can be abutments. Keep the whole crossing
        // exactly where the network put it, including intermediate deck points.
        let mut indices = vec![0; pinned.len()];
        let mut start = 0;
        for end in 1..self.points.len() {
            if !pinned[end] {
                continue;
            }
            if self.deck(start) {
                line.push(self.points[end]);
            } else {
                survey_leg(&self.points[start..=end], field, ground, self.class, &mut line);
            }
            indices[end] = line.len() - 1;
            start = end;
        }
        for (a, b) in &mut self.bridges {
            *a = indices[*a];
            *b = indices[*b];
        }
        self.points = line;
    }
}

/// Roughly one section every four seconds at road speed.
fn sections(original: &[Point]) -> Vec<Point> {
    let mut axis = vec![original[0]];
    for w in original.windows(2) {
        let n = (distance(w[0], w[1]) / 48.).round().max(1.) as usize;
        for j in 1..n {
            let t = j as f64 / n as f64;
            axis.push([0, 1, 2].map(|k| w[0][k] + t * (w[1][k] - w[0][k])));
        }
        axis.push(w[1]);
    }
    axis
}

fn survey_leg(original: &[Point], field: &Field, ground: &Ground, class: Class, line: &mut Vec<Point>) {
    let mut rows = vec![vec![Stake {
        p: original[0],
        cost: 0.,
        previous: 0,
        offset: 0.,
    }]];
    let limit = class.grade();
    let mut axis = sections(original);
    for i in 1..axis.len() {
        let a = axis[i - 1];
        let centre = axis[i];
        let b = axis[(i + 1).min(axis.len() - 1)];
        let len = distance(a, b).max(1.);
        let mut row = vec![];
        // Explore 120 m either side. The last cross section is a fixed
        // junction, abutment or destination, so it has only one stake.
        let width = if i + 1 == axis.len() { 0 } else { 8 };
        for j in -width..=width {
            let offset = j as f64 * 15.;
            let x = centre[0] - (b[1] - a[1]) * offset / len;
            let y = centre[1] + (b[0] - a[0]) * offset / len;
            let p = if width == 0 { centre } else { [x, y, ground.height(x, y)] };
            if p[2] < 0. || field.lakes.at(x, y) {
                continue;
            }
            let mut best = Stake { p, cost: f64::INFINITY, previous: 0, offset };
            for (k, s) in rows.last().unwrap().iter().enumerate() {
                // Keep successive sections in order on the inside of a bend.
                let shift = (offset - s.offset).abs();
                let run = distance(s.p, p);
                let advance = (p[0] - s.p[0]) * (centre[0] - a[0])
                    + (p[1] - s.p[1]) * (centre[1] - a[1]);
                if shift > 45. || advance < distance(a, centre) * 20. || run > 85. {
                    continue;
                }
                // Prefer an even climb. A rough track can take a steeper
                // line, but both pay heavily for exceeding their grade.
                let pitch = (s.p[2] - p[2]).abs() / (run * limit);
                // A sharp reversal costs more than a pair of gentle turns.
                let bend = if i == 1 {
                    0.
                } else {
                    let v = rows[i - 2][s.previous].p;
                    let dot = (s.p[0] - v[0]) * (p[0] - s.p[0])
                        + (s.p[1] - v[1]) * (p[1] - s.p[1]);
                    1. - dot / (run * distance(v, s.p))
                };
                let price = 18. * bend.powi(2) + 1. + (pitch / 0.55).powi(2)
                    + 30. * (pitch - 1.).max(0.).powi(2)
                    + (offset / 300.).powi(2)
                    + (shift / 65.).powi(2)
                    + (6. - p[2]).max(0.) * 0.15;
                let cost = s.cost + run * price;
                if cost < best.cost && !field.lakes.between(&s.p, &p) {
                    best.cost = cost;
                    best.previous = k;
                }
            }
            if best.cost.is_finite() {
                row.push(best);
            }
        }
        if row.is_empty() {
            // A narrow headland may leave no room for a connected survey.
            line.extend_from_slice(&original[1..]);
            return;
        }
        rows.push(row);
    }
    let mut k = 0;
    for (p, row) in axis.iter_mut().zip(rows).rev() {
        *p = row[k].p;
        k = row[k].previous;
    }
    ease(&mut axis, field, ground, limit);
    line.extend_from_slice(&axis[1..]);
}

/// Ease the lateral steps without cutting back through the very shoulder
/// of a hill that made the road bend in the first place.
fn ease(axis: &mut [Point], field: &Field, ground: &Ground, limit: f64) {
    for _ in 0..5 {
        for i in 1..axis.len() - 1 {
            let (a, p, b) = (axis[i - 1], axis[i], axis[i + 1]);
            let x = 0.5 * p[0] + 0.25 * (a[0] + b[0]);
            let y = 0.5 * p[1] + 0.25 * (a[1] + b[1]);
            let q = [x, y, ground.height(x, y)];
            let grade = |v: Point| {
                ((a[2] - v[2]).abs() / distance(a, v))
                    .max((b[2] - v[2]).abs() / distance(b, v))
            };
            if q[2] >= 0. && grade(q) <= limit.max(grade(p))
                && !field.lakes.between(&a, &q)
                && !field.lakes.between(&q, &b)
            {
                axis[i] = q;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Check the terrain between fixes too. A road can look almost level
    /// on paper while going straight over a ridge between its endpoints.
    #[test]
    fn the_main_road_eases_the_climb_to_mast_landing() {
        let sim = crate::Sim::new(42, crate::EVERYONE);
        let ground = Ground::new(42, &sim.state().data);
        let net = sim.roads();
        let (_, _, line) = net.path("Kettle Reach", "Mast Landing").unwrap();
        let mut steep = 0.;
        for w in line.windows(2) {
            let [x, y, _] = w[0];
            let n = (distance(w[0], w[1]) / 10.).ceil();
            let step = distance(w[0], w[1]) / n;
            let mut last = ground.height(x, y);
            for i in 1..=n as usize {
                let t = i as f64 / n;
                let z = ground.height(x + t * (w[1][0] - x), y + t * (w[1][1] - y));
                if (z - last).abs() > step * 0.2 {
                    steep += step;
                }
                last = z;
            }
        }
        eprintln!("{steep:.0} m steeper than 1 in 5");
        assert!(steep < 250., "{steep} m of hard climbing");
        assert_eq!(net.bridge_count(), 2);
        for r in &net.routes {
            for &(a, b) in &r.bridges {
                let deck = &r.points[a..=b];
                assert!(deck.len() >= 3);
                for w in deck.windows(3) {
                    for i in 0..3 {
                        assert!((w[0][i] + w[2][i] - 2. * w[1][i]).abs() < 1e-6);
                    }
                }
            }
        }
    }
}
