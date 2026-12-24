//! Authored sections for the western coast. See reference/terrain-west-stack.md.
use super::smooth;

// Along the axis: (station, crest offset, half-width on each side, crest height).
// Adjacent sections interpolate linearly so a headland can narrow at a saddle.
type Section = (f64, f64, f64, f64, f64);

fn section(sections: &[Section], along: f64) -> Option<[f64; 4]> {
    sections.windows(2).find_map(|pair| {
        let [(a, ac, al, ar, ah), (b, bc, bl, br, bh)] = [pair[0], pair[1]];
        if !(a..=b).contains(&along) {
            return None;
        }
        let t = (along - a) / (b - a);
        let lerp = |lo, hi| lo + (hi - lo) * t;
        Some([lerp(ac, bc), lerp(al, bl), lerp(ar, br), lerp(ah, bh)])
    })
}

pub(super) const WEST_X: f64 = -8700.;
pub(super) const WEST_Y: f64 = 800.;

// Normalized sections of a detached rock. The west face keeps its height close
// to the shore, while the east face runs down through a shoulder and a bench.
const ROCK: [Section; 7] = [
    (-1., -0.15, 0.15, 0.15, 0.),
    (-0.78, -0.1, 0.46, 0.56, 0.34),
    (-0.41, 0.05, 0.69, 0.9, 0.76),
    (0., 0., 0.55, 0.86, 1.),
    (0.27, 0.13, 0.72, 0.66, 0.83),
    (0.66, -0.09, 0.48, 0.56, 0.47),
    (1., -0.2, 0.14, 0.14, 0.),
];

/// Signed rock profile, with a short submerged skirt joining the fictional seabed.
pub(super) fn rock(along: f64, across: f64, summit: f64) -> Option<f64> {
    let [centre, cliff, slope, height] = section(&ROCK, along)?;
    let offset = across - centre;
    let width = if offset < 0. { cliff } else { slope };
    let distance = offset.abs() / width;
    let crest = summit * height;
    let flank = if offset < 0. {
        1. - smooth((distance - 0.38) / 0.62)
    } else {
        (1. - distance).max(0.) * (1. - 0.52 * smooth(distance / 0.62))
    };
    let end = smooth((1. - along.abs()) / 0.12);
    // The skirt falls below the surrounding seabed at its outer edge.
    Some(crest * flank - 480. * (smooth((distance - 1.) / 0.3)).max(1. - end))
}

pub(super) fn west_stack(x: f64, y: f64) -> Option<f64> {
    let dx = x - WEST_X;
    let dy = y - WEST_Y;
    if dx.abs() > 360. || dy.abs() > 580. {
        return None;
    }
    rock((dy + 0.32 * dx) / 430., dx / 285., 96.)
}

// Western mainland spine in game metres. Relief is an increment over the
// existing land, with a saddle between its two crests and a longer north flank.
const SPINE: [Section; 7] = [
    (-7750., -450., 680., 440., 0.),
    (-7200., -490., 860., 480., 96.),
    (-6650., -720., 930., 530., 175.),
    (-6050., -1050., 830., 500., 42.),
    (-5450., -1120., 990., 590., 164.),
    (-4650., -1270., 900., 610., 78.),
    (-3850., -1490., 710., 420., 0.),
];

fn spine(x: f64, y: f64) -> Option<(f64, f64)> {
    if !(-7750. ..-3850.).contains(&x) || !(-2250. ..20.).contains(&y) {
        return None;
    }
    let [axis, north, south, rise] = section(&SPINE, x)?;
    let offset = y - axis;
    let width = if offset < 0. { north } else { south };
    Some((smooth(1. - offset.abs() / width), rise))
}

pub(super) fn mainland_rise(x: f64, y: f64, height: f64) -> f64 {
    spine(x, y).map_or(0., |(cross, rise)| {
        cross * rise * smooth((height - 8.) / 42.)
    })
}

/// Where Preview should show the shared terrain without its decorative height detail.
pub fn preview_detail_weight(x: f64, y: f64) -> f64 {
    let stack = smooth(((x - WEST_X).abs().max((y - WEST_Y).abs()) - 550.) / 200.);
    let mainland = spine(x, y).map_or(0., |(cross, rise)| smooth(cross * rise / 30.));
    stack * (1. - mainland) * super::landmark_forms::preview_flat(x, y)
}
