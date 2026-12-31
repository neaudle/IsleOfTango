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
const HEADER: &str = "Tango island 34\n";
/// The ones before that still open. Whatever they knew nothing of starts afresh.
const BEFORE: [&str; 10] = ["Tango island 33\n", "Tango island 32\n", "Tango island 31\n", "Tango island 30\n", "Tango island 29\n", "Tango island 28\n", "Tango island 27\n", "Tango island 26\n", "Tango island 25\n", "Tango island 24\n"];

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
        encode(&self.game, &self.addresses)
    }
}

fn frame(g: &Game) -> Game<Terrain> {
    let w = &g.world;
    Game {
        world: (w.seed, w.tide(), w.risen(), w.marks.freeze()),
        kickabouts: g.kickabouts.clone(),
        otters: g.otters.clone(),
        leaps: g.leaps.clone(),
        flotsam: g.flotsam.clone(),
        tracks: g.tracks.clone(),
        umbrellas: g.umbrellas.clone(),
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
        woodpiles: g.woodpiles.clone(),
        gleaning: g.gleaning.clone(),
        peats: g.peats.clone(),
        supper: g.supper.clone(),
        berries: g.berries.clone(),
        slates: g.slates.clone(),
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

fn encode(game: &Game<Terrain>, addresses: &Addresses) -> Result<String, String> {
    let body = ron::to_string(&(addresses, Out(game)));
    let body = body.map_err(|e| e.to_string())?;
    Ok(format!("{HEADER}{:08x}\n{body}", crc32fast::hash(body.as_bytes())))
}

/// Whether this build reads an island that begins with this line.
pub fn opens(first: &str) -> bool {
    BEFORE.iter().chain([&HEADER]).any(|h| first == h.trim_end())
}

pub fn resume(data: &str) -> Result<Game, String> {
    let before = BEFORE.into_iter().find(|h| data.starts_with(h));
    let older = before.is_some();
    let body = data.strip_prefix(before.unwrap_or(HEADER)).ok_or("this island was saved by a different build of the game")?;
    let (check, body) = body.split_once('\n').ok_or("incomplete island save")?;
    if check != format!("{:08x}", crc32fast::hash(body.as_bytes())) {
        return Err("damaged island save".into());
    }
    let (addresses, In(mut game)) = ron::from_str::<(Addresses, In)>(body).map_err(|e| e.to_string())?;
    let world = &game.world;
    game.works = crate::works::all(world);
    game.flotsam.strand = crate::flotsam::strand(world).into();

    // These names and tags are references to authored content. Reattach
    // them from the island, then check that every identity still matches.
    let people = island::people(world);
    let items = island::stock(world);
    game.woodpiles.yards = crate::woodpiles::Yard::all(world, &people).into();
    game.siding.bind(world, &people);
    game.supper.see(world, &people);
    let umbrellas = Umbrellas::new(world, &people);
    let matches = Kickabouts::new(world);
    // Whoever has moved in since stands at the end of the list, and so do new greens.
    let fits = |now: usize, saved: usize| now == saved || older && now > saved;
    if !fits(people.len(), game.people.len())
        || !fits(game.woodpiles.yards.len(), game.woodpiles.piles.len())
        || !fits(game.supper.kitchens.len(), game.supper.larders.len())
        || umbrellas.all.len() != game.umbrellas.all.len()
        || !fits(matches.all.len(), game.kickabouts.all.len())
    {
        return Err("island population or stock has changed".into());
    }
    for (person, original) in game.people.iter_mut().zip(&people) {
        person.name = original.name;
    }
    let additions = bind_stock(&mut game.items, items)?;
    for (umbrella, original) in game.umbrellas.all.iter_mut().zip(umbrellas.all) {
        umbrella.tag = original.tag;
    }
    for (play, original) in game.kickabouts.all.iter_mut().zip(&matches.all) {
        play.pitch.ball = original.pitch.ball;
    }
    let greens = game.kickabouts.all.len();
    game.kickabouts.all.extend(matches.all.into_iter().skip(greens));
    // Check the original representation before translating any indices.
    // An older one has less in it, and reads differently for that alone.
    if !older && encode(&frame(&game), &addresses)? != data {
        return Err("save no longer matches this island".into());
    }
    addresses.bind(&mut game, &people)?;
    if older {
        game.clear_the_fences();
    }
    let known = game.people.len();
    game.people.extend(people.iter().skip(known).cloned());
    game.items.extend(additions);
    game.berries.see(&game.world, &people, &game.items, &game.supper.kitchens);
    game.hang_slates();
    // The parts are what is saved. What they come to is up to this build.
    game.rover.spec = crate::rover::RoverSpec::with(crate::rover::parts::fitted(&game.items).map(|(_, kind)| kind));
    game.see_what_is_laid();
    // The ones there were stay where they were left, with whoever is on them.
    let drays = game.drays.len();
    game.drays.extend(Dray::all(&game.world).into_iter().skip(drays));
    Ok(game)
}

/// There were garden fences before island 32. Their boards keep their places in the list.
fn off_a_fence(item: &Item) -> bool {
    item.kind == ItemKind::Plank && item.tag.starts_with("rail-")
}

impl Game {
    /// What was still nailed up went with the fence. Any board that had come off, or gone into the bridge, is still a board.
    fn clear_the_fences(&mut self) {
        for i in 0..self.items.len() {
            let it = &self.items[i];
            let in_hand = self.arm.held.is_some_and(|h| h.item == i) || self.people.iter().any(|p| p.carrying == Some(i));
            if off_a_fence(it) && it.carried && !in_hand && !self.in_a_work(i) && !self.siding.has(i) {
                self.items[i].stand(crate::flotsam::ADRIFT, glam::Quat::IDENTITY);
                self.items[i].carried = true;
            }
        }
    }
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
    for item in saved.iter_mut().filter(|it| !off_a_fence(it)) {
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
            // Nobody owns the fish in the sea, the peat in the moss or the boards of a sound wall, and a basket hangs up in any house (`Berries::see`).
            if (item.carried || item.fitted) && !Game::uncaught(item) && !crate::siding::is_spare(item) && !crate::peat::uncut(item) && item.kind != ItemKind::Basket {
                return Err(format!("new cargo {:?} needs an owner", item.tag));
            }
            additions.push(item.clone());
        }
    }
    Ok(additions)
}
