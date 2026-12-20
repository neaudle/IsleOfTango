//! The island's art direction in one place: the palette grade every flat
//! colour passes through, and the `Mood` (sky, haze, sun, fill light, sea)
//! that the hour and the kernel's weather produce. Renderers ask here instead
//! of mixing their own colours, so a change of direction is a change to this
//! file.
//!
//! Direction: a muted, weathered maritime palette (see
//! docs/visual/STYLE-DIRECTION.md). Authored colours are used as written, never
//! pushed brighter. Warm cream sunlight against cool blue fill, a teal sea that
//! mirrors the sky, peach haze when the sun is low, indigo nights that leave
//! lamps and lit windows as the warm accents, and weather that flattens
//! everything toward slate (rain) or milk (fog).
use bevy::prelude::*;
use sim_core::Weather;

/// How far flat colours are pushed from the authored hex values. At 1.0 the
/// grade leaves them alone; it must never go above 1.0.
const CHROMA: f32 = 1.0;
const CONTRAST: f32 = 1.0;

/// Cutaway finishes. The joints show the darker timber beneath the boards.
pub const LIMEWASH: u32 = 0xe5dfca;
pub const WALL_CAP: u32 = 0x826b55;
pub const HOME_BOARDS: [u32; 4] = [0xa57e60, 0xac8667, 0x9f795c, 0xa98163];
pub const WORN_BOARDS: [u32; 4] = [0xa3927b, 0xa99882, 0x9d8c77, 0xa69581];

pub const WOOD: u32 = 0xa6714a;
pub const CREAM: u32 = 0xf6e2be;
pub const SLATE: u32 = 0x2f4558;
/// House paints, weathered: brick, ochre, grey teal, harbour blue, oxblood,
/// lime wash.
pub const PAINT: [u32; 6] = [0xa8503e, 0xc29a52, 0x4f7f7c, 0x5f84a2, 0x84403c, 0xd8cfb4];

/// Resident identity colours, worn only as cloth (coat, smock or scarf):
/// weathered dyed tones, three accents (madder red, teal, weld yellow) and
/// four quiet bases (greyed blue, olive, clay, undyed), per
/// docs/visual/style/palette.md. Never emissive; the activity-coloured
/// ring separates the activity colour from the resident’s clothes.
pub const COATS: [u32; 7] = [
    0xd9573a, 0x2f8a8a, 0xd9a441, 0x967a71, 0x6e6a45, 0x7f93a8, 0xdcd3c0,
];

/// Light that people make: window panes, the spill under them, pier lamps.
/// The only warm things left on the island after dark.
pub const LAMP: u32 = 0xffc866;
/// Fresh water shares the sea's shallow teal so streams and coves read as one.
pub const FRESH_WATER: u32 = 0x3fa3a0;

/// The sea (`water.wgsl`). Shallow water at the shoreline is a dark, greyed
/// teal that fades into the open-sea slate within about 20 m of depth; the
/// harbour basins wear the open-sea colour. Foam is an off-white, never pure.
pub const SEA_SHALLOW: u32 = 0x3d6a6a;
pub const SEA_DEEP: u32 = 0x285f7c;
pub const SEA_FOAM: u32 = 0xd9e2e1;
/// The seabed seen through the shallows (`terrain::paint`): wet grey-olive
/// sand that darkens toward the open-sea colour with depth.
pub const SEABED: u32 = 0x50594f;

/// Ground cover on the open moor (`terrain::ground_cover`). Peat, rock and
/// shingle keep one colour all year; only the heath follows the season.
/// Dark wet peat in hollows and along streams.
pub const PEAT: u32 = 0x45402f;
/// Grey scree and bare basalt on steep and high ground.
pub const ROCK: u32 = 0x67655f;
/// Pale weathered shingle along the shore.
pub const SHINGLE: u32 = 0x8b877c;
/// Landform tints inside a shaded catchment (`terrain::tint`): damp moss in
/// the gullies, dry pale grass on the ridges, rushes along the stream.
pub const GULLY: u32 = 0x3f4630;
pub const RIDGE: u32 = 0xa69c78;
pub const STREAM_BANK: u32 = 0x35452f;
/// The washed gravel a burn runs over, showing pale either side of the water.
pub const STREAM_BED: u32 = 0xa7a395;
/// Heath through the year as (day of year, colour): brown-olive in January,
/// olive-green in July, russet in October. All well below lawn-green chroma.
pub const HEATH: [(u32, u32); 5] = [
    (15, 0x6b6446),
    (140, 0x6c6e48),
    (196, 0x6b7449),
    (288, 0x86623f),
    (345, 0x72634a),
];

/// What a resident is doing, as the colour of the base they stand on:
/// amber work, green meals, rose company, indigo sleep, pale rest, white on
/// the move, teal for errands and hauling.
pub fn activity(act: sim_core::Act) -> u32 {
    use sim_core::Act::*;
    match act {
        Work | Service | Assist | MendBoat => 0xffb020,
        Eat => 0x58c94a,
        Talk => 0xff5c8a,
        Sleep => 0x4a4fb8,
        Rest | Personal | Wake => 0xcfc7e8,
        Travel => 0xffffff,
        Wait => 0x9aa3ad,
        Fetch | Supply => 0x1fb5b0,
    }
}

/// An authored hex colour, graded into the island palette.
pub fn color(c: u32) -> Color {
    let mut k = Oklcha::from(Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8));
    k.chroma *= CHROMA;
    k.lightness = (0.5 + (k.lightness - 0.5) * CONTRAST).clamp(0., 1.);
    Color::from(k)
}
/// A hex colour exactly as written: light and sky, which are not pigment.
pub fn raw(c: u32) -> Color {
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub fn fade(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Everything the light does at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Mood {
    /// 0 at night, 1 in full daylight.
    pub day: f32,
    /// 0 clear, 1 fully closed in by fog or rain.
    pub murk: f32,
    pub sky: Color,
    /// Distance haze; paler than the sky so far land steps back in layers.
    pub haze: Color,
    /// Glow in the haze toward the sun.
    pub glow: Color,
    pub sun: Color,
    pub sun_lux: f32,
    pub shadows: bool,
    pub fill: Color,
    pub fill_brightness: f32,
    /// Multiplier on the sea's own depth colours.
    pub sea_tint: Color,
    /// How strongly the sea mirrors the sky, 0..1.
    pub sea_mirror: f32,
    /// Scale on how far one sees before haze takes over.
    pub reach: f32,
}

pub fn mood(elevation: f32, w: Option<&Weather>) -> Mood {
    let day = fade(-0.13, 0.22, elevation);
    let low = fade(-0.18, -0.025, elevation) * (1. - fade(0.0, 0.2, elevation));
    // Wide on purpose: winter noon (about 0.24 rad here) stays warm and only
    // high summer sun turns white.
    let high = fade(0.05, 0.7, elevation);
    let fog = w.is_some_and(|w| w.fog);
    let rain = w.is_some_and(|w| w.precip);
    let cold = w.is_some_and(|w| w.celsius <= 1);
    // A gale closes the sky in even before it rains: the kernel's storm
    // spells arrive here as wind.
    let gale = w.map_or(0., |w| fade(38., 75., w.wind_kmh as f32));
    let murk: f32 = if fog {
        1.
    } else if rain {
        0.7 + 0.3 * gale
    } else {
        0.55 * gale
    };

    let mut sky = raw(0x121a34)
        .mix(&raw(0x6fb4dc), day)
        .mix(&raw(0xf0a070), low * 0.55);
    let mut haze = raw(0x1c2748)
        .mix(&raw(0xc4dfe8), day)
        .mix(&raw(0xf6c39a), low * 0.7);
    let mut sun = raw(0xff9a5c).mix(&raw(0xfff4e2), high);
    let mut sun_lux = day * 8600.;
    let mut fill = raw(0x7488be)
        .mix(&raw(0xb4c8f6), day)
        .mix(&raw(0xc7a4d8), low * 0.4);
    let mut fill_brightness = 330. - 60. * day;
    let mut sea_tint = raw(0x778ba8)
        .mix(&Color::WHITE, day)
        .mix(&raw(0xffd2b0), low * 0.5);
    let mut sea_mirror = 0.22 + 0.25 * low;
    if murk > 0. {
        // Closed-in weather: the colour drains toward slate or milk, the sun
        // becomes a soft overhead wash and the cool fill does the lighting.
        let lid = if fog {
            raw(0xc9d2d0)
        } else {
            raw(0x6f7d88).mix(&raw(0x39434f), gale)
        };
        let lid = raw(0x1a2030).mix(&lid, day);
        sky = sky.mix(&lid, murk * 0.9);
        haze = haze.mix(&lid, murk);
        sun = sun.mix(&raw(0xdde6ee), murk);
        sun_lux *= 1. - 0.68 * murk;
        // Keep the overcast sky from adding noon-coloured light after dusk.
        let cloud_fill = raw(0x78869e).mix(&raw(0xc3ccd6), day);
        fill = fill.mix(&cloud_fill, murk * 0.7);
        fill_brightness += 110. * murk * day;
        sea_tint = sea_tint.mix(&raw(0x8f9aa0), murk * 0.75);
        sea_mirror = 0.5 + 0.2 * gale;
    }
    if cold {
        fill = fill.mix(&raw(0xd6e6ff), 0.25 * day);
    }
    Mood {
        day,
        murk,
        sky,
        haze,
        glow: sun.mix(&haze, 0.35),
        sun,
        sun_lux,
        shadows: day > 0.18 && !fog,
        fill,
        fill_brightness,
        sea_tint,
        sea_mirror,
        reach: if fog {
            0.28
        } else if rain {
            0.55
        } else {
            1.
        },
    }
}

#[test]
fn grade_never_adds_chroma() {
    for c in PAINT.into_iter().chain(COATS) {
        let input = Oklcha::from(raw(c)).chroma;
        let output = Oklcha::from(color(c)).chroma;
        assert!(
            output <= input + 1e-4,
            "{c:#08x}: chroma {input} became {output}"
        );
    }
}

#[test]
fn winter_noon_sun_stays_warm() {
    use crate::scene::solar_elevation;
    let winter = mood(solar_elevation(720), None).sun.to_linear();
    let summer = mood(solar_elevation(172 * 1440 + 720), None)
        .sun
        .to_linear();
    assert!(
        winter.red > winter.blue * 1.5,
        "winter sun should be warm: {winter:?}"
    );
    assert!(
        summer.blue > winter.blue,
        "midsummer sun should be whiter: {summer:?} vs {winter:?}"
    );
}

#[test]
fn weather_and_hour_move_the_light() {
    let wet = Weather {
        celsius: 8,
        wind_kmh: 20,
        fog: false,
        precip: true,
    };
    let noon = mood(0.9, None);
    let night = mood(-0.6, None);
    let rain = mood(0.9, Some(&wet));
    assert!(noon.sun_lux > 8000. && night.sun_lux == 0.);
    assert!(rain.sun_lux < noon.sun_lux * 0.6 && rain.reach < noon.reach);
    assert!(noon.sky.to_linear().blue > night.sky.to_linear().blue);
}

#[test]
fn night_fill_preserves_clear_noon() {
    let noon = mood(0.9, None);
    assert_eq!(noon.fill.to_linear(), raw(0xb4c8f6).to_linear());
    assert_eq!(noon.fill_brightness, 270.);
    assert_eq!(noon.sea_tint.to_linear(), Color::WHITE.to_linear());
    assert_eq!(noon.sun_lux, 8600.);
    let fog = Weather {
        celsius: 0,
        wind_kmh: 20,
        fog: true,
        precip: true,
    };
    let night = mood(-0.6, Some(&fog));
    assert!(night.fill.to_linear().green < noon.fill.to_linear().green * 0.5);
}
