// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An island put down before the game changed. What has become of it goes on to the
//! island as it is now, a piece at a time: where things are, what has been mended, what
//! is on the rover and on the map, what everybody knows. Whatever anybody was in the
//! middle of is let go, and they are where the hour has them.
//!
//! Only what lasts is read, and each piece by itself: one this build cannot make out
//! is lost, and nothing else with it. Things go by tag, people by name and houses by
//! where the door is. A number out of the save means nothing until it has been
//! through [`Moves`].
use super::*;
use crate::cargo::ADRIFT;
use crate::marks::{Imprint, Marks};
use crate::people::news::Known;
use crate::rover::parts;
use glam::{Quat, Vec3};
use ron::value::RawValue;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;

/// Where everybody and everything in the save has got to in the lists of this
/// island. What there is no longer any of is nowhere.
pub(crate) struct Moves {
    people: Vec<Option<usize>>,
    items: Vec<Option<usize>>,
    houses: BTreeMap<usize, usize>,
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
    Legible::deserialize(input).map(|all| all.0)
}

pub(crate) fn legible_each<'de, D: serde::Deserializer<'de>, T: DeserializeOwned>(input: D) -> Result<BTreeMap<usize, Vec<T>>, D::Error> {
    let all = BTreeMap::<usize, Legible<T>>::deserialize(input)?;
    Ok(all.into_iter().map(|(k, list)| (k, list.0)).collect())
}

struct Legible<T>(Vec<T>);

impl<'de, T: DeserializeOwned> Deserialize<'de> for Legible<T> {
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        let all = Vec::<Box<RawValue>>::deserialize(input)?;
        Ok(Self(all.iter().filter_map(|one| one.into_rust().ok()).collect()))
    }
}

/// Part of the save as it is written there. Not every island has every one.
#[derive(Default)]
struct Piece(Option<Box<RawValue>>);

impl<'de> Deserialize<'de> for Piece {
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        Box::<RawValue>::deserialize(input).map(|raw| Self(Some(raw)))
    }
}

impl Piece {
    fn read<T: DeserializeOwned>(&self) -> Option<T> {
        self.0.as_ref()?.into_rust().ok()
    }
}

/// What to look for. A field that is taken out of the game can stay out of here, and
/// a new one needs a line only if it should outlast a change to the game.
#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct Saved {
    world: Piece,
    clock: Piece,
    weather: Piece,
    atlas: Piece,
    rover: Piece,
    trailer: Piece,
    items: Vec<Piece>,
    people: Vec<Piece>,
    siding: Piece,
    supper: Piece,
    berries: Piece,
    simmer: Piece,
    boats: Piece,
    leaps: Piece,
    pasts: Piece,
}

/// Where a machine is stood.
#[derive(Deserialize)]
struct Stood {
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
struct Tag {
    tag: String,
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
struct Thing {
    kind: ItemKind,
    half: Vec3,
    mass: f32,
    pos: Vec3,
    rot: Quat,
    #[serde(default)]
    carried: bool,
    #[serde(default)]
    fitted: bool,
    #[serde(default)]
    favour: f32,
}

#[derive(Deserialize)]
struct Mind {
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
    let mut now = Rover::parked(spec, world, was.pos.xz(), people::heading_to(ahead.xz()));
    // Less than this over the ground, it is in it.
    if was.pos.y > world.height(was.pos.x, was.pos.z) + 0.08 {
        (now.pos, now.rot) = (was.pos, was.rot);
    }
    (now.odometer, now.head_override) = (was.odometer, was.head_override);
    let risen = now.pos.y - was.pos.y;
    Some((now, risen))
}

pub(super) fn carry_over(body: &str) -> Result<Game, String> {
    // Written as `Out`, which puts brackets of its own round it.
    #[derive(Deserialize)]
    struct Whole(Saved);
    let (addresses, Whole(saved)) = ron::from_str::<(Addresses, Whole)>(body).map_err(|e| e.to_string())?;
    // Without the seed there is no saying which island it was.
    let (seed, _, _, marks) = saved.world.read::<(u32, f32, f32, Piece)>().ok_or("no island in this save")?;
    let mut world = World::new(seed);
    if let Some(marks) = marks.read::<Imprint>().and_then(Marks::restore) {
        world.marks = Arc::new(marks);
    }
    let marks = world.marks.clone();
    let mut game = Game::in_world(Arc::new(world), island::START, island::START_HEADING);
    Arc::make_mut(&mut game.world).marks = marks;

    let names = saved.people.iter().map(|p| p.read::<Name>().and_then(|n| game.people.iter().position(|q| q.name == n.name)));
    let tags = saved.items.iter().map(|i| i.read::<Tag>().and_then(|t| island::tagged(&game.items, &t.tag)));
    let moves = Moves { people: names.collect(), items: tags.collect(), houses: addresses.now(&game.world) };

    if let Some(clock) = saved.clock.read::<f64>().filter(|c| c.is_finite()) {
        game.clock = clock;
    }
    game.weather = saved.weather.read().unwrap_or(game.weather);
    game.atlas = saved.atlas.read().unwrap_or_default();

    // The boards on the houses first, to know which are in a wall.
    if let Some(mut siding) = saved.siding.read::<crate::siding::Siding>() {
        siding.follow(&moves);
        siding.bind(&game.world, &game.people);
        game.siding = siding;
    }
    if let Some(boats) = saved.boats.read() {
        let world = game.world.clone();
        game.boats.follow(boats, &world, &moves);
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
    let own: Vec<usize> = parts::fitted(&game.items).map(|(i, _)| i).collect();
    for (was, piece) in saved.items.iter().enumerate() {
        let (Some(i), Some(thing)) = (moves.item(was), piece.read::<Thing>()) else { continue };
        if thing.kind == game.items[i].kind && thing.pos.is_finite() && thing.rot.is_finite() {
            game.put_back(i, &thing, risen(thing.pos));
        }
    }
    game.one_in_each_slot(&own, &moves);

    if let Some((_, (now, _))) = rover {
        game.rover = now;
    }
    game.rover.spec = RoverSpec::with(parts::fitted(&game.items).map(|(_, kind)| kind));
    game.arm = Arm::stock(&game.rover);
    if let (Some((_, (body, _), hitched, bar)), Some(trailer)) = (trailer, &mut game.trailer) {
        (trailer.body, trailer.hitched, trailer.bar) = (body, hitched, bar);
    }

    if let Some(supper) = saved.supper.read() {
        game.supper.follow(supper, &moves);
    }
    if let Some(berries) = saved.berries.read() {
        game.berries.follow(berries, &moves);
    }
    if let Some(simmer) = saved.simmer.read() {
        game.simmer.follow(simmer, &moves);
    }
    if let Some(leaps) = saved.leaps.read::<crate::leaps::Leaps>() {
        game.leaps.stakes = leaps.stakes;
    }
    if let Some(mut pasts) = saved.pasts.read::<crate::pasts::Pasts>() {
        pasts.follow(&moves, game.people.len());
        game.pasts = pasts;
    }
    for (was, piece) in saved.people.iter().enumerate() {
        if let (Some(i), Some(mut mind)) = (moves.person(was), piece.read::<Mind>()) {
            mind.news.follow(&moves);
            game.people[i].news = mind.news;
        }
    }

    game.see_what_is_laid();
    game.look_up();
    game.gather();
    game.atlas.look(&game.world, &game.rover);
    Ok(game)
}

impl Game {
    /// One thing where it was left. `risen` is how far whatever it was on has come up.
    fn put_back(&mut self, i: usize, was: &Thing, risen: f32) {
        let own = self.items[i].tag == crate::canopy::TAG;
        let fresh = &self.items[i];
        match was.kind {
            // The houses' umbrellas are back by their doors.
            ItemKind::Umbrella if !own => return,
            // One in somebody's arms went home with them.
            ItemKind::Basket if was.carried => return,
            ItemKind::Fish if was.carried => return,
            _ => {}
        }
        let mut it = Item::at(was.kind, was.pos, was.rot);
        (it.tag, it.half, it.mass, it.favour) = (fresh.tag.clone(), was.half, was.mass, was.favour);
        let up = self.siding.has(i) || self.boats.has(i) || self.works.iter().any(|w| w.wants == was.kind && w.places.iter().any(|p| p.at.distance(was.pos) < 0.01));
        if was.fitted {
            (it.fitted, it.carried) = (true, true);
        } else if was.carried && (was.pos == ADRIFT || up) {
            it.carried = true;
        } else {
            // Out of the hands of whoever had it.
            it.pos = above(&self.world, was.pos + Vec3::Y * risen, was.half.min_element());
        }
        self.items[i] = it;
        if was.kind == ItemKind::Fish {
            self.supper.ashore(i, None, self.clock);
        }
    }

    /// One part in each place on the rover. `own` is what it comes with now, which may not be
    /// what it came with then.
    fn one_in_each_slot(&mut self, own: &[usize], moves: &Moves) {
        for &i in own {
            let slot = self.items[i].kind.slot();
            let other = parts::fitted(&self.items).any(|(k, kind)| k != i && kind.slot() == slot);
            if !other {
                // What was there is no longer to be had.
                (self.items[i].fitted, self.items[i].carried) = (true, true);
            } else if !moves.items.contains(&Some(i)) {
                // In the way of what was on it already.
                let at = island::START + Vec2::new(1.5, 1.5);
                let mut it = Item::on_ground(self.items[i].kind, &self.world, at.x, at.y, 0.0);
                it.tag = self.items[i].tag.clone();
                self.items[i] = it;
            }
        }
    }
}
