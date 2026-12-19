//! Breakers on exposed coast. Storm Cape Light faces the open ocean, so a row
//! of basalt rocks projects from its waterline and the sea shader gathers
//! surf around each one, scaled by how open that rock is to the sea, the wind
//! speed and whether the wind blows onshore. Between the rocks the shore
//! foam is held back, so the surf reads as separate bursts with dark water
//! between them. Lantern Bay keeps its own short sheltered wash
//! (`water.wgsl`). Presentation only: nothing here reaches the kernel.
use bevy::prelude::*;
use sim_core::geography::ground::Ground;

/// The most rocks the sea shader reads (`water.wgsl` loops over this many).
pub const MAX_ROCKS: usize = 8;
/// Rays cast from a point to judge how open it is to the sea.
const RAYS: usize = 32;
/// Each ray must stay over water this far, metres, to count as open fetch.
const FETCH_M: f64 = 2000.;
const STEP_M: f64 = 50.;

/// One projecting rock in the surf.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rock {
    /// Centre on the sea plane (x east, z south), metres.
    pub at: Vec2,
    /// Footprint radius and height above the water, metres.
    pub radius: f32,
    pub height: f32,
    /// Unit direction from the shore out to the open sea.
    pub seaward: Vec2,
    /// How open the rock is to the sea, 0 (enclosed) to 1 (open ocean).
    pub exposure: f32,
}

/// How open a point is to the sea and which way the open sea lies. A ray
/// counts as open when it stays over water for `FETCH_M`. A straight ocean
/// coast leaves about 0.37 of the rays open; an enclosed bay about 0.2. The
/// share is mapped so a straight open coast or a headland reads as 1.
pub fn exposure(ground: &Ground, x: f64, z: f64) -> (f32, Vec2) {
    let level = f64::from(crate::water::LEVEL) - 1.;
    let mut open = 0;
    let mut sum = Vec2::ZERO;
    for k in 0..RAYS {
        let a = k as f64 / RAYS as f64 * std::f64::consts::TAU;
        let (dx, dz) = (a.cos(), a.sin());
        let steps = (FETCH_M / STEP_M) as usize;
        if (1..=steps).all(|s| {
            let d = s as f64 * STEP_M;
            ground.height(x + dx * d, z + dz * d) < level
        }) {
            open += 1;
            sum += Vec2::new(dx as f32, dz as f32);
        }
    }
    let share = open as f32 / RAYS as f32;
    (
        ((share - 0.15) / 0.22).clamp(0., 1.),
        sum.normalize_or(Vec2::X),
    )
}

/// How strongly the surf breaks on a rock, 0..1: open coast breaks a little
/// on a calm day from the ocean swell, and much harder as the wind rises and
/// blows onshore. A sheltered rock (exposure 0) gets none.
pub fn breaker_energy(wind_kmh: f32, exposure: f32, onshore: f32) -> f32 {
    let wind = ((wind_kmh - 10.) / 45.).clamp(0., 1.);
    exposure.clamp(0., 1.) * (0.25 + 0.75 * wind) * (0.45 + 0.55 * onshore.clamp(0., 1.))
}

/// How directly the wind blows from the open sea onto this shore, 0..1.
/// `downwind` is where the wind goes, as `smoke::drift` gives it.
pub fn onshore(seaward: Vec2, downwind: Vec2) -> f32 {
    (-seaward.dot(downwind.normalize_or_zero())).max(0.)
}

/// The waterline east of `(x, z)`: the first point where the ground dips
/// under the sea, found in 2 m steps within `reach` metres.
fn waterline_east(ground: &Ground, x: f64, z: f64, reach: f64) -> Option<f64> {
    let level = f64::from(crate::water::LEVEL);
    let mut land = ground.height(x, z);
    if land <= level {
        return None;
    }
    let mut at = x;
    while at < x + reach {
        let next = ground.height(at + 2., z);
        if next <= level {
            return Some(at + 2. * (land - level) / (land - next));
        }
        land = next;
        at += 2.;
    }
    None
}

/// The rocks off Storm Cape Light, below the Cape rocks room
/// (`content/rooms/light/0073-light-rocks.toml`): the station's seaward
/// shore lies east of it. Uneven spacing leaves gaps of 80 to 140 m.
pub fn cape_rocks(ground: &Ground, data: &sim_core::Content) -> Vec<Rock> {
    let Some(anchor) = data.rooms.iter().find(|r| r.key == "light-rocks") else {
        return vec![];
    };
    // (offset along the shore, radius, height, distance pushed out to sea)
    const ROW: [(f64, f32, f32, f32); 7] = [
        (-320., 4.5, 4.0, 5.),
        (-190., 6.5, 6.5, 9.),
        (-110., 3.5, 3.0, 4.),
        (20., 7.5, 8.0, 12.),
        (130., 5.0, 4.5, 7.),
        (250., 6.0, 6.0, 10.),
        (390., 4.0, 3.5, 6.),
    ];
    ROW.iter()
        .filter_map(|&(dz, radius, height, push)| {
            let z = anchor.y + dz;
            let x = waterline_east(ground, anchor.x, z, 2500.)?;
            let (exposure, seaward) = exposure(ground, x + 8., z);
            let at = Vec2::new(x as f32, z as f32) + seaward * push;
            Some(Rock {
                at,
                radius,
                height,
                seaward,
                exposure,
            })
        })
        .take(MAX_ROCKS)
        .collect()
}

/// The rocks the sea is breaking on, kept for `water::update`.
#[derive(Resource, Default)]
pub struct Breakers(pub Vec<Rock>);

/// The basalt rocks themselves: a dark wet stack with a smaller, paler
/// shoulder beside it, standing out of the surf.
pub fn spawn_rocks(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    rocks: &[Rock],
) {
    if rocks.is_empty() {
        return;
    }
    let mesh = meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap());
    let stone = |c| StandardMaterial {
        base_color: crate::style::color(c),
        perceptual_roughness: 0.9,
        reflectance: 0.35,
        ..default()
    };
    let wet = materials.add(stone(0x3b3d3d));
    let dry = materials.add(stone(crate::style::ROCK));
    for (i, rock) in rocks.iter().enumerate() {
        let base = Vec3::new(rock.at.x, crate::water::LEVEL, rock.at.y);
        let turn = Quat::from_rotation_y(rock.seaward.y.atan2(rock.seaward.x) + i as f32 * 0.7);
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(wet.clone()),
            Transform {
                translation: base + Vec3::Y * rock.height * 0.15,
                rotation: turn,
                scale: Vec3::new(rock.radius * 2., rock.height * 1.6, rock.radius * 1.5),
            },
        ));
        let side = Vec2::new(-rock.seaward.y, rock.seaward.x) * rock.radius * 0.6;
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(dry.clone()),
            Transform {
                translation: base + Vec3::new(side.x, rock.height * 0.35, side.y),
                rotation: turn * Quat::from_rotation_y(0.9),
                scale: Vec3::new(rock.radius * 1.1, rock.height * 1.1, rock.radius * 0.9),
            },
        ));
    }
}

/// The shader's view of the rocks: `(x, z, radius, energy)` and
/// `(seaward x, seaward z, 0, 0)` per rock, and the zone they share
/// `(centre x, centre z, radius, mean energy)`; zero when there are none.
pub fn uniforms(
    rocks: &[Rock],
    wind_kmh: f32,
    downwind: Vec2,
) -> ([Vec4; MAX_ROCKS], [Vec4; MAX_ROCKS], Vec4) {
    let mut at = [Vec4::ZERO; MAX_ROCKS];
    let mut sea = [Vec4::ZERO; MAX_ROCKS];
    if rocks.is_empty() {
        return (at, sea, Vec4::ZERO);
    }
    let mut total = 0.;
    for (i, r) in rocks.iter().take(MAX_ROCKS).enumerate() {
        let e = breaker_energy(wind_kmh, r.exposure, onshore(r.seaward, downwind));
        total += e;
        at[i] = Vec4::new(r.at.x, r.at.y, r.radius, e);
        sea[i] = r.seaward.extend(0.).extend(0.);
    }
    let n = rocks.len().min(MAX_ROCKS);
    let centre = rocks.iter().take(n).map(|r| r.at).sum::<Vec2>() / n as f32;
    let reach = rocks
        .iter()
        .take(n)
        .map(|r| r.at.distance(centre))
        .fold(0., f32::max)
        + 60.;
    (
        at,
        sea,
        Vec4::new(centre.x, centre.y, reach, total / n as f32),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn island() -> (sim_core::Sim, Ground) {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let ground = Ground::new(42, &sim.state().data);
        (sim, ground)
    }

    #[test]
    fn surf_cape_rocks_stand_apart_on_an_exposed_shore() {
        let (sim, ground) = island();
        let rocks = cape_rocks(&ground, &sim.state().data);
        assert!(rocks.len() >= 5, "{rocks:?}");
        for r in &rocks {
            assert!(r.exposure > 0.8, "cape rock should face open sea: {r:?}");
            // The open sea lies east of the station.
            assert!(r.seaward.x > 0.5, "{r:?}");
        }
        // Gaps of open water between neighbouring rocks, wider than the surf
        // each one gathers (about 20 m either side at full energy).
        for pair in rocks.windows(2) {
            assert!(pair[0].at.distance(pair[1].at) > 70., "{pair:?}");
        }
    }

    #[test]
    fn surf_lantern_bay_is_less_exposed_than_storm_cape() {
        let (sim, ground) = island();
        let rocks = cape_rocks(&ground, &sim.state().data);
        let bay = sim
            .state()
            .data
            .settlements
            .iter()
            .find(|t| t.key == "bay")
            .unwrap();
        // The natural Lantern Bay bank south of the slip (see `water.wgsl`).
        let (sheltered, _) = exposure(&ground, bay.origin_x + 8., 610.);
        let least = rocks.iter().map(|r| r.exposure).fold(1., f32::min);
        assert!(sheltered * 2. < least, "bay {sheltered} vs cape {least}");
    }

    #[test]
    fn surf_breakers_grow_with_wind_and_onshore_wind() {
        let calm = breaker_energy(10., 1., 1.);
        let windy = breaker_energy(60., 1., 1.);
        assert!(calm > 0. && calm < 0.4, "{calm}");
        assert!((windy - 1.).abs() < 1e-6, "{windy}");
        assert!(breaker_energy(60., 1., 0.) < 0.5 * windy);
        assert_eq!(breaker_energy(60., 0., 1.), 0.);
        // Wind from the sea (downwind pointing at the land) is onshore.
        assert_eq!(onshore(Vec2::X, -Vec2::X), 1.);
        assert_eq!(onshore(Vec2::X, Vec2::X), 0.);
    }
}
