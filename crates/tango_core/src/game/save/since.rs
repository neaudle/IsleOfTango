// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An island put down before the game changed. What has become of it goes on to the
//! island as it is now, a piece at a time: where things are, what has been mended, what
//! is on the rover and on the map, what everybody knows. Whatever anybody was in the
//! middle of is let go, and they are where the hour has them.
//!
//! Only what lasts is read, and each piece by itself: one this build cannot make out
//! is lost, and nothing else with it. Things go by tag and kind, people by name and houses by plot name or
//! doorstep. A number out of the save means nothing until it has been
//! through [`Moves`].
use super::*;
use crate::cargo::ADRIFT;
use crate::marks::{Imprint, Marks};
use crate::people::news::Known;
use crate::rover::build::Build;
use crate::rover::parts::{self, Slot};
use crate::sitting::{Kind, Mind};
use glam::{Quat, Vec3};
use ron::value::RawValue;
use serde::de::DeserializeOwned;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

/// Where everybody and everything in the save has got to in the lists of this
/// island. What there is no longer any of is nowhere.
pub(crate) struct Moves {
    people: Vec<Option<usize>>,
    items: Vec<Option<usize>>,
    houses: BTreeMap<usize, usize>,
}

fn index<'a>(current: impl Iterator<Item = &'a str>) -> HashMap<&'a str, usize> {
    let mut index = HashMap::new();
    for (i, key) in current.enumerate() {
        index.entry(key).or_insert(i);
    }
    index
}

impl Moves {
    pub(crate) fn person(&self, was: usize) -> Option<usize> {
        self.people.get(was).copied().flatten()
    }
    pub(crate) fn item(&self, was: usize) -> Option<usize> {
        self.items.get(was).copied().flatten()
    }
    pub(crate) fn house(&self, was: usize) -> Option<usize> {
        self.houses.get(&was).copied()
    }
}

/// Every one of these that can still be made out, for a list where each stands by itself:
/// one thing nobody can do any more should not cost somebody the rest of their memories.
pub(crate) fn legible<'de, D: serde::Deserializer<'de>, T: DeserializeOwned>(input: D) -> Result<Vec<T>, D::Error> {
    Vec::<&RawValue>::deserialize(input).map(readable)
}

/// Discard an obsolete current deed without losing the rest of a person's news.
pub(crate) fn legible_one<'de, D: serde::Deserializer<'de>, T: DeserializeOwned>(input: D) -> Result<Option<T>, D::Error> {
    <&RawValue>::deserialize(input).map(|raw| raw.into_rust().ok().flatten())
}

/// Something that only lasts a moment: if it cannot be made out it is as it is on a new island.
pub(crate) fn legible_or_new<'de, D: serde::Deserializer<'de>, T: DeserializeOwned + Default>(input: D) -> Result<T, D::Error> {
    <&RawValue>::deserialize(input).map(|raw| raw.into_rust().unwrap_or_default())
}

pub(crate) fn legible_each<'de, D: serde::Deserializer<'de>, T: DeserializeOwned>(input: D) -> Result<BTreeMap<usize, Vec<T>>, D::Error> {
    let all = BTreeMap::<usize, Vec<&RawValue>>::deserialize(input)?;
    Ok(all.into_iter().map(|(k, list)| (k, readable(list))).collect())
}

fn readable<T: DeserializeOwned>(all: Vec<&RawValue>) -> Vec<T> {
    all.into_iter().filter_map(|one| one.into_rust().ok()).collect()
}

/// Part of the save as it is written there. Not every island has every one.
#[derive(Default)]
struct Piece<'a>(Option<&'a RawValue>);

impl<'de: 'a, 'a> Deserialize<'de> for Piece<'a> {
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        <&RawValue>::deserialize(input).map(|raw| Self(Some(raw)))
    }
}

impl<'a> Piece<'a> {
    fn read<T: Deserialize<'a>>(&self) -> Option<T> {
        self.0?.into_rust().ok()
    }
}

/// The fields read when recovering an island saved by another build.
#[derive(Default, Deserialize)]
#[serde(default, bound(deserialize = "'de: 'a"))]
struct Saved<'a> {
    world: Piece<'a>,
    clock: Piece<'a>,
    wallet: Piece<'a>,
    weather: Piece<'a>,
    atlas: Piece<'a>,
    arm: Piece<'a>,
    canopy: Piece<'a>,
    rover: Piece<'a>,
    trailer: Piece<'a>,
    items: Vec<Piece<'a>>,
    people: Vec<Piece<'a>>,
    siding: Piece<'a>,
    berries: Piece<'a>,
    sitting: Piece<'a>,
    /// The bath kept its own account of who had been, before `sitting`.
    simmer: Piece<'a>,
    swing: Piece<'a>,
    flock: Piece<'a>,
    boats: Piece<'a>,
    makings: Piece<'a>,
    leaps: Piece<'a>,
    builds: Piece<'a>,
    /// For the first four builds, before each kept its own.
    build_sockets: Piece<'a>,
    build_rides: Piece<'a>,
    umbrellas: Piece<'a>,
    kickabouts: Piece<'a>,
    pasts: Piece<'a>,
    outings: Piece<'a>,
    paint: Piece<'a>,
    wrack: Piece<'a>,
    supper: Piece<'a>,
    asking: Piece<'a>,
    talk: Piece<'a>,
}

#[derive(Default, Deserialize)]
struct Suspension {
    #[serde(default)]
    ride: crate::rover::Ride,
}

/// Where a machine is stood.
#[derive(Deserialize)]
struct Stood {
    #[serde(default)]
    spec: Suspension,
    #[serde(default)]
    socket: crate::arm::Socket,
    pos: Vec3,
    rot: Quat,
    #[serde(default)]
    odometer: f32,
    #[serde(default)]
    head_override: Option<bool>,
}

#[derive(Deserialize)]
struct Pulled {
    body: Stood,
    hitched: bool,
    bar: f32,
}

#[derive(Deserialize)]
struct Name<'a> {
    #[serde(borrow)]
    name: Cow<'a, str>,
}

#[derive(Deserialize)]
struct Thing<'a> {
    #[serde(borrow)]
    tag: Cow<'a, str>,
    kind: ItemKind,
    half: Vec3,
    mass: f32,
    pos: Vec3,
    rot: Quat,
    #[serde(default)]
    carried: bool,
    #[serde(default, deserialize_with = "somewhere")]
    fitted: On,
    #[serde(default)]
    favour: f32,
    #[serde(default)]
    acquired: bool,
}

/// Whether a part was on the rover, and where.
#[derive(Clone, Copy, Default)]
enum On {
    #[default]
    Off,
    /// It only says that it was, from when there was one place for each.
    Its,
    There(Slot),
}

fn somewhere<'de, D: serde::Deserializer<'de>>(input: D) -> Result<On, D::Error> {
    let raw = <&RawValue>::deserialize(input)?;
    Ok(match (raw.into_rust::<Option<Slot>>(), raw.into_rust::<bool>()) {
        (Ok(Some(slot)), _) => On::There(slot),
        (_, Ok(true)) => On::Its,
        _ => On::Off,
    })
}

/// Floats and pulsejets when a pair of them was one thing, and wheels when four were.
#[derive(Deserialize)]
struct Set {
    kind: Together,
    pos: Vec3,
    rot: Quat,
    /// Written as whether it was, and later as where.
    #[serde(default, deserialize_with = "at_all")]
    fitted: bool,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
enum Together {
    Floats,
    PulseJets,
    RoadTyres,
    BushTyres,
}

fn at_all<'de, D: serde::Deserializer<'de>>(input: D) -> Result<bool, D::Error> {
    <&RawValue>::deserialize(input).map(|raw| !matches!(raw.get_ron().trim(), "false" | "None"))
}

impl Set {
    /// What there is now for it. It lies side by side where the one did.
    fn parted(&self) -> Vec<Thing<'static>> {
        let hubs = [0, 1, 2, 3].map(Slot::Wheel);
        let (kind, tags, slots): (_, &[&str], &[Slot]) = match self.kind {
            Together::Floats => (ItemKind::Float, &["float-a", "float-b"], &parts::BOLTS[..2]),
            Together::PulseJets => (ItemKind::PulseJet, &["jet-a", "jet-b"], &parts::BOLTS[..2]),
            Together::RoadTyres => (ItemKind::RoadWheel, &["road-wheel-a", "road-wheel-b", "road-wheel-c", "road-wheel-d"], &hubs),
            Together::BushTyres => (ItemKind::BushWheel, &["bush-wheel-a", "bush-wheel-b", "bush-wheel-c", "bush-wheel-d"], &hubs),
        };
        let (half, mass) = kind.build();
        let middle = (tags.len() - 1) as f32 * 0.5;
        tags.iter().zip(slots).enumerate().map(|(k, (&tag, &slot))| Thing {
            tag: tag.into(),
            kind,
            half,
            mass,
            pos: self.pos + self.rot * Vec3::X * (k as f32 - middle) * 2.0 * (half.x + 0.01),
            rot: self.rot,
            carried: false,
            fitted: if self.fitted { On::There(slot) } else { On::Off },
            favour: 0.0,
            acquired: false,
        }).collect()
    }

    fn of_wheels(&self) -> bool {
        matches!(self.kind, Together::RoadTyres | Together::BushTyres)
    }
}

#[derive(Deserialize)]
struct Knowing {
    news: Known,
}

/// Something that would be under the ground now goes on top of it.
fn above(world: &World, p: Vec3, by: f32) -> Vec3 {
    p.with_y(p.y.max(world.height(p.x, p.z) + by))
}

/// The same machine on the same spot, and how far that has risen.
fn stood(world: &World, was: &Stood, spec: RoverSpec) -> Option<(Rover, f32)> {
    if !was.pos.is_finite() || !was.rot.is_finite() {
        return None;
    }
    let ahead = was.rot * Vec3::NEG_Z;
    let mut spec = spec;
    spec.ride = was.spec.ride;
    let mut now = Rover::parked(spec, world, was.pos.xz(), people::heading_to(ahead.xz()));
    // Less than this over the ground, it is in it.
    if was.pos.y > world.height(was.pos.x, was.pos.z) + 0.08 {
        (now.pos, now.rot) = (was.pos, was.rot);
    }
    now.socket = was.socket;
    (now.odometer, now.head_override) = (was.odometer, was.head_override);
    let risen = now.pos.y - was.pos.y;
    Some((now, risen))
}

pub(super) fn carry_over(body: &str, terrain: impl FnOnce(u32) -> Arc<World>) -> Result<Game, String> {
    // Written as `Out`, which puts brackets of its own round it.
    #[derive(Deserialize)]
    struct Whole<'a>(#[serde(borrow)] Saved<'a>);
    let (addresses, Whole(saved)) = ron::from_str::<(Addresses, Whole)>(body).map_err(|e| e.to_string())?;
    // Without the seed there is no saying which island it was.
    let (seed, _, _, marks) = saved.world.read::<(u32, f32, f32, Piece)>().ok_or("no island in this save")?;
    let mut game = Game::in_world(terrain(seed), island::START, island::START_HEADING);
    // Keep every old index, even for illegible records. Resolve cargo once,
    // before a repair, a sighting or the arm can claim a replacement by tag.
    let sets: Vec<Set> = saved.items.iter().filter_map(|p| p.read()).filter(|p: &Set| p.pos.is_finite() && p.rot.is_finite()).collect();
    let things: Vec<_> = saved.items.into_iter().map(|p| p.read::<Thing>()).collect();
    let moves = {
        let names = index(game.people.iter().map(|p| p.name));
        let mut tags = index(game.items.iter().map(|i| i.tag.as_ref()));
        let mut extra = Vec::new();
        let people = saved.people.iter().map(|p| names.get(p.read::<Name>()?.name.as_ref()).copied()).collect();
        let items = things.iter().map(|thing| {
            let thing = thing.as_ref()?;
            if !thing.pos.is_finite() || !thing.rot.is_finite() {
                return None;
            }
            if thing.tag.is_empty() {
                // Each runtime spare has its own identity, even two alike.
                let i = game.items.len() + extra.len();
                extra.push(Item::at(thing.kind, thing.pos, thing.rot));
                return Some(i);
            }
            let &i = tags.get(thing.tag.as_ref())?;
            if thing.kind != game.items[i].kind {
                return None;
            }
            tags.remove(thing.tag.as_ref())
        }).collect();
        game.items.extend(extra);
        Moves { people, items, houses: addresses.now(&game.world) }
    };

    if let Some(mut print) = marks.read::<Imprint>() {
        print.follow(&moves);
        if let Some(marks) = Marks::restore(print) {
            Arc::make_mut(&mut game.world).marks = Arc::new(marks);
        }
    }
    if let Some(clock) = saved.clock.read::<f64>().filter(|c| c.is_finite()) {
        game.clock = clock;
    }
    game.weather = saved.weather.read().unwrap_or(game.weather);
    game.wallet = saved.wallet.read().unwrap_or_default();
    game.atlas = saved.atlas.read().unwrap_or_default();

    // The boards on the houses first, to know which are in a wall.
    if let Some(mut siding) = saved.siding.read::<crate::siding::Siding>() {
        siding.follow(&moves);
        siding.bind(&game.world);
        game.siding = siding;
    }
    if let Some(boats) = saved.boats.read() {
        let world = game.world.clone();
        game.boats.follow(boats, &world, &moves);
    }
    if let Some(makings) = saved.makings.read() {
        game.makings.follow(makings, &moves);
    }
    // Then what is lying about, and what is on the machines goes up with them.
    let rover = saved.rover.read::<Stood>().and_then(|s| Some((s.pos, stood(&game.world, &s, game.rover.spec.clone())?)));
    let trailer = saved.trailer.read::<Option<Pulled>>().flatten()
        .and_then(|t| Some((t.body.pos, stood(&game.world, &t.body, crate::trailer::spec())?, t.hitched, t.bar)));
    let risen = |at: Vec3| {
        let on = |from: Vec3, by: f32| (from.distance(at) < 1.0).then_some(by);
        let first = rover.as_ref().and_then(|(from, (_, by))| on(*from, *by));
        first.or_else(|| trailer.as_ref().and_then(|(from, (_, by), ..)| on(*from, *by))).unwrap_or(0.0)
    };
    // From before a wheel was a thing of its own, or a bed. A frame had a pair of wheels in it then.
    // Prior to separate decks the ladder frame owned its floor. The tagged
    // deck exists even when stored or detached in every newer island.
    let combined = !things.iter().flatten().any(|t| t.tag == "rear-deck");
    let whole = sets.iter().any(Set::of_wheels);
    let frame = things.iter().flatten().find(|t| whole && t.kind == ItemKind::LadderFrame).map(|t| (t.pos, t.rot, !matches!(t.fitted, On::Off)));
    // A factory part is a fallback only until we find that particular part
    // in the save, even loose, in the claw or as one of a set.
    let mut factory: Vec<_> = parts::fitted(&game.items).map(|(i, slot, _)| (i, slot)).collect();
    let umbrellas = saved.umbrellas.read::<people::brolly::SavedUmbrellas>().unwrap_or_default();
    let pose = saved.arm.read::<crate::arm::Grip>();
    let held = pose.as_ref().and_then(|p| p.held);
    let mut load = None;
    for (was, thing) in things.into_iter().enumerate() {
        let (Some(i), Some(thing)) = (moves.item(was), thing) else { continue };
        if thing.kind == ItemKind::Umbrella && game.items[i].tag != crate::canopy::TAG
            && !game.umbrellas.restore(&umbrellas, &moves, &game.people, i, &game.items[i].tag)
        {
            continue;
        }
        let mut lift = risen(thing.pos);
        if let Some(h) = held.filter(|h| h.item == was && !thing.carried)
            && let Some((_, (_, by))) = &rover
        {
            // An extended load can be nearer the trailer than the rover.
            lift = *by;
            load = Some(crate::arm::Held { item: i, ..h });
        }
        factory.retain(|&(k, _)| k != i);
        game.put_back(i, &thing, lift);
    }
    if combined && let Some(i) = island::tagged(&game.items, "ladder-frame")
        && let Some(j) = island::tagged(&game.items, "rear-deck")
    {
        let frame = &mut game.items[i];
        (frame.half, frame.mass) = ItemKind::LadderFrame.build();
        let mut deck = Item::at(ItemKind::RearDeck, frame.pos, frame.rot);
        deck.tag = "rear-deck".into();
        deck.acquired = frame.acquired;
        if frame.fitted == Some(Slot::Frame) {
            deck.fitted = Some(Slot::RearBed);
            deck.carried = true;
        } else if frame.carried {
            deck.stand(ADRIFT, Quat::IDENTITY);
            deck.carried = true;
        } else {
            frame.pos -= frame.rot * Vec3::Y * 0.049;
            deck.pos += frame.rot * Vec3::Y * 0.097;
        }
        game.items[j] = deck;
    }
    let mut parted: Vec<_> = sets.iter().flat_map(Set::parted).collect();
    if let Some((at, lie, on)) = frame {
        let (half, mass) = ItemKind::RoadWheel.build();
        parted.extend([("frame-wheel-a", -1.0, 4), ("frame-wheel-b", 1.0, 5)].map(|(tag, side, hub)| Thing {
            tag: tag.into(),
            kind: ItemKind::RoadWheel,
            half,
            mass,
            pos: at + lie * Vec3::X * side * 0.4,
            rot: lie,
            carried: false,
            fitted: if on { On::There(Slot::Wheel(hub)) } else { On::Off },
            favour: 0.0,
            acquired: false,
        }));
    }
    for thing in &parted {
        if let Some(i) = island::tagged(&game.items, &thing.tag) {
            factory.retain(|&(k, _)| k != i);
            game.put_back(i, thing, risen(thing.pos));
        }
    }
    game.umbrellas.place_at_doors(&game.world, &mut game.items);
    if let Some(matches) = saved.kickabouts.read() {
        game.kickabouts.restore(matches, &game.items, &mut game.people);
    }
    // If an upgrade occupies the slot of a missing factory part, leave
    // the new spare at the depot. Every other factory part is already on.
    for (i, slot) in factory {
        if parts::fitted(&game.items).any(|(k, on, _)| k != i && on == slot) {
            let at = island::START + Vec2::new(1.5, 1.5);
            let mut it = Item::on_ground(game.items[i].kind, &game.world, at.x, at.y, 0.0);
            it.tag = game.items[i].tag.clone();
            game.items[i] = it;
        }
    }

    if let Some((_, (now, _))) = rover {
        game.rover = now;
    }
    game.rover.rebuild(parts::made_of(&game.items, game.rover.spec.ride));
    game.arm = pose.zip(load)
        .and_then(|(pose, h)| Arm::loaded(&game.rover, pose, h, &game.items[h.item]))
        .unwrap_or_else(|| Arm::stock(&game.rover));
    if let Some(canopy) = saved.canopy.read::<crate::canopy::Canopy>() {
        game.canopy = canopy.follow(&moves, game.has_umbrella());
    }
    if let (Some((_, (body, _), hitched, bar)), Some(trailer)) = (trailer, &mut game.trailer) {
        (trailer.body, trailer.hitched, trailer.bar) = (body, hitched, bar);
    }

    if let Some(berries) = saved.berries.read() {
        game.berries.follow(berries, &moves);
    }
    if let Some(sitting) = saved.sitting.read() {
        game.sitting.follow(sitting, &moves);
    } else {
        // So did every table.
        #[derive(Deserialize)]
        struct Tables {
            all: Vec<Mind>,
        }
        if let Some(bath) = saved.simmer.read() {
            game.sitting.recall(Kind::Bath, bath, &moves);
        }
        for (n, table) in saved.makings.read::<Tables>().into_iter().flat_map(|t| t.all).enumerate() {
            game.sitting.recall(Kind::Table(n), table, &moves);
        }
    }
    if let (Some(Some(was)), Some(flock)) = (saved.flock.read::<Option<crate::flock::Flock>>(), &mut game.flock) {
        flock.follow(was);
    }
    if let Some(swing) = saved.swing.read() {
        game.swing.follow(swing, &moves);
    }
    game.builds = saved.builds.read::<Vec<&RawValue>>().map(|all| {
        all.into_iter().filter_map(|raw| raw.into_rust::<SavedBuild>().ok()?.restore()).collect()
    }).unwrap_or_else(|| four_builds(&saved.builds, &saved.build_sockets, &saved.build_rides));
    if combined {
        for build in &mut game.builds {
            if build.at(Slot::Frame).is_some() && build.at(Slot::RearBed).is_none() {
                build.put(Slot::RearBed, ItemKind::RearDeck);
            }
        }
    }
    if let Some(leaps) = saved.leaps.read::<crate::leaps::Leaps>() {
        game.leaps.stakes = leaps.stakes;
    }
    if let Some(mut pasts) = saved.pasts.read::<crate::pasts::Pasts>() {
        pasts.follow(&moves, game.people.len());
        game.pasts = pasts;
    }
    if let Some(outings) = saved.outings.read() {
        game.outings.follow(outings, &moves);
    }
    if let Some(paint) = saved.paint.read() {
        game.paint.follow(paint, &moves);
    }
    if let Some(wrack) = saved.wrack.read() {
        game.wrack.follow(wrack);
    }
    if let Some(supper) = saved.supper.read() {
        game.supper.follow(supper, &moves);
    }
    if let Some(memories) = saved.asking.read() {
        game.asking.follow(memories, &moves, game.clock);
    }
    if let Some(talk) = saved.talk.read() {
        game.talk.follow(talk);
    }
    for (was, piece) in saved.people.iter().enumerate() {
        if let (Some(i), Some(mut mind)) = (moves.person(was), piece.read::<Knowing>()) {
            mind.news.follow(&moves);
            game.people[i].news = mind.news;
        }
    }

    game.pin_makings();
    game.see_what_is_laid();
    game.look_up();
    game.gather();
    game.atlas.look(&game.world, &game.rover);
    Ok(game)
}

/// Read retired fittings separately so the remaining build still works.
#[derive(Deserialize)]
struct SavedBuild<'a> {
    #[serde(borrow)]
    parts: Vec<(&'a RawValue, &'a RawValue)>,
    #[serde(default)]
    socket: crate::arm::Socket,
    #[serde(default)]
    ride: crate::rover::Ride,
}

impl SavedBuild<'_> {
    fn restore(self) -> Option<Build> {
        let mut parts = Vec::new();
        for (slot, kind) in self.parts {
            if matches!(kind.get_ron().trim(), "GullWing" | "SpringLeg") { continue; }
            parts.push((slot.into_rust().ok()?, kind.into_rust().ok()?));
        }
        Some(Build { parts, socket: self.socket, ride: self.ride })
    }
}

/// There used to be room for four, with the settings of each kept in lists of their own.
fn four_builds(parts: &Piece, sockets: &Piece, rides: &Piece) -> Vec<Build> {
    let sockets: [crate::arm::Socket; 4] = sockets.read().unwrap_or_default();
    let rides: [crate::rover::Ride; 4] = rides.read().unwrap_or_default();
    let parts: [Option<Vec<(&RawValue, &RawValue)>>; 4] = parts.read().unwrap_or_default();
    parts.into_iter().zip(sockets).zip(rides).filter_map(|((parts, socket), ride)| {
        SavedBuild { parts: parts?, socket, ride }.restore()
    }).collect()
}

impl Game {
    /// One thing where it was left. `risen` is how far whatever it was on has come up.
    fn put_back(&mut self, i: usize, was: &Thing<'_>, risen: f32) {
        let fresh = &self.items[i];
        match was.kind {
            // Older islands used cargo for the swing seat and the flume floor.
            // Leave those boards in stock instead of dropping them inside the fixtures.
            ItemKind::Plank if was.carried => {
                let seat = self.swing.hung.is_some_and(|h| (was.pos.x - h.pivot.x).abs() < 0.01 && (was.pos.distance(h.pivot) - h.long).abs() < 0.01);
                let floor = crate::island::simmer::Flume::of(&self.world).is_some_and(|f| (0..f.boards()).any(|k| was.pos.distance(f.at(f.board(k), 0.0, -was.half.y)) < 0.01));
                if seat || floor {
                    return;
                }
            }
            // One in somebody's arms went home with them.
            ItemKind::Basket if was.carried => return,
            ItemKind::Fish if was.carried => return,
            _ => {}
        }
        let mut it = Item::at(was.kind, was.pos, was.rot);
        it.acquired = was.acquired;
        (it.tag, it.half, it.mass, it.favour) = (fresh.tag.clone(), was.half, was.mass, was.favour);
        let up = self.siding.has(i) || self.boats.has(i) || self.makings.has(i) || self.hooks_up(was.kind, was.pos) || self.works.iter().any(|w| w.wants == was.kind && w.takes(was.pos));
        let on = match was.fitted {
            On::Off => None,
            On::Its => was.kind.slots().first().copied(),
            On::There(slot) => Some(slot).filter(|slot| was.kind.slots().contains(slot)),
        };
        if on.is_some() {
            (it.fitted, it.carried) = (on, true);
        } else if was.carried && (was.pos == ADRIFT || up) {
            it.carried = true;
        } else {
            // Out of the hands of whoever had it.
            it.pos = above(&self.world, was.pos + Vec3::Y * risen, was.half.min_element());
        }
        self.items[i] = it;
    }
}
