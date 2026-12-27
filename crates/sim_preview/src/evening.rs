//! The island after dark: the outdoor places where evening things happen
//! have light of their own.
//!
//! In winter most of what people do together out of doors falls after
//! sunset: football at Hill path, the rope by the Hall yard, the tug of war
//! on the green, an hour on the strand. Each of those places has a real
//! fixture you can see by day and that lights when the place is in use
//! after dusk: four floodlight masts along the touchlines, strings of
//! bulbs over the rope and beside the green, and a storm lantern stood up
//! the sand beside whatever its owner set down.
//!
//! The masts and the strings are on the Reach home feeder. On a reduced
//! supply only two masts strike; with the feeder out nothing does, and the
//! evening is played by hand lantern as it used to be. Lamps strike one
//! after another and take a moment to come up, and go out the same way.
//!
//! Anyone standing in that light has no need of a lantern of their own:
//! `Lit` says where, and `lights::carry_lamps` asks it.
//!
//! Presentation only: it decides nothing.
use crate::{Feed, field_game, ring, tug};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::power::Service;

/// Seconds between one lamp of a place striking and the next.
const GAP: f32 = 0.55;
/// Seconds a lamp takes to come up to full once struck.
const WARM: f32 = 1.6;
/// Seconds the lamps stay on after the place empties, so the walk off is lit.
const LINGER: f32 = 6.;
/// How dark it must be (0 noon, 1 night) before anyone throws the switch.
const DUSK: f32 = 0.5;
/// Past this the eye is too far for the masts' shadows to be worth drawing.
const SHADOW_SIGHT: f32 = 170.;

const MAST: f32 = 9.5;
const FLOOD_LUMENS: f32 = 9_000_000.;
const STRING_LUMENS: f32 = 600_000.;
const LANTERN_LUMENS: f32 = 90_000.;
const WARM_WHITE: u32 = 0xfff0d2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Place {
    Pitch,
    Rope,
    Green,
}

const PLACES: [Place; 3] = [Place::Pitch, Place::Rope, Place::Green];

/// One lamp of a place: where it comes in the striking order, and how far
/// up it is (0 dark, 1 full).
#[derive(Component)]
pub(crate) struct Lamp {
    place: Place,
    order: u8,
    level: f32,
}

/// The light a lamp gives at full, for whichever kind of light it carries.
#[derive(Component)]
pub(crate) struct Full(f32);

/// The glass of a lamp, which glows as far as the lamp is up.
#[derive(Component)]
pub(crate) struct Glass {
    place: Place,
    order: u8,
    shown: f32,
}

/// A place's switch: whether it is wanted on, how long it has been so, and
/// how many of its lamps the supply will carry.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Switch {
    on: bool,
    since: f32,
    lamps: u8,
}

impl Default for Switch {
    fn default() -> Self {
        Switch { on: false, since: f32::MAX, lamps: u8::MAX }
    }
}

impl Switch {
    /// Throw it or leave it, and count the time since it last changed.
    fn set(&mut self, on: bool, lamps: u8, dt: f32) {
        if on != self.on {
            self.on = on;
            self.since = 0.;
        } else {
            self.since = (self.since + dt).min(1e6);
        }
        if on {
            self.lamps = lamps;
        }
    }

    /// Whether the lamp `order` along has been reached yet. Going on they
    /// strike in order; going off they wait out the linger and go the same way.
    fn reached(&self, order: u8) -> bool {
        let wait = f32::from(order) * GAP;
        if self.on {
            order < self.lamps && self.since >= wait
        } else {
            order < self.lamps && self.since < LINGER + wait
        }
    }
}

/// A lamp `dt` seconds on, toward lit or dark.
fn warm(level: f32, lit: bool, dt: f32) -> f32 {
    if lit { (level + dt / WARM).min(1.) } else { (level - dt / (WARM * 0.5)).max(0.) }
}

/// What a lamp gives at `level`: a flash as it strikes, a dull start, then
/// up to full. Old lamps do not come on like a torch.
pub(crate) fn glow(level: f32) -> f32 {
    if level <= 0. {
        0.
    } else if level < 0.08 {
        0.55
    } else if level < 0.2 {
        0.12
    } else {
        let t = (level - 0.2) / 0.8;
        0.12 + 0.88 * t * t * (3. - 2. * t)
    }
}

/// How many of a place's lamps the feeder will carry.
fn carried(service: Service, all: u8) -> u8 {
    match service {
        Service::Unavailable => 0,
        Service::Reduced => all.div_ceil(2),
        Service::Normal => all,
    }
}

/// Where there is light enough that nobody needs a lantern of their own,
/// and who has stood theirs on the sand.
#[derive(Resource, Default)]
pub struct Lit {
    pools: Vec<(Vec3, f32)>,
    owners: Vec<usize>,
}

impl Lit {
    pub fn spares(&self, who: usize, at: Vec3) -> bool {
        self.owners.contains(&who)
            || self.pools.iter().any(|&(middle, reach)| middle.xz().distance_squared(at.xz()) < reach * reach)
    }
}

#[derive(Resource, Default)]
pub(crate) struct Switches([Switch; 3]);

/// Where each place is and how far its light reaches.
#[derive(Resource, Default)]
pub(crate) struct Grounds([Option<(Vec3, f32)>; 3]);

fn steel(materials: &mut Assets<StandardMaterial>, rgb: u32, rough: f32, metal: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: crate::scene::color(rgb),
        perceptual_roughness: rough,
        metallic: metal,
        ..default()
    })
}

fn glass(materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: crate::scene::color(0xd8d2c0),
        emissive: LinearRgba::BLACK,
        perceptual_roughness: 0.3,
        ..default()
    })
}

/// A beam from `a` to `b`.
fn beam(a: Vec3, b: Vec3) -> Transform {
    let span = b - a;
    Transform::from_translation((a + b) / 2.)
        .with_rotation(Quat::from_rotation_arc(Vec3::Y, span.normalize_or(Vec3::Y)))
        .with_scale(Vec3::new(1., span.length(), 1.))
}

/// A wire hung from `a` to `b`, sagging `sag` in the middle, as `parts` points.
fn hung(a: Vec3, b: Vec3, sag: f32, parts: usize) -> Vec<Vec3> {
    (0..=parts)
        .map(|k| {
            let t = k as f32 / parts as f32;
            a.lerp(b, t) - Vec3::Y * sag * 4. * t * (1. - t)
        })
        .collect()
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let d = &feed.data;
    let ground = |p: Vec3| p.with_y(crate::roadbed::ground(&feed, f64::from(p.x), f64::from(p.z)));
    let galvanised = steel(&mut materials, 0x6f787a, 0.55, 0.7);
    let dark = steel(&mut materials, 0x2b2f35, 0.7, 0.3);
    let timber = steel(&mut materials, 0x4a3c2e, 0.95, 0.);
    let wire = steel(&mut materials, 0x1d1f22, 0.9, 0.);
    let unit = meshes.add(Cylinder::new(1., 1.));
    let cube = meshes.add(Cuboid::default());
    let mut grounds = Grounds::default();

    // Hill path: two masts along each touchline, each with a pair of old
    // flood lamps on a cross arm, and the cable strung between them.
    if let Some(room) = d.rooms.iter().position(|r| r.key == sim_core::field_game::VENUE) {
        let at = field_game::pitch(d, room);
        grounds.0[0] = Some((at, field_game::HALF_LENGTH + field_game::APRON.x + 5.));
        let line = field_game::HALF_WIDTH + field_game::APRON.y + 1.6;
        let shaft = meshes.add(ConicalFrustum { radius_top: 0.075, radius_bottom: 0.15, height: MAST });
        let mut heads = [Vec3::ZERO; 4];
        // Round the pitch, so the lamps strike one after another round it.
        let feet = [(-9.5, -line), (9.5, -line), (9.5, line), (-9.5, line)];
        for (order, (x, z)) in feet.into_iter().enumerate() {
            let order = order as u8;
            let foot = ground(at + Vec3::new(x, 0., z));
            let top = foot + Vec3::Y * MAST;
            heads[order as usize] = top;
            commands.spawn((
                Mesh3d(shaft.clone()),
                MeshMaterial3d(galvanised.clone()),
                Transform::from_translation(foot + Vec3::Y * MAST / 2.),
            ));
            // A concrete foot, and climbing pegs up the lower half.
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(steel(&mut materials, 0x8a8a84, 0.95, 0.)),
                Transform::from_translation(foot + Vec3::Y * 0.12).with_scale(Vec3::new(0.62, 0.3, 0.62)),
            ));
            for peg in 0..7 {
                let side = if peg % 2 == 0 { 1. } else { -1. };
                commands.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(dark.clone()),
                    Transform::from_translation(foot + Vec3::new(side * 0.2, 2.4 + peg as f32 * 0.45, 0.))
                        .with_scale(Vec3::new(0.26, 0.03, 0.03)),
                    NotShadowCaster,
                ));
            }
            // The arm lies along the touchline; the lamps look across it.
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(dark.clone()),
                Transform::from_translation(top - Vec3::Y * 0.25).with_scale(Vec3::new(1.9, 0.09, 0.09)),
            ));
            let lens = glass(&mut materials);
            let inward = -z.signum();
            // One lamp for the middle of this half, one for its goal mouth.
            let aims = [
                at + Vec3::new(x * 0.35, 0., inward * 1.5),
                at + Vec3::new(x.signum() * (field_game::HALF_LENGTH - 3.), 0., inward * 2.),
            ];
            for (k, aim) in aims.into_iter().enumerate() {
                let head = top + Vec3::new((k as f32 - 0.5) * 1.3, -0.05, 0.);
                commands
                    .spawn((
                        Transform::from_translation(head).looking_at(aim, Vec3::Y),
                        Visibility::Inherited,
                    ))
                    .with_children(|lamp| {
                        // The housing, its hood and the glass.
                        lamp.spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(dark.clone()),
                            Transform::from_xyz(0., 0., 0.05).with_scale(Vec3::new(0.56, 0.42, 0.22)),
                        ));
                        lamp.spawn((
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(dark.clone()),
                            Transform::from_xyz(0., 0.235, -0.14).with_scale(Vec3::new(0.6, 0.03, 0.34)),
                        ));
                        lamp.spawn((
                            Glass { place: Place::Pitch, order, shown: -1. },
                            Mesh3d(cube.clone()),
                            MeshMaterial3d(lens.clone()),
                            Transform::from_xyz(0., 0., -0.07).with_scale(Vec3::new(0.48, 0.34, 0.03)),
                            NotShadowCaster,
                        ));
                    });
            }
            // One light for the pair: it falls between the two aims.
            let aim = aims[0].lerp(aims[1], 0.4);
            commands.spawn((
                Lamp { place: Place::Pitch, order, level: 0. },
                Full(FLOOD_LUMENS),
                SpotLight {
                    color: crate::style::raw(WARM_WHITE),
                    intensity: 0.,
                    range: 60.,
                    radius: 0.3,
                    inner_angle: 0.5,
                    outer_angle: 1.2,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_translation(top - Vec3::Y * 0.1 + Vec3::Z * inward * 0.3).looking_at(aim, Vec3::Y),
                Visibility::Hidden,
            ));
        }
        // The switch box on the first mast, where whoever brings the ball
        // throws it, and the cable from mast to mast along each touchline.
        let first = ground(at + Vec3::new(feet[0].0, 0., feet[0].1));
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(steel(&mut materials, 0x7b8a7a, 0.6, 0.4)),
            Transform::from_translation(first + Vec3::new(0., 1.35, 0.2)).with_scale(Vec3::new(0.3, 0.42, 0.16)),
        ));
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(steel(&mut materials, 0xb5402a, 0.6, 0.2)),
            Transform::from_translation(first + Vec3::new(0.19, 1.4, 0.2))
                .with_rotation(Quat::from_rotation_z(0.5))
                .with_scale(Vec3::new(0.04, 0.2, 0.04)),
            NotShadowCaster,
        ));
        for (a, b) in [(0, 1), (3, 2)] {
            let run = hung(heads[a] - Vec3::Y * 0.4, heads[b] - Vec3::Y * 0.4, 0.9, 8);
            for pair in run.windows(2) {
                commands.spawn((
                    Mesh3d(unit.clone()),
                    MeshMaterial3d(wire.clone()),
                    beam(pair[0], pair[1]).with_scale(Vec3::new(0.02, (pair[1] - pair[0]).length(), 0.02)),
                    NotShadowCaster,
                ));
            }
        }
    }

    // A string of bulbs between timber posts: the posts, the wire, a bulb
    // every so often and a light under each span.
    let mut string = |commands: &mut Commands,
                      materials: &mut Assets<StandardMaterial>,
                      place: Place,
                      first: u8,
                      feet: [Vec3; 2],
                      bulbs: usize,
                      under: usize| {
        const POST: f32 = 3.5;
        let tops = feet.map(|foot| foot + Vec3::Y * POST);
        for foot in feet {
            commands.spawn((
                Mesh3d(unit.clone()),
                MeshMaterial3d(timber.clone()),
                Transform::from_translation(foot + Vec3::Y * POST / 2.).with_scale(Vec3::new(0.065, POST, 0.065)),
            ));
        }
        let sag = (tops[1] - tops[0]).length() * 0.06;
        let run = hung(tops[0] - Vec3::Y * 0.08, tops[1] - Vec3::Y * 0.08, sag, bulbs + 1);
        for pair in run.windows(2) {
            commands.spawn((
                Mesh3d(unit.clone()),
                MeshMaterial3d(wire.clone()),
                beam(pair[0], pair[1]).with_scale(Vec3::new(0.014, (pair[1] - pair[0]).length(), 0.014)),
                NotShadowCaster,
            ));
        }
        let lens = glass(materials);
        let ball = meshes.add(Sphere::new(0.095));
        for point in &run[1..run.len() - 1] {
            commands.spawn((
                Glass { place, order: first, shown: -1. },
                Mesh3d(ball.clone()),
                MeshMaterial3d(lens.clone()),
                Transform::from_translation(*point - Vec3::Y * 0.11).with_scale(Vec3::new(1., 1.3, 1.)),
                NotShadowCaster,
            ));
        }
        // Off to one side of whoever is under the string, so it lights
        // their faces and not only the tops of their heads.
        let middle = run[under];
        commands.spawn((
            Lamp { place, order: first, level: 0. },
            Full(STRING_LUMENS),
            PointLight {
                color: crate::style::raw(crate::style::LAMP),
                intensity: 0.,
                range: 15.,
                radius: 0.3,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_translation(middle - Vec3::Y * 0.2),
            Visibility::Hidden,
        ));
    };

    // The rope: two strings crossed over the sand.
    if let Some(room) = d.rooms.iter().position(|r| r.key == sim_core::ring::VENUE) {
        let at = ring::top(&feed, room);
        grounds.0[1] = Some((at, 9.));
        let out = sim_core::ring::bout::RADIUS + 2.6;
        for (k, a) in [0.6f32, 0.6 + std::f32::consts::FRAC_PI_2].into_iter().enumerate() {
            let way = Vec3::new(a.cos(), 0., a.sin()) * out;
            string(&mut commands, &mut materials, Place::Rope, k as u8, [ground(at + way), ground(at - way)], 6, 2);
        }
    }

    // The green: one long string down the side the watchers stand on, in
    // two spans.
    if let Some(site) = tug::site(&feed) {
        grounds.0[2] = Some((site.at, 13.));
        let along = Quat::from_rotation_y(-site.turn);
        let post = |x: f32| ground(site.at + along * Vec3::new(x, 0., -3.4));
        string(&mut commands, &mut materials, Place::Green, 0, [post(-9.), post(0.)], 6, 4);
        string(&mut commands, &mut materials, Place::Green, 1, [post(0.), post(9.)], 6, 3);
    }
    commands.insert_resource(grounds);
}

/// How dark it is for lamp purposes: 0 by day, 1 at night, and fog counts.
fn darkness(feed: &Feed, view: &crate::View) -> f32 {
    if !view.atmosphere || view.atlas {
        return 0.;
    }
    let dark = 1. - crate::scene::day_amount(feed.view.minute);
    if feed.view.weather.fog { dark.max(0.6) } else { dark }
}

pub fn show(
    feed: Res<Feed>,
    view: Res<crate::View>,
    time: Res<Time>,
    grounds: Option<Res<Grounds>>,
    eye: Query<&GlobalTransform, With<crate::scene::MainCam>>,
    mut switches: ResMut<Switches>,
    mut lit: ResMut<Lit>,
    mut begun: Local<bool>,
    mut lamps: Query<(
        &mut Lamp,
        &Full,
        &GlobalTransform,
        &mut Visibility,
        Option<&mut SpotLight>,
        Option<&mut PointLight>,
    )>,
    mut panes: Query<(&mut Glass, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(grounds) = grounds else { return };
    let f = &feed.view;
    let dusk = darkness(&feed, &view) > DUSK;
    let service = f.reach_power.home_service();
    // A still, a first look or a skip shows the lamps as they would be by now.
    let snap = !*begun || f.speed == 0 || f.speed > 20;
    *begun = true;
    let dt = time.delta_secs().min(0.1);
    let wanted = [
        (f.field_game.is_some(), carried(service, 4)),
        (f.ring.is_some(), carried(service, 2)),
        (f.tug.is_some(), carried(service, 2)),
    ];
    for (switch, (used, lamps)) in switches.0.iter_mut().zip(wanted) {
        switch.set(dusk && used && lamps > 0, lamps, dt);
        if snap {
            switch.since = f32::MAX;
        }
    }
    let at = |place: Place| PLACES.iter().position(|&p| p == place).unwrap();
    let eye = eye.iter().next().map(GlobalTransform::translation);
    let mut up = [0f32; 3];
    let mut levels = [[0f32; 4]; 3];
    for (mut lamp, full, pose, mut seen, spot, point) in &mut lamps {
        let k = at(lamp.place);
        let reached = switches.0[k].reached(lamp.order);
        let level = if snap { f32::from(u8::from(reached)) } else { warm(lamp.level, reached, dt) };
        if lamp.level != level {
            lamp.level = level;
        }
        up[k] = up[k].max(level);
        levels[k][usize::from(lamp.order).min(3)] = level;
        let intensity = full.0 * glow(level);
        if let Some(mut spot) = spot {
            if spot.intensity != intensity {
                spot.intensity = intensity;
            }
            let near = eye.is_none_or(|eye| eye.distance_squared(pose.translation()) < SHADOW_SIGHT * SHADOW_SIGHT);
            let shadows = intensity > 0. && near;
            if spot.shadows_enabled != shadows {
                spot.shadows_enabled = shadows;
            }
        }
        if let Some(mut point) = point
            && point.intensity != intensity
        {
            point.intensity = intensity;
        }
        seen.set_if_neq(if intensity > 0. { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (mut pane, material) in &mut panes {
        let shown = glow(levels[at(pane.place)][usize::from(pane.order).min(3)]);
        // Each mast's glasses share a material; write it only on a change.
        if pane.shown != shown {
            pane.shown = shown;
            let emissive = LinearRgba::rgb(9., 8.2, 6.4) * shown;
            if let Some(m) = materials.get(&material.0)
                && m.emissive != emissive
                && let Some(m) = materials.get_mut(&material.0)
            {
                m.emissive = emissive;
            }
        }
    }
    lit.pools.clear();
    for (k, ground) in grounds.0.iter().enumerate() {
        if let Some((middle, reach)) = *ground
            && up[k] > 0.5
        {
            lit.pools.push((middle, reach));
        }
    }
}

/// A storm lantern stood on the sand by somebody's things.
#[derive(Component)]
pub(crate) struct SandLantern(u32);

/// After dark whoever has set their things down on the strand stands their
/// lantern beside them, a little up the sand, and it stays there while
/// they are in the water or along the wrack. A row of them shows from far
/// off how many are down there; a lantern with nothing left beside it is a
/// thing the tide has had.
pub fn stand_lanterns(
    mut commands: Commands,
    feed: Res<Feed>,
    view: Res<crate::View>,
    mut lit: ResMut<Lit>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lanterns: Query<(Entity, &SandLantern, &mut Transform, &mut Visibility)>,
    mut parts: Local<Option<(Handle<Mesh>, Handle<Mesh>, Handle<StandardMaterial>, Handle<StandardMaterial>)>>,
) {
    let now = feed.view.visual_time();
    let dusk = darkness(&feed, &view) > DUSK;
    let records = &feed.view.tidelines;
    let stands = |t: &sim_core::tideline::SetDown| {
        if dusk { crate::tideline::lantern(&feed, t, now) } else { None }
    };
    lit.owners.clear();
    let mut drawn = vec![];
    for (entity, &SandLantern(serial), mut place, mut seen) in &mut lanterns {
        let Some(t) = records.iter().find(|t| t.serial == serial) else {
            commands.entity(entity).despawn();
            continue;
        };
        drawn.push(serial);
        match stands(t) {
            Some(at) => {
                place.translation = at;
                seen.set_if_neq(Visibility::Inherited);
                lit.owners.push(t.who);
            }
            None => {
                seen.set_if_neq(Visibility::Hidden);
            }
        }
    }
    for t in records.iter().filter(|t| !drawn.contains(&t.serial)) {
        let Some(at) = stands(t) else { continue };
        let (cube, rod, flame, iron) = parts.get_or_insert_with(|| {
            (
                meshes.add(Cuboid::default()),
                meshes.add(Cylinder::new(1., 1.)),
                materials.add(StandardMaterial {
                    base_color: crate::style::raw(0xffe2a0),
                    emissive: LinearRgba::rgb(6., 4.4, 2.),
                    ..default()
                }),
                materials.add(steel_plain(0x2b2f35)),
            )
        });
        lit.owners.push(t.who);
        commands
            .spawn((
                SandLantern(t.serial),
                PointLight {
                    color: crate::style::raw(crate::style::LAMP),
                    intensity: LANTERN_LUMENS,
                    range: 9.,
                    radius: 0.06,
                    shadows_enabled: false,
                    ..default()
                },
                // The light is the flame, a hand above the sand.
                // Drawn over size like the things beside it, to be found from up the strand.
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(t.serial as f32 * 2.3)).with_scale(Vec3::splat(1.6)),
                Visibility::Inherited,
            ))
            .with_children(|lantern| {
                // Tank, glass, cap, and the wire bail stood up over it.
                for (mesh, material, y, size) in [
                    (rod.clone(), iron.clone(), 0.05, Vec3::new(0.1, 0.1, 0.1)),
                    (cube.clone(), flame.clone(), 0.2, Vec3::new(0.11, 0.2, 0.11)),
                    (rod.clone(), iron.clone(), 0.32, Vec3::new(0.085, 0.05, 0.085)),
                    (cube.clone(), iron.clone(), 0.27, Vec3::new(0.26, 0.012, 0.012)),
                    (cube.clone(), iron.clone(), 0.44, Vec3::new(0.26, 0.012, 0.012)),
                ] {
                    lantern.spawn((
                        Mesh3d(mesh),
                        MeshMaterial3d(material),
                        Transform::from_xyz(0., y - 0.2, 0.).with_scale(size),
                        NotShadowCaster,
                    ));
                }
                for side in [-0.13, 0.13] {
                    lantern.spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(iron.clone()),
                        Transform::from_xyz(side, 0.155, 0.).with_scale(Vec3::new(0.012, 0.18, 0.012)),
                        NotShadowCaster,
                    ));
                }
            });
    }
}

fn steel_plain(rgb: u32) -> StandardMaterial {
    StandardMaterial { base_color: crate::scene::color(rgb), perceptual_roughness: 0.7, ..default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamps_strike_in_order_and_go_out_after_the_walk_off() {
        let mut s = Switch::default();
        // Never thrown: nothing is lit, however long it has been.
        assert!((0..4).all(|k| !s.reached(k)));
        s.set(true, 4, 0.016);
        assert!(s.reached(0) && !s.reached(1), "the first strikes at the throw");
        for _ in 0..40 {
            s.set(true, 4, 0.016);
        }
        // 0.64 s on: the second has struck, the third has not.
        assert!(s.reached(1) && !s.reached(2));
        for _ in 0..200 {
            s.set(true, 4, 0.016);
        }
        assert!((0..4).all(|k| s.reached(k)));
        s.set(false, 4, 0.016);
        assert!((0..4).all(|k| s.reached(k)), "they stay on for the walk off");
        let mut t = 0.;
        while t < LINGER + 0.1 {
            s.set(false, 4, 0.05);
            t += 0.05;
        }
        assert!(!s.reached(0) && s.reached(1), "and go out in the order they came on");
        for _ in 0..100 {
            s.set(false, 4, 0.05);
        }
        assert!((0..4).all(|k| !s.reached(k)));
    }

    #[test]
    fn a_short_supply_lights_half_and_an_outage_none() {
        assert_eq!(carried(Service::Normal, 4), 4);
        assert_eq!(carried(Service::Reduced, 4), 2);
        assert_eq!(carried(Service::Reduced, 2), 1);
        assert_eq!(carried(Service::Unavailable, 4), 0);
        let mut s = Switch::default();
        s.set(true, carried(Service::Reduced, 4), 0.016);
        s.since = f32::MAX;
        assert!(s.reached(0) && s.reached(1) && !s.reached(2) && !s.reached(3));
    }

    #[test]
    fn a_lamp_flashes_then_comes_up_and_never_overshoots() {
        assert_eq!(glow(0.), 0.);
        assert!(glow(0.04) > glow(0.15), "it flashes as it strikes, then drops back");
        let mut last = glow(0.2);
        for k in 21..=100 {
            let now = glow(k as f32 / 100.);
            assert!(now >= last && now <= 1.);
            last = now;
        }
        assert_eq!(glow(1.), 1.);
        // Full in WARM seconds, dark in half that.
        let mut level = 0.;
        for _ in 0..(WARM / 0.05) as usize + 1 {
            level = warm(level, true, 0.05);
        }
        assert_eq!(level, 1.);
        for _ in 0..(WARM * 0.5 / 0.05) as usize + 1 {
            level = warm(level, false, 0.05);
        }
        assert_eq!(level, 0.);
    }

    #[test]
    fn nobody_in_the_light_needs_a_lantern() {
        let lit = Lit { pools: vec![(Vec3::new(100., 3., 50.), 20.)], owners: vec![7] };
        assert!(lit.spares(1, Vec3::new(110., 0., 60.)));
        assert!(!lit.spares(1, Vec3::new(125., 0., 50.)));
        // Whoever stood a lantern on the sand left theirs there.
        assert!(lit.spares(7, Vec3::new(900., 0., 900.)));
    }
}
