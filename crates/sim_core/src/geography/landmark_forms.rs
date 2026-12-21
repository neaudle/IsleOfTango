//! Authored ground forms at named landmarks. One source for the relief,
//! the outpost trails and Preview's scenery, so a label, the place people walk
//! to and what is drawn there are the same spot. See docs/landmark-forms.md.
//!
//! These are historical ruins and a working quarry bench. Nothing here
//! operates: no aircraft, no guns, no mechanism. The forms only shape ground
//! and give Preview positions to draw concrete and rock on.
//!
//! Coordinates are game metres (x east, y south). The cut's floor and the
//! airstrip's level follow the seed's relief; the positions do not.
use super::smooth;

pub const BASALT_CUT: &str = "Basalt Cut";
pub const OLD_AIRSTRIP: &str = "Old Airstrip";
pub const CAPE_GUN_BATTERY: &str = "Cape Gun Battery";
pub const SOUTH_PILLBOX_LINE: &str = "South Pillbox Line";

/// A quarry bench cut into the hillside at Basalt Cut: a level floor open
/// downhill, two side walls and a back face, all in exposed layered basalt.
pub struct Cut {
    /// The landmark pin, on the floor.
    pub at: [f64; 2],
    /// Unit direction into the hill (uphill at the pin).
    pub axis: [f64; 2],
    /// Along-axis distance from the pin to the back face (m).
    pub face: f64,
    /// Along-axis distance from the pin to where the floor meets the open
    /// hillside (m, negative). Beyond the mouth the natural ground is lower.
    pub mouth: f64,
    /// Half width of the floor (m).
    pub half: f64,
    /// How far the floor lies below the natural ground at the pin (m).
    pub below: f64,
}

pub const CUT: Cut = Cut {
    at: [4900., -3200.],
    axis: [0.94, 0.342],
    face: 36.,
    mouth: -95.,
    half: 16.,
    below: 9.,
};
/// Along-axis distance from the pin where the floor meets the hillside at
/// seed 42 (the slope below the pin falls about 0.36 m per metre): the way in.
pub const CUT_ENTRY: f64 = -32.;
/// Wall batter: metres of rise per metre outward from the floor's edge.
pub const CUT_WALL: f64 = 6.;

impl Cut {
    /// (along, across) of a point relative to the pin.
    pub fn local(&self, x: f64, y: f64) -> (f64, f64) {
        let (dx, dy) = (x - self.at[0], y - self.at[1]);
        let [ax, ay] = self.axis;
        (dx * ax + dy * ay, dy * ax - dx * ay)
    }
    /// World point from (along, across).
    pub fn world(&self, u: f64, v: f64) -> [f64; 2] {
        let [ax, ay] = self.axis;
        [self.at[0] + u * ax - v * ay, self.at[1] + u * ay + v * ax]
    }
    /// Horizontal distance outside the floor rectangle (0 on the floor).
    pub fn outside(&self, x: f64, y: f64) -> f64 {
        let (u, v) = self.local(x, y);
        let du = (self.mouth - u).max(u - self.face).max(0.);
        let dv = (v.abs() - self.half).max(0.);
        du.hypot(dv)
    }
    /// Floor level from the natural ground at the pin.
    pub fn floor(&self, natural_at_pin: f64) -> f64 {
        natural_at_pin - self.below
    }
}

/// The old runway: centreline ends (km), half width (m), the hardstand
/// rectangle south of it (centre and half extents, m) and the taxi link.
pub const AIRSTRIP: [[f64; 2]; 2] = [[22.3, -0.8], [25.3, -0.8]];
pub const RUNWAY_HALF: f64 = 22.;
pub const HARDSTAND: ([f64; 2], [f64; 2]) = ([23800., -640.], [95., 45.]);
/// Taxi link from the hardstand's north edge to the runway, centre x and half width.
pub const TAXIWAY: (f64, f64) = (23800., 11.);
/// Where the access track meets the hardstand, on its south edge.
pub const AIRSTRIP_GATE: [f64; 2] = [23800., -560.];
pub const AIR_FREIGHT_PICKUP: [f64; 2] = [HARDSTAND.0[0], HARDSTAND.0[1] + 36.];

/// Metres from the hardstand rectangle (0 inside).
pub fn from_hardstand(x: f64, y: f64) -> f64 {
    let ([cx, cy], [hx, hy]) = HARDSTAND;
    let dx = ((x - cx).abs() - hx).max(0.);
    let dy = ((y - cy).abs() - hy).max(0.);
    dx.hypot(dy)
}

/// The cliff-top battery: empty gun pits along the edge (centre, pit radius),
/// with shelters between them and a track inland. The pin is the middle pit.
pub const BATTERY_PITS: [[f64; 2]; 3] = [[9380., -6945.], [9500., -6940.], [9620., -6948.]];
pub const PIT_RADIUS: f64 = 7.5;
/// Shelter (magazine) centres between and behind the pits.
pub const BATTERY_SHELTERS: [[f64; 2]; 2] = [[9440., -6915.], [9560., -6912.]];
/// Observation post at the cliff edge, and where the inland track ends.
pub const BATTERY_POST: [f64; 2] = [9500., -6985.];
pub const BATTERY_REAR: [f64; 2] = [9500., -6840.];

/// Pillboxes along the south coast east of Lantern Bay, west to east, on the
/// bluff top just back from its edge. The fourth is the landmark pin.
pub const PILLBOXES: [[f64; 2]; 6] = [
    [22700., 3080.],
    [23300., 3860.],
    [23900., 4150.],
    [24450., 4440.],
    [25100., 4150.],
    [25700., 3880.],
];
pub const PILLBOX_PIN: usize = 3;
/// A row of anti-tank cubes on the low shore shelf below the fourth pillbox.
pub const CUBES: ([f64; 2], [f64; 2]) = ([24380., 4655.], [24620., 4675.]);

/// The surveyed Driftbank strand and its low shelf (centre, half extents).
const DRIFTBANK_STRAND: ([f64; 2], [f64; 2]) = ([21740., 1220.], [22.5, 9.]);

/// A small concrete footing that keeps each ruin on dry ground whatever the
/// seed's coastline: a low knoll of `PAD_HIGH` metres within `PAD_R`.
const PAD_HIGH: f64 = 4.;
const PAD_R: f64 = 12.;

fn pads() -> impl Iterator<Item = [f64; 2]> {
    PILLBOXES
        .into_iter()
        .chain(BATTERY_PITS)
        .chain([BATTERY_POST])
}

/// Final relief at a point, including the quarry, ruins and surveyed strand.
/// `pin_natural` gives the natural ground at the cut's pin, asked only near the cut.
pub(super) fn shape(x: f64, y: f64, z: f64, pin_natural: impl FnOnce() -> f64) -> f64 {
    let mut z = z;
    let near_cut = (x - CUT.at[0]).abs() < 160. && (y - CUT.at[1]).abs() < 160.;
    if near_cut {
        let out = CUT.outside(x, y);
        if out < 60. {
            let floor = CUT.floor(pin_natural());
            z = z.min(floor + CUT_WALL * out);
        }
    }
    for [px, py] in pads() {
        let d = (x - px).hypot(y - py);
        if d < PAD_R + 40. {
            z = z.max(PAD_HIGH - (d - PAD_R).max(0.) * 0.5);
        }
    }
    let ([cx, cy], [hx, hy]) = DRIFTBANK_STRAND;
    let dx = ((x - cx).abs() - hx).max(0.);
    let dy = ((y - cy).abs() - hy).max(0.);
    if dx < 80. && dy < 80. {
        // Retain a dry strand where the seeded coast would otherwise recede.
        // Blend back into the surrounding coast beyond the surveyed footprint.
        let blend = 1. - smooth(dx.hypot(dy) / 80.);
        z += (3. - z).max(0.) * blend;
    }
    z
}

/// Levelled ground of the old runway and hardstand, blended into the relief.
pub(super) fn level_airstrip(x: f64, y: f64, z: f64, level: impl FnOnce() -> f64) -> f64 {
    let (kx, ky) = (x / 1000., y / 1000.);
    let [a, b] = AIRSTRIP;
    let v = [b[0] - a[0], b[1] - a[1]];
    let t = (((kx - a[0]) * v[0] + (ky - a[1]) * v[1]) / (v[0] * v[0] + v[1] * v[1])).clamp(0., 1.);
    let runway = (kx - a[0] - v[0] * t).hypot(ky - a[1] - v[1] * t);
    let d = runway.min(from_hardstand(x, y) / 1000.);
    if d > 0.25 {
        return z;
    }
    z + (level() - z) * (1. - smooth((d - 0.06) / 0.19))
}

/// Points a walker passes, in order, between the end of the regional road
/// (`from`) and the landmark pin. Empty for a landmark with no authored form.
pub fn approach(name: &str, from: [f64; 2]) -> Vec<[f64; 2]> {
    match name {
        BASALT_CUT => vec![CUT.world(CUT_ENTRY, 0.)],
        // In at the gate, across the hardstand, up the taxi link to the pin.
        OLD_AIRSTRIP => vec![AIRSTRIP_GATE, HARDSTAND.0],
        CAPE_GUN_BATTERY => vec![BATTERY_REAR],
        SOUTH_PILLBOX_LINE => {
            // Walk the line from whichever end is nearer the road.
            let d = |p: [f64; 2]| (p[0] - from[0]).hypot(p[1] - from[1]);
            if d(PILLBOXES[0]) <= d(PILLBOXES[PILLBOXES.len() - 1]) {
                PILLBOXES[..PILLBOX_PIN].to_vec()
            } else {
                PILLBOXES[PILLBOX_PIN + 1..].iter().rev().copied().collect()
            }
        }
        _ => vec![],
    }
}

/// The landmark pin each form is drawn around.
pub fn pin(name: &str) -> Option<[f64; 2]> {
    Some(match name {
        BASALT_CUT => CUT.at,
        // The runway's midpoint, where the taxi link meets it.
        OLD_AIRSTRIP => [TAXIWAY.0, -800.],
        CAPE_GUN_BATTERY => BATTERY_PITS[1],
        SOUTH_PILLBOX_LINE => PILLBOXES[PILLBOX_PIN],
        _ => return None,
    })
}

/// 1 where Preview may add its decorative height detail, 0 on the forms,
/// so a runway stays flat and a cut keeps its walls.
pub fn preview_flat(x: f64, y: f64) -> f64 {
    let cut = smooth((CUT.outside(x, y) - 30.) / 60.);
    let [a, b] = AIRSTRIP;
    let along = (x / 1000.).clamp(a[0], b[0]);
    let runway = (x / 1000. - along).hypot(y / 1000. - a[1]) * 1000.;
    let strip = smooth((runway.min(from_hardstand(x, y)) - 120.) / 150.);
    let ruins = pads()
        .map(|[px, py]| smooth(((x - px).hypot(y - py) - 25.) / 40.))
        .fold(1., f64::min);
    cut * strip * ruins
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_form_puts_its_pin_on_the_shipped_landmark() {
        let sim = crate::Sim::new(42, crate::VILLAGE);
        let d = &sim.s.data;
        for name in [
            BASALT_CUT,
            OLD_AIRSTRIP,
            CAPE_GUN_BATTERY,
            SOUTH_PILLBOX_LINE,
        ] {
            let m = d.landmarks.iter().find(|m| m.name == name).unwrap();
            assert_eq!(pin(name), Some([m.x, m.y]), "{name}");
        }
    }

    #[test]
    fn the_cut_is_a_floor_with_steep_walls_and_the_ruins_stand_on_land() {
        for seed in [5, 42, 91] {
            let at = |p: [f64; 2]| super::super::relief(seed, p[0], p[1]);
            let floor = at(CUT.at);
            // Level floor along the axis, walls rising above it either side.
            for u in [0., 20.] {
                let p = CUT.world(u, 0.);
                assert!((at(p) - floor).abs() < 0.01, "seed {seed}: floor at {u}");
            }
            if seed == 42 {
                let back = CUT.world(CUT.face + 4., 0.);
                assert!(at(back) > floor + 10., "no back face");
            }
            for p in PILLBOXES.iter().chain(&BATTERY_PITS) {
                assert!(at(*p) >= PAD_HIGH - 1e-9, "seed {seed}: ruin in the sea");
            }
        }
    }
}
