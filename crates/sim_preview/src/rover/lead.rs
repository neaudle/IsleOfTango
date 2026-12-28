//! A lead to charge on, away from the depot (`sim_core::bot_leads`).
//!
//! Each is a tarred post beside a door with a tin hood, a meter box and
//! a wire slung across from the eaves. Low on the post an arm holds out
//! a shoe: two sprung copper leaves at the height of the bot's bumper.
//! There is no key for it. Put the nose on the shoe, square and at a
//! walk, and the cell fills; back off and it lets go. Come at it hard or
//! crooked and the post rocks and the bot comes away with nothing.
//!
//! The lamp under the hood says what the socket is worth: amber for the
//! kettle socket any stranger gets, green where somebody has opened the
//! big one for this bot, and a small painted bot hangs on the post that
//! has been opened or hung out for it.
use super::*;
use crate::infra::Soup;
use sim_core::LeadKind;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// From the middle of the bot to its bumper, metres.
const NOSE: f32 = 0.52;
/// How far the shoe stands out from the post.
const ARM: f32 = 0.36;
/// The post stands this far out from the wall it is wired to.
const OUT: f32 = 1.7;
/// Closing faster than this the shoe throws the bot off, metres a second.
const GENTLE: f32 = 2.2;
/// The leaves reach this far either side of the middle.
const LEAF: f32 = 0.2;
/// Backed off this far, the leaves let go.
const OFF: f32 = 0.14;

const TAR: u32 = 0x2b2622;
const CREAM: u32 = 0xe6dfc8;
const SOCK: u32 = 0xd9773a;
const HOOD: u32 = 0x9c4a32;
const BOARD: u32 = 0x7a7266;
const BOX: u32 = 0x6f7d73;
const SIGN: u32 = 0x1c1c1c;
const BOLT: u32 = 0xe9c23c;
const STEEL: u32 = 0x3b3d3c;
const COPPER: u32 = 0xc08045;
const TIN: u32 = 0x9a9d98;
const STONE: u32 = 0x8a877f;
const COOLER: u32 = 0x3f7fa6;

fn rgb(c: u32) -> [f32; 4] {
    scene::color(c).to_linear().to_f32_array()
}

/// Where a lead stands: the foot of its post and the way its shoe faces.
#[derive(Clone, Copy)]
pub(crate) struct Site {
    pub foot: Vec3,
    pub out: Vec3,
}

impl Site {
    fn shoe(&self) -> Vec3 {
        self.foot + self.out * ARM
    }
}

static SITES: LazyLock<Mutex<HashMap<(u64, usize), Site>>> = LazyLock::new(default);

/// The post by the door of `place`: clear of the porch, out from the
/// wall far enough that a bot nosed onto it is not against the house.
pub(crate) fn site(feed: &Feed, place: usize) -> Site {
    let key = (feed.seed, place);
    if let Some(site) = SITES.lock().unwrap().get(&key) {
        return *site;
    }
    let d = &feed.data;
    let r = &d.rooms[place];
    let q = scene::facing(d, place);
    let half = r.width as f32 / 2.;
    // Past the end of the porch roof, or out beyond it where the porch
    // runs the whole front. A shop's flag pole has the left end
    // (`storefront::pole_spot`), so the lead takes the right, or stands
    // well past the flag where there is no room on the right.
    let (porch, deep) = crate::exterior::door_canopy(d, place).unwrap_or((4.2, 1.9));
    let right = r.door_x as f32 + porch / 2. + 1.;
    let x = if right < half - 0.8 { right } else { r.door_x as f32 - porch / 2. - 2.6 };
    let x = x.clamp(0.8 - half, half - 0.8);
    let under = (x - r.door_x as f32).abs() < porch / 2. + 0.6;
    let z = r.depth as f32 / 2. + if under { deep + 1. } else { OUT };
    let foot = ground(feed, scene::center(r) + q * Vec3::new(x, 0., z));
    let site = Site { foot, out: q * Vec3::Z };
    // The road bed is laid a moment after the island opens; a post is
    // only stood once on ground that will not move under it.
    if feed.roads.get().is_some() {
        SITES.lock().unwrap().insert(key, site);
    }
    site
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Docking {
    /// The place whose shoe the nose is on.
    on: Option<usize>,
    /// The post last hit too hard, how hard, and how long ago.
    #[serde(skip)]
    rock: Option<(usize, f32, f32)>,
    /// Seconds until the island is told again that the nose is still on.
    #[serde(skip)]
    again: f32,
}

impl Rover {
    /// The shoe and the bumper. Run after the wheels have moved.
    pub(super) fn lead_step(&mut self, feed: &Feed, dt: f32) {
        if let Some((_, _, age)) = &mut self.lead.rock {
            *age += dt;
            if *age > 2.5 {
                self.lead.rock = None;
            }
        }
        let fwd = self.heading();
        let nose = self.pos + fwd * NOSE;
        let mut touching = None;
        for lead in &feed.view.rover_leads {
            let room = &feed.data.rooms[lead.place];
            let reach = (room.width.max(room.depth) as f32) * 0.5 + 8.;
            if (scene::center(room) - self.pos).xz().length_squared() > reach * reach {
                continue;
            }
            let s = site(feed, lead.place);
            let rel = (nose - s.shoe()).with_y(0.);
            let along = rel.dot(s.out);
            let across = (rel - s.out * along).length();
            if across < LEAF + 0.14 && (-0.6..0.02).contains(&along) && fwd.dot(s.out) < -0.4 {
                touching = Some((lead.place, s, along, across));
            }
        }
        let Some((place, s, along, across)) = touching else {
            if let Some(on) = self.lead.on {
                let rel = (nose - site(feed, on).shoe()).with_y(0.);
                if rel.length() > OFF {
                    self.lead.on = None;
                    self.bumps.jolt_v.x -= 0.5;
                    let _ = feed.input.try_send(Cmd::RoverDock(None));
                }
            }
            return;
        };
        let closing = -self.velocity().dot(s.out);
        // Nothing goes through the post.
        self.pos = ground(feed, self.pos - s.out * along.min(0.));
        if self.lead.on == Some(place) {
            if closing > 0. {
                self.set_velocity(self.velocity() + s.out * closing);
            }
            // A cell that was full and no longer is, or a lead the wheels
            // shook it off: still nose-on, so still charging.
            self.lead.again -= dt;
            let kit = &feed.view.rover_kit;
            if self.lead.again <= 0. && !kit.plugged && kit.charge < kit.cell() && kit.fitting.is_none() {
                self.lead.again = 1.;
                let _ = feed.input.try_send(Cmd::RoverDock(Some(place)));
            }
            return;
        }
        let square = across < LEAF && fwd.dot(s.out) < -0.86;
        if closing > GENTLE {
            // Thrown off: the leaves are springs.
            self.set_velocity(s.out * closing * 0.35);
            self.bumps.jolt_v.x += 1.2 + 0.4 * closing;
            self.lead.rock = Some((place, closing, 0.));
            self.gear_flash("Too hard · come onto the shoe at a walk".into());
        } else if square && closing > -0.05 {
            self.lead.on = Some(place);
            self.lead.again = 1.;
            self.set_velocity(Vec3::ZERO);
            self.bumps.jolt_v.x += 0.7;
            self.lead.rock = Some((place, 0.6, 0.));
            let _ = feed.input.try_send(Cmd::RoverDock(Some(place)));
            // Why it is slow, said once as the leaves take hold.
            if feed.view.rover_leads.iter().any(|l| l.place == place && !l.open) {
                self.gear_flash("Nobody here knows you yet · a stranger gets the kettle socket".into());
            }
        } else if closing > 0. {
            // Crooked or off to one side: it is only a post.
            self.set_velocity(self.velocity() + s.out * closing);
        }
    }

    /// The nearest place to fill the cell, by name, and how far.
    pub(super) fn lead_nearest(&self, feed: &Feed) -> (String, f32) {
        let depot = ("the depot".to_string(), self.depot_pad.distance(self.pos));
        feed.view
            .rover_leads
            .iter()
            .map(|l| (feed.data.rooms[l.place].name.clone(), site(feed, l.place).foot.distance(self.pos)))
            .chain([depot])
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    }

    /// What the lead under the nose is doing, or the one within sight
    /// when the cell could use it.
    pub(super) fn lead_instruction(&self, feed: &Feed) -> Option<String> {
        let kit = &feed.view.rover_kit;
        let leads = &feed.view.rover_leads;
        if let Some(lead) = self.lead.on.and_then(|on| leads.iter().find(|l| l.place == on)) {
            let name = &feed.data.rooms[lead.place].name;
            let cell = kit.charge * 100 / kit.cell();
            return Some(if kit.charge >= kit.cell() {
                format!("Cell full · back off the lead at {name}")
            } else if lead.open {
                format!("On the lead at {name} · {cell}% · big socket")
            } else {
                format!("On the lead at {name} · {cell}% · kettle socket, slow")
            });
        }
        if kit.charge * 10 >= kit.cell() * 9 {
            return None;
        }
        leads
            .iter()
            .find(|l| site(feed, l.place).foot.distance_squared(self.pos) < 100.)
            .map(|l| format!("Lead at {} · nose onto the shoe at a walk", feed.data.rooms[l.place].name))
    }

    /// The place whose shoe the nose is on.
    pub(super) fn lead_on(&self) -> Option<usize> {
        self.lead.on
    }

    /// A development rig for stills (`rehearse.rs`, `lead=2.5`): the bot
    /// stands that far out from the lead nearest `aim`, square on, with
    /// most of the cell gone.
    pub fn stage_lead(&mut self, feed: &Feed, aim: Vec3, nth: usize, back: f32) -> Option<String> {
        if feed.view.salt_stops.is_empty() || feed.roads.get().is_none() {
            return None;
        }
        self.init(feed);
        let mut leads: Vec<&sim_core::Lead> = feed.view.rover_leads.iter().collect();
        let far = |l: &sim_core::Lead| site(feed, l.place).foot.distance_squared(aim);
        leads.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let lead = *leads.get(nth.min(leads.len().saturating_sub(1)))?;
        let s = site(feed, lead.place);
        self.pos = ground(feed, s.shoe() + s.out * (NOSE + back));
        self.yaw = s.out.x.atan2(s.out.z);
        self.set_velocity(Vec3::ZERO);
        for _ in 0..4 {
            let _ = feed.input.try_send(Cmd::RoverRolled(400));
        }
        Some(format!("the lead at {} is at x {:.1} z {:.1}", feed.data.rooms[lead.place].name, s.foot.x, s.foot.z))
    }

    /// How the rig's bot stands to the nearest shoe, in one line.
    pub fn stage_lead_report(&self, feed: &Feed) -> String {
        let nose = self.pos + self.heading() * NOSE;
        let gap = feed
            .view
            .rover_leads
            .iter()
            .map(|l| (nose - site(feed, l.place).shoe()).with_y(0.).length())
            .fold(f32::MAX, f32::min);
        let kit = &feed.view.rover_kit;
        format!(
            "nose {gap:.2} m from the shoe, {:.2} m/s, on {:?}, plugged {}, lead {:?}, cell {} of {}, said {:?}",
            self.speed,
            self.lead.on,
            kit.plugged,
            kit.lead,
            kit.charge,
            kit.cell(),
            self.gear.flash.as_ref().map(|f| f.0.clone())
        )
    }
}

/// The post as it stands on its own foot, shoe toward +z.
fn post() -> Soup {
    let mut s = Soup::default();
    let up = Quat::IDENTITY;
    s.boxed(Vec3::new(0., 0.72, 0.), Vec3::new(0.07, 0.74, 0.07), up, rgb(TAR));
    s.boxed(Vec3::new(0., 0.96, 0.), Vec3::new(0.075, 0.07, 0.075), up, rgb(CREAM));
    s.boxed(Vec3::new(0., 0.865, 0.), Vec3::new(0.075, 0.02, 0.075), up, rgb(SOCK));
    for (k, (x, z)) in [(0.14, -0.05), (-0.12, 0.04), (0.02, -0.15)].into_iter().enumerate() {
        s.prism(Vec3::new(x, -0.03, z), 0.1 - 0.012 * k as f32, 0.11, 5, k as f32, rgb(STONE));
    }
    // The back board, the hood over it and the meter box under the hood.
    s.boxed(Vec3::new(0., 1.3, -0.085), Vec3::new(0.27, 0.22, 0.014), up, rgb(BOARD));
    s.boxed(Vec3::new(0., 1.53, 0.07), Vec3::new(0.34, 0.014, 0.27), Quat::from_rotation_x(0.32), rgb(HOOD));
    // Boards laid for the wheels up to a stop bar under the shoe, so the
    // place to put the nose can be seen from the road.
    for k in 0..5 {
        let x = -0.44 + 0.22 * k as f32;
        let long = 0.72 + 0.05 * ((k * 7) % 3) as f32;
        let tint = if k % 2 == 0 { 0x9a917f } else { 0x857c6c };
        s.boxed(Vec3::new(x, 0.012, ARM + 0.08 + long), Vec3::new(0.1, 0.02, long), up, rgb(tint));
    }
    for k in 0..5 {
        let tint = if k % 2 == 0 { BOLT } else { SIGN };
        s.boxed(Vec3::new(-0.44 + 0.22 * k as f32, 0.06, ARM + 0.02), Vec3::new(0.11, 0.045, 0.04), up, rgb(tint));
    }
    s.boxed(Vec3::new(0., 1.24, 0.01), Vec3::new(0.1, 0.12, 0.07), up, rgb(BOX));
    s.boxed(Vec3::new(-0.03, 1.28, 0.083), Vec3::new(0.045, 0.045, 0.004), up, rgb(CREAM));
    s.boxed(Vec3::new(-0.03, 1.285, 0.088), Vec3::new(0.004, 0.03, 0.002), Quat::from_rotation_z(0.6), rgb(SIGN));
    // A black plate with a bolt on it, where a driver's eye falls.
    s.boxed(Vec3::new(0., 1.02, 0.066), Vec3::new(0.075, 0.075, 0.006), up, rgb(SIGN));
    let z = 0.074;
    s.tris(
        &[
            [0.022, 1.075, z],
            [-0.034, 1.012, z],
            [0.002, 1.012, z],
            [-0.002, 1.028, z],
            [-0.022, 0.965, z],
            [0.034, 1.028, z],
        ],
        rgb(BOLT),
    );
    // The arm, the shoe on the end of it and the lead down to the shoe.
    s.beam(Vec3::new(0., 0.36, 0.04), Vec3::new(0., 0.36, ARM - 0.07), 0.024, rgb(STEEL));
    s.boxed(Vec3::new(0., 0.36, ARM - 0.07), Vec3::new(0.12, 0.085, 0.012), up, rgb(TIN));
    for side in [-1., 1.] {
        s.boxed(
            Vec3::new(side * 0.085, 0.36, ARM - 0.03),
            Vec3::new(0.007, 0.07, 0.055),
            Quat::from_rotation_y(side * 0.5),
            rgb(COPPER),
        );
    }
    let run = [
        Vec3::new(0.07, 1.13, 0.06),
        Vec3::new(0.12, 0.84, 0.1),
        Vec3::new(0.11, 0.56, 0.14),
        Vec3::new(0.05, 0.4, ARM - 0.09),
    ];
    for w in run.windows(2) {
        s.beam(w[0], w[1], 0.013, rgb(SOCK));
    }
    // The wire across from the eaves, slack in the middle.
    let (a, b) = (Vec3::new(0., 1.52, -0.06), Vec3::new(0., 2.45, -OUT));
    let hang = |t: f32| a.lerp(b, t) - Vec3::Y * 0.28 * (1. - (2. * t - 1.).powi(2));
    for k in 0..6 {
        s.beam(hang(k as f32 / 6.), hang((k + 1) as f32 / 6.), 0.009, rgb(TAR));
    }
    s
}

/// A bot the size of a hand, cut from a board and painted, on a string.
fn tag() -> Soup {
    let mut s = Soup::default();
    let up = Quat::IDENTITY;
    let at = Vec3::new(-0.16, 1.0, 0.03);
    s.beam(at + Vec3::new(0., 0.07, 0.), Vec3::new(-0.08, 1.15, 0.0), 0.004, rgb(CREAM));
    s.boxed(at, Vec3::new(0.06, 0.042, 0.008), up, rgb(COOLER));
    s.boxed(at + Vec3::Y * 0.05, Vec3::new(0.064, 0.013, 0.009), up, rgb(CREAM));
    for x in [-0.036, 0.036] {
        s.boxed(at + Vec3::new(x, -0.05, 0.), Vec3::new(0.018, 0.018, 0.009), Quat::from_rotation_z(0.785), rgb(SIGN));
    }
    s
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Post,
    Lamp,
    Tag,
}

#[derive(Component)]
pub struct LeadPiece(usize, Part);

/// Stand a post for every lead there is, and keep its lamp, its painted
/// bot and its rocking true to the island and the driving.
pub fn leads(
    mut commands: Commands,
    v: Res<crate::View>,
    feed: Res<Feed>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut stood: Local<Vec<usize>>,
    mut pieces: Query<(&LeadPiece, &mut Transform, &mut Visibility, Option<&MeshMaterial3d<StandardMaterial>>)>,
) {
    let leads = &feed.view.rover_leads;
    if feed.roads.get().is_none() {
        return;
    }
    for lead in leads.iter().filter(|l| !stood.contains(&l.place)).collect::<Vec<_>>() {
        stood.push(lead.place);
        let s = site(&feed, lead.place);
        let turn = Quat::from_rotation_arc(Vec3::Z, s.out);
        let at = Transform::from_translation(s.foot).with_rotation(turn);
        let paint = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.85, ..default() });
        let name = Name::new("Charging lead");
        commands.spawn((LeadPiece(lead.place, Part::Post), name.clone(), Mesh3d(meshes.add(post().mesh())), MeshMaterial3d(paint.clone()), at, Visibility::Inherited));
        commands.spawn((LeadPiece(lead.place, Part::Tag), name.clone(), Mesh3d(meshes.add(tag().mesh())), MeshMaterial3d(paint), at, Visibility::Hidden));
        let mut lamp = Soup::default();
        lamp.drum(Vec3::new(0., 1.37, 0.15), 0.04, 0.06, [1.; 4]);
        let glow = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.4, ..default() });
        commands.spawn((LeadPiece(lead.place, Part::Lamp), name, Mesh3d(meshes.add(lamp.mesh())), MeshMaterial3d(glow), at, Visibility::Inherited));
    }
    let on = v.rover.lead.on.filter(|_| feed.view.rover_kit.plugged);
    let beat = 0.5 + 0.5 * (time.elapsed_secs() * 3.).sin();
    for (&LeadPiece(place, part), mut t, mut vis, material) in &mut pieces {
        let Some(lead) = leads.iter().find(|l| l.place == place) else { continue };
        let s = site(&feed, place);
        let rock = match v.rover.lead.rock {
            Some((hit, hard, age)) if hit == place => 0.035 * hard.min(6.) * (-3. * age).exp() * (age * 15.).cos(),
            _ => 0.,
        };
        let turn = Quat::from_rotation_arc(Vec3::Z, s.out) * Quat::from_rotation_x(-rock);
        if t.rotation != turn {
            t.rotation = turn;
        }
        match part {
            Part::Post => {}
            Part::Tag => {
                let show = lead.kind == LeadKind::Door || lead.by.is_some();
                vis.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
            }
            Part::Lamp => {
                let Some(m) = material.and_then(|m| materials.get_mut(&m.0)) else { continue };
                let colour = if lead.open { LinearRgba::rgb(0.25, 1.6, 0.55) } else { LinearRgba::rgb(1.7, 0.85, 0.15) };
                let want = colour * if on == Some(place) { 1.2 + 3. * beat } else { 1.6 };
                if m.emissive != want {
                    m.emissive = want;
                }
            }
        }
    }
}

#[test]
fn the_shoe_takes_a_gentle_square_nose_and_throws_off_a_hard_one() {
    let feed = Feed::at(42, 0);
    let bed = crate::roadbed::RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
    let _ = feed.roads.set(std::sync::Arc::new(bed));
    // No post stands inside a wall, or closer to one than a bot is long.
    let walls = scene::ground_footprints(&feed.data);
    for l in &feed.view.rover_leads {
        let s = site(&feed, l.place);
        for f in &walls {
            let q = Quat::from_rotation_y(-f.yaw) * (s.shoe() + s.out * NOSE - f.centre);
            assert!(q.x.abs() > f.half.x + 0.6 || q.z.abs() > f.half.y + 0.6, "{} has no room to nose in", feed.data.rooms[l.place].key);
        }
    }
    let place = feed.view.rover_leads.first().expect("a yard keeps a lead out").place;
    let s = site(&feed, place);
    let mut bot = Rover::default();
    // Square on, a pace short of the shoe.
    let stand = |bot: &mut Rover, back: f32| {
        bot.pos = ground(&feed, s.shoe() + s.out * (NOSE + back));
        bot.yaw = (s.out.x).atan2(s.out.z);
        assert!(bot.heading().dot(s.out) < -0.99);
    };
    stand(&mut bot, 0.3);
    bot.set_velocity(-s.out * 4.);
    for _ in 0..30 {
        bot.pos += bot.velocity() / 60.;
        bot.lead_step(&feed, 1. / 60.);
    }
    assert!(bot.lead_on().is_none(), "a hard nose is thrown off");
    assert!(bot.velocity().dot(s.out) > 0.5);

    stand(&mut bot, 0.3);
    bot.set_velocity(-s.out * 1.);
    for _ in 0..60 {
        bot.pos += bot.velocity() / 60.;
        bot.lead_step(&feed, 1. / 60.);
    }
    assert_eq!(bot.lead_on(), Some(place));
    assert!(bot.velocity().length() < 0.01);
    let nose = bot.pos + bot.heading() * NOSE;
    assert!((nose - s.shoe()).with_y(0.).length() < 0.05, "it stops at the shoe, not in the post");

    let text = plate::shown(&bot, &feed);
    assert!(text.contains("Full") && text.contains("Back off") && !text.contains("Salt for"), "{text}");

    // Backing off lets go.
    bot.set_velocity(s.out * 1.);
    for _ in 0..30 {
        bot.pos += bot.velocity() / 60.;
        bot.lead_step(&feed, 1. / 60.);
    }
    assert!(bot.lead_on().is_none());
}
