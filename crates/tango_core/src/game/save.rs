// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Island snapshots. Terrain is generated once from the seed. Only
//! mutable terrain and simulation state travel with the player.
//!
//! An island opens whatever has changed in the game since. The same game goes on from the very
//! step it was at (`continue_game`). Any other takes over what lasts (`since`).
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
struct Ground {
    seed: u32,
    tide: f32,
    risen: f32,
    marks: Marks,
    legacy_cells: bool,
}

impl TryFrom<(u32, f32, f32, Imprint)> for Ground {
    type Error = &'static str;

    fn try_from((seed, tide, risen, marks): (u32, f32, f32, Imprint)) -> Result<Self, Self::Error> {
        let legacy_cells = marks.legacy();
        let marks = Marks::restore(marks).ok_or("invalid tracks")?;
        Ok(Self { seed, tide, risen, marks, legacy_cells })
    }
}

mod frame;
pub use frame::{Failure, Records, records};
use frame::CheckedIsland;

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
        encode(String::new(), &self.game, &self.addresses)
    }

    /// Keep the session prefix and island in one buffer, filling in the
    /// checksum only once the last track has been written.
    pub fn with_view(self, view: &impl Serialize) -> Result<String, String> {
        encode(frame::view_header(view)?, &self.game, &self.addresses)
    }
}

fn encode(data: String, game: &Game<impl WriteTerrain>, addresses: &Addresses) -> Result<String, String> {
    frame::encode(data, |out| write_body(out, game, addresses))
}

// Transfer the same fields both ways. Capture clones them for the worker,
// opening moves them into play. Works are derived from the current terrain.
macro_rules! checkpoint_fields {
    ($($field:ident),* $(,)?) => {
        impl Game {
            /// A live checkpoint for temporary play. Share immutable geography only.
            pub fn fork(&self) -> Self {
                let world = Arc::new(self.world.apart());
                world.copy_conditions(&self.world);
                Game {
                    works: crate::works::all(&world),
                    world,
                    $($field: self.$field.clone(),)*
                }
            }

            /// Put the checkpoint back on the terrain watched by the renderer.
            pub fn resume_on(mut self, live: &Game) -> Self {
                assert_eq!(live.world.seed, self.world.seed);
                live.world.copy_conditions(&self.world);
                self.world = live.world.clone();
                self
            }
        }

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
                let Ground { seed, tide, risen, marks, .. } = g.world;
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
    kickabouts, otters, flock, leaps, builds, build_sockets, build_rides, tracks, umbrellas, canopy, lit, rover, arm, trailer,
    items, people, clock, atlas, body, chores, works_timer, lamplight, siding,
    supper, berries, sitting, swing, fling, asking, boats, makings, pasts, weather, sky, carry,
    survey_timer, over, bogged,
    outings, wrack, paint, talk,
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

/// New stock keeps the live session but warrants a pre-update backup.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resume {
    Same,
    AddedStock,
    Migrated,
}

impl CheckedIsland<'_> {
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

    pub fn reopen(&self) -> Result<(Game, Resume), String> {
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
    let body = CheckedIsland::check(data.as_bytes()).map_err(Failure::message)?;
    restore(&data[data.len() - body.0.len()..], build).map(|(game, how)| (game, how != Resume::Migrated))
}

fn restore(body: &str, build: fn(u32) -> World) -> Result<(Game, Resume), String> {
    let terrain = if let Ok((addresses, saved)) = ron::from_str::<(Addresses, In)>(body) {
        let legacy = saved.0.world.legacy_cells;
        let mut game = saved.restore(build);
        if let Some(how) = continue_game(body, addresses, &mut game, legacy) {
            return Ok((game, how));
        }
        // Game::in_world gives the migration fresh water, tracks and live state.
        Some(game.world)
    } else {
        None
    };
    let game = since::carry_over(body, |seed| terrain.unwrap_or_else(|| Arc::new(build(seed))))?;
    Ok((game, Resume::Migrated))
}

/// All live references (including camera subjects and contacts) use the
/// saved order. Bind each authored tag once and keep additions in build
/// order. Empty tags belong to parts made during play, never to stock.
fn bind_stock(items: &mut [Item], mut stock: Vec<Item>) -> Option<Vec<Item>> {
    let mut by_tag = std::collections::HashMap::with_capacity(stock.len());
    for (i, it) in stock.iter().enumerate() {
        if it.tag.is_empty() || by_tag.insert(it.tag.clone(), i).is_some() {
            return None;
        }
    }
    for item in items {
        if item.tag.is_empty() {
            continue;
        }
        let original = &stock[by_tag.remove(item.tag.as_ref())?];
        if original.kind != item.kind {
            return None;
        }
        item.tag = original.tag.clone();
    }
    stock.retain(|it| by_tag.contains_key(&it.tag));
    // A new factory fit needs slot reconciliation in since::carry_over.
    stock.iter().all(|it| it.fitted.is_none()).then_some(stock)
}

/// Down to the last bit, provided nothing it refers to is any different.
fn continue_game(body: &str, addresses: Addresses, game: &mut Game, legacy: bool) -> Option<Resume> {
    let world = &game.world;
    game.sitting.bind(world)?;
    game.swing.hung = island::swing::Hung::of(world);
    game.fling.rig = island::fling::Rig::of(world);

    // Names and tags belong to the island, and numbers go by its lists.
    let people = island::people(world);
    let additions = bind_stock(&mut game.items, island::stock(world))?;
    let umbrellas = crate::people::brolly::Umbrellas::new(world, &people).all;
    let matches = Kickabouts::new(world).all;
    let same = addresses.unchanged(world)
        && people.iter().map(|p| (p.name, p.house)).eq(game.people.iter().map(|p| (p.saved_name.as_ref(), p.lives_at())))
        && (game.umbrellas.empty() || umbrellas.len() == game.umbrellas.all.len())
        && matches.len() == game.kickabouts.all.len();
    if !same {
        return None;
    }
    for (p, original) in game.people.iter_mut().zip(&people) {
        (p.name, p.saved_name) = (original.name, Default::default());
    }
    for (umbrella, original) in game.umbrellas.all.iter_mut().zip(&umbrellas) {
        umbrella.tag = original.tag;
    }
    for (play, original) in game.kickabouts.all.iter_mut().zip(matches) {
        play.pitch.ball = original.pitch.ball;
        if !play.ball_matches(&game.items) {
            return None;
        }
    }
    game.siding.bind(world);
    game.boats.bind(world);
    game.makings.bind(world);
    game.supper.see(world, &people);
    let mut remaining = Remaining(body);
    if legacy {
        // Compare an old save in its own format once. The next checkpoint
        // uses runs, even if the player never drives over those tracks again.
        let mut old = frame(game);
        old.world.3.legacy();
        write_body(&mut remaining, &old, &addresses).ok()?;
    } else {
        write_body(&mut remaining, game, &addresses).ok()?;
    }
    if !remaining.0.is_empty() {
        return None;
    }
    // Compare the original checkpoint before introducing anything new.
    let how = if additions.is_empty() { Resume::Same } else { Resume::AddedStock };
    game.items.extend(additions);
    if game.flock.is_none() {
        game.flock = crate::flock::Flock::new(&game.world);
    }
    if game.umbrellas.empty() {
        game.umbrellas.all = umbrellas;
    }
    game.berries.see(world, &people, &game.items, &game.supper.kitchens);
    // The parts are what is saved. What they come to is up to this build.
    if let (crate::chompy::Task::Fit(slot), Some(held)) = (&mut game.arm.chompy.task, game.arm.held) {
        *slot = since::current_slot(*slot, game.items.get(held.item)?.kind);
    }
    for it in &mut game.items {
        it.fitted = it.fitted.map(|slot| since::current_slot(slot, it.kind));
    }
    for (slot, kind) in game.builds.iter_mut().flatten().flatten() {
        *slot = since::current_slot(*slot, *kind);
    }
    game.rover.spec = crate::rover::parts::made_of(&game.items, game.rover.spec.ride);
    game.see_what_is_laid();
    game.see_what_is_afloat();
    game.see_what_is_made();
    Some(how)
}
