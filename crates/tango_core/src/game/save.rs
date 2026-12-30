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

    pub fn serialize<S: serde::Serializer>(world: &World, out: S) -> Result<S::Ok, S::Error> {
        (world.seed, world.tide(), world.risen(), world.marks.imprint()).serialize(out)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Arc<World>, D::Error> {
        let (seed, tide, risen, marks) = <(u32, f32, f32, Imprint)>::deserialize(input)?;
        let mut world = World::new(seed);
        world.set_tide(tide);
        world.set_risen(risen);
        world.marks = Arc::new(Marks::restore(marks).ok_or_else(|| serde::de::Error::custom("invalid tracks"))?);
        Ok(Arc::new(world))
    }
}

// Keep deserialization private until references have been rebound.
#[derive(Serialize)]
struct Out<'a>(#[serde(with = "Game")] &'a Game);
#[derive(Deserialize)]
struct In(#[serde(with = "Game")] Game);

const HEADER: &str = "Tango island 10\n";

pub fn snapshot(game: &Game) -> Result<String, String> {
    let body = ron::to_string(&Out(game)).map_err(|e| e.to_string())?;
    Ok(format!("{HEADER}{:08x}\n{body}", crc32fast::hash(body.as_bytes())))
}

pub fn resume(data: &str) -> Result<Game, String> {
    let body = data.strip_prefix(HEADER).ok_or("unrecognized island save")?;
    let (check, body) = body.split_once('\n').ok_or("incomplete island save")?;
    if check != format!("{:08x}", crc32fast::hash(body.as_bytes())) {
        return Err("damaged island save".into());
    }
    let In(mut game) = ron::from_str(body).map_err(|e| e.to_string())?;
    let world = &game.world;
    game.works = crate::works::all(world);
    game.hearth.site = crate::hearth::Site::of(world).map(Arc::new);

    // These names and tags are references to authored content. Reattach
    // them from the island, then check that every identity still matches.
    let people = island::people(world);
    let items = island::stock(world);
    game.woodpiles.yards = crate::woodpiles::Yard::all(world, &people).into();
    let shopping = Shopping::new(world);
    let umbrellas = Umbrellas::new();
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
    for (person, original) in game.people.iter_mut().zip(people) {
        person.name = original.name;
    }
    for (item, original) in game.items.iter_mut().zip(items) {
        item.tag = original.tag;
    }
    for (purchase, original) in game.shopping.all.iter_mut().zip(shopping.all) {
        purchase.name = original.name;
    }
    for (umbrella, original) in game.umbrellas.all.iter_mut().zip(umbrellas.all) {
        umbrella.name = original.name;
        umbrella.tag = original.tag;
    }
    for (play, original) in game.kickabouts.all.iter_mut().zip(matches.all) {
        play.pitch.ball = original.pitch.ball;
    }
    if let Some(site) = crate::garden::Site::of(&game.world) {
        game.shopping.stand_at(site.shelf.clone());
        game.garden.site = Some(Arc::new(site));
    }
    game.see_what_is_laid();
    if snapshot(&game)? != data {
        return Err("save no longer matches this island".into());
    }
    Ok(game)
}
