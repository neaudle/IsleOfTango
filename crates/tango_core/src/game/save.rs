// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Same-content snapshots. Terrain is generated once from the seed. Only
//! mutable terrain and simulation state travel with the player.
use super::*;
use crate::people::{brolly::Umbrellas, kickabout::Kickabouts, shopping::Shopping};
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

const LEGACY: &str = "Tango island 17\n";
const PREVIOUS: &str = "Tango island 18\n";
/// Before there were garden fences.
const UNFENCED: &str = "Tango island 19\n";
/// While there was a fire of an evening by the depot, and a roof over it.
const FIRESIDE: &str = "Tango island 20\n";
const HEADER: &str = "Tango island 21\n";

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
        encode(&self.game, Some(&self.addresses))
    }
}

fn frame(g: &Game) -> Game<Terrain> {
    let w = &g.world;
    Game {
        world: (w.seed, w.tide(), w.risen(), w.marks.freeze()),
        kickabouts: g.kickabouts.clone(),
        otters: g.otters.clone(),
        shopping: g.shopping.clone(),
        garden: g.garden.clone(),
        flotsam: g.flotsam.clone(),
        tracks: g.tracks.clone(),
        umbrellas: g.umbrellas.clone(),
        lit: g.lit.clone(),
        rover: g.rover.clone(),
        arm: g.arm.clone(),
        trailer: g.trailer.clone(),
        items: g.items.clone(),
        people: g.people.clone(),
        clock: g.clock,
        atlas: g.atlas.clone(),
        body: g.body,
        chores: g.chores.clone(),
        works: Vec::new(),
        works_timer: g.works_timer,
        lamplight: g.lamplight.clone(),
        fences: g.fences.clone(),
        woodpiles: g.woodpiles.clone(),
        gleaning: g.gleaning.clone(),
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

fn encode(game: &Game<Terrain>, addresses: Option<&Addresses>) -> Result<String, String> {
    let (header, body) = match addresses {
        Some(a) => (HEADER, ron::to_string(&(a, Out(game)))),
        None => (LEGACY, ron::to_string(&Out(game))),
    };
    let body = body.map_err(|e| e.to_string())?;
    Ok(format!("{header}{:08x}\n{body}", crc32fast::hash(body.as_bytes())))
}

pub fn resume(data: &str) -> Result<Game, String> {
    let header = [HEADER, FIRESIDE, UNFENCED, PREVIOUS, LEGACY].into_iter().find(|h| data.starts_with(h)).ok_or("unrecognized island save")?;
    let body = &data[header.len()..];
    let (check, body) = body.split_once('\n').ok_or("incomplete island save")?;
    if check != format!("{:08x}", crc32fast::hash(body.as_bytes())) {
        return Err("damaged island save".into());
    }
    let (addresses, In(mut game)) = if header == LEGACY {
        ron::from_str(body).map(|game| (None, game))
    } else {
        ron::from_str::<(Addresses, In)>(body).map(|(a, game)| (Some(a), game))
    }.map_err(|e| e.to_string())?;
    let world = &game.world;
    game.works = crate::works::all(world);
    game.flotsam.strand = crate::flotsam::strand(world).into();

    // These names and tags are references to authored content. Reattach
    // them from the island, then check that every identity still matches.
    let people = island::people(world);
    let mut items = island::stock(world);
    let bays = crate::fences::Bay::all(world, &people);
    let first = items.len();
    items.extend(crate::fences::boards(&bays));
    if header != HEADER && game.fences.rails.is_empty() {
        // Somebody has been busy with a hammer since.
        game.items.extend(crate::fences::boards(&bays));
        game.fences = crate::fences::Fences::new(world, bays, first);
    } else {
        game.fences.bind(world, bays)?;
    }
    game.woodpiles.yards = crate::woodpiles::Yard::all(world, &people).into();
    let shopping = Shopping::new(world, &people);
    let umbrellas = Umbrellas::new(world, &people);
    let matches = Kickabouts::new(world);
    if people.len() != game.people.len()
        || items.len() != game.items.len()
        || game.woodpiles.yards.len() != game.woodpiles.piles.len()
        || shopping.all.len() != game.shopping.all.len()
        || umbrellas.all.len() != game.umbrellas.all.len()
        || matches.all.len() != game.kickabouts.all.len()
    {
        return Err("island population or stock has changed".into());
    }
    for (person, original) in game.people.iter_mut().zip(&people) {
        person.name = original.name;
    }
    for (item, original) in game.items.iter_mut().zip(items) {
        item.tag = original.tag;
    }
    for (umbrella, original) in game.umbrellas.all.iter_mut().zip(umbrellas.all) {
        umbrella.tag = original.tag;
    }
    for (play, original) in game.kickabouts.all.iter_mut().zip(matches.all) {
        play.pitch.ball = original.pitch.ball;
    }
    if let Some(site) = crate::garden::Site::of(&game.world) {
        game.shopping.stand_at(&site);
        game.garden.site = Some(Arc::new(site));
    }
    game.see_what_is_laid();
    // Check the original representation before translating any indices.
    if header == PREVIOUS || header == LEGACY {
        // Used kelp used to wait with the spare cabbage seeds. Recover the
        // old wood and kelp queues from the items themselves.
        for it in &mut game.items {
            if it.kind == ItemKind::Kelp && it.pos == crate::garden::NOWHERE {
                it.pos = crate::flotsam::ADRIFT;
            }
        }
        game.flotsam = crate::flotsam::Flotsam::new(&game.world, &game.items, game.clock);
    } else if header == HEADER && encode(&frame(&game), addresses.as_ref())? != data {
        return Err("save no longer matches this island".into());
    }
    if header != HEADER {
        // Whoever sat round the fire, or was out after wood for it, goes home. The
        // boards of its roof come down, like any that is up nowhere (`step_works`).
        for p in &mut game.people {
            p.drawn = p.drawn.filter(|s| !matches!(s.act, people::Act::Stand | people::Act::Look));
        }
    }
    // Version 17 assumed the same obstacle and rack order.
    let addresses = match addresses {
        Some(a) => a,
        None => Addresses::of(&game)?,
    };
    addresses.bind(&mut game, &people, &shopping)?;
    Ok(game)
}

#[test]
fn an_island_from_before_the_fences_gets_them() {
    let mut game = Game::new(42);
    let whole = game.items.len();
    game.items.truncate(whole - game.fences.rails.len());
    game.fences = Default::default();
    let old = snapshot(&game).unwrap();
    let body = &old[HEADER.len()..];
    let restored = resume(&format!("{UNFENCED}{body}")).unwrap();
    assert_eq!((restored.items.len(), restored.fences.gaps()), (whole, 0));
}

#[test]
fn an_island_saved_round_the_evening_fire_still_opens() {
    let mut game = Game::new(42);
    let who = game.people.iter().position(|p| !p.young).unwrap();
    let at = game.people[who].door + Vec2::new(3.0, 3.0);
    game.people[who].drawn = Some(people::Spot { at, face: 0.0, act: people::Act::Stand });
    people::settle(&mut game.people, &game.world);
    let now = snapshot(&game).unwrap();
    let (_, body) = now[HEADER.len()..].split_once('\n').unwrap();
    let body = body.replace("Stand", "Sit");
    assert!(body.contains("act:Sit"));
    let restored = resume(&format!("{FIRESIDE}{:08x}\n{body}", crc32fast::hash(body.as_bytes()))).unwrap();
    assert!(restored.people[who].outdoors() && restored.people[who].drawn.is_none(), "not on the way home");
}

#[test]
fn previous_format_upgrades_on_the_same_island() {
    let game = Game::new(42);
    let old = encode(&frame(&game), None).unwrap();
    let restored = resume(&old).unwrap();
    assert!(snapshot(&restored).unwrap() == snapshot(&game).unwrap());
}
