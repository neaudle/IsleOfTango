// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Island snapshots. Terrain is generated once from the seed. Only
//! mutable terrain and simulation state travel with the player.
//!
//! An island opens whatever has changed in the game since. The same game goes on from the very
//! step it was at (`unchanged`). Any other takes over what lasts (`since`).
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

/// Every island begins with this. The number after it was a version once, and means nothing now.
const FIRST: &str = "Tango island";
const HEADER: &str = "Tango island 37\n";

mod homes;
pub(crate) mod since;
use homes::Addresses;

/// No live world handles cross into the save worker, even for tracks
/// and water shared with the renderer. Encoding can wait indefinitely.
pub struct Checkpoint {
    game: Game<Terrain>,
    addresses: Addresses,
}

impl Checkpoint {
    pub fn capture(game: &Game) -> Self {
        Self { addresses: Addresses::of(&game.world), game: frame(game) }
    }

    pub fn encode(self) -> Result<String, String> {
        self.append_to(String::new())
    }

    /// Keep the session prefix and island in one buffer, filling in the
    /// checksum only once the last track has been written.
    pub fn append_to(self, mut data: String) -> Result<String, String> {
        data.push_str(HEADER);
        let check = data.len();
        data.push_str("00000000\n");
        let start = data.len();
        write_body(&mut data, &self.game, &self.addresses).map_err(|e| e.to_string())?;
        let crc = crc32fast::hash(&data.as_bytes()[start..]);
        data.replace_range(check..start - 1, &format!("{crc:08x}"));
        Ok(data)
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
        simmer: g.simmer.clone(),
        calls: g.calls.clone(),
        asking: g.asking.clone(),
        boats: g.boats.clone(),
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
    Checkpoint::capture(game).encode()
}

fn write_body(out: impl std::fmt::Write, game: &Game<Terrain>, addresses: &Addresses) -> ron::Result<()> {
    ron::ser::to_writer(out, &(addresses, Out(game)))
}

// Compare as RON is emitted, stopping at the first difference without
// allocating another island-sized string during resume.
struct Remaining<'a>(&'a str);

impl std::fmt::Write for Remaining<'_> {
    fn write_str(&mut self, part: &str) -> std::fmt::Result {
        self.0 = self.0.strip_prefix(part).ok_or(std::fmt::Error)?;
        Ok(())
    }
}

pub enum CheckError {
    /// Not an island at all.
    Foreign,
    Incomplete,
    Damaged,
}

/// Check raw bytes so a broken UTF-8 sequence cannot hide checksum failure.
/// Backup rotation uses the same check as resume without rebuilding terrain.
pub fn checked_body(data: &[u8]) -> Result<&[u8], CheckError> {
    if !data.starts_with(FIRST.as_bytes()) {
        return Err(if FIRST.as_bytes().starts_with(data) { CheckError::Incomplete } else { CheckError::Foreign });
    }
    let mut lines = data.splitn(3, |&b| b == b'\n').skip(1);
    let check = lines.next().ok_or(CheckError::Incomplete)?;
    let body = lines.next().ok_or(CheckError::Incomplete)?;
    if check != format!("{:08x}", crc32fast::hash(body)).as_bytes() {
        return Err(CheckError::Damaged);
    }
    Ok(body)
}

/// Recover the shelf time without generating terrain when the view is lost.
pub fn island_clock(data: &[u8]) -> Option<f64> {
    #[derive(Deserialize)]
    struct Time {
        clock: f64,
    }
    #[derive(Deserialize)]
    struct Whole(Time);
    let (_, Whole(time)) = ron::de::from_bytes::<(serde::de::IgnoredAny, Whole)>(checked_body(data).ok()?).ok()?;
    time.clock.is_finite().then_some(time.clock)
}

pub fn resume(data: &str) -> Result<Game, String> {
    reopen(data).map(|(game, _)| game)
}

/// The island, and whether it goes on from the very step it was at.
pub fn reopen(data: &str) -> Result<(Game, bool), String> {
    let body = checked_body(data.as_bytes()).map_err(|e| match e {
        CheckError::Foreign => "not an island save",
        CheckError::Incomplete => "incomplete island save",
        CheckError::Damaged => "damaged island save",
    })?;
    let body = &data[data.len() - body.len()..];
    match unchanged(body) {
        Some(game) => Ok((game, true)),
        None => since::carry_over(body).map(|game| (game, false)),
    }
}

/// Down to the last bit, provided nothing it refers to is any different.
fn unchanged(body: &str) -> Option<Game> {
    let (addresses, In(mut game)) = ron::from_str::<(Addresses, In)>(body).ok()?;
    let world = &game.world;
    game.works = crate::works::all(world);
    game.simmer.flume = island::simmer::Flume::of(world);

    // Names and tags belong to the island, and numbers go by its lists.
    let people = island::people(world);
    let stock = island::stock(world);
    let umbrellas = Umbrellas::new(world, &people).all;
    let matches = Kickabouts::new(world).all;
    let same = addresses == Addresses::of(world)
        && people.iter().map(|p| (p.name, p.house)).eq(game.people.iter().map(|p| (p.saved_name.as_ref(), p.house)))
        && stock.iter().map(|i| (&i.tag, i.kind)).eq(game.items.iter().map(|i| (&i.tag, i.kind)))
        && umbrellas.len() == game.umbrellas.all.len()
        && matches.len() == game.kickabouts.all.len();
    if !same {
        return None;
    }
    for (p, original) in game.people.iter_mut().zip(&people) {
        (p.name, p.saved_name) = (original.name, Default::default());
    }
    for (item, original) in game.items.iter_mut().zip(stock) {
        // The authored static string again, so checkpoints stay cheap.
        item.tag = original.tag;
    }
    for (umbrella, original) in game.umbrellas.all.iter_mut().zip(umbrellas) {
        umbrella.tag = original.tag;
    }
    for (play, original) in game.kickabouts.all.iter_mut().zip(matches) {
        play.pitch.ball = original.pitch.ball;
    }
    game.siding.bind(world, &people);
    game.boats.bind(world);
    game.supper.see(world, &people);
    let mut remaining = Remaining(body);
    write_body(&mut remaining, &frame(&game), &addresses).ok()?;
    if !remaining.0.is_empty() {
        return None;
    }
    game.berries.see(&game.world, &people, &game.items, &game.supper.kitchens);
    // The parts are what is saved. What they come to is up to this build.
    game.rover.spec = RoverSpec::with(crate::rover::parts::fitted(&game.items).map(|(_, kind)| kind));
    game.see_what_is_laid();
    game.see_what_is_afloat();
    Some(game)
}
