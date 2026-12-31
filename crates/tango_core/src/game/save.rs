// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Island snapshots. Terrain is generated once from the seed. Only
//! mutable terrain and simulation state travel with the player.
use super::*;
use crate::people::{brolly::Umbrellas, kickabout::Kickabouts};
use serde::{Deserialize, Serialize};

pub(super) mod terrain {
    use super::*;
    use crate::marks::{Imprint, Marks};

    pub fn deserialize<'de, D: serde::Deserializer<'de>, W: From<Arc<World>>>(input: D) -> Result<W, D::Error> {
        let (seed, tide, risen, marks) = <(u32, f32, f32, Imprint)>::deserialize(input)?;
        let mut world = World::new(seed);
        world.set_tide(tide);
        world.set_risen(risen);
        world.marks = Arc::new(Marks::restore(marks).ok_or_else(|| serde::de::Error::custom("invalid tracks"))?);
        Ok(Arc::new(world).into())
    }
}

// Keep deserialization private until references have been rebound.
#[derive(Serialize)]
struct Out<'a>(#[serde(serialize_with = "Game::serialize")] &'a Game<Terrain>);

type Terrain = (u32, f32, f32, crate::marks::FrozenMarks);
#[derive(Deserialize)]
struct In(#[serde(with = "Game")] Game);

/// Goes up whenever what is saved changes, and older islands stop opening.
const HEADER: &str = "Tango island 35\n";

mod homes;
use homes::Addresses;

/// No live world handles cross into the save worker, even for tracks
/// and water shared with the renderer. Encoding can wait indefinitely.
pub struct Checkpoint {
    game: Game<Terrain>,
    addresses: Addresses,
}

impl Checkpoint {
    pub fn capture(game: &Game) -> Result<Self, String> {
        Ok(Self { addresses: Addresses::of(game)?, game: frame(game) })
    }

    pub fn encode(self) -> Result<String, String> {
        let body = encode_body(&self.game, &self.addresses)?;
        Ok(format!("{HEADER}{:08x}\n{body}", crc32fast::hash(body.as_bytes())))
    }
}

fn frame(g: &Game) -> Game<Terrain> {
    let w = &g.world;
    Game {
        world: (w.seed, w.tide(), w.risen(), w.marks.freeze()),
        kickabouts: g.kickabouts.clone(),
        otters: g.otters.clone(),
        leaps: g.leaps.clone(),
        tracks: g.tracks.clone(),
        umbrellas: g.umbrellas.clone(),
        canopy: g.canopy.clone(),
        lit: g.lit.clone(),
        rover: g.rover.clone(),
        arm: g.arm.clone(),
        trailer: g.trailer.clone(),
        drays: g.drays.clone(),
        items: g.items.clone(),
        people: g.people.clone(),
        clock: g.clock,
        atlas: g.atlas.clone(),
        body: g.body,
        chores: g.chores.clone(),
        works: Vec::new(),
        works_timer: g.works_timer,
        lamplight: g.lamplight.clone(),
        siding: g.siding.clone(),
        supper: g.supper.clone(),
        berries: g.berries.clone(),
        slates: g.slates.clone(),
        simmer: g.simmer.clone(),
        pasts: g.pasts.clone(),
        weather: g.weather,
        sky: g.sky,
        carry: g.carry,
        survey_timer: g.survey_timer,
        over: g.over,
        bogged: g.bogged,
    }
}

pub fn snapshot(game: &Game) -> Result<String, String> {
    Checkpoint::capture(game)?.encode()
}

fn encode_body(game: &Game<Terrain>, addresses: &Addresses) -> Result<String, String> {
    ron::to_string(&(addresses, Out(game))).map_err(|e| e.to_string())
}

/// Whether this build reads an island that begins with this line.
pub fn opens(first: &str) -> bool {
    first == HEADER.trim_end()
}

pub enum CheckError {
    OtherVersion,
    Incomplete,
    Damaged,
}

/// Check raw bytes so a broken UTF-8 sequence cannot hide checksum failure.
/// Backup rotation uses the same check as resume without rebuilding terrain.
pub fn checked_body(data: &[u8]) -> Result<&[u8], CheckError> {
    let Some(rest) = data.strip_prefix(HEADER.as_bytes()) else {
        return Err(if HEADER.as_bytes().starts_with(data) { CheckError::Incomplete } else { CheckError::OtherVersion });
    };
    let mut parts = rest.splitn(2, |&b| b == b'\n');
    let check = parts.next().unwrap();
    let body = parts.next().ok_or(CheckError::Incomplete)?;
    if check != format!("{:08x}", crc32fast::hash(body)).as_bytes() {
        return Err(CheckError::Damaged);
    }
    Ok(body)
}

pub fn resume(data: &str) -> Result<Game, String> {
    let body = checked_body(data.as_bytes()).map_err(|e| match e {
        CheckError::OtherVersion => "this island was saved by a different build of the game",
        CheckError::Incomplete => "incomplete island save",
        CheckError::Damaged => "damaged island save",
    })?;
    let body = &data[data.len() - body.len()..];
    let (addresses, In(mut game)) = ron::from_str::<(Addresses, In)>(body).map_err(|e| e.to_string())?;
    let world = &game.world;
    game.works = crate::works::all(world);
    game.simmer.flume = island::simmer::Flume::of(world);

    // These names and tags are references to authored content. Reattach
    // them from the island, then check that every identity still matches.
    let mut people = roster(&mut game.people, island::people(world))?;
    let items = island::stock(world);
    game.siding.bind(world, &people);
    game.supper.see(world, &people);
    let umbrellas = Umbrellas::new(world, &people);
    let matches = Kickabouts::new(world);
    if umbrellas.all.len() != game.umbrellas.all.len()
        || matches.all.len() != game.kickabouts.all.len()
    {
        return Err("island population or stock has changed".into());
    }
    let additions = bind_stock(&mut game.items, items)?;
    for (umbrella, original) in game.umbrellas.all.iter_mut().zip(umbrellas.all) {
        umbrella.tag = original.tag;
    }
    for (play, original) in game.kickabouts.all.iter_mut().zip(&matches.all) {
        play.pitch.ball = original.pitch.ball;
    }
    // Check the original representation before translating any indices.
    if encode_body(&frame(&game), &addresses)? != body {
        return Err("save no longer matches this island".into());
    }
    addresses.bind(&mut game, &people)?;
    // A new neighbour starts at home. Gathering the whole island here
    // would interrupt every walk, conversation and job in progress.
    let newcomers = &mut people[game.people.len()..];
    people::settle(newcomers, &game.world);
    game.people.extend_from_slice(newcomers);
    game.items.extend(additions);
    game.berries.see(&game.world, &people, &game.items, &game.supper.kitchens);
    game.hang_slates();
    // The parts are what is saved. What they come to is up to this build.
    game.rover.spec = crate::rover::RoverSpec::with(crate::rover::parts::fitted(&game.items).map(|(_, kind)| kind));
    game.see_what_is_laid();
    Ok(game)
}

/// Put the authored roster in save order, so even references outside
/// the simulation (like the director's subject) survive. Keep newcomers
/// in authored order at the end.
fn roster(saved: &mut [Resident], mut authored: Vec<Resident>) -> Result<Vec<Resident>, String> {
    let mut slots = std::collections::BTreeMap::new();
    for p in &authored {
        if p.name.is_empty() || slots.insert(p.name, None).is_some() {
            return Err(format!("missing or duplicate resident name {:?}", p.name));
        }
    }
    for (i, p) in saved.iter_mut().enumerate() {
        let name = std::mem::take(&mut p.saved_name);
        let slot = slots.get_mut(name.as_ref()).ok_or_else(|| format!("missing resident {name:?}"))?;
        if slot.replace(i).is_some() {
            return Err(format!("repeated resident {name:?}"));
        }
    }
    authored.sort_by_key(|p| slots[p.name].unwrap_or(usize::MAX));
    for (person, original) in saved.iter_mut().zip(&authored) {
        person.name = original.name;
    }
    Ok(authored)
}

/// Leave every saved index intact, including references in ongoing actions
/// and the camera session. Only fresh loose cargo can join without also
/// migrating another system (e.g. a fitted motor).
fn bind_stock(saved: &mut [Item], stock: Vec<Item>) -> Result<Vec<Item>, String> {
    let mut available = std::collections::BTreeMap::new();
    for item in &stock {
        if item.tag.is_empty() || available.insert(item.tag.as_ref(), item).is_some() {
            return Err(format!("missing or duplicate stock tag {:?}", item.tag));
        }
    }
    for item in saved.iter_mut() {
        let original = available.remove(item.tag.as_ref())
            .ok_or_else(|| format!("missing or repeated cargo {:?}", item.tag))?;
        if item.kind != original.kind {
            return Err(format!("cargo {:?} has changed kind", item.tag));
        }
        // Use the authored static string again so checkpoints stay cheap.
        item.tag = original.tag.clone();
    }
    let mut additions = Vec::new();
    for item in &stock {
        if available.contains_key(item.tag.as_ref()) {
            // Nobody owns the fish in the sea or the boards of a sound wall, and a basket hangs up in any house (`Berries::see`).
            if (item.carried || item.fitted) && !Game::uncaught(item) && !crate::siding::is_spare(item) && item.kind != ItemKind::Basket {
                return Err(format!("new cargo {:?} needs an owner", item.tag));
            }
            additions.push(item.clone());
        }
    }
    Ok(additions)
}
