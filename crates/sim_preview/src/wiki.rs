//! The island wiki, as the visitor meets it.
//!
//! Every named place has a page (`pages`), and none of it can be read
//! until the visitor has gone and looked. This watches where the lens and
//! the bot are and tells the island what they have found out
//! (`sim_core::wiki`): a place made out from a distance starts a stub,
//! being there writes the page, and every name on a page that can be read
//! becomes a red link, which is the next place to go. A name said by
//! someone the visitor is close to counts too.
//!
//! Out at the far places a cairn stands with a rag on a stick and a tin
//! under its top stones. Coming right up to it, by lens or on wheels,
//! finds the tin, and the page then copies out who has really signed.
//!
//! Nothing here is a gate. The map still names everything and Find still
//! goes anywhere; the wiki only keeps what the visitor has seen for
//! themselves, and never says how much is left.
pub mod pages;
mod window;

use crate::{Feed, View, bridge::Cmd, scene::MainCam};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use pages::{PAGES, Page};
use sim_core::wiki::{Known, Lead};
use std::collections::{HashMap, VecDeque};

/// How close the bot's wheels or the eye must come to a cairn.
const TIN_WHEELS: f32 = 7.;
const TIN_EYE: f32 = 14.;
/// How near the lens must look, and how close in it must be.
const TIN_LENS: f32 = 8.;
const TIN_SPAN: f32 = 45.;
/// How much bigger than a knee-high heap a cairn is built, so it shows
/// on a hillside, and how high on its stick the rag is tied.
const CAIRN: f32 = 1.5;
const RAG: f32 = 2.68;
/// Seconds a slip of paper stays up.
const SLIP: f64 = 7.;

/// One page's place in the world.
pub struct Place {
    pub page: &'static Page,
    /// The middle of it, on the ground (or the sea).
    pub at: Vec3,
    /// Where its cairn stands, if it has one on dry ground.
    pub cairn: Option<Vec3>,
    /// The island's rooms that are this place.
    pub rooms: Vec<usize>,
}

#[derive(Resource, Default)]
pub struct Places(pub Vec<Place>);

impl Places {
    pub fn of(&self, title: &str) -> Option<&Place> {
        self.0.iter().find(|p| p.page.title == title)
    }
}

/// A line of news, shown for a few seconds where it will not be in the way.
pub struct Slip {
    pub title: String,
    pub line: String,
    until: f64,
}

/// The wiki window and what has just been sent to the island.
#[derive(Default)]
pub struct Desk {
    pub open: bool,
    /// The page being read; `None` is the front page.
    pub page: Option<String>,
    trail: Vec<Option<String>>,
    slips: VecDeque<Slip>,
    /// Where the rail's button is, for a slip to open beside.
    pub rail: Option<egui::Rect>,
    /// What the island has been told and may not have published yet.
    sent: HashMap<String, (Known, bool, bool)>,
    /// The newest spoken exchange already listened to.
    heard: Option<u64>,
    /// The page the island was last told has been read.
    read_sent: Option<String>,
}

impl Desk {
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Opens a page, keeping the way back.
    pub fn read(&mut self, page: Option<String>) {
        if self.page != page {
            self.trail.push(self.page.take());
            self.page = page;
        }
        self.open = true;
    }

    fn back(&mut self) {
        if let Some(page) = self.trail.pop() {
            self.page = page;
        }
    }
}

/// How well a place is known, counting what is still on its way to the island.
fn known(desk: &Desk, feed: &Feed, title: &str) -> Option<Known> {
    feed.view.wiki.known(title).max(desk.sent.get(title).map(|s| s.0))
}

fn flat(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

fn ground(feed: &Feed, x: f32, z: f32) -> f32 {
    // The ground as drawn: out on the moor the turf stands above the survey.
    crate::terrain::standing_surface(&feed.ground, x as f64, z as f64) as f32
}

/// The rooms of the island that a page is about.
fn rooms(d: &sim_core::Content, title: &str) -> Vec<usize> {
    if let Some(k) = d.settlements.iter().position(|t| t.name == title) {
        return (0..d.rooms.len())
            .filter(|&j| {
                let key = &d.rooms[j].key;
                d.district(j) == k && !key.starts_with("outpost-") && !key.starts_with("sea-")
            })
            .collect();
    }
    let keys = [sim_core::Content::outpost_key(title), sim_core::Content::sea_key(title)];
    (0..d.rooms.len())
        .filter(|&j| keys.contains(&d.rooms[j].key) || d.rooms[j].name == title)
        .collect()
}

/// Finds where every page's place lies and stands a cairn at the far ones.
fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let mut places = vec![];
    for site in d.sites() {
        let Some(page) = pages::page(&site.name) else { continue };
        let (x, z) = (site.at[0] as f32, site.at[1] as f32);
        let at = Vec3::new(x, ground(&feed, x, z).max(0.), z);
        let cairn = page.cairn.and_then(|off| {
            let (cx, cz) = (x + off.x, z + off.y);
            let y = ground(&feed, cx, cz);
            // No cairn in the sea or on a slope stones would roll off.
            let fall = (ground(&feed, cx + 2., cz) - y).abs().max((ground(&feed, cx, cz + 2.) - y).abs());
            (y > 1.5 && fall < 2.2).then_some(Vec3::new(cx, y, cz))
        });
        places.push(Place { page, at, cairn, rooms: rooms(d, page.title) });
    }
    let matte = |c: u32, rough: f32| StandardMaterial {
        base_color: crate::style::color(c),
        perceptual_roughness: rough,
        reflectance: 0.2,
        ..default()
    };
    let stone = [materials.add(matte(0x6f6a62, 0.95)), materials.add(matte(0x8a857a, 0.95)), materials.add(matte(0x57534e, 0.95))];
    let lichen = materials.add(matte(0x9a9468, 0.95));
    let tin = materials.add(StandardMaterial { metallic: 0.5, ..matte(0xa33a2c, 0.45) });
    let lid = materials.add(StandardMaterial { metallic: 0.5, ..matte(0xe6d9b0, 0.4) });
    let wood = materials.add(matte(0x9c9486, 0.9));
    let rag = materials.add(StandardMaterial { cull_mode: None, double_sided: true, ..matte(0xd8612f, 0.8) });
    let rock = meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap());
    let cube = meshes.add(Cuboid::default());
    let stick = meshes.add(Cylinder::new(0.5, 1.));
    for (n, place) in places.iter().enumerate() {
        let Some(at) = place.cairn else { continue };
        // The same heap for the same place every time, and no two alike.
        let turn = n as f32 * 2.4;
        let part = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| {
            (Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t)
        };
        commands
            .spawn((
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(CAIRN)),
                Visibility::default(),
                Cairn,
            ))
            .with_children(|c| {
                // Three courses of stones, each smaller, then the cap.
                let mut k = 0;
                for (ring, (count, radius, y, size)) in
                    [(6, 0.62, 0.16, 0.56), (5, 0.42, 0.5, 0.5), (3, 0.22, 0.82, 0.44)].into_iter().enumerate()
                {
                    for i in 0..count {
                        let a = std::f32::consts::TAU * (i as f32 / count as f32) + ring as f32 * 0.5;
                        let wobble = ((n * 7 + k * 13) % 10) as f32 / 10.;
                        let s = size * (0.85 + 0.3 * wobble);
                        c.spawn(part(
                            &rock,
                            &stone[(n + k) % 3],
                            Transform::from_xyz(a.cos() * radius, y, a.sin() * radius)
                                .with_rotation(Quat::from_euler(EulerRot::YXZ, a + wobble, wobble * 0.6, 0.3 - wobble * 0.5))
                                .with_scale(Vec3::new(s * 1.25, s * 0.72, s)),
                        ));
                        k += 1;
                    }
                }
                c.spawn(part(
                    &rock,
                    &lichen,
                    Transform::from_xyz(0.02, 1.12, -0.03).with_scale(Vec3::new(0.62, 0.3, 0.5)),
                ));
                // The tin, one end showing between the second course and the cap.
                c.spawn(part(
                    &cube,
                    &tin,
                    Transform::from_xyz(0.36, 0.86, 0.3)
                        .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.7, 0., 0.16))
                        .with_scale(Vec3::new(0.36, 0.14, 0.25)),
                ));
                c.spawn(part(
                    &cube,
                    &lid,
                    Transform::from_xyz(0.35, 0.945, 0.3)
                        .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.7, 0., 0.16))
                        .with_scale(Vec3::new(0.385, 0.035, 0.275)),
                ));
                // A stick with a rag, so it can be told from a heap of stones.
                c.spawn(part(
                    &stick,
                    &wood,
                    Transform::from_xyz(-0.12, 1.6, 0.05)
                        .with_rotation(Quat::from_rotation_z(0.05))
                        .with_scale(Vec3::new(0.04, 2.6, 0.04)),
                ));
                c.spawn((part(&cube, &rag, Transform::from_xyz(0.1, RAG, 0.05).with_scale(Vec3::new(0.62, 0.34, 0.012))), Rag));
            });
    }
    commands.insert_resource(Places(places));
}

#[derive(Component)]
struct Cairn;

/// The rag on a cairn's stick, which the wind works.
#[derive(Component)]
struct Rag;

/// The rag stands out from the stick as hard as the wind is blowing.
fn flutter(
    time: Res<Time>,
    feed: Res<Feed>,
    mut rags: Query<(&mut Transform, &ChildOf), With<Rag>>,
    cairns: Query<&Transform, (With<Cairn>, Without<Rag>)>,
) {
    let kmh = feed.view.weather.wind_kmh as f32;
    let t = time.elapsed_secs();
    for (mut rag, parent) in &mut rags {
        let Ok(cairn) = cairns.get(parent.parent()) else { continue };
        // The island's weather comes mostly out of the south-west; the
        // cairn was turned its own way when it was built.
        let (turn, _, _) = cairn.rotation.to_euler(EulerRot::YXZ);
        let lift = (kmh / 40.).clamp(0.08, 1.);
        let shake = (t * (5. + kmh * 0.12) + cairn.translation.x).sin() * 0.25 * lift;
        let swing = (t * 0.07 + cairn.translation.z * 0.01).sin() * 0.4;
        let out = Quat::from_rotation_y(0.8 + swing + shake - turn) * Quat::from_rotation_z(-(1. - lift) * 1.2);
        rag.rotation = out;
        rag.translation = Vec3::new(-0.19, RAG, 0.05) + out * Vec3::new(0.31, 0., 0.);
    }
}

/// Whether the visitor is at a place, and if so whether on wheels. `lens`
/// is how far the lens is looking from the middle of it, when it is close
/// in; `eye` is how far the eye itself is; `wheels` how far the bot is,
/// when somebody is driving it.
fn there(page: &Page, lens: Option<f32>, eye: f32, wheels: Option<f32>) -> Option<bool> {
    let on_wheels = wheels.is_some_and(|d| d < page.reach);
    (on_wheels || lens.is_some_and(|d| d < page.reach) || eye < page.reach).then_some(on_wheels)
}

/// Whether the ground lets the eye see a point.
fn clear(feed: &Feed, eye: Vec3, to: Vec3) -> bool {
    (1..15).all(|i| {
        let p = eye.lerp(to, i as f32 / 15.);
        ground(feed, p.x, p.z) < p.y + 3.
    })
}

/// Watches where the lens and the bot are and tells the island what they
/// have found out.
#[allow(clippy::too_many_arguments)]
fn notice(
    time: Res<Time>,
    feed: Res<Feed>,
    mut view: ResMut<View>,
    places: Option<Res<Places>>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCam>>,
    figures: Query<(&crate::scene::Figure, &GlobalTransform, &Visibility)>,
    keys: Res<ButtonInput<KeyCode>>,
    mut due: Local<f32>,
) {
    let v = &mut *view;
    if !v.keyboard && keys.just_pressed(KeyCode::KeyK) {
        v.wiki.toggle();
    }
    let now = time.elapsed_secs_f64();
    while v.wiki.slips.front().is_some_and(|s| s.until < now) {
        v.wiki.slips.pop_front();
    }
    *due -= time.delta_secs();
    let Some(places) = places else { return };
    if *due > 0. || feed.screened.is_some() {
        return;
    }
    *due = 0.25;
    // What has reached the island need not be remembered here any longer.
    v.wiki.sent.retain(|title, sent| {
        !feed.view.wiki.leaf(title).is_some_and(|l| l.known >= sent.0 && l.driven >= sent.1 && l.tin.is_some() >= sent.2)
    });
    let (cam, lens) = *camera;
    let eye = lens.translation();
    let frame = cam.logical_viewport_size().unwrap_or(Vec2::new(1440., 900.));
    // A bot parked at its depot has not gone anywhere.
    let bot = (v.rover.active && v.rover.exists()).then(|| v.rover.place());
    let focus = v.focus;
    let close = !v.atlas && v.span < 900.;
    for place in &places.0 {
        let page = place.page;
        let had = known(&v.wiki, &feed, page.title);
        let looked = (close && !v.atlas).then(|| flat(focus, place.at));
        let eye_far = if v.atlas { f32::MAX } else { eye.distance(place.at) };
        if let Some(wheels) = there(page, looked, eye_far, bot.map(|b| flat(b, place.at))) {
            learn(v, &feed, page, Known::Been, Lead::Sight, wheels, now);
        } else if had < Some(Known::Seen) && !v.atlas {
            // The top of it, so a hill is not hidden by its own shoulder.
            let to = place.at + Vec3::Y * 10.;
            let seen = eye.distance(to) < page.sight
                && cam.world_to_viewport(lens, to).is_ok_and(|p| p.x > 0. && p.y > 0. && p.x < frame.x && p.y < frame.y)
                && clear(&feed, eye, to);
            if seen {
                learn(v, &feed, page, Known::Seen, Lead::Sight, false, now);
            }
        }
        // The tin wants the page to have reached the island first.
        if let Some(cairn) = place.cairn
            && feed.view.wiki.leaf(page.title).is_some_and(|l| l.known == Known::Been && l.tin.is_none())
            && v.wiki.sent.get(page.title).is_none_or(|s| !s.2)
            && (bot.is_some_and(|b| b.distance(cairn) < TIN_WHEELS)
                || eye.distance(cairn) < TIN_EYE
                || (!v.atlas && v.span < TIN_SPAN && flat(focus, cairn) < TIN_LENS))
            && feed.input.try_send(Cmd::WikiTin(page.title.into())).is_ok()
        {
            let driven = feed.view.wiki.leaf(page.title).is_some_and(|l| l.driven);
            v.wiki.sent.insert(page.title.into(), (Known::Been, driven, true));
            let names = feed.view.wiki.book(page.title).count();
            let line = match names {
                0 => "Found the tin. Nobody has signed it lately.".to_string(),
                1 => "Found the tin. One name in the notebook.".to_string(),
                n => format!("Found the tin. {n} names in the notebook."),
            };
            slip(v, page.title, line, now);
            if let Some(tins) = pages::page(pages::TINS) {
                learn(v, &feed, tins, Known::Been, Lead::Page(page.title.into()), false, now);
            }
        }
    }
    // Names said where the visitor is close enough to hear.
    let newest = feed.view.events.iter().map(|e| e.id).max();
    let from = v.wiki.heard.unwrap_or(newest.unwrap_or(0));
    for e in feed.view.events.iter().filter(|e| e.id > from && !e.said.is_empty()) {
        let with = v.follow && (v.selected == e.actor || Some(v.selected) == e.peer);
        let near = figures.iter().any(|(f, t, shown)| {
            f.0 == e.actor && *shown != Visibility::Hidden && eye.distance(t.translation()) < 90.
        });
        if !with && !near {
            continue;
        }
        for line in &e.said {
            for page in PAGES.iter().filter(|p| p.title != pages::TINS) {
                if line.text.contains(page.title) && known(&v.wiki, &feed, page.title).is_none() {
                    learn(v, &feed, page, Known::Heard, Lead::Said(line.who), false, now);
                }
            }
        }
    }
    v.wiki.heard = newest.or(v.wiki.heard);
}

fn slip(v: &mut View, title: &str, line: String, now: f64) {
    v.wiki.slips.push_back(Slip { title: title.into(), line, until: now + SLIP });
    while v.wiki.slips.len() > 3 {
        v.wiki.slips.pop_front();
    }
}

/// Tells the island, and the visitor, when something really is news.
fn learn(v: &mut View, feed: &Feed, page: &'static Page, level: Known, lead: Lead, driven: bool, now: f64) {
    let leaf = feed.view.wiki.leaf(page.title);
    let sent = v.wiki.sent.get(page.title).copied();
    let had = leaf.map(|l| l.known).max(sent.map(|s| s.0));
    let drove = leaf.is_some_and(|l| l.driven) || sent.is_some_and(|s| s.1);
    if had >= Some(level) && (drove || !driven) {
        return;
    }
    let said = if let Lead::Said(who) = &lead { feed.data.people.get(*who).map(|p| p.name.clone()) } else { None };
    if feed.input.try_send(Cmd::WikiLearn(page.title.into(), level, lead, driven)).is_err() {
        return;
    }
    let tin = leaf.is_some_and(|l| l.tin.is_some()) || sent.is_some_and(|s| s.2);
    v.wiki.sent.insert(page.title.into(), (had.max(Some(level)).unwrap_or(level), drove || driven, tin));
    if had >= Some(level) {
        // Only the wheels are new.
        slip(v, page.title, "The bot has stood here now.".into(), now);
        return;
    }
    match level {
        Known::Heard => {
            if let Some(name) = said {
                let first = name.split(' ').next().unwrap_or(&name);
                slip(v, page.title, format!("{first} said the name. No page yet."), now);
            }
        }
        Known::Seen => slip(v, page.title, "Made out from a distance. A stub is started.".into(), now),
        Known::Been => {
            let fresh: Vec<&str> = pages::links(page.body.iter().copied())
                .into_iter()
                .filter(|l| known(&v.wiki, feed, l).is_none())
                .collect();
            let line = match fresh.len() {
                _ if page.title == pages::TINS => "So that is what the cairns are for. A page is written.".to_string(),
                0 => "You are here. The page is written.".to_string(),
                1 => format!("You are here. The page is written, and names {}.", fresh[0]),
                n => format!("You are here. The page is written, and names {n} places you have not seen."),
            };
            slip(v, page.title, line, now);
            for l in fresh {
                if let Some(next) = pages::page(l) {
                    learn(v, feed, next, Known::Heard, Lead::Page(page.title.into()), false, now);
                }
            }
        }
    }
}

/// The window, and the slips of news.
fn desk(
    mut contexts: EguiContexts,
    feed: Res<Feed>,
    mut view: ResMut<View>,
    mut watch: ResMut<crate::observer::Watch>,
    places: Option<Res<Places>>,
    time: Res<Time>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let v = &mut *view;
    if feed.screened.is_some() {
        return Ok(());
    }
    // Nothing is put over a film that is being watched.
    let film = watch.cinema && watch.auto && v.quiet_ui;
    window::slips(ctx, v, time.elapsed_secs_f64(), film);
    if v.wiki.open
        && let Some(places) = places
    {
        window::show(ctx, v, &feed, &mut watch, &places);
    }
    Ok(())
}

/// The rail's button: a cairn, with a mark when a page has grown unread.
pub fn rail(ui: &mut egui::Ui, v: &mut View, feed: &Feed) {
    let unread = feed.view.wiki.unread();
    let hint = match unread {
        0 => "Places you have seen for yourself, written up. Red links are places to go and look. (K)".to_string(),
        1 => "One page has grown since you last read it. (K)".to_string(),
        n => format!("{n} pages have grown since you last read them. (K)"),
    };
    let tint = (unread > 0 && !v.wiki.open).then_some(crate::theme::LAMP);
    let r = crate::icons::rail_button(ui, Some(crate::icons::Icon::Cairn), None, "Wiki", &hint, v.wiki.open, true, tint);
    if r.clicked() {
        v.wiki.toggle();
        v.quiet_ui = false;
    }
    v.wiki.rail = Some(r.rect);
}

pub struct WikiPlugin;

impl Plugin for WikiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, build.after(crate::terrain::build))
            .add_systems(Update, (notice, flutter))
            .add_systems(EguiPrimaryContextPass, desk.after(crate::panel::panel));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn being_there_wants_the_lens_close_or_the_wheels_on_the_ground() {
        let p = pages::page("Old Airstrip").unwrap();
        assert_eq!(there(p, None, 9_000., None), None, "not from the whole-island view");
        assert_eq!(there(p, Some(p.reach + 50.), 2_000., None), None, "nor by looking next door");
        assert_eq!(there(p, Some(120.), 900., None), Some(false), "the lens close in on it is a visit");
        assert_eq!(there(p, None, 60., None), Some(false), "so is flying low over it");
        assert_eq!(there(p, None, 9_000., Some(30.)), Some(true), "and the bot driven onto it, wherever the lens is");
        assert_eq!(there(p, Some(100.), 500., Some(4_000.)), Some(false), "a visit by lens is not one on wheels");
    }

    #[test]
    fn a_page_knows_which_rooms_it_is_about() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        let reach = rooms(d, "Kettle Reach");
        assert!(reach.len() > 20);
        assert!(reach.iter().all(|&j| !d.rooms[j].key.starts_with("outpost-")), "a far place has its own page");
        let springs = rooms(d, "Hot Springs");
        assert_eq!(springs.len(), 1, "{:?}", springs.iter().map(|&j| &d.rooms[j].key).collect::<Vec<_>>());
        assert!(!rooms(d, "Needle Peak").is_empty());
        assert!(!rooms(d, "South Shoals").is_empty());
    }
}
