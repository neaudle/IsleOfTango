// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Island snapshots. Terrain is generated once from the seed. Only
//! mutable terrain and simulation state travel with the player.
//!
//! An island opens whatever has changed in the game since. The same game goes on from the very
//! step it was at (`unchanged`). Any other takes over what lasts (`since`).
use super::*;
use crate::people::kickabout::Kickabouts;
use crate::marks::{Imprint, Marks};
use serde::{Deserialize, Serialize};

// Keep deserialization private until references have been rebound.
#[derive(Serialize)]
struct Out<'a, W: WriteTerrain>(#[serde(serialize_with = "Game::serialize")] &'a Game<W>);

type Terrain = (u32, f32, f32, crate::marks::FrozenMarks);

// A synchronous writer can borrow the whole simulation. Only a checkpoint
// going to another thread needs an owned copy of the people, cargo, etc.
pub(super) trait WriteTerrain {
    fn write<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error>;
}

fn freeze(world: &World) -> Terrain {
    (world.seed, world.tide(), world.risen(), world.marks.freeze())
}

impl WriteTerrain for Arc<World> {
    fn write<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        freeze(self).serialize(out)
    }
}

impl WriteTerrain for Terrain {
    fn write<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        self.serialize(out)
    }
}

#[derive(Deserialize)]
struct In(#[serde(with = "Game")] Game<Ground>);

#[derive(Deserialize)]
#[serde(try_from = "(u32, f32, f32, Imprint)")]
struct Ground(u32, f32, f32, Marks);

impl TryFrom<(u32, f32, f32, Imprint)> for Ground {
    type Error = &'static str;

    fn try_from((seed, tide, risen, marks): (u32, f32, f32, Imprint)) -> Result<Self, Self::Error> {
        Ok(Self(seed, tide, risen, Marks::restore(marks).ok_or("invalid tracks")?))
    }
}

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
    pub fn append_to(self, data: String) -> Result<String, String> {
        encode(data, &self.game, &self.addresses)
    }
}

fn encode(mut data: String, game: &Game<impl WriteTerrain>, addresses: &Addresses) -> Result<String, String> {
    data.push_str(HEADER);
    let check = data.len();
    data.push_str("00000000\n");
    let start = data.len();
    write_body(&mut data, game, addresses).map_err(|e| e.to_string())?;
    let crc = crc32fast::hash(&data.as_bytes()[start..]);
    data.replace_range(check..start - 1, &format!("{crc:08x}"));
    Ok(data)
}

// Transfer the same fields both ways. Capture clones them for the worker,
// opening moves them into play. Works are derived from the current terrain.
macro_rules! checkpoint_fields {
    ($($field:ident),* $(,)?) => {
        fn frame(g: &Game) -> Game<Terrain> {
            Game {
                world: freeze(&g.world),
                works: Vec::new(),
                $($field: g.$field.clone(),)*
            }
        }

        impl In {
            fn restore(self, build: fn(u32) -> World) -> Game {
                let g = self.0;
                let Ground(seed, tide, risen, marks) = g.world;
                let mut world = build(seed);
                world.set_tide(tide);
                world.set_risen(risen);
                world.marks = Arc::new(marks);
                Game {
                    works: crate::works::all(&world),
                    world: Arc::new(world),
                    $($field: g.$field,)*
                }
            }
        }
    };
}

checkpoint_fields! {
    kickabouts, otters, leaps, tracks, canopy, lit, rover, arm, trailer,
    items, people, clock, atlas, body, chores, works_timer, lamplight, siding,
    supper, sitting, swing, fling, asking, boats, makings, pasts, weather, sky, carry,
    survey_timer, over, bogged,
    outings, wrack, paint,
}

pub fn snapshot(game: &Game) -> Result<String, String> {
    encode(String::new(), game, &Addresses::of(&game.world))
}

fn write_body(out: impl std::fmt::Write, game: &Game<impl WriteTerrain>, addresses: &Addresses) -> ron::Result<()> {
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

impl CheckError {
    pub fn message(self) -> &'static str {
        match self {
            Self::Foreign => "not an island save",
            Self::Incomplete => "incomplete island save",
            Self::Damaged => "damaged island save",
        }
    }
}

/// A borrowed simulation payload. Only the framing checks below can produce
/// one, so browsing, resuming and backup rotation can share the same verdict.
pub struct CheckedIsland<'a>(&'a [u8]);

impl<'a> CheckedIsland<'a> {
    pub fn check(data: &'a [u8]) -> Result<Self, CheckError> {
        if !data.starts_with(FIRST.as_bytes()) {
            return Err(if FIRST.as_bytes().starts_with(data) { CheckError::Incomplete } else { CheckError::Foreign });
        }
        let mut lines = data.splitn(3, |&b| b == b'\n');
        let label = lines.next().unwrap();
        let check = lines.next().ok_or(CheckError::Incomplete)?;
        let body = lines.next().ok_or(CheckError::Incomplete)?;
        if std::str::from_utf8(label).is_err() {
            return Err(CheckError::Damaged);
        }
        Self::verify(check, body)
    }

    fn verify(check: &[u8], body: &'a [u8]) -> Result<Self, CheckError> {
        if check != format!("{:08x}", crc32fast::hash(body)).as_bytes() {
            return Err(CheckError::Damaged);
        }
        Ok(Self(body))
    }

    /// After a failed check, tolerate one overwritten framing byte of a
    /// current save. Both checksum and payload must still match verbatim.
    pub fn recover_frame(data: &'a [u8]) -> Option<Self> {
        let end = HEADER.len() + 8;
        let separator = *data.get(end)?;
        let differences = data.iter().zip(HEADER.as_bytes()).filter(|(a, b)| a != b).count();
        if differences + usize::from(separator != b'\n') != 1 {
            return None;
        }
        Self::verify(&data[HEADER.len()..end], &data[end + 1..]).ok()
    }

    /// Read the time without generating terrain when the view is lost.
    pub fn clock(&self) -> Option<f64> {
        #[derive(Deserialize)]
        struct Time {
            clock: f64,
        }
        #[derive(Deserialize)]
        struct Whole(Time);
        let (_, Whole(time)) = ron::de::from_bytes::<(serde::de::IgnoredAny, Whole)>(self.0).ok()?;
        time.clock.is_finite().then_some(time.clock)
    }

    pub fn reopen(&self) -> Result<(Game, bool), String> {
        restore(std::str::from_utf8(self.0).map_err(|_| "damaged island save")?, World::new)
    }
}

pub fn resume(data: &str) -> Result<Game, String> {
    reopen(data).map(|(game, _)| game)
}

/// The island, and whether it goes on from the very step it was at.
pub fn reopen(data: &str) -> Result<(Game, bool), String> {
    reopen_with(data, World::new)
}

/// Supply fresh terrain for the saved seed, for instance a shared island's
/// `World::apart`. Even a migration needs the terrain at most once.
pub fn reopen_with(data: &str, build: fn(u32) -> World) -> Result<(Game, bool), String> {
    let body = CheckedIsland::check(data.as_bytes()).map_err(CheckError::message)?;
    restore(&data[data.len() - body.0.len()..], build)
}

fn restore(body: &str, build: fn(u32) -> World) -> Result<(Game, bool), String> {
    let terrain = if let Ok((addresses, saved)) = ron::from_str::<(Addresses, In)>(body) {
        let mut game = saved.restore(build);
        if unchanged(body, addresses, &mut game).is_some() {
            return Ok((game, true));
        }
        // Game::in_world gives the migration fresh water, tracks and live state.
        Some(game.world)
    } else {
        None
    };
    let game = since::carry_over(body, |seed| terrain.unwrap_or_else(|| Arc::new(build(seed))))?;
    Ok((game, false))
}

/// Down to the last bit, provided nothing it refers to is any different.
fn unchanged(body: &str, addresses: Addresses, game: &mut Game) -> Option<()> {
    let world = &game.world;
    game.sitting.bind(world)?;
    game.swing.hung = island::swing::Hung::of(world);
    game.fling.rig = island::fling::Rig::of(world);

    // Names and tags belong to the island, and numbers go by its lists.
    let people = island::people(world);
    let stock = island::stock(world);
    let matches = Kickabouts::new(world).all;
    let same = addresses.unchanged(world)
        && people.iter().map(|p| (p.name, p.house)).eq(game.people.iter().map(|p| (p.saved_name.as_ref(), p.lives_at())))
        && stock.iter().map(|i| (&i.tag, i.kind)).eq(game.items.iter().map(|i| (&i.tag, i.kind)))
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
    for (play, original) in game.kickabouts.all.iter_mut().zip(matches) {
        play.pitch.ball = original.pitch.ball;
    }
    game.siding.bind(world);
    game.boats.bind(world);
    game.makings.bind(world);
    game.supper.see(world, &people);
    let mut remaining = Remaining(body);
    write_body(&mut remaining, game, &addresses).ok()?;
    if !remaining.0.is_empty() {
        return None;
    }
    // The parts are what is saved. What they come to is up to this build.
    game.rover.spec = crate::rover::parts::made_of(&game.items);
    game.see_what_is_laid();
    game.see_what_is_afloat();
    game.see_what_is_made();
    Some(())
}
