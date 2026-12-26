//! The island's art direction in one place: the palette grade every flat
//! colour passes through, and the `Mood` (sky, sun, fill light, sea)
//! that the hour and the kernel's weather produce. Renderers ask here instead
//! of mixing their own colours, so a change of direction is a change to this
//! file.
//!
//! Direction: a muted, weathered maritime palette (see
//! reference/visual/STYLE-DIRECTION.md). Authored colours are used as written, never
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
/// reference/visual/style/palette.md. Never emissive; the activity-coloured
/// ring separates the activity colour from the resident’s clothes.
pub const COATS: [u32; 7] = [
    0xd9573a, 0x2f8a8a, 0xd9a441, 0x967a71, 0x6e6a45, 0x7f93a8, 0xdcd3c0,
];

/// Light that people make: window panes, the spill under them, pier lamps.
/// The only warm things left on the island after dark.
pub const LAMP: u32 = 0xffc866;
/// Fresh water: peat-stained, darker and browner than the sea, so a burn
/// reads as water in a channel and not as a pale painted strip.
pub const FRESH_WATER: u32 = 0x2c4f55;

/// The sea (`water.wgsl`). Shallow water at the shoreline is a dark, greyed
/// teal that fades into the open-sea slate within about 20 m of depth; the
/// harbour basins wear the open-sea colour. Foam is an off-white, never pure.
/// The sea by depth: glass-green over the first metre of sand, jade, the
/// bay's blue, then the slate of deep water offshore.
pub const SEA_CLEAR: u32 = 0x7fb5a0;
pub const SEA_SHALLOW: u32 = 0x3f8a86;
pub const SEA_DEEP: u32 = 0x2a6283;
pub const SEA_ABYSS: u32 = 0x1e4a68;
/// Kelp lying on the surface over a forest: olive brown.
pub const SEA_KELP: u32 = 0x4b4a24;
pub const SEA_FOAM: u32 = 0xd9e2e1;
/// The seabed seen through the shallows (`terrain::paint`): wet grey-olive
/// sand that darkens toward the open-sea colour with depth.
pub const SEABED: u32 = 0x50594f;

/// Ground cover on the open moor (`terrain::ground_cover`). Peat, rock and
/// shingle keep one colour all year; grass and shrub heath follow the season.
/// Dark wet peat in hollows and along streams.
pub const PEAT: u32 = 0x5b5539;
/// Grey scree and bare basalt on steep and high ground.
pub const ROCK: u32 = 0x67655f;
/// Pale weathered shingle along the shore.
pub const SHINGLE: u32 = 0x8b877c;
/// Landform tints inside a shaded catchment (`terrain::tint`): damp moss in
/// the gullies, dry pale grass on the ridges, rushes along the stream.
pub const GULLY: u32 = 0x4b5636;
pub const RIDGE: u32 = 0xa69c78;
pub const STREAM_BANK: u32 = 0x46563a;
/// The open ground through the year as (day of year, colour), in two covers
/// that turn differently, so the land changes pattern and not only hue.
/// Grass and sedge: bleached straw from November to April, a yellow-green
/// flush in May, the deep wet green of maritime tundra in July, gold by
/// late September.
pub const GRASS: [(u32, u32); 9] = [
    (15, 0x9b9a60),
    (79, 0x999a5e),
    (115, 0x8f9c54),
    (138, 0x7fa83e),
    (196, 0x4f9540),
    (237, 0x6a933c),
    (268, 0xa89c48),
    (293, 0xb39050),
    (324, 0xa3965c),
];
/// Crowberry, blueberry and dwarf willow: evergreen but bronzed dark in
/// winter, dull green in summer, russet in September and crimson in October.
pub const SHRUB: [(u32, u32); 9] = [
    (15, 0x6c5c49),
    (79, 0x6a5f4b),
    (140, 0x5f7140),
    (196, 0x4a7a3c),
    (240, 0x5f733a),
    (265, 0x96583a),
    (288, 0x9c4432),
    (315, 0x7c4a37),
    (345, 0x6c5a48),
];
/// The day of the year (0 = 1 January) the scenery is drawn for.
pub fn year_day(minute: u64) -> u32 {
    (minute / 1440 % 365) as u32
}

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
    /// 0 until the sun is well down, 1 in full night: the key light is then
    /// the moon, high and opposite the sun.
    pub moon: f32,
    /// Sky color after time of day and weather are applied.
    pub sky: Color,
    pub sun: Color,
    pub sun_lux: f32,
    pub shadows: bool,
    pub fill: Color,
    pub fill_brightness: f32,
    /// Multiplier on the sea's own depth colours.
    pub sea_tint: Color,
    /// How strongly the sea mirrors the sky, 0..1.
    pub sea_mirror: f32,
}

pub const CLEAR_SUN_LUX: f32 = 8600.;
/// The night key light: enough moon to give roofs, walls and people a cool
/// edge and a shadow, and no more. The unlit island is meant to be dark, so
/// that lamps, windows and fires are what the eye finds after dusk.
pub const MOON_LUX: f32 = 420.;
/// The sky's fill on a clear day.
pub const DAY_FILL: f32 = 585.;
/// The sky's fill once the twilight has gone.
const NIGHT_FILL: f32 = 46.;

pub fn mood(elevation: f32, w: Option<&Weather>) -> Mood {
    let day = fade(-0.13, 0.22, elevation);
    let low = fade(-0.18, -0.025, elevation) * (1. - fade(0.0, 0.2, elevation));
    // A winter noon (about 0.24 rad here) is a low cream sun with long
    // shadows; the orange belongs to the hour either side of the horizon.
    // Kept orange all day, the whole winter island read as a desert at dusk.
    let high = fade(-0.02, 0.36, elevation);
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

    let mut sky = raw(0x070b18)
        .mix(&raw(0x6fb4dc), day)
        .mix(&raw(0xf0a070), low * 0.55);
    // The sun is gone at -0.13; the moon takes the same lamp over after it.
    let moon = fade(-0.13, -0.2, elevation);
    let mut sun = raw(0xff9a5c)
        .mix(&raw(0xfff4e2), high)
        .mix(&raw(0xa8bcf0), moon);
    let mut sun_lux = day * CLEAR_SUN_LUX + moon * MOON_LUX;
    let mut fill = raw(0x7488be)
        .mix(&raw(0xb4c8f6), day)
        .mix(&raw(0xc7a4d8), low * 0.4);
    // Enough sky light by day that the long winter shadow of a ridge or a
    // gable is blue shade with the ground still readable in it, not a hole.
    // Twilight: the sun grazes the ground and lights nothing flat, and the
    // moon lamp is not in yet. The glowing sky carries the hour, or dusk and
    // dawn are darker than midnight.
    let twilight = fade(-0.26, -0.06, elevation) * (1. - fade(0.04, 0.24, elevation));
    let mut fill_brightness =
        NIGHT_FILL + (DAY_FILL - NIGHT_FILL) * day + 16. * moon + 1250. * twilight * (1. - moon);
    let mut sea_tint = raw(0x2a3550)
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
        let lid = raw(0x0c1018).mix(&lid, day);
        sky = sky.mix(&lid, murk * 0.9);
        sun = sun.mix(&raw(0xdde6ee).mix(&raw(0xa9b6d2), moon), murk);
        sun_lux *= 1. - 0.68 * murk;
        // Keep the overcast sky from adding noon-coloured light after dusk.
        let cloud_fill = raw(0x78869e).mix(&raw(0xc3ccd6), day);
        fill = fill.mix(&cloud_fill, murk * 0.7);
        // A moonlit overcast glows a little of what it hides.
        fill_brightness += 185. * murk * day + 10. * murk * moon;
        sea_tint = sea_tint.mix(&raw(0x8f9aa0), murk * 0.75);
        sea_mirror += (0.5 + 0.15 * gale - sea_mirror) * murk;
    }
    if cold {
        fill = fill.mix(&raw(0xd6e6ff), 0.25 * day);
    }
    Mood {
        day,
        moon,
        sky,
        sun,
        sun_lux,
        shadows: (day > 0.18 || moon > 0.3) && !fog,
        fill,
        fill_brightness,
        sea_tint,
        sea_mirror,
    }
}

#[cfg(test)]
mod night_tests {
    use super::*;

    /// The unlit island at night is dark enough for a lamp to be the
    /// brightest thing in view, in clear weather and under cloud, and the
    /// hours either side of it are never darker than midnight.
    #[test]
    fn night_is_dark_and_dusk_does_not_dip_below_it() {
        let noon = mood(0.6, None);
        let night = mood(-0.6, None);
        assert!(night.sun_lux < noon.sun_lux * 0.06, "{}", night.sun_lux);
        assert!(night.fill_brightness < noon.fill_brightness * 0.12);
        let wet = Weather {
            celsius: 6,
            wind_kmh: 60,
            fog: false,
            precip: true,
        };
        let wet_night = mood(-0.6, Some(&wet));
        assert!(wet_night.sun_lux <= night.sun_lux);
        assert!(wet_night.fill_brightness < noon.fill_brightness * 0.15);
        let floor = (night.sun_lux + night.fill_brightness) * 0.9;
        for k in 0..60 {
            let m = mood(0.1 - k as f32 * 0.01, None);
            assert!(m.sun_lux + m.fill_brightness >= floor, "dip at step {k}");
        }
    }
}
